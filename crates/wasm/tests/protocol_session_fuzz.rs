//! Adversarial fuzzing & protocol/session safety stress suite for `crates/wasm`
//! (excluding `client.rs`). Deterministic, seeded, and fast in both debug and release builds.

use flate2::{Compression, write::GzEncoder};
use legatum_ai::AiParams;
use legatum_core::rng::Rng;
use legatum_core::{
    Faction, GameSetup, Hex, Order, PlayerId, Terrain, UnitKind,
    game::{blank_game, spawn_unit},
    player_view,
    rules::cities::found_city,
    state::Map,
};
use legatum_wasm::{
    Game, PlannedTurn, advisor_orders, campaign_orders, city_automation_orders, explore_step,
    history::{Recording, StandInTurn, TurnFrameTime, TurnPlayTime, snapshot},
    host::net::{MAX_GUEST_MESSAGE, NetHost, PRE_JOIN_TIMEOUT_MS, SILENCE_TIMEOUT_MS},
    json as game_json, replay_tape_json, rusher,
    scenario::{self, EncodedMemory, EncodedState, ScenarioFile},
    session::{BrainKind, OrderMap, Session, make_brain, make_tuned_brain},
    standard_setup_json,
    tape::Tape,
    visible_events_json,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn small_setup(seed: u64) -> GameSetup {
    let mut setup = GameSetup::standard(seed, [Faction::India, Faction::Byzantium]);
    setup.players.truncate(4);
    setup.width = 24;
    setup.height = 18;
    setup
}

fn small_setup_json(seed: u64) -> String {
    game_json::setup_to_value(&small_setup(seed)).to_string()
}

fn gzip_base64(raw: &[u8]) -> String {
    use base64::Engine;
    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(raw).unwrap();
    let gz = enc.finish().unwrap();
    base64::engine::general_purpose::STANDARD.encode(gz)
}

fn deeply_nested_json(depth: usize) -> String {
    let mut s = String::with_capacity(depth * 2 + 2);
    for _ in 0..depth {
        s.push('[');
    }
    s.push('0');
    for _ in 0..depth {
        s.push(']');
    }
    s
}

fn deeply_nested_object(depth: usize) -> String {
    let mut s = String::with_capacity(depth * 6 + 2);
    for _ in 0..depth {
        s.push_str("{\"a\":");
    }
    s.push('0');
    for _ in 0..depth {
        s.push('}');
    }
    s
}

#[test]
fn hostile_json_inputs_never_panic_across_setup_save_tape_and_session_boundaries() {
    let valid_setup = small_setup_json(101);
    let game = Game::from_setup_json(&valid_setup).unwrap();
    let valid_save = game.save_json();
    let valid_tape = game.session_tape_for_test();
    let nested_arr = deeply_nested_json(256);
    let nested_obj = deeply_nested_object(256);
    let truncated_save = &valid_save[..valid_save.len() / 2];
    let truncated_setup = &valid_setup[..valid_setup.len() / 2];
    let truncated_tape = &valid_tape[..valid_tape.len() / 2];

    let corpus: Vec<&str> = vec![
        "",
        " ",
        "{",
        "}",
        "[]",
        "null",
        "true",
        "12345",
        "\"hello\"",
        "{\"save_version\": 168}",
        "{\"save_version\": 999999}",
        "{\"save_version\": -1}",
        "{\"save_version\": \"168\"}",
        "{\"version\": 6, \"setup\": null, \"initial_hash\": \"0\", \"turns\": []}",
        "{\"version\": 2}",
        "{\"version\": 0}",
        "{\"version\": 4294967295}",
        "{\"version\": -5}",
        "{\"seed\": \"not-a-number\", \"width\": 20, \"height\": 20, \"players\": []}",
        "{\"seed\": \"99999999999999999999999999999\", \"width\": 20, \"height\": 20, \"players\": []}",
        "{\"seed\": -1, \"width\": -10, \"height\": 100000, \"players\": []}",
        "\0\0\0",
        &nested_arr,
        &nested_obj,
        truncated_save,
        truncated_setup,
        truncated_tape,
    ];

    for (i, payload) in corpus.iter().enumerate() {
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = game_json::parse_setup(payload);
                let _ = game_json::parse_state(payload);
                let _ = game_json::parse_state_for_rehash(payload);
                let _ = game_json::upgrade_from_49(payload);
                let _ = Game::from_setup_json(payload);
                let _ = Game::from_save_json(payload);
                let _ = Session::from_save_json(payload, |_| BrainKind::Scripted);
                let _ = Tape::from_json(payload);
                let _ = replay_tape_json(payload);
                let _ = ScenarioFile::parse(payload);
                let _ = scenario::check_file(payload);
                let _ = game.validate_json(0, payload);
                let _ = game.player_raze_lost_aircraft_json(0, 0, payload);
                let _ = game.suggest_trade_gold_json(0, 2, payload, 0, payload, 0);
                let _ = Game::combat_projection(payload);
            }))
            .is_ok(),
            "corpus entry {i} panicked"
        );
    }

    // Oversized tape JSON must be rejected before allocating a JSON tree.
    let oversized_tape = " ".repeat(game_json::MAX_SAVE_BYTES + 1);
    assert!(
        Tape::from_json(&oversized_tape)
            .unwrap_err()
            .contains("64 MiB limit")
    );
    assert!(
        ScenarioFile::parse(&oversized_tape)
            .unwrap_err()
            .contains("64 MiB limit")
    );

    // Corrupted archive and AI memory fields inside an otherwise valid save JSON.
    let mut save_val: Value = serde_json::from_str(&valid_save).unwrap();
    for bad in [
        json!(null),
        json!(123),
        json!({}),
        json!({"metadata": null}),
        json!([]),
    ] {
        let mut s = save_val.clone();
        s["archive"] = bad;
        assert!(Session::from_save_json(&s.to_string(), |_| BrainKind::Scripted).is_err());
    }
    for bad in [
        json!(null),
        json!(123),
        json!([]),
        json!({"0": "not-a-memory"}),
        json!({"not-a-player": {}}),
    ] {
        let mut s2 = save_val.clone();
        s2["ai_opponent_memory"] = bad;
        assert!(Session::from_save_json(&s2.to_string(), |_| BrainKind::Scripted).is_err());
    }
    // Mismatched archive hash fails cleanly.
    save_val["archive"]["tape"]["initial_hash"] = json!("1");
    assert!(Session::from_save_json(&save_val.to_string(), |_| BrainKind::Scripted).is_err());

    // Hostile Game::end_turn_json, training_* non-finite floats, and suggest_trade_gold_json.
    let mut mut_game = Game::from_setup_json(&valid_setup).unwrap();
    assert!(mut_game.end_turn_json("not-json").is_err());
    assert!(mut_game.end_turn_json(r#"{"255":[]}"#).is_err());
    assert!(mut_game.end_turn_json(r#"{"2":[]}"#).is_err()); // seat 2 is AI
    assert!(mut_game.continue_after_victory_inner().is_err()); // game not finished
    assert!(mut_game.training_begin_json(f64::NAN).is_ok());
    assert!(mut_game.training_begin_json(f64::INFINITY).is_ok());
    assert!(mut_game.training_step_json(u32::MAX, f64::NAN).is_ok());
    assert!(mut_game.training_finish_json(f64::NEG_INFINITY).is_ok());
    assert!(
        mut_game
            .suggest_trade_gold_json(0, 2, "Trade", i32::MIN, "[]", i32::MIN)
            .is_ok()
    );
    assert!(
        mut_game
            .suggest_trade_gold_json(
                0,
                2,
                "Trade",
                i32::MAX,
                r#"[{"resource":"Iron","amount":0}]"#,
                i32::MAX
            )
            .is_ok()
    );
    assert!(
        mut_game
            .suggest_trade_gold_json(0, 2, "Trade", 0, "not-json", 0)
            .is_err()
    );
    assert!(Game::production_cost(&valid_save, 255, r#"{"kind":"Unit","unit":"Scout"}"#).is_err());
    assert!(Game::production_cost(&valid_save, 0, "not-item").is_err());
}

trait SessionTapeExt {
    fn session_tape_for_test(&self) -> String;
}
impl SessionTapeExt for Game {
    fn session_tape_for_test(&self) -> String {
        let save: Value = serde_json::from_str(&self.save_json()).unwrap();
        save["archive"]["tape"].to_string()
    }
}

#[test]
fn combat_projection_extreme_numeric_inputs_never_overflow_or_panic() {
    let extreme_queries = [
        json!({"op": "damage", "own": i32::MAX, "other": i32::MIN, "roll": i32::MAX}),
        json!({"op": "damage", "own": i32::MIN, "other": i32::MAX, "roll": i32::MIN}),
        json!({"op": "damage", "own": 100, "other": 0, "roll": i32::MAX}),
        json!({"op": "unitAttack", "faction": "Rome", "kind": "Spearman", "hp": i32::MIN, "level": 255}),
        json!({"op": "unitAttack", "faction": "Russia", "kind": "Spearman", "hp": i32::MAX, "level": 255}),
        json!({"op": "unitDefense", "faction": "Rome", "kind": "Spearman", "hp": i32::MIN, "level": 255, "terrain": "Hills", "fortify": i32::MAX}),
        json!({"op": "unitDefense", "faction": "Rome", "kind": "Spearman", "hp": i32::MAX, "level": 255, "terrain": "Grassland", "fortify": i32::MIN}),
        json!({"op": "unitRanged", "faction": "Egypt", "kind": "Archer", "hp": i32::MIN, "level": 255}),
        json!({"op": "cityCanFire", "walls": true, "hp": i32::MIN}),
        json!({"op": "cityTileDefender", "hp": i32::MIN, "garrisoned": true}),
        json!({"op": "wallDamagePercent", "tier": 255, "covered": 255, "air": false}),
        json!({"op": "cityDefense", "faction": "Byzantium", "population": i32::MAX, "tier": 255, "covered": 0, "hp": i32::MIN, "era": 255}),
        json!({"op": "cityDefense", "faction": "Byzantium", "population": i32::MIN, "tier": 1, "covered": 0, "hp": i32::MAX, "era": 200}),
        json!({"op": "exactOdds", "atk": i32::MAX, "def": i32::MIN, "atk_hp": i32::MIN, "def_hp": i32::MAX, "ranged": false, "city_percent": i32::MAX}),
        json!({"op": "classBonusStrength", "base": i32::MAX}),
        json!({"op": "classBonusStrength", "base": i32::MIN}),
        json!({"op": "outriderBlocks", "attacker": "Horseman", "defender": "Archer", "distance": i32::MIN}),
        json!({"op": "splitCounterattackLoss", "defender": i32::MAX, "attacker": i32::MIN, "attacker_hp": i32::MIN, "attackers": i32::MAX}),
        json!({"op": "splitCounterattackLoss", "defender": 100, "attacker": 10, "attacker_hp": 10, "attackers": 0}),
        json!({"op": "splitCounterattackLoss", "defender": 100, "attacker": 10, "attacker_hp": 10, "attackers": i32::MIN}),
    ];

    for query in &extreme_queries {
        let text = query.to_string();
        let outcome = catch_unwind(AssertUnwindSafe(|| Game::combat_projection(&text)))
            .expect("combat_projection must never panic");
        if let Err(err) = outcome {
            assert!(
                !err.starts_with("internal error:"),
                "combat_projection triggered an internal panic (would abort WASM!) on {text}: {err}"
            );
        }
    }

    // Complete valid base payload for `cityFireOutcome`: control succeeds, zero-percent wall
    // succeeds (core clamps divisor), and varying one field at a time hits each exact range check.
    let base_city_fire = json!({
        "op": "cityFireOutcome",
        "faction": "Rome",
        "kind": "Spearman",
        "forecast": {
            "attacker_strength": {"total": 30, "parts": []},
            "defender_strength": {"total": 20, "parts": []},
            "win_chance": 0,
            "loss_chance": 0,
            "expected_damage_to_attacker": 10,
            "expected_damage_to_defender": 20,
            "attacker_hp": 100,
            "defender_hp": 100,
            "ranged": false,
            "city_hp_percent": 100,
            "walls": {
                "tier": 1,
                "covered": 0,
                "percent": 50,
                "hp": 100,
                "max_hp": 100,
                "expected_damage": 10,
                "break_chance": 0
            },
            "city_strike": {
                "city": 1,
                "city_strength": {"total": 25, "parts": []},
                "attacker_defense": {"total": 20, "parts": []},
                "damage": 15
            }
        }
    });
    assert!(
        Game::combat_projection(&base_city_fire.to_string()).is_ok(),
        "valid base cityFireOutcome must succeed"
    );
    let mut zero_wall_pct = base_city_fire.clone();
    zero_wall_pct["forecast"]["walls"]["percent"] = json!(0);
    assert!(
        Game::combat_projection(&zero_wall_pct.to_string()).is_ok(),
        "well-formed zero-percent wall must succeed"
    );

    type CityFireMutator = fn(&mut Value);
    let city_fire_extremes: [(&str, CityFireMutator); 9] = [
        ("attacker_hp", |v| {
            v["forecast"]["attacker_hp"] = json!(i32::MIN);
        }),
        ("defender_hp", |v| {
            v["forecast"]["defender_hp"] = json!(i32::MAX);
        }),
        ("attacker_strength", |v| {
            v["forecast"]["attacker_strength"]["total"] = json!(i32::MAX);
        }),
        ("defender_strength", |v| {
            v["forecast"]["defender_strength"]["total"] = json!(i32::MIN);
        }),
        ("city_hp_percent", |v| {
            v["forecast"]["city_hp_percent"] = json!(i32::MAX);
        }),
        ("walls.hp", |v| {
            v["forecast"]["walls"]["hp"] = json!(i32::MAX);
        }),
        ("walls.percent", |v| {
            v["forecast"]["walls"]["percent"] = json!(i32::MAX);
        }),
        ("city_strength", |v| {
            v["forecast"]["city_strike"]["city_strength"]["total"] = json!(i32::MAX);
        }),
        ("attacker_defense", |v| {
            v["forecast"]["city_strike"]["attacker_defense"]["total"] = json!(i32::MIN);
        }),
    ];
    for (field, mutate) in city_fire_extremes {
        let mut q = base_city_fire.clone();
        mutate(&mut q);
        let err = Game::combat_projection(&q.to_string())
            .expect_err(&format!("cityFireOutcome accepted extreme {field}"));
        assert!(
            !err.starts_with("internal error:") && err.contains(&format!("{field} out of range")),
            "expected specific range error for {field}, got: {err}"
        );
    }

    // Valid combat projections continue to return Ok, including the app's `i32::MAX` sentinel
    // `def_hp` for uncapped `exactOdds` damage queries.
    let valid = json!({"op": "damage", "own": 30, "other": 20, "roll": 100}).to_string();
    assert!(Game::combat_projection(&valid).is_ok());
    let uncapped_odds = json!({
        "op": "exactOdds",
        "atk": 30,
        "def": 20,
        "atk_hp": 1,
        "def_hp": i32::MAX,
        "ranged": true,
        "city_percent": 100
    })
    .to_string();
    let uncapped: Value =
        serde_json::from_str(&Game::combat_projection(&uncapped_odds).unwrap()).unwrap();
    assert_eq!(uncapped["win"], 0);
    assert!(uncapped["expToDef"].as_i64().unwrap() > 0);
}

#[test]
fn hostile_player_view_json_rejected_cleanly_by_all_stateless_entrypoints() {
    let game = Game::from_setup_json(&small_setup_json(102)).unwrap();
    let valid_view_str = game.view_json(0).unwrap();
    let base: Value = serde_json::from_str(&valid_view_str).unwrap();

    let mut hostile_views: Vec<(&str, Value)> = Vec::new();
    // Width/height mismatch with tiles array (causes OOB slice panic if unvalidated).
    let mut empty_tiles = base.clone();
    empty_tiles["tiles"] = json!([]);
    hostile_views.push(("empty_tiles", empty_tiles));

    // Huge width/height (would OOM or overflow i32 in known_threats / site_blockers).
    let mut huge_dims = base.clone();
    huge_dims["width"] = json!(100_000);
    huge_dims["height"] = json!(100_000);
    hostile_views.push(("huge_dims", huge_dims));

    // Negative width/height.
    let mut neg_dims = base.clone();
    neg_dims["width"] = json!(-5);
    neg_dims["height"] = json!(5);
    hostile_views.push(("neg_dims", neg_dims));

    // Zero width/height.
    let mut zero_dims = base.clone();
    zero_dims["width"] = json!(0);
    zero_dims["height"] = json!(0);
    zero_dims["tiles"] = json!([]);
    hostile_views.push(("zero_dims", zero_dims));

    // Empty players list.
    let mut no_players = base.clone();
    no_players["players"] = json!([]);
    hostile_views.push(("no_players", no_players));

    // Unit with unknown owner (would panic in PlayerView::faction_of).
    let mut unknown_unit_owner = base.clone();
    if let Some(units) = unknown_unit_owner["units"].as_array_mut()
        && let Some(first) = units.first_mut()
    {
        first["owner"] = json!(99);
    }
    hostile_views.push(("unknown_unit_owner", unknown_unit_owner));

    let assert_clean_err = |res: Result<String, String>, label: &str, op: &str| {
        let err = res.expect_err(&format!("{op} accepted hostile view {label}"));
        assert!(
            !err.starts_with("internal error:"),
            "{op} panicked inside guard (would abort WASM!) on {label}: {err}"
        );
    };

    for (label, v) in hostile_views {
        let view_json = v.to_string();
        let res = catch_unwind(AssertUnwindSafe(|| {
            assert_clean_err(
                Game::settlement_sites(&view_json, 1, "[]"),
                label,
                "settlement_sites",
            );
            assert_clean_err(
                Game::settlement_sites_full(&view_json, 1, "[]"),
                label,
                "settlement_sites_full",
            );
            assert_clean_err(
                Game::settlement_site(&view_json, 1, 0, 0, "[]"),
                label,
                "settlement_site",
            );
            assert_clean_err(Game::site_blocker(&view_json, 0, 0), label, "site_blocker");
            assert_clean_err(Game::site_blockers(&view_json), label, "site_blockers");
            assert_clean_err(Game::known_threats(&view_json), label, "known_threats");
            assert_clean_err(
                Game::units_can_reach(&view_json, "[1]", 0, 0),
                label,
                "units_can_reach",
            );
            assert_clean_err(
                Game::city_fire_on_unit(&view_json, 1),
                label,
                "city_fire_on_unit",
            );
            assert_clean_err(explore_step(&view_json, 1), label, "explore_step");
            assert_clean_err(
                campaign_orders(&view_json, 1, "[1]"),
                label,
                "campaign_orders",
            );
            assert_clean_err(advisor_orders(&view_json), label, "advisor_orders");
            assert_clean_err(
                visible_events_json("[]", &view_json, &valid_view_str),
                label,
                "visible_events_json(before)",
            );
            assert_clean_err(
                visible_events_json("[]", &valid_view_str, &view_json),
                label,
                "visible_events_json(after)",
            );
            assert_clean_err(
                city_automation_orders(&view_json, "[]"),
                label,
                "city_automation_orders",
            );
        }));
        assert!(res.is_ok(), "stateless view entrypoint panicked on {label}");
    }

    // Extreme coordinates on a valid view must not panic either.
    for (q, r) in [
        (i32::MIN, i32::MIN),
        (i32::MAX, i32::MAX),
        (i32::MIN, i32::MAX),
        (i32::MAX, i32::MIN),
    ] {
        assert!(game.forecast_json(0, 1, q, r, "Melee").is_ok());
        assert!(game.forecast_json(0, 1, q, r, "Ranged").is_ok());
        assert!(
            game.assault_json_with_promotions(0, 1, q, r, "Melee", "[]", None, None)
                .is_ok()
        );
        assert!(
            game.combined_forecast_json_with_promotions(0, q, r, "[]", None, None, None)
                .is_ok()
        );
        assert!(game.player_site_blocker_json(0, q, r).is_ok());
        assert!(game.player_settlement_site_json(0, 1, q, r, "[]").is_ok());
        assert!(game.player_units_can_reach_json(0, "[1]", q, r).is_ok());
    }
}

#[test]
fn known_threats_and_units_can_reach_bound_hostile_unit_movement_and_range() {
    let mut setup = GameSetup::all_ai(106);
    setup.players.truncate(2);
    setup.width = 24;
    setup.height = 18;
    let mut state = blank_game(
        &setup,
        Map::new(setup.width, setup.height, Terrain::Grassland),
    );
    state.diplomacy = None;
    let my_pos = Hex::from_offset(5, 5);
    let enemy_pos = Hex::from_offset(6, 5);
    spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, my_pos);
    let enemy_id = spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, enemy_pos);
    legatum_core::visibility::update_explored(&mut state);

    let view = player_view(&state, PlayerId(0));
    let valid_view_val: Value = serde_json::to_value(&view).unwrap();
    let valid_view_json = valid_view_val.to_string();
    let enemy_idx = valid_view_val["units"]
        .as_array()
        .unwrap()
        .iter()
        .position(|u| u["id"] == json!(enemy_id.0))
        .expect("visible hostile military unit present in view");
    let enemy_ids_json = format!("[{}]", enemy_id.0);

    // Valid control passes both `known_threats` and `units_can_reach` and sees the threat.
    let threats: Vec<u32> =
        serde_json::from_str(&Game::known_threats(&valid_view_json).unwrap()).unwrap();
    assert!(
        threats.iter().any(|&t| t > 0),
        "valid hostile unit must produce non-zero threat"
    );
    let reach: Vec<u32> = serde_json::from_str(
        &Game::units_can_reach(&valid_view_json, &enemy_ids_json, my_pos.q, my_pos.r).unwrap(),
    )
    .unwrap();
    assert_eq!(reach, vec![enemy_id.0]);

    // Values up to core save-validation's 1,000 bound (e.g., synthetic scenario values 101 / 1,000)
    // must be accepted cleanly without overflowing reach math.
    for (field, val) in [
        ("moves_left", 101),
        ("fortify", 101),
        ("max_moves", 101),
        ("moves_left", 1_000),
        ("fortify", 1_000),
        ("max_moves", 1_000),
    ] {
        let mut compat = valid_view_val.clone();
        compat["units"][enemy_idx][field] = json!(val);
        let compat_json = compat.to_string();
        assert!(
            Game::known_threats(&compat_json).is_ok(),
            "known_threats must accept {field}={val} matching core validation"
        );
        assert!(
            Game::units_can_reach(&compat_json, &enemy_ids_json, my_pos.q, my_pos.r).is_ok(),
            "units_can_reach must accept {field}={val} matching core validation"
        );
    }

    // Extreme movement/range fields must return clean out-of-range errors, never internal panics.
    type UnitMutator = fn(&mut Value);
    let cases: [(&str, UnitMutator); 12] = [
        ("unit.max_moves", |u| u["max_moves"] = json!(i32::MAX)),
        ("unit.max_moves", |u| u["max_moves"] = json!(10_000)),
        ("unit.max_moves", |u| u["max_moves"] = json!(-1)),
        ("unit.moves_left", |u| u["moves_left"] = json!(i32::MAX)),
        ("unit.moves_left", |u| u["moves_left"] = json!(10_000)),
        ("unit.moves_left", |u| u["moves_left"] = json!(-1)),
        ("unit.fortify", |u| u["fortify"] = json!(i32::MAX)),
        ("unit.fortify", |u| u["fortify"] = json!(10_000)),
        ("unit.fortify", |u| u["fortify"] = json!(-1)),
        ("unit.range", |u| {
            u["ranged"] = json!(20);
            u["range"] = json!(i32::MAX);
        }),
        ("unit.range", |u| u["range"] = json!(-1)),
        ("unit.hp", |u| u["hp"] = json!(i32::MAX)),
    ];
    for (field, mutate) in cases {
        let mut bad = valid_view_val.clone();
        mutate(&mut bad["units"][enemy_idx]);
        let bad_json = bad.to_string();
        for (op, res) in [
            ("known_threats", Game::known_threats(&bad_json)),
            (
                "units_can_reach",
                Game::units_can_reach(&bad_json, &enemy_ids_json, my_pos.q, my_pos.r),
            ),
        ] {
            let err = res.expect_err(&format!("{op} accepted extreme {field}"));
            assert!(
                !err.starts_with("internal error:")
                    && err.contains(&format!("{field} out of range")),
                "{op} failed with unexpected error for {field}: {err}"
            );
        }
    }
}

#[test]
fn wounded_frontier_city_with_negative_strength_passes_view_entrypoints_while_extremes_fail() {
    let mut setup = GameSetup::all_ai(107);
    setup.players.truncate(2);
    setup.width = 24;
    setup.height = 18;
    setup.rule_experiments.frontier_cities = true;

    let mut state = blank_game(
        &setup,
        Map::new(setup.width, setup.height, Terrain::Grassland),
    );
    state.diplomacy = None;
    let city_pos = Hex::from_offset(5, 5);
    let archer_pos = Hex::from_offset(7, 5);
    assert_eq!(city_pos.distance(archer_pos), 2);

    let settler = spawn_unit(&mut state, PlayerId(0), UnitKind::Settler, city_pos);
    let city_id = found_city(&mut state, settler, &mut vec![]).unwrap();
    let archer_id = spawn_unit(&mut state, PlayerId(1), UnitKind::Archer, archer_pos);
    legatum_core::visibility::update_explored(&mut state);

    let before_game = Game::from_save_json(&game_json::state_to_value(&state).to_string()).unwrap();
    let before_view_json = before_game.view_json(0).unwrap();

    let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
    orders.insert(
        PlayerId(1),
        vec![Order::RangedAttack {
            unit: archer_id,
            target: city_pos,
        }],
    );
    let (after_state, _) = legatum_core::resolve_turn(&state, &orders);
    let after_game =
        Game::from_save_json(&game_json::state_to_value(&after_state).to_string()).unwrap();
    let after_view_json = after_game.view_json(0).unwrap();

    let after_view_val: Value = serde_json::from_str(&after_view_json).unwrap();
    let city_idx = after_view_val["cities"]
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c["id"] == json!(city_id.0))
        .expect("wounded frontier city present in view");
    let strength = after_view_val["cities"][city_idx]["strength"]
        .as_i64()
        .expect("city strength is integer");
    assert!(
        strength < 0,
        "expected wounded unwalled frontier_cities Ancient city to have negative strength, got {strength}"
    );

    let archer_ids_json = format!("[{}]", archer_id.0);
    assert!(
        Game::known_threats(&after_view_json).is_ok(),
        "known_threats must accept core-generated wounded frontier city with negative strength"
    );
    assert!(
        Game::units_can_reach(&after_view_json, &archer_ids_json, city_pos.q, city_pos.r).is_ok(),
        "units_can_reach must accept core-generated wounded frontier city with negative strength"
    );
    assert!(
        visible_events_json("[]", &before_view_json, &after_view_json).is_ok(),
        "visible_events_json must accept core-generated wounded frontier city with negative strength"
    );

    // Extreme signed city.strength values must still be rejected cleanly.
    for extreme in [i32::MIN, i32::MAX, -1_000_000, 1_000_000] {
        let mut bad = after_view_val.clone();
        bad["cities"][city_idx]["strength"] = json!(extreme);
        let bad_json = bad.to_string();
        for (op, res) in [
            ("known_threats", Game::known_threats(&bad_json)),
            (
                "units_can_reach",
                Game::units_can_reach(&bad_json, &archer_ids_json, city_pos.q, city_pos.r),
            ),
            (
                "visible_events_json",
                visible_events_json("[]", &before_view_json, &bad_json),
            ),
        ] {
            let err = res.expect_err(&format!("{op} accepted extreme city.strength={extreme}"));
            assert!(
                !err.starts_with("internal error:") && err.contains("city.strength out of range"),
                "{op} failed with unexpected error for city.strength={extreme}: {err}"
            );
        }
    }
}

#[test]
fn scenario_gzip_bomb_and_invalid_rusher_ids_never_oom_or_panic() {
    // 65 MiB of zeros compresses to ~65 KiB gzip — must hit the 64 MiB decompressed cap cleanly.
    let bomb = gzip_base64(&vec![0u8; game_json::MAX_SAVE_BYTES + 1024]);
    let bad_state = EncodedState {
        encoding: "gzip-base64".into(),
        hash: "0".into(),
        data: bomb.clone(),
    };
    let err = scenario::decode_state(&bad_state).unwrap_err();
    assert!(err.contains("64 MiB"), "unexpected error: {err}");

    let bad_mem = EncodedMemory {
        encoding: "gzip-base64".into(),
        data: bomb,
    };
    let err = scenario::decode_memories(&bad_mem).unwrap_err();
    assert!(err.contains("64 MiB"), "unexpected error: {err}");

    // Invalid rusher player / war target IDs must not panic in rusher::apply.
    let state = legatum_core::new_game(&small_setup(103));
    let mut orders = OrderMap::new();
    for bad_rusher in [
        rusher::Rusher {
            player: PlayerId(99),
            wars: vec![],
            storm: 2,
            target: None,
        },
        rusher::Rusher {
            player: PlayerId::BARBARIAN,
            wars: vec![],
            storm: 2,
            target: None,
        },
        rusher::Rusher {
            player: PlayerId(2),
            wars: vec![rusher::RusherWar {
                against: PlayerId(99),
                turn: 1,
            }],
            storm: 2,
            target: Some(PlayerId(99)),
        },
    ] {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            rusher::apply(&mut orders, &state, &bad_rusher);
        }));
        assert!(outcome.is_ok(), "rusher::apply panicked on {bad_rusher:?}");
    }
}

#[test]
fn recording_overflows_ungeneratable_setups_and_huge_population_never_panic() {
    // 1. Overflow in record_turn_time / record_frame_time when first_turn + turn_count > u32::MAX.
    let setup = small_setup(104);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    let mut rec = session.history.clone().unwrap();
    rec.metadata.first_turn = u32::MAX;
    rec.metadata.turn_count = 1;
    let turn_time = TurnPlayTime {
        turn: u32::MAX,
        ended_at: "2026-12-26T00:00:00Z".into(),
        active_seconds: 10,
        era: 1,
        session_id: "s1".into(),
        workload: None,
    };
    assert!(rec.record_turn_time(turn_time).is_err());
    let frame_time = TurnFrameTime {
        turn: u32::MAX,
        frames: 60,
        frame_p50_ms10: 160,
        frame_p95_ms10: 200,
        frame_max_ms: 25,
        slow_frames: 0,
        inputs: 1,
        input_p95_ms: 10,
        input_max_ms: 10,
        long_tasks: 0,
        long_task_ms: 0,
        long_draw_ms: 0,
        long_terrain_ms: 0,
        long_engine_ms: 0,
        map_draws: 10,
        map_draw_mean_ms10: 10,
        map_draw_max_ms: 5,
        units: 2,
        cities: 1,
        zoom100: 100,
        canvas_mp10: 10,
    };
    assert!(rec.record_frame_time(frame_time).is_err());

    // 2. Recording::replay and Recording::anonymized on an ungeneratable setup (width=1, height=1)
    // must return Err rather than panicking in new_game().
    let mut bad_rec = session.history.clone().unwrap();
    bad_rec.metadata.map.width = 1;
    bad_rec.metadata.map.height = 1;
    bad_rec.tape.setup.width = 1;
    bad_rec.tape.setup.height = 1;
    assert!(bad_rec.replay().is_err());
    assert!(bad_rec.anonymized().is_err());

    // 3. history::snapshot must saturate city populations instead of overflowing i32.
    let mut custom_setup = small_setup(105);
    custom_setup.players.truncate(2);
    let mut state = blank_game(
        &custom_setup,
        Map::new(custom_setup.width, custom_setup.height, Terrain::Grassland),
    );
    for (col, row) in [(3, 3), (12, 3)] {
        let settler = spawn_unit(
            &mut state,
            PlayerId(0),
            UnitKind::Settler,
            Hex::from_offset(col, row),
        );
        let cid = found_city(&mut state, settler, &mut vec![]).unwrap();
        state.cities.get_mut(&cid).unwrap().population = i32::MAX - 10;
    }
    let snap = snapshot(1, &state);
    assert_eq!(snap.players[0].population, i32::MAX);

    // 4. Session::stand_in_orders, make_brain, and make_tuned_brain with unknown or barbarian
    // player IDs must never panic.
    assert!(session.stand_in_orders(PlayerId(99)).is_empty());
    assert!(session.stand_in_orders(PlayerId::BARBARIAN).is_empty());
    let params = AiParams::default();
    for bad_player in [PlayerId(99), PlayerId::BARBARIAN] {
        let _ = make_brain(BrainKind::Scripted, &session.state, bad_player);
        let _ = make_tuned_brain(&session.state, bad_player, &params);
    }

    // 5. Stand-in recording with invalid turns is safely ignored.
    let mut rec2 = session.history.clone().unwrap();
    rec2.record_stand_ins(999, vec![0]);
    assert!(rec2.stand_ins.is_empty());
    rec2.stand_ins.push(StandInTurn {
        turn: 1,
        seats: vec![255],
    });
    assert!(rec2.validate().is_err());
}

#[test]
fn net_host_non_finite_and_backwards_clocks_cannot_bypass_timeouts_or_break_timers() {
    let mut host = NetHost::new(None).unwrap();
    host.new_game(&small_setup_json(201)).unwrap();
    let _ = host.drain(0.0);

    // Connect a guest with NaN clock — must still get a finite deadline and expire!
    let g1 = host.connect(false, f64::NAN).unwrap();
    let _ = host.drain(0.0);
    host.tick(PRE_JOIN_TIMEOUT_MS + 1.0);
    let out = host.drain(PRE_JOIN_TIMEOUT_MS + 1.0);
    assert!(
        out.iter().any(|o| o.conn == g1 && o.close),
        "guest connected with NaN clock must still hit pre-join timeout"
    );

    // Connect a guest normally, join it, then feed NaN / +Inf / -Inf / backwards timestamps.
    let mut now = PRE_JOIN_TIMEOUT_MS + 100.0;
    let g2 = host.connect(false, now).unwrap();
    host.receive(g2, r#"{"type":"game_take","seat":1}"#, now);
    let msgs = host.drain(now);
    let token = msgs
        .iter()
        .find(|o| o.conn == g2)
        .and_then(|o| {
            o.texts
                .iter()
                .find_map(|t| serde_json::from_str::<Value>(t).ok())
                .and_then(|v| v["token"].as_str().map(str::to_owned))
        })
        .expect("guest received seat_token");
    host.receive(
        g2,
        &json!({"type":"join","seat":1,"name":"Guest","token":token}).to_string(),
        now,
    );
    let _ = host.drain(now);

    // Hostile non-finite / backwards / huge timestamps in receive and tick must NOT poison last_seen.
    for bad_now in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1_000_000.0,
        now - 10_000.0,
        f64::MAX,
    ] {
        host.receive(g2, r#"{"type":"ping"}"#, bad_now);
        host.tick(bad_now);
        let _ = host.drain(bad_now);
    }

    // Advancing real time past SILENCE_TIMEOUT_MS must still disconnect the silent guest!
    now += SILENCE_TIMEOUT_MS + 1.0;
    host.tick(now);
    let out = host.drain(now);
    assert!(
        out.iter().any(|o| o.conn == g2 && o.close),
        "non-finite/backwards timestamps must not disable silence timeout"
    );

    // Unknown connection ID with a huge finite timestamp (1e15 - 1) must NOT pin the shared
    // clock above subsequent normal ticks and disable a newly connected guest's pre-join deadline.
    let mut fresh = NetHost::new(None).unwrap();
    fresh.new_game(&small_setup_json(202)).unwrap();
    let _ = fresh.drain(0.0);
    fresh.receive(999_999, r#"{"type":"ping"}"#, 1e15 - 1.0);
    let guest = fresh.connect(false, 1_000.0).unwrap();
    let _ = fresh.drain(1_000.0);
    fresh.tick(1_000.0 + PRE_JOIN_TIMEOUT_MS + 1.0);
    let out = fresh.drain(1_000.0 + PRE_JOIN_TIMEOUT_MS + 1.0);
    assert!(
        out.iter().any(|o| o.conn == guest && o.close),
        "unknown-connection timestamp near MAX_CLOCK_MS must not pin the clock"
    );
}

#[test]
fn net_host_adversarial_protocol_and_staging_stress_fuzzer() {
    let mut host = NetHost::new(None).unwrap();
    let mut rng = Rng::derive(0x3298_4057, &[1]);
    let mut conns: Vec<u64> = Vec::new();
    let mut tokens: Vec<(usize, String)> = Vec::new();
    let mut now = 1_000.0_f64;

    let valid_staging = json!({
        "seed": "123456",
        "width": 24,
        "height": 18,
        "turn_limit": 20,
        "turn_timer_seconds": 60,
        "seats": [
            {"kind": "host", "name": "Host", "faction": "Random", "team": 0, "difficulty": "Normal"},
            {"kind": "open", "name": "Guest", "faction": "Random", "team": 0, "difficulty": "Normal"},
            {"kind": "ai", "name": "Bot 1", "faction": "Random", "team": 1, "difficulty": "Easy"},
            {"kind": "closed", "name": "Closed", "faction": "Random", "team": 2, "difficulty": "Easy"}
        ]
    })
    .to_string();

    let oversized = format!(
        "{{\"type\":\"join\",\"seat\":0,\"name\":\"{}\",\"token\":\"x\"}}",
        "A".repeat(MAX_GUEST_MESSAGE + 16)
    );
    let nested = deeply_nested_object(200);
    let setup_str = small_setup_json(303);

    for step in 0..450u64 {
        let pick_conn = |rng: &mut Rng, conns: &[u64]| -> u64 {
            if conns.is_empty() || rng.range(0, 9) == 0 {
                rng.range(0, 10_000) as u64 // unknown connection id
            } else {
                conns[rng.range(0, conns.len() as i64 - 1) as usize]
            }
        };

        let op = rng.range(0, 29);
        match op {
            0..=2 => {
                // Connect local or guest
                let local = rng.range(0, 2) == 0;
                if let Ok(id) = host.connect(local, now) {
                    conns.push(id);
                }
            }
            3 => {
                // Disconnect random connection
                if !conns.is_empty() {
                    let idx = rng.range(0, conns.len() as i64 - 1) as usize;
                    let id = conns.swap_remove(idx);
                    host.disconnect(id);
                }
            }
            4 => {
                // Configure staging (valid or invalid)
                let bad_cfgs = [
                    valid_staging.as_str(),
                    "{}",
                    r#"{"seed":"0","width":24,"height":18,"seats":[]}"#,
                    r#"{"seed":"bad","width":24,"height":18,"seats":[{"kind":"host","name":"H","faction":"Random","team":0},{"kind":"open","name":"G","faction":"Random","team":1}]}"#,
                    r#"{"seed":"5","width":24,"height":18,"turn_timer_seconds":10,"seats":[{"kind":"host","name":"H","faction":"Random","team":0},{"kind":"open","name":"G","faction":"Random","team":1}]}"#,
                    r#"{"seed":"5","width":500,"height":500,"seats":[{"kind":"host","name":"H","faction":"Random","team":0},{"kind":"open","name":"G","faction":"Random","team":1}]}"#,
                ];
                let cfg = bad_cfgs[rng.range(0, bad_cfgs.len() as i64 - 1) as usize];
                let _ = host.configure_staging(cfg);
            }
            5 => {
                let _ = host.start_staging();
            }
            6 => {
                host.close_staging();
            }
            7 => {
                if rng.range(0, 3) == 0 {
                    let _ = host.new_game(&setup_str);
                } else {
                    let _ = host.new_game("{bad");
                }
            }
            8 => {
                if let Ok(saved) = host.save_game() {
                    if rng.range(0, 1) == 0 {
                        let _ = host.load_game(&saved);
                    } else {
                        let _ = host.load_game(&saved[..saved.len() / 2]);
                    }
                }
            }
            9 => {
                let codes = [
                    None,
                    Some(""),
                    Some("AB"),
                    Some("ABCD"),
                    Some("1234567890123"),
                ];
                let code = codes[rng.range(0, codes.len() as i64 - 1) as usize];
                let _ = host.set_join_code(code);
            }
            10 => {
                host.open_guest_seats();
            }
            11 => {
                let res = host.plan_ahead();
                if let Err(err) = res {
                    assert!(
                        !err.starts_with("internal error:"),
                        "NetHost::plan_ahead panicked at step {step}: {err}"
                    );
                }
            }
            12..=14 => {
                // Advance time (including occasional non-finite/negative/backwards probes)
                let t = match rng.range(0, 6) {
                    0 => f64::NAN,
                    1 => f64::INFINITY,
                    2 => f64::NEG_INFINITY,
                    3 => -500.0,
                    4 => now - 5_000.0,
                    _ => {
                        now += rng.range(100, 45_000) as f64;
                        now
                    }
                };
                host.tick(t);
            }
            _ => {
                // Send adversarial client messages to random connection
                let conn = pick_conn(&mut rng, &conns);
                let seat = match rng.range(0, 5) {
                    0 => 0usize,
                    1 => 1,
                    2 => 2,
                    3 => 8,
                    4 => 999,
                    _ => usize::MAX,
                };
                let tok = if !tokens.is_empty() && rng.range(0, 1) == 0 {
                    tokens[rng.range(0, tokens.len() as i64 - 1) as usize]
                        .1
                        .clone()
                } else {
                    "wrong-token".into()
                };
                let msg = match rng.range(0, 22) {
                    0 => r#"{"type":"ping"}"#.into(),
                    1 => json!({"type":"game_take","seat":seat,"code":"WRONG"}).to_string(),
                    2 => json!({"type":"game_take","seat":seat,"code":"ABCD"}).to_string(),
                    3 => json!({"type":"join","seat":seat,"name":"\u{202E}Evil\0Name\t\n","token":tok}).to_string(),
                    4 => json!({"type":"game_remove","seat":seat}).to_string(),
                    5 => json!({"type":"game_release","seat":seat}).to_string(),
                    6 => json!({"type":"orders","game_id":"bad","turn":u32::MAX,"orders":[]}).to_string(),
                    7 => json!({"type":"ready","game_id":"bad","turn":0,"ready":true}).to_string(),
                    8 => json!({"type":"forecast","req_id":step,"unit":u32::MAX,"target":{"q":i32::MIN,"r":i32::MAX},"mode":"Melee"}).to_string(),
                    9 => json!({"type":"assault","req_id":step,"unit":1,"target":{"q":i32::MAX,"r":i32::MIN},"mode":"Ranged","alongside":[{"unit":999,"mode":"Melee"}]}).to_string(),
                    10 => json!({"type":"combined_forecast","req_id":step,"turn":1,"queue_revision":0,"target":{"q":0,"r":0},"attacks":[{"unit":999,"kind":"Ranged"}],"departing":[1,2,3]}).to_string(),
                    11 => json!({"type":"raze_aircraft","req_id":step,"city":u32::MAX,"orders":[]}).to_string(),
                    12 => json!({"type":"deal_quote","req_id":step,"to":255,"kind":"Trade","gold_per_turn":i32::MIN}).to_string(),
                    13 => json!({"type":"map_ping","hex":{"q":i32::MIN,"r":i32::MAX}}).to_string(),
                    14 => json!({"type":"observer_perspective","perspective":255}).to_string(),
                    15 => json!({"type":"continue_after_victory","game_id":"bad"}).to_string(),
                    16 => json!({"type":"staging_watch","host":true}).to_string(),
                    17 => json!({"type":"staging_take","seat":seat,"name":"P","token":null,"code":"ABCD"}).to_string(),
                    18 => json!({"type":"staging_update","name":"Updated","faction":"Random"}).to_string(),
                    19 => json!({"type":"staging_ready","ready":true}).to_string(),
                    20 => match rng.range(0, 3) {
                        0 => r#"{"type":"staging_leave"}"#.into(),
                        1 => json!({"type":"staging_remove","seat":seat}).to_string(),
                        2 => json!({"type":"staging_release","seat":seat}).to_string(),
                        _ => oversized.clone(),
                    },
                    21 => json!({"type":"pause","game_id":"bad","paused":true}).to_string(),
                    _ => nested.clone(),
                };
                host.receive(conn, &msg, now);
            }
        }

        // Always drain, inspect status/summary, and capture any issued tokens.
        let drained = host.drain(now);
        for out in drained {
            if out.close {
                conns.retain(|&c| c != out.conn);
            }
            for text in out.texts {
                assert!(
                    !text.contains("internal error:"),
                    "NetHost triggered an internal panic at step {step}: {text}"
                );
                if let Ok(v) = serde_json::from_str::<Value>(&text)
                    && matches!(
                        v["type"].as_str(),
                        Some("seat_token" | "staging_taken" | "staging_started")
                    )
                    && let (Some(s), Some(t)) = (v["seat"].as_u64(), v["token"].as_str())
                {
                    tokens.push((s as usize, t.to_owned()));
                    if tokens.len() > 16 {
                        tokens.remove(0);
                    }
                }
            }
        }
        let _ = host.status(true);
        let _ = host.summary();
        let _ = host.take_save();
        let _ = host.take_recordings();
    }
}

#[test]
fn full_save_load_preplan_adopt_and_replay_roundtrip_determinism() {
    let setup_json = small_setup_json(404);
    let mut baseline = Game::from_setup_json(&setup_json).unwrap();
    let mut roundtrip = Game::from_save_json(&baseline.save_json()).unwrap();

    for turn in 0..6 {
        // Alternate between incremental plan_ahead and off-thread PlannedTurn::plan + adopt.
        if turn % 2 == 0 {
            while roundtrip.plan_ahead().unwrap() > 0 {}
        } else {
            let planned = PlannedTurn::plan(roundtrip.plan_source());
            assert!(roundtrip.adopt_planned_turn(planned), "turn {turn}");
        }

        let res_base: Value = serde_json::from_str(&baseline.end_turn_json("{}").unwrap()).unwrap();
        let res_rt: Value = serde_json::from_str(&roundtrip.end_turn_json("{}").unwrap()).unwrap();
        assert_eq!(
            res_base["hash"], res_rt["hash"],
            "turn {turn} hash mismatch"
        );

        // Reload roundtrip through save_json on every turn.
        let saved = roundtrip.save_json();
        roundtrip = Game::from_save_json(&saved).unwrap();
        assert_eq!(roundtrip.hash(), baseline.hash(), "turn {turn} post-load");

        // Verify online NetHost accepts the save and keeps identical state.
        let net = NetHost::new(Some(&saved)).unwrap();
        assert_eq!(
            game_json::parse_state(&net.save_game().unwrap()).unwrap(),
            game_json::parse_state(&saved).unwrap()
        );
    }

    // Verify full archive replay, anonymized replay, and standalone tape replay_checked.
    let archive_json = roundtrip.archive().unwrap();
    let recording: Recording = serde_json::from_str(&archive_json).unwrap();
    assert_eq!(
        recording.replay().unwrap().hash().to_string(),
        baseline.hash()
    );
    let public_json = roundtrip.public_archive().unwrap();
    let public: Recording = serde_json::from_str(&public_json).unwrap();
    public.replay().unwrap();

    let tape_json = recording.tape.to_json();
    let hashes: Vec<String> = serde_json::from_str(&replay_tape_json(&tape_json).unwrap()).unwrap();
    assert_eq!(hashes.len(), 6);
    assert_eq!(hashes.last().unwrap(), &baseline.hash());

    // Confirm standard_setup_json rejects bad seeds and unknown factions cleanly.
    assert!(standard_setup_json("not-u64", "Rome", "Egypt", "A", "B").is_err());
    assert!(standard_setup_json("42", "Atlantis", "Egypt", "A", "B").is_err());
}

#[test]
fn net_host_joined_peers_resist_order_floods_ping_floods_code_bruteforce_and_bad_payloads() {
    let mut host = NetHost::new(None).unwrap();
    host.new_game(&small_setup_json(505)).unwrap();
    host.set_join_code(Some("SECRET")).unwrap();
    let _ = host.drain(0.0);

    // Local host joins seat 0 without code.
    let local = host.connect(true, 10.0).unwrap();
    host.receive(local, r#"{"type":"game_take","seat":0}"#, 10.0);
    let mut game_id = String::new();
    let mut tok0 = String::new();
    for out in host.drain(10.0) {
        for text in out.texts {
            let v: Value = serde_json::from_str(&text).unwrap();
            if v["type"] == "seat_token" {
                game_id = v["game_id"].as_str().unwrap().to_owned();
                tok0 = v["token"].as_str().unwrap().to_owned();
            }
        }
    }
    host.receive(
        local,
        &json!({"type":"join","seat":0,"name":"Host","token":tok0}).to_string(),
        20.0,
    );
    let _ = host.drain(20.0);

    // Brute-force wrong join code 5 times -> connection must be locked out & closed.
    let attacker = host.connect(false, 30.0).unwrap();
    let mut closed = false;
    for attempt in 0..5 {
        host.receive(
            attacker,
            &json!({"type":"game_take","seat":1,"code":format!("BAD{attempt}")}).to_string(),
            30.0 + attempt as f64,
        );
        for out in host.drain(30.0 + attempt as f64) {
            if out.conn == attacker && out.close {
                closed = true;
            }
        }
    }
    assert!(closed, "5 wrong join codes must lock out and close guest");

    // Legitimate guest joins seat 1 with the right code (case-insensitive).
    let guest = host.connect(false, 40.0).unwrap();
    host.receive(
        guest,
        r#"{"type":"game_take","seat":1,"code":"secret"}"#,
        40.0,
    );
    let tok1 = host
        .drain(40.0)
        .into_iter()
        .find(|o| o.conn == guest)
        .and_then(|o| {
            o.texts
                .iter()
                .find_map(|t| serde_json::from_str::<Value>(t).ok())
                .and_then(|v| v["token"].as_str().map(str::to_owned))
        })
        .expect("guest token");
    host.receive(
        guest,
        &json!({"type":"join","seat":1,"name":"Guest","token":tok1}).to_string(),
        50.0,
    );
    let _ = host.drain(50.0);

    // Flood 2001 staged orders -> must return validation error without internal panic.
    let too_many: Vec<Value> = (0..2001)
        .map(|i| json!({"type":"SkipUnit","unit":i}))
        .collect();
    host.receive(
        local,
        &json!({"type":"orders","game_id":game_id,"turn":1,"orders":too_many}).to_string(),
        60.0,
    );
    // Flood 30 map pings (cap is 24/turn) plus an off-map ping.
    for _ in 0..30 {
        host.receive(local, r#"{"type":"map_ping","hex":{"q":1,"r":1}}"#, 65.0);
    }
    host.receive(
        local,
        &json!({"type":"map_ping","hex":{"q":i32::MIN,"r":i32::MAX}}).to_string(),
        66.0,
    );
    // Joined guest attempts privileged host actions, observer mode while alive, extreme queries.
    for msg in [
        json!({"type":"game_remove","seat":0}),
        json!({"type":"game_release","seat":0}),
        json!({"type":"continue_after_victory","game_id":game_id}),
        json!({"type":"observer_perspective","perspective":null}),
        json!({"type":"observer_perspective","perspective":255}),
        json!({"type":"deal_quote","req_id":1,"to":2,"kind":"Trade","gold_per_turn":i32::MIN}),
        json!({"type":"deal_quote","req_id":2,"to":255,"kind":"Peace","gold_per_turn":i32::MAX}),
        json!({"type":"forecast","req_id":3,"unit":9999,"target":{"q":i32::MIN,"r":i32::MAX},"mode":"Melee","pending_wars":[255],"pending_promotions":[]}),
        json!({"type":"assault","req_id":4,"unit":9999,"target":{"q":i32::MAX,"r":i32::MIN},"mode":"Ranged","alongside":[{"unit":1,"mode":"Melee"}]}),
        json!({"type":"combined_forecast","req_id":5,"turn":1,"queue_revision":0,"target":{"q":i32::MAX,"r":i32::MAX},"attacks":[{"unit":999,"kind":"Ranged"}],"departing":[999]}),
        json!({"type":"raze_aircraft","req_id":6,"city":9999,"orders":[]}),
    ] {
        host.receive(guest, &msg.to_string(), 70.0);
    }

    // Exercise online host pre-planning interleaved with hostile peer traffic.
    assert!(host.plan_ahead().is_ok());
    for out in host.drain(70.0) {
        for text in out.texts {
            assert!(
                !text.contains("internal error:"),
                "unexpected internal panic on joined peer message: {text}"
            );
        }
    }
}
