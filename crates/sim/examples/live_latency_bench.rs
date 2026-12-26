//! G4 whole-lobby latency profiler & G3 simulation-throughput benchmark.
//!
//! Runs deterministic 6-player and 8-player Standard games serially (matching a single browser
//! WASM Worker) using exact shipped Hard (`SearchConfig::experimental_full()`, i.e.
//! `k=0,jt,vf,wp`) and arbitrary `SearchConfig` specifications.
//!
//! Measures per-turn timings split by game phase (`Early` T1–T60, `Mid` T61–T140, `Late`
//! T141–T250, plus `Overall`):
//! - Single AI seat planning (`player_view_cached` + `Brain::orders`)
//! - Whole-lobby AI planning (`public_view` + serial sum of the 5 or 7 AI seats)
//! - Turn resolution (`resolve_turn`)
//! - Total whole-lobby turn time (`whole_lobby_plan + resolve_turn`), the G4 gate metric
//!   (`p95 <= 2.0 s` in WASM, shown alongside a conservative `1.4x` WASM projection)
//! - Headless simulation throughput (`turns/sec`, `games/min`) for the G3 `>= 95%` baseline gate
//!
//! Percentiles use nearest-rank indexing (`ceil(p * n) - 1`, clamped to `0..n`) so p95/p99
//! never understate tail spikes.
//!
//! Note: `legatum-sim` uses `mimalloc` for G3 comparability with `legatum-sim`/`sim_bench`;
//! WASM uses its own allocator and runs ~1.3–1.4x slower (reflected in `--wasm-factor`).
//!
//! Usage:
//!   CARGO_TARGET_DIR=/tmp/legatum-target-lane8 cargo run --release -p legatum-sim \
//!     --example live_latency_bench -- --players 6,8 --seeds 3 --max-turns 200
//!   cargo run --release -p legatum-sim --example live_latency_bench -- \
//!     --players 6 --seeds 2 --max-turns 160 \
//!     --search k=0,jt,vf,wp --search k=0,jt,jtb=560,vf,wp --json

use clap::Parser;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, Faction, GameSetup, PlayerId, RULES_VERSION, ViewCache, ViewDetail, new_game,
    player_view_cached, public_view, resolve_turn,
};
use legatum_wasm::session::{OrderMap, brain_seed};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

const DEFAULT_SEED_START: u64 = 7_000_001;
const DEFAULT_WASM_FACTOR: f64 = 1.4;
const DEFAULT_G4_BUDGET_MS: f64 = 2000.0;
const G3_MIN_RELATIVE_PCT: f64 = 95.0;

const DEFAULT_SEARCH_SPECS: &[&str] = &[
    "k=0,jt,vf,wp",
    "k=3,h=8,d=2,r=4,jt,vf,wp,z",
    "k=4,h=20,d=2,r=4,jt,vf,wp,z",
];

#[derive(Parser, Debug)]
#[command(
    name = "live_latency_bench",
    about = "Whole-lobby G4 latency profiler and G3 simulation throughput benchmark"
)]
struct Cli {
    /// Comma-separated player counts to benchmark (each in 2..=8).
    #[arg(long, value_delimiter = ',', default_values_t = vec![6usize, 8usize])]
    players: Vec<usize>,

    /// SearchConfig spec to benchmark (repeatable). Accepts `shipped`/`fast`, `in-app`, or any
    /// `SearchConfig::parse` string (e.g. `k=0,jt,vf,wp`, `k=3,h=8,d=2,r=4,jt,vf,wp,z`).
    #[arg(long = "search")]
    search: Vec<String>,

    /// Number of consecutive seeds per (players, config) cell.
    #[arg(long, default_value_t = 3)]
    seeds: u64,

    /// First game seed (runs seed_start..seed_start + seeds).
    #[arg(long, default_value_t = DEFAULT_SEED_START)]
    seed_start: u64,

    /// Maximum turns played per game.
    #[arg(long, default_value_t = 200)]
    max_turns: u32,

    /// Conservative native-to-WASM latency multiplier for G4 projections.
    #[arg(long, default_value_t = DEFAULT_WASM_FACTOR)]
    wasm_factor: f64,

    /// G4 whole-lobby WASM p95 turn-time budget in milliseconds.
    #[arg(long, default_value_t = DEFAULT_G4_BUDGET_MS)]
    g4_budget_ms: f64,

    /// Optional explicit G3 baseline turns/sec (if omitted, uses the Fast `k=0,jt,vf,wp` cell
    /// within each player count when present).
    #[arg(long)]
    baseline_turns_per_sec: Option<f64>,

    /// Enable diplomatic deals (`GameSetup::deals = true`).
    #[arg(long)]
    deals: bool,

    /// Measure all N seats as AI instead of 1 human stand-in + (N - 1) AI seats.
    #[arg(long)]
    all_ai_seats: bool,

    /// Rollout thread count (`LEGATUM_ROLLOUT_THREADS`); default 1 matches a single WASM Worker.
    #[arg(long, default_value_t = 1)]
    rollout_threads: usize,

    /// Print full structured JSON report to stdout instead of formatted tables.
    #[arg(long)]
    json: bool,

    /// Write structured JSON report to this path (can be combined with table stdout).
    #[arg(long)]
    json_out: Option<PathBuf>,

    /// Suppress progress logging on stderr.
    #[arg(long)]
    quiet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Early,
    Mid,
    Late,
    Endgame,
}

impl Phase {
    fn from_turn(turn: u32) -> Self {
        match turn {
            0..=60 => Self::Early,
            61..=140 => Self::Mid,
            141..=250 => Self::Late,
            _ => Self::Endgame,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Early => "early",
            Self::Mid => "mid",
            Self::Late => "late",
            Self::Endgame => "endgame",
        }
    }

    fn turn_range(self) -> &'static str {
        match self {
            Self::Early => "T1-T60",
            Self::Mid => "T61-T140",
            Self::Late => "T141-T250",
            Self::Endgame => "T251+",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Early => 0,
            Self::Mid => 1,
            Self::Late => 2,
            Self::Endgame => 3,
        }
    }

    const ALL: [Phase; 4] = [Phase::Early, Phase::Mid, Phase::Late, Phase::Endgame];
}

#[derive(Clone, Debug, Default)]
struct SampleBucket {
    single_seat_plan_ms: Vec<f64>,
    whole_lobby_plan_ms: Vec<f64>,
    resolve_turn_ms: Vec<f64>,
    whole_lobby_total_ms: Vec<f64>,
}

impl SampleBucket {
    fn extend_from(&mut self, other: &SampleBucket) {
        self.single_seat_plan_ms
            .extend_from_slice(&other.single_seat_plan_ms);
        self.whole_lobby_plan_ms
            .extend_from_slice(&other.whole_lobby_plan_ms);
        self.resolve_turn_ms
            .extend_from_slice(&other.resolve_turn_ms);
        self.whole_lobby_total_ms
            .extend_from_slice(&other.whole_lobby_total_ms);
    }

    fn is_empty(&self) -> bool {
        self.whole_lobby_total_ms.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct LatencyStats {
    count: usize,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
}

impl LatencyStats {
    fn from_samples(samples: &[f64]) -> Self {
        if samples.is_empty() {
            return Self {
                count: 0,
                mean_ms: 0.0,
                p50_ms: 0.0,
                p95_ms: 0.0,
                p99_ms: 0.0,
                max_ms: 0.0,
            };
        }
        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);
        let sum: f64 = sorted.iter().sum();
        let n = sorted.len();
        Self {
            count: n,
            mean_ms: sum / n as f64,
            p50_ms: nearest_rank(&sorted, 0.50),
            p95_ms: nearest_rank(&sorted, 0.95),
            p99_ms: nearest_rank(&sorted, 0.99),
            max_ms: sorted[n - 1],
        }
    }
}

fn nearest_rank(sorted: &[f64], percentile: f64) -> f64 {
    debug_assert!(!sorted.is_empty());
    let n = sorted.len();
    let rank = (percentile * n as f64).ceil() as usize;
    let idx = rank.saturating_sub(1).min(n - 1);
    sorted[idx]
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct WasmProjection {
    factor: f64,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    g4_budget_ms: f64,
    g4_pass: bool,
}

impl WasmProjection {
    fn from_native(native: &LatencyStats, factor: f64, g4_budget_ms: f64) -> Self {
        let p95_ms = native.p95_ms * factor;
        Self {
            factor,
            mean_ms: native.mean_ms * factor,
            p50_ms: native.p50_ms * factor,
            p95_ms,
            p99_ms: native.p99_ms * factor,
            max_ms: native.max_ms * factor,
            g4_budget_ms,
            g4_pass: p95_ms <= g4_budget_ms,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct PhaseMetrics {
    phase: String,
    turn_range: String,
    single_seat_plan: LatencyStats,
    whole_lobby_plan: LatencyStats,
    resolve_turn: LatencyStats,
    whole_lobby_total: LatencyStats,
    whole_lobby_total_wasm: WasmProjection,
}

impl PhaseMetrics {
    fn from_bucket(
        phase: &str,
        turn_range: &str,
        bucket: &SampleBucket,
        wasm_factor: f64,
        g4_budget_ms: f64,
    ) -> Self {
        let whole_lobby_total = LatencyStats::from_samples(&bucket.whole_lobby_total_ms);
        let whole_lobby_total_wasm =
            WasmProjection::from_native(&whole_lobby_total, wasm_factor, g4_budget_ms);
        Self {
            phase: phase.to_string(),
            turn_range: turn_range.to_string(),
            single_seat_plan: LatencyStats::from_samples(&bucket.single_seat_plan_ms),
            whole_lobby_plan: LatencyStats::from_samples(&bucket.whole_lobby_plan_ms),
            resolve_turn: LatencyStats::from_samples(&bucket.resolve_turn_ms),
            whole_lobby_total,
            whole_lobby_total_wasm,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct ThroughputMetrics {
    games: u64,
    total_turns: u64,
    avg_turns_per_game: f64,
    /// Total seconds across all N seats planning + resolve_turn (headless sim throughput).
    sim_wall_secs: f64,
    sim_turns_per_sec: f64,
    sim_games_per_min: f64,
    /// Total seconds across measured AI seats planning + resolve_turn (live lobby work).
    live_wall_secs: f64,
    live_turns_per_sec: f64,
    g3_baseline_turns_per_sec: Option<f64>,
    g3_rel_pct: Option<f64>,
    g3_pass: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
struct CellReport {
    players: usize,
    measured_ai_seats: usize,
    spec: String,
    config_label: String,
    config: SearchConfig,
    seeds: Vec<u64>,
    max_turns: u32,
    rollout_threads: usize,
    search_events_total: usize,
    state_digest: String,
    g4_all_phases_pass: bool,
    throughput: ThroughputMetrics,
    phases: Vec<PhaseMetrics>,
}

#[derive(Clone, Debug, Serialize)]
struct BenchReport {
    rules_version: u32,
    wasm_factor: f64,
    g4_budget_ms: f64,
    deals: bool,
    all_ai_seats: bool,
    rollout_threads: usize,
    cells: Vec<CellReport>,
}

fn parse_search_spec(spec: &str, players: usize) -> Result<SearchConfig, String> {
    let trimmed = spec.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "shipped" | "fast" => Ok(SearchConfig::experimental_full()),
        "in-app" | "in_app" => Ok(SearchConfig::in_app(players)),
        _ => SearchConfig::parse(trimmed),
    }
}

fn build_setup(players: usize, seed: u64, deals: bool, all_ai_seats: bool) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(players);
    setup.deals = deals;
    let mut factions = Faction::ALL;
    let mut rng = Rng::derive(seed, &[purpose::SETUP, 8]);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
    for (idx, (player, faction)) in setup.players.iter_mut().zip(factions).enumerate() {
        player.faction = faction;
        player.difficulty = AiDifficulty::Hard;
        player.is_human = !all_ai_seats && idx == 0;
    }
    setup
}

fn make_search_brain(
    faction: Faction,
    game_seed: u64,
    player: PlayerId,
    config: SearchConfig,
) -> Box<dyn Brain> {
    let hard = ScriptedBrain::with_difficulty(
        faction,
        brain_seed(game_seed, player),
        player,
        AiDifficulty::Hard,
    );
    Box::new(SearchBrain::new(hard, config))
}

struct GameRun {
    turns: u32,
    final_hash: u64,
    search_events: usize,
    sim_wall_secs: f64,
    live_wall_secs: f64,
    buckets: [SampleBucket; 4],
}

fn run_game(
    players: usize,
    seed: u64,
    max_turns: u32,
    config: SearchConfig,
    deals: bool,
    all_ai_seats: bool,
) -> GameRun {
    let setup = build_setup(players, seed, deals, all_ai_seats);
    let mut state = new_game(&setup);
    let stand_in_config = SearchConfig::experimental_full();

    let mut brains: Vec<Box<dyn Brain>> = state
        .players
        .iter()
        .map(|p| {
            let cfg = if !all_ai_seats && p.id == PlayerId(0) {
                stand_in_config
            } else {
                config
            };
            make_search_brain(p.faction, state.setup.seed, p.id, cfg)
        })
        .collect();
    let mut caches: Vec<ViewCache> = state.players.iter().map(|_| ViewCache::default()).collect();
    let mut buckets: [SampleBucket; 4] = std::array::from_fn(|_| SampleBucket::default());
    let mut turns_played = 0u32;
    let mut sim_total_ms = 0.0f64;
    let mut live_total_ms = 0.0f64;

    while !state.finished && turns_played < max_turns {
        let phase_idx = Phase::from_turn(state.turn).index();
        let bucket = &mut buckets[phase_idx];

        let t_public = Instant::now();
        let public = public_view(&state);
        let public_ms = t_public.elapsed().as_secs_f64() * 1000.0;

        let mut orders = OrderMap::new();
        let mut lobby_plan_ms = public_ms;
        let mut all_seats_plan_ms = public_ms;

        // Plan seats strictly serially to match a single WASM Worker.
        for p in state.players.iter().filter(|p| p.alive) {
            let idx = p.id.0 as usize;
            let measured = all_ai_seats || p.id != PlayerId(0);
            let t_seat = Instant::now();
            let view = player_view_cached(
                &state,
                p.id,
                &public,
                ViewDetail::Decisions,
                &mut caches[idx],
            );
            let seat_orders = brains[idx].orders(&view);
            let seat_ms = t_seat.elapsed().as_secs_f64() * 1000.0;

            all_seats_plan_ms += seat_ms;
            if measured {
                lobby_plan_ms += seat_ms;
                bucket.single_seat_plan_ms.push(seat_ms);
            }
            orders.insert(p.id, seat_orders);
        }

        let t_resolve = Instant::now();
        let (next, _events) = resolve_turn(&state, &orders);
        let resolve_ms = t_resolve.elapsed().as_secs_f64() * 1000.0;
        state = next;

        let whole_lobby_total_ms = lobby_plan_ms + resolve_ms;
        bucket.whole_lobby_plan_ms.push(lobby_plan_ms);
        bucket.resolve_turn_ms.push(resolve_ms);
        bucket.whole_lobby_total_ms.push(whole_lobby_total_ms);

        sim_total_ms += all_seats_plan_ms + resolve_ms;
        live_total_ms += whole_lobby_total_ms;
        turns_played += 1;
    }

    let search_events: usize = brains
        .iter()
        .enumerate()
        .filter(|(idx, _)| all_ai_seats || *idx != 0)
        .map(|(_, b)| b.search_events().len())
        .sum();

    GameRun {
        turns: turns_played,
        final_hash: state.hash(),
        search_events,
        sim_wall_secs: sim_total_ms / 1000.0,
        live_wall_secs: live_total_ms / 1000.0,
        buckets,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_cell(
    players: usize,
    spec: &str,
    config: SearchConfig,
    seed_start: u64,
    seeds: u64,
    max_turns: u32,
    wasm_factor: f64,
    g4_budget_ms: f64,
    deals: bool,
    all_ai_seats: bool,
    rollout_threads: usize,
    quiet: bool,
) -> CellReport {
    let mut combined: [SampleBucket; 4] = std::array::from_fn(|_| SampleBucket::default());
    let mut overall = SampleBucket::default();
    let mut total_turns = 0u64;
    let mut sim_wall_secs = 0.0f64;
    let mut live_wall_secs = 0.0f64;
    let mut search_events_total = 0usize;
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    let mut seed_list = Vec::with_capacity(seeds as usize);

    for offset in 0..seeds {
        let seed = seed_start + offset;
        seed_list.push(seed);
        if !quiet {
            eprintln!(
                "[live_latency_bench] running {players}p spec={spec} seed={seed} ({}/{seeds})...",
                offset + 1
            );
        }
        let run = run_game(players, seed, max_turns, config, deals, all_ai_seats);
        total_turns += u64::from(run.turns);
        sim_wall_secs += run.sim_wall_secs;
        live_wall_secs += run.live_wall_secs;
        search_events_total += run.search_events;
        digest =
            (digest ^ seed ^ u64::from(run.turns) ^ run.final_hash).wrapping_mul(0x0100_0000_01b3);
        for phase in Phase::ALL {
            let idx = phase.index();
            combined[idx].extend_from(&run.buckets[idx]);
            overall.extend_from(&run.buckets[idx]);
        }
    }

    let mut phases = Vec::new();
    for phase in Phase::ALL {
        let bucket = &combined[phase.index()];
        if phase == Phase::Endgame && bucket.is_empty() {
            continue;
        }
        phases.push(PhaseMetrics::from_bucket(
            phase.key(),
            phase.turn_range(),
            bucket,
            wasm_factor,
            g4_budget_ms,
        ));
    }
    let overall_range = format!("T1-T{max_turns}");
    phases.push(PhaseMetrics::from_bucket(
        "overall",
        &overall_range,
        &overall,
        wasm_factor,
        g4_budget_ms,
    ));

    let g4_all_phases_pass = phases
        .iter()
        .filter(|p| p.whole_lobby_total.count > 0)
        .all(|p| p.whole_lobby_total_wasm.g4_pass);

    let sim_turns_per_sec = if sim_wall_secs > 0.0 {
        total_turns as f64 / sim_wall_secs
    } else {
        0.0
    };
    let sim_games_per_min = if sim_wall_secs > 0.0 {
        (seeds as f64) / (sim_wall_secs / 60.0)
    } else {
        0.0
    };
    let live_turns_per_sec = if live_wall_secs > 0.0 {
        total_turns as f64 / live_wall_secs
    } else {
        0.0
    };

    CellReport {
        players,
        measured_ai_seats: if all_ai_seats {
            players
        } else {
            players.saturating_sub(1)
        },
        spec: spec.to_string(),
        config_label: config.label(),
        config,
        seeds: seed_list,
        max_turns,
        rollout_threads,
        search_events_total,
        state_digest: format!("{digest:016x}"),
        g4_all_phases_pass,
        throughput: ThroughputMetrics {
            games: seeds,
            total_turns,
            avg_turns_per_game: if seeds > 0 {
                total_turns as f64 / seeds as f64
            } else {
                0.0
            },
            sim_wall_secs,
            sim_turns_per_sec,
            sim_games_per_min,
            live_wall_secs,
            live_turns_per_sec,
            g3_baseline_turns_per_sec: None,
            g3_rel_pct: None,
            g3_pass: None,
        },
        phases,
    }
}

fn attach_g3_baselines(cells: &mut [CellReport], explicit_baseline: Option<f64>) {
    let shipped = SearchConfig::experimental_full();
    let mut per_players_baseline: std::collections::BTreeMap<usize, f64> =
        std::collections::BTreeMap::new();
    for cell in cells.iter() {
        if cell.config == shipped && cell.throughput.sim_turns_per_sec > 0.0 {
            per_players_baseline
                .entry(cell.players)
                .or_insert(cell.throughput.sim_turns_per_sec);
        }
    }
    for cell in cells.iter_mut() {
        let base = explicit_baseline.or_else(|| per_players_baseline.get(&cell.players).copied());
        if let Some(b) = base
            && b > 0.0
        {
            let pct = (cell.throughput.sim_turns_per_sec / b) * 100.0;
            cell.throughput.g3_baseline_turns_per_sec = Some(b);
            cell.throughput.g3_rel_pct = Some(pct);
            cell.throughput.g3_pass = Some(pct >= G3_MIN_RELATIVE_PCT);
        }
    }
}

fn print_report(report: &BenchReport) {
    println!(
        "=== Legatum G4 Whole-Lobby Latency & G3 Throughput Benchmark (Rules {}) ===",
        report.rules_version
    );
    println!(
        "mode={} deals={} rollout_threads={} wasm_factor={:.2}x g4_budget={:.0}ms",
        if report.all_ai_seats {
            "all-ai-seats"
        } else {
            "1-human-standin+(N-1)-ai-seats"
        },
        report.deals,
        report.rollout_threads,
        report.wasm_factor,
        report.g4_budget_ms,
    );
    println!();

    for cell in &report.cells {
        println!(
            "--- {}p ({} AI seats) | spec={} ({}) | seeds={}..={} | turns={} | search_events={} | digest={} ---",
            cell.players,
            cell.measured_ai_seats,
            cell.spec,
            cell.config_label,
            cell.seeds.first().copied().unwrap_or(0),
            cell.seeds.last().copied().unwrap_or(0),
            cell.throughput.total_turns,
            cell.search_events_total,
            cell.state_digest,
        );
        println!(
            "{:<18} {:>5} | {:>24} | {:>24} | {:>20} | {:>29} | {:>22} | {:>4}",
            "Phase",
            "Turns",
            "Single-Seat (p50/p95/mx)",
            "Lobby Plan (p50/p95/mx)",
            "Resolve (p50/p95/mx)",
            "Total Native (mn/p50/p95/p99/mx)",
            format!("Total {:.1}x WASM (p50/p95/mx)", report.wasm_factor),
            "G4"
        );
        println!("{}", "-".repeat(156));
        for p in &cell.phases {
            let s = &p.single_seat_plan;
            let l = &p.whole_lobby_plan;
            let r = &p.resolve_turn;
            let t = &p.whole_lobby_total;
            let w = &p.whole_lobby_total_wasm;
            let label = format!("{} ({})", p.phase, p.turn_range);
            let gate = if t.count == 0 {
                "N/A"
            } else if w.g4_pass {
                "PASS"
            } else {
                "FAIL"
            };
            println!(
                "{:<18} {:>5} | {:>6.1}/{:>6.1}/{:>8.1} ms | {:>6.1}/{:>6.1}/{:>8.1} ms | {:>5.2}/{:>5.2}/{:>6.2} ms | {:>5.1}/{:>5.1}/{:>6.1}/{:>6.1}/{:>6.1} | {:>6.1}/{:>6.1}/{:>7.1} ms | {:>4}",
                label,
                t.count,
                s.p50_ms,
                s.p95_ms,
                s.max_ms,
                l.p50_ms,
                l.p95_ms,
                l.max_ms,
                r.p50_ms,
                r.p95_ms,
                r.max_ms,
                t.mean_ms,
                t.p50_ms,
                t.p95_ms,
                t.p99_ms,
                t.max_ms,
                w.p50_ms,
                w.p95_ms,
                w.max_ms,
                gate,
            );
        }
        let tp = &cell.throughput;
        let g3_str = match (tp.g3_rel_pct, tp.g3_pass) {
            (Some(pct), Some(pass)) => {
                format!(" | G3={:.1}% ({})", pct, if pass { "PASS" } else { "FAIL" })
            }
            _ => String::new(),
        };
        println!(
            "Throughput: sim={:.2} turns/s ({:.2} games/min, wall={:.2}s) | live={:.2} turns/s (wall={:.2}s){}",
            tp.sim_turns_per_sec,
            tp.sim_games_per_min,
            tp.sim_wall_secs,
            tp.live_turns_per_sec,
            tp.live_wall_secs,
            g3_str,
        );
        println!();
    }

    println!(
        "=== Summary Comparison (Whole-Lobby Total Turn Time: Native & {:.1}x WASM Projection) ===",
        report.wasm_factor
    );
    println!(
        "{:<4} {:<30} | {:>16} | {:>16} | {:>16} | {:>18} | {:>8} {:>7} {:>6} {:>4}",
        "P",
        "Search Spec",
        "Early p50/p95",
        "Mid p50/p95",
        "Late p50/p95",
        "Overall WASM p95/mx",
        "Sim t/s",
        "Games/m",
        "G3%",
        "G4"
    );
    println!("{}", "-".repeat(142));
    for cell in &report.cells {
        let find = |k: &str| cell.phases.iter().find(|p| p.phase == k);
        let fmt_nat = |k: &str| match find(k) {
            Some(p) if p.whole_lobby_total.count > 0 => format!(
                "{:>6.1}/{:>7.1}ms",
                p.whole_lobby_total.p50_ms, p.whole_lobby_total.p95_ms
            ),
            _ => "       N/A      ".to_string(),
        };
        let ov_wasm = match find("overall") {
            Some(p) => format!(
                "{:>7.1}/{:>8.1}ms",
                p.whole_lobby_total_wasm.p95_ms, p.whole_lobby_total_wasm.max_ms
            ),
            None => "N/A".to_string(),
        };
        let g3 = cell
            .throughput
            .g3_rel_pct
            .map_or_else(|| "   -  ".to_string(), |v| format!("{v:>5.1}%"));
        println!(
            "{:<4} {:<30} | {:>16} | {:>16} | {:>16} | {:>18} | {:>8.2} {:>7.2} {:>6} {:>4}",
            format!("{}p", cell.players),
            cell.spec,
            fmt_nat("early"),
            fmt_nat("mid"),
            fmt_nat("late"),
            ov_wasm,
            cell.throughput.sim_turns_per_sec,
            cell.throughput.sim_games_per_min,
            g3,
            if cell.g4_all_phases_pass {
                "PASS"
            } else {
                "FAIL"
            },
        );
    }
}

fn main() {
    let cli = Cli::parse();

    for &p in &cli.players {
        if !(2..=8).contains(&p) {
            eprintln!("error: --players values must be in 2..=8, got {p}");
            std::process::exit(2);
        }
    }
    if cli.seeds == 0 {
        eprintln!("error: --seeds must be >= 1");
        std::process::exit(2);
    }
    if cli.max_turns == 0 {
        eprintln!("error: --max-turns must be >= 1");
        std::process::exit(2);
    }
    if cli.rollout_threads == 0 {
        eprintln!("error: --rollout-threads must be >= 1");
        std::process::exit(2);
    }

    // Pin the rollout pool thread count before any SearchBrain runs so timings faithfully
    // represent a single WASM Worker unless overridden with --rollout-threads.
    // SAFETY: called at process startup on the single main thread before any worker threads exist.
    unsafe {
        std::env::set_var("LEGATUM_ROLLOUT_THREADS", cli.rollout_threads.to_string());
    }

    let specs: Vec<String> = if cli.search.is_empty() {
        DEFAULT_SEARCH_SPECS
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    } else {
        cli.search.clone()
    };

    // Validate all specs upfront before running expensive simulations.
    let mut jobs: Vec<(usize, String, SearchConfig)> = Vec::new();
    for &players in &cli.players {
        for spec in &specs {
            match parse_search_spec(spec, players) {
                Ok(cfg) => jobs.push((players, spec.clone(), cfg)),
                Err(err) => {
                    eprintln!("error: invalid --search '{spec}': {err}");
                    std::process::exit(2);
                }
            }
        }
    }

    let mut cells = Vec::with_capacity(jobs.len());
    for (players, spec, cfg) in jobs {
        let cell = run_cell(
            players,
            &spec,
            cfg,
            cli.seed_start,
            cli.seeds,
            cli.max_turns,
            cli.wasm_factor,
            cli.g4_budget_ms,
            cli.deals,
            cli.all_ai_seats,
            cli.rollout_threads,
            cli.quiet,
        );
        cells.push(cell);
    }

    attach_g3_baselines(&mut cells, cli.baseline_turns_per_sec);

    let report = BenchReport {
        rules_version: RULES_VERSION,
        wasm_factor: cli.wasm_factor,
        g4_budget_ms: cli.g4_budget_ms,
        deals: cli.deals,
        all_ai_seats: cli.all_ai_seats,
        rollout_threads: cli.rollout_threads,
        cells,
    };

    if let Some(path) = &cli.json_out {
        let json = serde_json::to_string_pretty(&report).expect("serialize bench report");
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).expect("create json_out parent dir");
        }
        fs::write(path, json).expect("write json_out");
    }

    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("serialize bench report")
        );
    } else {
        print_report(&report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_search_spec_matches_shipped_hard_and_variants() {
        let shipped = SearchConfig::experimental_full();
        assert_eq!(parse_search_spec("shipped", 6).unwrap(), shipped);
        assert_eq!(parse_search_spec("fast", 8).unwrap(), shipped);
        assert_eq!(parse_search_spec("k=0,jt,vf,wp", 6).unwrap(), shipped);
        assert_eq!(
            parse_search_spec("in-app", 6).unwrap(),
            SearchConfig::in_app(6)
        );

        let short_live = parse_search_spec("k=3,h=8,d=2,r=4,jt,vf,wp,z", 6).unwrap();
        assert_eq!(short_live.candidates, 3);
        assert_eq!(short_live.horizon, 8);
        assert_eq!(short_live.samples, 2);
        assert_eq!(short_live.rollout_policy, 4);
        assert!(short_live.joint_tactics);
        assert!(short_live.value_fn);
        assert!(short_live.win_plan);
        assert!(short_live.stagger);

        let deep_jt = parse_search_spec("k=0,jt,jtb=560,vf,wp", 6).unwrap();
        assert_eq!(deep_jt.candidates, 0);
        assert!(deep_jt.joint_tactics);
        assert_eq!(deep_jt.joint_tactics_budget, 560);

        assert!(parse_search_spec("bogus_flag", 6).is_err());
    }

    #[test]
    fn phase_bucketing_matches_early_mid_late_boundaries() {
        assert_eq!(Phase::from_turn(1), Phase::Early);
        assert_eq!(Phase::from_turn(60), Phase::Early);
        assert_eq!(Phase::from_turn(61), Phase::Mid);
        assert_eq!(Phase::from_turn(140), Phase::Mid);
        assert_eq!(Phase::from_turn(141), Phase::Late);
        assert_eq!(Phase::from_turn(250), Phase::Late);
        assert_eq!(Phase::from_turn(251), Phase::Endgame);
    }

    #[test]
    fn latency_stats_and_wasm_projection_are_exact() {
        let empty = LatencyStats::from_samples(&[]);
        assert_eq!(empty.count, 0);
        assert_eq!(empty.max_ms, 0.0);

        let samples: Vec<f64> = (1..=100).rev().map(f64::from).collect();
        let stats = LatencyStats::from_samples(&samples);
        assert_eq!(stats.count, 100);
        assert!((stats.mean_ms - 50.5).abs() < 1e-9);
        assert_eq!(stats.p50_ms, 50.0);
        assert_eq!(stats.p95_ms, 95.0);
        assert_eq!(stats.p99_ms, 99.0);
        assert_eq!(stats.max_ms, 100.0);

        let pass = WasmProjection::from_native(&stats, 1.4, 2000.0);
        assert!((pass.p95_ms - 133.0).abs() < 1e-9);
        assert!(pass.g4_pass);

        let fail = WasmProjection::from_native(&stats, 1.4, 130.0);
        assert!(!fail.g4_pass);
    }

    #[test]
    fn deterministic_smoke_run_produces_identical_digest_and_valid_totals() {
        let cfg = SearchConfig::experimental_full();
        let a = run_cell(
            6,
            "k=0,jt,vf,wp",
            cfg,
            7_000_001,
            1,
            4,
            1.4,
            2000.0,
            false,
            false,
            1,
            true,
        );
        let b = run_cell(
            6,
            "k=0,jt,vf,wp",
            cfg,
            7_000_001,
            1,
            4,
            1.4,
            2000.0,
            false,
            false,
            1,
            true,
        );
        assert_eq!(a.state_digest, b.state_digest);
        assert_eq!(a.measured_ai_seats, 5);
        assert_eq!(a.throughput.total_turns, 4);

        let early = a.phases.iter().find(|p| p.phase == "early").unwrap();
        assert_eq!(early.whole_lobby_total.count, 4);
        assert_eq!(early.single_seat_plan.count, 20);
        assert!(early.whole_lobby_total.mean_ms >= early.whole_lobby_plan.mean_ms);
        assert!(early.whole_lobby_total.mean_ms >= early.resolve_turn.mean_ms);
    }
}
