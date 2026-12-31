//! G4 (projected) whole-lobby latency profiler & G3 CPU-time throughput benchmark.
//!
//! Drives deterministic 6p/8p Standard games (deals ON by default, matching `app/src/lobby.ts`)
//! through `Session::plan_ahead()` + `Session::step()` so AI seats plan strictly serially one
//! seat at a time (`AutoFire` standing orders + per-seat `public_view` / `player_view_cached`),
//! mirroring a single browser WASM Worker.
//!
//! Timings split across `early` (T1-T60), `mid` (T61-T140), `late` (T141-T250), optional
//! `endgame` (T251+), and `overall` using nearest-rank percentiles (`ceil(p * n) - 1`).
//! The `1.4x` WASM projection is labeled `G4 (projected)` (`p95 <= 2.0 s`, NOT measured WASM)
//! and reports `INCOMPLETE` (`g4_all_phases_pass: false`) unless Early, Mid, and Late all have
//! samples. G3 `PASS`/`FAIL` (`>= 95%` CPU-time turns/sec) is emitted ONLY with `--all-ai-seats`
//! and an explicit `--baseline-turns-per-sec` from a separate baseline build.
//!
//! CPU-clock availability:
//! - Process CPU time uses Unix `getrusage(RUSAGE_SELF)` (`None` on non-Unix, on `getrusage`
//!   failure, or if any game in a cell records non-positive elapsed CPU time).
//! - When CPU time is unavailable (`None`), wall timings and `G4 (projected)` stay intact, JSON
//!   serializes `null` for `cpu_secs`/`cpu_turns_per_sec`/`cpu_games_per_min`/`g3_rel_pct`/`g3_pass`,
//!   table output prints `cpu=unavailable` and `G3=unavailable (CPU clock unavailable)`, and no
//!   spurious G3 `FAIL` is emitted.
//!
//! Worker fidelity & scope:
//! - Timed: `Session::plan_ahead()` and `Session::step()`, with `session.history = None` for G3
//!   parity with `sim_bench`.
//! - Outside native timing: Web Worker `postMessage`, `end_turn`/`view(0)`/`save()` JSON
//!   serialization, archive `Recording` hashing, and WASM runtime/allocator overhead
//!   (approximated by `--wasm-factor` in `G4 (projected)`).
//! - Note: this bench uses `mimalloc` for G3 comparability with `legatum-sim`/`sim_bench`; WASM
//!   uses its own allocator and runs ~1.3-1.4x slower (reflected in `--wasm-factor`).
//!
//! Usage:
//!   cargo run --release -p legatum-sim --example live_latency_bench -- --players 6,8 --seeds 3
//!   # G3 throughput check: measure `--baseline-turns-per-sec` on the base build with identical
//!   # flags on the same quiet machine (use `--repeats 3`+ to keep CPU-time noise below 5%):
//!   cargo run --release -p legatum-sim --example live_latency_bench -- \
//!     --players 6,8 --seeds 3 --repeats 3 --all-ai-seats \
//!     --baseline-turns-per-sec 6:<base_tps>,8:<base_tps>

use clap::Parser;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, Faction, GameSetup, PlayerId, RULES_VERSION, ViewCache, ViewDetail,
    player_view_cached, public_view,
};
use legatum_wasm::session::{BrainKind, Session, brain_seed};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

const DEFAULT_SEED_START: u64 = 7_000_001;
const DEFAULT_MAX_TURNS: u32 = 250;
const DEFAULT_WARMUP_TURNS: u32 = 20;
const DEFAULT_WASM_FACTOR: f64 = 1.4;
const DEFAULT_G4_BUDGET_MS: f64 = 2000.0;
const G3_MIN_RELATIVE_PCT: f64 = 95.0;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const G4_NOTE: &str = "projected from native timings via wasm_factor; not measured in WASM";

const DEFAULT_SPECS: &[&str] = &[
    "k=0,jt,vf,wp",
    "k=3,h=8,d=2,r=4,jt,vf,wp,z",
    "k=4,h=20,d=2,r=4,jt,vf,wp,z",
];

const PHASES: [(&str, &str); 4] = [
    ("early", "T1-T60"),
    ("mid", "T61-T140"),
    ("late", "T141-T250"),
    ("endgame", "T251+"),
];

fn phase_index(turn: u32) -> usize {
    match turn {
        0..=60 => 0,
        61..=140 => 1,
        141..=250 => 2,
        _ => 3,
    }
}

#[derive(Parser, Debug, Clone)]
#[command(name = "live_latency_bench")]
struct Cli {
    /// Comma-separated player counts in 2..=8.
    #[arg(long, value_delimiter = ',', default_values_t = vec![6usize, 8usize])]
    players: Vec<usize>,
    /// Repeatable SearchConfig spec (`fast` [jtd=0], `live` [jtd=3,jta], `in-app`, or `SearchConfig::parse`).
    #[arg(long = "search")]
    search: Vec<String>,
    /// Consecutive seeds per (players, config) cell.
    #[arg(long, default_value_t = 3)]
    seeds: u64,
    /// First game seed (`seed_start..seed_start + seeds`).
    #[arg(long, default_value_t = DEFAULT_SEED_START)]
    seed_start: u64,
    /// Interleaved repeat passes over the seed schedule.
    #[arg(long, default_value_t = 1)]
    repeats: u64,
    /// Untimed warmup turns before measurement (0 disables).
    #[arg(long, default_value_t = DEFAULT_WARMUP_TURNS)]
    warmup_turns: u32,
    /// Max turns per game (250 covers Early, Mid, and Late).
    #[arg(long, default_value_t = DEFAULT_MAX_TURNS)]
    max_turns: u32,
    /// Native-to-WASM latency multiplier for G4 (projected).
    #[arg(long, default_value_t = DEFAULT_WASM_FACTOR)]
    wasm_factor: f64,
    /// G4 (projected) whole-lobby WASM p95 budget in ms.
    #[arg(long, default_value_t = DEFAULT_G4_BUDGET_MS)]
    g4_budget_ms: f64,
    /// Explicit G3 baseline CPU turns/sec from a base build with identical flags on the same
    /// machine (requires `--all-ai-seats`): scalar or `6:<base_tps>,8:<base_tps>`.
    #[arg(long)]
    baseline_turns_per_sec: Option<String>,
    /// Disable diplomatic deals (ON by default to match live games).
    #[arg(long)]
    no_deals: bool,
    /// Measure all N seats as candidate AI (required for G3 verdicts).
    #[arg(long)]
    all_ai_seats: bool,
    /// Rollout thread count (`LEGATUM_ROLLOUT_THREADS`); 1 matches a single WASM Worker.
    #[arg(long, default_value_t = 1)]
    rollout_threads: usize,
    /// Print structured JSON to stdout instead of formatted tables.
    #[arg(long)]
    json: bool,
    /// Write structured JSON report to this path.
    #[arg(long)]
    json_out: Option<PathBuf>,
    /// Suppress progress logging on stderr.
    #[arg(long)]
    quiet: bool,
}

impl Cli {
    fn deals(&self) -> bool {
        !self.no_deals
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum G4Status {
    Pass,
    Fail,
    Incomplete,
}

impl G4Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Incomplete => "INCOMPLETE",
        }
    }
}

#[derive(Clone, Debug, Default)]
struct SampleBucket {
    min_turn: Option<u32>,
    max_turn: Option<u32>,
    single_seat_plan_ms: Vec<f64>,
    whole_lobby_plan_ms: Vec<f64>,
    step_ms: Vec<f64>,
    whole_lobby_total_ms: Vec<f64>,
}

impl SampleBucket {
    fn record_turn(&mut self, turn: u32, plan_ms: f64, step_ms: f64, total_ms: f64) {
        self.min_turn = Some(self.min_turn.map_or(turn, |m| m.min(turn)));
        self.max_turn = Some(self.max_turn.map_or(turn, |m| m.max(turn)));
        self.whole_lobby_plan_ms.push(plan_ms);
        self.step_ms.push(step_ms);
        self.whole_lobby_total_ms.push(total_ms);
    }

    fn merge(&mut self, o: &Self) {
        if let Some(lo) = o.min_turn {
            self.min_turn = Some(self.min_turn.map_or(lo, |m| m.min(lo)));
        }
        if let Some(hi) = o.max_turn {
            self.max_turn = Some(self.max_turn.map_or(hi, |m| m.max(hi)));
        }
        self.single_seat_plan_ms.extend(&o.single_seat_plan_ms);
        self.whole_lobby_plan_ms.extend(&o.whole_lobby_plan_ms);
        self.step_ms.extend(&o.step_ms);
        self.whole_lobby_total_ms.extend(&o.whole_lobby_total_ms);
    }

    fn range_label(&self, fallback: &str) -> String {
        match (self.min_turn, self.max_turn) {
            (Some(lo), Some(hi)) => format!("T{lo}-T{hi}"),
            _ => fallback.into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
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
            return Self::default();
        }
        let mut s = samples.to_vec();
        s.sort_by(f64::total_cmp);
        let n = s.len();
        let rank = |p: f64| {
            s[((p * n as f64).ceil() as usize)
                .saturating_sub(1)
                .min(n - 1)]
        };
        Self {
            count: n,
            mean_ms: s.iter().sum::<f64>() / n as f64,
            p50_ms: rank(0.50),
            p95_ms: rank(0.95),
            p99_ms: rank(0.99),
            max_ms: s[n - 1],
        }
    }

    fn scaled(&self, f: f64) -> Self {
        Self {
            count: self.count,
            mean_ms: self.mean_ms * f,
            p50_ms: self.p50_ms * f,
            p95_ms: self.p95_ms * f,
            p99_ms: self.p99_ms * f,
            max_ms: self.max_ms * f,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct WasmProjection {
    factor: f64,
    g4_budget_ms: f64,
    g4_projected_status: G4Status,
    g4_projected_pass: bool,
    #[serde(flatten)]
    stats: LatencyStats,
}

impl WasmProjection {
    fn from_native(native: &LatencyStats, factor: f64, g4_budget_ms: f64) -> Self {
        let stats = native.scaled(factor);
        let status = match (stats.count > 0, stats.p95_ms <= g4_budget_ms) {
            (false, _) => G4Status::Incomplete,
            (true, true) => G4Status::Pass,
            (true, false) => G4Status::Fail,
        };
        Self {
            factor,
            g4_budget_ms,
            g4_projected_status: status,
            g4_projected_pass: status == G4Status::Pass,
            stats,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct PhaseMetrics {
    phase: String,
    turn_range: String,
    single_seat_plan: LatencyStats,
    whole_lobby_plan: LatencyStats,
    step: LatencyStats,
    whole_lobby_total: LatencyStats,
    whole_lobby_total_wasm_projected: WasmProjection,
}

impl PhaseMetrics {
    fn from_bucket(phase: &str, turn_range: String, b: &SampleBucket, opts: &Cli) -> Self {
        let total = LatencyStats::from_samples(&b.whole_lobby_total_ms);
        let proj = WasmProjection::from_native(&total, opts.wasm_factor, opts.g4_budget_ms);
        Self {
            phase: phase.into(),
            turn_range,
            single_seat_plan: LatencyStats::from_samples(&b.single_seat_plan_ms),
            whole_lobby_plan: LatencyStats::from_samples(&b.whole_lobby_plan_ms),
            step: LatencyStats::from_samples(&b.step_ms),
            whole_lobby_total: total,
            whole_lobby_total_wasm_projected: proj,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct ThroughputMetrics {
    games: u64,
    repeats: u64,
    total_turns: u64,
    avg_turns_per_game: f64,
    cpu_secs: Option<f64>,
    cpu_turns_per_sec: Option<f64>,
    cpu_games_per_min: Option<f64>,
    wall_secs: f64,
    wall_turns_per_sec: f64,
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
    search_events_per_pass: usize,
    state_digest: String,
    g4_projected_status: G4Status,
    g4_all_phases_pass: bool,
    throughput: ThroughputMetrics,
    phases: Vec<PhaseMetrics>,
}

#[derive(Clone, Debug, Serialize)]
struct BenchReport {
    rules_version: u32,
    wasm_factor: f64,
    g4_budget_ms: f64,
    g4_note: &'static str,
    deals: bool,
    all_ai_seats: bool,
    rollout_threads: usize,
    warmup_turns: u32,
    repeats: u64,
    load_avg_start: Option<[f64; 3]>,
    load_avg_end: Option<[f64; 3]>,
    cells: Vec<CellReport>,
}

fn cpu_seconds() -> Option<f64> {
    #[cfg(unix)]
    {
        // SAFETY: getrusage writes into a zeroed rusage struct we own.
        let mut u: libc::rusage = unsafe { std::mem::zeroed() };
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) } != 0 {
            return None;
        }
        let tv = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
        Some(tv(u.ru_utime) + tv(u.ru_stime))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

fn elapsed_cpu(start: Option<f64>, end: Option<f64>, stand_in: Option<f64>) -> Option<f64> {
    let dt = end? - start? - stand_in?;
    (dt.is_finite() && dt > 0.0).then_some(dt)
}

fn system_load_avg() -> Option<[f64; 3]> {
    #[cfg(unix)]
    {
        let mut loads = [0.0f64; 3];
        // SAFETY: getloadavg writes at most 3 f64s into `loads`.
        (unsafe { libc::getloadavg(loads.as_mut_ptr(), 3) } == 3).then_some(loads)
    }
    #[cfg(not(unix))]
    {
        None
    }
}

fn parse_search_spec(spec: &str, players: usize) -> Result<SearchConfig, String> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "fast" => Ok(SearchConfig::fast_normal()),
        "live" => Ok(SearchConfig::live_normal()),
        "in-app" | "in_app" => Ok(SearchConfig::in_app(players)),
        _ => SearchConfig::parse(spec.trim()),
    }
}

fn parse_pos_f64(raw: &str) -> Result<f64, String> {
    let v: f64 = raw
        .trim()
        .parse()
        .map_err(|_| format!("invalid number '{raw}'"))?;
    (v.is_finite() && v > 0.0)
        .then_some(v)
        .ok_or_else(|| format!("baseline must be finite and > 0, got '{raw}'"))
}

fn parse_baselines(
    raw: Option<&str>,
    players: &[usize],
    all_ai: bool,
) -> Result<BTreeMap<usize, f64>, String> {
    let Some(raw) = raw else {
        return Ok(BTreeMap::new());
    };
    if !all_ai {
        return Err("--baseline-turns-per-sec requires --all-ai-seats".into());
    }
    let unique: BTreeSet<usize> = players.iter().copied().collect();
    let s = raw.trim();
    if s.is_empty() {
        return Err("--baseline-turns-per-sec cannot be empty".into());
    }
    let mut out = BTreeMap::new();
    if !s.contains(':') {
        if unique.len() != 1 {
            return Err("scalar baseline requires one --players count; use P:TPS pairs".into());
        }
        out.insert(*unique.iter().next().unwrap(), parse_pos_f64(s)?);
        return Ok(out);
    }
    for entry in s.split(',') {
        let (ps, ts) = entry
            .trim()
            .split_once(':')
            .ok_or("expected P:TPS baseline")?;
        let p: usize = ps
            .trim()
            .parse()
            .map_err(|_| format!("bad player count '{ps}'"))?;
        if !(2..=8).contains(&p) {
            return Err(format!("baseline player count {p} not in 2..=8"));
        }
        if out.insert(p, parse_pos_f64(ts)?).is_some() {
            return Err(format!("duplicate baseline for {p}p"));
        }
    }
    if let Some(&p) = unique.iter().find(|p| !out.contains_key(p)) {
        return Err(format!("missing baseline for {p}p"));
    }
    Ok(out)
}

fn build_setup(players: usize, seed: u64, deals: bool, all_ai: bool) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(players);
    setup.deals = deals;
    let mut factions = Faction::ALL;
    let mut rng = Rng::derive(seed, &[purpose::SETUP, 8]);
    for i in (1..factions.len()).rev() {
        factions.swap(i, rng.range(0, i as i64) as usize);
    }
    for (idx, (p, f)) in setup.players.iter_mut().zip(factions).enumerate() {
        (p.faction, p.difficulty, p.is_human) = (f, AiDifficulty::Normal, !all_ai && idx == 0);
    }
    setup
}

fn make_brain(f: Faction, seed: u64, id: PlayerId, cfg: SearchConfig) -> Box<dyn Brain> {
    let normal = ScriptedBrain::with_difficulty(f, brain_seed(seed, id), id, AiDifficulty::Normal);
    Box::new(SearchBrain::new(normal, cfg))
}

struct GameSummary {
    turns: u32,
    final_hash: u64,
    search_events: usize,
    cpu_secs: Option<f64>,
    wall_secs: f64,
}

fn run_game(
    players: usize,
    seed: u64,
    max_turns: u32,
    cfg: SearchConfig,
    opts: &Cli,
    mut buckets: Option<&mut [SampleBucket; 4]>,
) -> GameSummary {
    let setup = build_setup(players, seed, opts.deals(), opts.all_ai_seats);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    session.history = None;

    for (id, f) in session
        .state
        .players
        .iter()
        .map(|p| (p.id, p.faction))
        .collect::<Vec<_>>()
    {
        if session.is_ai(id) {
            session.replace_brain(id, make_brain(f, setup.seed, id, cfg));
        }
    }

    // Live-lobby mode (!all_ai_seats): seat 0 is an active human stand-in played outside AI timers
    // so games progress realistically without mixing shipped Normal into candidate metrics.
    let mut stand_in = (!opts.all_ai_seats).then(|| {
        let f = session.state.player(PlayerId(0)).faction;
        let b = make_brain(
            f,
            setup.seed,
            PlayerId(0),
            SearchConfig::experimental_full(),
        );
        (b, ViewCache::default())
    });

    let (mut turns, mut wall_ms, mut stand_in_cpu) = (0u32, 0.0f64, Some(0.0f64));
    let cpu0 = cpu_seconds();
    while !session.state.finished && turns < max_turns {
        let turn = session.state.turn;
        let pi = phase_index(turn);
        let mut lobby_ms = 0.0f64;

        let any_ai = session
            .state
            .players
            .iter()
            .any(|p| p.alive && session.is_ai(p.id));
        if any_ai {
            loop {
                let t0 = Instant::now();
                let left = session.plan_ahead();
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if let Some(bs) = buckets.as_deref_mut() {
                    bs[pi].single_seat_plan_ms.push(ms);
                }
                lobby_ms += ms;
                if left == 0 {
                    break;
                }
            }
        }

        let mut orders = session.take_ai_orders();
        if let Some((brain, cache)) = stand_in.as_mut()
            && session.state.player(PlayerId(0)).alive
        {
            let c0 = cpu_seconds();
            let pv = public_view(&session.state);
            let v = player_view_cached(
                &session.state,
                PlayerId(0),
                &pv,
                ViewDetail::Decisions,
                cache,
            );
            orders.insert(PlayerId(0), brain.orders(&v));
            let c1 = cpu_seconds();
            stand_in_cpu = match (stand_in_cpu, c0, c1) {
                (Some(acc), Some(start), Some(end)) => Some(acc + (end - start).max(0.0)),
                _ => None,
            };
        }

        let t_step = Instant::now();
        let _ = session.step(&orders);
        let step_ms = t_step.elapsed().as_secs_f64() * 1000.0;
        let total_ms = lobby_ms + step_ms;
        if let Some(bs) = buckets.as_deref_mut() {
            bs[pi].record_turn(turn, lobby_ms, step_ms, total_ms);
        }
        wall_ms += total_ms;
        turns += 1;
    }

    let events = session
        .state
        .players
        .iter()
        .filter_map(|p| session.brain(p.id));
    let search_events = events.map(|b| b.search_events().len()).sum();
    GameSummary {
        turns,
        final_hash: session.state.hash(),
        search_events,
        cpu_secs: elapsed_cpu(cpu0, cpu_seconds(), stand_in_cpu),
        wall_secs: wall_ms / 1000.0,
    }
}

struct CellAcc {
    buckets: [SampleBucket; 4],
    total_turns: u64,
    cpu_secs: Option<f64>,
    wall_secs: f64,
    search_events: usize,
    pass_digests: Vec<u64>,
    seeds: Vec<u64>,
}

impl CellAcc {
    fn new(repeats: u64) -> Self {
        Self {
            buckets: Default::default(),
            total_turns: 0,
            cpu_secs: Some(0.0),
            wall_secs: 0.0,
            search_events: 0,
            pass_digests: vec![FNV_OFFSET; repeats as usize],
            seeds: Vec::new(),
        }
    }

    fn add_cpu(&mut self, dt: Option<f64>) {
        self.cpu_secs = match (self.cpu_secs, dt) {
            (Some(acc), Some(s)) if s.is_finite() && s > 0.0 => Some(acc + s),
            _ => None,
        };
    }
}

fn finish_cell(p: usize, spec: String, cfg: SearchConfig, acc: CellAcc, opts: &Cli) -> CellReport {
    let digest = acc.pass_digests[0];
    for (r, &d) in acc.pass_digests.iter().enumerate().skip(1) {
        assert_eq!(d, digest, "determinism mismatch on repeat {r}");
    }
    let mut overall = SampleBucket::default();
    for b in &acc.buckets {
        overall.merge(b);
    }
    let mut phases: Vec<_> = PHASES
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != 3 || !acc.buckets[i].whole_lobby_total_ms.is_empty())
        .map(|(i, &(k, fb))| {
            PhaseMetrics::from_bucket(k, acc.buckets[i].range_label(fb), &acc.buckets[i], opts)
        })
        .collect();
    let fb = format!("T1-T{}", opts.max_turns);
    phases.push(PhaseMetrics::from_bucket(
        "overall",
        overall.range_label(&fb),
        &overall,
        opts,
    ));

    let covered = (0..3).all(|i| !acc.buckets[i].whole_lobby_total_ms.is_empty());
    let ok = phases
        .iter()
        .filter(|ph| ph.whole_lobby_total.count > 0)
        .all(|ph| ph.whole_lobby_total_wasm_projected.g4_projected_pass);
    let status = match (ok, covered) {
        (false, _) => G4Status::Fail,
        (true, false) => G4Status::Incomplete,
        (true, true) => G4Status::Pass,
    };
    let games = opts.seeds * opts.repeats;
    let div = |n: f64, d: f64| if d > 0.0 { n / d } else { 0.0 };
    let cpu_secs = acc.cpu_secs.filter(|&s| s.is_finite() && s > 0.0);
    let cpu_turns_per_sec = cpu_secs.map(|s| acc.total_turns as f64 / s);
    let cpu_games_per_min = cpu_secs.map(|s| games as f64 / (s / 60.0));
    let seats = if opts.all_ai_seats {
        p
    } else {
        p.saturating_sub(1)
    };
    CellReport {
        players: p,
        measured_ai_seats: seats,
        spec,
        config_label: cfg.label(),
        config: cfg,
        seeds: acc.seeds,
        max_turns: opts.max_turns,
        rollout_threads: opts.rollout_threads,
        search_events_per_pass: acc.search_events,
        state_digest: format!("{digest:016x}"),
        g4_projected_status: status,
        g4_all_phases_pass: status == G4Status::Pass,
        throughput: ThroughputMetrics {
            games,
            repeats: opts.repeats,
            total_turns: acc.total_turns,
            avg_turns_per_game: div(acc.total_turns as f64, games as f64),
            cpu_secs,
            cpu_turns_per_sec,
            cpu_games_per_min,
            wall_secs: acc.wall_secs,
            wall_turns_per_sec: div(acc.total_turns as f64, acc.wall_secs),
            g3_baseline_turns_per_sec: None,
            g3_rel_pct: None,
            g3_pass: None,
        },
        phases,
    }
}

fn run_jobs(jobs: &[(usize, String, SearchConfig)], opts: &Cli) -> Vec<CellReport> {
    if opts.warmup_turns > 0
        && let Some((p, spec, cfg)) = jobs.first()
    {
        if !opts.quiet {
            eprintln!(
                "[live_latency_bench] warmup {p}p {spec} ({}t)...",
                opts.warmup_turns
            );
        }
        let _ = run_game(*p, opts.seed_start, opts.warmup_turns, *cfg, opts, None);
    }

    let mut accs: Vec<_> = (0..jobs.len())
        .map(|_| CellAcc::new(opts.repeats))
        .collect();

    // Interleave cells across (repeat, seed) rounds and rotate starting order to avoid cold-start bias.
    for repeat in 0..opts.repeats {
        for offset in 0..opts.seeds {
            let seed = opts.seed_start + offset;
            let round = (repeat * opts.seeds + offset) as usize;
            for step in 0..jobs.len() {
                let idx = (round + step) % jobs.len();
                let (p, ref spec, cfg) = jobs[idx];
                if !opts.quiet {
                    let (r, nr, s, ns) = (repeat + 1, opts.repeats, offset + 1, opts.seeds);
                    eprintln!(
                        "[live_latency_bench] {p}p {spec} seed={seed} (r{r}/{nr}, s{s}/{ns})..."
                    );
                }
                let run = run_game(
                    p,
                    seed,
                    opts.max_turns,
                    cfg,
                    opts,
                    Some(&mut accs[idx].buckets),
                );
                let a = &mut accs[idx];
                if repeat == 0 {
                    a.seeds.push(seed);
                    a.search_events += run.search_events;
                }
                a.total_turns += u64::from(run.turns);
                a.add_cpu(run.cpu_secs);
                a.wall_secs += run.wall_secs;
                let d = &mut a.pass_digests[repeat as usize];
                *d = (*d ^ seed ^ u64::from(run.turns) ^ run.final_hash).wrapping_mul(FNV_PRIME);
            }
        }
    }
    jobs.iter()
        .zip(accs)
        .map(|((p, spec, cfg), acc)| finish_cell(*p, spec.clone(), *cfg, acc, opts))
        .collect()
}

fn attach_g3_baselines(cells: &mut [CellReport], explicit: &BTreeMap<usize, f64>, all_ai: bool) {
    if !all_ai {
        for c in cells.iter_mut() {
            c.throughput.g3_baseline_turns_per_sec = None;
            c.throughput.g3_rel_pct = None;
            c.throughput.g3_pass = None;
        }
        return;
    }
    if !explicit.is_empty() {
        for c in cells.iter_mut() {
            if let Some(&b) = explicit.get(&c.players)
                && b > 0.0
            {
                c.throughput.g3_baseline_turns_per_sec = Some(b);
                if let Some(tps) = c.throughput.cpu_turns_per_sec
                    && tps.is_finite()
                    && tps > 0.0
                {
                    let pct = (tps / b) * 100.0;
                    c.throughput.g3_rel_pct = Some(pct);
                    c.throughput.g3_pass = Some(pct >= G3_MIN_RELATIVE_PCT);
                } else {
                    c.throughput.g3_rel_pct = None;
                    c.throughput.g3_pass = None;
                }
            } else {
                c.throughput.g3_baseline_turns_per_sec = None;
                c.throughput.g3_rel_pct = None;
                c.throughput.g3_pass = None;
            }
        }
        return;
    }
    // Without an explicit external baseline, emit informational relative % vs Fast Normal only (no PASS/FAIL).
    let fast_baseline = SearchConfig::fast_normal();
    let mut in_run = BTreeMap::new();
    for c in cells.iter() {
        if c.config == fast_baseline
            && let Some(tps) = c.throughput.cpu_turns_per_sec
            && tps.is_finite()
            && tps > 0.0
        {
            in_run.entry(c.players).or_insert(tps);
        }
    }
    for c in cells.iter_mut() {
        c.throughput.g3_baseline_turns_per_sec = None;
        c.throughput.g3_pass = None;
        c.throughput.g3_rel_pct = match (in_run.get(&c.players), c.throughput.cpu_turns_per_sec) {
            (Some(&b), Some(tps)) if tps.is_finite() && tps > 0.0 => Some((tps / b) * 100.0),
            _ => None,
        };
    }
}

fn fmt_trio(s: &LatencyStats, dp: usize) -> String {
    format!(
        "{:>6.dp$}/{:>6.dp$}/{:>7.dp$} ms",
        s.p50_ms, s.p95_ms, s.max_ms
    )
}

fn format_throughput_line(
    tp: &ThroughputMetrics,
    all_ai_seats: bool,
    g4_status: G4Status,
) -> String {
    let cpu = match (tp.cpu_turns_per_sec, tp.cpu_games_per_min, tp.cpu_secs) {
        (Some(tps), Some(gpm), Some(secs)) => {
            format!("cpu={tps:.2} t/s ({gpm:.2} g/m, {secs:.2}s)")
        }
        _ => "cpu=unavailable".into(),
    };
    let g3 = if !all_ai_seats {
        "G3=n/a (requires --all-ai-seats)".into()
    } else if tp.cpu_turns_per_sec.is_none() {
        "G3=unavailable (CPU clock unavailable)".into()
    } else {
        match (tp.g3_rel_pct, tp.g3_pass, tp.g3_baseline_turns_per_sec) {
            (Some(p), Some(ok), Some(b)) => format!(
                "G3={p:.1}% ({} vs {b:.2} cpu t/s)",
                if ok { "PASS" } else { "FAIL" }
            ),
            (Some(p), None, None) => {
                format!("G3 rel={p:.1}% (informational; pass --baseline-turns-per-sec)")
            }
            _ => "G3=n/a (pass --baseline-turns-per-sec)".into(),
        }
    };
    format!(
        "Throughput: {cpu} | wall={:.2} t/s ({:.2}s) | {g3} | G4 (projected)={}",
        tp.wall_turns_per_sec,
        tp.wall_secs,
        g4_status.as_str()
    )
}

fn print_report(r: &BenchReport) {
    let ld = |l: Option<[f64; 3]>| {
        l.map_or_else(|| "n/a".into(), |[a, b, c]| format!("{a:.2}/{b:.2}/{c:.2}"))
    };
    let mode = if r.all_ai_seats {
        "all-ai-seats"
    } else {
        "1-human-standin+(N-1)-ai-seats"
    };
    println!(
        "=== Legatum G4 (Projected) Latency & G3 CPU-Time Throughput (Rules {}) ===",
        r.rules_version
    );
    println!(
        "mode={mode} deals={} threads={} warmup={} repeats={} load={}->{}",
        r.deals,
        r.rollout_threads,
        r.warmup_turns,
        r.repeats,
        ld(r.load_avg_start),
        ld(r.load_avg_end)
    );
    println!(
        "G4 (projected): native * {:.2}x <= {:.0}ms p95 ({})\n",
        r.wasm_factor, r.g4_budget_ms, r.g4_note
    );

    let wasm_hdr = format!("Proj {:.1}x WASM p50/p95/mx", r.wasm_factor);
    let rule = "-".repeat(176);
    for c in &r.cells {
        let s0 = c.seeds.first().copied().unwrap_or(0);
        let s1 = c.seeds.last().copied().unwrap_or(0);
        let tp = &c.throughput;
        println!(
            "--- {}p ({} AI) | {} ({}) | seeds={s0}..={s1} (x{}) | turns={} | events={} | digest={} ---",
            c.players,
            c.measured_ai_seats,
            c.spec,
            c.config_label,
            tp.repeats,
            tp.total_turns,
            c.search_events_per_pass,
            c.state_digest
        );
        println!(
            "{:<18} {:>5} | {:>24} | {:>24} | {:>24} | {:>31} | {:>24} | {:>10}\n{rule}",
            "Phase",
            "Turns",
            "Single-Seat p50/p95/mx",
            "Lobby Plan p50/p95/mx",
            "Step p50/p95/mx",
            "Total Native p50/p95/p99/mx",
            wasm_hdr,
            "G4 (proj)"
        );
        for p in &c.phases {
            let (t, w) = (&p.whole_lobby_total, &p.whole_lobby_total_wasm_projected);
            let lbl = format!("{} ({})", p.phase, p.turn_range);
            let (s, l, st) = (
                fmt_trio(&p.single_seat_plan, 1),
                fmt_trio(&p.whole_lobby_plan, 1),
                fmt_trio(&p.step, 2),
            );
            let nat = format!(
                "{:>6.1}/{:>6.1}/{:>6.1}/{:>7.1} ms",
                t.p50_ms, t.p95_ms, t.p99_ms, t.max_ms
            );
            let (pr, g4) = (fmt_trio(&w.stats, 1), w.g4_projected_status.as_str());
            println!(
                "{lbl:<18} {:>5} | {s:>24} | {l:>24} | {st:>24} | {nat:>31} | {pr:>24} | {g4:>10}",
                t.count
            );
        }
        println!(
            "{}\n",
            format_throughput_line(tp, r.all_ai_seats, c.g4_projected_status)
        );
    }
}

fn run_cli(cli: Cli) -> Result<(), String> {
    if cli.players.iter().any(|p| !(2..=8).contains(p)) {
        return Err("--players values must be in 2..=8".into());
    }
    if cli.seeds == 0 || cli.repeats == 0 || cli.max_turns == 0 || cli.rollout_threads == 0 {
        return Err("--seeds, --repeats, --max-turns, and --rollout-threads must be >= 1".into());
    }
    if !cli.wasm_factor.is_finite() || cli.wasm_factor <= 0.0 {
        return Err("--wasm-factor must be finite and > 0".into());
    }
    if !cli.g4_budget_ms.is_finite() || cli.g4_budget_ms <= 0.0 {
        return Err("--g4-budget-ms must be finite and > 0".into());
    }
    let explicit = parse_baselines(
        cli.baseline_turns_per_sec.as_deref(),
        &cli.players,
        cli.all_ai_seats,
    )?;

    // SAFETY: called at startup on the single main thread before worker threads exist.
    unsafe { std::env::set_var("LEGATUM_ROLLOUT_THREADS", cli.rollout_threads.to_string()) };

    let specs: Vec<String> = if cli.search.is_empty() {
        DEFAULT_SPECS.iter().map(|s| (*s).into()).collect()
    } else {
        cli.search.clone()
    };
    let mut seen = BTreeSet::new();
    let mut jobs = Vec::new();
    for &p in &cli.players {
        if seen.insert(p) {
            for spec in &specs {
                let cfg = parse_search_spec(spec, p)
                    .map_err(|e| format!("bad --search '{spec}': {e}"))?;
                jobs.push((p, spec.clone(), cfg));
            }
        }
    }

    let load_avg_start = system_load_avg();
    let mut cells = run_jobs(&jobs, &cli);
    let load_avg_end = system_load_avg();
    attach_g3_baselines(&mut cells, &explicit, cli.all_ai_seats);

    let report = BenchReport {
        rules_version: RULES_VERSION,
        wasm_factor: cli.wasm_factor,
        g4_budget_ms: cli.g4_budget_ms,
        g4_note: G4_NOTE,
        deals: cli.deals(),
        all_ai_seats: cli.all_ai_seats,
        rollout_threads: cli.rollout_threads,
        warmup_turns: cli.warmup_turns,
        repeats: cli.repeats,
        load_avg_start,
        load_avg_end,
        cells,
    };

    if cli.json || cli.json_out.is_some() {
        let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        if let Some(path) = &cli.json_out {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(path, &json).map_err(|e| e.to_string())?;
        }
        if cli.json {
            println!("{json}");
            return Ok(());
        }
    }
    print_report(&report);
    Ok(())
}

fn main() {
    if let Err(err) = run_cli(Cli::parse()) {
        eprintln!("error: {err}");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cli(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("bench").chain(args.iter().copied())).unwrap()
    }

    fn smoke_cli(max_turns: u32, repeats: u64, all_ai: bool) -> Cli {
        let mut cli = test_cli(&["--seeds=1", "--warmup-turns=0", "--quiet"]);
        (cli.max_turns, cli.repeats, cli.all_ai_seats) = (max_turns, repeats, all_ai);
        cli
    }

    #[test]
    fn cli_defaults_and_specs_and_baselines() {
        let cli = test_cli(&[]);
        assert_eq!(cli.max_turns, 250);
        assert!(cli.deals() && !cli.all_ai_seats);
        assert!(!test_cli(&["--no-deals"]).deals());

        let fast = SearchConfig::fast_normal();
        assert_eq!(parse_search_spec("fast", 8).unwrap(), fast);
        assert_eq!(
            parse_search_spec("live", 6).unwrap(),
            SearchConfig::live_normal()
        );
        assert_eq!(parse_search_spec("k=0,jt,vf,wp", 6).unwrap(), fast);
        assert!(parse_search_spec("shipped", 6).is_err());
        assert_eq!(
            parse_search_spec("in-app", 6).unwrap(),
            SearchConfig::in_app(6)
        );
        let live = parse_search_spec("k=3,h=8,d=2,r=4,jt,vf,wp,z", 6).unwrap();
        assert_eq!((live.candidates, live.horizon, live.stagger), (3, 8, true));
        assert!(parse_search_spec("bogus_flag", 6).is_err());

        assert!(parse_baselines(None, &[6, 8], false).unwrap().is_empty());
        assert!(parse_baselines(Some("137.0"), &[6], false).is_err());
        assert!(parse_baselines(Some("6:137.0,8:110.0"), &[6, 8], false).is_err());
        let one = parse_baselines(Some("137.0"), &[6], true).unwrap();
        assert_eq!(one[&6], 137.0);
        assert!(parse_baselines(Some("137.0"), &[6, 8], true).is_err());
        let two = parse_baselines(Some("6:137.0,8:110.0"), &[6, 8], true).unwrap();
        assert_eq!((two[&6], two[&8]), (137.0, 110.0));
        assert!(parse_baselines(Some("6:137.0"), &[6, 8], true).is_err());
        assert!(parse_baselines(Some("6:137.0,6:120.0"), &[6], true).is_err());
        assert!(parse_baselines(Some("6:0"), &[6], true).is_err());
    }

    #[test]
    fn phase_bucketing_and_wasm_projection() {
        for (t, expected) in [
            (1, 0),
            (60, 0),
            (61, 1),
            (140, 1),
            (141, 2),
            (250, 2),
            (251, 3),
        ] {
            assert_eq!(phase_index(t), expected);
        }
        let empty = WasmProjection::from_native(&LatencyStats::from_samples(&[]), 1.4, 2000.0);
        assert_eq!(empty.g4_projected_status, G4Status::Incomplete);
        assert!(!empty.g4_projected_pass);

        let samples: Vec<f64> = (1..=100).rev().map(f64::from).collect();
        let s = LatencyStats::from_samples(&samples);
        assert_eq!(s.count, 100);
        assert_eq!(
            [s.p50_ms, s.p95_ms, s.p99_ms, s.max_ms],
            [50.0, 95.0, 99.0, 100.0]
        );
        let pass = WasmProjection::from_native(&s, 1.4, 2000.0);
        let fail = WasmProjection::from_native(&s, 1.4, 130.0);
        assert_eq!(
            (pass.g4_projected_status, fail.g4_projected_status),
            (G4Status::Pass, G4Status::Fail)
        );
    }

    #[test]
    fn short_run_determinism_actual_range_and_g3_g4_gates() {
        let jobs = vec![(6, "k=0,jt,vf,wp".into(), SearchConfig::experimental_full())];
        let opts = smoke_cli(4, 2, false);
        let (a, b) = (&run_jobs(&jobs, &opts)[0], &run_jobs(&jobs, &opts)[0]);
        assert_eq!(a.state_digest, b.state_digest);
        assert_eq!((a.measured_ai_seats, a.throughput.total_turns), (5, 8));
        assert_eq!(a.g4_projected_status, G4Status::Incomplete);
        assert!(!a.g4_all_phases_pass);

        let early = a.phases.iter().find(|p| p.phase == "early").unwrap();
        assert_eq!(early.turn_range, "T1-T4");
        assert_eq!(early.whole_lobby_total.count, 8);
        assert_eq!(early.single_seat_plan.count, 40);
        let late = a.phases.iter().find(|p| p.phase == "late").unwrap();
        assert_eq!(late.whole_lobby_total.count, 0);
        assert_eq!(
            late.whole_lobby_total_wasm_projected.g4_projected_status,
            G4Status::Incomplete
        );

        let mut live = run_jobs(&jobs, &smoke_cli(3, 1, false));
        assert!(live[0].throughput.wall_secs > 0.0 && live[0].throughput.wall_turns_per_sec > 0.0);
        attach_g3_baselines(&mut live, &BTreeMap::new(), false);
        assert_eq!(live[0].throughput.g3_rel_pct, None);
        assert_eq!(live[0].throughput.g3_pass, None);
    }

    fn synthetic_cell(players: usize, cfg: SearchConfig, cpu_tps: Option<f64>) -> CellReport {
        let total_turns = 100;
        let cpu_secs = cpu_tps.map(|tps| total_turns as f64 / tps);
        CellReport {
            players,
            measured_ai_seats: players,
            spec: cfg.label(),
            config_label: cfg.label(),
            config: cfg,
            seeds: vec![1],
            max_turns: 100,
            rollout_threads: 1,
            search_events_per_pass: 0,
            state_digest: "0000000000000000".into(),
            g4_projected_status: G4Status::Pass,
            g4_all_phases_pass: true,
            throughput: ThroughputMetrics {
                games: 1,
                repeats: 1,
                total_turns,
                avg_turns_per_game: 100.0,
                cpu_secs,
                cpu_turns_per_sec: cpu_tps,
                cpu_games_per_min: cpu_secs.map(|s| 60.0 / s),
                wall_secs: 2.0,
                wall_turns_per_sec: 50.0,
                g3_baseline_turns_per_sec: None,
                g3_rel_pct: None,
                g3_pass: None,
            },
            phases: Vec::new(),
        }
    }

    #[test]
    fn cpu_clock_unavailable_and_g3_boundary_verdicts() {
        assert_eq!(elapsed_cpu(Some(1.0), Some(2.5), Some(0.5)), Some(1.0));
        assert_eq!(elapsed_cpu(None, Some(2.5), Some(0.0)), None);
        assert_eq!(elapsed_cpu(Some(1.0), None, Some(0.0)), None);
        assert_eq!(elapsed_cpu(Some(1.0), Some(1.0), Some(0.0)), None);
        assert_eq!(elapsed_cpu(Some(1.0), Some(2.0), Some(1.5)), None);
        assert_eq!(elapsed_cpu(Some(1.0), Some(2.0), None), None);

        // Missing or non-positive CPU on any game invalidates the cell's CPU metrics but keeps wall.
        let mut acc = CellAcc::new(1);
        acc.total_turns = 20;
        acc.wall_secs = 0.5;
        acc.add_cpu(Some(0.25));
        acc.add_cpu(None);
        acc.add_cpu(Some(0.25));
        let cell = finish_cell(
            6,
            "shipped".into(),
            SearchConfig::experimental_full(),
            acc,
            &smoke_cli(10, 1, true),
        );
        assert_eq!(cell.throughput.cpu_secs, None);
        assert_eq!(cell.throughput.cpu_turns_per_sec, None);
        assert_eq!(cell.throughput.cpu_games_per_min, None);
        assert_eq!(cell.throughput.wall_secs, 0.5);
        assert_eq!(cell.throughput.wall_turns_per_sec, 40.0);

        // Unavailable CPU suppresses G3 PASS/FAIL even with an explicit positive baseline.
        let shipped = SearchConfig::experimental_full();
        let mut unavailable = vec![synthetic_cell(6, shipped, None)];
        attach_g3_baselines(&mut unavailable, &BTreeMap::from([(6, 100.0)]), true);
        let tp = &unavailable[0].throughput;
        assert_eq!(tp.g3_baseline_turns_per_sec, Some(100.0));
        assert_eq!(tp.g3_rel_pct, None);
        assert_eq!(tp.g3_pass, None);
        assert_eq!((tp.wall_secs, tp.wall_turns_per_sec), (2.0, 50.0));
        let line = format_throughput_line(tp, true, G4Status::Pass);
        assert!(line.contains("cpu=unavailable"), "{line}");
        assert!(
            line.contains("G3=unavailable (CPU clock unavailable)"),
            "{line}"
        );
        assert!(line.contains("wall=50.00 t/s (2.00s)"), "{line}");
        assert!(!line.contains("FAIL"), "{line}");

        // Exact 95.00% G3 boundary independent of host timing/OS.
        let candidate = parse_search_spec("k=3,h=8,d=2,r=4,jt,vf,wp,z", 6).unwrap();
        let mut boundary = vec![
            synthetic_cell(6, shipped, Some(94.99)),
            synthetic_cell(6, candidate, Some(95.00)),
        ];
        attach_g3_baselines(&mut boundary, &BTreeMap::from([(6, 100.0)]), true);
        assert_eq!(boundary[0].throughput.g3_pass, Some(false));
        assert_eq!(boundary[1].throughput.g3_pass, Some(true));
        assert!((boundary[0].throughput.g3_rel_pct.unwrap() - 94.99).abs() < 1e-9);
        assert!((boundary[1].throughput.g3_rel_pct.unwrap() - 95.00).abs() < 1e-9);

        // In-run comparison (no explicit baseline) emits informational ratio only, and skips None.
        let mut in_run = vec![
            synthetic_cell(6, shipped, Some(100.0)),
            synthetic_cell(6, candidate, Some(95.0)),
            synthetic_cell(6, candidate, None),
        ];
        attach_g3_baselines(&mut in_run, &BTreeMap::new(), true);
        assert_eq!(in_run[0].throughput.g3_rel_pct, Some(100.0));
        assert_eq!(in_run[0].throughput.g3_pass, None);
        assert_eq!(in_run[1].throughput.g3_rel_pct, Some(95.0));
        assert_eq!(in_run[1].throughput.g3_pass, None);
        assert_eq!(in_run[2].throughput.g3_rel_pct, None);
        assert_eq!(in_run[2].throughput.g3_pass, None);

        // Without --all-ai-seats, G3 is always suppressed.
        attach_g3_baselines(&mut boundary, &BTreeMap::from([(6, 100.0)]), false);
        assert_eq!(boundary[0].throughput.g3_rel_pct, None);
        assert_eq!(boundary[0].throughput.g3_pass, None);
    }
}
