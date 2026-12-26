//! G5 Human-Offense & Human-Defense Benchmark Harness (Consensus RFC Gate G5).
//!
//! Automated Rules-166+ benchmark evaluating candidate Hard AI on real human early/mid-war
//! positions loaded from local private tapes (`--tapes-dir` / `--tape`, NEVER committed to Git):
//!
//! 1. **AI Offense (Timing-Attack Suite):** Starting from real human early/mid-war positions with
//!    exact `Session`-warmed `OpponentMemory`, `initial_hash` + every `turn.hash` verified = 0
//!    mismatches, and exact shipped Hard (`SearchBrain(experimental_full())`), measures target
//!    capture rate by T+20 (`cap20`), T+20 retention (`ret20`), and natural-end (`T500`) attacker
//!    win rate (`atk_win`). Gate: `>= +15 pp` capture AND retention gain over baseline Hard.
//! 2. **AI Defense (Anti-Rush Suite):** Starting from those same human rush positions, puts a
//!    committed aggressive rusher (`OperationKind::Pin` and/or `OperationKind::Strike`) in the
//!    aggressor seat and candidate Hard in the defender seat. Gate: `>= 30%` relative reduction in
//!    successful rushes (`ret20`) AND higher natural-end (`T500`) defender survival/win rate.
//! 3. **Paired Diff Mode (`--baseline-json` vs `--candidate-json` or `--compare-params`):** Emits
//!    JSON + Markdown tables with exact game-clustered 95% CIs (Student-t across distinct games),
//!    explicit `G5_OFFENSE_PASS` / `G5_DEFENSE_PASS`, unfinished game count (`T500`), and
//!    wartime-only idle Settler telemetry.
//! 4. **Self-Test (`--self-test`):** Verifies 6-player uninterrupted `Session` parity (orders,
//!    `OpponentMemory`, state hash, and tape-replay warmup), corrupted hash rejection, and zero
//!    panics on synthetic self-play positions (works with zero local private tapes).

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

use clap::{Parser, ValueEnum};
use legatum_ai::operation::{Operation, OperationKind};
use legatum_ai::plan::PlanKind;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{AiParams, Brain, OpponentMemory, ScriptedBrain};
use legatum_core::events::Defender;
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, CityId, Event, Faction, GameSetup, GameState, Hex, Order, PlayerId, TeamId,
    UnitId, UnitKind, ViewCache, ViewDetail, data, player_view, player_view_cached, public_view,
    resolve_turn, try_new_game,
};
use legatum_wasm::session::{BrainKind, OrderMap, Session, brain_seed};
use legatum_wasm::tape::{Tape, parse_hash};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Consensus RFC G5 Offense gate threshold: >= +15 pp (+0.15) capture and retention gain.
const G5_OFFENSE_PP_THRESHOLD: f64 = 0.15;
/// Consensus RFC G5 Defense gate threshold: >= 30% (0.30) relative drop in retained rushes.
const G5_DEFENSE_REL_REDUCTION_THRESHOLD: f64 = 0.30;
/// Minimum turns between two extracted wars against the same defender in one tape.
const MIN_SAME_DEFENDER_GAP_TURNS: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SuiteMode {
    Offense,
    Defense,
    Both,
}

impl SuiteMode {
    fn run_offense(self) -> bool {
        matches!(self, Self::Offense | Self::Both)
    }

    fn run_defense(self) -> bool {
        matches!(self, Self::Defense | Self::Both)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RusherMode {
    Pin,
    Strike,
    Both,
}

impl RusherMode {
    fn arms(self) -> Vec<BenchArm> {
        match self {
            Self::Pin => vec![BenchArm::DefensePin],
            Self::Strike => vec![BenchArm::DefenseStrike],
            Self::Both => vec![BenchArm::DefensePin, BenchArm::DefenseStrike],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum BenchArm {
    Offense,
    DefensePin,
    DefenseStrike,
}

impl BenchArm {
    fn is_defense(self) -> bool {
        matches!(self, Self::DefensePin | Self::DefenseStrike)
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "g5_human_bench",
    about = "G5 Human-Offense & Human-Defense Benchmark Harness (Rules-166+)"
)]
struct Cli {
    /// Run built-in 6p Session parity, corrupted-hash rejection, and synthetic end-to-end self-test.
    #[arg(long)]
    self_test: bool,

    /// Path to a single tape JSON file (repeatable).
    #[arg(long = "tape")]
    tapes: Vec<PathBuf>,

    /// Directory containing local tape JSON files (repeatable, scanned in sorted order).
    #[arg(long = "tapes-dir")]
    tapes_dirs: Vec<PathBuf>,

    /// Optional JSON manifest pinning explicit positions to evaluate.
    #[arg(long)]
    positions_manifest: Option<PathBuf>,

    /// Write extracted position metadata (no raw orders) to a JSON file.
    #[arg(long)]
    dump_positions: Option<PathBuf>,

    /// Which benchmark suite(s) to run.
    #[arg(long, value_enum, default_value_t = SuiteMode::Both)]
    suite: SuiteMode,

    /// Committed aggressive rusher mode(s) for the Defense suite.
    #[arg(long, value_enum, default_value_t = RusherMode::Both)]
    rusher: RusherMode,

    /// Number of paired brain-seed salts per position (salt 0 uses exact Session brain_seed).
    #[arg(long, default_value_t = 4)]
    salts: u32,

    /// Starting salt index.
    #[arg(long, default_value_t = 0)]
    salt_start: u64,

    /// Natural-end turn cap (default 500 = game default).
    #[arg(long, default_value_t = 500)]
    max_turn: u32,

    /// Capture, retention, and wartime Settler window length in turns (default T+20).
    #[arg(long, default_value_t = 20)]
    war_window: u32,

    /// Committed rusher operation budget in turns.
    #[arg(long, default_value_t = 20)]
    op_turns: u32,

    /// Committed Strike rusher roster radius in hexes.
    #[arg(long, default_value_t = 18)]
    op_radius: i32,

    /// Earliest human war-declaration turn to auto-extract.
    #[arg(long, default_value_t = 10)]
    min_branch_turn: u32,

    /// Latest human war-declaration turn to auto-extract.
    #[arg(long, default_value_t = 100)]
    max_branch_turn: u32,

    /// Minimum attacker land combat units required at branch turn for auto-extraction.
    #[arg(long, default_value_t = 3)]
    min_mil: usize,

    /// Maximum positions auto-extracted from any single distinct game.
    #[arg(long, default_value_t = 3)]
    max_positions_per_game: usize,

    /// Optional AiParams JSON file for the candidate seat.
    #[arg(long)]
    ai_params: Option<PathBuf>,

    /// Optional SearchConfig spec for the candidate seat (defaults to experimental_full()).
    #[arg(long)]
    search: Option<String>,

    /// Apply candidate --ai-params / --search to all non-rusher seats (default: candidate seat only).
    #[arg(long)]
    all_seats: bool,

    /// Label for this benchmark report.
    #[arg(long, default_value = "shipped-hard")]
    label: String,

    /// Write full structured JSON output (run report or paired diff) to this path.
    #[arg(long)]
    json_out: Option<PathBuf>,

    /// Write Markdown report to this path (also printed to stdout).
    #[arg(long)]
    md_out: Option<PathBuf>,

    /// Paired diff mode: baseline JSON report generated by a prior run.
    #[arg(long)]
    baseline_json: Option<PathBuf>,

    /// Paired diff mode: candidate JSON report generated by a prior run.
    #[arg(long)]
    candidate_json: Option<PathBuf>,

    /// Built-in paired comparison: run stock baseline and this candidate AiParams JSON in one pass.
    #[arg(long)]
    compare_params: Option<PathBuf>,

    /// Emit a self-comparison paired diff section alongside a single run report.
    #[arg(long)]
    self_compare: bool,

    /// Optional Rayon worker thread count override.
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Clone, Debug)]
struct BrainSpec {
    label: String,
    params: Option<AiParams>,
    search: SearchConfig,
}

impl BrainSpec {
    fn shipped_hard() -> Self {
        Self {
            label: "shipped-hard".into(),
            params: None,
            search: SearchConfig::experimental_full(),
        }
    }
}

#[derive(Clone, Debug)]
struct EvalConfig {
    suite: SuiteMode,
    rusher: RusherMode,
    salts: u32,
    salt_start: u64,
    max_turn: u32,
    war_window: u32,
    op_turns: u32,
    op_radius: i32,
    all_seats: bool,
}

#[derive(Clone, Debug)]
struct ExtractConfig {
    min_branch_turn: u32,
    max_branch_turn: u32,
    min_mil: usize,
    max_positions_per_game: usize,
    war_window: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ManifestEntry {
    source_name: String,
    branch_turn: u32,
    attacker: u8,
    defender: u8,
    target_city: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PositionMeta {
    position_id: String,
    game_id: String,
    source_name: String,
    branch_turn: u32,
    attacker: u8,
    attacker_faction: Faction,
    defender: u8,
    defender_faction: Faction,
    target_city: u32,
    target_name: String,
    target_walled: bool,
    target_visible: bool,
    target_dist: i32,
    attacker_mil: usize,
    defender_mil: usize,
    attacker_gold: i32,
    defender_gold: i32,
    player_count: usize,
    hash_mismatches: usize,
}

struct ExtractedPosition {
    meta: PositionMeta,
    state: GameState,
    memories: BTreeMap<PlayerId, OpponentMemory>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TapeReject {
    source_name: String,
    reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GameRecord {
    position_id: String,
    game_id: String,
    source_name: String,
    branch_turn: u32,
    arm: BenchArm,
    salt: u64,
    cap20: bool,
    ret20: bool,
    def_lost_target_20: bool,
    city_hits_20: u32,
    war_turns_20: u32,
    atk_upgrades_20: u32,
    def_upgrades_20: u32,
    def_buys_20: u32,
    def_idle_settler_war: u32,
    def_idle_settler_any_war: u32,
    def_idle_settler_peace: u32,
    atk_idle_settler_war: u32,
    atk_cities_20: u32,
    def_cities_20: u32,
    def_alive_20: bool,
    atk_win: bool,
    def_win: bool,
    atk_alive_end: bool,
    def_alive_end: bool,
    unfinished: bool,
    end_turn: u32,
    winner_team: Option<u8>,
}

/// Game-clustered mean and exact Student-t 95% confidence interval.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct ClusterCi {
    mean: f64,
    se: Option<f64>,
    ci_lo: Option<f64>,
    ci_hi: Option<f64>,
    n_obs: usize,
    n_clusters: usize,
    df: usize,
    t_crit: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SuiteSummary {
    n_games: usize,
    n_positions: usize,
    n_distinct_games: usize,
    unfinished_games: usize,
    mean_end_turn: f64,
    cap20: ClusterCi,
    ret20: ClusterCi,
    def_lost_target_20: ClusterCi,
    atk_win: ClusterCi,
    def_win: ClusterCi,
    def_alive_end: ClusterCi,
    city_hits_20: ClusterCi,
    def_idle_settler_war: ClusterCi,
    def_idle_settler_any_war: ClusterCi,
    def_idle_settler_peace: ClusterCi,
    atk_idle_settler_war: ClusterCi,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PositionSummary {
    meta: PositionMeta,
    offense: Option<ArmPositionStats>,
    defense_pin: Option<ArmPositionStats>,
    defense_strike: Option<ArmPositionStats>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ArmPositionStats {
    n_salts: usize,
    cap20_rate: f64,
    ret20_rate: f64,
    atk_win_rate: f64,
    def_win_rate: f64,
    def_alive_end_rate: f64,
    unfinished: usize,
    mean_end_turn: f64,
    mean_city_hits_20: f64,
    mean_def_idle_settler_war: f64,
    mean_def_idle_settler_peace: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BenchReport {
    schema_version: u32,
    rules_version: u32,
    label: String,
    search_label: String,
    all_seats: bool,
    suite: SuiteMode,
    rusher: RusherMode,
    salts: u32,
    salt_start: u64,
    max_turn: u32,
    war_window: u32,
    tapes_verified: usize,
    tapes_rejected: Vec<TapeReject>,
    positions: Vec<PositionMeta>,
    offense_summary: Option<SuiteSummary>,
    defense_summary: Option<SuiteSummary>,
    defense_pin_summary: Option<SuiteSummary>,
    defense_strike_summary: Option<SuiteSummary>,
    per_position: Vec<PositionSummary>,
    records: Vec<GameRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MetricDiff {
    baseline: f64,
    candidate: f64,
    delta: ClusterCi,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct OffenseDiffSummary {
    n_pairs: usize,
    n_positions: usize,
    n_distinct_games: usize,
    baseline_unfinished: usize,
    candidate_unfinished: usize,
    cap20: MetricDiff,
    ret20: MetricDiff,
    atk_win: MetricDiff,
    city_hits_20: MetricDiff,
    atk_idle_settler_war: MetricDiff,
    def_idle_settler_war: MetricDiff,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DefenseDiffSummary {
    n_pairs: usize,
    n_positions: usize,
    n_distinct_games: usize,
    baseline_unfinished: usize,
    candidate_unfinished: usize,
    cap20: MetricDiff,
    ret20: MetricDiff,
    /// Relative reduction in successful rushes: (base_ret20 - cand_ret20) / base_ret20.
    ret20_rel_reduction: Option<ClusterCi>,
    def_win: MetricDiff,
    def_alive_end: MetricDiff,
    def_idle_settler_war: MetricDiff,
    def_idle_settler_any_war: MetricDiff,
    def_idle_settler_peace: MetricDiff,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GateVerdict {
    g5_offense_pass: bool,
    g5_defense_pass: bool,
    g5_overall_pass: bool,
    offense_checks: Vec<String>,
    defense_checks: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PairedDiffReport {
    schema_version: u32,
    rules_version: u32,
    baseline_label: String,
    candidate_label: String,
    unmatched_baseline_records: usize,
    unmatched_candidate_records: usize,
    offense: Option<OffenseDiffSummary>,
    defense: Option<DefenseDiffSummary>,
    defense_pin: Option<DefenseDiffSummary>,
    defense_strike: Option<DefenseDiffSummary>,
    gates: GateVerdict,
}

// ============================================================================
// Tape loading, strict hash verification, and Session-parity warmup
// ============================================================================

/// Load a `Tape` from raw tape JSON, wrapped `{"tape": ...}`, archived recording, or `.legatum` save.
fn load_tape_from_str(raw: &str) -> Result<Tape, String> {
    let value: Value = serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {e}"))?;
    if value.get("version").is_some() && value.get("turns").is_some() {
        return Tape::from_json(raw);
    }
    if let Some(tape_val) = value.get("tape") {
        let s = match tape_val {
            Value::String(text) => text.clone(),
            other => serde_json::to_string(other).map_err(|e| format!("serialize tape: {e}"))?,
        };
        return Tape::from_json(&s);
    }
    if let Some(tape_val) = value.pointer("/archive/tape") {
        let s =
            serde_json::to_string(tape_val).map_err(|e| format!("serialize archive tape: {e}"))?;
        return Tape::from_json(&s);
    }
    if let Some(game_str) = value.get("game").and_then(Value::as_str) {
        let game_val: Value =
            serde_json::from_str(game_str).map_err(|e| format!("invalid save game JSON: {e}"))?;
        if let Some(tape_val) = game_val.pointer("/archive/tape") {
            let s =
                serde_json::to_string(tape_val).map_err(|e| format!("serialize save tape: {e}"))?;
            return Tape::from_json(&s);
        }
    }
    Err("unrecognized tape/archive JSON envelope".into())
}

fn load_tape_from_path(path: &Path) -> Result<Tape, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("read error: {e}"))?;
    load_tape_from_str(&raw)
}

/// Strictly verify `initial_hash` and EVERY `turn.hash` in the tape (0 mismatches allowed).
fn verify_tape_hashes(tape: &Tape) -> Result<(), String> {
    let mut state = try_new_game(&tape.setup)?;
    let got_initial = state.hash();
    if got_initial != tape.initial_hash {
        return Err(format!(
            "initial_hash mismatch: expected {}, got {}",
            tape.initial_hash, got_initial
        ));
    }
    for (idx, turn) in tape.turns.iter().enumerate() {
        if state.turn != turn.turn {
            return Err(format!(
                "turn index {idx}: state.turn={} != tape.turn={}",
                state.turn, turn.turn
            ));
        }
        let expected = parse_hash(&turn.hash)?;
        state = resolve_turn(&state, &turn.orders).0;
        let got = state.hash();
        if got != expected {
            return Err(format!(
                "turn {} hash mismatch: expected {}, got {}",
                turn.turn, expected, got
            ));
        }
    }
    Ok(())
}

fn is_land_combat_unit(kind: UnitKind) -> bool {
    kind != UnitKind::Settler
        && kind != UnitKind::Scout
        && !data::is_aircraft(kind)
        && data::unit_stats(kind).strength > 0
}

fn count_land_mil(state: &GameState, player: PlayerId) -> usize {
    state
        .units
        .values()
        .filter(|u| u.owner == player && is_land_combat_unit(u.kind))
        .count()
}

fn min_city_or_unit_dist(state: &GameState, attacker: PlayerId, target_pos: Hex) -> i32 {
    let unit_dist = state
        .units
        .values()
        .filter(|u| u.owner == attacker && is_land_combat_unit(u.kind))
        .map(|u| u.pos.distance(target_pos))
        .min();
    let city_dist = state
        .cities
        .values()
        .filter(|c| c.owner == attacker)
        .map(|c| c.pos.distance(target_pos))
        .min();
    city_dist.or(unit_dist).unwrap_or(99)
}

fn min_army_dist(state: &GameState, attacker: PlayerId, target_pos: Hex) -> i32 {
    state
        .units
        .values()
        .filter(|u| u.owner == attacker && is_land_combat_unit(u.kind))
        .map(|u| u.pos.distance(target_pos))
        .min()
        .unwrap_or(99)
}

fn seat_seed(game_seed: u64, player: PlayerId, salt: u64) -> u64 {
    if salt == 0 {
        brain_seed(game_seed, player)
    } else {
        Rng::derive(game_seed, &[purpose::AI, 0x5a17, salt, player.0 as u64]).next_u64()
    }
}

fn build_stock_search_brain(state: &GameState, player: PlayerId, seed: u64) -> SearchBrain {
    let faction = state.player(player).faction;
    let base = ScriptedBrain::with_difficulty(faction, seed, player, AiDifficulty::Hard);
    SearchBrain::new(base, SearchConfig::experimental_full())
}

fn build_seat_brain(
    state: &GameState,
    player: PlayerId,
    seed: u64,
    memory: Option<OpponentMemory>,
    spec: &BrainSpec,
    rusher_op: Option<Operation>,
) -> Box<dyn Brain> {
    let faction = state.player(player).faction;
    if let Some(op) = rusher_op {
        let mut params = AiParams::builtin();
        let ok = params.set_decision_override("operations", 1);
        debug_assert!(ok, "operations gene must exist");
        let mut base =
            ScriptedBrain::with_params(faction, seed, player, AiDifficulty::Hard, &params);
        if let Some(mem) = memory {
            base.restore_opponent_memory(mem);
        }
        base.set_operation(op);
        Box::new(SearchBrain::new(base, SearchConfig::experimental_full()))
    } else {
        let mut base = match &spec.params {
            Some(params) => {
                ScriptedBrain::with_params(faction, seed, player, AiDifficulty::Hard, params)
            }
            None => ScriptedBrain::with_difficulty(faction, seed, player, AiDifficulty::Hard),
        };
        if let Some(mem) = memory {
            base.restore_opponent_memory(mem);
        }
        Box::new(SearchBrain::new(base, spec.search))
    }
}

/// First verify every hash in `tape` (= 0 mismatches), then extract human early/mid-war positions
/// while warming up every seat's `OpponentMemory` identically to an uninterrupted `Session`.
fn extract_positions_from_tape(
    source_name: &str,
    tape: &Tape,
    extract_cfg: &ExtractConfig,
    manifest: Option<&[ManifestEntry]>,
) -> Result<Vec<ExtractedPosition>, String> {
    // 1. Strict full-tape verification (initial_hash + every turn.hash == 0 mismatches).
    verify_tape_hashes(tape)?;

    let game_id = format!("{:016x}_{:016x}", tape.setup.seed, tape.initial_hash);

    // 2. Determine which turns to inspect & record human city captures within the tape (for
    //    identifying the exact fog-explored target city a human rushed).
    let mut human_captures_by_turn: Vec<(u32, PlayerId, CityId, PlayerId)> = Vec::new();
    let mut candidate_declarations: Vec<(u32, PlayerId, TeamId)> = Vec::new();
    {
        let mut state = try_new_game(&tape.setup)?;
        for turn in &tape.turns {
            for p in state.players.iter().filter(|p| p.is_human && p.alive) {
                if let Some(orders) = turn.orders.get(&p.id) {
                    for o in orders {
                        if let Order::DeclareWar { against, .. } = o {
                            candidate_declarations.push((turn.turn, p.id, *against));
                        }
                    }
                }
            }
            let (next, events) = resolve_turn(&state, &turn.orders);
            for ev in events {
                if let Event::CityCaptured { city, from, to, .. } = ev
                    && state.player(to).is_human
                {
                    human_captures_by_turn.push((turn.turn, to, city, from));
                }
            }
            state = next;
        }
    }

    // Build target turn plan: either explicit manifest entries for this tape, or auto-extracted.
    let manifest_entries: Vec<&ManifestEntry> = manifest
        .map(|entries| {
            entries
                .iter()
                .filter(|e| e.source_name == source_name)
                .collect()
        })
        .unwrap_or_default();

    let needed_max_turn: u32 = if manifest.is_some() {
        manifest_entries
            .iter()
            .map(|e| e.branch_turn)
            .max()
            .unwrap_or(0)
    } else {
        candidate_declarations
            .iter()
            .filter(|(t, _, _)| {
                *t >= extract_cfg.min_branch_turn && *t <= extract_cfg.max_branch_turn
            })
            .map(|(t, _, _)| *t)
            .max()
            .unwrap_or(0)
    };

    if needed_max_turn == 0 {
        return Ok(Vec::new());
    }

    // 3. Single forward replay T1..=needed_max_turn with exact Session OpponentMemory warmup.
    let mut state = try_new_game(&tape.setup)?;
    let mut brains: BTreeMap<PlayerId, SearchBrain> = state
        .players
        .iter()
        .map(|p| {
            (
                p.id,
                build_stock_search_brain(&state, p.id, brain_seed(state.setup.seed, p.id)),
            )
        })
        .collect();
    let mut caches: BTreeMap<PlayerId, ViewCache> = BTreeMap::new();

    let mut extracted = Vec::new();
    let mut last_turn_per_defender: BTreeMap<(PlayerId, PlayerId), u32> = BTreeMap::new();

    for turn in &tape.turns {
        if turn.turn > needed_max_turn {
            break;
        }

        // Snapshot pre-resolution branch state if this turn is a candidate!
        let snapshot_memories = |brains: &BTreeMap<PlayerId, SearchBrain>,
                                 state: &GameState,
                                 human_seat: PlayerId|
         -> BTreeMap<PlayerId, OpponentMemory> {
            let mut out = BTreeMap::new();
            for p in &state.players {
                if let Some(mem) = brains.get(&p.id).and_then(|b| b.opponent_memory()) {
                    if p.id == human_seat || p.is_human {
                        // Preserve fog-safe OpponentAssessments observed during T1..branch_turn-1,
                        // clearing speculative AI campaign state the human didn't execute.
                        let mut clean = OpponentMemory::default();
                        clean.assessments = mem.assessments;
                        out.insert(p.id, clean);
                    } else {
                        out.insert(p.id, mem);
                    }
                }
            }
            out
        };

        if manifest.is_some() {
            for entry in manifest_entries
                .iter()
                .filter(|e| e.branch_turn == turn.turn)
            {
                let atk = PlayerId(entry.attacker);
                let def = PlayerId(entry.defender);
                let target_id = CityId(entry.target_city);
                if !state.player(atk).alive || !state.player(def).alive {
                    continue;
                }
                let view = player_view(&state, atk);
                let Some(city_v) = view.cities.iter().find(|c| c.id == target_id) else {
                    continue;
                };
                let target_dist = min_city_or_unit_dist(&state, atk, city_v.pos);
                let meta = PositionMeta {
                    position_id: format!(
                        "{}:T{}:p{}v{}:c{}",
                        source_name, turn.turn, atk.0, def.0, target_id.0
                    ),
                    game_id: game_id.clone(),
                    source_name: source_name.to_string(),
                    branch_turn: turn.turn,
                    attacker: atk.0,
                    attacker_faction: state.player(atk).faction,
                    defender: def.0,
                    defender_faction: state.player(def).faction,
                    target_city: target_id.0,
                    target_name: city_v.name.clone(),
                    target_walled: city_v.walls,
                    target_visible: city_v.visible,
                    target_dist,
                    attacker_mil: count_land_mil(&state, atk),
                    defender_mil: count_land_mil(&state, def),
                    attacker_gold: state.player(atk).gold,
                    defender_gold: state.player(def).gold,
                    player_count: state.players.len(),
                    hash_mismatches: 0,
                };
                extracted.push(ExtractedPosition {
                    meta,
                    state: state.clone(),
                    memories: snapshot_memories(&brains, &state, atk),
                });
            }
        } else if extracted.len() < extract_cfg.max_positions_per_game {
            for &(decl_turn, atk, against_team) in &candidate_declarations {
                if decl_turn != turn.turn
                    || decl_turn < extract_cfg.min_branch_turn
                    || decl_turn > extract_cfg.max_branch_turn
                {
                    continue;
                }
                if extracted.len() >= extract_cfg.max_positions_per_game {
                    break;
                }
                if !state.player(atk).alive {
                    continue;
                }
                let atk_mil = count_land_mil(&state, atk);
                if atk_mil < extract_cfg.min_mil {
                    continue;
                }
                let Some(def_player) = state
                    .players
                    .iter()
                    .find(|p| p.alive && p.team == against_team)
                else {
                    continue;
                };
                let def = def_player.id;
                if let Some(&prev_t) = last_turn_per_defender.get(&(atk, def))
                    && turn.turn.saturating_sub(prev_t) < MIN_SAME_DEFENDER_GAP_TURNS
                {
                    continue;
                }
                // Fog-safe target selection: only cities explored in attacker's PlayerView.
                let view = player_view(&state, atk);
                let known_enemy_cities: Vec<_> = view
                    .cities
                    .iter()
                    .filter(|c| state.player(c.owner).team == against_team)
                    .collect();
                if known_enemy_cities.is_empty() {
                    continue;
                }
                // Prefer the first explored city of `against_team` the human captured within
                // `war_window` turns; otherwise pick the explored city nearest the attacker's army.
                let captured_target =
                    human_captures_by_turn.iter().find_map(|&(ct, to, cid, _)| {
                        if to == atk
                            && ct >= turn.turn
                            && ct <= turn.turn.saturating_add(extract_cfg.war_window)
                        {
                            known_enemy_cities.iter().copied().find(|c| c.id == cid)
                        } else {
                            None
                        }
                    });
                let chosen = captured_target.unwrap_or_else(|| {
                    *known_enemy_cities
                        .iter()
                        .min_by_key(|c| {
                            (
                                !c.visible,
                                min_army_dist(&state, atk, c.pos),
                                min_city_or_unit_dist(&state, atk, c.pos),
                                c.id.0,
                            )
                        })
                        .expect("non-empty known_enemy_cities")
                });
                // Require active visibility or close army proximity so we don't pick blind fog wars.
                if !chosen.visible && min_army_dist(&state, atk, chosen.pos) > 8 {
                    continue;
                }
                let target_dist = min_city_or_unit_dist(&state, atk, chosen.pos);
                let meta = PositionMeta {
                    position_id: format!(
                        "{}:T{}:p{}v{}:c{}",
                        source_name, turn.turn, atk.0, def.0, chosen.id.0
                    ),
                    game_id: game_id.clone(),
                    source_name: source_name.to_string(),
                    branch_turn: turn.turn,
                    attacker: atk.0,
                    attacker_faction: state.player(atk).faction,
                    defender: def.0,
                    defender_faction: state.player(def).faction,
                    target_city: chosen.id.0,
                    target_name: chosen.name.clone(),
                    target_walled: chosen.walls,
                    target_visible: chosen.visible,
                    target_dist,
                    attacker_mil: atk_mil,
                    defender_mil: count_land_mil(&state, def),
                    attacker_gold: state.player(atk).gold,
                    defender_gold: state.player(def).gold,
                    player_count: state.players.len(),
                    hash_mismatches: 0,
                };
                last_turn_per_defender.insert((atk, def), turn.turn);
                extracted.push(ExtractedPosition {
                    meta,
                    state: state.clone(),
                    memories: snapshot_memories(&brains, &state, atk),
                });
            }
        }

        // Warm up every alive seat's SearchBrain identically to Session::plan_seats before stepping.
        if turn.turn < needed_max_turn {
            let public = public_view(&state);
            for p in state.players.iter().filter(|p| p.alive) {
                let cache = caches.entry(p.id).or_default();
                let view = player_view_cached(&state, p.id, &public, ViewDetail::Decisions, cache);
                if let Some(brain) = brains.get_mut(&p.id) {
                    let _ = brain.orders(&view);
                }
            }
            state = resolve_turn(&state, &turn.orders).0;
        }
    }

    Ok(extracted)
}

// ============================================================================
// Single-branch game simulation (Offense & Defense arms)
// ============================================================================

fn run_branch(
    pos: &ExtractedPosition,
    arm: BenchArm,
    salt: u64,
    candidate_spec: &BrainSpec,
    stock_spec: &BrainSpec,
    cfg: &EvalConfig,
) -> GameRecord {
    let mut state = pos.state.clone();
    let atk = PlayerId(pos.meta.attacker);
    let def = PlayerId(pos.meta.defender);
    let atk_team = state.player(atk).team;
    let def_team = state.player(def).team;
    let target_city = CityId(pos.meta.target_city);
    let branch_turn = pos.meta.branch_turn;
    let window_end = branch_turn.saturating_add(cfg.war_window);

    let rusher_op = match arm {
        BenchArm::Offense => None,
        BenchArm::DefensePin => Some(Operation::new(
            OperationKind::Pin {
                plan: PlanKind::Campaign {
                    against: def_team,
                    target: target_city,
                },
            },
            branch_turn,
            cfg.op_turns,
            cfg.op_radius,
        )),
        BenchArm::DefenseStrike => Some(Operation::new(
            OperationKind::Strike {
                against: def_team,
                target: target_city,
                buy: false,
            },
            branch_turn,
            cfg.op_turns,
            cfg.op_radius,
        )),
    };

    let mut brains: BTreeMap<PlayerId, Box<dyn Brain>> = BTreeMap::new();
    for p in &state.players {
        let seed = seat_seed(state.setup.seed, p.id, salt);
        let mem = pos.memories.get(&p.id).cloned();
        let (spec, op) = match arm {
            BenchArm::Offense => {
                let use_cand = cfg.all_seats || p.id == atk;
                (if use_cand { candidate_spec } else { stock_spec }, None)
            }
            BenchArm::DefensePin | BenchArm::DefenseStrike => {
                if p.id == atk {
                    (stock_spec, rusher_op.clone())
                } else {
                    let use_cand = cfg.all_seats || p.id == def;
                    (if use_cand { candidate_spec } else { stock_spec }, None)
                }
            }
        };
        brains.insert(p.id, build_seat_brain(&state, p.id, seed, mem, spec, op));
    }

    let mut caches: BTreeMap<PlayerId, ViewCache> = BTreeMap::new();

    let mut cap20 = false;
    let mut city_hits_20: u32 = 0;
    let mut war_turns_20: u32 = 0;
    let mut atk_upgrades_20: u32 = 0;
    let mut def_upgrades_20: u32 = 0;
    let mut def_buys_20: u32 = 0;
    let mut def_idle_settler_war: u32 = 0;
    let mut def_idle_settler_any_war: u32 = 0;
    let mut def_idle_settler_peace: u32 = 0;
    let mut atk_idle_settler_war: u32 = 0;

    let mut snapshot_t20: Option<(bool, bool, u32, u32, bool)> = None;

    while !state.finished && state.turn <= cfg.max_turn {
        let turn_now = state.turn;
        let in_window = turn_now < window_end;

        // Snapshot Settler positions & war state BEFORE turn resolution.
        let (def_settlers_before, atk_settlers_before, war_pair_before, def_any_war_before) =
            if in_window {
                let def_s: Vec<(UnitId, Hex)> = state
                    .units
                    .values()
                    .filter(|u| u.owner == def && u.kind == UnitKind::Settler)
                    .map(|u| (u.id, u.pos))
                    .collect();
                let atk_s: Vec<(UnitId, Hex)> = state
                    .units
                    .values()
                    .filter(|u| u.owner == atk && u.kind == UnitKind::Settler)
                    .map(|u| (u.id, u.pos))
                    .collect();
                let war_pair =
                    state.player(atk).alive && state.player(def).alive && state.at_war(atk, def);
                let def_any_war = state.player(def).alive
                    && state
                        .players
                        .iter()
                        .any(|other| other.alive && other.id != def && state.at_war(def, other.id));
                (def_s, atk_s, war_pair, def_any_war)
            } else {
                (Vec::new(), Vec::new(), false, false)
            };

        let public = public_view(&state);
        let mut orders = OrderMap::new();
        for p in state.players.iter().filter(|p| p.alive) {
            let cache = caches.entry(p.id).or_default();
            let view = player_view_cached(&state, p.id, &public, ViewDetail::Decisions, cache);
            if let Some(brain) = brains.get_mut(&p.id) {
                orders.insert(p.id, brain.orders(&view));
            }
        }

        let (next, events) = resolve_turn(&state, &orders);

        if in_window {
            if war_pair_before
                || (next.player(atk).alive && next.player(def).alive && next.at_war(atk, def))
            {
                war_turns_20 += 1;
            }
            for ev in &events {
                match ev {
                    Event::CityCaptured { city, to, .. }
                        if *city == target_city && next.player(*to).team == atk_team =>
                    {
                        cap20 = true;
                    }
                    Event::Battle {
                        attacker_owner,
                        defender: Defender::City { city, .. },
                        damage_to_defender,
                        ..
                    } if *city == target_city
                        && state.player(*attacker_owner).team == atk_team
                        && *damage_to_defender > 0 =>
                    {
                        city_hits_20 += 1;
                    }
                    Event::UnitUpgraded { owner, .. } => {
                        if *owner == atk {
                            atk_upgrades_20 += 1;
                        } else if *owner == def {
                            def_upgrades_20 += 1;
                        }
                    }
                    Event::ItemBought { owner, .. } if *owner == def => {
                        def_buys_20 += 1;
                    }
                    _ => {}
                }
            }
            // Wartime-only vs peacetime idle Settler-turns.
            let war_pair_active = war_pair_before
                || (next.player(atk).alive && next.player(def).alive && next.at_war(atk, def));
            let def_any_war_active = def_any_war_before
                || (next.player(def).alive
                    && next
                        .players
                        .iter()
                        .any(|o| o.alive && o.id != def && next.at_war(def, o.id)));

            for (uid, start_pos) in def_settlers_before {
                if let Some(u) = next.units.get(&uid)
                    && u.owner == def
                    && u.kind == UnitKind::Settler
                    && u.pos == start_pos
                {
                    if war_pair_active {
                        def_idle_settler_war += 1;
                        def_idle_settler_any_war += 1;
                    } else if def_any_war_active {
                        def_idle_settler_any_war += 1;
                    } else {
                        def_idle_settler_peace += 1;
                    }
                }
            }
            for (uid, start_pos) in atk_settlers_before {
                if let Some(u) = next.units.get(&uid)
                    && u.owner == atk
                    && u.kind == UnitKind::Settler
                    && u.pos == start_pos
                    && war_pair_active
                {
                    atk_idle_settler_war += 1;
                }
            }
        }

        state = next;

        // Capture T+20 retention snapshot right after turn `window_end - 1` resolves (state.turn == window_end).
        if snapshot_t20.is_none() && (state.turn >= window_end || state.finished) {
            let held_by_atk = state
                .cities
                .get(&target_city)
                .is_some_and(|c| state.player(c.owner).team == atk_team);
            let held_by_def = state
                .cities
                .get(&target_city)
                .is_some_and(|c| state.player(c.owner).team == def_team);
            let atk_c = state.cities.values().filter(|c| c.owner == atk).count() as u32;
            let def_c = state.cities.values().filter(|c| c.owner == def).count() as u32;
            let def_alive = state.player(def).alive;
            snapshot_t20 = Some((cap20 && held_by_atk, !held_by_def, atk_c, def_c, def_alive));
        }
    }

    let (ret20, def_lost_target_20, atk_cities_20, def_cities_20, def_alive_20) = snapshot_t20
        .unwrap_or_else(|| {
            let held_by_atk = state
                .cities
                .get(&target_city)
                .is_some_and(|c| state.player(c.owner).team == atk_team);
            let held_by_def = state
                .cities
                .get(&target_city)
                .is_some_and(|c| state.player(c.owner).team == def_team);
            let atk_c = state.cities.values().filter(|c| c.owner == atk).count() as u32;
            let def_c = state.cities.values().filter(|c| c.owner == def).count() as u32;
            (
                cap20 && held_by_atk,
                !held_by_def,
                atk_c,
                def_c,
                state.player(def).alive,
            )
        });

    let unfinished = !state.finished;
    let end_turn = if state.finished {
        state.turn.saturating_sub(1).max(branch_turn)
    } else {
        cfg.max_turn
    };

    GameRecord {
        position_id: pos.meta.position_id.clone(),
        game_id: pos.meta.game_id.clone(),
        source_name: pos.meta.source_name.clone(),
        branch_turn,
        arm,
        salt,
        cap20,
        ret20,
        def_lost_target_20,
        city_hits_20,
        war_turns_20,
        atk_upgrades_20,
        def_upgrades_20,
        def_buys_20,
        def_idle_settler_war,
        def_idle_settler_any_war,
        def_idle_settler_peace,
        atk_idle_settler_war,
        atk_cities_20,
        def_cities_20,
        def_alive_20,
        atk_win: state.winner == Some(atk_team),
        def_win: state.winner == Some(def_team),
        atk_alive_end: state.player(atk).alive,
        def_alive_end: state.player(def).alive,
        unfinished,
        end_turn,
        winner_team: state.winner.map(|t| t.0),
    }
}

// ============================================================================
// Exact game-clustered 95% confidence intervals (Student-t + delta method)
// ============================================================================

/// Exact two-sided 95% Student-t critical value t_{0.975, df}.
fn t_crit_95(df: usize) -> Option<f64> {
    if df == 0 {
        return None;
    }
    const TABLE: [f64; 30] = [
        12.706_205, // df=1
        4.302_653,  // df=2
        3.182_446,  // df=3
        2.776_445,  // df=4
        2.570_582,  // df=5
        2.446_912,  // df=6
        2.364_624,  // df=7
        2.306_004,  // df=8
        2.262_157,  // df=9
        2.228_139,  // df=10
        2.200_985,  // df=11
        2.178_813,  // df=12
        2.160_369,  // df=13
        2.144_787,  // df=14
        2.131_450,  // df=15
        2.119_905,  // df=16
        2.109_816,  // df=17
        2.100_922,  // df=18
        2.093_024,  // df=19
        2.085_963,  // df=20
        2.079_614,  // df=21
        2.073_873,  // df=22
        2.068_658,  // df=23
        2.063_899,  // df=24
        2.059_539,  // df=25
        2.055_529,  // df=26
        2.051_831,  // df=27
        2.048_407,  // df=28
        2.045_230,  // df=29
        2.042_272,  // df=30
    ];
    if df <= TABLE.len() {
        Some(TABLE[df - 1])
    } else {
        // Cornish-Fisher expansion around z_{0.975} = 1.95996398454 (error < 1e-5 for df > 30).
        let z = 1.959_963_984_540_054_f64;
        let d = df as f64;
        let z3 = z * z * z;
        let z5 = z3 * z * z;
        Some(z + (z3 + z) / (4.0 * d) + (5.0 * z5 + 16.0 * z3 + 3.0 * z) / (96.0 * d * d))
    }
}

/// Cluster-robust mean and 95% CI grouped by `game_id`.
fn cluster_ci(obs: &[(&str, f64)]) -> ClusterCi {
    let n_obs = obs.len();
    if n_obs == 0 {
        return ClusterCi {
            mean: 0.0,
            se: None,
            ci_lo: None,
            ci_hi: None,
            n_obs: 0,
            n_clusters: 0,
            df: 0,
            t_crit: None,
        };
    }
    let mut by_game: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
    let mut total_sum = 0.0;
    for &(gid, val) in obs {
        let entry = by_game.entry(gid).or_insert((0.0, 0));
        entry.0 += val;
        entry.1 += 1;
        total_sum += val;
    }
    let mean = total_sum / (n_obs as f64);
    let m = by_game.len();
    if m < 2 {
        return ClusterCi {
            mean,
            se: None,
            ci_lo: None,
            ci_hi: None,
            n_obs,
            n_clusters: m,
            df: 0,
            t_crit: None,
        };
    }
    let total_w = n_obs as f64;
    let sum_sq: f64 = by_game
        .values()
        .map(|&(sum_g, n_g)| {
            let w_g = n_g as f64;
            let bar_g = sum_g / w_g;
            let diff = w_g * (bar_g - mean);
            diff * diff
        })
        .sum();
    let df = m - 1;
    let var = (m as f64 / df as f64) * sum_sq / (total_w * total_w);
    let se = var.max(0.0).sqrt();
    let t = t_crit_95(df);
    let (ci_lo, ci_hi) = match t {
        Some(tc) => (Some(mean - tc * se), Some(mean + tc * se)),
        None => (None, None),
    };
    ClusterCi {
        mean,
        se: Some(se),
        ci_lo,
        ci_hi,
        n_obs,
        n_clusters: m,
        df,
        t_crit: t,
    }
}

/// Game-clustered delta-method 95% CI for relative reduction `(base_mean - cand_mean) / base_mean`.
fn cluster_rel_reduction_ci(pairs: &[(&str, f64, f64)]) -> Option<ClusterCi> {
    let n_obs = pairs.len();
    if n_obs == 0 {
        return None;
    }
    let mut by_game: BTreeMap<&str, (f64, f64, usize)> = BTreeMap::new();
    let mut sum_base = 0.0;
    let mut sum_cand = 0.0;
    for &(gid, base_v, cand_v) in pairs {
        let e = by_game.entry(gid).or_insert((0.0, 0.0, 0));
        e.0 += base_v;
        e.1 += cand_v;
        e.2 += 1;
        sum_base += base_v;
        sum_cand += cand_v;
    }
    let base_mean = sum_base / n_obs as f64;
    if base_mean <= 1e-12 {
        return None;
    }
    let cand_mean = sum_cand / n_obs as f64;
    let rel = (base_mean - cand_mean) / base_mean;
    let m = by_game.len();
    if m < 2 {
        return Some(ClusterCi {
            mean: rel,
            se: None,
            ci_lo: None,
            ci_hi: None,
            n_obs,
            n_clusters: m,
            df: 0,
            t_crit: None,
        });
    }
    let ratio = cand_mean / base_mean;
    let denom = base_mean * (n_obs as f64);
    let sum_u2: f64 = by_game
        .values()
        .map(|&(b_sum, c_sum, _)| {
            let u = (ratio * b_sum - c_sum) / denom;
            u * u
        })
        .sum();
    let df = m - 1;
    let var = (m as f64 / df as f64) * sum_u2;
    let se = var.max(0.0).sqrt();
    let t = t_crit_95(df);
    let (ci_lo, ci_hi) = match t {
        Some(tc) => (Some(rel - tc * se), Some(rel + tc * se)),
        None => (None, None),
    };
    Some(ClusterCi {
        mean: rel,
        se: Some(se),
        ci_lo,
        ci_hi,
        n_obs,
        n_clusters: m,
        df,
        t_crit: t,
    })
}

fn summarize_records(records: &[&GameRecord]) -> Option<SuiteSummary> {
    if records.is_empty() {
        return None;
    }
    let positions: BTreeSet<&str> = records.iter().map(|r| r.position_id.as_str()).collect();
    let games: BTreeSet<&str> = records.iter().map(|r| r.game_id.as_str()).collect();
    let unfinished_games = records.iter().filter(|r| r.unfinished).count();
    let mean_end_turn =
        records.iter().map(|r| r.end_turn as f64).sum::<f64>() / records.len() as f64;

    let ci_of = |f: fn(&GameRecord) -> f64| -> ClusterCi {
        let obs: Vec<(&str, f64)> = records.iter().map(|r| (r.game_id.as_str(), f(r))).collect();
        cluster_ci(&obs)
    };

    Some(SuiteSummary {
        n_games: records.len(),
        n_positions: positions.len(),
        n_distinct_games: games.len(),
        unfinished_games,
        mean_end_turn,
        cap20: ci_of(|r| if r.cap20 { 1.0 } else { 0.0 }),
        ret20: ci_of(|r| if r.ret20 { 1.0 } else { 0.0 }),
        def_lost_target_20: ci_of(|r| if r.def_lost_target_20 { 1.0 } else { 0.0 }),
        atk_win: ci_of(|r| if r.atk_win { 1.0 } else { 0.0 }),
        def_win: ci_of(|r| if r.def_win { 1.0 } else { 0.0 }),
        def_alive_end: ci_of(|r| if r.def_alive_end { 1.0 } else { 0.0 }),
        city_hits_20: ci_of(|r| r.city_hits_20 as f64),
        def_idle_settler_war: ci_of(|r| r.def_idle_settler_war as f64),
        def_idle_settler_any_war: ci_of(|r| r.def_idle_settler_any_war as f64),
        def_idle_settler_peace: ci_of(|r| r.def_idle_settler_peace as f64),
        atk_idle_settler_war: ci_of(|r| r.atk_idle_settler_war as f64),
    })
}

fn arm_position_stats(records: &[&GameRecord]) -> Option<ArmPositionStats> {
    if records.is_empty() {
        return None;
    }
    let n = records.len() as f64;
    Some(ArmPositionStats {
        n_salts: records.len(),
        cap20_rate: records.iter().filter(|r| r.cap20).count() as f64 / n,
        ret20_rate: records.iter().filter(|r| r.ret20).count() as f64 / n,
        atk_win_rate: records.iter().filter(|r| r.atk_win).count() as f64 / n,
        def_win_rate: records.iter().filter(|r| r.def_win).count() as f64 / n,
        def_alive_end_rate: records.iter().filter(|r| r.def_alive_end).count() as f64 / n,
        unfinished: records.iter().filter(|r| r.unfinished).count(),
        mean_end_turn: records.iter().map(|r| r.end_turn as f64).sum::<f64>() / n,
        mean_city_hits_20: records.iter().map(|r| r.city_hits_20 as f64).sum::<f64>() / n,
        mean_def_idle_settler_war: records
            .iter()
            .map(|r| r.def_idle_settler_war as f64)
            .sum::<f64>()
            / n,
        mean_def_idle_settler_peace: records
            .iter()
            .map(|r| r.def_idle_settler_peace as f64)
            .sum::<f64>()
            / n,
    })
}

fn build_report(
    label: String,
    candidate_spec: &BrainSpec,
    cfg: &EvalConfig,
    tapes_verified: usize,
    tapes_rejected: Vec<TapeReject>,
    positions: &[ExtractedPosition],
    records: Vec<GameRecord>,
) -> BenchReport {
    let off_recs: Vec<&GameRecord> = records
        .iter()
        .filter(|r| r.arm == BenchArm::Offense)
        .collect();
    let def_recs: Vec<&GameRecord> = records.iter().filter(|r| r.arm.is_defense()).collect();
    let def_pin_recs: Vec<&GameRecord> = records
        .iter()
        .filter(|r| r.arm == BenchArm::DefensePin)
        .collect();
    let def_strike_recs: Vec<&GameRecord> = records
        .iter()
        .filter(|r| r.arm == BenchArm::DefenseStrike)
        .collect();

    let per_position: Vec<PositionSummary> = positions
        .iter()
        .map(|pos| {
            let pid = pos.meta.position_id.as_str();
            let off: Vec<&GameRecord> = records
                .iter()
                .filter(|r| r.position_id == pid && r.arm == BenchArm::Offense)
                .collect();
            let pin: Vec<&GameRecord> = records
                .iter()
                .filter(|r| r.position_id == pid && r.arm == BenchArm::DefensePin)
                .collect();
            let stk: Vec<&GameRecord> = records
                .iter()
                .filter(|r| r.position_id == pid && r.arm == BenchArm::DefenseStrike)
                .collect();
            PositionSummary {
                meta: pos.meta.clone(),
                offense: arm_position_stats(&off),
                defense_pin: arm_position_stats(&pin),
                defense_strike: arm_position_stats(&stk),
            }
        })
        .collect();

    BenchReport {
        schema_version: 1,
        rules_version: legatum_core::RULES_VERSION,
        label,
        search_label: candidate_spec.search.label(),
        all_seats: cfg.all_seats,
        suite: cfg.suite,
        rusher: cfg.rusher,
        salts: cfg.salts,
        salt_start: cfg.salt_start,
        max_turn: cfg.max_turn,
        war_window: cfg.war_window,
        tapes_verified,
        tapes_rejected,
        positions: positions.iter().map(|p| p.meta.clone()).collect(),
        offense_summary: summarize_records(&off_recs),
        defense_summary: summarize_records(&def_recs),
        defense_pin_summary: summarize_records(&def_pin_recs),
        defense_strike_summary: summarize_records(&def_strike_recs),
        per_position,
        records,
    }
}

// ============================================================================
// Paired Diff Engine & G5 Pass/Fail Gates
// ============================================================================

type PairKey = (String, String, BenchArm, u64);

fn pair_key(r: &GameRecord) -> PairKey {
    (r.game_id.clone(), r.position_id.clone(), r.arm, r.salt)
}

fn paired_metric_diff(
    pairs: &[(&GameRecord, &GameRecord)],
    f: fn(&GameRecord) -> f64,
) -> MetricDiff {
    let n = pairs.len().max(1) as f64;
    let baseline = pairs.iter().map(|(b, _)| f(b)).sum::<f64>() / n;
    let candidate = pairs.iter().map(|(_, c)| f(c)).sum::<f64>() / n;
    let obs: Vec<(&str, f64)> = pairs
        .iter()
        .map(|(b, c)| (b.game_id.as_str(), f(c) - f(b)))
        .collect();
    MetricDiff {
        baseline,
        candidate,
        delta: cluster_ci(&obs),
    }
}

fn build_offense_diff(pairs: &[(&GameRecord, &GameRecord)]) -> Option<OffenseDiffSummary> {
    if pairs.is_empty() {
        return None;
    }
    let positions: BTreeSet<&str> = pairs.iter().map(|(b, _)| b.position_id.as_str()).collect();
    let games: BTreeSet<&str> = pairs.iter().map(|(b, _)| b.game_id.as_str()).collect();
    Some(OffenseDiffSummary {
        n_pairs: pairs.len(),
        n_positions: positions.len(),
        n_distinct_games: games.len(),
        baseline_unfinished: pairs.iter().filter(|(b, _)| b.unfinished).count(),
        candidate_unfinished: pairs.iter().filter(|(_, c)| c.unfinished).count(),
        cap20: paired_metric_diff(pairs, |r| if r.cap20 { 1.0 } else { 0.0 }),
        ret20: paired_metric_diff(pairs, |r| if r.ret20 { 1.0 } else { 0.0 }),
        atk_win: paired_metric_diff(pairs, |r| if r.atk_win { 1.0 } else { 0.0 }),
        city_hits_20: paired_metric_diff(pairs, |r| r.city_hits_20 as f64),
        atk_idle_settler_war: paired_metric_diff(pairs, |r| r.atk_idle_settler_war as f64),
        def_idle_settler_war: paired_metric_diff(pairs, |r| r.def_idle_settler_war as f64),
    })
}

fn build_defense_diff(pairs: &[(&GameRecord, &GameRecord)]) -> Option<DefenseDiffSummary> {
    if pairs.is_empty() {
        return None;
    }
    let positions: BTreeSet<&str> = pairs.iter().map(|(b, _)| b.position_id.as_str()).collect();
    let games: BTreeSet<&str> = pairs.iter().map(|(b, _)| b.game_id.as_str()).collect();
    let rel_obs: Vec<(&str, f64, f64)> = pairs
        .iter()
        .map(|(b, c)| {
            (
                b.game_id.as_str(),
                if b.ret20 { 1.0 } else { 0.0 },
                if c.ret20 { 1.0 } else { 0.0 },
            )
        })
        .collect();
    Some(DefenseDiffSummary {
        n_pairs: pairs.len(),
        n_positions: positions.len(),
        n_distinct_games: games.len(),
        baseline_unfinished: pairs.iter().filter(|(b, _)| b.unfinished).count(),
        candidate_unfinished: pairs.iter().filter(|(_, c)| c.unfinished).count(),
        cap20: paired_metric_diff(pairs, |r| if r.cap20 { 1.0 } else { 0.0 }),
        ret20: paired_metric_diff(pairs, |r| if r.ret20 { 1.0 } else { 0.0 }),
        ret20_rel_reduction: cluster_rel_reduction_ci(&rel_obs),
        def_win: paired_metric_diff(pairs, |r| if r.def_win { 1.0 } else { 0.0 }),
        def_alive_end: paired_metric_diff(pairs, |r| if r.def_alive_end { 1.0 } else { 0.0 }),
        def_idle_settler_war: paired_metric_diff(pairs, |r| r.def_idle_settler_war as f64),
        def_idle_settler_any_war: paired_metric_diff(pairs, |r| r.def_idle_settler_any_war as f64),
        def_idle_settler_peace: paired_metric_diff(pairs, |r| r.def_idle_settler_peace as f64),
    })
}

fn diff_reports(baseline: &BenchReport, candidate: &BenchReport) -> PairedDiffReport {
    let base_map: BTreeMap<PairKey, &GameRecord> =
        baseline.records.iter().map(|r| (pair_key(r), r)).collect();
    let cand_map: BTreeMap<PairKey, &GameRecord> =
        candidate.records.iter().map(|r| (pair_key(r), r)).collect();

    let mut matched: Vec<(&GameRecord, &GameRecord)> = Vec::new();
    let mut unmatched_base = 0usize;
    for (k, b) in &base_map {
        if let Some(c) = cand_map.get(k) {
            matched.push((*b, *c));
        } else {
            unmatched_base += 1;
        }
    }
    let unmatched_cand = cand_map
        .keys()
        .filter(|k| !base_map.contains_key(*k))
        .count();

    let off_pairs: Vec<_> = matched
        .iter()
        .copied()
        .filter(|(b, _)| b.arm == BenchArm::Offense)
        .collect();
    let def_pairs: Vec<_> = matched
        .iter()
        .copied()
        .filter(|(b, _)| b.arm.is_defense())
        .collect();
    let def_pin_pairs: Vec<_> = matched
        .iter()
        .copied()
        .filter(|(b, _)| b.arm == BenchArm::DefensePin)
        .collect();
    let def_strike_pairs: Vec<_> = matched
        .iter()
        .copied()
        .filter(|(b, _)| b.arm == BenchArm::DefenseStrike)
        .collect();

    let offense = build_offense_diff(&off_pairs);
    let defense = build_defense_diff(&def_pairs);
    let defense_pin = build_defense_diff(&def_pin_pairs);
    let defense_strike = build_defense_diff(&def_strike_pairs);

    let mut offense_checks = Vec::new();
    let g5_offense_pass = if let Some(ref o) = offense {
        let cap_ok = o.cap20.delta.mean + 1e-12 >= G5_OFFENSE_PP_THRESHOLD;
        let ret_ok = o.ret20.delta.mean + 1e-12 >= G5_OFFENSE_PP_THRESHOLD;
        offense_checks.push(format!(
            "[{}] cap20 delta = {:+.1} pp (threshold >= +{:.1} pp)",
            if cap_ok { "PASS" } else { "FAIL" },
            o.cap20.delta.mean * 100.0,
            G5_OFFENSE_PP_THRESHOLD * 100.0
        ));
        offense_checks.push(format!(
            "[{}] ret20 delta = {:+.1} pp (threshold >= +{:.1} pp)",
            if ret_ok { "PASS" } else { "FAIL" },
            o.ret20.delta.mean * 100.0,
            G5_OFFENSE_PP_THRESHOLD * 100.0
        ));
        offense_checks.push(format!(
            "[INFO] natural-end attacker WR@500 delta = {:+.1} pp ({:.1}% -> {:.1}%)",
            o.atk_win.delta.mean * 100.0,
            o.atk_win.baseline * 100.0,
            o.atk_win.candidate * 100.0
        ));
        cap_ok && ret_ok
    } else {
        offense_checks.push("[FAIL] no paired offense records".into());
        false
    };

    let mut defense_checks = Vec::new();
    let g5_defense_pass = if let Some(ref d) = defense {
        let (rel_ok, rel_msg) = match &d.ret20_rel_reduction {
            Some(rel) => {
                let ok = rel.mean + 1e-12 >= G5_DEFENSE_REL_REDUCTION_THRESHOLD;
                (
                    ok,
                    format!(
                        "[{}] ret20 relative reduction = {:+.1}% (threshold >= +{:.1}%)",
                        if ok { "PASS" } else { "FAIL" },
                        rel.mean * 100.0,
                        G5_DEFENSE_REL_REDUCTION_THRESHOLD * 100.0
                    ),
                )
            }
            None => (
                false,
                "[FAIL] ret20 relative reduction undefined (baseline ret20 == 0.0%)".into(),
            ),
        };
        defense_checks.push(rel_msg);
        let non_reg_win = d.def_win.delta.mean >= -1e-12;
        let non_reg_surv = d.def_alive_end.delta.mean >= -1e-12;
        let higher_outcome = d.def_win.delta.mean > 1e-12 || d.def_alive_end.delta.mean > 1e-12;
        let surv_win_ok = non_reg_win && non_reg_surv && higher_outcome;
        defense_checks.push(format!(
            "[{}] natural-end defender WR@500 delta = {:+.1} pp, survival@500 delta = {:+.1} pp (need higher & non-regressing)",
            if surv_win_ok { "PASS" } else { "FAIL" },
            d.def_win.delta.mean * 100.0,
            d.def_alive_end.delta.mean * 100.0
        ));
        rel_ok && surv_win_ok
    } else {
        defense_checks.push("[FAIL] no paired defense records".into());
        false
    };

    let g5_overall_pass = g5_offense_pass && g5_defense_pass;

    PairedDiffReport {
        schema_version: 1,
        rules_version: legatum_core::RULES_VERSION,
        baseline_label: baseline.label.clone(),
        candidate_label: candidate.label.clone(),
        unmatched_baseline_records: unmatched_base,
        unmatched_candidate_records: unmatched_cand,
        offense,
        defense,
        defense_pin,
        defense_strike,
        gates: GateVerdict {
            g5_offense_pass,
            g5_defense_pass,
            g5_overall_pass,
            offense_checks,
            defense_checks,
        },
    }
}

// ============================================================================
// Markdown Rendering
// ============================================================================

fn fmt_pct_ci(ci: &ClusterCi) -> String {
    match (ci.ci_lo, ci.ci_hi) {
        (Some(lo), Some(hi)) => format!(
            "{:.1}% [{:.1}%, {:.1}%]",
            ci.mean * 100.0,
            lo * 100.0,
            hi * 100.0
        ),
        _ => format!("{:.1}% [N/A; G={}]", ci.mean * 100.0, ci.n_clusters),
    }
}

fn fmt_pp_diff_ci(ci: &ClusterCi) -> String {
    match (ci.ci_lo, ci.ci_hi) {
        (Some(lo), Some(hi)) => format!(
            "{:+.1} pp [{:+.1}, {:+.1}]",
            ci.mean * 100.0,
            lo * 100.0,
            hi * 100.0
        ),
        _ => format!("{:+.1} pp [N/A; G={}]", ci.mean * 100.0, ci.n_clusters),
    }
}

fn fmt_num_ci(ci: &ClusterCi) -> String {
    match (ci.ci_lo, ci.ci_hi) {
        (Some(lo), Some(hi)) => format!("{:.2} [{:.2}, {:.2}]", ci.mean, lo, hi),
        _ => format!("{:.2} [N/A; G={}]", ci.mean, ci.n_clusters),
    }
}

fn fmt_num_diff_ci(ci: &ClusterCi) -> String {
    match (ci.ci_lo, ci.ci_hi) {
        (Some(lo), Some(hi)) => format!("{:+.2} [{:+.2}, {:+.2}]", ci.mean, lo, hi),
        _ => format!("{:+.2} [N/A; G={}]", ci.mean, ci.n_clusters),
    }
}

fn render_report_markdown(report: &BenchReport) -> String {
    let mut md = String::new();
    md.push_str(&format!(
        "# G5 Human-Offense & Human-Defense Benchmark — `{}`\n\n",
        report.label
    ));
    md.push_str(&format!(
        "- **Rules version:** `{}` | **Search:** `{}` | **Max turn:** `T{}` | **War window:** `T+{}` | **Salts/pos:** `{}`\n",
        report.rules_version, report.search_label, report.max_turn, report.war_window, report.salts
    ));
    let distinct_games: BTreeSet<&str> = report
        .positions
        .iter()
        .map(|p| p.game_id.as_str())
        .collect();
    md.push_str(&format!(
        "- **Verified tapes:** `{}` (`0` hash mismatches) | **Rejected tapes:** `{}` | **Positions:** `{}` across `{}` distinct games\n\n",
        report.tapes_verified,
        report.tapes_rejected.len(),
        report.positions.len(),
        distinct_games.len()
    ));

    md.push_str("## Suite Summary (Game-Clustered 95% Student-t CIs)\n\n");
    md.push_str("| Suite | Games (Pos / Distinct Games) | `cap20` | `ret20` | `WR@T500` Atk | `WR@T500` Def | Def Surv@T500 | Unfinished (`T500`) | Mean End Turn | Def Idle Settlers (War / Peace) |\n");
    md.push_str("|---|---:|---|---|---|---|---|---:|---:|---|\n");

    let mut push_suite = |name: &str, s: &SuiteSummary| {
        md.push_str(&format!(
            "| **{}** | {} ({} / {}) | {} | {} | {} | {} | {} | {} | {:.1} | {} / {:.2} |\n",
            name,
            s.n_games,
            s.n_positions,
            s.n_distinct_games,
            fmt_pct_ci(&s.cap20),
            fmt_pct_ci(&s.ret20),
            fmt_pct_ci(&s.atk_win),
            fmt_pct_ci(&s.def_win),
            fmt_pct_ci(&s.def_alive_end),
            s.unfinished_games,
            s.mean_end_turn,
            fmt_num_ci(&s.def_idle_settler_war),
            s.def_idle_settler_peace.mean,
        ));
    };

    if let Some(ref s) = report.offense_summary {
        push_suite("AI Offense (Hard vs Hard)", s);
    }
    if let Some(ref s) = report.defense_summary {
        push_suite("AI Defense (Combined Rushers)", s);
    }
    if let Some(ref s) = report.defense_pin_summary {
        push_suite("  ↳ Defense vs Pin Rusher", s);
    }
    if let Some(ref s) = report.defense_strike_summary {
        push_suite("  ↳ Defense vs Strike Rusher", s);
    }

    md.push_str("\n## Per-Position Breakdown\n\n");
    md.push_str("| Position | Matchup (mil, gold) | Target (walled, dist) | Offense `cap20/ret20` · `WRa` | Def-Pin `ret20` · `WRd/Surv` · `dIdleW` | Def-Strike `ret20` · `WRd/Surv` · `dIdleW` |\n");
    md.push_str("|---|---|---|---|---|---|\n");
    for p in &report.per_position {
        let m = &p.meta;
        let off_cell = match &p.offense {
            Some(s) => format!(
                "{:.0}% / {:.0}% · {:.0}%",
                s.cap20_rate * 100.0,
                s.ret20_rate * 100.0,
                s.atk_win_rate * 100.0
            ),
            None => "—".into(),
        };
        let pin_cell = match &p.defense_pin {
            Some(s) => format!(
                "{:.0}% · {:.0}%/{:.0}% · {:.1}",
                s.ret20_rate * 100.0,
                s.def_win_rate * 100.0,
                s.def_alive_end_rate * 100.0,
                s.mean_def_idle_settler_war
            ),
            None => "—".into(),
        };
        let stk_cell = match &p.defense_strike {
            Some(s) => format!(
                "{:.0}% · {:.0}%/{:.0}% · {:.1}",
                s.ret20_rate * 100.0,
                s.def_win_rate * 100.0,
                s.def_alive_end_rate * 100.0,
                s.mean_def_idle_settler_war
            ),
            None => "—".into(),
        };
        md.push_str(&format!(
            "| `{}` T{} | {:?}(m{},{}g) vs {:?}(m{},{}g) | {} (w={},d{}) | {} | {} | {} |\n",
            m.source_name,
            m.branch_turn,
            m.attacker_faction,
            m.attacker_mil,
            m.attacker_gold,
            m.defender_faction,
            m.defender_mil,
            m.defender_gold,
            m.target_name,
            u8::from(m.target_walled),
            m.target_dist,
            off_cell,
            pin_cell,
            stk_cell
        ));
    }

    if !report.tapes_rejected.is_empty() {
        md.push_str("\n## Rejected Tapes (Excluded From Benchmark)\n\n");
        for rej in &report.tapes_rejected {
            md.push_str(&format!("- `{}`: {}\n", rej.source_name, rej.reason));
        }
    }
    md
}

fn render_diff_markdown(diff: &PairedDiffReport) -> String {
    let mut md = String::new();
    md.push_str(&format!(
        "# G5 Paired Diff Report: `{}` vs `{}`\n\n",
        diff.baseline_label, diff.candidate_label
    ));
    md.push_str(&format!(
        "- **`G5_OFFENSE_PASS`:** `{}`\n- **`G5_DEFENSE_PASS`:** `{}`\n- **`G5_OVERALL_PASS`:** `{}`\n",
        diff.gates.g5_offense_pass, diff.gates.g5_defense_pass, diff.gates.g5_overall_pass
    ));
    if diff.unmatched_baseline_records > 0 || diff.unmatched_candidate_records > 0 {
        md.push_str(&format!(
            "- **Unmatched records:** baseline `{}`, candidate `{}`\n",
            diff.unmatched_baseline_records, diff.unmatched_candidate_records
        ));
    }
    md.push('\n');

    if let Some(ref o) = diff.offense {
        md.push_str(&format!(
            "## AI Offense Diff (`{}` paired games, `{}` positions, `{}` distinct games; unfinished: `{}` -> `{}`)\n\n",
            o.n_pairs, o.n_positions, o.n_distinct_games, o.baseline_unfinished, o.candidate_unfinished
        ));
        md.push_str("| Metric | Baseline | Candidate | Paired Delta (Game-Clustered 95% CI) |\n");
        md.push_str("|---|---:|---:|---|\n");
        md.push_str(&format!(
            "| Target capture (`cap20`) | {:.1}% | {:.1}% | {} |\n",
            o.cap20.baseline * 100.0,
            o.cap20.candidate * 100.0,
            fmt_pp_diff_ci(&o.cap20.delta)
        ));
        md.push_str(&format!(
            "| Target retention (`ret20`) | {:.1}% | {:.1}% | {} |\n",
            o.ret20.baseline * 100.0,
            o.ret20.candidate * 100.0,
            fmt_pp_diff_ci(&o.ret20.delta)
        ));
        md.push_str(&format!(
            "| Natural-end attacker WR (`T500`) | {:.1}% | {:.1}% | {} |\n",
            o.atk_win.baseline * 100.0,
            o.atk_win.candidate * 100.0,
            fmt_pp_diff_ci(&o.atk_win.delta)
        ));
        md.push_str(&format!(
            "| Target city hits (20t) | {:.2} | {:.2} | {} |\n",
            o.city_hits_20.baseline,
            o.city_hits_20.candidate,
            fmt_num_diff_ci(&o.city_hits_20.delta)
        ));
        md.push_str(&format!(
            "| Wartime-only idle Settlers (Atk) | {:.2} | {:.2} | {} |\n",
            o.atk_idle_settler_war.baseline,
            o.atk_idle_settler_war.candidate,
            fmt_num_diff_ci(&o.atk_idle_settler_war.delta)
        ));
        md.push_str(&format!(
            "| Wartime-only idle Settlers (Def) | {:.2} | {:.2} | {} |\n\n",
            o.def_idle_settler_war.baseline,
            o.def_idle_settler_war.candidate,
            fmt_num_diff_ci(&o.def_idle_settler_war.delta)
        ));
        for check in &diff.gates.offense_checks {
            md.push_str(&format!("- {check}\n"));
        }
        md.push('\n');
    }

    if let Some(ref d) = diff.defense {
        md.push_str(&format!(
            "## AI Defense Diff (`{}` paired games, `{}` positions, `{}` distinct games; unfinished: `{}` -> `{}`)\n\n",
            d.n_pairs, d.n_positions, d.n_distinct_games, d.baseline_unfinished, d.candidate_unfinished
        ));
        md.push_str("| Metric | Baseline | Candidate | Paired Delta (Game-Clustered 95% CI) |\n");
        md.push_str("|---|---:|---:|---|\n");
        md.push_str(&format!(
            "| Rush captures (`cap20`, lower better) | {:.1}% | {:.1}% | {} |\n",
            d.cap20.baseline * 100.0,
            d.cap20.candidate * 100.0,
            fmt_pp_diff_ci(&d.cap20.delta)
        ));
        md.push_str(&format!(
            "| Successful rushes (`ret20`, lower better) | {:.1}% | {:.1}% | {} |\n",
            d.ret20.baseline * 100.0,
            d.ret20.candidate * 100.0,
            fmt_pp_diff_ci(&d.ret20.delta)
        ));
        let rel_str = match &d.ret20_rel_reduction {
            Some(ci) => fmt_pct_ci(ci),
            None => "N/A (baseline ret20 == 0%)".into(),
        };
        md.push_str(&format!(
            "| **Relative rush reduction (`ret20`)** | — | — | **{}** |\n",
            rel_str
        ));
        md.push_str(&format!(
            "| Natural-end defender WR (`T500`) | {:.1}% | {:.1}% | {} |\n",
            d.def_win.baseline * 100.0,
            d.def_win.candidate * 100.0,
            fmt_pp_diff_ci(&d.def_win.delta)
        ));
        md.push_str(&format!(
            "| Natural-end defender survival (`T500`) | {:.1}% | {:.1}% | {} |\n",
            d.def_alive_end.baseline * 100.0,
            d.def_alive_end.candidate * 100.0,
            fmt_pp_diff_ci(&d.def_alive_end.delta)
        ));
        md.push_str(&format!(
            "| Wartime-only idle Settlers (Def vs Atk) | {:.2} | {:.2} | {} |\n",
            d.def_idle_settler_war.baseline,
            d.def_idle_settler_war.candidate,
            fmt_num_diff_ci(&d.def_idle_settler_war.delta)
        ));
        md.push_str(&format!(
            "| Peacetime idle Settlers (Def) | {:.2} | {:.2} | {} |\n\n",
            d.def_idle_settler_peace.baseline,
            d.def_idle_settler_peace.candidate,
            fmt_num_diff_ci(&d.def_idle_settler_peace.delta)
        ));
        for check in &diff.gates.defense_checks {
            md.push_str(&format!("- {check}\n"));
        }
        md.push('\n');
    }

    md
}

// ============================================================================
// Tape Discovery, Deduplication & Suite Runner
// ============================================================================

fn collect_tape_paths(tapes: &[PathBuf], dirs: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for p in tapes {
        paths.push(p.clone());
    }
    for dir in dirs {
        let entries = std::fs::read_dir(dir)
            .map_err(|e| format!("failed to read directory {}: {e}", dir.display()))?;
        let mut dir_files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                dir_files.push(path);
            }
        }
        dir_files.sort();
        paths.extend(dir_files);
    }
    Ok(paths)
}

fn load_and_extract_all(
    paths: &[PathBuf],
    extract_cfg: &ExtractConfig,
    manifest: Option<&[ManifestEntry]>,
) -> (usize, Vec<TapeReject>, Vec<ExtractedPosition>) {
    // Load raw tapes first so we can deterministically deduplicate identical games
    // (same setup.seed + initial_hash, keeping the longest tape).
    let mut loaded: Vec<(String, Tape)> = Vec::new();
    let mut rejected: Vec<TapeReject> = Vec::new();

    for path in paths {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown.json")
            .to_string();
        match load_tape_from_path(path) {
            Ok(tape) => loaded.push((name, tape)),
            Err(e) => rejected.push(TapeReject {
                source_name: name,
                reason: e,
            }),
        }
    }

    let mut dedup: BTreeMap<(u64, u64), (String, Tape)> = BTreeMap::new();
    for (name, tape) in loaded {
        let key = (tape.setup.seed, tape.initial_hash);
        match dedup.get(&key) {
            Some((_, existing)) if existing.turns.len() >= tape.turns.len() => {}
            _ => {
                dedup.insert(key, (name, tape));
            }
        }
    }
    let unique_tapes: Vec<(String, Tape)> = dedup.into_values().collect();

    let results: Vec<(String, Result<Vec<ExtractedPosition>, String>)> = unique_tapes
        .par_iter()
        .map(|(name, tape)| {
            (
                name.clone(),
                extract_positions_from_tape(name, tape, extract_cfg, manifest),
            )
        })
        .collect();

    let mut verified_count = 0usize;
    let mut positions = Vec::new();
    for (name, res) in results {
        match res {
            Ok(pos_list) => {
                verified_count += 1;
                positions.extend(pos_list);
            }
            Err(reason) => rejected.push(TapeReject {
                source_name: name,
                reason,
            }),
        }
    }
    positions.sort_by(|a, b| a.meta.position_id.cmp(&b.meta.position_id));
    rejected.sort_by(|a, b| a.source_name.cmp(&b.source_name));
    (verified_count, rejected, positions)
}

fn evaluate_suite(
    positions: &[ExtractedPosition],
    candidate_spec: &BrainSpec,
    stock_spec: &BrainSpec,
    cfg: &EvalConfig,
) -> Vec<GameRecord> {
    let mut arms = Vec::new();
    if cfg.suite.run_offense() {
        arms.push(BenchArm::Offense);
    }
    if cfg.suite.run_defense() {
        arms.extend(cfg.rusher.arms());
    }

    let mut jobs: Vec<(usize, BenchArm, u64)> = Vec::new();
    for pos_idx in 0..positions.len() {
        for &arm in &arms {
            for s in 0..cfg.salts {
                jobs.push((pos_idx, arm, cfg.salt_start + u64::from(s)));
            }
        }
    }

    let mut records: Vec<GameRecord> = jobs
        .par_iter()
        .map(|&(pos_idx, arm, salt)| {
            run_branch(
                &positions[pos_idx],
                arm,
                salt,
                candidate_spec,
                stock_spec,
                cfg,
            )
        })
        .collect();
    records.sort_by(|a, b| {
        (a.position_id.as_str(), a.arm, a.salt).cmp(&(b.position_id.as_str(), b.arm, b.salt))
    });
    records
}

// ============================================================================
// Self-Test (6p Session parity, corrupted hash rejection, synthetic G5 suite)
// ============================================================================

fn make_6p_setup(seed: u64, factions: [Faction; 6], human_seat0: bool) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.width = 40;
    setup.height = 28;
    setup.barbarians = true;
    setup.deals = true;
    setup.turn_limit = Some(500);
    setup.players.truncate(6);
    for (i, (ps, faction)) in setup.players.iter_mut().zip(factions).enumerate() {
        ps.faction = faction;
        ps.difficulty = AiDifficulty::Hard;
        ps.is_human = human_seat0 && i == 0;
        ps.team = TeamId(i as u8);
    }
    setup
}

fn verify_6p_session_parity(
    case_name: &str,
    seed: u64,
    factions: [Faction; 6],
    total_turns: u32,
    split_turn: u32,
) -> Result<Tape, String> {
    let setup = make_6p_setup(seed, factions, false);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);

    let mut direct_state = try_new_game(&setup)?;
    let mut direct_brains: BTreeMap<PlayerId, SearchBrain> = direct_state
        .players
        .iter()
        .map(|p| {
            (
                p.id,
                build_stock_search_brain(&direct_state, p.id, brain_seed(setup.seed, p.id)),
            )
        })
        .collect();
    let mut direct_caches: BTreeMap<PlayerId, ViewCache> = BTreeMap::new();

    let mut split_session_memories: BTreeMap<PlayerId, OpponentMemory> = BTreeMap::new();

    for t in 1..=total_turns {
        if t == split_turn {
            for p in &session.state.players {
                if let Some(mem) = session.brain(p.id).and_then(|b| b.opponent_memory()) {
                    split_session_memories.insert(p.id, mem);
                }
            }
        }
        let s_orders = session.ai_orders();
        let public = public_view(&direct_state);
        let mut d_orders = OrderMap::new();
        for p in direct_state.players.iter().filter(|p| p.alive) {
            let cache = direct_caches.entry(p.id).or_default();
            let view =
                player_view_cached(&direct_state, p.id, &public, ViewDetail::Decisions, cache);
            if let Some(b) = direct_brains.get_mut(&p.id) {
                d_orders.insert(p.id, b.orders(&view));
            }
        }
        if s_orders != d_orders {
            return Err(format!("{case_name}: order mismatch at turn {t}"));
        }
        for p in &session.state.players {
            let sm = session.brain(p.id).and_then(|b| b.opponent_memory());
            let dm = direct_brains.get(&p.id).and_then(|b| b.opponent_memory());
            if sm != dm {
                return Err(format!(
                    "{case_name}: OpponentMemory mismatch for p{} at turn {t}",
                    p.id.0
                ));
            }
        }
        let _ = session.step(&s_orders);
        direct_state = resolve_turn(&direct_state, &d_orders).0;
        if session.state.hash() != direct_state.hash() {
            return Err(format!("{case_name}: state hash mismatch after turn {t}"));
        }
    }

    let tape = session
        .history
        .as_ref()
        .ok_or_else(|| format!("{case_name}: session missing history"))?
        .tape
        .clone();
    verify_tape_hashes(&tape)?;

    // Tape-replay + OpponentMemory warmup parity check (T1..split_turn -> Tsplit..total_turns).
    let mut replay_state = try_new_game(&tape.setup)?;
    let mut replay_brains: BTreeMap<PlayerId, SearchBrain> = replay_state
        .players
        .iter()
        .map(|p| {
            (
                p.id,
                build_stock_search_brain(&replay_state, p.id, brain_seed(setup.seed, p.id)),
            )
        })
        .collect();
    let mut replay_caches: BTreeMap<PlayerId, ViewCache> = BTreeMap::new();

    for turn in &tape.turns {
        if turn.turn >= split_turn {
            break;
        }
        let public = public_view(&replay_state);
        for p in replay_state.players.iter().filter(|p| p.alive) {
            let cache = replay_caches.entry(p.id).or_default();
            let view =
                player_view_cached(&replay_state, p.id, &public, ViewDetail::Decisions, cache);
            if let Some(b) = replay_brains.get_mut(&p.id) {
                let _ = b.orders(&view);
            }
        }
        replay_state = resolve_turn(&replay_state, &turn.orders).0;
    }

    for (pid, expected_mem) in &split_session_memories {
        let got = replay_brains
            .get(pid)
            .and_then(|b| b.opponent_memory())
            .ok_or_else(|| format!("{case_name}: missing replay memory for p{}", pid.0))?;
        if &got != expected_mem {
            return Err(format!(
                "{case_name}: warmup OpponentMemory mismatch at T{split_turn} for p{}",
                pid.0
            ));
        }
    }

    // Continue from split_turn..=total_turns with warmed brains and verify exact final hash.
    for _ in split_turn..=total_turns {
        let public = public_view(&replay_state);
        let mut orders = OrderMap::new();
        for p in replay_state.players.iter().filter(|p| p.alive) {
            let cache = replay_caches.entry(p.id).or_default();
            let view =
                player_view_cached(&replay_state, p.id, &public, ViewDetail::Decisions, cache);
            if let Some(b) = replay_brains.get_mut(&p.id) {
                orders.insert(p.id, b.orders(&view));
            }
        }
        replay_state = resolve_turn(&replay_state, &orders).0;
    }
    if replay_state.hash() != session.state.hash() {
        return Err(format!(
            "{case_name}: post-warmup final hash mismatch at T{total_turns}"
        ));
    }

    Ok(tape)
}

fn make_synthetic_position(
    seed: u64,
    factions: [Faction; 6],
    source_name: &str,
) -> Result<ExtractedPosition, String> {
    let setup = make_6p_setup(seed, factions, false);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);

    // Advance until seat 0 sees any enemy city (or up to turn 25), keeping exact Session memory.
    let mut found: Option<(PlayerId, CityId, String, bool, bool, i32)> = None;
    for _ in 1..=25 {
        let view = player_view(&session.state, PlayerId(0));
        if let Some(city_v) = view
            .cities
            .iter()
            .filter(|c| c.owner != PlayerId(0))
            .min_by_key(|c| {
                (
                    min_city_or_unit_dist(&session.state, PlayerId(0), c.pos),
                    c.id.0,
                )
            })
        {
            let dist = min_city_or_unit_dist(&session.state, PlayerId(0), city_v.pos);
            found = Some((
                city_v.owner,
                city_v.id,
                city_v.name.clone(),
                city_v.walls,
                city_v.visible,
                dist,
            ));
            break;
        }
        let orders = session.ai_orders();
        let _ = session.step(&orders);
    }

    // Fallback: pick nearest enemy city in state if fog didn't reach one in 25 turns.
    let (def, target_city, target_name, target_walled, target_visible, target_dist) =
        if let Some(f) = found {
            f
        } else {
            let c = session
                .state
                .cities
                .values()
                .filter(|c| c.owner != PlayerId(0))
                .min_by_key(|c| {
                    (
                        min_city_or_unit_dist(&session.state, PlayerId(0), c.pos),
                        c.id.0,
                    )
                })
                .ok_or("no rival city in synthetic game")?;
            (
                c.owner,
                c.id,
                c.name.clone(),
                c.walls_level > 0,
                false,
                min_city_or_unit_dist(&session.state, PlayerId(0), c.pos),
            )
        };

    let mut memories = BTreeMap::new();
    for p in &session.state.players {
        if let Some(mem) = session.brain(p.id).and_then(|b| b.opponent_memory()) {
            memories.insert(p.id, mem);
        }
    }
    let branch_turn = session.state.turn;
    let game_id = format!("{:016x}_{:016x}", setup.seed, session.state.hash());
    let meta = PositionMeta {
        position_id: format!(
            "{}:T{}:p0v{}:c{}",
            source_name, branch_turn, def.0, target_city.0
        ),
        game_id,
        source_name: source_name.into(),
        branch_turn,
        attacker: 0,
        attacker_faction: session.state.player(PlayerId(0)).faction,
        defender: def.0,
        defender_faction: session.state.player(def).faction,
        target_city: target_city.0,
        target_name,
        target_walled,
        target_visible,
        target_dist,
        attacker_mil: count_land_mil(&session.state, PlayerId(0)),
        defender_mil: count_land_mil(&session.state, def),
        attacker_gold: session.state.player(PlayerId(0)).gold,
        defender_gold: session.state.player(def).gold,
        player_count: session.state.players.len(),
        hash_mismatches: 0,
    };
    Ok(ExtractedPosition {
        meta,
        state: session.state,
        memories,
    })
}

fn run_self_test() -> Result<(), String> {
    println!("=== G5 Human Bench Self-Test ===");

    // 1. 6-player uninterrupted Session parity (Core 6p + Goal 6p) + warmup parity.
    let tape1 = verify_6p_session_parity(
        "6p-core",
        1001,
        [
            Faction::Mongols,
            Faction::Egypt,
            Faction::India,
            Faction::Rome,
            Faction::Athens,
            Faction::Sparta,
        ],
        16,
        8,
    )?;
    println!("[PASS] 6p Core uninterrupted Session + warmup parity (0 order/memory/hash diffs)");

    let _tape2 = verify_6p_session_parity(
        "6p-goal-factions",
        2002,
        [
            Faction::Aztecs,
            Faction::Celts,
            Faction::Russia,
            Faction::Germany,
            Faction::Byzantium,
            Faction::Switzerland,
        ],
        12,
        6,
    )?;
    println!(
        "[PASS] 6p Goal-faction uninterrupted Session + warmup parity (0 order/memory/hash diffs)"
    );

    // 2. Corrupted hash rejection (initial_hash, turn.hash, invalid JSON).
    let mut bad_initial = tape1.clone();
    bad_initial.initial_hash ^= 0x1234;
    let err_init = verify_tape_hashes(&bad_initial)
        .err()
        .ok_or("corrupted initial_hash was not rejected!")?;
    if !err_init.contains("initial_hash mismatch") {
        return Err(format!("unexpected initial_hash error: {err_init}"));
    }

    let mut bad_turn = tape1.clone();
    bad_turn.turns[3].hash = "999999999999".into();
    let err_turn = verify_tape_hashes(&bad_turn)
        .err()
        .ok_or("corrupted turn.hash was not rejected!")?;
    if !err_turn.contains("hash mismatch") {
        return Err(format!("unexpected turn hash error: {err_turn}"));
    }

    if load_tape_from_str("{\"not\":\"a_tape\"}").is_ok() {
        return Err("invalid tape JSON envelope was not rejected!".into());
    }
    println!("[PASS] Corrupted hash rejection (initial_hash, turn.hash, malformed envelope)");

    // 3. Synthetic self-play positions (2 distinct games -> real Student-t df=1 CIs) + Offense/Defense + Diff.
    let pos1 = make_synthetic_position(
        3003,
        [
            Faction::Mongols,
            Faction::Egypt,
            Faction::India,
            Faction::Rome,
            Faction::Athens,
            Faction::Sparta,
        ],
        "synthetic_01.json",
    )?;
    let pos2 = make_synthetic_position(
        4004,
        [
            Faction::Russia,
            Faction::Germany,
            Faction::Aztecs,
            Faction::Celts,
            Faction::Byzantium,
            Faction::Switzerland,
        ],
        "synthetic_02.json",
    )?;
    let positions = vec![pos1, pos2];
    let stock = BrainSpec::shipped_hard();
    let cfg = EvalConfig {
        suite: SuiteMode::Both,
        rusher: RusherMode::Both,
        salts: 1,
        salt_start: 0,
        max_turn: 45,
        war_window: 10,
        op_turns: 10,
        op_radius: 18,
        all_seats: false,
    };
    let records = evaluate_suite(&positions, &stock, &stock, &cfg);
    if records.len() != 6 {
        return Err(format!(
            "expected 6 synthetic records, got {}",
            records.len()
        ));
    }
    let report = build_report(
        "synthetic-base".into(),
        &stock,
        &cfg,
        2,
        Vec::new(),
        &positions,
        records,
    );

    // JSON round-trip check.
    let json_text = serde_json::to_string(&report).map_err(|e| format!("json serialize: {e}"))?;
    let roundtrip: BenchReport =
        serde_json::from_str(&json_text).map_err(|e| format!("json deserialize: {e}"))?;
    if roundtrip.records.len() != report.records.len() {
        return Err("JSON round-trip record count mismatch".into());
    }

    // Self-diff check: deltas must be exact 0.0 and gates must FAIL.
    let self_diff = diff_reports(&report, &roundtrip);
    if self_diff.gates.g5_offense_pass || self_diff.gates.g5_defense_pass {
        return Err("self-diff unexpectedly passed G5 gates!".into());
    }
    if let Some(ref o) = self_diff.offense
        && (o.cap20.delta.mean.abs() > 1e-12 || o.ret20.delta.mean.abs() > 1e-12)
    {
        return Err("self-diff offense deltas were non-zero!".into());
    }

    // Synthetic gate-pass verification: construct a clean baseline/candidate pair hitting G5 thresholds.
    let mut synth_base = roundtrip.clone();
    let mut synth_cand = roundtrip;
    for r in &mut synth_base.records {
        if r.arm == BenchArm::Offense {
            r.cap20 = false;
            r.ret20 = false;
            r.atk_win = false;
        } else {
            r.cap20 = true;
            r.ret20 = true;
            r.def_win = false;
            r.def_alive_end = false;
        }
    }
    for r in &mut synth_cand.records {
        if r.arm == BenchArm::Offense {
            r.cap20 = true;
            r.ret20 = true;
            r.atk_win = true;
        } else {
            r.cap20 = false;
            r.ret20 = false;
            r.def_win = true;
            r.def_alive_end = true;
        }
    }
    let pass_diff = diff_reports(&synth_base, &synth_cand);
    if !pass_diff.gates.g5_offense_pass
        || !pass_diff.gates.g5_defense_pass
        || !pass_diff.gates.g5_overall_pass
    {
        return Err(format!(
            "synthetic passing diff failed gates: {:?}",
            pass_diff.gates
        ));
    }
    let md_report = render_report_markdown(&report);
    let md_diff = render_diff_markdown(&pass_diff);
    if !md_diff.contains("G5_OFFENSE_PASS")
        || !md_diff.contains("G5_DEFENSE_PASS")
        || md_report.is_empty()
    {
        return Err("Markdown rendering missing required G5 gate fields".into());
    }

    println!(
        "[PASS] Synthetic 2-game Offense + Defense (Pin & Strike) + JSON round-trip + Game-Clustered CI + G5 gate verification"
    );
    println!("=== SELF-TEST PASS ===");
    Ok(())
}

// ============================================================================
// CLI Entrypoint
// ============================================================================

fn load_ai_params(path: &Path) -> Result<AiParams, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read AiParams {}: {e}", path.display()))?;
    let params: AiParams = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse AiParams {}: {e}", path.display()))?;
    params.validate()?;
    Ok(params)
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))
}

fn run(cli: Cli) -> Result<(), String> {
    if let Some(n) = cli.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n.max(1))
            .build_global()
            .map_err(|e| format!("rayon thread pool: {e}"))?;
    }

    if cli.self_test {
        return run_self_test();
    }

    // Mode A: Pure Paired Diff Mode from two previously generated JSON reports.
    if cli.baseline_json.is_some() || cli.candidate_json.is_some() {
        let base_path = cli
            .baseline_json
            .as_deref()
            .ok_or("--baseline-json and --candidate-json must both be provided")?;
        let cand_path = cli
            .candidate_json
            .as_deref()
            .ok_or("--baseline-json and --candidate-json must both be provided")?;
        let base_report: BenchReport = serde_json::from_str(
            &std::fs::read_to_string(base_path)
                .map_err(|e| format!("read baseline {}: {e}", base_path.display()))?,
        )
        .map_err(|e| format!("parse baseline {}: {e}", base_path.display()))?;
        let cand_report: BenchReport = serde_json::from_str(
            &std::fs::read_to_string(cand_path)
                .map_err(|e| format!("read candidate {}: {e}", cand_path.display()))?,
        )
        .map_err(|e| format!("parse candidate {}: {e}", cand_path.display()))?;

        let diff = diff_reports(&base_report, &cand_report);
        let md = render_diff_markdown(&diff);
        println!("{md}");
        if let Some(ref p) = cli.json_out {
            let s = serde_json::to_string_pretty(&diff)
                .map_err(|e| format!("serialize diff json: {e}"))?;
            write_text(p, &s)?;
        }
        if let Some(ref p) = cli.md_out {
            write_text(p, &md)?;
        }
        return Ok(());
    }

    // Mode B: Run benchmark against local private tapes (--tape / --tapes-dir).
    if cli.tapes.is_empty() && cli.tapes_dirs.is_empty() {
        return Err(
            "provide --self-test, --baseline-json + --candidate-json, or --tape / --tapes-dir"
                .into(),
        );
    }

    let manifest: Option<Vec<ManifestEntry>> = match &cli.positions_manifest {
        Some(p) => {
            let raw = std::fs::read_to_string(p)
                .map_err(|e| format!("read manifest {}: {e}", p.display()))?;
            Some(
                serde_json::from_str(&raw)
                    .map_err(|e| format!("parse manifest {}: {e}", p.display()))?,
            )
        }
        None => None,
    };

    let paths = collect_tape_paths(&cli.tapes, &cli.tapes_dirs)?;
    if paths.is_empty() {
        return Err("no tape JSON files found in supplied --tape / --tapes-dir inputs".into());
    }

    let extract_cfg = ExtractConfig {
        min_branch_turn: cli.min_branch_turn,
        max_branch_turn: cli.max_branch_turn,
        min_mil: cli.min_mil,
        max_positions_per_game: cli.max_positions_per_game,
        war_window: cli.war_window,
    };

    eprintln!(
        "Verifying {} tape file(s) and warming Session OpponentMemory...",
        paths.len()
    );
    let (verified_count, rejected, positions) =
        load_and_extract_all(&paths, &extract_cfg, manifest.as_deref());
    eprintln!(
        "Verified {} unique tape(s) ({} rejected); extracted {} human war position(s).",
        verified_count,
        rejected.len(),
        positions.len()
    );
    if positions.is_empty() {
        return Err("no eligible human war positions extracted from verified tapes".into());
    }

    if let Some(ref dump_path) = cli.dump_positions {
        let metas: Vec<&PositionMeta> = positions.iter().map(|p| &p.meta).collect();
        let s = serde_json::to_string_pretty(&metas)
            .map_err(|e| format!("serialize positions: {e}"))?;
        write_text(dump_path, &s)?;
    }

    let search = match &cli.search {
        Some(spec) => SearchConfig::parse(spec)?,
        None => SearchConfig::experimental_full(),
    };
    let stock_spec = BrainSpec::shipped_hard();
    let eval_cfg = EvalConfig {
        suite: cli.suite,
        rusher: cli.rusher,
        salts: cli.salts.max(1),
        salt_start: cli.salt_start,
        max_turn: cli.max_turn,
        war_window: cli.war_window,
        op_turns: cli.op_turns,
        op_radius: cli.op_radius,
        all_seats: cli.all_seats,
    };

    // Built-in baseline-vs-candidate comparison mode (--compare-params).
    if let Some(ref cand_params_path) = cli.compare_params {
        let base_spec = match &cli.ai_params {
            Some(p) => BrainSpec {
                label: "baseline".into(),
                params: Some(load_ai_params(p)?),
                search,
            },
            None => stock_spec.clone(),
        };
        let cand_spec = BrainSpec {
            label: cli.label.clone(),
            params: Some(load_ai_params(cand_params_path)?),
            search,
        };
        eprintln!("Running baseline suite ({})...", base_spec.label);
        let base_recs = evaluate_suite(&positions, &base_spec, &stock_spec, &eval_cfg);
        let base_report = build_report(
            base_spec.label.clone(),
            &base_spec,
            &eval_cfg,
            verified_count,
            rejected.clone(),
            &positions,
            base_recs,
        );
        eprintln!("Running candidate suite ({})...", cand_spec.label);
        let cand_recs = evaluate_suite(&positions, &cand_spec, &stock_spec, &eval_cfg);
        let cand_report = build_report(
            cand_spec.label.clone(),
            &cand_spec,
            &eval_cfg,
            verified_count,
            rejected,
            &positions,
            cand_recs,
        );

        let diff = diff_reports(&base_report, &cand_report);
        let md = render_diff_markdown(&diff);
        println!("{md}");
        if let Some(ref p) = cli.json_out {
            let s = serde_json::to_string_pretty(&diff)
                .map_err(|e| format!("serialize diff json: {e}"))?;
            write_text(p, &s)?;
        }
        if let Some(ref p) = cli.md_out {
            write_text(p, &md)?;
        }
        return Ok(());
    }

    // Standard single evaluation run.
    let candidate_spec = BrainSpec {
        label: cli.label.clone(),
        params: cli.ai_params.as_deref().map(load_ai_params).transpose()?,
        search,
    };
    let records = evaluate_suite(&positions, &candidate_spec, &stock_spec, &eval_cfg);
    let report = build_report(
        cli.label,
        &candidate_spec,
        &eval_cfg,
        verified_count,
        rejected,
        &positions,
        records,
    );

    let mut md = render_report_markdown(&report);
    if cli.self_compare {
        let self_diff = diff_reports(&report, &report);
        md.push('\n');
        md.push_str(&render_diff_markdown(&self_diff));
    }
    println!("{md}");

    if let Some(ref p) = cli.json_out {
        let s = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("serialize report json: {e}"))?;
        write_text(p, &s)?;
    }
    if let Some(ref p) = cli.md_out {
        write_text(p, &md)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
