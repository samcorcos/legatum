//! Every AI measurement position parses, matches its state hash, passes rule and objective
//! validation, and plays deterministically from the same seed.

use legatum_core::scenario::Outcome;
use legatum_wasm::scenario::{ActiveScenario, ScenarioFile};
use legatum_wasm::session::{BrainKind, Session};
use std::path::PathBuf;

fn scenarios() -> Vec<(PathBuf, ScenarioFile)> {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios"));
    let mut files: Vec<_> = [dir.clone(), dir.join("lab"), dir.join("war")]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).expect("scenarios directory"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    assert!(
        files.len() >= 11,
        "the root positions and war suite are present"
    );
    files
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            let file = ScenarioFile::parse_fixture(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            (p, file)
        })
        .collect()
}

/// Play `turns` turns with every empire on the scripted AI; return the final hash and status.
fn play(file: &ScenarioFile, turns: u32) -> (u64, Outcome) {
    let start = file.prepare().unwrap();
    let active = ActiveScenario::new(file.clone(), start.clone());
    let mut session = Session::from_state(start, |_| BrainKind::Scripted);
    session.history = None;
    for _ in 0..turns {
        let orders = session.ai_orders();
        session.step(&orders);
    }
    (session.state.hash(), active.status(&session.state).outcome)
}

#[test]
fn every_scenario_is_legal_and_names_its_seat() {
    for (path, file) in scenarios() {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        assert_eq!(
            file.id,
            name,
            "{}: id must match the file name",
            path.display()
        );
        let rehashed = legatum_wasm::scenario::decode_state_unchecked(&file.state).unwrap();
        assert_eq!(rehashed.hash().to_string(), file.state.hash, "{name}");
        let state = file.prepare().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(state.players.iter().all(|p| !p.is_human), "{name}");
        assert_eq!(state.player(file.seat).faction, file.faction, "{name}");
        assert!(state.player(file.seat).alive, "{name}");
        let status = ActiveScenario::new(file.clone(), state.clone()).status(&state);
        assert_eq!(
            status.outcome,
            Outcome::Playing,
            "{name}: {}",
            status.reason
        );
        assert_eq!(status.turns_left, file.objective.turns, "{name}");
        assert!(!file.objective.summary.contains("TODO"), "{name}");
        assert!(!file.briefing.contains("TODO"), "{name}");
        assert!(!file.predictions.good_play.contains("TODO"), "{name}");
    }
}

#[test]
fn scenario_play_is_deterministic() {
    for (_, file) in scenarios() {
        assert_eq!(play(&file, 3), play(&file, 3), "{}", file.id);
    }
}

#[test]
fn live_normal_air_theater_determinism_across_sync_partial_worker_and_save_reload() {
    let path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scenarios/war/war-german-air-early.json"
    ));
    let text = std::fs::read_to_string(&path).expect("war-german-air-early.json");
    let file = ScenarioFile::parse_fixture(&text).expect("parse war-german-air-early.json");
    let mut start = file.prepare().expect("prepare war-german-air-early");
    for p in &mut start.setup.players {
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.search = false;
    }
    assert!(
        !start.aircraft.is_empty(),
        "air-theater determinism fixture must have active aircraft"
    );

    let mut base = Session::from_state(start, |_| BrainKind::Scripted);
    base.history = None;
    let initial_save = base.save_json();

    let mut sync = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
    let mut partial = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
    let mut worker = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
    let mut mid_save = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();

    for p in &sync.state.players {
        assert_eq!(
            sync.brain(p.id).unwrap().plan_profile().unwrap().search,
            Some(legatum_ai::search::SearchConfig::live_normal())
        );
    }

    for turn in 0..3 {
        let sync_orders = sync.ai_orders();

        assert!(partial.plan_ahead() > 0);
        let partial_orders = partial.take_ai_orders();

        let source = worker.plan_source();
        let planner = std::thread::spawn(move || Session::planned_from(source))
            .join()
            .unwrap();
        assert!(
            worker.adopt_planned(planner),
            "air worker adopt turn {turn}"
        );
        let worker_orders = worker.take_ai_orders();

        assert!(mid_save.plan_ahead() > 0);
        let mut reloaded =
            Session::from_save_json(&mid_save.save_json(), |_| BrainKind::Scripted).unwrap();
        reloaded.plan_all_seats();
        assert!(
            mid_save.adopt_planned(reloaded),
            "air mid-save adopt turn {turn}"
        );
        let mid_save_orders = mid_save.take_ai_orders();

        assert_eq!(
            partial_orders, sync_orders,
            "air partial orders turn {turn}"
        );
        assert_eq!(worker_orders, sync_orders, "air worker orders turn {turn}");
        assert_eq!(
            mid_save_orders, sync_orders,
            "air mid-save orders turn {turn}"
        );

        sync.step(&sync_orders);
        partial.step(&partial_orders);
        worker.step(&worker_orders);
        mid_save.step(&mid_save_orders);

        let want = sync.state_hash();
        assert_eq!(partial.state_hash(), want, "air partial hash turn {turn}");
        assert_eq!(worker.state_hash(), want, "air worker hash turn {turn}");
        assert_eq!(mid_save.state_hash(), want, "air mid-save hash turn {turn}");
    }

    let jt_events: usize = sync
        .state
        .players
        .iter()
        .filter_map(|p| sync.brain(p.id))
        .map(|b| {
            b.search_events()
                .iter()
                .filter(|e| e.trigger == "joint_tactics" && e.horizon == 4)
                .count()
        })
        .sum();
    assert!(
        jt_events > 0,
        "air-theater Live Normal determinism test must exercise active jtd=3+jta theaters"
    );
}

#[test]
fn imported_positions_cannot_claim_current_rules() {
    let text = include_str!("../../../scenarios/opening-race.json");
    assert!(ScenarioFile::parse(text).unwrap().stored_state().is_err());
    assert!(legatum_wasm::scenario::check_file(text).is_err());
    assert!(
        ScenarioFile::parse_fixture(text)
            .unwrap()
            .stored_state()
            .is_ok()
    );
}
