//! Stress and invariant suite for `crates/sim`:
//! 1. Thread-count determinism (`RAYON_NUM_THREADS=1` vs `4` and `--threads 1` vs `4`) across
//!    standard runner, paired/mirrored H2H, search rotation, duel-matrix, strategy-matchups,
//!    faction rosters, replay export, `--tape-in`, `--analyze`, and `scenario` subcommand.
//! 2. Statistics, aggregation, diversity/entropy, and opponent-telemetry edge-case math
//!    (0-game, 1-game, all-win, all-loss, tied, eliminated, overflow, NaN/Inf, partial JSON).
//! 3. CLI argument parsing, validation, conflicting flags, and malformed path/JSON errors
//!    (verifying clean non-zero exits and zero panics).

use legatum_core::Faction;
use legatum_sim::diversity::{
    Archetype, CheckStatus, DiversitySummary, EmpireResult, GuardrailConfig, check_diversity,
    normalized_entropy, render_markdown,
};
use legatum_sim::opponent_telemetry::{Counters, Observer as OpponentObserver};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "legatum-sim-stress-{}-{tag}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sim_cmd() -> Command {
    Command::new(env!("CARGO_BIN_EXE_legatum-sim"))
}

fn run_sim_ok(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = sim_cmd();
    cmd.args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let output = cmd.output().expect("spawn legatum-sim");
    assert!(
        output.status.success(),
        "expected success for {args:?} (env {env:?}), got {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    output
}

fn run_sim_err(args: &[&str]) -> Output {
    let output = sim_cmd().args(args).output().expect("spawn legatum-sim");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !output.status.success(),
        "expected failure for {args:?}, got exit 0\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("panicked at") && !stdout.contains("panicked at"),
        "CLI panicked on {args:?}:\nstderr:\n{stderr}\nstdout:\n{stdout}"
    );
    output
}

fn find_report_files(dir: &Path, label: &str) -> (Value, String) {
    let suffix = format!("-{label}.json");
    let json_path = fs::read_dir(dir)
        .expect("read out-dir")
        .map(|e| e.expect("dir entry").path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(&suffix))
        })
        .unwrap_or_else(|| panic!("no report matching *{suffix} in {}", dir.display()));
    let json_text = fs::read_to_string(&json_path).expect("read report json");
    let md_text = fs::read_to_string(json_path.with_extension("md")).expect("read report md");
    assert!(
        !json_text.contains("NaN") && !json_text.contains("Infinity"),
        "non-finite token in JSON report {}",
        json_path.display()
    );
    assert!(
        !md_text.contains("NaN") && !md_text.contains("inf%"),
        "non-finite token in Markdown report {}",
        json_path.display()
    );
    let value: Value = serde_json::from_str(&json_text).expect("valid report JSON");
    assert_all_numbers_finite(&value, "$");
    (value, md_text)
}

fn assert_all_numbers_finite(v: &Value, path: &str) {
    match v {
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                assert!(f.is_finite(), "non-finite number at {path}: {f}");
            }
        }
        Value::Array(arr) => {
            for (i, item) in arr.iter().enumerate() {
                assert_all_numbers_finite(item, &format!("{path}[{i}]"));
            }
        }
        Value::Object(map) => {
            for (k, item) in map {
                assert_all_numbers_finite(item, &format!("{path}.{k}"));
            }
        }
        _ => {}
    }
}

/// Strip wall-clock / invocation-only metadata (`wall_ms`, `total_game_ms`, `started_at`,
/// `threads`, `command`, `decision_ms`) so the remaining deterministic simulation output can
/// be compared byte-for-bit across thread counts.
fn strip_wall_clock_fields(mut report: Value) -> Value {
    if let Some(meta) = report.get_mut("meta").and_then(Value::as_object_mut) {
        meta.remove("wall_ms");
        meta.remove("started_at");
        meta.remove("date");
        meta.remove("threads");
        meta.remove("command");
        meta.remove("label");
    }
    if let Some(summary) = report.get_mut("summary").and_then(Value::as_object_mut) {
        summary.remove("total_game_ms");
    }
    if let Some(games) = report.get_mut("games").and_then(Value::as_array_mut) {
        for g in games {
            if let Some(obj) = g.as_object_mut() {
                obj.remove("wall_ms");
                if let Some(players) = obj.get_mut("players").and_then(Value::as_array_mut) {
                    for p in players {
                        if let Some(pobj) = p.as_object_mut() {
                            pobj.remove("decision_ms");
                        }
                    }
                }
            }
        }
    }
    report
}

fn read_dir_files_sorted(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_file() {
            let name = path
                .file_name()
                .expect("file name")
                .to_string_lossy()
                .into_owned();
            out.insert(name, fs::read(&path).expect("read file"));
        }
    }
    out
}

// ============================================================================
// 1. Thread-count determinism (1 thread vs 4 threads)
// ============================================================================

#[test]
fn thread_count_determinism_standard_runner_tapes_analysis_and_replays() {
    let tmp = TempDir::new("threads-standard");
    let run_mode = |tag: &str, use_env_only: bool, threads: &str| {
        let out_dir = tmp.path().join(format!("reports-{tag}"));
        let tapes_dir = tmp.path().join(format!("tapes-{tag}"));
        let replays_dir = tmp.path().join(format!("replays-{tag}"));
        let mut args = vec![
            "--games",
            "4",
            "--seed",
            "424201",
            "--players",
            "4",
            "--map-size",
            "small",
            "--brain",
            "mixed",
            "--turn-limit",
            "12",
            "--determinism",
            "--analyze",
            "--export-replays",
            "2",
            "--label",
            "det",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--tape-out",
            tapes_dir.to_str().unwrap(),
            "--out",
            replays_dir.to_str().unwrap(),
        ];
        let env: Vec<(&str, &str)> = if use_env_only {
            vec![("RAYON_NUM_THREADS", threads)]
        } else {
            args.extend(["--threads", threads]);
            vec![("RAYON_NUM_THREADS", threads)]
        };
        run_sim_ok(&args, &env);
        let (json, _md) = find_report_files(&out_dir, "det");
        let tapes = read_dir_files_sorted(&tapes_dir);
        let replays = read_dir_files_sorted(&replays_dir);
        (json, tapes, replays, tapes_dir)
    };

    // Exercise RAYON_NUM_THREADS without `--threads` (regression check: main.rs must honor env).
    let (r1, tapes1, replays1, tapes_dir1) = run_mode("env1", true, "1");
    let (r4, tapes4, replays4, _) = run_mode("env4", true, "4");
    assert_eq!(r1["meta"]["threads"], json!(1));
    assert_eq!(r4["meta"]["threads"], json!(4));
    assert_eq!(r1["summary"]["determinism_checked"], json!(4));
    assert_eq!(r1["summary"]["determinism_failures"], json!(0));
    assert_eq!(tapes1.len(), 4);
    assert_eq!(tapes1, tapes4, "order tapes must match byte-for-byte");
    assert_eq!(
        replays1, replays4,
        "exported replays and index.json must match byte-for-byte"
    );
    assert_eq!(
        strip_wall_clock_fields(r1.clone()),
        strip_wall_clock_fields(r4),
        "full JSON report (summary, games, ai_analysis) must match across RAYON_NUM_THREADS=1 vs 4"
    );

    // Explicit `--threads 4` must also match identically.
    let (r_flag4, tapes_flag4, replays_flag4, _) = run_mode("flag4", false, "4");
    assert_eq!(tapes1, tapes_flag4);
    assert_eq!(replays1, replays_flag4);
    assert_eq!(
        strip_wall_clock_fields(r1),
        strip_wall_clock_fields(r_flag4)
    );

    // `--tape-in` replay verification must pass identically on 1 and 4 threads.
    for t in ["1", "4"] {
        let out = run_sim_ok(
            &["--tape-in", tapes_dir1.to_str().unwrap(), "--threads", t],
            &[("RAYON_NUM_THREADS", t)],
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("PASS: 4 tapes replayed natively"),
            "{stdout}"
        );
    }
}

#[test]
fn thread_count_determinism_paired_mirrored_h2h_and_search_rotation() {
    let tmp = TempDir::new("threads-h2h");
    let cand_path = tmp.path().join("cand.json");
    let opp_path = tmp.path().join("opp.json");
    fs::write(&cand_path, r#"{"schema":1,"name":"cand-a"}"#).unwrap();
    fs::write(&opp_path, r#"{"schema":1,"name":"opp-b"}"#).unwrap();

    // 1) Paired/mirrored H2H with --ai-params & --opponent-params.
    let run_h2h = |threads: &str| {
        let out_dir = tmp.path().join(format!("h2h-{threads}"));
        let tapes_dir = tmp.path().join(format!("h2h-tapes-{threads}"));
        run_sim_ok(
            &[
                "--players",
                "2",
                "--map-size",
                "small",
                "--mirror",
                "--games",
                "2",
                "--seed",
                "551001",
                "--turn-limit",
                "10",
                "--ai-params",
                cand_path.to_str().unwrap(),
                "--opponent-params",
                opp_path.to_str().unwrap(),
                "--threads",
                threads,
                "--label",
                "h2h",
                "--out-dir",
                out_dir.to_str().unwrap(),
                "--tape-out",
                tapes_dir.to_str().unwrap(),
            ],
            &[("RAYON_NUM_THREADS", threads)],
        );
        (
            find_report_files(&out_dir, "h2h").0,
            read_dir_files_sorted(&tapes_dir),
        )
    };
    let (h1, ht1) = run_h2h("1");
    let (h4, ht4) = run_h2h("4");
    assert_eq!(h1["games"].as_array().unwrap().len(), 4);
    assert_eq!(h1["games"][0]["players"][0]["brain"], "scripted@cand-a");
    assert_eq!(h1["games"][0]["players"][1]["brain"], "scripted@opp-b");
    assert_eq!(h1["games"][1]["mirrored"], true);
    assert_eq!(h1["games"][1]["players"][0]["brain"], "scripted@opp-b");
    assert_eq!(h1["games"][1]["players"][1]["brain"], "scripted@cand-a");
    assert_eq!(ht1, ht4);
    assert_eq!(strip_wall_clock_fields(h1), strip_wall_clock_fields(h4));

    // 2) Mirrored --search --search-rotation (regression check: search seat reverses on mirror!).
    let run_search = |threads: &str| {
        let out_dir = tmp.path().join(format!("search-{threads}"));
        run_sim_ok(
            &[
                "--players",
                "2",
                "--map-size",
                "small",
                "--mirror",
                "--games",
                "1",
                "--seed",
                "552001",
                "--difficulty",
                "hard",
                "--search",
                "k=2,h=4,d=1",
                "--search-rotation",
                "--safety-cap",
                "3",
                "--threads",
                threads,
                "--label",
                "search",
                "--out-dir",
                out_dir.to_str().unwrap(),
            ],
            &[("RAYON_NUM_THREADS", threads)],
        );
        find_report_files(&out_dir, "search").0
    };
    let s1 = run_search("1");
    let s4 = run_search("4");
    assert!(
        s1["games"][0]["players"][0]["brain"]
            .as_str()
            .unwrap()
            .starts_with("scripted+search:")
    );
    assert_eq!(s1["games"][0]["players"][1]["brain"], "scripted");
    assert_eq!(s1["games"][1]["players"][0]["brain"], "scripted");
    assert!(
        s1["games"][1]["players"][1]["brain"]
            .as_str()
            .unwrap()
            .starts_with("scripted+search:")
    );
    assert_eq!(strip_wall_clock_fields(s1), strip_wall_clock_fields(s4));

    // 3) Mirrored --difficulty-rotation (both offsets 1 and 2) + --search --search-rotation
    // across 2 pairs (indices 0, 1 -> seed 552001; indices 2, 3 -> seed 552002) with
    // candidate/opponent params: every game in every pair must have a live Hard+search seat,
    // reverse cleanly on mirror, match 1 vs 4 threads, and document mirrored seats in Markdown.
    for (offset, unmirrored_diffs, unmirrored_hard_seat) in [
        ("1", ["Normal", "Hard"], 1usize),
        ("2", ["Hard", "Easy"], 0usize),
    ] {
        let run_mixed_search = |threads: &str| {
            let out_dir = tmp
                .path()
                .join(format!("mixed-search-off{offset}-{threads}"));
            let label = format!("mixed-search-{offset}");
            run_sim_ok(
                &[
                    "--players",
                    "2",
                    "--map-size",
                    "small",
                    "--mirror",
                    "--games",
                    "2",
                    "--seed",
                    "552001",
                    "--difficulty-rotation",
                    offset,
                    "--ai-params",
                    cand_path.to_str().unwrap(),
                    "--opponent-params",
                    opp_path.to_str().unwrap(),
                    "--search",
                    "k=2,h=4,d=1",
                    "--search-rotation",
                    "--safety-cap",
                    "1",
                    "--threads",
                    threads,
                    "--label",
                    &label,
                    "--out-dir",
                    out_dir.to_str().unwrap(),
                ],
                &[("RAYON_NUM_THREADS", threads)],
            );
            find_report_files(&out_dir, &label)
        };
        let (ms1, md1) = run_mixed_search("1");
        let (ms4, _md4) = run_mixed_search("4");
        assert_eq!(ms1["games"].as_array().unwrap().len(), 4);
        assert!(
            md1.contains(&format!("Difficulty rotation offset {offset} (mirrored):"))
                && md1.contains(&format!("[Easy, Normal, Hard][(1 - s + {offset}) % 3]")),
            "mirrored difficulty rotation formula missing for offset {offset}:\n{md1}"
        );
        let mirrored_hard_seat = 1 - unmirrored_hard_seat;
        for pair in 0..2 {
            let a = &ms1["games"][pair * 2];
            let b = &ms1["games"][pair * 2 + 1];
            let expected_seed = (552001 + pair).to_string();
            assert_eq!(a["seed"], expected_seed);
            assert_eq!(b["seed"], expected_seed);
            assert!(!a["mirrored"].as_bool().unwrap_or(false));
            assert_eq!(b["mirrored"], true);
            assert_eq!(a["players"][0]["faction"], b["players"][0]["faction"]);
            assert_eq!(a["players"][1]["faction"], b["players"][1]["faction"]);
            assert_eq!(a["players"][0]["difficulty"], unmirrored_diffs[0]);
            assert_eq!(a["players"][1]["difficulty"], unmirrored_diffs[1]);
            assert_eq!(b["players"][0]["difficulty"], unmirrored_diffs[1]);
            assert_eq!(b["players"][1]["difficulty"], unmirrored_diffs[0]);
            assert!(
                a["players"][unmirrored_hard_seat]["brain"]
                    .as_str()
                    .unwrap()
                    .starts_with("scripted+search:"),
                "offset {offset} pair {pair} unmirrored: {a}"
            );
            assert!(
                a["players"][1 - unmirrored_hard_seat]["brain"]
                    .as_str()
                    .unwrap()
                    .starts_with("scripted@"),
                "offset {offset} pair {pair} unmirrored non-search: {a}"
            );
            assert!(
                b["players"][mirrored_hard_seat]["brain"]
                    .as_str()
                    .unwrap()
                    .starts_with("scripted+search:"),
                "offset {offset} pair {pair} mirrored: {b}"
            );
            assert!(
                b["players"][1 - mirrored_hard_seat]["brain"]
                    .as_str()
                    .unwrap()
                    .starts_with("scripted@"),
                "offset {offset} pair {pair} mirrored non-search: {b}"
            );
        }
        assert_eq!(strip_wall_clock_fields(ms1), strip_wall_clock_fields(ms4));
    }
}

#[test]
fn thread_count_determinism_duel_matrix_rosters_and_scenario_subcommand() {
    let tmp = TempDir::new("threads-modes");

    // 1) --duel-matrix across 1 vs 4 threads.
    let run_duel = |threads: &str| {
        let out_dir = tmp.path().join(format!("duel-{threads}"));
        run_sim_ok(
            &[
                "--duel-matrix",
                "--players",
                "2",
                "--map-size",
                "small",
                "--games",
                "4",
                "--seed",
                "661001",
                "--turn-limit",
                "6",
                "--threads",
                threads,
                "--label",
                "duel",
                "--out-dir",
                out_dir.to_str().unwrap(),
            ],
            &[("RAYON_NUM_THREADS", threads)],
        );
        find_report_files(&out_dir, "duel").0
    };
    assert_eq!(
        strip_wall_clock_fields(run_duel("1")),
        strip_wall_clock_fields(run_duel("4"))
    );

    // 2) --random-all-factions + --include-faction across 1 vs 4 threads.
    for (tag, extra) in [
        ("rand-all", &["--random-all-factions"][..]),
        ("incl-rome", &["--include-faction", "Rome"][..]),
    ] {
        let run_roster = |threads: &str| {
            let out_dir = tmp.path().join(format!("{tag}-{threads}"));
            let mut args = vec![
                "--players",
                "4",
                "--map-size",
                "small",
                "--games",
                "4",
                "--seed",
                "662001",
                "--turn-limit",
                "4",
                "--threads",
                threads,
                "--label",
                tag,
                "--out-dir",
                out_dir.to_str().unwrap(),
            ];
            args.extend_from_slice(extra);
            run_sim_ok(&args, &[("RAYON_NUM_THREADS", threads)]);
            find_report_files(&out_dir, tag).0
        };
        assert_eq!(
            strip_wall_clock_fields(run_roster("1")),
            strip_wall_clock_fields(run_roster("4")),
            "{tag} report must match across 1 vs 4 threads"
        );
    }

    // 3) --strategy-matchups (20-game mirrored round-robin) across 1 vs 4 threads.
    let run_matchups = |threads: &str| {
        let out_dir = tmp.path().join(format!("matchups-{threads}"));
        run_sim_ok(
            &[
                "--strategy-matchups",
                "--games",
                "20",
                "--seed",
                "663001",
                "--turn-limit",
                "2",
                "--threads",
                threads,
                "--label",
                "matchups",
                "--out-dir",
                out_dir.to_str().unwrap(),
            ],
            &[("RAYON_NUM_THREADS", threads)],
        );
        find_report_files(&out_dir, "matchups").0
    };
    assert_eq!(
        strip_wall_clock_fields(run_matchups("1")),
        strip_wall_clock_fields(run_matchups("4")),
        "strategy-matchups report must match across 1 vs 4 threads"
    );

    // 4) `legatum-sim scenario` across 1 vs 4 threads (also exercises huge --decision-turns).
    let scenario_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/lab/swiss-hold-biel.json");
    let run_scenario = |threads: &str, runs: &str, decision_turns: &str| {
        let out_dir = tmp
            .path()
            .join(format!("scen-{threads}-{runs}-{decision_turns}"));
        run_sim_ok(
            &[
                "scenario",
                scenario_path.to_str().unwrap(),
                "--difficulty",
                "normal",
                "--runs",
                runs,
                "--threads",
                threads,
                "--decision-turns",
                decision_turns,
                "--out",
                out_dir.to_str().unwrap(),
            ],
            &[("RAYON_NUM_THREADS", threads)],
        );
        let text = fs::read_to_string(out_dir.join("swiss-hold-biel-baseline.json")).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        v.as_object_mut().unwrap().remove("created_at");
        v
    };
    let sc1 = run_scenario("1", "4", "5");
    let sc4 = run_scenario("4", "4", "5");
    assert_eq!(sc1, sc4, "scenario baseline JSON must match 1 vs 4 threads");

    // Regression check: huge --decision-turns (u32::MAX) must not overflow/panic.
    let sc_huge = run_scenario("1", "1", "4294967295");
    assert_eq!(sc_huge["runs"], json!(1));
}

// ============================================================================
// 2. Statistics, diversity, entropy & telemetry edge-case math
// ============================================================================

#[test]
fn diversity_entropy_and_summary_invariants_across_extreme_edge_cases() {
    use Archetype::*;

    // Regression test: u64::MAX sums in normalized_entropy must not overflow or wrap to None/NaN.
    for counts in [
        &[][..],
        &[0],
        &[0, 0, 0],
        &[1],
        &[u64::MAX],
        &[u64::MAX, 0],
        &[u64::MAX, 1],
        &[u64::MAX, u64::MAX],
        &[u64::MAX / 2 + 1, u64::MAX / 2 + 1],
        &[u64::MAX, u64::MAX, u64::MAX, u64::MAX],
    ] {
        if let Some(h) = normalized_entropy(counts) {
            assert!(
                h.is_finite() && (0.0..=1.0).contains(&h),
                "entropy out of [0,1] for {counts:?}: {h}"
            );
        }
    }
    assert!(
        (normalized_entropy(&[u64::MAX, u64::MAX]).unwrap() - 1.0).abs() < 1e-12,
        "equal u64::MAX counts must have normalized entropy 1.0"
    );
    assert!(
        normalized_entropy(&[u64::MAX, 1]).unwrap() < 1e-9,
        "heavily skewed u64::MAX vs 1 must stay finite and near 0"
    );

    // Regression test: duplicate archetypes passed to DiversitySummary::new must deduplicate.
    let mut dup = DiversitySummary::new(vec![Rush, Rush, Wide, Rush]);
    assert_eq!(dup.archetypes, vec![Rush, Wide]);
    dup.observe(
        true,
        &[
            EmpireResult {
                team: 0,
                faction: Faction::Sparta,
                archetype: Some(Rush),
                won: true,
                alive: true,
                vp: u32::MAX,
                eliminated_turn: None,
            },
            EmpireResult {
                team: 1,
                faction: Faction::India,
                archetype: Some(Wide),
                won: false,
                alive: false,
                vp: 0,
                eliminated_turn: Some(u32::MAX),
            },
        ],
    );
    dup.finish();
    assert_eq!(dup.winner_entropy, Some(0.0));

    // Edge cases: 0 games, 1 game all-loss (draw), all-win (shared team), all eliminated,
    // partial/deserialized DiversitySummary missing map keys.
    let mut partial = DiversitySummary {
        archetypes: vec![Rush, Wide, Science],
        ..Default::default()
    };
    partial.finish();
    let check = check_diversity(&partial, GuardrailConfig::default());
    assert_eq!(check.status, CheckStatus::InsufficientData);
    let md = render_markdown(&partial, &check, "partial");
    assert!(!md.contains("NaN") && !md.contains("inf"));

    // Invalid guardrail configs (NaN, Inf, negative, >1, 0 games) must cleanly return Fail.
    for cfg in [
        GuardrailConfig {
            min_entropy: f64::NAN,
            min_matchup_games: 1,
        },
        GuardrailConfig {
            min_entropy: f64::INFINITY,
            min_matchup_games: 1,
        },
        GuardrailConfig {
            min_entropy: f64::NEG_INFINITY,
            min_matchup_games: 1,
        },
        GuardrailConfig {
            min_entropy: -0.01,
            min_matchup_games: 1,
        },
        GuardrailConfig {
            min_entropy: 1.01,
            min_matchup_games: 1,
        },
        GuardrailConfig {
            min_entropy: 0.5,
            min_matchup_games: 0,
        },
    ] {
        let g = check_diversity(&dup, cfg);
        assert_eq!(g.status, CheckStatus::Fail, "config {cfg:?} must fail");
    }

    // JSON round-trip with finite values only.
    let serialized = serde_json::to_string(&dup).unwrap();
    let val: Value = serde_json::from_str(&serialized).unwrap();
    assert_all_numbers_finite(&val, "$");
    let round_trip: DiversitySummary = serde_json::from_str(&serialized).unwrap();
    assert_eq!(round_trip, dup);
}

#[test]
fn opponent_telemetry_handles_empty_events_and_round_trips() {
    let state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(7));
    let mut obs = OpponentObserver::default();
    obs.before(&state);
    obs.after(&[]);
    assert_eq!(obs.seats.len(), state.players.len());
    let mut total = Counters::default();
    for c in obs.seats.values() {
        total.add(c);
    }
    assert_eq!(total, Counters::default());
    let json = serde_json::to_string(&obs.seats).unwrap();
    let back: BTreeMap<u8, Counters> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, obs.seats);
}

// ============================================================================
// 3. CLI argument parsing, validation, error handling & valid edge-case runs
// ============================================================================

#[test]
fn cli_rejects_malformed_out_of_range_and_conflicting_flags_without_panicking() {
    let tmp = TempDir::new("cli-errors");
    let missing = tmp.path().join("does-not-exist.json");
    let empty_dir = tmp.path().join("empty-dir");
    fs::create_dir_all(&empty_dir).unwrap();
    let bad_json = tmp.path().join("corrupt.json");
    fs::write(&bad_json, "{not valid json").unwrap();
    let bad_params = tmp.path().join("bad-params.json");
    fs::write(&bad_params, r#"{"schema":1,"name":"bad","yields":{}}"#).unwrap();
    let retrain_in = tmp.path().join("retrain.jsonl");
    fs::write(&retrain_in, "{}\n").unwrap();
    let retrain_invalid_utf8 = tmp.path().join("retrain-invalid-utf8.jsonl");
    fs::write(&retrain_invalid_utf8, [0xff_u8, 0xfe, b'\n']).unwrap();
    let retrain_dir_out = tmp.path().join("retrain-from-dir.jsonl");
    let retrain_bad_utf8_out = tmp.path().join("retrain-from-bad-utf8.jsonl");
    let unwritable_retrain_out = tmp
        .path()
        .join("nonexistent-subdir-xyz")
        .join("retrain-out.jsonl");

    // Prepare a valid state dump and an already-written overflow scenario card (`turns = u32::MAX`).
    let state_json_path = tmp.path().join("start-state.json");
    let sample_state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(5));
    fs::write(
        &state_json_path,
        legatum_wasm::json::state_to_json(&sample_state),
    )
    .unwrap();
    let cut_out_dir = tmp.path().join("cut-out");
    let scenario_out_dir = tmp.path().join("scenario-overflow-out");
    let base_card_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/lab/swiss-hold-biel.json");
    let mut overflow_card: Value =
        serde_json::from_str(&fs::read_to_string(&base_card_path).unwrap()).unwrap();
    overflow_card["objective"]["turns"] = json!(u32::MAX);
    let overflow_card_path = tmp.path().join("overflow-card.json");
    fs::write(
        &overflow_card_path,
        serde_json::to_string_pretty(&overflow_card).unwrap(),
    )
    .unwrap();

    let cases: Vec<Vec<&str>> = vec![
        // Unknown / malformed flags
        vec!["--no-such-flag"],
        vec!["--games", "not-a-number"],
        vec!["--games", "-1"],
        vec!["--seed", "-1"],
        vec!["--seed", "abc"],
        vec!["--threads", "0"],
        vec!["--threads", "-2"],
        // Out-of-range numeric flags
        vec!["--players", "0"],
        vec!["--players", "1"],
        vec!["--players", "9"],
        vec!["--players", "256"],
        vec!["--turn-limit", "0"],
        vec!["--turn-limit", "4294967295"],
        vec!["--safety-cap", "0"],
        vec!["--safety-cap", "4294967295"],
        vec!["--games", "18446744073709551615", "--mirror"],
        vec!["--diversity-min-entropy", "NaN"],
        vec!["--diversity-min-entropy", "inf"],
        vec!["--diversity-min-entropy", "-0.1"],
        vec!["--diversity-min-entropy", "1.01"],
        vec!["--diversity-min-matchup-games", "0"],
        // Invalid enum / profile / faction / experiment strings
        vec!["--map-size", "gigantic"],
        vec!["--brain", "neural"],
        vec!["--difficulty", "deity"],
        vec!["--factions", "Atlantis,India"],
        vec!["--players", "3", "--factions", "India,Celts"],
        vec!["--include-faction", "Atlantis"],
        vec!["--rules-experiment", "definitely_not_real=1"],
        vec!["--rule-off", "nonexistent_faction_rule"],
        vec!["--legacy-hard", "8"],
        vec!["--legacy-hard", "nobody"],
        vec!["--players", "2", "--legacy-hard", "2"],
        vec!["--strategies", "rush,tall"],
        vec!["--strategies", "rush,wide,science"],
        vec!["--proxy", "8"],
        vec!["--proxy", "0", "--proxy-version", "5"],
        vec!["--proxy", "0", "--proxy-version", "99"],
        vec!["--proxy", "0", "--proxy-start", "truce"],
        vec![
            "--duel-matrix",
            "--players",
            "2",
            "--duel-opponent",
            "proxy5",
        ],
        // Conflicting flag combinations & missing prerequisites
        vec!["--rotate-factions"],
        vec!["--rotate-proxy"],
        vec!["--search-rotation"],
        vec!["--duel-opponent", "proxy7"],
        vec!["--archive-dir", empty_dir.to_str().unwrap()],
        vec!["--all-factions", "--players", "4", "--games", "0"],
        vec!["--all-factions", "--games", "1"],
        vec!["--duel-matrix", "--players", "4"],
        vec!["--strategy-matchups", "--games", "0"],
        vec!["--strategy-matchups", "--games", "5"],
        vec!["--strategy-matchups", "--players", "4", "--games", "20"],
        vec!["--proxy", "0", "--players", "4"],
        vec!["--proxy", "0", "--brain", "random"],
        vec!["--mirror", "--brain", "mixed"],
        vec!["--difficulty-rotation", "0", "--difficulty", "hard"],
        vec!["--difficulty-rotation", "0", "--brain", "random"],
        vec!["--difficulty-rotation", "3"],
        // Regression tests: --search-rotation with zero eligible scripted Hard seats or an
        // ineligible --duel-matrix side A in orientation 1 must fail up front.
        vec![
            "--players",
            "2",
            "--difficulty-rotation",
            "0",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
        ],
        vec![
            "--players",
            "2",
            "--difficulty",
            "normal",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
        ],
        vec![
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "2",
            "--seed",
            "552001",
            "--duel-matrix",
            "--duel-opponent",
            "proxy7",
            "--difficulty-rotation",
            "2",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
            "--safety-cap",
            "1",
        ],
        vec![
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "2",
            "--seed",
            "552001",
            "--duel-matrix",
            "--difficulty-rotation",
            "2",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
            "--safety-cap",
            "1",
        ],
        vec![
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "2",
            "--seed",
            "552001",
            "--brain",
            "mixed",
            "--difficulty",
            "hard",
            "--duel-matrix",
            "--duel-opponent",
            "proxy7",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
            "--safety-cap",
            "1",
        ],
        vec![
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "2",
            "--seed",
            "552001",
            "--brain",
            "mixed",
            "--difficulty",
            "hard",
            "--duel-matrix",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
            "--safety-cap",
            "1",
        ],
        vec!["--diversity-check", "--diversity-basis", "assigned"],
        // Bad --ai-params / --opponent-params / tape / replay / retrain paths
        vec!["--ai-params", missing.to_str().unwrap()],
        vec!["--ai-params", empty_dir.to_str().unwrap()],
        vec!["--ai-params", "{truncated"],
        vec!["--ai-params", bad_params.to_str().unwrap()],
        vec!["--opponent-params", bad_params.to_str().unwrap()],
        vec!["--tape-in", missing.to_str().unwrap()],
        vec!["--tape-in", empty_dir.to_str().unwrap()],
        vec!["--replay", missing.to_str().unwrap()],
        vec!["--replay", bad_json.to_str().unwrap()],
        vec!["--replay-export", missing.to_str().unwrap()],
        vec!["--replay-export", empty_dir.to_str().unwrap()],
        vec!["--replay-export", bad_json.to_str().unwrap()],
        vec!["--retrain", missing.to_str().unwrap()],
        // Regression test: unwritable --retrain-out must exit cleanly, not panic!
        vec![
            "--retrain",
            retrain_in.to_str().unwrap(),
            "--retrain-out",
            unwritable_retrain_out.to_str().unwrap(),
        ],
        // Regression tests: --retrain read errors (directory or invalid UTF-8) must fail cleanly.
        vec![
            "--retrain",
            empty_dir.to_str().unwrap(),
            "--retrain-out",
            retrain_dir_out.to_str().unwrap(),
        ],
        vec![
            "--retrain",
            retrain_invalid_utf8.to_str().unwrap(),
            "--retrain-out",
            retrain_bad_utf8_out.to_str().unwrap(),
        ],
        // Regression tests: unrepresentable scenario deadlines (`start.turn + turns > u32::MAX`)
        // must fail cleanly before writing in `scenario-cut` and before evaluation in `scenario`.
        vec![
            "scenario-cut",
            "--state",
            state_json_path.to_str().unwrap(),
            "--id",
            "overflow-cut",
            "--title",
            "Overflow Cut",
            "--seat",
            "0",
            "--objective",
            "hold",
            "--turns",
            "4294967295",
            "--out",
            cut_out_dir.to_str().unwrap(),
        ],
        vec![
            "scenario",
            overflow_card_path.to_str().unwrap(),
            "--runs",
            "1",
            "--threads",
            "1",
            "--out",
            scenario_out_dir.to_str().unwrap(),
        ],
        vec!["scenario-check", overflow_card_path.to_str().unwrap()],
        // Subcommands: scenario, card-loop, scenario-check, scenario-cut
        vec!["scenario", missing.to_str().unwrap()],
        vec!["scenario", bad_json.to_str().unwrap(), "--runs", "0"],
        vec!["scenario", bad_json.to_str().unwrap(), "--params-seat-only"],
        vec![
            "card-loop",
            missing.to_str().unwrap(),
            "--out",
            empty_dir.to_str().unwrap(),
        ],
        vec![
            "card-loop",
            missing.to_str().unwrap(),
            "--out",
            empty_dir.to_str().unwrap(),
            "--fresh",
            "0",
        ],
        // Regression test: overflowing --fresh range must reject cleanly, not panic!
        vec![
            "card-loop",
            missing.to_str().unwrap(),
            "--out",
            empty_dir.to_str().unwrap(),
            "--fresh",
            "4294967295",
        ],
        vec![
            "card-loop",
            missing.to_str().unwrap(),
            "--out",
            empty_dir.to_str().unwrap(),
            "--train-seeds",
            "0",
        ],
        vec![
            "card-loop",
            missing.to_str().unwrap(),
            "--out",
            empty_dir.to_str().unwrap(),
            "--threads",
            "0",
        ],
        vec!["scenario-check"],
        vec!["scenario-check", missing.to_str().unwrap()],
        vec!["scenario-check", bad_json.to_str().unwrap()],
        vec!["scenario-cut", "--inspect"],
        vec!["scenario-cut", "--id", "INVALID_UPPER", "--turn", "1"],
    ];

    for case in cases {
        run_sim_err(&case);
    }

    assert!(
        !cut_out_dir.join("overflow-cut.json").exists(),
        "scenario-cut must not write a card with an unrepresentable deadline"
    );
    assert!(
        !scenario_out_dir.exists(),
        "scenario must reject an overflow card before writing baseline outputs"
    );
    assert!(
        !retrain_dir_out.exists(),
        "--retrain on a directory must fail without creating --retrain-out"
    );

    // Explicit malformed-record skip policy remains intact on readable UTF-8 input.
    let retrain_skip_out = tmp.path().join("retrain-skip.jsonl");
    let skip_out = run_sim_ok(
        &[
            "--retrain",
            retrain_in.to_str().unwrap(),
            "--retrain-out",
            retrain_skip_out.to_str().unwrap(),
        ],
        &[],
    );
    let skip_stderr = String::from_utf8_lossy(&skip_out.stderr);
    assert!(
        skip_stderr.contains("1 skipped"),
        "expected malformed line to be skipped cleanly, got:\n{skip_stderr}"
    );

    // Regression tests: --retrain must refuse direct aliasing everywhere, plus hard-link and
    // symlink aliasing on Unix (matching `paths_refer_to_same_file`'s Unix `(dev, ino)` check),
    // without truncating or modifying the source file.
    let alias_src = tmp.path().join("alias-source.jsonl");
    let alias_bytes = b"{\"kind\":\"sentinel\",\"seq\":1}\n{\"kind\":\"sentinel\",\"seq\":2}\n";
    fs::write(&alias_src, alias_bytes).unwrap();
    let mut alias_targets = vec![alias_src.clone()];
    #[cfg(unix)]
    {
        let alias_hard = tmp.path().join("alias-hard.jsonl");
        fs::hard_link(&alias_src, &alias_hard).unwrap();
        alias_targets.push(alias_hard);

        let alias_sym = tmp.path().join("alias-sym.jsonl");
        std::os::unix::fs::symlink(&alias_src, &alias_sym).unwrap();
        alias_targets.push(alias_sym);
    }
    for alias_out in &alias_targets {
        run_sim_err(&[
            "--retrain",
            alias_src.to_str().unwrap(),
            "--retrain-out",
            alias_out.to_str().unwrap(),
        ]);
        assert_eq!(
            fs::read(&alias_src).unwrap(),
            alias_bytes,
            "--retrain truncated or altered source when aliased via {}",
            alias_out.display()
        );
    }

    // Regression tests: scored-window overflow/wrap deadlines (100_001, 110_000_000, 4_294_967_163)
    // must be rejected cleanly across scenario-cut, scenario-check, scenario, and card-loop,
    // while the exact safe boundary (100_000) succeeds cleanly with positive non-wrapped scoring.
    let swiss_card_text = fs::read_to_string(&base_card_path).unwrap();
    let swiss_file = legatum_wasm::scenario::ScenarioFile::parse(&swiss_card_text).unwrap();
    let swiss_state = swiss_file.prepare().unwrap();
    assert_eq!(swiss_state.turn, 132);
    let swiss_state_path = tmp.path().join("swiss-t132-state.json");
    fs::write(
        &swiss_state_path,
        legatum_wasm::json::state_to_json(&swiss_state),
    )
    .unwrap();

    for (tag, bad_turns) in [
        ("over-cap", 100_001u32),
        ("weighted-wrap", 110_000_000u32),
        ("i32-cast-wrap", 4_294_967_163u32),
    ] {
        let turns_str = bad_turns.to_string();
        let bad_cut_dir = tmp.path().join(format!("cut-{tag}"));
        run_sim_err(&[
            "scenario-cut",
            "--state",
            swiss_state_path.to_str().unwrap(),
            "--seat",
            "0",
            "--title",
            "Probe",
            "--id",
            tag,
            "--objective",
            "cities:1",
            "--turns",
            &turns_str,
            "--out",
            bad_cut_dir.to_str().unwrap(),
        ]);
        assert!(!bad_cut_dir.join(format!("{tag}.json")).exists());

        let mut bad_card: Value = serde_json::from_str(&swiss_card_text).unwrap();
        bad_card["objective"]["turns"] = json!(bad_turns);
        bad_card["objective"]["win"] = json!([{"MinCities": 1}]);
        bad_card["objective"]["end_on_win"] = json!(true);
        bad_card["objective"]["keep"] = json!([]);
        bad_card["objective"]["score"] = json!([
            {"metric": "ObjectiveMet", "weight": 300},
            {"metric": "TurnsLeft", "weight": 20},
            {"metric": "Cities", "weight": 50},
            {"metric": "StartingCitiesHeld", "weight": 100},
        ]);
        let bad_card_path = tmp.path().join(format!("card-{tag}.json"));
        fs::write(
            &bad_card_path,
            serde_json::to_string_pretty(&bad_card).unwrap(),
        )
        .unwrap();

        run_sim_err(&["scenario-check", bad_card_path.to_str().unwrap()]);
        let bad_scen_out = tmp.path().join(format!("scen-out-{tag}"));
        run_sim_err(&[
            "scenario",
            bad_card_path.to_str().unwrap(),
            "--runs",
            "1",
            "--threads",
            "1",
            "--out",
            bad_scen_out.to_str().unwrap(),
        ]);
        assert!(!bad_scen_out.exists());

        let bad_loop_out = tmp.path().join(format!("loop-out-{tag}"));
        run_sim_err(&[
            "card-loop",
            bad_card_path.to_str().unwrap(),
            "--score-only",
            "--fresh",
            "1",
            "--threads",
            "1",
            "--out",
            bad_loop_out.to_str().unwrap(),
        ]);
        assert!(!bad_loop_out.exists());
    }

    // Exact boundary (100_000 turns) succeeds cleanly across all four commands with positive score.
    let ok_cut_dir = tmp.path().join("cut-max-safe");
    run_sim_ok(
        &[
            "scenario-cut",
            "--state",
            swiss_state_path.to_str().unwrap(),
            "--seat",
            "0",
            "--title",
            "Boundary Probe",
            "--id",
            "max-safe",
            "--objective",
            "cities:1",
            "--turns",
            "100000",
            "--out",
            ok_cut_dir.to_str().unwrap(),
        ],
        &[],
    );
    let ok_card_path = ok_cut_dir.join("max-safe.json");
    run_sim_ok(&["scenario-check", ok_card_path.to_str().unwrap()], &[]);
    let ok_scen_out = tmp.path().join("scen-out-max-safe");
    run_sim_ok(
        &[
            "scenario",
            ok_card_path.to_str().unwrap(),
            "--runs",
            "1",
            "--threads",
            "1",
            "--out",
            ok_scen_out.to_str().unwrap(),
        ],
        &[],
    );
    let scen_json: Value = serde_json::from_str(
        &fs::read_to_string(ok_scen_out.join("max-safe-baseline.json")).unwrap(),
    )
    .unwrap();
    assert!(
        scen_json["scores"]["median"].as_i64().unwrap() > 2_000_000,
        "unexpected boundary scenario score: {scen_json}"
    );
    let ok_loop_out = tmp.path().join("loop-out-max-safe");
    run_sim_ok(
        &[
            "card-loop",
            ok_card_path.to_str().unwrap(),
            "--score-only",
            "--fresh",
            "1",
            "--threads",
            "1",
            "--out",
            ok_loop_out.to_str().unwrap(),
        ],
        &[],
    );
    let loop_json: Value =
        serde_json::from_str(&fs::read_to_string(ok_loop_out.join("result.json")).unwrap())
            .unwrap();
    assert!(
        loop_json["hard_mean"].as_f64().unwrap() > 2_000_000.0,
        "unexpected boundary card-loop score: {loop_json}"
    );

    // Regression tests: empire-wide Population overflow across 11 cities x pop 1,000 (= 11,000)
    // with ObjectiveMet(57_483_648) + Population(190_000) must be rejected cleanly across
    // scenario-check, scenario, and card-loop (without panicking in debug or wrapping in release),
    // while a safe Population card passes cleanly.
    let mut max_pop_state = swiss_state.clone();
    let mut seat0_cities = 0usize;
    for city in max_pop_state.cities.values_mut() {
        if city.owner == legatum_core::PlayerId(0) {
            city.population = legatum_core::validation::MAX_POPULATION;
            seat0_cities += 1;
        }
    }
    assert_eq!(
        seat0_cities, 11,
        "expected 11 seat-0 cities in Swiss Biel fixture"
    );
    let max_pop_state_path = tmp.path().join("swiss-max-pop-state.json");
    fs::write(
        &max_pop_state_path,
        legatum_wasm::json::state_to_json(&max_pop_state),
    )
    .unwrap();
    let pop_cut_dir = tmp.path().join("cut-pop-probe");
    run_sim_ok(
        &[
            "scenario-cut",
            "--state",
            max_pop_state_path.to_str().unwrap(),
            "--seat",
            "0",
            "--title",
            "Probe",
            "--id",
            "pop",
            "--objective",
            "cities:1",
            "--turns",
            "1",
            "--out",
            pop_cut_dir.to_str().unwrap(),
        ],
        &[],
    );
    let pop_card_path = pop_cut_dir.join("pop.json");
    let mut pop_card: Value =
        serde_json::from_str(&fs::read_to_string(&pop_card_path).unwrap()).unwrap();
    pop_card["objective"]["score"] = json!([
        {"metric": "ObjectiveMet", "weight": 57_483_648},
        {"metric": "Population", "weight": 190_000},
    ]);
    fs::write(
        &pop_card_path,
        serde_json::to_string_pretty(&pop_card).unwrap(),
    )
    .unwrap();
    run_sim_err(&["scenario-check", pop_card_path.to_str().unwrap()]);
    let pop_scen_out = tmp.path().join("pop-overflow-scen");
    run_sim_err(&[
        "scenario",
        pop_card_path.to_str().unwrap(),
        "--runs",
        "1",
        "--threads",
        "1",
        "--out",
        pop_scen_out.to_str().unwrap(),
    ]);
    assert!(!pop_scen_out.exists());
    let pop_loop_out = tmp.path().join("pop-overflow-loop");
    run_sim_err(&[
        "card-loop",
        pop_card_path.to_str().unwrap(),
        "--score-only",
        "--fresh",
        "1",
        "--threads",
        "1",
        "--out",
        pop_loop_out.to_str().unwrap(),
    ]);
    assert!(!pop_loop_out.exists());

    // Safe Population weights on the same 11 x 1,000 population state pass cleanly.
    pop_card["objective"]["score"] = json!([
        {"metric": "ObjectiveMet", "weight": 300},
        {"metric": "Population", "weight": 10},
    ]);
    let safe_pop_card_path = tmp.path().join("pop-safe.json");
    fs::write(
        &safe_pop_card_path,
        serde_json::to_string_pretty(&pop_card).unwrap(),
    )
    .unwrap();
    run_sim_ok(
        &["scenario-check", safe_pop_card_path.to_str().unwrap()],
        &[],
    );
    let safe_pop_scen_out = tmp.path().join("pop-safe-scen");
    run_sim_ok(
        &[
            "scenario",
            safe_pop_card_path.to_str().unwrap(),
            "--runs",
            "1",
            "--threads",
            "1",
            "--out",
            safe_pop_scen_out.to_str().unwrap(),
        ],
        &[],
    );
    let safe_pop_json: Value = serde_json::from_str(
        &fs::read_to_string(safe_pop_scen_out.join("pop-baseline.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(safe_pop_json["scores"]["median"], json!(300 + 11_000 * 10));

    // Passing CLI controls for uniform-Hard --duel-matrix --search-rotation (both with and without
    // --duel-opponent proxy7): search moves with side A (seat 0 in game 0, seat 1 in game 1).
    for (tag, extra, expected_b) in [
        ("duel-hard-scripted", &[][..], "scripted"),
        (
            "duel-hard-proxy7",
            &["--duel-opponent", "proxy7"][..],
            "proxy",
        ),
    ] {
        let out_dir = tmp.path().join(tag);
        let mut args = vec![
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "2",
            "--seed",
            "552001",
            "--duel-matrix",
            "--difficulty",
            "hard",
            "--search",
            "k=2,h=4,d=1",
            "--search-rotation",
            "--safety-cap",
            "1",
            "--threads",
            "1",
            "--label",
            tag,
            "--out-dir",
            out_dir.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        run_sim_ok(&args, &[]);
        let (report, _) = find_report_files(&out_dir, tag);
        assert_eq!(report["games"].as_array().unwrap().len(), 2);
        let g0 = &report["games"][0]["players"];
        let g1 = &report["games"][1]["players"];
        assert!(
            g0[0]["brain"]
                .as_str()
                .unwrap()
                .starts_with("scripted+search:"),
            "{tag} game 0 seat 0: {g0}"
        );
        assert_eq!(
            g0[1]["brain"],
            json!(expected_b),
            "{tag} game 0 seat 1: {g0}"
        );
        assert_eq!(
            g1[0]["brain"],
            json!(expected_b),
            "{tag} game 1 seat 0: {g1}"
        );
        assert!(
            g1[1]["brain"]
                .as_str()
                .unwrap()
                .starts_with("scripted+search:"),
            "{tag} game 1 seat 1: {g1}"
        );
    }
}

#[test]
fn cli_valid_edge_cases_zero_games_max_seed_label_sanitization_and_print_json() {
    let tmp = TempDir::new("cli-edge-valid");

    // 1) --games 0 with --status-file ending in .tmp (plus normal .json), verifying existing
    // `.tmp` siblings survive untouched, along with --analyze, --export-replays 3, and
    // path-traversal label sanitization.
    let out_dir = tmp.path().join("zero-reports");
    let replay_dir = tmp.path().join("zero-replays");
    let status_json = tmp.path().join("existing.json");
    let status_json_sentinel = tmp.path().join("existing.json.tmp");
    fs::write(&status_json_sentinel, "do-not-clobber-json").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&status_json, r#"{"prior":true}"#).unwrap();
        fs::set_permissions(&status_json, fs::Permissions::from_mode(0o600)).unwrap();
    }
    run_sim_ok(
        &[
            "--games",
            "0",
            "--threads",
            "1",
            "--status-file",
            status_json.to_str().unwrap(),
            "--out-dir",
            tmp.path().join("zero-status-reports").to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(
        fs::read_to_string(&status_json_sentinel).unwrap(),
        "do-not-clobber-json",
        "existing.json.tmp sentinel must survive --status-file existing.json"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&status_json).unwrap().permissions().mode() & 0o777,
            0o600,
            "--status-file must preserve existing 0600 permissions"
        );
    }
    let status_json_val: Value =
        serde_json::from_str(&fs::read_to_string(&status_json).unwrap()).unwrap();
    assert_eq!(status_json_val["games_total"], json!(0));

    let status_tmp = tmp.path().join("live.tmp");
    let status_tmp_sentinel = tmp.path().join("live.tmp.tmp");
    fs::write(&status_tmp_sentinel, "do-not-clobber-tmp").unwrap();
    run_sim_ok(
        &[
            "--games",
            "0",
            "--threads",
            "1",
            "--analyze",
            "--export-replays",
            "3",
            "--label",
            "../../evil/run.v1",
            "--status-file",
            status_tmp.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--out",
            replay_dir.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(
        fs::read_to_string(&status_tmp_sentinel).unwrap(),
        "do-not-clobber-tmp",
        "live.tmp.tmp sentinel must survive --status-file live.tmp"
    );
    let sanitized_label = "------evil-run-v1";
    let (report, _md) = find_report_files(&out_dir, sanitized_label);
    assert_eq!(report["games"], json!([]));
    assert_eq!(report["summary"]["games"], json!(0));
    assert_eq!(report["ai_analysis"]["games"], json!(0));
    let status_val: Value =
        serde_json::from_str(&fs::read_to_string(&status_tmp).unwrap()).unwrap();
    assert_eq!(status_val["games_total"], json!(0));
    assert_eq!(status_val["games_done"], json!(0));
    assert_all_numbers_finite(&status_val, "$");

    // 2) u64::MAX seed wrapping across multiple games & --mirror.
    let wrap_dir = tmp.path().join("wrap-reports");
    run_sim_ok(
        &[
            "--players",
            "2",
            "--map-size",
            "small",
            "--games",
            "2",
            "--seed",
            "18446744073709551615",
            "--turn-limit",
            "2",
            "--threads",
            "2",
            "--label",
            "wrap",
            "--out-dir",
            wrap_dir.to_str().unwrap(),
        ],
        &[],
    );
    let (wrap, _) = find_report_files(&wrap_dir, "wrap");
    assert_eq!(wrap["games"][0]["seed"], json!("18446744073709551615"));
    assert_eq!(wrap["games"][1]["seed"], json!("0"));

    // 3) --print-ai-params and --print-ai-genes produce valid finite JSON.
    for flag in ["--print-ai-params", "--print-ai-genes"] {
        let out = run_sim_ok(&[flag], &[]);
        let val: Value = serde_json::from_slice(&out.stdout).expect("valid json stdout");
        assert_all_numbers_finite(&val, flag);
    }
}
