//! G5 Human-Offense & Human-Defense Benchmark Harness (Consensus RFC Gate G5 — Automated Suite).
//!
//! Automated Rules-166+ benchmark evaluating candidate Normal AI on real human early/mid-war
//! positions loaded from local private tapes (`--tapes-dir` / `--tape`, NEVER committed to Git).
//!
//! **Scope & Exit-Code Contract:**
//! - `G5_AUTOMATED_PASS` certifies ONLY the automated Offense + Defense suite on the supplied
//!   positions. Full Consensus RFC Gate G5 sign-off additionally requires held-out Rules-166+
//!   human inputs AND the separate preregistered prospective series of 10+ standardized 6p FFA
//!   human games (outside this harness).
//! - Exit status `0` indicates the benchmark or paired diff completed cleanly, **even when
//!   `G5_OFFENSE_PASS`, `G5_DEFENSE_PASS`, or `G5_AUTOMATED_PASS` is `false`** (for example, a
//!   valid self-comparison). Exit status `1` indicates a runtime/validation/comparability error;
//!   exit status `2` indicates invalid CLI syntax. Automation MUST inspect `gates.g5_offense_pass`,
//!   `gates.g5_defense_pass`, and `gates.g5_automated_pass` in the JSON output (or the Markdown
//!   verdict lines) rather than relying on process exit code alone.
//!
//! 1. **AI Offense (Timing-Attack Suite):** Starting from real human early/mid-war positions
//!    (requiring an actual human attacker seat with no archive AI stand-in on `branch_turn`, and
//!    unique `(game, turn, attacker, defender, city)` tuples) with `Session`-style `OpponentMemory`
//!    warmup (auditing seat difficulties and AI order-replay mismatch rates), `initial_hash` +
//!    every `turn.hash` verified = 0 mismatches, and shipped Normal
//!    (`SearchBrain(experimental_full())`), measures target capture rate by T+20 (`cap20`), T+20
//!    retention (`ret20 = cap20 && held_by_atk`), and natural-end (`T500`) attacker win rate
//!    (`atk_win`). Gate: standard G5 window (`war_window == 20`, `max_turn == 500`), `>= 8`
//!    distinct positions across `>= 6` distinct games, `0` unfinished games, `cap20` & `ret20`
//!    delta `>= +15 pp` with both 95% cluster CI lower bounds `> 0`, and non-regressing `WR@T500`
//!    (`delta >= 0`, 95% CI lower bound `>= 0`).
//! 2. **AI Defense (Anti-Rush Suite):** Starting from those same human rush positions, puts a
//!    committed aggressive rusher (`OperationKind::Pin` and `OperationKind::Strike`) in the
//!    aggressor seat and candidate Normal in the defender seat. A rush succeeds whenever
//!    `def_lost_target_20 = cap20 && !held_by_def` (including captured-and-razed or sacked cities).
//!    Gate: standard G5 window (`war_window == 20`, `max_turn == 500`, `op_turns == 20`,
//!    `op_radius == 18`), `>= 8` distinct positions across `>= 6` distinct games, `>= 8` baseline
//!    successful rushes, `0` unfinished games, BOTH `pin` and `strike` arms present with
//!    `op_took == Some(true)` activation rate `>= 50%` on both arms in both baseline and candidate
//!    and neither arm regressing, pooled relative rush reduction `>= 30%` with 95% cluster CI
//!    lower bound `> 0`, and non-regressing defender `WR@T500` & `survival@T500` with at least one
//!    95% CI lower bound strictly `> 0`.
//! 3. **Paired Diff Mode (`--baseline-json` vs `--candidate-json` or `--compare-params`):**
//!    Validates each report against the exact Cartesian product of its unique positions, requested
//!    arms, and checked salt range BEFORE pairing; binds every position and record to a stable
//!    opaque SHA-256 `branch_state_id`; fails loudly (`Err`, exit 1) on any config mismatch,
//!    position-identity/branch-state/source-key mismatch, duplicate position, incomplete coverage,
//!    or unmatched pair; emits opaque IDs (`game_01`, `pos_01`) and fixed rejection categories by
//!    default; and prints JSON + Markdown tables with game-clustered 95% Student-t CIs and
//!    explicit `G5_OFFENSE_PASS` / `G5_DEFENSE_PASS` / `G5_AUTOMATED_PASS`.
//! 4. **Self-Test (`--self-test`):** Verifies 6-player uninterrupted `Session` parity (orders,
//!    `OpponentMemory`, state hash, and tape-replay warmup), corrupted hash rejection,
//!    verify-before-dedup, real `extract_positions_from_tape` on synthetic war tapes, human-seat
//!    & archive stand-in enforcement, duplicate/alias rejection, opaque `branch_state_id` & exact
//!    Cartesian coverage validation, redaction of malformed numeric `initial_hash` in both JSON
//!    and Markdown exports, exclusive war-window cutoff alignment, rusher activation, and all
//!    positive/negative G5 gates.

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

use clap::{Parser, ValueEnum};
use legatum_ai::operation::{Operation, OperationKind, OperationOutcome};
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
use legatum_wasm::history::StandInTurn;
use legatum_wasm::session::{
    BrainKind, OrderMap, Session, brain_seed, make_brain_with_normal_search,
};
use legatum_wasm::tape::{Tape, parse_hash};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Current JSON report / diff schema version.
const BENCH_SCHEMA_VERSION: u32 = 3;
/// Consensus RFC G5 Offense gate threshold: >= +15 pp (+0.15) capture and retention gain.
const G5_OFFENSE_PP_THRESHOLD: f64 = 0.15;
/// Consensus RFC G5 Defense gate threshold: >= 30% (0.30) relative drop in rush losses (`def_lost_target_20`).
const G5_DEFENSE_REL_REDUCTION_THRESHOLD: f64 = 0.30;
/// Evidence floor: minimum evaluated positions before G5 can pass.
const MIN_G5_POSITIONS: usize = 8;
/// Evidence floor: minimum distinct games (clusters) before G5 can pass.
const MIN_G5_GAMES: usize = 6;
/// Evidence floor: minimum baseline successful rushes (`def_lost_target_20`) in pooled Defense arm.
const MIN_G5_DEFENSE_BASE_RUSHES: usize = 8;
/// Minimum Defense rusher activation rate (`op_took == Some(true)`) required on BOTH `pin` and
/// `strike` arms in BOTH baseline and candidate before `G5_DEFENSE_PASS` can return `true`.
const MIN_G5_RUSHER_ACTIVATION_RATE: f64 = 0.50;
/// Minimum Legatum rules version required for Consensus RFC Gate G5 certification (`Rules 166+`).
const MIN_G5_RULES_VERSION: u32 = 166;
/// Standard Consensus RFC G5 war evaluation window (`T+20`).
const G5_STANDARD_WAR_WINDOW: u32 = 20;
/// Standard Consensus RFC G5 natural-end turn limit (`T500`).
const G5_STANDARD_MAX_TURN: u32 = 500;
/// Standard Consensus RFC G5 Defense rusher operation budget (`20` turns).
const G5_STANDARD_OP_TURNS: u32 = 20;
/// Standard Consensus RFC G5 Defense Strike rusher roster radius (`18` hexes).
const G5_STANDARD_OP_RADIUS: i32 = 18;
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
    about = "G5 Human-Offense & Human-Defense Benchmark Harness (Rules-166+, Automated Suite)",
    after_long_help = "Exit codes:\n  0  Benchmark or paired diff completed cleanly (even if G5 gates evaluate to false;\n     automation MUST inspect gates.g5_offense_pass / g5_defense_pass / g5_automated_pass).\n  1  Runtime, tape/manifest validation, coverage, or report comparability error.\n  2  Invalid CLI syntax.\n\nScope:\n  G5_AUTOMATED_PASS covers only the automated Offense + Defense portion of Consensus RFC Gate G5.\n  Full Gate G5 additionally requires held-out Rules-166+ human inputs and the preregistered\n  prospective 10+ game human series outside this harness."
)]
struct Cli {
    /// Run built-in 6p Session parity, corrupted-hash rejection, and synthetic end-to-end self-test.
    #[arg(long)]
    self_test: bool,

    /// Path to a single tape/save file (.json or .legatum, repeatable).
    #[arg(long = "tape")]
    tapes: Vec<PathBuf>,

    /// Directory containing local tape/save files (.json, .legatum; repeatable, scanned in sorted order).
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

    /// Fitted Phase 2 operation ranker weights JSON applied when `opr` is enabled in `--search`.
    #[arg(long)]
    op_ranker_weights: Option<PathBuf>,

    /// Minimum score margin over `Continue` required to commit an `op_ranker` operation.
    #[arg(long, default_value_t = 0, requires = "op_ranker_weights")]
    op_ranker_margin: i64,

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

    /// Include raw tape filenames, seeds, and initial hashes in JSON/Markdown output (local debugging only).
    #[arg(long)]
    include_source_ids: bool,

    /// Optional Rayon worker thread count override.
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Clone, Debug)]
struct BrainSpec {
    label: String,
    params: Option<AiParams>,
    search: SearchConfig,
    op_ranker: Option<legatum_ai::op_ranker::OpRankerConfig>,
}

impl BrainSpec {
    fn shipped_normal() -> Self {
        Self {
            label: "shipped-hard".into(),
            params: None,
            search: SearchConfig::experimental_full(),
            op_ranker: None,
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
    /// Stable opaque SHA-256 fingerprint binding `(seed, initial_hash, branch_state_hash,
    /// branch_turn, attacker, defender, target_city)` without revealing private source IDs.
    branch_state_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_game_key: Option<String>,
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
    #[serde(rename = "non_hard_ai_seats")]
    non_normal_ai_seats: usize,
    warmup_ai_seat_turns: u32,
    warmup_ai_order_mismatches: u32,
}

struct ExtractedPosition {
    meta: PositionMeta,
    state: GameState,
    memories: BTreeMap<PlayerId, OpponentMemory>,
    /// Internal sort/ID key `(seed, initial_hash)` — never emitted unless `--include-source-ids`.
    raw_game_key: (u64, u64),
    /// Internal source filename — never emitted unless `--include-source-ids`.
    raw_source_name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct WarmupAudit {
    #[serde(rename = "tapes_with_non_hard_ai")]
    tapes_with_non_normal_ai: usize,
    #[serde(rename = "total_non_hard_ai_seats")]
    total_non_normal_ai_seats: usize,
    total_ai_seat_turns: u64,
    total_ai_order_mismatches: u64,
    order_mismatch_rate: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RejectCategory {
    ReadError,
    InvalidJson,
    UnrecognizedEnvelope,
    UnsupportedTapeVersion,
    InvalidTapeFormat,
    InvalidStandIns,
    InvalidSetup,
    InitialHashMismatch,
    TurnSequenceMismatch,
    TurnHashMismatch,
    ExtractionError,
}

impl RejectCategory {
    fn label(self) -> &'static str {
        match self {
            Self::ReadError => "read_error",
            Self::InvalidJson => "invalid_json",
            Self::UnrecognizedEnvelope => "unrecognized_envelope",
            Self::UnsupportedTapeVersion => "unsupported_tape_version",
            Self::InvalidTapeFormat => "invalid_tape_format",
            Self::InvalidStandIns => "invalid_stand_ins",
            Self::InvalidSetup => "invalid_setup",
            Self::InitialHashMismatch => "initial_hash_mismatch",
            Self::TurnSequenceMismatch => "turn_sequence_mismatch",
            Self::TurnHashMismatch => "turn_hash_mismatch",
            Self::ExtractionError => "extraction_error",
        }
    }
}

#[derive(Clone, Debug)]
struct TapeError {
    category: RejectCategory,
    detail: String,
}

impl TapeError {
    fn new(category: RejectCategory, detail: impl Into<String>) -> Self {
        Self {
            category,
            detail: detail.into(),
        }
    }

    fn format(&self, include_source_ids: bool) -> String {
        if include_source_ids {
            format!("{}: {}", self.category.label(), self.detail)
        } else {
            self.category.label().to_string()
        }
    }
}

#[derive(Clone, Debug)]
struct LoadedTape {
    tape: Tape,
    /// `(turn, seat)` pairs where an AI stood in for a human seat (`Recording::stand_ins`).
    stand_in_turns: BTreeSet<(u32, u8)>,
}

impl LoadedTape {
    fn from_tape(tape: Tape) -> Self {
        Self {
            tape,
            stand_in_turns: BTreeSet::new(),
        }
    }

    fn is_stand_in(&self, turn: u32, seat: u8) -> bool {
        self.stand_in_turns.contains(&(turn, seat))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TapeReject {
    tape_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_name: Option<String>,
    reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GameRecord {
    position_id: String,
    game_id: String,
    branch_state_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_name: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_took: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_attacks: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_outcome: Option<OperationOutcome>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rusher_activation_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rusher_mean_attacks: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    rusher_outcomes: BTreeMap<String, usize>,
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
    def_lost_target_20_rate: f64,
    atk_win_rate: f64,
    def_win_rate: f64,
    def_alive_end_rate: f64,
    unfinished: usize,
    mean_end_turn: f64,
    mean_city_hits_20: f64,
    mean_def_idle_settler_war: f64,
    mean_def_idle_settler_peace: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rusher_activation_rate: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct OpRankerReportMeta {
    weights_hash: String,
    score_unit: String,
    margin: i64,
    op_turns: u32,
    cooldown: u32,
}

fn op_ranker_weights_hash(weights: &legatum_ai::op_ranker::OpRankerWeights) -> String {
    let canonical = serde_json::to_vec(weights).expect("serialize OpRankerWeights");
    let digest = sha256(&canonical);
    let mut hex = String::with_capacity(16);
    for b in &digest[..8] {
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn op_ranker_meta_from_config(
    cfg: Option<&legatum_ai::op_ranker::OpRankerConfig>,
) -> Option<OpRankerReportMeta> {
    cfg.map(|c| OpRankerReportMeta {
        weights_hash: op_ranker_weights_hash(&c.weights),
        score_unit: c.weights.score_unit.label().to_string(),
        margin: c.min_margin,
        op_turns: c.op_turns,
        cooldown: c.cooldown_turns,
    })
}

fn format_op_ranker_meta(meta: Option<&OpRankerReportMeta>) -> String {
    match meta {
        Some(m) => format!(
            "`sha256:{}`, unit=`{}`, margin=`{}`, op_turns=`{}`, cooldown=`{}`",
            m.weights_hash, m.score_unit, m.margin, m.op_turns, m.cooldown
        ),
        None => "`off`".to_string(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BenchReport {
    schema_version: u32,
    rules_version: u32,
    label: String,
    search_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_ranker_weights_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_ranker_score_unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_ranker_margin: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_ranker_op_turns: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op_ranker_cooldown: Option<u32>,
    all_seats: bool,
    suite: SuiteMode,
    rusher: RusherMode,
    salts: u32,
    salt_start: u64,
    max_turn: u32,
    war_window: u32,
    op_turns: u32,
    op_radius: i32,
    tapes_verified: usize,
    tapes_rejected: Vec<TapeReject>,
    warmup_audit: WarmupAudit,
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
    baseline_successful_rushes: usize,
    candidate_successful_rushes: usize,
    baseline_rusher_activation_rate: f64,
    candidate_rusher_activation_rate: f64,
    baseline_rusher_mean_attacks: f64,
    candidate_rusher_mean_attacks: f64,
    cap20: MetricDiff,
    ret20: MetricDiff,
    /// Defense rush-success metric: `cap20 && !held_by_def` (razed cities count as failed defense).
    def_lost_target_20: MetricDiff,
    /// Relative reduction in successful rushes (`def_lost_target_20`): `(base - cand) / base`.
    def_lost_target_20_rel_reduction: Option<ClusterCi>,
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
    g5_automated_pass: bool,
    offense_checks: Vec<String>,
    defense_checks: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PairedDiffReport {
    schema_version: u32,
    rules_version: u32,
    baseline_label: String,
    candidate_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline_search_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    candidate_search_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline_op_ranker: Option<OpRankerReportMeta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    candidate_op_ranker: Option<OpRankerReportMeta>,
    unmatched_baseline_records: usize,
    unmatched_candidate_records: usize,
    offense: Option<OffenseDiffSummary>,
    defense: Option<DefenseDiffSummary>,
    defense_pin: Option<DefenseDiffSummary>,
    defense_strike: Option<DefenseDiffSummary>,
    gates: GateVerdict,
}

// ============================================================================
// Pure-Rust SHA-256 (FIPS 180-4) & Stable Opaque Branch-State Identifier
// ============================================================================

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * (i + 1)].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Stable one-way opaque identifier binding the exact branch `GameState`, tape identity, turn,
/// and target matchup without leaking raw seeds, `initial_hash`, or filenames.
fn compute_branch_state_id(
    raw_game_key: (u64, u64),
    state_hash: u64,
    branch_turn: u32,
    attacker: u8,
    defender: u8,
    target_city: u32,
) -> String {
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(b"legatum:g5:branch_state:v1\0");
    buf.extend_from_slice(&raw_game_key.0.to_le_bytes());
    buf.extend_from_slice(&raw_game_key.1.to_le_bytes());
    buf.extend_from_slice(&state_hash.to_le_bytes());
    buf.extend_from_slice(&branch_turn.to_le_bytes());
    buf.push(attacker);
    buf.push(defender);
    buf.extend_from_slice(&target_city.to_le_bytes());
    let digest = sha256(&buf);
    let mut out = String::with_capacity(3 + 32);
    out.push_str("bs_");
    for byte in &digest[..16] {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Exclusive war-window check (`branch_turn <= turn < branch_turn + war_window`), shared by both
/// auto-extraction capture lookup and `run_branch` T+window evaluation.
fn in_war_window(turn: u32, branch_turn: u32, war_window: u32) -> bool {
    turn >= branch_turn && turn < branch_turn.saturating_add(war_window)
}

/// Canonical list of arms evaluated for `(suite, rusher)`, shared by `evaluate_suite` and
/// report coverage validation.
fn suite_arms(suite: SuiteMode, rusher: RusherMode) -> Vec<BenchArm> {
    let mut arms = Vec::new();
    if suite.run_offense() {
        arms.push(BenchArm::Offense);
    }
    if suite.run_defense() {
        arms.extend(rusher.arms());
    }
    arms
}

/// Canonical salt range `[salt_start, salt_start + salts)` with overflow checking, shared by
/// `evaluate_suite` and report coverage validation.
fn salt_range(salt_start: u64, salts: u32) -> Result<Vec<u64>, String> {
    if salts == 0 {
        return Err("salts must be >= 1".into());
    }
    let mut out = Vec::with_capacity(salts as usize);
    for s in 0..salts {
        let salt = salt_start.checked_add(u64::from(s)).ok_or_else(|| {
            format!("salt range overflow (salt_start={salt_start}, salts={salts})")
        })?;
        out.push(salt);
    }
    Ok(out)
}

// ============================================================================
// Tape loading, strict hash verification, and Session-parity warmup
// ============================================================================

fn classify_tape_from_json_err(err: String) -> TapeError {
    let category = if err.contains("unsupported tape version") {
        RejectCategory::UnsupportedTapeVersion
    } else if err.contains("invalid tape") || err.contains("hash must be") {
        RejectCategory::InvalidTapeFormat
    } else {
        RejectCategory::InvalidSetup
    };
    TapeError::new(category, err)
}

fn parse_stand_ins(val: Option<&Value>) -> Result<BTreeSet<(u32, u8)>, TapeError> {
    let Some(v) = val else {
        return Ok(BTreeSet::new());
    };
    if v.is_null() {
        return Ok(BTreeSet::new());
    }
    let turns: Vec<StandInTurn> = serde_json::from_value(v.clone()).map_err(|e| {
        TapeError::new(
            RejectCategory::InvalidStandIns,
            format!("invalid stand_ins: {e}"),
        )
    })?;
    let mut set = BTreeSet::new();
    for st in turns {
        for seat in st.seats {
            set.insert((st.turn, seat));
        }
    }
    Ok(set)
}

/// Load a `LoadedTape` (preserving archive `stand_ins` when present) from raw tape JSON,
/// `Recording` / wrapped `{"tape": ...}`, archived session save, or `.legatum` save.
fn load_tape_from_str(raw: &str) -> Result<LoadedTape, TapeError> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|e| TapeError::new(RejectCategory::InvalidJson, format!("invalid JSON: {e}")))?;
    if value.get("version").is_some() && value.get("turns").is_some() {
        let stand_in_turns = parse_stand_ins(value.get("stand_ins"))?;
        let tape = Tape::from_json(raw).map_err(classify_tape_from_json_err)?;
        return Ok(LoadedTape {
            tape,
            stand_in_turns,
        });
    }
    if let Some(tape_val) = value.get("tape") {
        let stand_in_turns = parse_stand_ins(value.get("stand_ins"))?;
        let s = match tape_val {
            Value::String(text) => text.clone(),
            other => serde_json::to_string(other).map_err(|e| {
                TapeError::new(
                    RejectCategory::InvalidTapeFormat,
                    format!("serialize tape: {e}"),
                )
            })?,
        };
        let tape = Tape::from_json(&s).map_err(classify_tape_from_json_err)?;
        return Ok(LoadedTape {
            tape,
            stand_in_turns,
        });
    }
    if let Some(tape_val) = value.pointer("/archive/tape") {
        let stand_in_turns = parse_stand_ins(value.pointer("/archive/stand_ins"))?;
        let s = serde_json::to_string(tape_val).map_err(|e| {
            TapeError::new(
                RejectCategory::InvalidTapeFormat,
                format!("serialize archive tape: {e}"),
            )
        })?;
        let tape = Tape::from_json(&s).map_err(classify_tape_from_json_err)?;
        return Ok(LoadedTape {
            tape,
            stand_in_turns,
        });
    }
    if let Some(game_str) = value.get("game").and_then(Value::as_str) {
        let game_val: Value = serde_json::from_str(game_str).map_err(|e| {
            TapeError::new(
                RejectCategory::InvalidJson,
                format!("invalid save game JSON: {e}"),
            )
        })?;
        if let Some(tape_val) = game_val.pointer("/archive/tape") {
            let stand_in_turns = parse_stand_ins(game_val.pointer("/archive/stand_ins"))?;
            let s = serde_json::to_string(tape_val).map_err(|e| {
                TapeError::new(
                    RejectCategory::InvalidTapeFormat,
                    format!("serialize save tape: {e}"),
                )
            })?;
            let tape = Tape::from_json(&s).map_err(classify_tape_from_json_err)?;
            return Ok(LoadedTape {
                tape,
                stand_in_turns,
            });
        }
    }
    Err(TapeError::new(
        RejectCategory::UnrecognizedEnvelope,
        "unrecognized tape/archive JSON envelope",
    ))
}

/// Strictly verify `initial_hash` and EVERY `turn.hash` in the tape (0 mismatches allowed).
fn verify_tape_hashes(tape: &Tape) -> Result<(), TapeError> {
    let mut state =
        try_new_game(&tape.setup).map_err(|e| TapeError::new(RejectCategory::InvalidSetup, e))?;
    let got_initial = state.hash();
    if got_initial != tape.initial_hash {
        return Err(TapeError::new(
            RejectCategory::InitialHashMismatch,
            format!(
                "initial_hash mismatch: expected {}, got {}",
                tape.initial_hash, got_initial
            ),
        ));
    }
    for (idx, turn) in tape.turns.iter().enumerate() {
        if state.turn != turn.turn {
            return Err(TapeError::new(
                RejectCategory::TurnSequenceMismatch,
                format!(
                    "turn index {idx}: state.turn={} != tape.turn={}",
                    state.turn, turn.turn
                ),
            ));
        }
        let expected = parse_hash(&turn.hash)
            .map_err(|e| TapeError::new(RejectCategory::InvalidTapeFormat, e))?;
        state = resolve_turn(&state, &turn.orders).0;
        let got = state.hash();
        if got != expected {
            return Err(TapeError::new(
                RejectCategory::TurnHashMismatch,
                format!(
                    "turn {} hash mismatch: expected {}, got {}",
                    turn.turn, expected, got
                ),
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
    let base = ScriptedBrain::with_difficulty(faction, seed, player, AiDifficulty::Normal);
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
        assert!(ok, "operations gene must exist for Defense rusher");
        let mut base =
            ScriptedBrain::with_params(faction, seed, player, AiDifficulty::Normal, &params);
        if let Some(mem) = memory {
            base.restore_opponent_memory(mem);
        }
        base.set_operation(op);
        Box::new(SearchBrain::new(base, SearchConfig::experimental_full()))
    } else {
        let mut base = match &spec.params {
            Some(params) => {
                ScriptedBrain::with_params(faction, seed, player, AiDifficulty::Normal, params)
            }
            None => ScriptedBrain::with_difficulty(faction, seed, player, AiDifficulty::Normal),
        };
        if let Some(mem) = memory {
            base.restore_opponent_memory(mem);
        }
        if let Some(cfg) = spec.op_ranker {
            base = base.with_op_ranker_config(cfg);
        }
        Box::new(SearchBrain::new(base, spec.search))
    }
}

struct TapeExtractionResult {
    positions: Vec<ExtractedPosition>,
    non_normal_ai_seats: usize,
    warmup_ai_seat_turns: u64,
    warmup_ai_order_mismatches: u64,
}

/// Verify every hash in `loaded.tape` (= 0 mismatches), then extract human early/mid-war positions
/// while warming up every seat's `OpponentMemory` and auditing AI difficulty / order replay parity.
fn extract_positions_from_tape(
    source_name: &str,
    loaded: &LoadedTape,
    extract_cfg: &ExtractConfig,
    manifest: Option<&[ManifestEntry]>,
) -> Result<TapeExtractionResult, String> {
    // Strict full-tape verification (initial_hash + every turn.hash == 0 mismatches).
    verify_tape_hashes(&loaded.tape).map_err(|e| e.format(true))?;
    extract_positions_from_verified_tape(source_name, loaded, extract_cfg, manifest)
}

/// Pick the first fog-explored enemy city the human captured strictly inside
/// `[branch_turn, branch_turn + war_window)` (matching `run_branch`'s exclusive `T+window` bound),
/// falling back to the explored enemy city nearest the attacker's army.
fn select_auto_target_city<'a>(
    state: &GameState,
    atk: PlayerId,
    branch_turn: u32,
    war_window: u32,
    known_enemy_cities: &[&'a legatum_core::view::CityView],
    human_captures_by_turn: &[(u32, PlayerId, CityId, PlayerId)],
) -> &'a legatum_core::view::CityView {
    let captured_target = human_captures_by_turn.iter().find_map(|&(ct, to, cid, _)| {
        if to == atk && in_war_window(ct, branch_turn, war_window) {
            known_enemy_cities.iter().copied().find(|c| c.id == cid)
        } else {
            None
        }
    });
    captured_target.unwrap_or_else(|| {
        *known_enemy_cities
            .iter()
            .min_by_key(|c| {
                (
                    !c.visible,
                    min_army_dist(state, atk, c.pos),
                    min_city_or_unit_dist(state, atk, c.pos),
                    c.id.0,
                )
            })
            .expect("non-empty known_enemy_cities")
    })
}

type RawPositionTuple = ((u64, u64), u32, u8, u8, u32);

/// Reject duplicate `(game, turn, attacker, defender, city)` tuples and duplicate
/// `branch_state_id`s across extracted positions before assigning sequential IDs.
fn validate_unique_extracted_positions(positions: &[ExtractedPosition]) -> Result<(), String> {
    let mut seen_tuples: BTreeSet<RawPositionTuple> = BTreeSet::new();
    let mut seen_branch_ids: BTreeSet<&str> = BTreeSet::new();
    for pos in positions {
        let key = (
            pos.raw_game_key,
            pos.meta.branch_turn,
            pos.meta.attacker,
            pos.meta.defender,
            pos.meta.target_city,
        );
        if !seen_tuples.insert(key) {
            return Err(format!(
                "duplicate position tuple at T{} (attacker=p{}, defender=p{}, target_city={}); duplicate manifest entries and tape aliases are rejected",
                pos.meta.branch_turn, pos.meta.attacker, pos.meta.defender, pos.meta.target_city
            ));
        }
        if !seen_branch_ids.insert(pos.meta.branch_state_id.as_str()) {
            return Err(format!(
                "duplicate branch_state_id `{}` at T{} (attacker=p{}, defender=p{}, target_city={})",
                pos.meta.branch_state_id,
                pos.meta.branch_turn,
                pos.meta.attacker,
                pos.meta.defender,
                pos.meta.target_city
            ));
        }
    }
    Ok(())
}

/// Extract positions from a tape whose hashes have ALREADY been verified (= 0 mismatches).
fn extract_positions_from_verified_tape(
    source_name: &str,
    loaded: &LoadedTape,
    extract_cfg: &ExtractConfig,
    manifest: Option<&[ManifestEntry]>,
) -> Result<TapeExtractionResult, String> {
    let tape = &loaded.tape;
    let raw_game_key = (tape.setup.seed, tape.initial_hash);
    let non_normal_ai_seats = tape
        .setup
        .players
        .iter()
        .filter(|p| !p.is_human && p.difficulty != AiDifficulty::Normal)
        .count();

    // 1. Determine which turns to inspect & record human city captures within the tape (for
    //    identifying the exact fog-explored target city a human rushed). Exclude turns where an
    //    archive `stand_ins` entry records that an AI played the human seat.
    let mut human_captures_by_turn: Vec<(u32, PlayerId, CityId, PlayerId)> = Vec::new();
    let mut candidate_declarations: Vec<(u32, PlayerId, TeamId)> = Vec::new();
    let mut available_turns: BTreeSet<u32> = BTreeSet::new();
    {
        let mut state = try_new_game(&tape.setup)?;
        for turn in &tape.turns {
            available_turns.insert(turn.turn);
            for p in state.players.iter().filter(|p| p.is_human && p.alive) {
                if loaded.is_stand_in(turn.turn, p.id.0) {
                    continue;
                }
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
                    && !loaded.is_stand_in(turn.turn, to.0)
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

    // In manifest mode, fail loudly if any entry targets a turn not present in the tape.
    for entry in &manifest_entries {
        if !available_turns.contains(&entry.branch_turn) {
            return Err(format!(
                "manifest entry for `{}` T{}: branch_turn not present in tape ({} turns)",
                entry.source_name,
                entry.branch_turn,
                tape.turns.len()
            ));
        }
    }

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
        return Ok(TapeExtractionResult {
            positions: Vec::new(),
            non_normal_ai_seats,
            warmup_ai_seat_turns: 0,
            warmup_ai_order_mismatches: 0,
        });
    }

    // 2. Single forward replay T1..=needed_max_turn with Session-style OpponentMemory warmup
    //    and AI order-replay parity audit.
    let mut state = try_new_game(&tape.setup)?;
    let mut brains: BTreeMap<PlayerId, Box<dyn Brain>> = state
        .players
        .iter()
        .map(|p| {
            let brain: Box<dyn Brain> = if p.is_human {
                Box::new(build_stock_search_brain(
                    &state,
                    p.id,
                    brain_seed(state.setup.seed, p.id),
                ))
            } else {
                make_brain_with_normal_search(
                    BrainKind::Scripted,
                    &state,
                    p.id,
                    SearchConfig::fast_normal(),
                )
            };
            (p.id, brain)
        })
        .collect();
    let mut caches: BTreeMap<PlayerId, ViewCache> = BTreeMap::new();

    let mut extracted = Vec::new();
    let mut last_turn_per_defender: BTreeMap<(PlayerId, PlayerId), u32> = BTreeMap::new();
    let mut warmup_ai_seat_turns: u32 = 0;
    let mut warmup_ai_order_mismatches: u32 = 0;

    for turn in &tape.turns {
        if turn.turn > needed_max_turn {
            break;
        }

        // Snapshot pre-resolution branch state if this turn is a candidate!
        let snapshot_memories = |brains: &BTreeMap<PlayerId, Box<dyn Brain>>,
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
                if (entry.attacker as usize) >= state.players.len()
                    || (entry.defender as usize) >= state.players.len()
                {
                    return Err(format!(
                        "manifest entry for `{}` T{}: invalid player id (attacker={}, defender={}, player_count={})",
                        entry.source_name,
                        entry.branch_turn,
                        entry.attacker,
                        entry.defender,
                        state.players.len()
                    ));
                }
                let atk = PlayerId(entry.attacker);
                let def = PlayerId(entry.defender);
                let target_id = CityId(entry.target_city);
                if !state.player(atk).is_human {
                    return Err(format!(
                        "manifest entry for `{}` T{}: attacker p{} is not a human seat",
                        entry.source_name, entry.branch_turn, atk.0
                    ));
                }
                if loaded.is_stand_in(turn.turn, atk.0) {
                    return Err(format!(
                        "manifest entry for `{}` T{}: attacker p{} was AI-controlled (stand-in) on turn {}",
                        entry.source_name, entry.branch_turn, atk.0, turn.turn
                    ));
                }
                if !state.player(atk).alive {
                    return Err(format!(
                        "manifest entry for `{}` T{}: attacker p{} is not alive",
                        entry.source_name, entry.branch_turn, atk.0
                    ));
                }
                if !state.player(def).alive {
                    return Err(format!(
                        "manifest entry for `{}` T{}: defender p{} is not alive",
                        entry.source_name, entry.branch_turn, def.0
                    ));
                }
                if state.player(atk).team == state.player(def).team {
                    return Err(format!(
                        "manifest entry for `{}` T{}: attacker p{} and defender p{} are on the same team",
                        entry.source_name, entry.branch_turn, atk.0, def.0
                    ));
                }
                let Some(actual_city) = state.cities.get(&target_id) else {
                    return Err(format!(
                        "manifest entry for `{}` T{}: target city {} does not exist",
                        entry.source_name, entry.branch_turn, target_id.0
                    ));
                };
                if actual_city.owner != def {
                    return Err(format!(
                        "manifest entry for `{}` T{}: target city {} is actually owned by p{}, not manifest defender p{}",
                        entry.source_name,
                        entry.branch_turn,
                        target_id.0,
                        actual_city.owner.0,
                        def.0
                    ));
                }
                let view = player_view(&state, atk);
                let Some(city_v) = view.cities.iter().find(|c| c.id == target_id) else {
                    return Err(format!(
                        "manifest entry for `{}` T{}: target city {} is unseen in attacker p{}'s PlayerView",
                        entry.source_name, entry.branch_turn, target_id.0, atk.0
                    ));
                };
                let target_dist = min_city_or_unit_dist(&state, atk, city_v.pos);
                let branch_state_id = compute_branch_state_id(
                    raw_game_key,
                    state.hash(),
                    turn.turn,
                    atk.0,
                    def.0,
                    target_id.0,
                );
                let meta = PositionMeta {
                    position_id: String::new(),
                    game_id: String::new(),
                    branch_state_id,
                    source_name: None,
                    source_game_key: None,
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
                    non_normal_ai_seats,
                    warmup_ai_seat_turns,
                    warmup_ai_order_mismatches,
                };
                extracted.push(ExtractedPosition {
                    meta,
                    state: state.clone(),
                    memories: snapshot_memories(&brains, &state, atk),
                    raw_game_key,
                    raw_source_name: source_name.to_string(),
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
                if !state.player(atk).is_human
                    || !state.player(atk).alive
                    || loaded.is_stand_in(turn.turn, atk.0)
                {
                    continue;
                }
                let atk_mil = count_land_mil(&state, atk);
                if atk_mil < extract_cfg.min_mil {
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
                // Prefer the first explored city of `against_team` the human captured strictly
                // inside `[branch_turn, branch_turn + war_window)`; otherwise pick nearest army.
                let chosen = select_auto_target_city(
                    &state,
                    atk,
                    turn.turn,
                    extract_cfg.war_window,
                    &known_enemy_cities,
                    &human_captures_by_turn,
                );
                // Require active visibility or close army proximity so we don't pick blind fog wars.
                if !chosen.visible && min_army_dist(&state, atk, chosen.pos) > 8 {
                    continue;
                }
                // Determine `def` from the target city's actual living owner (not first team member).
                let Some(actual_city) = state.cities.get(&chosen.id) else {
                    continue;
                };
                let def = actual_city.owner;
                if !state.player(def).alive || state.player(def).team != against_team {
                    continue;
                }
                if let Some(&prev_t) = last_turn_per_defender.get(&(atk, def))
                    && turn.turn.saturating_sub(prev_t) < MIN_SAME_DEFENDER_GAP_TURNS
                {
                    continue;
                }
                let target_dist = min_city_or_unit_dist(&state, atk, chosen.pos);
                let branch_state_id = compute_branch_state_id(
                    raw_game_key,
                    state.hash(),
                    turn.turn,
                    atk.0,
                    def.0,
                    chosen.id.0,
                );
                let meta = PositionMeta {
                    position_id: String::new(),
                    game_id: String::new(),
                    branch_state_id,
                    source_name: None,
                    source_game_key: None,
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
                    non_normal_ai_seats,
                    warmup_ai_seat_turns,
                    warmup_ai_order_mismatches,
                };
                last_turn_per_defender.insert((atk, def), turn.turn);
                extracted.push(ExtractedPosition {
                    meta,
                    state: state.clone(),
                    memories: snapshot_memories(&brains, &state, atk),
                    raw_game_key,
                    raw_source_name: source_name.to_string(),
                });
            }
        }

        // Warm up every alive seat's brain before stepping and audit AI order replay parity.
        if turn.turn < needed_max_turn {
            let public = public_view(&state);
            for p in state.players.iter().filter(|p| p.alive) {
                let cache = caches.entry(p.id).or_default();
                let view = player_view_cached(&state, p.id, &public, ViewDetail::Decisions, cache);
                if let Some(brain) = brains.get_mut(&p.id) {
                    let planned = brain.orders(&view);
                    if !p.is_human {
                        warmup_ai_seat_turns += 1;
                        let recorded = turn.orders.get(&p.id).map(Vec::as_slice).unwrap_or(&[]);
                        if planned.as_slice() != recorded {
                            warmup_ai_order_mismatches += 1;
                        }
                    }
                }
            }
            state = resolve_turn(&state, &turn.orders).0;
        }
    }

    validate_unique_extracted_positions(&extracted)?;

    Ok(TapeExtractionResult {
        positions: extracted,
        non_normal_ai_seats,
        warmup_ai_seat_turns: u64::from(warmup_ai_seat_turns),
        warmup_ai_order_mismatches: u64::from(warmup_ai_order_mismatches),
    })
}

/// Assign deterministic opaque IDs (`game_01`, `pos_01`) by default; optionally attach raw source
/// names / `(seed, initial_hash)` keys when `include_source_ids` is explicitly enabled.
fn assign_position_ids(positions: &mut [ExtractedPosition], include_source_ids: bool) {
    // Sort deterministically by invariant game & position keys so independent runs on the same
    // tape corpus assign identical opaque IDs for cross-commit `--baseline-json` diffing.
    positions.sort_by(|a, b| {
        (
            a.raw_game_key,
            a.meta.branch_turn,
            a.meta.attacker,
            a.meta.defender,
            a.meta.target_city,
        )
            .cmp(&(
                b.raw_game_key,
                b.meta.branch_turn,
                b.meta.attacker,
                b.meta.defender,
                b.meta.target_city,
            ))
    });

    let mut game_ids: BTreeMap<(u64, u64), String> = BTreeMap::new();
    for (idx, pos) in positions.iter_mut().enumerate() {
        let next_game_num = game_ids.len() + 1;
        let gid = game_ids
            .entry(pos.raw_game_key)
            .or_insert_with(|| format!("game_{next_game_num:02}"))
            .clone();
        pos.meta.game_id = gid;
        pos.meta.position_id = format!("pos_{:02}", idx + 1);
        if include_source_ids {
            pos.meta.source_name = Some(pos.raw_source_name.clone());
            pos.meta.source_game_key = Some(format!(
                "{:016x}_{:016x}",
                pos.raw_game_key.0, pos.raw_game_key.1
            ));
        } else {
            pos.meta.source_name = None;
            pos.meta.source_game_key = None;
        }
    }
}

/// Compute T+window retention (`ret20`) and defense-failure (`def_lost_target_20`) from `cap20`
/// and the target city's owner team at snapshot time (`None` when the target city was razed).
fn evaluate_t20_outcome(
    cap20: bool,
    target_owner_team: Option<TeamId>,
    atk_team: TeamId,
    def_team: TeamId,
) -> (bool, bool) {
    let held_by_atk = target_owner_team == Some(atk_team);
    let held_by_def = target_owner_team == Some(def_team);
    // Offense retention requires attacker team captured AND still holds the city.
    let ret20 = cap20 && held_by_atk;
    // Defense failure (`def_lost_target_20`): attacker captured/razed the city AND defender does
    // not hold it at T+window (captured-and-razed / sacked cities count as FAILED defense).
    let def_lost_target_20 = cap20 && !held_by_def;
    (ret20, def_lost_target_20)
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

    // Rusher Operation.log telemetry (latched while op.start_turn == branch_turn so later
    // runaway_coalition operations cannot overwrite the Defense rusher's log).
    let mut op_took: Option<bool> = None;
    let mut op_attacks: Option<u32> = None;
    let mut op_outcome: Option<OperationOutcome> = None;

    let mut snapshot_t20: Option<(bool, bool, u32, u32, bool)> = None;

    while !state.finished && state.turn <= cfg.max_turn {
        let turn_now = state.turn;
        let in_window = in_war_window(turn_now, branch_turn, cfg.war_window);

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

        // Capture Defense rusher Operation.log while our injected operation is active/ending.
        if arm.is_defense()
            && let Some(op) = brains
                .get(&atk)
                .and_then(|b| b.opponent_memory())
                .and_then(|m| m.campaigns.operation)
            && op.start_turn == branch_turn
        {
            op_took = Some(op.log.took);
            op_attacks = Some(op.log.attacks);
            op_outcome = Some(op.outcome);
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
                    // Automatic sack on capture (e.g. Celts) emits
                    // CityRazed without CityCaptured — still counts as attacker taking/destroying target.
                    Event::CityRazed { city, by, .. }
                        if *city == target_city && next.player(*by).team == atk_team =>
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
            let target_owner_team = state
                .cities
                .get(&target_city)
                .map(|c| state.player(c.owner).team);
            let (ret20, def_lost_target_20) =
                evaluate_t20_outcome(cap20, target_owner_team, atk_team, def_team);
            let atk_c = state.cities.values().filter(|c| c.owner == atk).count() as u32;
            let def_c = state.cities.values().filter(|c| c.owner == def).count() as u32;
            let def_alive = state.player(def).alive;
            snapshot_t20 = Some((ret20, def_lost_target_20, atk_c, def_c, def_alive));
        }
    }

    let (ret20, def_lost_target_20, atk_cities_20, def_cities_20, def_alive_20) = snapshot_t20
        .unwrap_or_else(|| {
            let target_owner_team = state
                .cities
                .get(&target_city)
                .map(|c| state.player(c.owner).team);
            let (ret20, def_lost_target_20) =
                evaluate_t20_outcome(cap20, target_owner_team, atk_team, def_team);
            let atk_c = state.cities.values().filter(|c| c.owner == atk).count() as u32;
            let def_c = state.cities.values().filter(|c| c.owner == def).count() as u32;
            (
                ret20,
                def_lost_target_20,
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
        branch_state_id: pos.meta.branch_state_id.clone(),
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
        op_took,
        op_attacks,
        op_outcome,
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
        // 3-term Cornish-Fisher expansion (Abramowitz & Stegun 26.7.5) around z_{0.975};
        // absolute error < 3e-6 for df > 30.
        let z = 1.959_963_984_540_054_f64;
        let d = df as f64;
        let z2 = z * z;
        let z3 = z2 * z;
        let z5 = z3 * z2;
        let z7 = z5 * z2;
        Some(
            z + (z3 + z) / (4.0 * d)
                + (5.0 * z5 + 16.0 * z3 + 3.0 * z) / (96.0 * d * d)
                + (3.0 * z7 + 19.0 * z5 + 17.0 * z3 - 15.0 * z) / (384.0 * d * d * d),
        )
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

/// Cluster-robust 95% CI for a proportion in `[0, 1]`, clamping CI bounds to `[0.0, 1.0]`.
fn cluster_proportion_ci(obs: &[(&str, f64)]) -> ClusterCi {
    let mut ci = cluster_ci(obs);
    ci.ci_lo = ci.ci_lo.map(|v| v.clamp(0.0, 1.0));
    ci.ci_hi = ci.ci_hi.map(|v| v.clamp(0.0, 1.0));
    ci
}

/// Cluster-robust 95% CI for a paired difference of proportions in `[-1, 1]`, clamping bounds to `[-1.0, 1.0]`.
fn cluster_proportion_diff_ci(obs: &[(&str, f64)]) -> ClusterCi {
    let mut ci = cluster_ci(obs);
    ci.ci_lo = ci.ci_lo.map(|v| v.clamp(-1.0, 1.0));
    ci.ci_hi = ci.ci_hi.map(|v| v.clamp(-1.0, 1.0));
    ci
}

/// Game-clustered delta-method 95% CI for relative reduction `(base_mean - cand_mean) / base_mean`.
/// Clamps the upper bound to `<= 1.0` (100%).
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
        Some(tc) => (
            Some((rel - tc * se).min(1.0)),
            Some((rel + tc * se).min(1.0)),
        ),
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

fn op_outcome_label(outcome: OperationOutcome) -> &'static str {
    match outcome {
        OperationOutcome::Running => "running",
        OperationOutcome::Captured => "captured",
        OperationOutcome::Expired => "expired",
        OperationOutcome::TargetGone => "target_gone",
        OperationOutcome::TargetTaken => "target_taken",
        OperationOutcome::Peace => "peace",
        OperationOutcome::RosterLost => "roster_lost",
        OperationOutcome::DeclarationBlocked => "declaration_blocked",
        OperationOutcome::PlanEnded => "plan_ended",
    }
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

    let prop_ci = |f: fn(&GameRecord) -> f64| -> ClusterCi {
        let obs: Vec<(&str, f64)> = records.iter().map(|r| (r.game_id.as_str(), f(r))).collect();
        cluster_proportion_ci(&obs)
    };
    let num_ci = |f: fn(&GameRecord) -> f64| -> ClusterCi {
        let obs: Vec<(&str, f64)> = records.iter().map(|r| (r.game_id.as_str(), f(r))).collect();
        cluster_ci(&obs)
    };

    let has_defense = records.iter().any(|r| r.arm.is_defense());
    let (rusher_activation_rate, rusher_mean_attacks, rusher_outcomes) = if has_defense {
        let def_only: Vec<&GameRecord> = records
            .iter()
            .copied()
            .filter(|r| r.arm.is_defense())
            .collect();
        let n_def = def_only.len().max(1) as f64;
        let took_count = def_only.iter().filter(|r| r.op_took == Some(true)).count();
        let mean_atk = def_only
            .iter()
            .map(|r| f64::from(r.op_attacks.unwrap_or(0)))
            .sum::<f64>()
            / n_def;
        let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
        for r in &def_only {
            let key = r
                .op_outcome
                .map(op_outcome_label)
                .unwrap_or("none")
                .to_string();
            *outcomes.entry(key).or_insert(0) += 1;
        }
        (Some(took_count as f64 / n_def), Some(mean_atk), outcomes)
    } else {
        (None, None, BTreeMap::new())
    };

    Some(SuiteSummary {
        n_games: records.len(),
        n_positions: positions.len(),
        n_distinct_games: games.len(),
        unfinished_games,
        mean_end_turn,
        cap20: prop_ci(|r| if r.cap20 { 1.0 } else { 0.0 }),
        ret20: prop_ci(|r| if r.ret20 { 1.0 } else { 0.0 }),
        def_lost_target_20: prop_ci(|r| if r.def_lost_target_20 { 1.0 } else { 0.0 }),
        atk_win: prop_ci(|r| if r.atk_win { 1.0 } else { 0.0 }),
        def_win: prop_ci(|r| if r.def_win { 1.0 } else { 0.0 }),
        def_alive_end: prop_ci(|r| if r.def_alive_end { 1.0 } else { 0.0 }),
        city_hits_20: num_ci(|r| r.city_hits_20 as f64),
        def_idle_settler_war: num_ci(|r| r.def_idle_settler_war as f64),
        def_idle_settler_any_war: num_ci(|r| r.def_idle_settler_any_war as f64),
        def_idle_settler_peace: num_ci(|r| r.def_idle_settler_peace as f64),
        atk_idle_settler_war: num_ci(|r| r.atk_idle_settler_war as f64),
        rusher_activation_rate,
        rusher_mean_attacks,
        rusher_outcomes,
    })
}

fn arm_position_stats(records: &[&GameRecord]) -> Option<ArmPositionStats> {
    if records.is_empty() {
        return None;
    }
    let n = records.len() as f64;
    let rusher_activation_rate = if records.iter().any(|r| r.arm.is_defense()) {
        Some(records.iter().filter(|r| r.op_took == Some(true)).count() as f64 / n)
    } else {
        None
    };
    Some(ArmPositionStats {
        n_salts: records.len(),
        cap20_rate: records.iter().filter(|r| r.cap20).count() as f64 / n,
        ret20_rate: records.iter().filter(|r| r.ret20).count() as f64 / n,
        def_lost_target_20_rate: records.iter().filter(|r| r.def_lost_target_20).count() as f64 / n,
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
        rusher_activation_rate,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_report(
    label: String,
    candidate_spec: &BrainSpec,
    cfg: &EvalConfig,
    tapes_verified: usize,
    tapes_rejected: Vec<TapeReject>,
    warmup_audit: WarmupAudit,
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

    let ranker_meta = op_ranker_meta_from_config(candidate_spec.op_ranker.as_ref());
    BenchReport {
        schema_version: BENCH_SCHEMA_VERSION,
        rules_version: legatum_core::RULES_VERSION,
        label,
        search_label: candidate_spec.search.label(),
        op_ranker_weights_hash: ranker_meta.as_ref().map(|m| m.weights_hash.clone()),
        op_ranker_score_unit: ranker_meta.as_ref().map(|m| m.score_unit.clone()),
        op_ranker_margin: ranker_meta.as_ref().map(|m| m.margin),
        op_ranker_op_turns: ranker_meta.as_ref().map(|m| m.op_turns),
        op_ranker_cooldown: ranker_meta.as_ref().map(|m| m.cooldown),
        all_seats: cfg.all_seats,
        suite: cfg.suite,
        rusher: cfg.rusher,
        salts: cfg.salts,
        salt_start: cfg.salt_start,
        max_turn: cfg.max_turn,
        war_window: cfg.war_window,
        op_turns: cfg.op_turns,
        op_radius: cfg.op_radius,
        tapes_verified,
        tapes_rejected,
        warmup_audit,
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

type PairKey = (String, String, String, BenchArm, u64);

fn pair_key(r: &GameRecord) -> PairKey {
    (
        r.game_id.clone(),
        r.position_id.clone(),
        r.branch_state_id.clone(),
        r.arm,
        r.salt,
    )
}

fn paired_proportion_diff(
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
        delta: cluster_proportion_diff_ci(&obs),
    }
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
        cap20: paired_proportion_diff(pairs, |r| if r.cap20 { 1.0 } else { 0.0 }),
        ret20: paired_proportion_diff(pairs, |r| if r.ret20 { 1.0 } else { 0.0 }),
        atk_win: paired_proportion_diff(pairs, |r| if r.atk_win { 1.0 } else { 0.0 }),
        city_hits_20: paired_metric_diff(pairs, |r| r.city_hits_20 as f64),
        atk_idle_settler_war: paired_metric_diff(pairs, |r| r.atk_idle_settler_war as f64),
        def_idle_settler_war: paired_metric_diff(pairs, |r| r.def_idle_settler_war as f64),
    })
}

fn build_defense_diff(pairs: &[(&GameRecord, &GameRecord)]) -> Option<DefenseDiffSummary> {
    if pairs.is_empty() {
        return None;
    }
    let n = pairs.len() as f64;
    let positions: BTreeSet<&str> = pairs.iter().map(|(b, _)| b.position_id.as_str()).collect();
    let games: BTreeSet<&str> = pairs.iter().map(|(b, _)| b.game_id.as_str()).collect();
    let baseline_successful_rushes = pairs.iter().filter(|(b, _)| b.def_lost_target_20).count();
    let candidate_successful_rushes = pairs.iter().filter(|(_, c)| c.def_lost_target_20).count();
    let baseline_rusher_activation_rate = pairs
        .iter()
        .filter(|(b, _)| b.op_took == Some(true))
        .count() as f64
        / n;
    let candidate_rusher_activation_rate = pairs
        .iter()
        .filter(|(_, c)| c.op_took == Some(true))
        .count() as f64
        / n;
    let baseline_rusher_mean_attacks = pairs
        .iter()
        .map(|(b, _)| f64::from(b.op_attacks.unwrap_or(0)))
        .sum::<f64>()
        / n;
    let candidate_rusher_mean_attacks = pairs
        .iter()
        .map(|(_, c)| f64::from(c.op_attacks.unwrap_or(0)))
        .sum::<f64>()
        / n;
    let rel_obs: Vec<(&str, f64, f64)> = pairs
        .iter()
        .map(|(b, c)| {
            (
                b.game_id.as_str(),
                if b.def_lost_target_20 { 1.0 } else { 0.0 },
                if c.def_lost_target_20 { 1.0 } else { 0.0 },
            )
        })
        .collect();
    Some(DefenseDiffSummary {
        n_pairs: pairs.len(),
        n_positions: positions.len(),
        n_distinct_games: games.len(),
        baseline_unfinished: pairs.iter().filter(|(b, _)| b.unfinished).count(),
        candidate_unfinished: pairs.iter().filter(|(_, c)| c.unfinished).count(),
        baseline_successful_rushes,
        candidate_successful_rushes,
        baseline_rusher_activation_rate,
        candidate_rusher_activation_rate,
        baseline_rusher_mean_attacks,
        candidate_rusher_mean_attacks,
        cap20: paired_proportion_diff(pairs, |r| if r.cap20 { 1.0 } else { 0.0 }),
        ret20: paired_proportion_diff(pairs, |r| if r.ret20 { 1.0 } else { 0.0 }),
        def_lost_target_20: paired_proportion_diff(pairs, |r| {
            if r.def_lost_target_20 { 1.0 } else { 0.0 }
        }),
        def_lost_target_20_rel_reduction: cluster_rel_reduction_ci(&rel_obs),
        def_win: paired_proportion_diff(pairs, |r| if r.def_win { 1.0 } else { 0.0 }),
        def_alive_end: paired_proportion_diff(pairs, |r| if r.def_alive_end { 1.0 } else { 0.0 }),
        def_idle_settler_war: paired_metric_diff(pairs, |r| r.def_idle_settler_war as f64),
        def_idle_settler_any_war: paired_metric_diff(pairs, |r| r.def_idle_settler_any_war as f64),
        def_idle_settler_peace: paired_metric_diff(pairs, |r| r.def_idle_settler_peace as f64),
    })
}

fn position_identity_mismatch(base: &PositionMeta, cand: &PositionMeta) -> Option<String> {
    let mut diffs = Vec::new();
    if base.game_id != cand.game_id {
        diffs.push(format!("game_id ({} vs {})", base.game_id, cand.game_id));
    }
    if base.branch_state_id != cand.branch_state_id {
        diffs.push(format!(
            "branch_state_id ({} vs {})",
            base.branch_state_id, cand.branch_state_id
        ));
    }
    if let (Some(bk), Some(ck)) = (&base.source_game_key, &cand.source_game_key)
        && bk != ck
    {
        diffs.push(format!("source_game_key ({bk} vs {ck})"));
    }
    if base.branch_turn != cand.branch_turn {
        diffs.push(format!(
            "branch_turn ({} vs {})",
            base.branch_turn, cand.branch_turn
        ));
    }
    if base.attacker != cand.attacker {
        diffs.push(format!("attacker ({} vs {})", base.attacker, cand.attacker));
    }
    if base.defender != cand.defender {
        diffs.push(format!("defender ({} vs {})", base.defender, cand.defender));
    }
    if base.attacker_faction != cand.attacker_faction {
        diffs.push(format!(
            "attacker_faction ({:?} vs {:?})",
            base.attacker_faction, cand.attacker_faction
        ));
    }
    if base.defender_faction != cand.defender_faction {
        diffs.push(format!(
            "defender_faction ({:?} vs {:?})",
            base.defender_faction, cand.defender_faction
        ));
    }
    if base.target_city != cand.target_city {
        diffs.push(format!(
            "target_city ({} vs {})",
            base.target_city, cand.target_city
        ));
    }
    if base.target_name != cand.target_name {
        diffs.push(format!(
            "target_name ({} vs {})",
            base.target_name, cand.target_name
        ));
    }
    if base.target_walled != cand.target_walled {
        diffs.push(format!(
            "target_walled ({} vs {})",
            base.target_walled, cand.target_walled
        ));
    }
    if base.target_visible != cand.target_visible {
        diffs.push(format!(
            "target_visible ({} vs {})",
            base.target_visible, cand.target_visible
        ));
    }
    if base.target_dist != cand.target_dist {
        diffs.push(format!(
            "target_dist ({} vs {})",
            base.target_dist, cand.target_dist
        ));
    }
    if base.attacker_mil != cand.attacker_mil {
        diffs.push(format!(
            "attacker_mil ({} vs {})",
            base.attacker_mil, cand.attacker_mil
        ));
    }
    if base.defender_mil != cand.defender_mil {
        diffs.push(format!(
            "defender_mil ({} vs {})",
            base.defender_mil, cand.defender_mil
        ));
    }
    if base.attacker_gold != cand.attacker_gold {
        diffs.push(format!(
            "attacker_gold ({} vs {})",
            base.attacker_gold, cand.attacker_gold
        ));
    }
    if base.defender_gold != cand.defender_gold {
        diffs.push(format!(
            "defender_gold ({} vs {})",
            base.defender_gold, cand.defender_gold
        ));
    }
    if base.player_count != cand.player_count {
        diffs.push(format!(
            "player_count ({} vs {})",
            base.player_count, cand.player_count
        ));
    }
    if diffs.is_empty() {
        None
    } else {
        Some(format!(
            "position `{}` metadata mismatch ({})",
            base.position_id,
            diffs.join(", ")
        ))
    }
}

/// Enforce 1-to-1 `game_id <-> source_game_key` consistency across any set of positions
/// (single report or paired baseline+candidate reports chained together), while allowing
/// `source_game_key` to be omitted (`None`) on any individual position.
fn validate_source_game_key_bijection<'a>(
    scope: &str,
    positions: impl IntoIterator<Item = &'a PositionMeta>,
    errors: &mut Vec<String>,
) {
    let mut gid_to_source_key: BTreeMap<&'a str, &'a str> = BTreeMap::new();
    let mut source_key_to_gid: BTreeMap<&'a str, &'a str> = BTreeMap::new();
    for pos in positions {
        let Some(ref sk) = pos.source_game_key else {
            continue;
        };
        if let Some(&prev_sk) = gid_to_source_key.get(pos.game_id.as_str())
            && prev_sk != sk.as_str()
        {
            errors.push(format!(
                "{scope} has conflicting source_game_key for `{}` (`{prev_sk}` vs `{sk}`)",
                pos.game_id
            ));
        } else {
            gid_to_source_key.insert(pos.game_id.as_str(), sk.as_str());
        }
        if let Some(&prev_gid) = source_key_to_gid.get(sk.as_str())
            && prev_gid != pos.game_id.as_str()
        {
            errors.push(format!(
                "{scope} maps identical source_game_key `{sk}` to multiple game_ids (`{prev_gid}` and `{}`)",
                pos.game_id
            ));
        } else {
            source_key_to_gid.insert(sk.as_str(), pos.game_id.as_str());
        }
    }
}

/// Validate a single `BenchReport` BEFORE pairing:
/// 1. Schema version and non-empty positions.
/// 2. Unique `position_id`, unique `(game_id, branch_turn, attacker, defender, target_city)` tuples,
///    non-empty unique `branch_state_id`s, zero reported `hash_mismatches` per position,
///    `distinct_games <= report.tapes_verified`, and 1-to-1 `game_id <-> source_game_key`
///    consistency when optional `source_game_key`s are present.
/// 3. Exact Cartesian-product record coverage against `positions × suite_arms(suite, rusher) ×
///    salt_range(salt_start, salts)` with zero missing, duplicate, or unexpected records, and
///    record-to-position identity binding (`game_id`, `branch_turn`, `branch_state_id`).
fn validate_report(side: &str, report: &BenchReport) -> Result<(), String> {
    let mut errors = Vec::new();
    if report.schema_version != BENCH_SCHEMA_VERSION {
        errors.push(format!(
            "{side} schema_version={} (expected {})",
            report.schema_version, BENCH_SCHEMA_VERSION
        ));
    }
    if report.positions.is_empty() {
        errors.push(format!("{side} report has 0 positions"));
    }
    let expected_arms = suite_arms(report.suite, report.rusher);
    if expected_arms.is_empty() {
        errors.push(format!("{side} report has 0 expected arms"));
    }
    let expected_salts = match salt_range(report.salt_start, report.salts) {
        Ok(salts) => salts,
        Err(e) => {
            errors.push(format!("{side} invalid salt range: {e}"));
            Vec::new()
        }
    };

    let mut pos_map: BTreeMap<&str, &PositionMeta> = BTreeMap::new();
    let mut seen_games: BTreeSet<&str> = BTreeSet::new();
    let mut seen_tuples: BTreeSet<(&str, u32, u8, u8, u32)> = BTreeSet::new();
    let mut seen_branch_ids: BTreeSet<&str> = BTreeSet::new();

    for pos in &report.positions {
        if pos.position_id.is_empty() {
            errors.push(format!("{side} report contains empty position_id"));
            continue;
        }
        if pos.game_id.is_empty() {
            errors.push(format!(
                "{side} position `{}` has empty game_id",
                pos.position_id
            ));
        } else {
            seen_games.insert(pos.game_id.as_str());
        }
        if pos.branch_state_id.is_empty() {
            errors.push(format!(
                "{side} position `{}` has empty branch_state_id",
                pos.position_id
            ));
        }
        if pos.hash_mismatches > 0 {
            errors.push(format!(
                "{side} position `{}` reports hash_mismatches={} (expected 0)",
                pos.position_id, pos.hash_mismatches
            ));
        }
        if pos_map.insert(pos.position_id.as_str(), pos).is_some() {
            errors.push(format!(
                "duplicate {side} position_id `{}`",
                pos.position_id
            ));
        }
        let tuple = (
            pos.game_id.as_str(),
            pos.branch_turn,
            pos.attacker,
            pos.defender,
            pos.target_city,
        );
        if !seen_tuples.insert(tuple) {
            errors.push(format!(
                "duplicate {side} position tuple (game_id={}, T{}, atk=p{}, def=p{}, city={})",
                pos.game_id, pos.branch_turn, pos.attacker, pos.defender, pos.target_city
            ));
        }
        if !pos.branch_state_id.is_empty() && !seen_branch_ids.insert(pos.branch_state_id.as_str())
        {
            errors.push(format!(
                "duplicate {side} branch_state_id `{}`",
                pos.branch_state_id
            ));
        }
    }
    if seen_games.len() > report.tapes_verified {
        errors.push(format!(
            "{side} report claims {} distinct games across positions, exceeding tapes_verified={}",
            seen_games.len(),
            report.tapes_verified
        ));
    }
    validate_source_game_key_bijection(&format!("{side} report"), &report.positions, &mut errors);

    let mut expected_keys: BTreeSet<PairKey> = BTreeSet::new();
    for pos in pos_map.values() {
        for &arm in &expected_arms {
            for &salt in &expected_salts {
                expected_keys.insert((
                    pos.game_id.clone(),
                    pos.position_id.clone(),
                    pos.branch_state_id.clone(),
                    arm,
                    salt,
                ));
            }
        }
    }

    let mut actual_keys: BTreeSet<PairKey> = BTreeSet::new();
    for rec in &report.records {
        match pos_map.get(rec.position_id.as_str()) {
            Some(pos) => {
                if rec.game_id != pos.game_id
                    || rec.branch_turn != pos.branch_turn
                    || rec.branch_state_id != pos.branch_state_id
                {
                    errors.push(format!(
                        "{side} record `{}` has (game_id={}, branch_turn={}, branch_state_id={}) != positions entry (game_id={}, branch_turn={}, branch_state_id={})",
                        rec.position_id,
                        rec.game_id,
                        rec.branch_turn,
                        rec.branch_state_id,
                        pos.game_id,
                        pos.branch_turn,
                        pos.branch_state_id
                    ));
                }
            }
            None => errors.push(format!(
                "{side} record references unknown position_id `{}`",
                rec.position_id
            )),
        }
        let k = pair_key(rec);
        if !actual_keys.insert(k.clone()) {
            errors.push(format!("duplicate {side} record key: {k:?}"));
        }
    }

    let missing_count = expected_keys.difference(&actual_keys).count();
    let unexpected_count = actual_keys.difference(&expected_keys).count();
    if missing_count > 0 || unexpected_count > 0 {
        errors.push(format!(
            "{side} incomplete/mismatched record coverage: expected {} records ({} pos × {} arms × {} salts starting at {}), got {} ({} missing, {} unexpected)",
            expected_keys.len(),
            pos_map.len(),
            expected_arms.len(),
            expected_salts.len(),
            report.salt_start,
            actual_keys.len(),
            missing_count,
            unexpected_count
        ));
    }

    if !errors.is_empty() {
        return Err(format!("invalid {side} report: {}", errors.join("; ")));
    }
    Ok(())
}

fn validate_comparable_reports(
    baseline: &BenchReport,
    candidate: &BenchReport,
) -> Result<(), String> {
    validate_report("baseline", baseline)?;
    validate_report("candidate", candidate)?;

    let mut mismatches = Vec::new();
    if baseline.rules_version != candidate.rules_version {
        mismatches.push(format!(
            "rules_version ({} vs {})",
            baseline.rules_version, candidate.rules_version
        ));
    }
    if baseline.max_turn != candidate.max_turn {
        mismatches.push(format!(
            "max_turn ({} vs {})",
            baseline.max_turn, candidate.max_turn
        ));
    }
    if baseline.war_window != candidate.war_window {
        mismatches.push(format!(
            "war_window ({} vs {})",
            baseline.war_window, candidate.war_window
        ));
    }
    if baseline.suite != candidate.suite {
        mismatches.push(format!(
            "suite ({:?} vs {:?})",
            baseline.suite, candidate.suite
        ));
    }
    if baseline.rusher != candidate.rusher {
        mismatches.push(format!(
            "rusher ({:?} vs {:?})",
            baseline.rusher, candidate.rusher
        ));
    }
    if baseline.salts != candidate.salts {
        mismatches.push(format!("salts ({} vs {})", baseline.salts, candidate.salts));
    }
    if baseline.salt_start != candidate.salt_start {
        mismatches.push(format!(
            "salt_start ({} vs {})",
            baseline.salt_start, candidate.salt_start
        ));
    }
    if baseline.all_seats != candidate.all_seats {
        mismatches.push(format!(
            "all_seats ({} vs {})",
            baseline.all_seats, candidate.all_seats
        ));
    }
    if baseline.op_turns != candidate.op_turns {
        mismatches.push(format!(
            "op_turns ({} vs {})",
            baseline.op_turns, candidate.op_turns
        ));
    }
    if baseline.op_radius != candidate.op_radius {
        mismatches.push(format!(
            "op_radius ({} vs {})",
            baseline.op_radius, candidate.op_radius
        ));
    }

    // Verify both reports' `positions` lists match 1-to-1 on every position-identifying field
    // including `branch_state_id` and non-conflicting `source_game_key` (excluding warmup audit
    // counters and optional filenames).
    let base_positions: BTreeMap<&str, &PositionMeta> = baseline
        .positions
        .iter()
        .map(|p| (p.position_id.as_str(), p))
        .collect();
    let cand_positions: BTreeMap<&str, &PositionMeta> = candidate
        .positions
        .iter()
        .map(|p| (p.position_id.as_str(), p))
        .collect();
    for (&pid, &b_pos) in &base_positions {
        match cand_positions.get(pid) {
            Some(&c_pos) => {
                if let Some(diff) = position_identity_mismatch(b_pos, c_pos) {
                    mismatches.push(diff);
                }
            }
            None => mismatches.push(format!("missing candidate position `{pid}`")),
        }
    }
    for &pid in cand_positions.keys() {
        if !base_positions.contains_key(pid) {
            mismatches.push(format!("extra candidate position `{pid}`"));
        }
    }
    validate_source_game_key_bijection(
        "paired reports",
        baseline.positions.iter().chain(candidate.positions.iter()),
        &mut mismatches,
    );

    if !mismatches.is_empty() {
        return Err(format!(
            "non-comparable reports: mismatched {}",
            mismatches.join("; ")
        ));
    }
    Ok(())
}

fn ci_strictly_positive(ci: &ClusterCi) -> bool {
    ci.n_clusters >= MIN_G5_GAMES
        && ci.df >= MIN_G5_GAMES - 1
        && ci.ci_lo.is_some_and(|lo| lo > 0.0)
}

fn ci_non_negative(ci: &ClusterCi) -> bool {
    ci.n_clusters >= MIN_G5_GAMES
        && ci.df >= MIN_G5_GAMES - 1
        && ci.ci_lo.is_some_and(|lo| lo >= -1e-12)
}

fn diff_reports(
    baseline: &BenchReport,
    candidate: &BenchReport,
) -> Result<PairedDiffReport, String> {
    validate_comparable_reports(baseline, candidate)?;

    let mut base_map: BTreeMap<PairKey, &GameRecord> = BTreeMap::new();
    for r in &baseline.records {
        let k = pair_key(r);
        if base_map.insert(k.clone(), r).is_some() {
            return Err(format!("duplicate baseline record key: {k:?}"));
        }
    }
    let mut cand_map: BTreeMap<PairKey, &GameRecord> = BTreeMap::new();
    for r in &candidate.records {
        let k = pair_key(r);
        if cand_map.insert(k.clone(), r).is_some() {
            return Err(format!("duplicate candidate record key: {k:?}"));
        }
    }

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

    if unmatched_base > 0 || unmatched_cand > 0 {
        return Err(format!(
            "non-comparable reports: {} unmatched baseline record(s) and {} unmatched candidate record(s)",
            unmatched_base, unmatched_cand
        ));
    }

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
        let rules_ok = baseline.rules_version >= MIN_G5_RULES_VERSION;
        offense_checks.push(format!(
            "[{}] rules version: Rules {} (need Rules >= {})",
            if rules_ok { "PASS" } else { "FAIL" },
            baseline.rules_version,
            MIN_G5_RULES_VERSION
        ));

        let window_ok = baseline.war_window == G5_STANDARD_WAR_WINDOW
            && baseline.max_turn == G5_STANDARD_MAX_TURN;
        offense_checks.push(format!(
            "[{}] standard G5 window: war_window=T+{}, max_turn=T{} (need war_window=T+{}, max_turn=T{})",
            if window_ok { "PASS" } else { "FAIL" },
            baseline.war_window,
            baseline.max_turn,
            G5_STANDARD_WAR_WINDOW,
            G5_STANDARD_MAX_TURN
        ));

        let evidence_ok = o.n_positions >= MIN_G5_POSITIONS && o.n_distinct_games >= MIN_G5_GAMES;
        offense_checks.push(format!(
            "[{}] evidence floor: {} positions across {} distinct games (need >= {} positions and >= {} distinct games)",
            if evidence_ok { "PASS" } else { "FAIL" },
            o.n_positions,
            o.n_distinct_games,
            MIN_G5_POSITIONS,
            MIN_G5_GAMES
        ));

        let completed_ok = o.baseline_unfinished == 0 && o.candidate_unfinished == 0;
        offense_checks.push(format!(
            "[{}] unfinished games: baseline={}, candidate={} (need 0 in both)",
            if completed_ok { "PASS" } else { "FAIL" },
            o.baseline_unfinished,
            o.candidate_unfinished
        ));

        let cap_point_ok = o.cap20.delta.mean + 1e-12 >= G5_OFFENSE_PP_THRESHOLD;
        let cap_ci_ok = ci_strictly_positive(&o.cap20.delta);
        let cap_ok = cap_point_ok && cap_ci_ok;
        offense_checks.push(format!(
            "[{}] cap20 delta = {} (need >= +{:.1} pp AND 95% cluster CI lower bound > 0 with G >= {})",
            if cap_ok { "PASS" } else { "FAIL" },
            fmt_pp_diff_ci(&o.cap20.delta),
            G5_OFFENSE_PP_THRESHOLD * 100.0,
            MIN_G5_GAMES
        ));

        let ret_point_ok = o.ret20.delta.mean + 1e-12 >= G5_OFFENSE_PP_THRESHOLD;
        let ret_ci_ok = ci_strictly_positive(&o.ret20.delta);
        let ret_ok = ret_point_ok && ret_ci_ok;
        offense_checks.push(format!(
            "[{}] ret20 delta = {} (need >= +{:.1} pp AND 95% cluster CI lower bound > 0 with G >= {})",
            if ret_ok { "PASS" } else { "FAIL" },
            fmt_pp_diff_ci(&o.ret20.delta),
            G5_OFFENSE_PP_THRESHOLD * 100.0,
            MIN_G5_GAMES
        ));

        let wr_ok = o.atk_win.delta.mean >= -1e-12 && ci_non_negative(&o.atk_win.delta);
        offense_checks.push(format!(
            "[{}] natural-end attacker WR@T{} delta = {} ({:.1}% -> {:.1}%; need delta >= 0 AND 95% cluster CI lower bound >= 0)",
            if wr_ok { "PASS" } else { "FAIL" },
            baseline.max_turn,
            fmt_pp_diff_ci(&o.atk_win.delta),
            o.atk_win.baseline * 100.0,
            o.atk_win.candidate * 100.0
        ));

        rules_ok && window_ok && evidence_ok && completed_ok && cap_ok && ret_ok && wr_ok
    } else {
        offense_checks.push("[FAIL] no paired offense records".into());
        false
    };

    let mut defense_checks = Vec::new();
    let g5_defense_pass = if let Some(ref d) = defense {
        let rules_ok = baseline.rules_version >= MIN_G5_RULES_VERSION;
        defense_checks.push(format!(
            "[{}] rules version: Rules {} (need Rules >= {})",
            if rules_ok { "PASS" } else { "FAIL" },
            baseline.rules_version,
            MIN_G5_RULES_VERSION
        ));

        let window_ok = baseline.war_window == G5_STANDARD_WAR_WINDOW
            && baseline.max_turn == G5_STANDARD_MAX_TURN
            && baseline.op_turns == G5_STANDARD_OP_TURNS
            && baseline.op_radius == G5_STANDARD_OP_RADIUS;
        defense_checks.push(format!(
            "[{}] standard G5 window: war_window=T+{}, max_turn=T{}, op_turns={}, op_radius={} (need war_window=T+{}, max_turn=T{}, op_turns={}, op_radius={})",
            if window_ok { "PASS" } else { "FAIL" },
            baseline.war_window,
            baseline.max_turn,
            baseline.op_turns,
            baseline.op_radius,
            G5_STANDARD_WAR_WINDOW,
            G5_STANDARD_MAX_TURN,
            G5_STANDARD_OP_TURNS,
            G5_STANDARD_OP_RADIUS
        ));

        let evidence_ok = d.n_positions >= MIN_G5_POSITIONS
            && d.n_distinct_games >= MIN_G5_GAMES
            && d.baseline_successful_rushes >= MIN_G5_DEFENSE_BASE_RUSHES;
        defense_checks.push(format!(
            "[{}] evidence floor: {} positions across {} distinct games, {} baseline successful rushes (need >= {} pos, >= {} games, >= {} baseline rushes)",
            if evidence_ok { "PASS" } else { "FAIL" },
            d.n_positions,
            d.n_distinct_games,
            d.baseline_successful_rushes,
            MIN_G5_POSITIONS,
            MIN_G5_GAMES,
            MIN_G5_DEFENSE_BASE_RUSHES
        ));

        let completed_ok = d.baseline_unfinished == 0 && d.candidate_unfinished == 0;
        defense_checks.push(format!(
            "[{}] unfinished games: baseline={}, candidate={} (need 0 in both)",
            if completed_ok { "PASS" } else { "FAIL" },
            d.baseline_unfinished,
            d.candidate_unfinished
        ));

        let both_arms_ok = baseline.rusher == RusherMode::Both
            && defense_pin.is_some()
            && defense_strike.is_some();
        defense_checks.push(format!(
            "[{}] Defense arms coverage: rusher={:?}, pin_pairs={}, strike_pairs={} (need both Pin and Strike arms)",
            if both_arms_ok { "PASS" } else { "FAIL" },
            baseline.rusher,
            defense_pin.as_ref().map_or(0, |a| a.n_pairs),
            defense_strike.as_ref().map_or(0, |a| a.n_pairs)
        ));

        let check_arm_activation = |arm_name: &str,
                                    arm: Option<&DefenseDiffSummary>|
         -> (bool, String) {
            match arm {
                Some(a) => {
                    let ok = a.baseline_rusher_activation_rate + 1e-12
                        >= MIN_G5_RUSHER_ACTIVATION_RATE
                        && a.candidate_rusher_activation_rate + 1e-12
                            >= MIN_G5_RUSHER_ACTIVATION_RATE;
                    (
                        ok,
                        format!(
                            "[{}] {} arm rusher activation (`op_took`): baseline={:.1}%, candidate={:.1}% (need >= {:.0}% in both)",
                            if ok { "PASS" } else { "FAIL" },
                            arm_name,
                            a.baseline_rusher_activation_rate * 100.0,
                            a.candidate_rusher_activation_rate * 100.0,
                            MIN_G5_RUSHER_ACTIVATION_RATE * 100.0
                        ),
                    )
                }
                None => (
                    false,
                    format!(
                        "[FAIL] {} arm rusher activation missing (both Pin and Strike required)",
                        arm_name
                    ),
                ),
            }
        };
        let (pin_act_ok, pin_act_msg) = check_arm_activation("Pin", defense_pin.as_ref());
        let (strike_act_ok, strike_act_msg) =
            check_arm_activation("Strike", defense_strike.as_ref());
        defense_checks.push(pin_act_msg);
        defense_checks.push(strike_act_msg);

        let (rel_ok, rel_msg) = match &d.def_lost_target_20_rel_reduction {
            Some(rel) => {
                let point_ok = rel.mean + 1e-12 >= G5_DEFENSE_REL_REDUCTION_THRESHOLD;
                let ci_ok = ci_strictly_positive(rel);
                let ok = point_ok && ci_ok;
                (
                    ok,
                    format!(
                        "[{}] pooled def_lost_target_20 relative rush reduction = {} (need >= +{:.1}% AND 95% cluster CI lower bound > 0 with G >= {})",
                        if ok { "PASS" } else { "FAIL" },
                        fmt_pct_ci(rel),
                        G5_DEFENSE_REL_REDUCTION_THRESHOLD * 100.0,
                        MIN_G5_GAMES
                    ),
                )
            }
            None => (
                false,
                "[FAIL] pooled def_lost_target_20 relative rush reduction undefined (baseline successful rushes == 0)".into(),
            ),
        };
        defense_checks.push(rel_msg);

        let check_arm_non_regression = |arm_name: &str,
                                        arm: Option<&DefenseDiffSummary>|
         -> (bool, String) {
            match arm {
                Some(a) => {
                    let non_reg = a.candidate_successful_rushes <= a.baseline_successful_rushes;
                    let rel_str = match &a.def_lost_target_20_rel_reduction {
                        Some(ci) => format!("{:+.1}%", ci.mean * 100.0),
                        None if non_reg => "0.0% (0 -> 0 rushes)".into(),
                        None => {
                            format!("REGRESSION (0 -> {} rushes)", a.candidate_successful_rushes)
                        }
                    };
                    (
                        non_reg,
                        format!(
                            "[{}] {} arm non-regression: rush losses {} -> {} (rel reduction {}, need >= 0.0%)",
                            if non_reg { "PASS" } else { "FAIL" },
                            arm_name,
                            a.baseline_successful_rushes,
                            a.candidate_successful_rushes,
                            rel_str
                        ),
                    )
                }
                None => (
                    false,
                    format!(
                        "[FAIL] {} arm missing (both Pin and Strike required)",
                        arm_name
                    ),
                ),
            }
        };
        let (pin_ok, pin_msg) = check_arm_non_regression("Pin", defense_pin.as_ref());
        let (strike_ok, strike_msg) = check_arm_non_regression("Strike", defense_strike.as_ref());
        defense_checks.push(pin_msg);
        defense_checks.push(strike_msg);

        let non_reg_win = d.def_win.delta.mean >= -1e-12;
        let non_reg_surv = d.def_alive_end.delta.mean >= -1e-12;
        let sig_pos_outcome =
            ci_strictly_positive(&d.def_win.delta) || ci_strictly_positive(&d.def_alive_end.delta);
        let surv_win_ok = non_reg_win && non_reg_surv && sig_pos_outcome;
        defense_checks.push(format!(
            "[{}] natural-end defender WR@T{} delta = {}, survival@T{} delta = {} (need both >= 0 AND at least one 95% cluster CI lower bound > 0)",
            if surv_win_ok { "PASS" } else { "FAIL" },
            baseline.max_turn,
            fmt_pp_diff_ci(&d.def_win.delta),
            baseline.max_turn,
            fmt_pp_diff_ci(&d.def_alive_end.delta)
        ));

        rules_ok
            && window_ok
            && evidence_ok
            && completed_ok
            && both_arms_ok
            && pin_act_ok
            && strike_act_ok
            && rel_ok
            && pin_ok
            && strike_ok
            && surv_win_ok
    } else {
        defense_checks.push("[FAIL] no paired defense records".into());
        false
    };

    let g5_automated_pass = g5_offense_pass && g5_defense_pass;

    let report_ranker_meta = |r: &BenchReport| -> Option<OpRankerReportMeta> {
        Some(OpRankerReportMeta {
            weights_hash: r.op_ranker_weights_hash.clone()?,
            score_unit: r.op_ranker_score_unit.clone()?,
            margin: r.op_ranker_margin?,
            op_turns: r.op_ranker_op_turns?,
            cooldown: r.op_ranker_cooldown?,
        })
    };

    Ok(PairedDiffReport {
        schema_version: BENCH_SCHEMA_VERSION,
        rules_version: baseline.rules_version,
        baseline_label: baseline.label.clone(),
        candidate_label: candidate.label.clone(),
        baseline_search_label: Some(baseline.search_label.clone()),
        candidate_search_label: Some(candidate.search_label.clone()),
        baseline_op_ranker: report_ranker_meta(baseline),
        candidate_op_ranker: report_ranker_meta(candidate),
        unmatched_baseline_records: unmatched_base,
        unmatched_candidate_records: unmatched_cand,
        offense,
        defense,
        defense_pin,
        defense_strike,
        gates: GateVerdict {
            g5_offense_pass,
            g5_defense_pass,
            g5_automated_pass,
            offense_checks,
            defense_checks,
        },
    })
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
        "- **Schema:** `v{}` | **Rules version:** `{}` | **Search:** `{}` | **Max turn:** `T{}` | **War window:** `T+{}` | **Salts/pos:** `{}` | **Op budget/radius:** `{}t / r={}`\n",
        report.schema_version,
        report.rules_version,
        report.search_label,
        report.max_turn,
        report.war_window,
        report.salts,
        report.op_turns,
        report.op_radius
    ));
    if let (Some(h), Some(u), Some(m), Some(t), Some(c)) = (
        &report.op_ranker_weights_hash,
        &report.op_ranker_score_unit,
        report.op_ranker_margin,
        report.op_ranker_op_turns,
        report.op_ranker_cooldown,
    ) {
        md.push_str(&format!(
            "- **Op Ranker:** `sha256:{h}` | **Unit:** `{u}` | **Margin:** `{m}` | **Op turns:** `{t}` | **Cooldown:** `{c}`\n"
        ));
    }
    let distinct_games: BTreeSet<&str> = report
        .positions
        .iter()
        .map(|p| p.game_id.as_str())
        .collect();
    md.push_str(&format!(
        "- **Verified tapes:** `{}` (`0` hash mismatches) | **Rejected tapes:** `{}` | **Positions:** `{}` across `{}` distinct games\n",
        report.tapes_verified,
        report.tapes_rejected.len(),
        report.positions.len(),
        distinct_games.len()
    ));
    let wa = &report.warmup_audit;
    md.push_str(&format!(
        "- **Warmup parity audit:** non-Normal AI tapes = `{}` (seats = `{}`), AI planned-vs-recorded order mismatches = `{}/{}` ({:.1}%). *(Exact Session-memory parity holds only when all AI seats are Normal and order mismatch rate is 0.0%.)*\n\n",
        wa.tapes_with_non_normal_ai,
        wa.total_non_normal_ai_seats,
        wa.total_ai_order_mismatches,
        wa.total_ai_seat_turns,
        wa.order_mismatch_rate * 100.0
    ));

    md.push_str("## Suite Summary (Game-Clustered 95% Student-t CIs)\n\n");
    md.push_str(&format!(
        "| Suite | Games (Pos / Distinct Games) | `cap20` | `ret20` | `def_lost20` | `WR@T{0}` Atk | `WR@T{0}` Def | Def Surv@T{0} | Rusher Act / Atk | Unfinished (`T{0}`) | Mean End Turn | Def Idle Settlers (War / Peace) |\n",
        report.max_turn
    ));
    md.push_str("|---|---:|---|---|---|---|---|---|---|---:|---:|---|\n");

    let mut push_suite = |name: &str, s: &SuiteSummary| {
        let rusher_cell = match (s.rusher_activation_rate, s.rusher_mean_attacks) {
            (Some(act), Some(atk)) => format!("{:.1}% / {:.2}", act * 100.0, atk),
            _ => "—".into(),
        };
        md.push_str(&format!(
            "| **{}** | {} ({} / {}) | {} | {} | {} | {} | {} | {} | {} | {} | {:.1} | {} / {:.2} |\n",
            name,
            s.n_games,
            s.n_positions,
            s.n_distinct_games,
            fmt_pct_ci(&s.cap20),
            fmt_pct_ci(&s.ret20),
            fmt_pct_ci(&s.def_lost_target_20),
            fmt_pct_ci(&s.atk_win),
            fmt_pct_ci(&s.def_win),
            fmt_pct_ci(&s.def_alive_end),
            rusher_cell,
            s.unfinished_games,
            s.mean_end_turn,
            fmt_num_ci(&s.def_idle_settler_war),
            s.def_idle_settler_peace.mean,
        ));
    };

    if let Some(ref s) = report.offense_summary {
        push_suite("AI Offense (Normal vs Normal)", s);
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
    md.push_str("| Position | Matchup (mil, gold) | Target (walled, dist) | Offense `cap20/ret20` · `WRa` | Def-Pin `def_lost20` · `WRd/Surv` · `dIdleW` | Def-Strike `def_lost20` · `WRd/Surv` · `dIdleW` |\n");
    md.push_str("|---|---|---|---|---|---|\n");
    for p in &report.per_position {
        let m = &p.meta;
        let pos_label = match &m.source_name {
            Some(src) => format!(
                "`{}` (`{}`, `{}`) T{}",
                m.position_id, m.game_id, src, m.branch_turn
            ),
            None => format!("`{}` (`{}`) T{}", m.position_id, m.game_id, m.branch_turn),
        };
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
                s.def_lost_target_20_rate * 100.0,
                s.def_win_rate * 100.0,
                s.def_alive_end_rate * 100.0,
                s.mean_def_idle_settler_war
            ),
            None => "—".into(),
        };
        let stk_cell = match &p.defense_strike {
            Some(s) => format!(
                "{:.0}% · {:.0}%/{:.0}% · {:.1}",
                s.def_lost_target_20_rate * 100.0,
                s.def_win_rate * 100.0,
                s.def_alive_end_rate * 100.0,
                s.mean_def_idle_settler_war
            ),
            None => "—".into(),
        };
        md.push_str(&format!(
            "| {} | {:?}(m{},{}g) vs {:?}(m{},{}g) | {} (w={},d{}) | {} | {} | {} |\n",
            pos_label,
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
            match &rej.source_name {
                Some(src) => md.push_str(&format!(
                    "- `{}` (`{}`): {}\n",
                    rej.tape_id, src, rej.reason
                )),
                None => md.push_str(&format!("- `{}`: {}\n", rej.tape_id, rej.reason)),
            }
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
    if diff.baseline_search_label.is_some()
        || diff.candidate_search_label.is_some()
        || diff.baseline_op_ranker.is_some()
        || diff.candidate_op_ranker.is_some()
    {
        md.push_str(&format!(
            "- **Baseline config:** search=`{}`, op_ranker={}\n- **Candidate config:** search=`{}`, op_ranker={}\n",
            diff.baseline_search_label.as_deref().unwrap_or("unknown"),
            format_op_ranker_meta(diff.baseline_op_ranker.as_ref()),
            diff.candidate_search_label.as_deref().unwrap_or("unknown"),
            format_op_ranker_meta(diff.candidate_op_ranker.as_ref()),
        ));
    }
    md.push_str(&format!(
        "- **`G5_OFFENSE_PASS`:** `{}`\n- **`G5_DEFENSE_PASS`:** `{}`\n- **`G5_AUTOMATED_PASS`:** `{}` *(automated benchmark suite only; full Consensus RFC Gate G5 also requires held-out Rules-166+ human inputs and the preregistered 10+ game prospective human series outside this harness)*\n\n",
        diff.gates.g5_offense_pass, diff.gates.g5_defense_pass, diff.gates.g5_automated_pass
    ));
    md.push_str("## G5 Gate Policy\n\n");
    md.push_str(
        "- **Scope & Exit Code:** `G5_AUTOMATED_PASS` certifies only the automated Offense + Defense portion of Consensus RFC Gate G5 on the supplied inputs (held-out Rules-166+ human inputs and the separate 10+ game prospective human series remain required for full Gate G5). A valid run or paired diff exits `0` even when gates are `false`; automation must inspect `gates.g5_offense_pass`, `gates.g5_defense_pass`, and `gates.g5_automated_pass`.\n",
    );
    md.push_str(&format!(
        "- **Offense (`G5_OFFENSE_PASS`):** `Rules >= {}`, standard G5 window (`war_window == {}`, `max_turn == {}`), `>= {}` positions across `>= {}` distinct games (`df >= {}`), `0` unfinished games in baseline & candidate, `cap20` delta `>= +{:.0} pp` with 95% cluster CI lower bound `> 0`, `ret20` (`cap20 && held_by_atk`) delta `>= +{:.0} pp` with 95% cluster CI lower bound `> 0`, and natural-end attacker `WR` non-regression (`delta >= 0` and 95% cluster CI lower bound `>= 0`).\n",
        MIN_G5_RULES_VERSION,
        G5_STANDARD_WAR_WINDOW,
        G5_STANDARD_MAX_TURN,
        MIN_G5_POSITIONS,
        MIN_G5_GAMES,
        MIN_G5_GAMES - 1,
        G5_OFFENSE_PP_THRESHOLD * 100.0,
        G5_OFFENSE_PP_THRESHOLD * 100.0
    ));
    md.push_str(&format!(
        "- **Defense (`G5_DEFENSE_PASS`):** `Rules >= {}`, standard G5 window (`war_window == {}`, `max_turn == {}`, `op_turns == {}`, `op_radius == {}`), `>= {}` positions across `>= {}` distinct games (`df >= {}`), `>= {}` baseline successful rushes (`def_lost_target_20 = cap20 && !held_by_def`, counting captured-and-razed/sacked cities as failed defense), `0` unfinished games in baseline & candidate, BOTH `pin` and `strike` Defense arms present with rusher activation (`op_took == Some(true)`) `>= {:.0}%` on BOTH arms in BOTH baseline and candidate and neither arm regressing (`rel_reduction >= 0%`, cand losses `<=` base losses), pooled relative rush reduction `>= +{:.0}%` with 95% cluster CI lower bound `> 0`, and non-regressing defender `WR` & `survival` with at least one 95% cluster CI lower bound strictly `> 0`.\n\n",
        MIN_G5_RULES_VERSION,
        G5_STANDARD_WAR_WINDOW,
        G5_STANDARD_MAX_TURN,
        G5_STANDARD_OP_TURNS,
        G5_STANDARD_OP_RADIUS,
        MIN_G5_POSITIONS,
        MIN_G5_GAMES,
        MIN_G5_GAMES - 1,
        MIN_G5_DEFENSE_BASE_RUSHES,
        MIN_G5_RUSHER_ACTIVATION_RATE * 100.0,
        G5_DEFENSE_REL_REDUCTION_THRESHOLD * 100.0
    ));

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
            "| Natural-end attacker WR | {:.1}% | {:.1}% | {} |\n",
            o.atk_win.baseline * 100.0,
            o.atk_win.candidate * 100.0,
            fmt_pp_diff_ci(&o.atk_win.delta)
        ));
        md.push_str(&format!(
            "| Target city hits (window) | {:.2} | {:.2} | {} |\n",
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
            "## AI Defense Diff (`{}` paired games, `{}` positions, `{}` distinct games; unfinished: `{}` -> `{}`; rusher `op_took`: `{:.1}%` -> `{:.1}%`, mean attacks: `{:.2}` -> `{:.2}`)\n\n",
            d.n_pairs,
            d.n_positions,
            d.n_distinct_games,
            d.baseline_unfinished,
            d.candidate_unfinished,
            d.baseline_rusher_activation_rate * 100.0,
            d.candidate_rusher_activation_rate * 100.0,
            d.baseline_rusher_mean_attacks,
            d.candidate_rusher_mean_attacks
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
            "| **Successful rushes (`def_lost_target_20`, lower better)** | {:.1}% ({}/{}) | {:.1}% ({}/{}) | {} |\n",
            d.def_lost_target_20.baseline * 100.0,
            d.baseline_successful_rushes,
            d.n_pairs,
            d.def_lost_target_20.candidate * 100.0,
            d.candidate_successful_rushes,
            d.n_pairs,
            fmt_pp_diff_ci(&d.def_lost_target_20.delta)
        ));
        let rel_str = match &d.def_lost_target_20_rel_reduction {
            Some(ci) => fmt_pct_ci(ci),
            None => "N/A (baseline def_lost_target_20 == 0%)".into(),
        };
        md.push_str(&format!(
            "| **Relative rush reduction (`def_lost_target_20`)** | — | — | **{}** |\n",
            rel_str
        ));
        if let Some(ref pin) = diff.defense_pin {
            let pin_rel = pin
                .def_lost_target_20_rel_reduction
                .as_ref()
                .map(fmt_pct_ci)
                .unwrap_or_else(|| "N/A".into());
            md.push_str(&format!(
                "|   ↳ Pin arm `def_lost_target_20` (rel reduction) | {:.1}% ({}/{}) | {:.1}% ({}/{}) | {} |\n",
                pin.def_lost_target_20.baseline * 100.0,
                pin.baseline_successful_rushes,
                pin.n_pairs,
                pin.def_lost_target_20.candidate * 100.0,
                pin.candidate_successful_rushes,
                pin.n_pairs,
                pin_rel
            ));
        }
        if let Some(ref stk) = diff.defense_strike {
            let stk_rel = stk
                .def_lost_target_20_rel_reduction
                .as_ref()
                .map(fmt_pct_ci)
                .unwrap_or_else(|| "N/A".into());
            md.push_str(&format!(
                "|   ↳ Strike arm `def_lost_target_20` (rel reduction) | {:.1}% ({}/{}) | {:.1}% ({}/{}) | {} |\n",
                stk.def_lost_target_20.baseline * 100.0,
                stk.baseline_successful_rushes,
                stk.n_pairs,
                stk.def_lost_target_20.candidate * 100.0,
                stk.candidate_successful_rushes,
                stk.n_pairs,
                stk_rel
            ));
        }
        md.push_str(&format!(
            "| Attacker-retained rushes (`ret20`, diagnostic) | {:.1}% | {:.1}% | {} |\n",
            d.ret20.baseline * 100.0,
            d.ret20.candidate * 100.0,
            fmt_pp_diff_ci(&d.ret20.delta)
        ));
        md.push_str(&format!(
            "| Natural-end defender WR | {:.1}% | {:.1}% | {} |\n",
            d.def_win.baseline * 100.0,
            d.def_win.candidate * 100.0,
            fmt_pp_diff_ci(&d.def_win.delta)
        ));
        md.push_str(&format!(
            "| Natural-end defender survival | {:.1}% | {:.1}% | {} |\n",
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
// Tape Discovery, Verify-Before-Dedup & Suite Runner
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
            if path.is_file()
                && matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("json" | "legatum")
                )
            {
                dir_files.push(path);
            }
        }
        dir_files.sort();
        paths.extend(dir_files);
    }
    Ok(paths)
}

type NamedTape = (String, LoadedTape);
type RejectEntry = (String, TapeError);

/// Verify hashes of ALL loaded tapes BEFORE deduplicating by `(setup.seed, initial_hash)`,
/// so a corrupt longer copy can NEVER discard a valid shorter copy. Also union any archive
/// `stand_in_turns` across verified aliases of the same `(seed, initial_hash)`.
fn verify_and_dedup_tapes(
    loaded: Vec<NamedTape>,
    manifest: Option<&[ManifestEntry]>,
) -> (Vec<NamedTape>, Vec<RejectEntry>) {
    let verified_results: Vec<(String, Result<LoadedTape, TapeError>)> = loaded
        .into_par_iter()
        .map(
            |(name, loaded_tape)| match verify_tape_hashes(&loaded_tape.tape) {
                Ok(()) => (name, Ok(loaded_tape)),
                Err(err) => (name, Err(err)),
            },
        )
        .collect();

    let mut valid = Vec::new();
    let mut bad = Vec::new();
    let mut stand_ins_by_game: BTreeMap<(u64, u64), BTreeSet<(u32, u8)>> = BTreeMap::new();
    for (name, res) in verified_results {
        match res {
            Ok(loaded_tape) => {
                let key = (loaded_tape.tape.setup.seed, loaded_tape.tape.initial_hash);
                stand_ins_by_game
                    .entry(key)
                    .or_default()
                    .extend(loaded_tape.stand_in_turns.iter().copied());
                valid.push((name, loaded_tape));
            }
            Err(err) => bad.push((name, err)),
        }
    }

    for (_, loaded_tape) in &mut valid {
        let key = (loaded_tape.tape.setup.seed, loaded_tape.tape.initial_hash);
        if let Some(merged) = stand_ins_by_game.get(&key) {
            loaded_tape.stand_in_turns.extend(merged.iter().copied());
        }
    }

    if let Some(entries) = manifest {
        let needed_names: BTreeSet<&str> = entries.iter().map(|e| e.source_name.as_str()).collect();
        let mut by_name: BTreeMap<String, LoadedTape> = BTreeMap::new();
        for (name, loaded_tape) in valid {
            if needed_names.contains(name.as_str()) {
                match by_name.get(&name) {
                    Some(existing) if existing.tape.turns.len() >= loaded_tape.tape.turns.len() => {
                    }
                    _ => {
                        by_name.insert(name, loaded_tape);
                    }
                }
            }
        }
        return (by_name.into_iter().collect(), bad);
    }

    let mut dedup: BTreeMap<(u64, u64), (String, LoadedTape)> = BTreeMap::new();
    for (name, loaded_tape) in valid {
        let key = (loaded_tape.tape.setup.seed, loaded_tape.tape.initial_hash);
        match dedup.get(&key) {
            Some((existing_name, existing))
                if existing.tape.turns.len() > loaded_tape.tape.turns.len()
                    || (existing.tape.turns.len() == loaded_tape.tape.turns.len()
                        && existing_name <= &name) => {}
            _ => {
                dedup.insert(key, (name, loaded_tape));
            }
        }
    }
    (dedup.into_values().collect(), bad)
}

#[allow(clippy::type_complexity)]
fn load_and_extract_from_raw(
    raw_inputs: Vec<(String, Result<String, String>)>,
    extract_cfg: &ExtractConfig,
    manifest: Option<&[ManifestEntry]>,
    include_source_ids: bool,
) -> Result<(usize, Vec<TapeReject>, WarmupAudit, Vec<ExtractedPosition>), String> {
    if let Some(entries) = manifest
        && entries.is_empty()
    {
        return Err("positions manifest is empty".into());
    }

    let mut loaded: Vec<NamedTape> = Vec::new();
    let mut raw_rejected: Vec<RejectEntry> = Vec::new();

    for (name, raw_res) in raw_inputs {
        match raw_res {
            Ok(raw) => match load_tape_from_str(&raw) {
                Ok(tape) => loaded.push((name, tape)),
                Err(e) => raw_rejected.push((name, e)),
            },
            Err(read_err) => {
                raw_rejected.push((name, TapeError::new(RejectCategory::ReadError, read_err)))
            }
        }
    }

    // Strictly verify hashes BEFORE deduplicating by (seed, initial_hash).
    let (unique_tapes, hash_rejected) = verify_and_dedup_tapes(loaded, manifest);
    raw_rejected.extend(hash_rejected);

    // Fail loudly if any manifest-referenced file is missing or failed verification.
    if let Some(entries) = manifest {
        let verified_names: BTreeSet<&str> = unique_tapes.iter().map(|(n, _)| n.as_str()).collect();
        let rejected_map: BTreeMap<&str, &TapeError> =
            raw_rejected.iter().map(|(n, e)| (n.as_str(), e)).collect();
        let mut missing = Vec::new();
        for entry in entries {
            if !verified_names.contains(entry.source_name.as_str()) {
                if let Some(err) = rejected_map.get(entry.source_name.as_str()) {
                    missing.push(format!(
                        "`{}` (rejected: {})",
                        entry.source_name,
                        err.format(include_source_ids)
                    ));
                } else {
                    missing.push(format!(
                        "`{}` (file not found in inputs)",
                        entry.source_name
                    ));
                }
            }
        }
        if !missing.is_empty() {
            missing.sort();
            missing.dedup();
            return Err(format!(
                "positions manifest references missing/rejected tape(s): {}",
                missing.join(", ")
            ));
        }
    }

    let results: Vec<(String, Result<TapeExtractionResult, String>)> = unique_tapes
        .par_iter()
        .map(|(name, loaded_tape)| {
            (
                name.clone(),
                extract_positions_from_verified_tape(name, loaded_tape, extract_cfg, manifest),
            )
        })
        .collect();

    let mut verified_count = 0usize;
    let mut positions = Vec::new();
    let mut warmup_audit = WarmupAudit::default();

    for (name, res) in results {
        match res {
            Ok(ext) => {
                verified_count += 1;
                if ext.non_normal_ai_seats > 0 {
                    warmup_audit.tapes_with_non_normal_ai += 1;
                    warmup_audit.total_non_normal_ai_seats += ext.non_normal_ai_seats;
                }
                warmup_audit.total_ai_seat_turns += ext.warmup_ai_seat_turns;
                warmup_audit.total_ai_order_mismatches += ext.warmup_ai_order_mismatches;
                positions.extend(ext.positions);
            }
            Err(reason) => {
                if manifest.is_some() {
                    return Err(format!("manifest extraction failed for `{name}`: {reason}"));
                }
                raw_rejected.push((
                    name,
                    TapeError::new(RejectCategory::ExtractionError, reason),
                ));
            }
        }
    }

    if let Some(entries) = manifest
        && positions.len() != entries.len()
    {
        return Err(format!(
            "positions manifest expected {} position(s), extracted {}",
            entries.len(),
            positions.len()
        ));
    }

    // Reject duplicate (game, turn, attacker, defender, city) tuples (including tape aliases)
    // BEFORE assigning sequential opaque IDs.
    validate_unique_extracted_positions(&positions)?;

    if warmup_audit.total_ai_seat_turns > 0 {
        warmup_audit.order_mismatch_rate =
            warmup_audit.total_ai_order_mismatches as f64 / warmup_audit.total_ai_seat_turns as f64;
    }

    assign_position_ids(&mut positions, include_source_ids);

    raw_rejected.sort_by(|a, b| (a.0.as_str(), a.1.category).cmp(&(b.0.as_str(), b.1.category)));
    let rejected: Vec<TapeReject> = raw_rejected
        .into_iter()
        .enumerate()
        .map(|(idx, (name, err))| TapeReject {
            tape_id: format!("rejected_{:02}", idx + 1),
            source_name: if include_source_ids { Some(name) } else { None },
            reason: err.format(include_source_ids),
        })
        .collect();

    Ok((verified_count, rejected, warmup_audit, positions))
}

#[allow(clippy::type_complexity)]
fn load_and_extract_all(
    paths: &[PathBuf],
    extract_cfg: &ExtractConfig,
    manifest: Option<&[ManifestEntry]>,
    include_source_ids: bool,
) -> Result<(usize, Vec<TapeReject>, WarmupAudit, Vec<ExtractedPosition>), String> {
    let raw_inputs: Vec<(String, Result<String, String>)> = paths
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown.json")
                .to_string();
            let raw = std::fs::read_to_string(path).map_err(|e| format!("read error: {e}"));
            (name, raw)
        })
        .collect();
    load_and_extract_from_raw(raw_inputs, extract_cfg, manifest, include_source_ids)
}

fn evaluate_suite(
    positions: &[ExtractedPosition],
    candidate_spec: &BrainSpec,
    stock_spec: &BrainSpec,
    cfg: &EvalConfig,
) -> Result<Vec<GameRecord>, String> {
    let arms = suite_arms(cfg.suite, cfg.rusher);
    let salts = salt_range(cfg.salt_start, cfg.salts)?;

    let mut jobs: Vec<(usize, BenchArm, u64)> = Vec::new();
    for pos_idx in 0..positions.len() {
        for &arm in &arms {
            for &salt in &salts {
                jobs.push((pos_idx, arm, salt));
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
    Ok(records)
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
        ps.difficulty = AiDifficulty::Normal;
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
    let mut session = Session::new_with_normal_search(
        &setup,
        |_| BrainKind::Scripted,
        SearchConfig::fast_normal(),
    );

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
    verify_tape_hashes(&tape).map_err(|e| e.format(true))?;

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

fn make_synthetic_war_tape(seed: u64, factions: [Faction; 6]) -> Result<Tape, String> {
    let setup = make_6p_setup(seed, factions, true);
    let mut session = Session::new_with_normal_search(
        &setup,
        |_| BrainKind::Scripted,
        SearchConfig::fast_normal(),
    );
    let mut human_driver = build_stock_search_brain(
        &session.state,
        PlayerId(0),
        brain_seed(setup.seed, PlayerId(0)),
    );
    let mut human_cache = ViewCache::default();

    let mut declared = false;
    for _ in 1..=60 {
        let turn = session.state.turn;
        let mut orders = session.ai_orders();
        let public = public_view(&session.state);
        let view0 = player_view_cached(
            &session.state,
            PlayerId(0),
            &public,
            ViewDetail::Decisions,
            &mut human_cache,
        );
        let mut human_orders = human_driver.orders(&view0);

        if turn < 10 {
            // Keep peace until T10 so the synthetic human war happens cleanly inside [10, 100].
            human_orders.retain(|o| !matches!(o, Order::DeclareWar { .. }));
        } else if !declared && count_land_mil(&session.state, PlayerId(0)) >= 3 {
            let candidate_city = view0
                .cities
                .iter()
                .filter(|c| {
                    c.owner != PlayerId(0)
                        && session.state.player(c.owner).alive
                        && !session.state.at_war(PlayerId(0), c.owner)
                        && (c.visible || min_army_dist(&session.state, PlayerId(0), c.pos) <= 8)
                        && min_army_dist(&session.state, PlayerId(0), c.pos) <= 18
                })
                .min_by_key(|c| {
                    (
                        !c.visible,
                        min_army_dist(&session.state, PlayerId(0), c.pos),
                        c.id.0,
                    )
                });
            if let Some(target) = candidate_city {
                let against = session.state.player(target.owner).team;
                let already_declaring = human_orders
                    .iter()
                    .any(|o| matches!(o, Order::DeclareWar { against: t, .. } if *t == against));
                if !already_declaring {
                    human_orders.push(Order::DeclareWar {
                        against,
                        breach: false,
                    });
                }
                declared = true;
            }
        }

        orders.insert(PlayerId(0), human_orders);
        let _ = session.step(&orders);
        if declared {
            break;
        }
    }

    if !declared {
        return Err(format!(
            "synthetic war tape (seed {seed}) failed to trigger a human war declaration within 60 turns"
        ));
    }
    session
        .history
        .map(|h| h.tape)
        .ok_or_else(|| "synthetic war session missing history tape".into())
}

fn make_synthetic_gate_reports() -> (BenchReport, BenchReport) {
    // 6 distinct games, 8 positions (games 1-2 have 2 positions each, games 3-6 have 1 each),
    // 2 salts per position -> 16 Offense pairs, 16 Pin pairs, 16 Strike pairs (32 Defense pairs).
    let pos_games: [(usize, usize); 8] = [
        (1, 1),
        (2, 1),
        (3, 2),
        (4, 2),
        (5, 3),
        (6, 4),
        (7, 5),
        (8, 6),
    ];

    let mut positions = Vec::new();
    let mut base_records = Vec::new();
    let mut cand_records = Vec::new();

    for (pos_num, game_num) in pos_games {
        let pid = format!("pos_{pos_num:02}");
        let gid = format!("game_{game_num:02}");
        let bsid = compute_branch_state_id(
            (10_000 + game_num as u64, 20_000 + game_num as u64),
            30_000 + pos_num as u64,
            20,
            0,
            1,
            pos_num as u32,
        );
        positions.push(PositionMeta {
            position_id: pid.clone(),
            game_id: gid.clone(),
            branch_state_id: bsid.clone(),
            source_name: None,
            source_game_key: None,
            branch_turn: 20,
            attacker: 0,
            attacker_faction: Faction::Mongols,
            defender: 1,
            defender_faction: Faction::Egypt,
            target_city: pos_num as u32,
            target_name: format!("City{pos_num}"),
            target_walled: false,
            target_visible: true,
            target_dist: 5,
            attacker_mil: 5,
            defender_mil: 4,
            attacker_gold: 100,
            defender_gold: 100,
            player_count: 6,
            hash_mismatches: 0,
            non_normal_ai_seats: 0,
            warmup_ai_seat_turns: 95,
            warmup_ai_order_mismatches: 0,
        });

        for arm in [
            BenchArm::Offense,
            BenchArm::DefensePin,
            BenchArm::DefenseStrike,
        ] {
            for salt in 0..2u64 {
                let make_rec = |cap20: bool,
                                ret20: bool,
                                def_lost_target_20: bool,
                                atk_win: bool,
                                def_win: bool,
                                def_alive_end: bool| GameRecord {
                    position_id: pid.clone(),
                    game_id: gid.clone(),
                    branch_state_id: bsid.clone(),
                    source_name: None,
                    branch_turn: 20,
                    arm,
                    salt,
                    cap20,
                    ret20,
                    def_lost_target_20,
                    city_hits_20: if cap20 { 4 } else { 1 },
                    war_turns_20: 15,
                    atk_upgrades_20: 1,
                    def_upgrades_20: 1,
                    def_buys_20: 1,
                    def_idle_settler_war: 0,
                    def_idle_settler_any_war: 0,
                    def_idle_settler_peace: 0,
                    atk_idle_settler_war: 0,
                    atk_cities_20: 3,
                    def_cities_20: 2,
                    def_alive_20: true,
                    atk_win,
                    def_win,
                    atk_alive_end: true,
                    def_alive_end,
                    unfinished: false,
                    end_turn: 220,
                    winner_team: if atk_win {
                        Some(0)
                    } else if def_win {
                        Some(1)
                    } else {
                        Some(2)
                    },
                    op_took: if arm.is_defense() { Some(true) } else { None },
                    op_attacks: if arm.is_defense() { Some(3) } else { None },
                    op_outcome: if arm.is_defense() {
                        Some(if cap20 {
                            OperationOutcome::Captured
                        } else {
                            OperationOutcome::Expired
                        })
                    } else {
                        None
                    },
                };

                match arm {
                    BenchArm::Offense => {
                        // Baseline captures on salt 0 of game 1 only; candidate captures/retains on all 6 games.
                        let b_cap = game_num == 1 && salt == 0;
                        let c_cap = true;
                        let c_win = salt == 0;
                        base_records.push(make_rec(b_cap, b_cap, b_cap, false, false, true));
                        cand_records.push(make_rec(c_cap, c_cap, c_cap, c_win, false, !c_win));
                    }
                    BenchArm::DefensePin | BenchArm::DefenseStrike => {
                        // Baseline loses target on all 32 defense games (16 Pin, 16 Strike);
                        // candidate cuts losses to 4/32 (2 Pin, 2 Strike -> 87.5% rel reduction)
                        // and improves defender survival cleanly across all 6 games.
                        let c_lost = game_num == 1 && salt == 0;
                        base_records.push(make_rec(true, true, true, true, false, false));
                        cand_records
                            .push(make_rec(c_lost, c_lost, c_lost, false, !c_lost, !c_lost));
                    }
                }
            }
        }
    }

    let make_report = |label: &str, records: Vec<GameRecord>| {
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
        BenchReport {
            schema_version: BENCH_SCHEMA_VERSION,
            rules_version: legatum_core::RULES_VERSION,
            label: label.into(),
            search_label: SearchConfig::experimental_full().label(),
            op_ranker_weights_hash: None,
            op_ranker_score_unit: None,
            op_ranker_margin: None,
            op_ranker_op_turns: None,
            op_ranker_cooldown: None,
            all_seats: false,
            suite: SuiteMode::Both,
            rusher: RusherMode::Both,
            salts: 2,
            salt_start: 0,
            max_turn: 500,
            war_window: 20,
            op_turns: 20,
            op_radius: 18,
            tapes_verified: 6,
            tapes_rejected: Vec::new(),
            warmup_audit: WarmupAudit::default(),
            positions: positions.clone(),
            offense_summary: summarize_records(&off_recs),
            defense_summary: summarize_records(&def_recs),
            defense_pin_summary: summarize_records(&def_pin_recs),
            defense_strike_summary: summarize_records(&def_strike_recs),
            per_position: Vec::new(),
            records,
        }
    };

    (
        make_report("synth-base", base_records),
        make_report("synth-cand", cand_records),
    )
}

fn run_self_test() -> Result<(), String> {
    println!("=== G5 Human Bench Self-Test ===");

    // 0. Pure-Rust SHA-256 NIST test vectors (guards `compute_branch_state_id`).
    let mut sha_hex = String::new();
    for b in sha256(b"abc") {
        let _ = write!(&mut sha_hex, "{b:02x}");
    }
    if sha_hex != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" {
        return Err(format!("sha256(\"abc\") mismatch: {sha_hex}"));
    }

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

    // 2. Corrupted hash rejection (initial_hash, turn.hash, malformed envelope) + verify-before-dedup.
    let mut bad_initial = tape1.clone();
    bad_initial.initial_hash ^= 0x1234;
    let err_init = verify_tape_hashes(&bad_initial)
        .err()
        .ok_or("corrupted initial_hash was not rejected!")?;
    if err_init.category != RejectCategory::InitialHashMismatch {
        return Err(format!("unexpected initial_hash error: {err_init:?}"));
    }

    let mut bad_turn = tape1.clone();
    bad_turn.turns[3].hash = "999999999999".into();
    let err_turn = verify_tape_hashes(&bad_turn)
        .err()
        .ok_or("corrupted turn.hash was not rejected!")?;
    if err_turn.category != RejectCategory::TurnHashMismatch {
        return Err(format!("unexpected turn hash error: {err_turn:?}"));
    }

    if load_tape_from_str("{\"not\":\"a_tape\"}").is_ok() {
        return Err("invalid tape JSON envelope was not rejected!".into());
    }

    // Verify-before-dedup: a corrupt longer copy of the same (seed, initial_hash) must NEVER
    // discard a valid shorter copy.
    let mut shorter_valid = tape1.clone();
    shorter_valid.turns.truncate(8);
    let mut longer_corrupt = tape1.clone();
    longer_corrupt.turns[10].hash = "1234567890123".into();
    let (dedup_valid, dedup_bad) = verify_and_dedup_tapes(
        vec![
            (
                "longer_corrupt.json".into(),
                LoadedTape::from_tape(longer_corrupt),
            ),
            (
                "shorter_valid.json".into(),
                LoadedTape::from_tape(shorter_valid),
            ),
        ],
        None,
    );
    if dedup_valid.len() != 1
        || dedup_valid[0].0 != "shorter_valid.json"
        || dedup_bad.len() != 1
        || dedup_bad[0].0 != "longer_corrupt.json"
    {
        return Err(format!(
            "verify-before-dedup failed: valid={:?}, bad={:?}",
            dedup_valid.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            dedup_bad
        ));
    }
    println!(
        "[PASS] Corrupted hash rejection + verify-before-dedup (valid shorter copy preserved)"
    );

    // 3. Real `extract_positions_from_tape` on synthetic recorded human-war tapes + manifest,
    //    all-AI rejection, stand-in rejection, duplicate/alias rejection, and capture cutoff.
    let war_tape1 = make_synthetic_war_tape(
        3003,
        [
            Faction::Mongols,
            Faction::Egypt,
            Faction::India,
            Faction::Rome,
            Faction::Athens,
            Faction::Sparta,
        ],
    )?;
    let war_tape2 = make_synthetic_war_tape(
        4004,
        [
            Faction::Russia,
            Faction::Germany,
            Faction::Aztecs,
            Faction::Celts,
            Faction::Byzantium,
            Faction::Switzerland,
        ],
    )?;
    let loaded_war1 = LoadedTape::from_tape(war_tape1.clone());
    let loaded_war2 = LoadedTape::from_tape(war_tape2.clone());
    let extract_cfg = ExtractConfig {
        min_branch_turn: 10,
        max_branch_turn: 100,
        min_mil: 3,
        max_positions_per_game: 3,
        war_window: 10,
    };
    let ext1 = extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_war1,
        &extract_cfg,
        None,
    )?;
    let ext2 = extract_positions_from_tape(
        "secret_human_tape_02.json",
        &loaded_war2,
        &extract_cfg,
        None,
    )?;
    if ext1.positions.is_empty() || ext2.positions.is_empty() {
        return Err(format!(
            "extract_positions_from_tape extracted 0 positions (ext1={}, ext2={})",
            ext1.positions.len(),
            ext2.positions.len()
        ));
    }
    if ext1.non_normal_ai_seats != 0
        || ext1.warmup_ai_order_mismatches != 0
        || ext2.non_normal_ai_seats != 0
        || ext2.warmup_ai_order_mismatches != 0
    {
        return Err(format!(
            "all-Normal synthetic war tape had warmup mismatches: ext1=({},{}) ext2=({},{})",
            ext1.non_normal_ai_seats,
            ext1.warmup_ai_order_mismatches,
            ext2.non_normal_ai_seats,
            ext2.warmup_ai_order_mismatches
        ));
    }

    // Verify extracted `def` matches the target city's actual owner.
    for pos in ext1.positions.iter().chain(ext2.positions.iter()) {
        let actual_owner = pos
            .state
            .cities
            .get(&CityId(pos.meta.target_city))
            .ok_or("extracted target city missing from state")?
            .owner;
        if actual_owner != PlayerId(pos.meta.defender) {
            return Err(format!(
                "extracted defender p{} != actual target city owner p{}",
                pos.meta.defender, actual_owner.0
            ));
        }
    }

    // Manifest validation: valid entry passes; invalid defender/turn/city fails loudly with Err.
    let p0 = &ext1.positions[0];
    let valid_manifest = vec![ManifestEntry {
        source_name: "secret_human_tape_01.json".into(),
        branch_turn: p0.meta.branch_turn,
        attacker: p0.meta.attacker,
        defender: p0.meta.defender,
        target_city: p0.meta.target_city,
    }];
    let m_ok = extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_war1,
        &extract_cfg,
        Some(&valid_manifest),
    )?;
    if m_ok.positions.len() != 1 {
        return Err("valid manifest entry did not extract 1 position".into());
    }
    let wrong_owner = (0..p0.state.players.len() as u8)
        .find(|&id| id != p0.meta.attacker && id != p0.meta.defender)
        .ok_or("no third player for manifest negative test")?;
    let bad_owner_manifest = vec![ManifestEntry {
        defender: wrong_owner,
        ..valid_manifest[0].clone()
    }];
    if extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_war1,
        &extract_cfg,
        Some(&bad_owner_manifest),
    )
    .is_ok()
    {
        return Err("manifest with wrong city owner was not rejected!".into());
    }
    let bad_city_manifest = vec![ManifestEntry {
        target_city: 999_999,
        ..valid_manifest[0].clone()
    }];
    if extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_war1,
        &extract_cfg,
        Some(&bad_city_manifest),
    )
    .is_ok()
    {
        return Err("manifest with nonexistent target_city was not rejected!".into());
    }
    let bad_turn_manifest = vec![ManifestEntry {
        branch_turn: 999,
        ..valid_manifest[0].clone()
    }];
    if extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_war1,
        &extract_cfg,
        Some(&bad_turn_manifest),
    )
    .is_ok()
    {
        return Err("manifest with out-of-range branch_turn was not rejected!".into());
    }

    // 3b. All-AI tape MUST be rejected in manifest mode (even when attacker/defender/city are valid)
    //     and extract 0 positions in auto mode.
    let all_ai_loaded = LoadedTape::from_tape(tape1.clone());
    let all_ai_auto =
        extract_positions_from_tape("all_ai.json", &all_ai_loaded, &extract_cfg, None)?;
    if !all_ai_auto.positions.is_empty() {
        return Err("all-AI tape unexpectedly yielded auto-extracted human positions!".into());
    }
    // Find a valid explored enemy city for seat 0 on T3 of `tape1` so the ONLY reason to reject
    // is that seat 0 is not human (reproduces peer-review Blocker 1).
    let mut ai_t3_state = try_new_game(&tape1.setup)?;
    for t in tape1.turns.iter().take(2) {
        ai_t3_state = resolve_turn(&ai_t3_state, &t.orders).0;
    }
    let ai_target = ai_t3_state
        .cities
        .values()
        .find(|c| c.owner != PlayerId(0))
        .ok_or("no enemy city on all-AI T3")?;
    let all_ai_manifest = vec![ManifestEntry {
        source_name: "all_ai.json".into(),
        branch_turn: 3,
        attacker: 0,
        defender: ai_target.owner.0,
        target_city: ai_target.id.0,
    }];
    let all_ai_err = extract_positions_from_tape(
        "all_ai.json",
        &all_ai_loaded,
        &extract_cfg,
        Some(&all_ai_manifest),
    )
    .err()
    .ok_or("all-AI tape manifest entry was not rejected!")?;
    if !all_ai_err.contains("not a human seat") {
        return Err(format!(
            "all-AI manifest rejected for wrong reason: {all_ai_err}"
        ));
    }

    // 3c. Archive `stand_ins` preservation: AI stand-in turn in a human seat MUST NOT qualify
    //     in either auto-extraction or manifest mode (both Recording and .legatum envelopes).
    let war1_json = war_tape1.to_json();
    let war1_val: Value =
        serde_json::from_str(&war1_json).map_err(|e| format!("parse war1 json: {e}"))?;
    let recording_with_stand_in = serde_json::json!({
        "tape": war1_val,
        "stand_ins": [{"turn": p0.meta.branch_turn, "seats": [p0.meta.attacker]}]
    });
    let loaded_stand_in = load_tape_from_str(&recording_with_stand_in.to_string())
        .map_err(|e| format!("load stand_in recording: {}", e.format(true)))?;
    if !loaded_stand_in.is_stand_in(p0.meta.branch_turn, p0.meta.attacker) {
        return Err("Recording stand_ins metadata was not preserved on load!".into());
    }
    let save_with_stand_in = serde_json::json!({
        "game": serde_json::json!({
            "archive": {
                "tape": war1_val,
                "stand_ins": [{"turn": p0.meta.branch_turn, "seats": [p0.meta.attacker]}]
            }
        }).to_string()
    });
    let loaded_save_stand_in = load_tape_from_str(&save_with_stand_in.to_string())
        .map_err(|e| format!("load stand_in .legatum save: {}", e.format(true)))?;
    if !loaded_save_stand_in.is_stand_in(p0.meta.branch_turn, p0.meta.attacker) {
        return Err(".legatum archive stand_ins metadata was not preserved on load!".into());
    }
    // Raw `Tape` JSON carrying an extra top-level `stand_ins` array must ALSO preserve `stand_ins`
    // (never silently discard it), and malformed top-level `stand_ins` must be rejected.
    let mut raw_with_stand_in = war1_val.clone();
    raw_with_stand_in
        .as_object_mut()
        .ok_or("war1 json was not an object")?
        .insert(
            "stand_ins".into(),
            serde_json::json!([{"turn": p0.meta.branch_turn, "seats": [p0.meta.attacker]}]),
        );
    let loaded_raw_stand_in = load_tape_from_str(&raw_with_stand_in.to_string())
        .map_err(|e| format!("load raw tape with stand_ins: {}", e.format(true)))?;
    if !loaded_raw_stand_in.is_stand_in(p0.meta.branch_turn, p0.meta.attacker) {
        return Err("raw tape top-level stand_ins metadata was not preserved on load!".into());
    }
    let raw_stand_in_auto = extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_raw_stand_in,
        &extract_cfg,
        None,
    )?;
    if !raw_stand_in_auto.positions.is_empty() {
        return Err(
            "raw tape top-level stand-in AI turn unexpectedly qualified in auto mode!".into(),
        );
    }
    if extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_raw_stand_in,
        &extract_cfg,
        Some(&valid_manifest),
    )
    .is_ok()
    {
        return Err(
            "raw tape top-level stand-in AI turn was not rejected in manifest mode!".into(),
        );
    }
    let mut raw_with_bad_stand_in = war1_val.clone();
    raw_with_bad_stand_in
        .as_object_mut()
        .ok_or("war1 json was not an object")?
        .insert("stand_ins".into(), serde_json::json!("not_an_array"));
    let bad_raw_stand_in = load_tape_from_str(&raw_with_bad_stand_in.to_string())
        .err()
        .ok_or("raw tape with malformed top-level stand_ins did not return Err!")?;
    if bad_raw_stand_in.category != RejectCategory::InvalidStandIns {
        return Err(format!(
            "malformed raw tape stand_ins returned wrong category: {:?}",
            bad_raw_stand_in.category
        ));
    }
    let stand_in_auto = extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_stand_in,
        &extract_cfg,
        None,
    )?;
    if !stand_in_auto.positions.is_empty() {
        return Err("stand-in AI turn in a human seat unexpectedly qualified in auto mode!".into());
    }
    let stand_in_err = extract_positions_from_tape(
        "secret_human_tape_01.json",
        &loaded_stand_in,
        &extract_cfg,
        Some(&valid_manifest),
    )
    .err()
    .ok_or("stand-in AI turn in a human seat was not rejected in manifest mode!")?;
    if !stand_in_err.contains("stand-in") {
        return Err(format!(
            "stand-in manifest rejected for wrong reason: {stand_in_err}"
        ));
    }
    // Supplying a raw copy (no `stand_ins`) alongside an archive copy (with `stand_ins`) must
    // preserve `stand_ins` across dedup so the stand-in turn still does not qualify.
    let (_, _, _, dedup_stand_in_positions) = load_and_extract_from_raw(
        vec![
            ("a_raw_copy.json".into(), Ok(war1_json.clone())),
            (
                "z_archive_with_stand_in.json".into(),
                Ok(recording_with_stand_in.to_string()),
            ),
        ],
        &extract_cfg,
        None,
        false,
    )?;
    if !dedup_stand_in_positions.is_empty() {
        return Err("raw tape alias stripped archive stand_ins metadata during dedup!".into());
    }

    // 3d. Duplicate manifest entry AND aliased tape copies MUST be rejected before numbering.
    let dup_manifest = vec![valid_manifest[0].clone(), valid_manifest[0].clone()];
    if load_and_extract_from_raw(
        vec![("secret_human_tape_01.json".into(), Ok(war1_json.clone()))],
        &extract_cfg,
        Some(&dup_manifest),
        false,
    )
    .is_ok()
    {
        return Err("repeated identical manifest entry was not rejected!".into());
    }
    let alias_manifest = vec![
        ManifestEntry {
            source_name: "alias_a.json".into(),
            ..valid_manifest[0].clone()
        },
        ManifestEntry {
            source_name: "alias_b.json".into(),
            ..valid_manifest[0].clone()
        },
    ];
    if load_and_extract_from_raw(
        vec![
            ("alias_a.json".into(), Ok(war1_json.clone())),
            ("alias_b.json".into(), Ok(war1_json.clone())),
        ],
        &extract_cfg,
        Some(&alias_manifest),
        false,
    )
    .is_ok()
    {
        return Err(
            "duplicate position across aliased copies of the same tape was not rejected!".into(),
        );
    }

    // 3e. Exclusive human capture cutoff alignment: capture at `branch_turn + war_window` (e.g.
    //     T21 for T1+20) MUST NOT select that city, whereas `branch_turn + war_window - 1` DOES.
    if in_war_window(21, 1, 20) || !in_war_window(20, 1, 20) || !in_war_window(1, 1, 20) {
        return Err("in_war_window exclusive bound check failed!".into());
    }
    {
        let mut cutoff_state = p0.state.clone();
        let atk = PlayerId(p0.meta.attacker);
        let def = PlayerId(p0.meta.defender);
        let view = player_view(&cutoff_state, atk);
        let mut enemy_cities: Vec<_> = view
            .cities
            .iter()
            .filter(|c| cutoff_state.player(c.owner).team == cutoff_state.player(def).team)
            .collect();
        if enemy_cities.len() < 2 {
            // Ensure at least two known enemy cities exist by adding a farther synthetic city.
            let near_city = cutoff_state
                .cities
                .get(&CityId(p0.meta.target_city))
                .cloned()
                .ok_or("target city missing in cutoff test")?;
            let far_pos = cutoff_state
                .map
                .hexes()
                .filter(|&h| {
                    cutoff_state
                        .map
                        .index(h)
                        .is_some_and(|i| cutoff_state.player(atk).explored.get(i))
                        && cutoff_state.cities.values().all(|c| c.pos != h)
                        && h.distance(near_city.pos) >= 3
                })
                .max_by_key(|&h| min_army_dist(&cutoff_state, atk, h))
                .ok_or("no explored hex for cutoff test city")?;
            let far_id = CityId(cutoff_state.cities.keys().map(|c| c.0).max().unwrap_or(0) + 1);
            let mut far_city = near_city;
            far_city.id = far_id;
            far_city.pos = far_pos;
            far_city.name = "FarCutoffCity".into();
            far_city.is_capital = false;
            cutoff_state.cities.insert(far_id, far_city);
            let view2 = player_view(&cutoff_state, atk);
            enemy_cities = view2
                .cities
                .iter()
                .filter(|c| cutoff_state.player(c.owner).team == cutoff_state.player(def).team)
                .collect();
            let nearest = select_auto_target_city(&cutoff_state, atk, 1, 20, &enemy_cities, &[]);
            let far_view = enemy_cities
                .iter()
                .copied()
                .find(|c| c.id != nearest.id)
                .ok_or("expected distinct far city")?;
            let picked_at_21 = select_auto_target_city(
                &cutoff_state,
                atk,
                1,
                20,
                &enemy_cities,
                &[(21, atk, far_view.id, def)],
            );
            if picked_at_21.id != nearest.id {
                return Err(
                    "turn-21 capture outside exclusive [1, 21) window wrongly selected far target!"
                        .into(),
                );
            }
            let picked_at_20 = select_auto_target_city(
                &cutoff_state,
                atk,
                1,
                20,
                &enemy_cities,
                &[(20, atk, far_view.id, def)],
            );
            if picked_at_20.id != far_view.id {
                return Err(
                    "turn-20 capture inside exclusive [1, 21) window did not select captured target!"
                        .into(),
                );
            }
        } else {
            let nearest = select_auto_target_city(&cutoff_state, atk, 1, 20, &enemy_cities, &[]);
            let other = enemy_cities
                .iter()
                .copied()
                .find(|c| c.id != nearest.id)
                .ok_or("expected second enemy city")?;
            let picked_at_21 = select_auto_target_city(
                &cutoff_state,
                atk,
                1,
                20,
                &enemy_cities,
                &[(21, atk, other.id, def)],
            );
            if picked_at_21.id != nearest.id {
                return Err(
                    "turn-21 capture outside exclusive [1, 21) window wrongly selected target!"
                        .into(),
                );
            }
            let picked_at_20 = select_auto_target_city(
                &cutoff_state,
                atk,
                1,
                20,
                &enemy_cities,
                &[(20, atk, other.id, def)],
            );
            if picked_at_20.id != other.id {
                return Err(
                    "turn-20 capture inside exclusive [1, 21) window did not select captured target!"
                        .into(),
                );
            }
        }
    }

    // 3f. Malformed numeric `initial_hash` redaction in BOTH JSON and Markdown default exports
    //     (reproduces peer-review Blocker 3).
    {
        let sentinel_num = "12345678901234567890";
        let mut malformed_val: Value =
            serde_json::from_str(&war1_json).map_err(|e| format!("parse war1: {e}"))?;
        malformed_val["initial_hash"] = serde_json::from_str(sentinel_num).unwrap();
        let malformed_json = malformed_val.to_string();
        let (v_cnt, rej_default, audit_default, pos_default) = load_and_extract_from_raw(
            vec![
                ("valid_secret_tape.json".into(), Ok(war1_json.clone())),
                (
                    "malformed_secret_hash.json".into(),
                    Ok(malformed_json.clone()),
                ),
            ],
            &extract_cfg,
            None,
            false,
        )?;
        if v_cnt != 1 || rej_default.len() != 1 || pos_default.is_empty() {
            return Err(format!(
                "expected 1 valid + 1 rejected tape, got valid={v_cnt}, rejected={}",
                rej_default.len()
            ));
        }
        if rej_default[0].reason != RejectCategory::InvalidTapeFormat.label() {
            return Err(format!(
                "expected fixed rejection category `invalid_tape_format`, got `{}`",
                rej_default[0].reason
            ));
        }
        let dummy_cfg = EvalConfig {
            suite: SuiteMode::Offense,
            rusher: RusherMode::Both,
            salts: 1,
            salt_start: 0,
            max_turn: 55,
            war_window: 10,
            op_turns: 10,
            op_radius: 18,
            all_seats: false,
        };
        let redaction_report = build_report(
            "redaction-check".into(),
            &BrainSpec::shipped_normal(),
            &dummy_cfg,
            v_cnt,
            rej_default,
            audit_default,
            &pos_default,
            Vec::new(),
        );
        let red_json = serde_json::to_string_pretty(&redaction_report)
            .map_err(|e| format!("serialize redaction report: {e}"))?;
        let red_md = render_report_markdown(&redaction_report);
        for forbidden in [
            sentinel_num,
            "expected a string",
            "invalid type",
            "malformed_secret_hash.json",
            "valid_secret_tape.json",
        ] {
            if red_json.contains(forbidden) {
                return Err(format!(
                    "default JSON export leaked `{forbidden}` from rejected tape!"
                ));
            }
            if red_md.contains(forbidden) {
                return Err(format!(
                    "default Markdown export leaked `{forbidden}` from rejected tape!"
                ));
            }
        }
        if !red_json.contains("invalid_tape_format") || !red_md.contains("invalid_tape_format") {
            return Err(
                "default exports missing fixed rejection category `invalid_tape_format`".into(),
            );
        }
        // Opt-in `--include-source-ids` retains source name and raw parser detail for debugging.
        let (_, rej_debug, _, _) = load_and_extract_from_raw(
            vec![
                ("valid_secret_tape.json".into(), Ok(war1_json.clone())),
                ("malformed_secret_hash.json".into(), Ok(malformed_json)),
            ],
            &extract_cfg,
            None,
            true,
        )?;
        if rej_debug.len() != 1
            || rej_debug[0].source_name.as_deref() != Some("malformed_secret_hash.json")
            || !rej_debug[0].reason.contains(sentinel_num)
        {
            return Err("opt-in --include-source-ids did not retain debug parser details!".into());
        }
    }
    println!(
        "[PASS] Real extract_positions_from_tape + human/stand-in/duplicate/alias enforcement + capture cutoff + default JSON/MD reject redaction"
    );

    // 4. End-to-end evaluation on extracted war positions: prove rusher activation (`op_took == true`),
    //    opaque IDs by default (no filenames/seeds/hashes), and JSON round-trip.
    let mut positions = Vec::new();
    positions.extend(ext1.positions);
    positions.extend(ext2.positions);
    assign_position_ids(&mut positions, false);
    let warmup_audit = WarmupAudit {
        tapes_with_non_normal_ai: 0,
        total_non_normal_ai_seats: 0,
        total_ai_seat_turns: ext1.warmup_ai_seat_turns + ext2.warmup_ai_seat_turns,
        total_ai_order_mismatches: ext1.warmup_ai_order_mismatches
            + ext2.warmup_ai_order_mismatches,
        order_mismatch_rate: 0.0,
    };
    let stock = BrainSpec::shipped_normal();
    let cfg = EvalConfig {
        suite: SuiteMode::Both,
        rusher: RusherMode::Both,
        salts: 1,
        salt_start: 0,
        max_turn: 55,
        war_window: 10,
        op_turns: 10,
        op_radius: 18,
        all_seats: false,
    };
    let records = evaluate_suite(&positions, &stock, &stock, &cfg)?;
    if records.len() != positions.len() * 3 {
        return Err(format!(
            "expected {} synthetic records, got {}",
            positions.len() * 3,
            records.len()
        ));
    }
    for r in records.iter().filter(|r| r.arm.is_defense()) {
        if r.op_took != Some(true) {
            return Err(format!(
                "Defense rusher failed to activate ({:?}, {}): op_took={:?}, outcome={:?}",
                r.arm, r.position_id, r.op_took, r.op_outcome
            ));
        }
    }
    let report = build_report(
        "synthetic-base".into(),
        &stock,
        &cfg,
        2,
        Vec::new(),
        warmup_audit,
        &positions,
        records,
    );

    let json_text = serde_json::to_string(&report).map_err(|e| format!("json serialize: {e}"))?;
    let md_report = render_report_markdown(&report);
    // Opaque IDs check: no raw filenames, seeds, or initial hashes leaked in default output.
    for forbidden in [
        "secret_human_tape_01.json",
        "secret_human_tape_02.json",
        &format!("{:016x}", war_tape1.setup.seed),
        &format!("{:016x}", war_tape1.initial_hash),
        &war_tape1.initial_hash.to_string(),
    ] {
        if json_text.contains(forbidden) || md_report.contains(forbidden) {
            return Err(format!(
                "default opaque output leaked raw source identifier `{forbidden}`"
            ));
        }
    }
    if !json_text.contains("\"game_01\"")
        || !json_text.contains("\"pos_01\"")
        || !json_text.contains("\"bs_")
    {
        return Err("default report missing opaque IDs game_01/pos_01/branch_state_id".into());
    }
    let roundtrip: BenchReport =
        serde_json::from_str(&json_text).map_err(|e| format!("json deserialize: {e}"))?;
    if roundtrip.records.len() != report.records.len() {
        return Err("JSON round-trip record count mismatch".into());
    }

    // Self-diff check: deltas must be exact 0.0 and gates must FAIL.
    let self_diff = diff_reports(&report, &roundtrip)?;
    if self_diff.gates.g5_offense_pass || self_diff.gates.g5_defense_pass {
        return Err("self-diff unexpectedly passed G5 gates!".into());
    }
    if let Some(ref o) = self_diff.offense
        && (o.cap20.delta.mean.abs() > 1e-12 || o.ret20.delta.mean.abs() > 1e-12)
    {
        return Err("self-diff offense deltas were non-zero!".into());
    }
    println!(
        "[PASS] End-to-end Offense + Defense (Pin & Strike op_took == true) + opaque IDs + JSON round-trip"
    );

    // 5. Razed target city test (`def_lost_target_20 = cap20 && !held_by_def`) + CI clamping + t_crit.
    let (razed_ret20, razed_def_lost) = evaluate_t20_outcome(true, None, TeamId(0), TeamId(1));
    if razed_ret20 || !razed_def_lost {
        return Err(format!(
            "razed target city outcome wrong: ret20={razed_ret20}, def_lost_target_20={razed_def_lost}"
        ));
    }
    let (recap_ret20, recap_def_lost) =
        evaluate_t20_outcome(true, Some(TeamId(1)), TeamId(0), TeamId(1));
    if recap_ret20 || recap_def_lost {
        return Err("defender-recaptured target city should count as successful defense".into());
    }
    let (third_ret20, third_def_lost) =
        evaluate_t20_outcome(false, Some(TeamId(2)), TeamId(0), TeamId(1));
    if third_ret20 || third_def_lost {
        return Err(
            "third-party capture with cap20=false should not count as rusher success".into(),
        );
    }
    // Check proportion CI clamping to [0, 1] and relative-reduction upper bound <= 1.0.
    let wide_prop = cluster_proportion_ci(&[("g1", 0.0), ("g2", 1.0)]);
    if wide_prop.ci_lo.is_some_and(|v| v < 0.0) || wide_prop.ci_hi.is_some_and(|v| v > 1.0) {
        return Err(format!("proportion CI escaped [0, 1]: {wide_prop:?}"));
    }
    let wide_rel =
        cluster_rel_reduction_ci(&[("g1", 1.0, 0.0), ("g2", 1.0, 0.5)]).ok_or("expected rel CI")?;
    if wide_rel.ci_hi.is_some_and(|v| v > 1.0 + 1e-12) {
        return Err(format!(
            "relative reduction CI upper bound exceeded 1.0: {wide_rel:?}"
        ));
    }
    // Check Cornish-Fisher t_crit accuracy at df=31 (exact = 2.0395134).
    let t31 = t_crit_95(31).ok_or("t_crit_95(31) returned None")?;
    if (t31 - 2.039_513_4).abs() > 3e-6 {
        return Err(format!("t_crit_95(31) error too large: got {t31}"));
    }

    // 6. Comprehensive Positive & Negative Gate Tests.
    let (base_ok, cand_ok) = make_synthetic_gate_reports();

    // 6a. Positive case: meets all evidence floors, CI exclusions, both arms, 0 unfinished -> PASS.
    let pass_diff = diff_reports(&base_ok, &cand_ok)?;
    if !pass_diff.gates.g5_offense_pass
        || !pass_diff.gates.g5_defense_pass
        || !pass_diff.gates.g5_automated_pass
    {
        return Err(format!(
            "synthetic passing diff failed gates: {:?}",
            pass_diff.gates
        ));
    }
    let md_diff = render_diff_markdown(&pass_diff);
    if !md_diff.contains("G5_OFFENSE_PASS")
        || !md_diff.contains("G5_DEFENSE_PASS")
        || !md_diff.contains("G5_AUTOMATED_PASS")
        || md_diff.contains("G5_OVERALL_PASS")
        || !md_diff.contains("prospective")
        || !md_diff.contains("def_lost_target_20")
        || !md_diff.contains("G5 Gate Policy")
    {
        return Err("Markdown diff missing required G5 automated gate fields/scope note".into());
    }

    // 6b. Negative: 1-game report -> MUST FAIL (even with 100% point deltas).
    let mut b_1g = base_ok.clone();
    let mut c_1g = cand_ok.clone();
    for p in &mut b_1g.positions {
        p.game_id = "game_01".into();
    }
    for p in &mut c_1g.positions {
        p.game_id = "game_01".into();
    }
    for r in &mut b_1g.records {
        r.game_id = "game_01".into();
    }
    for r in &mut c_1g.records {
        r.game_id = "game_01".into();
    }
    let d_1g = diff_reports(&b_1g, &c_1g)?;
    if d_1g.gates.g5_offense_pass || d_1g.gates.g5_defense_pass {
        return Err("1-game diff unexpectedly passed G5 gates!".into());
    }

    // 6c. Negative: ANY unfinished game -> MUST FAIL.
    let mut c_unfin = cand_ok.clone();
    c_unfin
        .records
        .iter_mut()
        .find(|r| r.arm == BenchArm::Offense)
        .unwrap()
        .unfinished = true;
    c_unfin
        .records
        .iter_mut()
        .find(|r| r.arm == BenchArm::DefensePin)
        .unwrap()
        .unfinished = true;
    let d_unfin = diff_reports(&base_ok, &c_unfin)?;
    if d_unfin.gates.g5_offense_pass || d_unfin.gates.g5_defense_pass {
        return Err("unfinished-game diff unexpectedly passed G5 gates!".into());
    }

    // 6d. Negative: fewer than 8 baseline successful rushes -> Defense MUST FAIL.
    let mut b_low_rush = base_ok.clone();
    let mut c_low_rush = cand_ok.clone();
    for (idx, (br, cr)) in b_low_rush
        .records
        .iter_mut()
        .zip(c_low_rush.records.iter_mut())
        .filter(|(b, _)| b.arm.is_defense())
        .enumerate()
    {
        let keep = idx < 6; // only 6 baseline rushes (< 8)
        br.cap20 = keep;
        br.ret20 = keep;
        br.def_lost_target_20 = keep;
        cr.cap20 = false;
        cr.ret20 = false;
        cr.def_lost_target_20 = false;
    }
    let d_low_rush = diff_reports(&b_low_rush, &c_low_rush)?;
    if d_low_rush.gates.g5_defense_pass {
        return Err("Defense with < 8 baseline rushes unexpectedly passed!".into());
    }

    // 6e. Negative: noisy 1 extra surviving defender (CI crosses 0) -> Defense MUST FAIL.
    let mut b_noise = base_ok.clone();
    let mut c_noise = cand_ok.clone();
    for (br, cr) in b_noise
        .records
        .iter_mut()
        .zip(c_noise.records.iter_mut())
        .filter(|(b, _)| b.arm.is_defense())
    {
        br.def_win = false;
        cr.def_win = false;
        br.def_alive_end = false;
        cr.def_alive_end =
            br.position_id == "pos_08" && br.arm == BenchArm::DefensePin && br.salt == 0;
    }
    let d_noise = diff_reports(&b_noise, &c_noise)?;
    if d_noise.gates.g5_defense_pass {
        return Err("Defense passed on 1 extra surviving defender with CI crossing 0!".into());
    }

    // 6f. Negative: single-arm Defense (Strike only) -> Defense MUST FAIL.
    let mut b_one_arm = base_ok.clone();
    let mut c_one_arm = cand_ok.clone();
    b_one_arm.rusher = RusherMode::Strike;
    c_one_arm.rusher = RusherMode::Strike;
    b_one_arm.records.retain(|r| r.arm != BenchArm::DefensePin);
    c_one_arm.records.retain(|r| r.arm != BenchArm::DefensePin);
    let d_one_arm = diff_reports(&b_one_arm, &c_one_arm)?;
    if d_one_arm.gates.g5_defense_pass {
        return Err("single-arm Strike-only Defense unexpectedly passed!".into());
    }

    // 6g. Negative: Pin regression masked by huge Strike improvement -> Defense MUST FAIL.
    let mut b_mask = base_ok.clone();
    let mut c_mask = cand_ok.clone();
    for (br, cr) in b_mask.records.iter_mut().zip(c_mask.records.iter_mut()) {
        if br.arm == BenchArm::DefensePin {
            // Baseline loses only 4 on Pin, candidate loses 6 on Pin (regression!)
            let b_lost = br.salt == 0 && matches!(br.game_id.as_str(), "game_01" | "game_02");
            let c_lost = br.salt == 0
                && matches!(
                    br.game_id.as_str(),
                    "game_01" | "game_02" | "game_03" | "game_04"
                );
            br.cap20 = b_lost;
            br.ret20 = b_lost;
            br.def_lost_target_20 = b_lost;
            cr.cap20 = c_lost;
            cr.ret20 = c_lost;
            cr.def_lost_target_20 = c_lost;
        } else if br.arm == BenchArm::DefenseStrike {
            // Strike cuts 16/16 -> 0/16 so pooled reduction is huge (+70%, CI > 0)
            br.cap20 = true;
            br.ret20 = true;
            br.def_lost_target_20 = true;
            cr.cap20 = false;
            cr.ret20 = false;
            cr.def_lost_target_20 = false;
        }
    }
    let d_mask = diff_reports(&b_mask, &c_mask)?;
    if d_mask.gates.g5_defense_pass {
        return Err(
            "Pin arm regression masked by Strike unexpectedly passed G5_DEFENSE_PASS!".into(),
        );
    }

    // 6h. Negative: Razed target cities count as FAILED defense (not 100% reduction).
    let mut c_razed = cand_ok.clone();
    for cr in c_razed.records.iter_mut().filter(|r| r.arm.is_defense()) {
        cr.cap20 = true;
        cr.ret20 = false; // city was razed, so attacker does NOT hold it
        cr.def_lost_target_20 = true; // defender lost it -> FAILED defense!
    }
    let d_razed = diff_reports(&base_ok, &c_razed)?;
    if d_razed.gates.g5_defense_pass {
        return Err("razed target cities unexpectedly passed G5_DEFENSE_PASS!".into());
    }

    // 6i. Negative: Non-comparable reports MUST return Err(...)!
    let mut bad_rules = cand_ok.clone();
    bad_rules.rules_version += 1;
    if diff_reports(&base_ok, &bad_rules).is_ok() {
        return Err("mismatched rules_version did not return Err!".into());
    }
    let mut bad_window = cand_ok.clone();
    bad_window.war_window += 5;
    if diff_reports(&base_ok, &bad_window).is_ok() {
        return Err("mismatched war_window did not return Err!".into());
    }
    let mut bad_op_turns = cand_ok.clone();
    bad_op_turns.op_turns += 5;
    if diff_reports(&base_ok, &bad_op_turns).is_ok() {
        return Err("mismatched op_turns did not return Err!".into());
    }
    let mut bad_op_radius = cand_ok.clone();
    bad_op_radius.op_radius += 2;
    if diff_reports(&base_ok, &bad_op_radius).is_ok() {
        return Err("mismatched op_radius did not return Err!".into());
    }
    let mut bad_all_seats = cand_ok.clone();
    bad_all_seats.all_seats = !bad_all_seats.all_seats;
    if diff_reports(&base_ok, &bad_all_seats).is_ok() {
        return Err("mismatched all_seats did not return Err!".into());
    }
    let mut bad_schema = cand_ok.clone();
    bad_schema.schema_version = 1;
    if diff_reports(&base_ok, &bad_schema).is_ok() {
        return Err("mismatched schema_version did not return Err!".into());
    }
    let mut missing_game = cand_ok.clone();
    missing_game.records.pop();
    if diff_reports(&base_ok, &missing_game).is_ok() {
        return Err("missing/unmatched game record did not return Err!".into());
    }

    // Identical `game_01`/`pos_01` IDs but different position metadata (`branch_turn` / `target_city`) -> MUST return Err!
    let mut bad_pos_turn = cand_ok.clone();
    bad_pos_turn.positions[0].branch_turn += 1;
    for r in &mut bad_pos_turn.records {
        if r.position_id == "pos_01" {
            r.branch_turn += 1;
        }
    }
    if diff_reports(&base_ok, &bad_pos_turn).is_ok() {
        return Err(
            "identical game_01/pos_01 IDs with different branch_turn did not return Err!".into(),
        );
    }
    let mut bad_pos_target = cand_ok.clone();
    bad_pos_target.positions[0].target_city += 100;
    bad_pos_target.positions[0].target_name = "OtherCity".into();
    if diff_reports(&base_ok, &bad_pos_target).is_ok() {
        return Err(
            "identical game_01/pos_01 IDs with different target city did not return Err!".into(),
        );
    }
    let mut bad_rec_vs_pos = cand_ok.clone();
    bad_rec_vs_pos.records[0].branch_turn += 1;
    if diff_reports(&base_ok, &bad_rec_vs_pos).is_ok() {
        return Err(
            "record branch_turn disagreeing with positions metadata did not return Err!".into(),
        );
    }
    // Positive comparability: differing `warmup_ai_order_mismatches` and one-sided optional source
    // IDs STILL diff cleanly when `branch_state_id` matches!
    let mut cand_diff_audit = cand_ok.clone();
    cand_diff_audit.positions[0].warmup_ai_order_mismatches = 7;
    cand_diff_audit.positions[0].source_name = Some("local_debug.json".into());
    cand_diff_audit.positions[0].source_game_key = Some("deadbeef_cafebabe".into());
    let d_audit = diff_reports(&base_ok, &cand_diff_audit)?;
    if !d_audit.gates.g5_automated_pass {
        return Err(
            "differing warmup_ai_order_mismatches / one-sided optional source IDs broke passing diff!"
                .into(),
        );
    }

    // 6i-2. Peer-review regression tests on imported reports:
    // (a) Duplicate imported positions (making pos_02 duplicate pos_01 & pos_04 duplicate pos_03) -> MUST return Err!
    let mut b_dup_pos = base_ok.clone();
    let mut c_dup_pos = cand_ok.clone();
    for rep in [&mut b_dup_pos, &mut c_dup_pos] {
        rep.positions[1].target_city = rep.positions[0].target_city;
        rep.positions[3].target_city = rep.positions[2].target_city;
    }
    if diff_reports(&b_dup_pos, &c_dup_pos).is_ok() {
        return Err(
            "duplicate imported position tuples (pos_02==pos_01) did not return Err!".into(),
        );
    }

    // (b) Incomplete paired reports: removing 15 of 16 Strike records from BOTH reports -> MUST return Err!
    let mut b_missing_strike = base_ok.clone();
    let mut c_missing_strike = cand_ok.clone();
    for rep in [&mut b_missing_strike, &mut c_missing_strike] {
        let mut kept_one = false;
        rep.records.retain(|r| {
            if r.arm == BenchArm::DefenseStrike {
                if !kept_one {
                    kept_one = true;
                    true
                } else {
                    false
                }
            } else {
                true
            }
        });
    }
    if diff_reports(&b_missing_strike, &c_missing_strike).is_ok() {
        return Err("equally incomplete paired reports (15/16 Strike missing on both sides) did not return Err!".into());
    }

    // (c) Shifted `salt_start` (55) while keeping records with salts 0 and 1 on BOTH reports -> MUST return Err!
    let mut b_shifted_salt = base_ok.clone();
    let mut c_shifted_salt = cand_ok.clone();
    b_shifted_salt.salt_start = 55;
    c_shifted_salt.salt_start = 55;
    if diff_reports(&b_shifted_salt, &c_shifted_salt).is_ok() {
        return Err("reports with salt_start=55 but record salts 0..2 did not return Err!".into());
    }

    // (d) Mismatched `branch_state_id` despite identical sequential IDs and summary stats -> MUST return Err!
    let mut c_diff_state = cand_ok.clone();
    let alt_bsid = compute_branch_state_id((99_999, 88_888), 77_777, 20, 0, 1, 1);
    c_diff_state.positions[0].branch_state_id = alt_bsid.clone();
    for r in &mut c_diff_state.records {
        if r.position_id == "pos_01" {
            r.branch_state_id = alt_bsid.clone();
        }
    }
    if diff_reports(&base_ok, &c_diff_state).is_ok() {
        return Err(
            "mismatched branch_state_id with identical sequential IDs did not return Err!".into(),
        );
    }

    // (e) Record `branch_state_id` disagreeing with its `PositionMeta.branch_state_id` -> MUST return Err!
    let mut c_bad_rec_bsid = cand_ok.clone();
    c_bad_rec_bsid.records[0].branch_state_id = alt_bsid;
    if diff_reports(&base_ok, &c_bad_rec_bsid).is_ok() {
        return Err(
            "record branch_state_id mismatch against PositionMeta did not return Err!".into(),
        );
    }

    // (f) Explicitly conflicting `source_game_key` across baseline and candidate -> MUST return Err!
    let mut b_src_key = base_ok.clone();
    let mut c_src_key = cand_ok.clone();
    b_src_key.positions[0].source_game_key = Some("1111111111111111_2222222222222222".into());
    c_src_key.positions[0].source_game_key = Some("3333333333333333_4444444444444444".into());
    if diff_reports(&b_src_key, &c_src_key).is_ok() {
        return Err("conflicting source_game_key across paired reports did not return Err!".into());
    }

    // (g) Split duplicate `source_game_key` across different positions & reports:
    //     baseline `pos_07/game_05` = K (candidate `pos_07` = None) and
    //     candidate `pos_08/game_06` = K (baseline `pos_08` = None) -> MUST return Err!
    let mut b_split_dup = base_ok.clone();
    let mut c_split_dup = cand_ok.clone();
    for (idx, key) in [
        (0, "aaaa1111_00000001"),
        (1, "aaaa1111_00000001"),
        (2, "aaaa2222_00000002"),
        (3, "aaaa2222_00000002"),
        (4, "aaaa3333_00000003"),
        (5, "aaaa4444_00000004"),
    ] {
        b_split_dup.positions[idx].source_game_key = Some(key.into());
        c_split_dup.positions[idx].source_game_key = Some(key.into());
    }
    b_split_dup.positions[6].source_game_key = Some("aaaa5555_00000005".into());
    c_split_dup.positions[6].source_game_key = None;
    b_split_dup.positions[7].source_game_key = None;
    c_split_dup.positions[7].source_game_key = Some("aaaa5555_00000005".into());
    if diff_reports(&b_split_dup, &c_split_dup).is_ok() {
        return Err(
            "split duplicate source_game_key across pos_07/game_05 and pos_08/game_06 did not return Err!"
                .into(),
        );
    }

    // (h) Split conflicting `source_game_key` for the same `game_id` across different positions & reports:
    //     baseline `pos_01/game_01` = K1 (candidate `pos_01` = None) and
    //     candidate `pos_02/game_01` = K2 (baseline `pos_02` = None) -> MUST return Err!
    let mut b_split_conflict = base_ok.clone();
    let mut c_split_conflict = cand_ok.clone();
    b_split_conflict.positions[0].source_game_key =
        Some("1111111111111111_2222222222222222".into());
    c_split_conflict.positions[0].source_game_key = None;
    b_split_conflict.positions[1].source_game_key = None;
    c_split_conflict.positions[1].source_game_key =
        Some("3333333333333333_4444444444444444".into());
    if diff_reports(&b_split_conflict, &c_split_conflict).is_ok() {
        return Err(
            "split conflicting source_game_key for game_01 across pos_01 and pos_02 did not return Err!"
                .into(),
        );
    }

    // (i) Distinct game count exceeding `tapes_verified` (6 labeled games from 5 verified tapes)
    //     MUST return Err on either baseline or candidate; `tapes_verified >= distinct_games`
    //     (e.g., 7 verified tapes yielding 6 represented games) MUST still pass!
    let mut b_low_tapes = base_ok.clone();
    b_low_tapes.tapes_verified = 5;
    if diff_reports(&b_low_tapes, &cand_ok).is_ok() {
        return Err(
            "baseline report claiming 6 distinct games from tapes_verified=5 did not return Err!"
                .into(),
        );
    }
    let mut c_low_tapes = cand_ok.clone();
    c_low_tapes.tapes_verified = 5;
    if diff_reports(&base_ok, &c_low_tapes).is_ok() {
        return Err(
            "candidate report claiming 6 distinct games from tapes_verified=5 did not return Err!"
                .into(),
        );
    }
    let mut b_extra_tapes = base_ok.clone();
    let mut c_extra_tapes = cand_ok.clone();
    b_extra_tapes.tapes_verified = 7;
    c_extra_tapes.tapes_verified = 7;
    let d_extra_tapes = diff_reports(&b_extra_tapes, &c_extra_tapes)?;
    if !d_extra_tapes.gates.g5_automated_pass {
        return Err(
            "passing control with tapes_verified=7 and 6 represented games unexpectedly failed!"
                .into(),
        );
    }

    // (j) Nonzero `hash_mismatches` reported on any imported position -> MUST return Err!
    let mut b_hash_mm = base_ok.clone();
    b_hash_mm.positions[0].hash_mismatches = 1;
    if diff_reports(&b_hash_mm, &cand_ok).is_ok() {
        return Err("baseline position with hash_mismatches=1 did not return Err!".into());
    }

    // (k) Pre-166 reports (`rules_version = 165`) diff cleanly (Ok) but CANNOT certify G5 PASS.
    let mut b_pre166 = base_ok.clone();
    let mut c_pre166 = cand_ok.clone();
    b_pre166.rules_version = 165;
    c_pre166.rules_version = 165;
    let d_pre166 = diff_reports(&b_pre166, &c_pre166)?;
    if d_pre166.gates.g5_offense_pass
        || d_pre166.gates.g5_defense_pass
        || d_pre166.gates.g5_automated_pass
    {
        return Err("pre-166 (rules_version=165) pair unexpectedly certified G5 PASS!".into());
    }

    // 6j. Negative: Low rusher activation (`op_took = false`) -> G5_DEFENSE_PASS MUST FAIL.
    let mut c_no_act = cand_ok.clone();
    for cr in c_no_act.records.iter_mut().filter(|r| r.arm.is_defense()) {
        cr.op_took = Some(false);
    }
    let d_no_act = diff_reports(&base_ok, &c_no_act)?;
    if !d_no_act.gates.g5_offense_pass || d_no_act.gates.g5_defense_pass {
        return Err("Defense with op_took = false unexpectedly passed G5_DEFENSE_PASS!".into());
    }
    // Single-arm activation < 50% (9/16 Strike inactive -> 43.75%, even though pooled is 71.9% >= 50%) -> MUST FAIL.
    let mut b_low_strike_act = base_ok.clone();
    for (idx, br) in b_low_strike_act
        .records
        .iter_mut()
        .filter(|r| r.arm == BenchArm::DefenseStrike)
        .enumerate()
    {
        if idx < 9 {
            br.op_took = Some(false);
        }
    }
    let d_low_strike_act = diff_reports(&b_low_strike_act, &cand_ok)?;
    if d_low_strike_act.gates.g5_defense_pass {
        return Err(
            "Defense with <50% Strike rusher activation unexpectedly passed G5_DEFENSE_PASS!"
                .into(),
        );
    }

    // 6k. Negative: Non-standard G5 windows diff cleanly (Ok) but CANNOT certify G5 PASS.
    let mut b_short_win = base_ok.clone();
    let mut c_short_win = cand_ok.clone();
    b_short_win.war_window = 15;
    c_short_win.war_window = 15;
    let d_short_win = diff_reports(&b_short_win, &c_short_win)?;
    if d_short_win.gates.g5_offense_pass || d_short_win.gates.g5_defense_pass {
        return Err("non-standard war_window=15 unexpectedly certified G5 PASS!".into());
    }

    let mut b_short_turn = base_ok.clone();
    let mut c_short_turn = cand_ok.clone();
    b_short_turn.max_turn = 250;
    c_short_turn.max_turn = 250;
    let d_short_turn = diff_reports(&b_short_turn, &c_short_turn)?;
    if d_short_turn.gates.g5_offense_pass || d_short_turn.gates.g5_defense_pass {
        return Err("non-standard max_turn=250 unexpectedly certified G5 PASS!".into());
    }

    let mut b_short_op = base_ok.clone();
    let mut c_short_op = cand_ok.clone();
    b_short_op.op_turns = 15;
    c_short_op.op_turns = 15;
    let d_short_op = diff_reports(&b_short_op, &c_short_op)?;
    if !d_short_op.gates.g5_offense_pass || d_short_op.gates.g5_defense_pass {
        return Err(
            "non-standard op_turns=15 should fail Defense gate only (Offense still passes)".into(),
        );
    }

    let mut b_short_rad = base_ok.clone();
    let mut c_short_rad = cand_ok.clone();
    b_short_rad.op_radius = 12;
    c_short_rad.op_radius = 12;
    let d_short_rad = diff_reports(&b_short_rad, &c_short_rad)?;
    if !d_short_rad.gates.g5_offense_pass || d_short_rad.gates.g5_defense_pass {
        return Err(
            "non-standard op_radius=12 should fail Defense gate only (Offense still passes)".into(),
        );
    }

    // 6l. Op-ranker CLI validation, compare-params guard, report metadata round-trip, & diff display.
    let err_opr = validate_op_ranker_cli(
        Some(Path::new("/tmp/dummy_ranker.json")),
        &SearchConfig::experimental_full(),
    )
    .expect_err("--op-ranker-weights without opr must fail loudly");
    if !err_opr.contains("requires `opr`") {
        return Err(format!("unexpected op-ranker CLI error message: {err_opr}"));
    }
    let opr_search = SearchConfig::parse("k=0,jt,vf,wp,opr")?;
    validate_op_ranker_cli(Some(Path::new("/tmp/dummy_ranker.json")), &opr_search)?;
    validate_compare_params_cli(
        Some(Path::new("/tmp/cand.json")),
        None,
        None,
        Some(Path::new("/tmp/dummy_ranker.json")),
    )
    .expect_err("--compare-params without --ai-params + --op-ranker-weights must fail loudly");
    validate_compare_params_cli(
        Some(Path::new("/tmp/cand.json")),
        Some(Path::new("/tmp/base.json")),
        Some("k=0,jt,vf,wp,opr"),
        Some(Path::new("/tmp/dummy_ranker.json")),
    )?;
    let mut sample_w = legatum_ai::op_ranker::OpRankerWeights::ZERO;
    sample_w.strike.bias = 42;
    let sample_cfg = legatum_ai::op_ranker::OpRankerConfig::new(sample_w, 15);
    let sample_meta = op_ranker_meta_from_config(Some(&sample_cfg)).expect("ranker meta");
    let mut c_ranker = cand_ok.clone();
    c_ranker.search_label = opr_search.label();
    c_ranker.op_ranker_weights_hash = Some(sample_meta.weights_hash.clone());
    c_ranker.op_ranker_score_unit = Some(sample_meta.score_unit.clone());
    c_ranker.op_ranker_margin = Some(sample_meta.margin);
    c_ranker.op_ranker_op_turns = Some(sample_meta.op_turns);
    c_ranker.op_ranker_cooldown = Some(sample_meta.cooldown);
    let rt_json =
        serde_json::to_string(&c_ranker).map_err(|e| format!("ser ranker report: {e}"))?;
    let c_ranker_rt: BenchReport =
        serde_json::from_str(&rt_json).map_err(|e| format!("de ranker report: {e}"))?;
    if c_ranker_rt.op_ranker_weights_hash != Some(sample_meta.weights_hash.clone())
        || c_ranker_rt.op_ranker_score_unit.as_deref() != Some("bps")
        || c_ranker_rt.op_ranker_margin != Some(15)
        || c_ranker_rt.op_ranker_op_turns != Some(sample_cfg.op_turns)
        || c_ranker_rt.op_ranker_cooldown != Some(sample_cfg.cooldown_turns)
    {
        return Err("op_ranker metadata failed BenchReport JSON round-trip".into());
    }
    let rep_md = render_report_markdown(&c_ranker_rt);
    if !rep_md.contains(&sample_meta.weights_hash) || !rep_md.contains("**Margin:** `15`") {
        return Err("render_report_markdown missing op_ranker metadata".into());
    }
    let d_ranker = diff_reports(&base_ok, &c_ranker_rt)?;
    if d_ranker.baseline_op_ranker.is_some()
        || d_ranker.candidate_op_ranker != Some(sample_meta.clone())
    {
        return Err(
            "diff_reports did not preserve baseline=None vs candidate=Some op_ranker meta".into(),
        );
    }
    let diff_md = render_diff_markdown(&d_ranker);
    if !diff_md.contains("op_ranker=`off`") || !diff_md.contains(&sample_meta.weights_hash) {
        return Err(
            "render_diff_markdown missing baseline/candidate op_ranker config lines".into(),
        );
    }

    println!(
        "[PASS] All positive & negative G5 gate tests (evidence floor, unfinished, CI exclusion, comparability & position-identity Err, rusher activation >=50%, standard G5 window, Pin-vs-Strike masking, razed-city defense failure, op_ranker CLI/metadata/diff)"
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

fn validate_op_ranker_cli(
    op_ranker_weights: Option<&Path>,
    search: &SearchConfig,
) -> Result<(), String> {
    if op_ranker_weights.is_some() && !search.op_ranker {
        return Err(
            "--op-ranker-weights requires `opr` in --search (e.g. --search k=0,jt,vf,wp,opr)"
                .into(),
        );
    }
    Ok(())
}

fn validate_compare_params_cli(
    compare_params: Option<&Path>,
    ai_params: Option<&Path>,
    search: Option<&str>,
    op_ranker_weights: Option<&Path>,
) -> Result<(), String> {
    if compare_params.is_some()
        && ai_params.is_none()
        && (search.is_some() || op_ranker_weights.is_some())
    {
        return Err(
            "--compare-params without --ai-params uses stock shipped-hard as baseline; \
             pass --ai-params (or omit --search/--op-ranker-weights) so baseline and candidate \
             do not silently mix a params change with a search/op-ranker change"
                .into(),
        );
    }
    Ok(())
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

        let diff = diff_reports(&base_report, &cand_report)?;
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
        return Err(
            "no .json or .legatum tape files found in supplied --tape / --tapes-dir inputs".into(),
        );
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
    let (verified_count, rejected, warmup_audit, positions) = load_and_extract_all(
        &paths,
        &extract_cfg,
        manifest.as_deref(),
        cli.include_source_ids,
    )?;
    eprintln!(
        "Verified {} unique tape(s) ({} rejected); extracted {} human war position(s) (non-Normal AI tapes: {}, warmup AI order mismatches: {}/{}).",
        verified_count,
        rejected.len(),
        positions.len(),
        warmup_audit.tapes_with_non_normal_ai,
        warmup_audit.total_ai_order_mismatches,
        warmup_audit.total_ai_seat_turns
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
    validate_op_ranker_cli(cli.op_ranker_weights.as_deref(), &search)?;
    validate_compare_params_cli(
        cli.compare_params.as_deref(),
        cli.ai_params.as_deref(),
        cli.search.as_deref(),
        cli.op_ranker_weights.as_deref(),
    )?;
    let op_ranker = match &cli.op_ranker_weights {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("failed to read op_ranker weights {}: {e}", path.display()))?;
            let weights = legatum_ai::op_ranker::OpRankerWeights::from_json(&text)?;
            Some(legatum_ai::op_ranker::OpRankerConfig::new(
                weights,
                cli.op_ranker_margin,
            ))
        }
        None => None,
    };
    let stock_spec = BrainSpec::shipped_normal();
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
                op_ranker,
            },
            None => stock_spec.clone(),
        };
        let cand_spec = BrainSpec {
            label: cli.label.clone(),
            params: Some(load_ai_params(cand_params_path)?),
            search,
            op_ranker,
        };
        eprintln!("Running baseline suite ({})...", base_spec.label);
        let base_recs = evaluate_suite(&positions, &base_spec, &stock_spec, &eval_cfg)?;
        let base_report = build_report(
            base_spec.label.clone(),
            &base_spec,
            &eval_cfg,
            verified_count,
            rejected.clone(),
            warmup_audit.clone(),
            &positions,
            base_recs,
        );
        eprintln!("Running candidate suite ({})...", cand_spec.label);
        let cand_recs = evaluate_suite(&positions, &cand_spec, &stock_spec, &eval_cfg)?;
        let cand_report = build_report(
            cand_spec.label.clone(),
            &cand_spec,
            &eval_cfg,
            verified_count,
            rejected,
            warmup_audit,
            &positions,
            cand_recs,
        );

        let diff = diff_reports(&base_report, &cand_report)?;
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
        op_ranker,
    };
    let records = evaluate_suite(&positions, &candidate_spec, &stock_spec, &eval_cfg)?;
    let report = build_report(
        cli.label,
        &candidate_spec,
        &eval_cfg,
        verified_count,
        rejected,
        warmup_audit,
        &positions,
        records,
    );

    let mut md = render_report_markdown(&report);
    if cli.self_compare {
        let self_diff = diff_reports(&report, &report)?;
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
