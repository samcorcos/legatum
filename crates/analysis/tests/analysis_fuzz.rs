//! Adversarial fuzzing & edge-case stress suite for `crates/analysis`.
//! Covers degenerate/empty/eliminated/huge-stat recordings, division-by-zero / NaN / integer
//! overflow checks across all metrics, narratives, aggregates, and report writers.

use legatum_analysis::{
    Aggregate, Behavior, Config, Report, analyze_recording, analyze_tape, scenario, write_report,
};
use legatum_core::{
    Faction, GameSetup, Hex, PlayerId, Terrain, UnitKind,
    game::{blank_game, spawn_unit},
    resolve_turn,
    rules::cities::found_city,
    state::Map,
};
use legatum_wasm::{
    history::Recording,
    session::{BrainKind, OrderMap, Session},
    tape::Tape,
};

fn small_setup(seed: u64, all_human: bool) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(2);
    setup.width = 20;
    setup.height = 14;
    for p in &mut setup.players {
        p.is_human = all_human;
    }
    setup
}

#[test]
fn degenerate_empty_single_turn_all_human_and_eliminated_recordings_are_safe() {
    // 1. Zero-turn recording (initial state only, no turns resolved).
    let state = legatum_core::new_game(&small_setup(7001, false));
    let zero_turn = Recording::new(&state);
    let report = analyze_recording(&zero_turn, Config::default()).unwrap();
    assert!(report.turns.is_empty());
    assert!(report.incidents.is_empty());
    assert!(report.rates.iter().all(|r| r.incident_percent.is_none()));
    assert!(!report.narrative(64_000).contains("NaN"));

    // 2. All-human game (0 AI seats -> 0 opportunities, no div-by-zero or NaN).
    let mut human_session = Session::new(&small_setup(7002, true), |_| BrainKind::Scripted);
    human_session.step(&OrderMap::new());
    let human_rec = human_session.history.as_ref().unwrap();
    let human_report = analyze_recording(human_rec, Config::default()).unwrap();
    assert_eq!(human_report.turns.len(), 1);
    assert!(human_report.incidents.is_empty());
    assert!(human_report.rates.is_empty());
    let mut agg = Aggregate::default();
    agg.add(&human_report);
    assert!(!agg.markdown().contains("NaN"));

    // 3. All AI players eliminated on turn 1.
    let setup = small_setup(7003, false);
    let mut elim_state = blank_game(
        &setup,
        Map::new(setup.width, setup.height, Terrain::Grassland),
    );
    for p in &mut elim_state.players {
        p.alive = false;
    }
    let mut elim_rec = Recording::new(&elim_state);
    let orders = OrderMap::new();
    let next = resolve_turn(&elim_state, &orders).0;
    elim_rec.observe(1, &orders, &next);
    let elim_report = analyze_recording(&elim_rec, Config::default()).unwrap();
    assert_eq!(elim_report.turns.len(), 1);
    assert!(elim_report.incidents.is_empty());
    assert!(
        elim_report
            .rates
            .iter()
            .all(|r| r.incident_percent.is_none_or(|v| v.is_finite()))
    );

    // 4. Config settler_turns == 0 is rejected cleanly.
    assert!(analyze_recording(&zero_turn, Config { settler_turns: 0 }).is_err());
}

#[test]
fn invalid_and_ungeneratable_setups_return_err_instead_of_panicking() {
    let valid = scenario::ranger_repro();

    // Invalid Tape setup with width=0 passed to analyze_tape must return Err, never panic.
    let mut bad_tape = Tape {
        version: valid.tape.version,
        setup: small_setup(7004, false),
        initial_hash: 0,
        turns: vec![],
    };
    bad_tape.setup.width = 0;
    bad_tape.setup.height = 0;
    assert!(analyze_tape(&bad_tape, "bad-zero", Config::default()).is_err());

    bad_tape.setup.width = 8;
    bad_tape.setup.height = 8;
    bad_tape.setup.players = GameSetup::all_ai(7004).players; // 8 players cannot fit on 8x8
    assert!(analyze_tape(&bad_tape, "bad-crowded", Config::default()).is_err());

    // Recording with width=1, height=1, initial_state=None must return Err in analyze_recording.
    let mut bad_rec = Recording::new(&legatum_core::new_game(&small_setup(7005, false)));
    bad_rec.metadata.map.width = 1;
    bad_rec.metadata.map.height = 1;
    bad_rec.tape.setup.width = 1;
    bad_rec.tape.setup.height = 1;
    assert!(analyze_recording(&bad_rec, Config::default()).is_err());
}

#[test]
fn high_stats_aggregate_overflow_and_narrative_edge_cases() {
    // 1. Multi-city high populations round-trip cleanly through analyze_recording.
    // (Direct `i32::MAX - 10` saturating overflow is covered in `detector::tests`.)
    let mut setup = small_setup(7006, false);
    setup.players[0].faction = Faction::Switzerland;
    let mut state = blank_game(
        &setup,
        Map::new(setup.width, setup.height, Terrain::Grassland),
    );
    for (owner, col, row) in [
        (PlayerId(0), 3, 3),
        (PlayerId(0), 12, 3),
        (PlayerId(1), 16, 10),
    ] {
        let settler = spawn_unit(
            &mut state,
            owner,
            UnitKind::Settler,
            Hex::from_offset(col, row),
        );
        let cid = found_city(&mut state, settler, &mut vec![]).unwrap();
        if owner == PlayerId(0) {
            state.cities.get_mut(&cid).unwrap().population = 900;
        }
    }
    legatum_core::visibility::update_explored(&mut state);
    let mut rec = Recording::new(&state);
    let orders = OrderMap::new();
    let next = resolve_turn(&state, &orders).0;
    rec.observe(1, &orders, &next);
    let report = analyze_recording(&rec, Config::default()).unwrap();
    assert!(report.turns[0].players[0].population > 1700);

    // 2. Aggregate::add with u64::MAX counts must saturate without overflow or NaN/Inf.
    let mut base_report = analyze_recording(&scenario::ranger_repro(), Config::default()).unwrap();
    for rate in &mut base_report.rates {
        rate.counts.opportunities = u64::MAX - 5;
        rate.counts.incidents = u64::MAX - 10;
    }
    let mut agg = Aggregate::default();
    agg.add(&base_report);
    agg.add(&base_report);
    for r in &agg.rates {
        assert_eq!(r.counts.opportunities, u64::MAX);
        assert_eq!(r.counts.incidents, u64::MAX);
        let pct = r.incident_percent.expect("finite percent");
        assert!(pct.is_finite() && (0.0..=100.0).contains(&pct), "{pct}");
    }
    let md = agg.markdown();
    assert!(!md.contains("NaN") && !md.contains("inf"));

    // 3. Report::narrative must not panic on dangling incident IDs or extreme budgets.
    let mut mutated: Report = base_report;
    if let Some(turn) = mutated.turns.first_mut() {
        turn.incidents.insert(0, "I999999".into());
    }
    for budget in [0, 1, 10, 500, usize::MAX] {
        let text = mutated.narrative(budget);
        assert!(!text.is_empty());
    }

    // 4. write_report rejects path traversal / empty / malformed game IDs cleanly.
    let temp = tempfile::tempdir().unwrap();
    for bad_id in ["", "../escape", "a/b", "a\\b", "bad id", "a.b"] {
        mutated.game_id = bad_id.into();
        assert!(
            write_report(&mutated, temp.path()).is_err(),
            "accepted bad game_id {bad_id:?}"
        );
    }
}

#[test]
fn analyze_tape_replays_valid_tape_and_rejects_divergent_hashes() {
    let mut session = Session::new(&small_setup(7007, false), |_| BrainKind::Scripted);
    for _ in 0..2 {
        let orders = session.ai_orders();
        session.step(&orders);
    }
    let valid_tape = session.history.unwrap().tape;
    let report = analyze_tape(&valid_tape, "valid-tape", Config::default()).unwrap();
    assert_eq!(report.turns.len(), 2);
    assert_eq!(Behavior::ALL.len(), 10);

    // Divergent initial hash fails cleanly.
    let mut bad_init = valid_tape.clone();
    bad_init.initial_hash ^= 1;
    let err = analyze_tape(&bad_init, "bad-init", Config::default()).unwrap_err();
    assert!(err.contains("divergent"), "unexpected error: {err}");

    // Divergent turn hash fails cleanly.
    let mut bad_turn = valid_tape;
    bad_turn.turns[0].hash = "0".into();
    let err = analyze_tape(&bad_turn, "bad-turn", Config::default()).unwrap_err();
    assert!(err.contains("divergent"), "unexpected error: {err}");
}
