//! Headless simulation runner: AI-only games in parallel, determinism checks, order tapes and
//! result reports in docs/sim-results/.

mod barbarian_telemetry;
mod border_telemetry;
mod clock;
mod goal_city_telemetry;
mod hold_telemetry;
mod lobby;
mod proxy_benchmark;
mod replay;
mod rome_opening;
mod runner;
mod scenario;
mod scenario_check;
mod scenario_cut;
mod scenario_told;
mod seat_record;
mod stats;
mod stock_telemetry;
mod telemetry;
mod vp_race;

use clap::Parser;

/// mimalloc: about 15% fewer cycles per game than the system allocator (docs/sim-results/perf).
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;
use legatum_ai::Strategy;
use legatum_sim::diversity::{
    CheckStatus, DEFAULT_MIN_ENTROPY, DEFAULT_MIN_MATCHUP_GAMES, GuardrailConfig,
};
use rayon::prelude::*;
use runner::{BrainMode, RunOpts};
use serde_json::json;
use stats::{GameRecord, RunMeta, summarize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const DEFAULT_OUT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/sim-results");
const DEFAULT_REPLAY_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.progress/replays");

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum DiversityBasis {
    Observed,
    Assigned,
    Both,
}

#[derive(Parser, Debug)]
#[command(name = "legatum-sim", about = "Run AI-only Legatum games headlessly")]
struct Cli {
    /// Number of independent empires (default lobby unchanged).
    #[arg(long, default_value_t = 8, value_parser = clap::value_parser!(u8).range(2..=8),
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    players: u8,
    /// Map preset: small 40x26, medium 48x32, large 60x40.
    #[arg(long, value_enum, default_value_t = lobby::MapSize::Medium,
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    map_size: lobby::MapSize,
    /// Factions in seat order; exactly --players names, or a seeded draw when omitted.
    #[arg(long, value_delimiter = ',', value_parser = lobby::parse_faction,
        conflicts_with_all = ["proxy", "replay", "replay_export", "tape_in"])]
    factions: Vec<legatum_core::Faction>,
    /// Rotate the explicitly listed factions one seat per game.
    #[arg(long, requires = "factions", conflicts_with = "mirror")]
    rotate_factions: bool,
    /// Balanced census: seat cyclic rosters of eight from all factions, one roster per eight
    /// games, turned one seat per game. Needs --players 8 and a whole number of cycles (eight
    /// games per faction), so every faction plays every seat equally often.
    #[arg(long, conflicts_with_all = ["factions", "include_faction", "mirror", "proxy", "strategy_matchups", "replay", "replay_export", "tape_in"])]
    all_factions: bool,
    /// Draw distinct factions from the full roster for every lobby using its game seed.
    /// Works with any supported player count and does not require complete census cycles.
    #[arg(long, conflicts_with_all = ["factions", "rotate_factions", "all_factions", "include_faction", "duel_matrix", "mirror", "strategy_matchups", "replay", "replay_export", "tape_in"])]
    random_all_factions: bool,
    /// Pin one faction in a rotating seat (`seed % players`) and fill the remaining seats with a
    /// seeded random draw without replacement from all other factions in `Faction::ALL`
    /// (including Egypt, Rome, and Inca). Leaves default draws and pinned tapes unchanged.
    #[arg(long, value_parser = lobby::parse_faction,
        conflicts_with_all = ["factions", "all_factions", "duel_matrix", "mirror", "proxy", "strategy_matchups", "replay", "replay_export", "tape_in"])]
    include_faction: Option<legatum_core::Faction>,
    /// Play each requested seed twice, reversing policies on the same map/factions.
    #[arg(long, conflicts_with_all = ["proxy", "strategy_matchups", "replay", "replay_export", "tape_in"])]
    mirror: bool,
    /// Play Blitz (`legatum_core::blitz`): its rules, and its turn limit unless `--turn-limit`
    /// is given. Pair it with `--map-size small --players 4`, the lobby's Blitz game.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    blitz: bool,
    /// Industry is standard. Accept the explicit flag for existing benchmark commands.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    industry: bool,
    /// Play the pre-Industry economy for controlled comparisons.
    #[arg(long, conflicts_with_all = ["industry", "replay", "replay_export", "tape_in"])]
    no_industry: bool,
    /// Enable Provinces (#3333), standing programmes, paid Pattern
    /// blueprint, opt-in city manual override, and Annex/Occupy/Raze conquest disposition.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    provinces: bool,
    /// Enable Limited wars (#4041): occupation until Peace, conquest backlash and war weariness.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    limited_wars: bool,
    /// Diplomatic deals (`GameSetup::deals`) are on by default, as in the app. This flag is kept for
    /// older commands and conflicts with `--proxy-start war`.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    deals: bool,
    /// Optional design levers, saved in setups and tapes.
    #[arg(long = "rules-experiment", value_delimiter = ',',
        value_parser = parse_experiment,
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    rules_experiment: Vec<String>,
    /// Ablation: switch faction rules off, comma-separated snake_case names (for example
    /// `germany_ruhr_production`). An unknown name lists the valid ones.
    #[arg(long = "rule-off", value_delimiter = ',',
        value_parser = parse_rule_off,
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    rule_off: Vec<legatum_core::experiments::FactionRule>,
    /// Hard seats that play the scripted Hard without the shipped search: `all` or seat numbers
    /// (comma list).
    #[arg(long, value_delimiter = ',', conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    legacy_hard: Vec<String>,
    /// Hide mission opportunities from these seats (comma-separated, zero-based or all).
    #[arg(long, value_delimiter = ',', conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    ignore_missions: Vec<String>,
    /// Number of games (seeds with --mirror, which produces twice this many games).
    #[arg(long, default_value_t = 10)]
    games: usize,
    /// First seed; game i uses seed + i.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Worker threads (default: all cores).
    #[arg(long, value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..))]
    threads: Option<usize>,
    /// Report label: docs/sim-results/<date>-<label>.md
    #[arg(long, default_value = "run")]
    label: String,
    /// Stop runaway simulations without awarding victory (default: 4x expected length).
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..u32::MAX as i64))]
    safety_cap: Option<u32>,
    /// Optional explicit turn limit; highest VP wins at this turn.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..u32::MAX as i64))]
    turn_limit: Option<u32>,
    /// Play every game twice and compare per-turn hashes.
    #[arg(long)]
    determinism: bool,
    #[arg(long, value_enum, default_value_t = BrainMode::Scripted)]
    brain: BrainMode,
    /// Seat one human-proxy benchmark opponent against scripted AIs (0..5 with
    /// `--players 6 --random-all-factions`, or 0..7 with `--players 8`).
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..8), conflicts_with_all = ["difficulty_rotation", "strategies", "strategy_matchups"])]
    proxy: Option<u8>,
    /// Rotate the Proxy's seat modulo the lobby's player count (keeping the seeded random lineup
    /// unchanged under `--random-all-factions`, or using the legacy eight-seat cycle without it).
    #[arg(long, requires = "proxy")]
    rotate_proxy: bool,
    /// Policy: 6 or 7 for versioned human playbooks (default 7).
    /// Retired proxy protocol versions (2-5) return a clear compatibility error.
    #[arg(long, default_value_t = legatum_ai::PROXY_V7_VERSION, value_parser = parse_proxy_version, requires = "proxy")]
    proxy_version: u32,
    /// How Proxy benchmark games start: `war` (legacy all-war) or `peace` (current diplomacy).
    /// Recorded in every report. Defaults to Peace.
    #[arg(long, value_enum, requires = "proxy")]
    proxy_start: Option<proxy_benchmark::ProxyStart>,
    /// Barbarian camps (true/false). Default: on, except Proxy benchmarks, which stay
    /// comparable with their barbarian-free calibration.
    #[arg(long)]
    barbarians: Option<bool>,
    /// Difficulty of the scripted AI opponents in a Proxy benchmark, or of every seat otherwise.
    #[arg(long, default_value = "normal", value_parser = parse_difficulty)]
    difficulty: legatum_core::AiDifficulty,
    /// Hard+Search: scripted Hard seats decide plan reviews by rollouts. Value: `k=3,h=20,d=2`
    /// (any subset; `omniscient` adds the diagnostic upper bound that reads the true state).
    #[arg(long, value_parser = legatum_ai::search::SearchConfig::parse,
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    search: Option<legatum_ai::search::SearchConfig>,
    /// Non-focal Hard AI search profile (default: `fast_hard()` when omitted). Accepts the same
    /// spec as `--search` (e.g. `live`, `fast`, `k=0,jt,jtd=3,jta,vf,wp`). With
    /// `--search-rotation`, the focal rotated seat uses `--search` while other eligible scripted
    /// Hard seats use `--rival-search`.
    #[arg(long, value_parser = parse_search_spec,
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    rival_search: Option<legatum_ai::search::SearchConfig>,
    /// Fitted Phase 2 operation ranker weights JSON (from `fit_op_ranker.py --json-out`,
    /// `train_op_ranker_nn.py`, or per-family JSON) applied to Hard seats with `--search ...,opr`
    /// (enables G3 full-game benchmarks without recompiling; accepts a path or inline `{...}` JSON).
    #[arg(long, requires = "search",
        conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    op_ranker_weights: Option<PathBuf>,
    /// Minimum score margin over `Continue` (in the weights' `score_unit`) when using
    /// `--op-ranker-weights` (default 0: any strictly positive score beats `Continue`).
    #[arg(long, default_value_t = 0, requires = "op_ranker_weights")]
    op_ranker_margin: i64,
    /// Training mode: every Hard AI seat's battles are searched (`legatum_ai::training`), and
    /// each game's log goes to DIR/game-<seed>.jsonl (the app's format, source `selfplay`).
    #[arg(long, value_name = "DIR")]
    training: Option<std::path::PathBuf>,
    /// Search every battle in a training log again (an app or self-play log) at full width,
    /// with perturbed variants, writing lines in the same schema to --retrain-out. Meant to
    /// run overnight on the Mac under `nice`: `nice -n 15 legatum-sim --retrain LOG`.
    #[arg(long, value_name = "LOG")]
    retrain: Option<std::path::PathBuf>,
    /// With --retrain: the output log (default: LOG with `.retrain.jsonl`).
    #[arg(long, value_name = "FILE", requires = "retrain")]
    retrain_out: Option<std::path::PathBuf>,
    /// With --retrain: only the logged battles, no perturbed variants.
    #[arg(long, requires = "retrain")]
    retrain_no_variants: bool,
    /// With --training or --retrain: rollouts per battle (deterministic budget; 0 = until converged).
    #[arg(long, default_value_t = 4096)]
    training_budget: u64,
    /// With --search: one search seat per game (rotating across eligible scripted Hard seats),
    /// the rest plain.
    #[arg(long, requires = "search")]
    search_rotation: bool,
    /// 1v1 over all 64 ordered faction pairs (needs --players 2): game i plays pair
    /// (i / 2) mod 64 on seed + i / 2, side A (the --search-rotation seat) in seat i mod 2.
    #[arg(long, conflicts_with_all = ["factions", "include_faction", "mirror", "proxy", "strategy_matchups"])]
    duel_matrix: bool,
    /// With --duel-matrix: side B plays this opponent instead of plain Hard: a
    /// human-playbook proxy (proxy8o, proxy8g, proxy7, proxy6).
    #[arg(long, requires = "duel_matrix")]
    duel_opponent: Option<runner::DuelOpponent>,
    /// Tuned AI decision parameters (JSON, see docs/ai-evolution.md) for scripted seats.
    /// Knobs only: the file cannot express rules, yields, costs or vision (pillar 6).
    /// Hard seats still play the shipped Hard, search included, except under --legacy-hard.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    ai_params: Option<PathBuf>,
    /// Parameters for half the seats (seat s of game i when s + i is odd); the rest use
    /// --ai-params or the built-in AI. For head-to-head league games.
    #[arg(long, conflicts_with_all = ["proxy", "replay", "replay_export", "tape_in"])]
    opponent_params: Option<PathBuf>,
    /// Print the built-in AI parameters (every faction's knobs) as JSON, then exit.
    #[arg(long)]
    print_ai_params: bool,
    /// Print the bounded tactical and macro decision gene catalog.
    #[arg(long)]
    print_ai_genes: bool,
    /// Scripted strategy biases by seat, comma-separated; 1, 2, 4 or 8 values repeat to fill seats.
    #[arg(long, value_delimiter = ',', conflicts_with_all = ["strategy_matchups", "difficulty_rotation"])]
    strategies: Vec<Strategy>,
    /// Balanced round robin of all five biases; --games must be a positive multiple of 20.
    #[arg(long, conflicts_with_all = ["strategies", "difficulty_rotation"])]
    strategy_matchups: bool,
    /// Exit 1 on a diversity failure, 2 on insufficient evidence; always write the reports.
    #[arg(long, conflicts_with_all = ["replay", "replay_export", "tape_in"])]
    diversity_check: bool,
    /// Which evidence the CLI guardrail checks; reports always show both when available.
    #[arg(long, value_enum, default_value_t = DiversityBasis::Observed)]
    diversity_basis: DiversityBasis,
    #[arg(long, default_value_t = DEFAULT_MIN_ENTROPY, value_parser = parse_entropy)]
    diversity_min_entropy: f64,
    #[arg(long, default_value_t = DEFAULT_MIN_MATCHUP_GAMES, value_parser = clap::value_parser!(u64).range(1..))]
    diversity_min_matchup_games: u64,
    /// Cycle Easy/Normal/Hard across seats, starting at offset 0, 1 or 2 (scripted only).
    /// Run all three offsets with the same seeds to balance every faction and start.
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..3))]
    difficulty_rotation: Option<u8>,
    /// Write one order tape per game into this directory.
    #[arg(long)]
    tape_out: Option<PathBuf>,
    /// Write one JSONL decision file per game, with one row per Hard seat-turn.
    #[arg(long)]
    decision_trace: Option<PathBuf>,
    /// Replay every tape in this directory (no AI) and check hashes, then exit.
    #[arg(long)]
    tape_in: Option<PathBuf>,
    /// Archive every simulated game outside the repository, including capped runs.
    #[arg(long)]
    archive: bool,
    /// Diagnose AI behavior and aggregate incident/opportunity rates by faction.
    /// With --replay, write that archive's incidents and narrative to --out.
    #[arg(long, conflicts_with_all = ["tape_in", "replay_export"])]
    analyze: bool,
    /// Override LEGATUM_ARCHIVE / ~/LegatumData/archive.
    #[arg(long, requires = "archive")]
    archive_dir: Option<PathBuf>,
    /// Verify a compressed archive against the current engine, then exit.
    #[arg(long, conflicts_with_all = ["tape_in", "replay_export", "archive"])]
    replay: Option<PathBuf>,
    /// Export a tape JSON or directory of tapes as dashboard replays, then exit.
    #[arg(long, conflicts_with_all = ["tape_in", "export_replays", "tape_out"])]
    replay_export: Option<PathBuf>,
    /// Export the N most interesting games after a normal simulation run.
    #[arg(long, conflicts_with = "tape_in")]
    export_replays: Option<usize>,
    /// Replay output directory (reports still use --out-dir).
    #[arg(long, default_value = DEFAULT_REPLAY_DIR)]
    out: PathBuf,
    /// Rewrite a small progress JSON here every ~2 seconds.
    #[arg(long)]
    status_file: Option<PathBuf>,
    /// Where reports go.
    #[arg(long, default_value = DEFAULT_OUT_DIR)]
    out_dir: PathBuf,
}

fn parse_rule_off(name: &str) -> Result<legatum_core::experiments::FactionRule, String> {
    legatum_core::experiments::FactionRule::parse(name)
}

fn parse_experiment(flag: &str) -> Result<String, String> {
    legatum_core::experiments::RuleExperiments::default().apply(flag)?;
    Ok(flag.to_string())
}

fn parse_proxy_version(value: &str) -> Result<u32, String> {
    match value.parse::<u32>() {
        Ok(v @ (6 | 7)) => Ok(v),
        Ok(v @ 2..=5) => Err(format!("proxy protocol version {v} is no longer supported")),
        _ => Err(format!("expected 6 or 7, got {value}")),
    }
}

fn parse_difficulty(value: &str) -> Result<legatum_core::AiDifficulty, String> {
    match value {
        "easy" => Ok(legatum_core::AiDifficulty::Easy),
        "normal" => Ok(legatum_core::AiDifficulty::Normal),
        "hard" => Ok(legatum_core::AiDifficulty::Hard),
        _ => Err("difficulty must be easy, normal, or hard".into()),
    }
}

pub(crate) fn parse_search_spec(spec: &str) -> Result<legatum_ai::search::SearchConfig, String> {
    let trimmed = spec.trim();
    if !trimmed.split(',').any(|part| !part.trim().is_empty()) {
        return Err("search spec must not be empty".into());
    }
    legatum_ai::search::SearchConfig::parse(trimmed)
}

fn parse_entropy(value: &str) -> Result<f64, String> {
    value
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
        .ok_or_else(|| "entropy threshold must be finite and between 0 and 1".into())
}

type Subcommand = fn(Vec<String>) -> Result<(), String>;

fn main() -> ExitCode {
    // Scenario subcommands take their own arguments; everything else is the game runner.
    let args: Vec<String> = std::env::args().collect();
    let sub: Option<Subcommand> = match args.get(1).map(String::as_str) {
        Some("scenario") => Some(scenario::main),
        Some("scenario-check") => Some(scenario_check::main),
        Some("scenario-cut") => Some(scenario_cut::main),
        _ => None,
    };
    if let Some(sub) = sub {
        return match sub(args[1..].to_vec()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let cli = Cli::parse();
    if let Some(log) = &cli.retrain {
        return retrain(
            log,
            cli.retrain_out.as_deref(),
            cli.training_budget,
            !cli.retrain_no_variants,
        );
    }
    if let Some(dir) = &cli.training {
        let _ = runner::TRAINING.set(runner::TrainingSim {
            dir: dir.clone(),
            cfg: legatum_ai::training::TrainingConfig {
                cap_ms: 0,
                max_rollouts_per_battle: cli.training_budget,
                source: "selfplay".into(),
                ..Default::default()
            },
        });
    }
    if cli.print_ai_genes {
        println!(
            "{}",
            serde_json::to_string_pretty(&legatum_ai::DecisionParams::genes()).expect("gene JSON")
        );
        return ExitCode::SUCCESS;
    }
    if cli.print_ai_params {
        println!(
            "{}",
            serde_json::to_string_pretty(&legatum_ai::AiParams::builtin()).expect("params JSON")
        );
        return ExitCode::SUCCESS;
    }
    if let Some(path) = &cli.replay {
        if cli.analyze {
            return match legatum_archive::read(path)
                .and_then(|r| legatum_analysis::analyze_recording(&r, Default::default()))
                .and_then(|r| legatum_analysis::write_report(&r, &cli.out))
            {
                Ok(manifest) => {
                    println!("{manifest}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Analysis failed: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        return match legatum_archive::read(path)
            .and_then(|r| r.replay().map(|_| r.metadata.turn_count))
        {
            Ok(turns) => {
                println!("Compatible: {turns} turns replayed; all state hashes match");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Replay failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let threads = cli.threads.unwrap_or_else(|| {
        std::env::var("RAYON_NUM_THREADS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n >= 1)
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(1)
            })
    });
    let pool = match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("thread pool: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = pool.install(|| match (&cli.replay_export, &cli.tape_in) {
        (Some(input), _) => {
            replay::export_path(input, &cli.out, &sanitize(&cli.label)).map(|()| ExitCode::SUCCESS)
        }
        (_, Some(dir)) => replay_tapes(dir),
        _ => run(&cli, threads),
    });
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("legatum-sim: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Read and validate a tuned-parameter file. Leaked once: the process uses it until exit.
/// A parameter file, or the JSON itself when the argument starts with `{` (cloud batches carry
/// no input files).
fn load_params(path: &Path) -> Result<&'static legatum_ai::AiParams, String> {
    let inline = path.to_str().filter(|s| s.trim_start().starts_with('{'));
    let text = match inline {
        Some(json) => json.to_string(),
        None => fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?,
    };
    let params: legatum_ai::AiParams =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    params
        .validate()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Box::leak(Box::new(params)))
}

/// Read and strictly validate fitted Phase 2 operation ranker weights JSON (file path or inline `{...}`).
fn load_op_ranker_weights(path: &Path) -> Result<legatum_ai::op_ranker::OpRankerWeights, String> {
    let inline = path.to_str().filter(|s| s.trim_start().starts_with('{'));
    let text = match inline {
        Some(json) => json.to_string(),
        None => fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?,
    };
    legatum_ai::op_ranker::OpRankerWeights::from_json(&text)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Keep labels filename-safe.
fn sanitize(label: &str) -> String {
    let s: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if s.is_empty() { "run".into() } else { s }
}

/// Write via an exclusively created unique sibling temp file + rename so readers never see a
/// half-written file, pre-existing sibling `.tmp` files are never clobbered, and an existing
/// target's file permissions (e.g., `0600`) are preserved.
fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let stem = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| std::ffi::OsString::from("atomic"));
    let pid = std::process::id();
    let existing_perms = fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.permissions());

    let (tmp, mut file) = loop {
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut name = std::ffi::OsString::from(".");
        name.push(&stem);
        name.push(format!(".tmp.{pid}.{seq}"));
        let candidate = parent.join(name);
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if existing_perms.is_some() {
            use std::os::unix::fs::OpenOptionsExt;
            // Create restrictively first so existing tight modes (e.g. 0600) are never widened
            // even briefly before `set_permissions` applies the target's exact mode.
            opts.mode(0o600);
        }
        match opts.open(&candidate) {
            Ok(file) => break (candidate, file),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };

    if let Some(perms) = existing_perms
        && let Err(err) = file.set_permissions(perms)
    {
        drop(file);
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    if let Err(err) = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.flush())
    {
        drop(file);
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    drop(file);
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

fn status_json(label: &str, total: usize, records: &[GameRecord], started_at: &str) -> String {
    let s = summarize(records);
    let rates: serde_json::Map<String, serde_json::Value> = s
        .by_faction
        .iter()
        .map(|(f, w)| (format!("{f:?}"), json!(w.rate)))
        .collect();
    json!({
        "label": label,
        "games_total": total,
        "games_done": records.len(),
        "running_win_rate_by_faction": rates,
        "proxy": s.proxy.as_ref().map(|p| json!({
            "wins": p.wins, "games": p.games, "win_rate": p.win_rate,
            "median_winning_turn": p.winning_turn.median,
        })),
        "avg_turns": s.avg_turns,
        "panics": s.panics,
        "stalled": s.outcomes.get(&stats::Outcome::Stalled).copied().unwrap_or(0),
        "started_at": started_at,
        "updated_at": clock::timestamp(clock::unix_secs()),
    })
    .to_string()
}

fn lobby_options(cli: &Cli) -> Result<lobby::Config, String> {
    let players = usize::from(cli.players);
    if cli.duel_matrix && players != 2 {
        return Err("--duel-matrix needs --players 2".into());
    }
    if !cli.factions.is_empty() && cli.factions.len() != players {
        return Err("--factions must name exactly --players factions in seat order".into());
    }
    if cli.strategy_matchups && players != 8 {
        return Err("--strategy-matchups requires --players 8".into());
    }
    if let Some(proxy_seat) = cli.proxy {
        // Allow exactly two Proxy protocols: six players with --random-all-factions (new gate)
        // or eight players without it (legacy deterministic tests).
        let valid_protocol =
            (players == 6 && cli.random_all_factions) || (players == 8 && !cli.random_all_factions);
        if !valid_protocol {
            return Err(
                "--proxy requires either --players 6 --random-all-factions or --players 8 without --random-all-factions"
                    .into(),
            );
        }
        if usize::from(proxy_seat) >= players {
            return Err(format!(
                "Proxy seat {proxy_seat} outside this {players}-player lobby"
            ));
        }
    }
    if cli.mirror && cli.brain != BrainMode::Scripted {
        return Err("--mirror requires --brain scripted".into());
    }
    for seat in cli.legacy_hard.iter().chain(&cli.ignore_missions) {
        if seat != "all" && seat.parse::<usize>().map_or(true, |s| s >= players) {
            return Err(format!(
                "AI seat {seat} outside this {players}-player lobby"
            ));
        }
    }
    let factions = (!cli.factions.is_empty()).then(|| {
        let mut factions = std::array::from_fn::<_, 8, _>(|i| legatum_core::Faction::ALL[i]);
        factions[..players].copy_from_slice(&cli.factions);
        factions
    });
    Ok(lobby::Config {
        players,
        map_size: cli.map_size,
        factions,
        rotate_factions: cli.rotate_factions,
        all_factions: cli.all_factions,
        random_all_factions: cli.random_all_factions,
        include_faction: cli.include_faction,
        mirror: cli.mirror,
    })
}

fn build_run_opts(cli: &Cli) -> Result<(RunOpts, usize), String> {
    let lobby = lobby_options(cli)?;
    if cli.all_factions
        && (lobby.players != runner::CENSUS_SEATS
            || !cli.games.is_multiple_of(runner::CENSUS_CYCLE))
    {
        return Err(format!(
            "--all-factions requires --players {} and --games a multiple of {}",
            runner::CENSUS_SEATS,
            runner::CENSUS_CYCLE
        ));
    }
    let games = cli
        .games
        .checked_mul(if cli.mirror { 2 } else { 1 })
        .ok_or("game count overflow")?;
    if cli.difficulty_rotation.is_some() && cli.brain != BrainMode::Scripted {
        return Err("--difficulty-rotation requires --brain scripted".into());
    }
    if cli.proxy.is_some() && cli.brain != BrainMode::Scripted {
        return Err("--proxy requires --brain scripted".into());
    }
    if cli.difficulty_rotation.is_some() && cli.difficulty != legatum_core::AiDifficulty::Normal {
        return Err("--difficulty conflicts with --difficulty-rotation".into());
    }
    let params = cli.ai_params.as_deref().map(load_params).transpose()?;
    let opponent = cli
        .opponent_params
        .as_deref()
        .map(load_params)
        .transpose()?;
    if cli.op_ranker_weights.is_some() && !cli.search.is_some_and(|s| s.op_ranker) {
        return Err(
            "--op-ranker-weights requires `opr` in --search (e.g. --search k=0,jt,vf,wp,opr)"
                .into(),
        );
    }
    let op_ranker = cli
        .op_ranker_weights
        .as_deref()
        .map(load_op_ranker_weights)
        .transpose()?
        .map(|w| legatum_ai::op_ranker::OpRankerConfig::new(w, cli.op_ranker_margin));
    if (!cli.strategies.is_empty() || cli.strategy_matchups) && cli.brain != BrainMode::Scripted {
        return Err("strategy biases require --brain scripted".into());
    }
    if !cli.strategies.is_empty() && ![1, 2, 4, 8].contains(&cli.strategies.len()) {
        return Err(
            "--strategies needs 1, 2, 4 or 8 values; use --strategy-matchups for all five".into(),
        );
    }
    if cli.strategy_matchups && (cli.games == 0 || !cli.games.is_multiple_of(20)) {
        return Err("--strategy-matchups needs --games to be a positive multiple of 20".into());
    }
    if cli.diversity_check
        && !matches!(cli.diversity_basis, DiversityBasis::Observed)
        && cli.strategies.is_empty()
        && !cli.strategy_matchups
    {
        return Err("assigned diversity checks require --strategies or --strategy-matchups".into());
    }
    let mut rule_experiments = legatum_core::experiments::RuleExperiments::default();
    for flag in &cli.rules_experiment {
        rule_experiments.apply(flag)?;
    }
    for rule in &cli.rule_off {
        rule_experiments.faction_rules_off.insert(*rule);
    }
    if cli.blitz {
        legatum_core::blitz::rules(&mut rule_experiments);
    }
    if cli.no_industry && rule_experiments.industry {
        return Err("--no-industry conflicts with --rules-experiment industry".into());
    }
    if !cli.no_industry {
        legatum_core::industry::rules(&mut rule_experiments);
    }
    if cli.provinces {
        rule_experiments.provinces = true;
    }
    if cli.limited_wars {
        rule_experiments.limited_wars = true;
    }
    // The legacy all-war start has no diplomacy, so it runs without deals.
    let deals = cli.proxy_start != Some(proxy_benchmark::ProxyStart::War);
    if cli.deals && !deals {
        return Err(
            "diplomatic deals (--deals) conflict with --proxy-start war (legacy all-war disables diplomacy)"
                .into(),
        );
    }
    let opts = RunOpts {
        lobby,
        barbarians: cli.barbarians.unwrap_or(cli.proxy.is_none()),
        deals,
        safety_cap: cli.safety_cap,
        turn_limit: cli
            .turn_limit
            .or(cli.blitz.then_some(legatum_core::blitz::TURN_LIMIT)),
        brain: cli.brain,
        proxy: cli.proxy.map(|seat| proxy_benchmark::Config {
            seat,
            rotate: cli.rotate_proxy,
            difficulty: cli.difficulty,
            start: cli
                .proxy_start
                .unwrap_or(proxy_benchmark::ProxyStart::Peace),
            version: cli.proxy_version,
        }),
        difficulty_rotation: cli.difficulty_rotation,
        strategies: std::array::from_fn(|seat| {
            if cli.strategies.is_empty() {
                None
            } else {
                Some(cli.strategies[seat % cli.strategies.len()])
            }
        }),
        strategy_matchups: cli.strategy_matchups,
        rule_experiments,
        tuning: runner::Tuning {
            ignore_missions: seat_record::legacy_seats(&cli.ignore_missions)?,
            legacy_hard: seat_record::legacy_seats(&cli.legacy_hard)?,
            params,
            opponent,
            difficulty: (cli.proxy.is_none()
                && cli.difficulty_rotation.is_none()
                && cli.difficulty != legatum_core::AiDifficulty::Normal)
                .then_some(cli.difficulty),
            search: cli.search,
            rival_search: cli.rival_search,
            op_ranker,
            search_rotation: cli.search_rotation,
            duel_matrix: cli.duel_matrix,
            duel_opponent: cli.duel_opponent,
        },
        record: cli.archive
            || cli.proxy.is_some()
            || cli.analyze
            || cli.determinism
            || cli.tape_out.is_some()
            || cli.export_replays.is_some_and(|n| n > 0),
        determinism: cli.determinism,
    };
    runner::validate_search_schedule(&opts, games)?;
    Ok((opts, games))
}

fn run(cli: &Cli, threads: usize) -> Result<ExitCode, String> {
    let (opts, games) = build_run_opts(cli)?;
    let label = sanitize(&cli.label);
    let started_secs = clock::unix_secs();
    let started_at = clock::timestamp(started_secs);
    let source = stats::SourceRevision::current();
    let archive = cli
        .archive
        .then(|| {
            legatum_archive::archive_root(cli.archive_dir.clone())
                .and_then(legatum_archive::Archive::open)
        })
        .transpose()?;
    if let Some(dir) = &cli.tape_out {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    if let Some(dir) = &cli.decision_trace {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    eprintln!(
        "legatum-sim: {} games from seed {}, {} threads, brain {}{}{}",
        games,
        cli.seed,
        threads,
        if cli.proxy.is_some() {
            "proxy-vs-ai"
        } else {
            cli.brain.name()
        },
        if opts.deals { ", deals" } else { "" },
        if cli.determinism { ", determinism" } else { "" }
    );

    let done: Mutex<Vec<GameRecord>> = Mutex::new(Vec::with_capacity(games));
    let finished = AtomicBool::new(false);
    let start = Instant::now();
    let tape_errors: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let replay_tapes = Mutex::new(std::collections::BTreeMap::new());
    let analysis = Mutex::new(legatum_analysis::Aggregate::default());

    std::thread::scope(|scope| {
        if let Some(path) = &cli.status_file {
            let (done, finished, label, started_at) = (&done, &finished, &label, &started_at);
            scope.spawn(move || {
                let mut last: Option<Instant> = None;
                loop {
                    let stop = finished.load(Ordering::Acquire);
                    if stop || last.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
                        let body = {
                            let recs = done.lock().unwrap_or_else(|p| p.into_inner());
                            status_json(label, games, &recs, started_at)
                        };
                        if let Err(e) = write_atomic(path, &body) {
                            eprintln!("status file {}: {e}", path.display());
                        }
                        last = Some(Instant::now());
                    }
                    if stop {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }

        (0..games).into_par_iter().for_each(|i| {
            let (mut rec, tape, archive_error) = if let Some(dir) = cli.decision_trace.as_deref() {
                runner::run_game_archived_with_trace(
                    i,
                    cli.seed,
                    &opts,
                    archive.as_ref(),
                    Some(dir),
                )
            } else {
                runner::run_game_archived(i, cli.seed, &opts, archive.as_ref())
            };
            if let Some(error) = archive_error {
                tape_errors
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(format!("archive game {i}: {error}"));
            }
            if let (Some(dir), Some(tape)) = (&cli.tape_out, &tape) {
                let path = dir.join(format!("game-{i:05}-seed-{}.json", rec.seed));
                if let Err(e) = fs::write(&path, tape.to_json()) {
                    tape_errors
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .push(format!("{}: {e}", path.display()));
                }
            }
            if cli.analyze || cli.proxy.is_some() {
                let result = tape
                    .as_ref()
                    .ok_or_else(|| "missing recorded tape".to_owned())
                    .and_then(|t| {
                        legatum_analysis::analyze_tape(
                            t,
                            &format!("sim-{i}-{}", rec.seed),
                            Default::default(),
                        )
                    });
                match result {
                    Ok(mut report) => {
                        if let Some(proxy) = rec.telemetry.as_mut().and_then(|t| t.proxy.as_mut()) {
                            proxy.observe_incidents(&report);
                            // The existing aggregate's AI denominator must exclude the Proxy.
                            // Factions are unique in these lobbies; no replay state is changed.
                            report.rates.retain(|r| r.faction != proxy.faction);
                            report.seats.retain(|s| s.player != proxy.seat);
                        }
                        analysis
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .add(&report);
                    }
                    Err(error) => tape_errors
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .push(format!("analyze game {i}: {error}")),
                }
            }
            if cli.export_replays.is_some_and(|n| n > 0)
                && let Some(tape) = tape
            {
                replay_tapes
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(i, tape);
            }
            let mut recs = done.lock().unwrap_or_else(|p| p.into_inner());
            recs.push(rec);
            let n = recs.len();
            if n.is_multiple_of(10) || n == games {
                eprintln!("  {n}/{games} games");
            }
        });
        finished.store(true, Ordering::Release);
    });

    let wall_ms = start.elapsed().as_millis() as u64;
    let mut records = done.into_inner().unwrap_or_else(|p| p.into_inner());
    records.sort_by_key(|r| r.index);
    if let Some(count) = cli.export_replays.filter(|n| *n > 0) {
        let mut tapes = replay_tapes.into_inner().unwrap_or_else(|p| p.into_inner());
        let mut exports = Vec::new();
        for (index, why) in replay::select(&records, count) {
            let tape = tapes
                .remove(&index)
                .ok_or_else(|| format!("missing tape for game {index}"))?;
            let mut replay = replay::from_tape(&tape, &label)?;
            replay.header.game_index = Some(index);
            exports.push((replay, why));
        }
        replay::write_replays(&cli.out, &exports)?;
        eprintln!(
            "exported {} replay(s) to {}",
            exports.len(),
            cli.out.display()
        );
    }
    let mut summary = summarize(&records);
    summary.diversity.check(GuardrailConfig {
        min_entropy: cli.diversity_min_entropy,
        min_matchup_games: cli.diversity_min_matchup_games,
    });
    let first_setup = runner::setup_for(cli.seed, &opts);
    let meta = RunMeta {
        label: label.clone(),
        date: clock::date(started_secs),
        started_at,
        games,
        first_seed: cli.seed.to_string(),
        threads,
        brain: if cli.proxy.is_some() {
            "proxy-vs-ai"
        } else {
            cli.brain.name()
        }
        .into(),
        proxy: opts.proxy,
        proxy_version: opts.proxy.map(|p| p.version),
        difficulty_rotation: cli.difficulty_rotation,
        strategies: cli.strategies.clone(),
        strategy_matchups: cli.strategy_matchups,
        all_factions: cli.all_factions,
        deals: first_setup.deals,
        rival_search: cli.rival_search.map(|c| c.label()),
        safety_cap: opts.safety_cap(),
        turn_limit: opts.turn_limit,
        determinism: cli.determinism,
        wall_ms,
        source,
        command: std::env::args().collect(),
        first_setup,
    };

    fs::create_dir_all(&cli.out_dir)
        .map_err(|e| format!("create {}: {e}", cli.out_dir.display()))?;
    let base = cli.out_dir.join(format!("{}-{}", meta.date, label));
    let md_path = base.with_extension("md");
    let json_path = base.with_extension("json");
    let analysis = (cli.analyze || cli.proxy.is_some())
        .then(|| analysis.into_inner().unwrap_or_else(|p| p.into_inner()));
    let mut markdown = stats::render_markdown(&meta, &summary, &records);
    if let Some(analysis) = &analysis {
        markdown.push_str(&analysis.markdown());
    }
    fs::write(&md_path, markdown).map_err(|e| format!("write {}: {e}", md_path.display()))?;
    let raw = json!({
        "meta": meta, "summary": summary, "games": records,
        "metric_definitions": telemetry::DEFINITIONS,
        "proxy_metric_definitions": proxy_benchmark::DEFINITIONS,
        "ai_analysis": analysis,
        "diversity_classifier_version": legatum_sim::diversity::CLASSIFIER_VERSION,
        "ai_params": { "params": opts.tuning.params, "opponent": opts.tuning.opponent },
    });
    fs::write(
        &json_path,
        serde_json::to_string_pretty(&raw).expect("records serialize"),
    )
    .map_err(|e| format!("write {}: {e}", json_path.display()))?;

    eprintln!(
        "done in {:.1}s: {} games, {} panics, avg {:.1} turns{}",
        wall_ms as f64 / 1000.0,
        summary.games,
        summary.panics,
        summary.avg_turns,
        if cli.determinism {
            format!(
                ", determinism {}/{} ok",
                summary.determinism_checked - summary.determinism_failures,
                summary.determinism_checked
            )
        } else {
            String::new()
        }
    );
    let holds = &summary.victory_holds;
    if holds.observed_games > 0 {
        eprintln!(
            "VP holds: {} started, {} broken ({:.1}%), {} completed, {} unfinished; {} hold wins, \
             {} comebacks, {} stalled",
            holds.started,
            holds.broken,
            100.0 * holds.break_rate,
            holds.completed,
            holds.unfinished,
            holds.hold_wins,
            holds.comebacks,
            summary
                .outcomes
                .get(&stats::Outcome::Stalled)
                .copied()
                .unwrap_or(0),
        );
    }
    eprintln!("wrote {}", md_path.display());
    eprintln!("wrote {}", json_path.display());
    let mut tape_errors = tape_errors.into_inner().unwrap_or_else(|p| p.into_inner());
    tape_errors.sort();
    for e in &tape_errors {
        eprintln!("tape write failed: {e}");
    }
    if !summary.telemetry.scores_reconcile() {
        eprintln!("terminal VP sources failed to reconcile; see report");
    }
    let ok = summary.panics == 0
        && summary.determinism_failures == 0
        && summary.telemetry.scores_reconcile()
        && tape_errors.is_empty();
    if ok && cli.diversity_check {
        let checks: Vec<_> = match cli.diversity_basis {
            DiversityBasis::Observed => summary.diversity.observed_check.iter().collect(),
            DiversityBasis::Assigned => summary.diversity.assigned_check.iter().collect(),
            DiversityBasis::Both => summary
                .diversity
                .observed_check
                .iter()
                .chain(summary.diversity.assigned_check.iter())
                .collect(),
        };
        for c in &checks {
            eprintln!("diversity {:?}: {}", c.status, c.reasons.join("; "));
        }
        if checks.iter().any(|c| c.status == CheckStatus::Fail) {
            return Ok(ExitCode::FAILURE);
        }
        if checks.is_empty()
            || checks
                .iter()
                .any(|c| c.status == CheckStatus::InsufficientData)
        {
            return Ok(ExitCode::from(2));
        }
    }
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn replay_tapes(dir: &Path) -> Result<ExitCode, String> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(format!("no .json tapes in {}", dir.display()));
    }
    let results: Vec<(PathBuf, Result<usize, String>)> = paths
        .into_par_iter()
        .map(|p| {
            let r = fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|s| runner::check_tape(&s));
            (p, r)
        })
        .collect();
    let mut failed = 0;
    for (p, r) in &results {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        match r {
            Ok(turns) => println!("ok    {name} ({turns} turns)"),
            Err(e) => {
                failed += 1;
                println!("FAIL  {name}: {e}");
            }
        }
    }
    if failed == 0 {
        println!(
            "PASS: {} tapes replayed natively, all hashes match (initial state, every turn, and save/load)",
            results.len()
        );
        Ok(ExitCode::SUCCESS)
    } else {
        println!("FAIL: {failed} of {} tapes diverged", results.len());
        Ok(ExitCode::FAILURE)
    }
}

/// Return true when `input` and `output` refer to the same underlying file (directly, via
/// symlink, or via hard link on Unix) so callers can refuse before truncating.
fn paths_refer_to_same_file(input: &Path, input_meta: &fs::Metadata, output: &Path) -> bool {
    if input == output {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(input), fs::canonicalize(output))
        && ca == cb
    {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(out_meta) = fs::metadata(output)
            && input_meta.dev() == out_meta.dev()
            && input_meta.ino() == out_meta.ino()
        {
            return true;
        }
    }
    #[cfg(not(unix))]
    let _ = input_meta;
    false
}

/// `--retrain LOG`: search every logged battle again, at full width, with variants.
fn retrain(
    log: &std::path::Path,
    out: Option<&std::path::Path>,
    budget: u64,
    variants: bool,
) -> ExitCode {
    use std::io::{BufRead, Write};
    let out = out
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| log.with_extension("retrain.jsonl"));
    let cfg = legatum_ai::training::TrainingConfig {
        cap_ms: 0,
        max_rollouts_per_battle: budget,
        source: "retrain".into(),
        ..Default::default()
    };
    let (input, in_meta) = match std::fs::File::open(log) {
        Ok(f) => {
            let meta = match f.metadata() {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("cannot stat {}: {e}", log.display());
                    return ExitCode::FAILURE;
                }
            };
            if meta.is_dir() {
                eprintln!("cannot read {}: is a directory", log.display());
                return ExitCode::FAILURE;
            }
            (std::io::BufReader::new(f), meta)
        }
        Err(e) => {
            eprintln!("cannot read {}: {e}", log.display());
            return ExitCode::FAILURE;
        }
    };
    if paths_refer_to_same_file(log, &in_meta, &out) {
        eprintln!(
            "refusing to overwrite input {}: --retrain-out ({}) refers to the same file",
            log.display(),
            out.display()
        );
        return ExitCode::FAILURE;
    }
    let file = match std::fs::File::create(&out) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("cannot create {}: {e}", out.display());
            return ExitCode::FAILURE;
        }
    };
    let mut output = std::io::BufWriter::new(file);
    let (mut battles, mut written, mut failed) = (0, 0, 0);
    for line in input.lines() {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                eprintln!("read {}: {e}", log.display());
                return ExitCode::FAILURE;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        match legatum_ai::training::retrain_line(&line, &cfg, variants) {
            Ok(records) => {
                battles += usize::from(!records.is_empty());
                for r in records {
                    let line = legatum_ai::training::LogLine::Decision(Box::new(r)).json();
                    if let Err(e) = writeln!(output, "{line}") {
                        eprintln!("write {}: {e}", out.display());
                        return ExitCode::FAILURE;
                    }
                    written += 1;
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("skipped a line: {e}");
            }
        }
    }
    if let Err(e) = output.flush() {
        eprintln!("flush {}: {e}", out.display());
        return ExitCode::FAILURE;
    }
    eprintln!(
        "retrained {battles} battles into {written} lines ({failed} skipped): {}",
        out.display()
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn threads_must_be_at_least_one() {
        use super::*;
        assert!(Cli::try_parse_from(["sim", "--threads", "0"]).is_err());
        assert_eq!(
            Cli::try_parse_from(["sim", "--threads", "2"])
                .unwrap()
                .threads,
            Some(2)
        );
    }

    #[test]
    fn write_atomic_preserves_existing_tmp_siblings_and_cleans_up_on_error() {
        use super::*;
        let dir = std::env::temp_dir().join(format!("legatum-write-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let target = dir.join("existing.json");
        let sentinel = dir.join("existing.json.tmp");
        fs::write(&sentinel, "sentinel-json").unwrap();
        write_atomic(&target, r#"{"ok":1}"#).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"ok":1}"#);
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "sentinel-json");

        let tmp_target = dir.join("live.tmp");
        let tmp_sentinel = dir.join("live.tmp.tmp");
        fs::write(&tmp_sentinel, "sentinel-tmp").unwrap();
        write_atomic(&tmp_target, r#"{"ok":2}"#).unwrap();
        assert_eq!(fs::read_to_string(&tmp_target).unwrap(), r#"{"ok":2}"#);
        assert_eq!(fs::read_to_string(&tmp_sentinel).unwrap(), "sentinel-tmp");

        // Renaming over an existing directory fails and must clean up the unique temp file.
        let dir_target = dir.join("as-dir");
        fs::create_dir_all(&dir_target).unwrap();
        assert!(write_atomic(&dir_target, "fail").is_err());
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "leftover temp files: {leftovers:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn write_atomic_preserves_existing_restrictive_permissions() {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("legatum-write-atomic-perms-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let target = dir.join("secret-status.json");
        fs::write(&target, "before").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o600
        );

        write_atomic(&target, r#"{"ok":true}"#).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"ok":true}"#);
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o600,
            "write_atomic must preserve existing 0600 mode"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn retrain_refuses_direct_symlink_and_hardlink_aliasing_without_truncating() {
        use super::*;
        let dir =
            std::env::temp_dir().join(format!("legatum-retrain-alias-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let src = dir.join("battle.jsonl");
        let payload = b"{\"sentinel\":true}\n{\"second\":42}\n";
        fs::write(&src, payload).unwrap();

        // Direct path aliasing.
        assert_eq!(retrain(&src, Some(&src), 16, false), ExitCode::FAILURE);
        assert_eq!(fs::read(&src).unwrap(), payload);

        // Hard-link and symlink aliasing (hard-link identity uses Unix `(dev, ino)` in
        // `paths_refer_to_same_file`).
        #[cfg(unix)]
        {
            let hard = dir.join("battle-hard.jsonl");
            fs::hard_link(&src, &hard).unwrap();
            assert_eq!(retrain(&src, Some(&hard), 16, false), ExitCode::FAILURE);
            assert_eq!(fs::read(&src).unwrap(), payload);

            let sym = dir.join("battle-sym.jsonl");
            std::os::unix::fs::symlink(&src, &sym).unwrap();
            assert_eq!(retrain(&src, Some(&sym), 16, false), ExitCode::FAILURE);
            assert_eq!(fs::read(&src).unwrap(), payload);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duel_cli_validates_lobby_and_faction_assignments() {
        use super::*;
        let default = Cli::try_parse_from(["sim"]).unwrap();
        assert_eq!(lobby_options(&default).unwrap().players, 8);
        assert_eq!(default.map_size, lobby::MapSize::Medium);
        assert!(!default.mirror);
        for players in 2..=8 {
            for size in ["small", "medium", "large"] {
                let cli = Cli::try_parse_from([
                    "sim",
                    "--players",
                    &players.to_string(),
                    "--map-size",
                    size,
                ])
                .unwrap();
                assert_eq!(lobby_options(&cli).unwrap().players, players as usize);
            }
        }
        let cli = Cli::try_parse_from([
            "sim",
            "--players",
            "2",
            "--mirror",
            "--factions",
            "India,Celts",
        ])
        .unwrap();
        assert_eq!(
            &lobby_options(&cli).unwrap().factions.unwrap()[..2],
            &[legatum_core::Faction::India, legatum_core::Faction::Celts]
        );
        for args in [
            vec!["sim", "--players", "1"],
            vec!["sim", "--players", "9"],
            vec!["sim", "--map-size", "huge"],
            vec!["sim", "--factions", "unknown,India"],
            vec![
                "sim",
                "--all-factions",
                "--players",
                "2",
                "--factions",
                "India,Celts",
            ],
            vec!["sim", "--all-factions", "--proxy", "0"],
            vec![
                "sim",
                "--players",
                "2",
                "--duel-matrix",
                "--include-faction",
                "Rome",
            ],
        ] {
            assert!(Cli::try_parse_from(args).is_err());
        }
        for args in [
            vec!["sim", "--players", "2", "--factions", "India"],
            vec!["sim", "--players", "2", "--legacy-hard", "3"],
            vec!["sim", "--players", "2", "--proxy", "0"],
            vec!["sim", "--mirror", "--brain", "mixed"],
        ] {
            assert!(lobby_options(&Cli::try_parse_from(args).unwrap()).is_err());
        }
    }

    #[test]
    fn random_all_factions_selects_seeded_lobbies_and_excludes_other_modes() {
        use super::*;
        let cli = Cli::try_parse_from([
            "sim",
            "--random-all-factions",
            "--players",
            "6",
            "--games",
            "7",
        ])
        .unwrap();
        let lobby = lobby_options(&cli).unwrap();
        assert!(lobby.random_all_factions);
        assert!(!lobby.all_factions);
        assert_eq!(lobby.players, 6);

        for incompatible in [
            &["--factions", "India,Celts"][..],
            &["--factions", "India,Celts", "--rotate-factions"],
            &["--all-factions"],
            &["--include-faction", "Inca"],
            &["--duel-matrix"],
            &["--mirror"],
            &["--strategy-matchups"],
            &["--replay", "game.tape"],
            &["--replay-export", "game.tape"],
            &["--tape-in", "game.tape"],
        ] {
            let args = ["sim", "--random-all-factions"]
                .into_iter()
                .chain(incompatible.iter().copied());
            let error = Cli::try_parse_from(args).unwrap_err();
            assert_eq!(
                error.kind(),
                clap::error::ErrorKind::ArgumentConflict,
                "{incompatible:?}: {error}"
            );
        }
    }

    #[test]
    fn proxy_protocol_allows_only_six_random_or_eight_legacy() {
        use super::*;
        // Allowed protocol 1: 6 players WITH --random-all-factions, seats 0..=5.
        for seat in 0..=5u8 {
            let cli = Cli::try_parse_from([
                "sim",
                "--players",
                "6",
                "--random-all-factions",
                "--proxy",
                &seat.to_string(),
                "--rotate-proxy",
                "--difficulty",
                "hard",
            ])
            .unwrap();
            let lobby = lobby_options(&cli).unwrap();
            assert_eq!(lobby.players, 6);
            assert!(lobby.random_all_factions);
            assert_eq!(cli.proxy, Some(seat));
        }

        // Allowed protocol 2: 8 players WITHOUT --random-all-factions, seats 0..=7.
        for seat in 0..=7u8 {
            let cli = Cli::try_parse_from([
                "sim",
                "--players",
                "8",
                "--proxy",
                &seat.to_string(),
                "--rotate-proxy",
            ])
            .unwrap();
            let lobby = lobby_options(&cli).unwrap();
            assert_eq!(lobby.players, 8);
            assert!(!lobby.random_all_factions);
            assert_eq!(cli.proxy, Some(seat));
        }

        // Refused by lobby_options: anything between or outside the two exact protocols.
        for players in [2u8, 3, 4, 5, 7] {
            let p = players.to_string();
            for with_random in [false, true] {
                let mut args = vec!["sim", "--players", &p, "--proxy", "0"];
                if with_random {
                    args.push("--random-all-factions");
                }
                let cli = Cli::try_parse_from(&args).unwrap();
                assert!(
                    lobby_options(&cli).is_err(),
                    "expected lobby_options to reject {args:?}"
                );
            }
        }
        for args in [
            vec!["sim", "--players", "6", "--proxy", "0"],
            vec![
                "sim",
                "--players",
                "8",
                "--random-all-factions",
                "--proxy",
                "0",
            ],
            vec!["sim", "--random-all-factions", "--proxy", "0"],
            vec![
                "sim",
                "--players",
                "6",
                "--random-all-factions",
                "--proxy",
                "6",
            ],
            vec![
                "sim",
                "--players",
                "6",
                "--random-all-factions",
                "--proxy",
                "7",
            ],
            vec!["sim", "--players", "6", "--strategy-matchups"],
        ] {
            let cli = Cli::try_parse_from(&args).unwrap();
            assert!(
                lobby_options(&cli).is_err(),
                "expected lobby_options to reject {args:?}"
            );
        }

        // Refused at parse time: out-of-range seat and conflicting flags with 6p random proxy.
        for extra in [
            &["--proxy", "8"][..],
            &["--proxy", "0", "--all-factions"],
            &["--proxy", "0", "--include-faction", "Rome"],
            &[
                "--proxy",
                "0",
                "--factions",
                "Rome,Athens,Sparta,Celts,India,Mongols",
            ],
            &["--proxy", "0", "--mirror"],
            &["--proxy", "0", "--strategy-matchups"],
            &["--proxy", "0", "--opponent-params", "x.json"],
        ] {
            let args = ["sim", "--players", "6", "--random-all-factions"]
                .into_iter()
                .chain(extra.iter().copied());
            assert!(
                Cli::try_parse_from(args).is_err(),
                "expected parser to reject {extra:?}"
            );
        }
    }

    #[test]
    fn rule_off_takes_snake_case_names_and_an_unknown_one_lists_the_valid_ones() {
        let cli =
            super::Cli::try_parse_from(["legatum-sim", "--rule-off", "germany_ruhr_production"])
                .unwrap();
        assert_eq!(
            cli.rule_off,
            [legatum_core::experiments::FactionRule::GermanyRuhrProduction]
        );
        let err = super::Cli::try_parse_from(["legatum-sim", "--rule-off", "germany_nope"])
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("germany_nope") && err.contains("germany_goal"),
            "{err}"
        );
    }

    #[test]
    fn rules_experiments_split_on_commas_and_reject_bad_values() {
        let cli = super::Cli::try_parse_from([
            "legatum-sim",
            "--rules-experiment",
            "tech-cost-percent=65,start-settlers=1",
        ])
        .unwrap();
        assert_eq!(cli.rules_experiment.len(), 2);
        for flag in ["tech-cost-percent=101", "start-settlers=9", "unknown"] {
            assert!(
                super::Cli::try_parse_from(["legatum-sim", "--rules-experiment", flag]).is_err()
            );
        }
    }

    use super::*;

    #[test]
    fn cli_parses_all_flags() {
        let cli = Cli::try_parse_from([
            "legatum-sim",
            "--games",
            "50",
            "--seed",
            "18446744073709551615",
            "--threads",
            "4",
            "--label",
            "balance v1",
            "--turn-limit",
            "80",
            "--determinism",
            "--brain",
            "mixed",
            "--tape-out",
            "tapes",
            "--status-file",
            "s.json",
        ])
        .unwrap();
        assert_eq!(cli.games, 50);
        assert_eq!(cli.seed, u64::MAX);
        assert_eq!(cli.threads, Some(4));
        assert_eq!(cli.turn_limit, Some(80));
        assert!(cli.determinism);
        assert_eq!(cli.brain, BrainMode::Mixed);
        assert_eq!(cli.tape_out, Some(PathBuf::from("tapes")));
        assert_eq!(cli.status_file, Some(PathBuf::from("s.json")));
        assert_eq!(sanitize(&cli.label), "balance-v1");
    }

    #[test]
    fn cli_defaults() {
        let cli = Cli::try_parse_from(["legatum-sim"]).unwrap();
        assert_eq!((cli.games, cli.seed), (10, 1));
        assert_eq!(cli.brain, BrainMode::Scripted);
        assert_eq!(cli.difficulty_rotation, None);
        assert_eq!((cli.turn_limit, cli.safety_cap), (None, None));
        assert!(!cli.determinism && cli.tape_in.is_none() && cli.status_file.is_none());
        assert!(Cli::try_parse_from(["legatum-sim", "--brain", "genius"]).is_err());
    }

    #[test]
    fn cli_difficulty_rotation_is_a_three_way_offset() {
        for offset in 0..3 {
            let cli =
                Cli::try_parse_from(["legatum-sim", "--difficulty-rotation", &offset.to_string()])
                    .unwrap();
            assert_eq!(cli.difficulty_rotation, Some(offset));
        }
        for bad in ["3", "255", "-1", "hard"] {
            assert!(Cli::try_parse_from(["legatum-sim", "--difficulty-rotation", bad]).is_err());
        }
        let cli = Cli::try_parse_from([
            "legatum-sim",
            "--difficulty-rotation",
            "0",
            "--brain",
            "random",
        ])
        .unwrap();
        assert!(
            run(&cli, 1)
                .unwrap_err()
                .contains("requires --brain scripted")
        );
    }

    #[test]
    fn safety_cap_is_separate_from_the_optional_limit() {
        let cli = Cli::try_parse_from(["legatum-sim", "--safety-cap", "77"]).unwrap();
        assert_eq!((cli.turn_limit, cli.safety_cap), (None, Some(77)));
        for args in [
            ["--turn-limit", "0"],
            ["--safety-cap", "0"],
            ["--turn-limit", "4294967295"],
        ] {
            assert!(Cli::try_parse_from(["legatum-sim", args[0], args[1]]).is_err());
        }
    }

    #[test]
    fn cli_replay_modes() {
        let cli = Cli::try_parse_from([
            "legatum-sim",
            "--replay-export",
            "tape.json",
            "--out",
            "replays",
        ])
        .unwrap();
        assert_eq!(cli.replay_export, Some(PathBuf::from("tape.json")));
        assert_eq!(cli.out, PathBuf::from("replays"));
        let cli = Cli::try_parse_from(["legatum-sim", "--export-replays", "6"]).unwrap();
        assert_eq!(cli.export_replays, Some(6));
        assert!(
            Cli::try_parse_from([
                "legatum-sim",
                "--export-replays",
                "6",
                "--replay-export",
                "tapes"
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from([
                "legatum-sim",
                "--tape-in",
                "tapes",
                "--replay-export",
                "tapes"
            ])
            .is_err()
        );
    }

    #[test]
    fn status_json_shape() {
        let v: serde_json::Value =
            serde_json::from_str(&status_json("x", 7, &[], "2026-09-26T00:00:00Z")).unwrap();
        for k in [
            "label",
            "games_total",
            "games_done",
            "running_win_rate_by_faction",
            "avg_turns",
            "panics",
            "started_at",
            "updated_at",
        ] {
            assert!(v.get(k).is_some(), "missing {k}");
        }
        assert_eq!(v["games_total"], 7);
        assert_eq!(v["games_done"], 0);
    }

    #[test]
    fn cli_ai_params_are_validated_before_any_game() {
        let dir = std::env::temp_dir().join(format!("legatum-params-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.json");
        fs::write(&good, r#"{"schema":1,"name":"cand-1"}"#).unwrap();
        let bad = dir.join("bad.json");
        fs::write(&bad, r#"{"schema":1,"name":"x","yields":{}}"#).unwrap();
        assert_eq!(load_params(&good).unwrap().name, "cand-1");
        assert!(load_params(&bad).unwrap_err().contains("yields"));
        let cli = Cli::try_parse_from([
            "legatum-sim",
            "--ai-params",
            good.to_str().unwrap(),
            "--opponent-params",
            good.to_str().unwrap(),
            "--difficulty",
            "hard",
        ])
        .unwrap();
        assert!(cli.ai_params.is_some() && cli.opponent_params.is_some());
        assert!(
            Cli::try_parse_from(["legatum-sim", "--proxy", "0", "--opponent-params", "x.json"])
                .is_err()
        );
        let cli =
            Cli::try_parse_from(["legatum-sim", "--ai-params", bad.to_str().unwrap()]).unwrap();
        assert!(run(&cli, 1).unwrap_err().contains("yields"));
    }

    #[test]
    fn cli_proxy_seat_rotation_and_difficulty() {
        let cli = Cli::try_parse_from([
            "legatum-sim",
            "--proxy",
            "7",
            "--rotate-proxy",
            "--difficulty",
            "hard",
        ])
        .unwrap();
        assert_eq!(cli.proxy, Some(7));
        assert!(cli.rotate_proxy);
        assert_eq!(cli.difficulty, legatum_core::AiDifficulty::Hard);
        assert_eq!(cli.proxy_version, 7);
        assert_eq!(cli.proxy_start, None);
        let peace =
            Cli::try_parse_from(["legatum-sim", "--proxy", "0", "--proxy-start", "peace"]).unwrap();
        assert_eq!(peace.proxy_start, Some(proxy_benchmark::ProxyStart::Peace));
        for args in [
            vec!["legatum-sim", "--proxy-version", "7"],
            vec!["legatum-sim", "--proxy", "0", "--proxy-version", "1"],
            vec!["legatum-sim", "--proxy", "0", "--proxy-version", "2"],
            vec!["legatum-sim", "--proxy", "0", "--proxy-version", "4"],
            vec!["legatum-sim", "--proxy", "0", "--proxy-version", "5"],
            vec!["legatum-sim", "--proxy", "0", "--proxy-version", "8"],
            vec!["legatum-sim", "--proxy-start", "war"],
            vec!["legatum-sim", "--proxy", "8"],
            vec!["legatum-sim", "--rotate-proxy"],
            vec!["legatum-sim", "--proxy", "0", "--difficulty-rotation", "1"],
            vec!["legatum-sim", "--proxy", "0", "--difficulty", "impossible"],
            vec!["legatum-sim", "--proxy", "0", "--strategies", "wide"],
            vec!["legatum-sim", "--proxy", "0", "--strategy-matchups"],
        ] {
            assert!(Cli::try_parse_from(args).is_err());
        }
    }

    #[test]
    fn cli_op_ranker_weights_validated_and_requires_opr() {
        let dir = std::env::temp_dir().join(format!("legatum-opr-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let good = dir.join("opr.json");
        let names = serde_json::to_string(&legatum_ai::op_ranker::FEATURE_NAMES).unwrap();
        let zeros = serde_json::to_string(&[0i32; legatum_ai::op_ranker::NUM_FEATURES]).unwrap();
        fs::write(
            &good,
            format!(
                r#"{{"score_unit":"bps","feat_scale":1000,"feature_names":{names},"expand":{{"bias":40,"weights":{zeros}}}}}"#
            ),
        )
        .unwrap();

        let loaded = load_op_ranker_weights(&good).unwrap();
        assert_eq!(loaded.expand.bias, 40);
        assert_eq!(
            loaded.score_unit,
            legatum_ai::op_ranker::ScoreUnit::BasisPoints
        );

        // Missing --search rejected by clap.
        assert!(
            Cli::try_parse_from(["legatum-sim", "--op-ranker-weights", good.to_str().unwrap()])
                .is_err()
        );
        // --search without `opr` rejected by run() before any game.
        let no_opr = Cli::try_parse_from([
            "legatum-sim",
            "--search",
            "k=0,jt,vf,wp",
            "--op-ranker-weights",
            good.to_str().unwrap(),
        ])
        .unwrap();
        assert!(run(&no_opr, 1).unwrap_err().contains("opr"));

        // --search with `opr` and `--op-ranker-margin` parses cleanly.
        let with_opr = Cli::try_parse_from([
            "legatum-sim",
            "--search",
            "k=0,jt,jtd=1,vf,wp,opr",
            "--op-ranker-weights",
            good.to_str().unwrap(),
            "--op-ranker-margin",
            "25",
        ])
        .unwrap();
        assert!(with_opr.search.unwrap().op_ranker);
        assert_eq!(with_opr.search.unwrap().joint_tactics_depth, 1);
        assert_eq!(with_opr.op_ranker_margin, 25);
    }

    #[test]
    fn cli_rival_search_parses_presets_custom_specs_and_rejects_invalid() {
        let default = Cli::try_parse_from(["legatum-sim"]).unwrap();
        assert_eq!(default.rival_search, None);

        let live = Cli::try_parse_from(["legatum-sim", "--rival-search", "live"]).unwrap();
        assert_eq!(
            live.rival_search,
            Some(legatum_ai::search::SearchConfig::live_hard())
        );

        let fast = Cli::try_parse_from(["legatum-sim", "--rival-search", "fast"]).unwrap();
        assert_eq!(
            fast.rival_search,
            Some(legatum_ai::search::SearchConfig::fast_hard())
        );

        let custom = Cli::try_parse_from([
            "legatum-sim",
            "--search",
            "live",
            "--search-rotation",
            "--rival-search",
            "k=0,jt,jtd=2,vf,wp",
        ])
        .unwrap();
        assert_eq!(
            custom.search,
            Some(legatum_ai::search::SearchConfig::live_hard())
        );
        assert_eq!(
            custom.rival_search,
            Some(legatum_ai::search::SearchConfig::parse("k=0,jt,jtd=2,vf,wp").unwrap())
        );

        for bad in ["", "   ", ",", "bogus", "jta", "live=1"] {
            assert!(
                Cli::try_parse_from(["legatum-sim", "--rival-search", bad]).is_err(),
                "expected --rival-search {bad:?} to fail"
            );
        }
        for incompatible in [
            ["--replay", "game.tape"],
            ["--replay-export", "game.tape"],
            ["--tape-in", "tapes"],
        ] {
            let err = Cli::try_parse_from([
                "legatum-sim",
                "--rival-search",
                "live",
                incompatible[0],
                incompatible[1],
            ])
            .unwrap_err();
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
        }

        // RunMeta omits rival_search when None and records canonical label when Some.
        let mut meta = RunMeta {
            label: "t".into(),
            date: "2026-12-27".into(),
            started_at: "2026-12-27T00:00:00Z".into(),
            games: 1,
            first_seed: "1".into(),
            threads: 1,
            brain: "scripted".into(),
            difficulty_rotation: None,
            proxy: None,
            proxy_version: None,
            strategies: vec![],
            strategy_matchups: false,
            all_factions: false,
            deals: false,
            rival_search: None,
            safety_cap: 600,
            turn_limit: None,
            determinism: false,
            wall_ms: 10,
            source: stats::SourceRevision::default(),
            command: vec![],
            first_setup: legatum_core::GameSetup::all_ai(1),
        };
        let unset_json = serde_json::to_value(&meta).unwrap();
        assert!(unset_json.get("rival_search").is_none());

        meta.rival_search = Some(legatum_ai::search::SearchConfig::live_hard().label());
        let set_json = serde_json::to_value(&meta).unwrap();
        assert_eq!(
            set_json["rival_search"],
            legatum_ai::search::SearchConfig::live_hard().label()
        );
    }

    #[test]
    fn cli_deals_flag_parses_validates_and_records_metadata() {
        let enabled = Cli::try_parse_from(["legatum-sim", "--deals"]).unwrap();
        assert!(enabled.deals);

        let proxy_peace = Cli::try_parse_from([
            "legatum-sim",
            "--deals",
            "--proxy",
            "0",
            "--proxy-start",
            "peace",
        ])
        .unwrap();
        assert!(proxy_peace.deals);

        let proxy_war = Cli::try_parse_from([
            "legatum-sim",
            "--deals",
            "--proxy",
            "0",
            "--proxy-start",
            "war",
        ])
        .unwrap();
        assert!(
            run(&proxy_war, 1)
                .unwrap_err()
                .contains("--proxy-start war")
        );

        // Every game has deals on, except the all-war start, which has no diplomacy.
        let war_dir = std::env::temp_dir().join(format!("legatum-sim-war-{}", std::process::id()));
        fs::create_dir_all(&war_dir).unwrap();
        let plain_proxy_war = Cli::try_parse_from([
            "legatum-sim",
            "--players",
            "8",
            "--proxy",
            "0",
            "--proxy-start",
            "war",
            "--games",
            "1",
            "--safety-cap",
            "2",
            "--out-dir",
            war_dir.to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(run(&plain_proxy_war, 1).unwrap(), ExitCode::SUCCESS);
        let _ = fs::remove_dir_all(&war_dir);

        for incompatible in [
            ["--replay", "game.tape"],
            ["--replay-export", "game.tape"],
            ["--tape-in", "tapes"],
        ] {
            let err =
                Cli::try_parse_from(["legatum-sim", "--deals", incompatible[0], incompatible[1]])
                    .unwrap_err();
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
        }

        let mut setup = legatum_core::GameSetup::all_ai(1);
        let mut meta = RunMeta {
            label: "t".into(),
            date: "2026-12-27".into(),
            started_at: "2026-12-27T00:00:00Z".into(),
            games: 1,
            first_seed: "1".into(),
            threads: 1,
            brain: "scripted".into(),
            difficulty_rotation: None,
            proxy: None,
            proxy_version: None,
            strategies: vec![],
            strategy_matchups: false,
            all_factions: false,
            deals: false,
            rival_search: None,
            safety_cap: 600,
            turn_limit: None,
            determinism: false,
            wall_ms: 10,
            source: stats::SourceRevision::default(),
            command: vec![],
            first_setup: setup.clone(),
        };
        let off_json = serde_json::to_value(&meta).unwrap();
        assert!(off_json.get("deals").is_none());
        assert!(off_json["first_setup"].get("deals").is_none());
        let off_md = stats::render_markdown(&meta, &summarize(&[]), &[]);
        assert!(!off_md.contains("Diplomatic deals"));

        setup.deals = true;
        meta.deals = true;
        meta.first_setup = setup;
        let on_json = serde_json::to_value(&meta).unwrap();
        assert_eq!(on_json["deals"], json!(true));
        assert_eq!(on_json["first_setup"]["deals"], json!(true));
        let on_md = stats::render_markdown(&meta, &summarize(&[]), &[]);
        assert!(on_md.contains("Diplomatic deals (`GameSetup::deals`): on."));
        assert!(!on_md.contains("--deals"));

        // End-to-end CLI run() wiring into written JSON + Markdown reports.
        let dir = std::env::temp_dir().join(format!("legatum-sim-deals-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(Cli::try_parse_from(["legatum-sim", "--industry", "--no-industry"]).is_err());
        assert!(Cli::try_parse_from(["legatum-sim", "--industry"]).is_ok());
        let cli_on = Cli::try_parse_from([
            "legatum-sim",
            "--deals",
            "--no-industry",
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "1",
            "--seed",
            "91243",
            "--safety-cap",
            "2",
            "--label",
            "deals-on",
            "--out-dir",
            dir.to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(run(&cli_on, 1).unwrap(), ExitCode::SUCCESS);
        let json_entry = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|ext| ext == "json"))
            .expect("json report written");
        let md_entry = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|ext| ext == "md"))
            .expect("md report written");
        let report: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(json_entry.path()).unwrap()).unwrap();
        assert_eq!(report["meta"]["deals"], json!(true));
        assert_eq!(report["meta"]["first_setup"]["deals"], json!(true));
        assert!(report["meta"]["first_setup"].get("industry").is_none());
        let md_text = fs::read_to_string(md_entry.path()).unwrap();
        assert!(md_text.contains("Diplomatic deals (`GameSetup::deals`): on."));
        let _ = fs::remove_dir_all(&dir);

        // A run with no flags has deals on, in both setup and RunMeta, without
        // attributing it to an explicit `--deals` CLI flag.
        let plain_dir =
            std::env::temp_dir().join(format!("legatum-sim-plain-deals-{}", std::process::id()));
        let _ = fs::remove_dir_all(&plain_dir);
        fs::create_dir_all(&plain_dir).unwrap();
        let cli_plain = Cli::try_parse_from([
            "legatum-sim",
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "1",
            "--seed",
            "91244",
            "--safety-cap",
            "2",
            "--label",
            "plain-deals",
            "--out-dir",
            plain_dir.to_str().unwrap(),
        ])
        .unwrap();
        assert!(!cli_plain.deals);
        assert_eq!(run(&cli_plain, 1).unwrap(), ExitCode::SUCCESS);
        let m_json_entry = fs::read_dir(&plain_dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|ext| ext == "json"))
            .expect("json report written");
        let m_md_entry = fs::read_dir(&plain_dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|ext| ext == "md"))
            .expect("md report written");
        let m_report: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(m_json_entry.path()).unwrap()).unwrap();
        assert_eq!(m_report["meta"]["deals"], json!(true));
        assert_eq!(m_report["meta"]["first_setup"]["deals"], json!(true));
        assert_eq!(m_report["meta"]["first_setup"]["industry"], json!(true));
        let m_md_text = fs::read_to_string(m_md_entry.path()).unwrap();
        assert!(m_md_text.contains("Diplomatic deals (`GameSetup::deals`): on."));
        assert!(!m_md_text.contains("--deals"));
        let _ = fs::remove_dir_all(&plain_dir);
    }

    #[test]
    fn repin_script_explicit_setup_matches_determinism_fixtures() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let script = fs::read_to_string(manifest_dir.join("../../tools/sim/repin.sh"))
            .expect("read tools/sim/repin.sh");
        let after = script
            .split_once("tapes=(")
            .expect("tools/sim/repin.sh defines tapes=(...)")
            .1;
        let body = after
            .split_once(')')
            .expect("tools/sim/repin.sh closes tapes=(...)")
            .0;
        let mut argv = vec!["legatum-sim".to_owned()];
        for token in body.split_whitespace() {
            let unquoted = token.trim_matches('"');
            let value = match unquoted {
                "$threads" => "1",
                "$fixtures" => "crates/sim/tests/fixtures",
                other => other,
            };
            argv.push(value.to_owned());
        }
        let cli = Cli::try_parse_from(&argv).expect("repin.sh tapes args parse");
        assert_eq!(cli.games, 3);
        assert_eq!(cli.seed, u64::MAX - 2);
        assert_eq!(cli.turn_limit, Some(40));
        assert_eq!(cli.brain, BrainMode::Mixed);
        assert_eq!(cli.players, 8);
        assert_eq!(cli.map_size, lobby::MapSize::Medium);
        assert_eq!(cli.difficulty, legatum_core::AiDifficulty::Normal);
        assert_eq!(cli.barbarians, Some(true));
        assert!(cli.industry, "repin.sh must pass --industry explicitly");
        assert!(cli.deals, "repin.sh must pass --deals explicitly");

        let (opts, games) = build_run_opts(&cli).expect("repin.sh options validate");
        assert_eq!(games, 3);

        let fixtures_dir = manifest_dir.join("tests/fixtures");
        let fixtures = [
            (u64::MAX - 2, "game-00000-seed-18446744073709551613.json"),
            (u64::MAX - 1, "game-00001-seed-18446744073709551614.json"),
            (u64::MAX, "game-00002-seed-18446744073709551615.json"),
        ];
        for (index, (seed, file)) in fixtures.into_iter().enumerate() {
            let raw = fs::read_to_string(fixtures_dir.join(file)).expect("read fixture tape");
            let tape = legatum_wasm::tape::Tape::from_json(&raw).expect("fixture tape parses");
            let setup = runner::setup_for_game(seed, index, &opts);
            assert_eq!(
                setup, tape.setup,
                "tools/sim/repin.sh setup drifted from committed fixture for seed {seed}"
            );
        }
    }
}
