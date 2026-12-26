#![cfg(feature = "browser")]
//! Integration checks for `legatum_client::postgame` and `legatum_wasm::client::client_call`
//! across every seat and neutral observer view of the checked-in post-game fixture saves
//! (23 views total: 8 seats + observer on Swiss win, 4 seats + observer on Team win,
//! 8 seats + observer on Rival win).

use legatum_client::postgame::game_report_with;
use legatum_core::view::PlayerView;
use legatum_wasm::Game;
use legatum_wasm::client::client_call;
use serde_json::{Value, json};

const SWISS_WIN: &str = include_str!("fixtures/saves/postgame-swiss-win-t203.current.legatum");
const TEAM_WIN: &str = include_str!("fixtures/saves/postgame-team-win-t302.current.legatum");
const RIVAL_WIN: &str =
    include_str!("../../../app/src/test/fixtures/postgame-rival-win.current.json");

fn load_game(raw: &str, wrapped: bool) -> Game {
    if wrapped {
        let wrapper: Value = serde_json::from_str(raw).unwrap();
        Game::from_save_json(wrapper["game"].as_str().unwrap()).unwrap()
    } else {
        Game::from_save_json(raw).unwrap()
    }
}

/// Build the narrow `PostGameInput` JSON matching `app/src/postgame.ts`.
fn narrow_input_json(view: &PlayerView, omit_native_series: bool) -> String {
    let h = view.history.as_ref().unwrap();
    let empires: Vec<Value> = h
        .empires
        .iter()
        .map(|e| {
            let mut obj = json!({
                "vp": e.vp,
                "cities": e.cities,
                "population": e.population,
                "science": e.science,
                "army": e.army,
                "techs": e.techs,
            });
            let map = obj.as_object_mut().unwrap();
            if !e.era.is_empty() {
                map.insert("era".into(), json!(e.era));
            }
            if !e.production.is_empty() {
                map.insert("production".into(), json!(e.production));
            }
            if !omit_native_series {
                map.insert("gold".into(), json!(e.gold));
                if !e.territory.is_empty() {
                    map.insert("territory".into(), json!(e.territory));
                }
            }
            obj
        })
        .collect();
    let players: Vec<Value> = view
        .players
        .iter()
        .map(|p| {
            let mut obj = json!({
                "id": p.id,
                "name": p.name,
                "faction": p.faction,
                "team": p.team,
                "alive": p.alive,
            });
            if !p.score.is_empty() {
                obj.as_object_mut()
                    .unwrap()
                    .insert("score".into(), json!(p.score));
            }
            obj
        })
        .collect();
    let standings: Vec<Value> = view
        .standings
        .iter()
        .map(|s| json!({ "members": s.members, "target": s.target }))
        .collect();
    json!({
        "me": view.me,
        "team": view.team,
        "finished": view.finished,
        "winner": view.winner,
        "players": players,
        "standings": standings,
        "history": {
            "first_turn": h.first_turn,
            "empires": empires,
            "chronicle": h.chronicle,
        },
    })
    .to_string()
}

fn check_view(
    label: &str,
    game: &Game,
    seat: u8,
    view_json: &str,
    neutral: bool,
    expected_target: Option<u32>,
    team_game: bool,
) {
    let view: PlayerView = serde_json::from_str(view_json).unwrap();
    let direct = game_report_with(&view, neutral, |_| String::new())
        .unwrap_or_else(|| panic!("{label}: expected Some(GameReport)"));
    let direct_val = serde_json::to_value(&direct).unwrap();

    // 0. Direct live-engine `Game::player_game_report_json` matches `game_report_with` identically.
    let from_state: Value =
        serde_json::from_str(&game.player_game_report_json(seat, neutral, false).unwrap()).unwrap();
    assert_eq!(
        from_state, direct_val,
        "{label}: player_game_report full mismatch"
    );

    // 1. Full PlayerView JSON through `client_call` matches `game_report_with` exactly.
    let full_req = json!({ "m": "game_report", "neutral": neutral }).to_string();
    let from_full: Value =
        serde_json::from_str(&client_call(view_json, &full_req).unwrap()).unwrap();
    assert_eq!(
        from_full, direct_val,
        "{label}: full view client_call mismatch"
    );

    // 2. Narrow PostGameInput JSON (non-compact) matches `game_report_with` exactly.
    let narrow_full = narrow_input_json(&view, false);
    let from_narrow: Value =
        serde_json::from_str(&client_call(&narrow_full, &full_req).unwrap()).unwrap();
    assert_eq!(
        from_narrow, direct_val,
        "{label}: narrow input client_call mismatch"
    );

    // 3. Narrow compact web payload and live compact engine path match every web-consumed field identically.
    let narrow_compact = narrow_input_json(&view, true);
    let compact_req =
        json!({ "m": "game_report", "neutral": neutral, "compact": true }).to_string();
    let from_compact: Value =
        serde_json::from_str(&client_call(&narrow_compact, &compact_req).unwrap()).unwrap();
    let from_state_compact: Value =
        serde_json::from_str(&game.player_game_report_json(seat, neutral, true).unwrap()).unwrap();
    assert_eq!(
        from_state_compact, from_compact,
        "{label}: live compact vs client_call compact mismatch"
    );
    for field in [
        "first_turn",
        "last_turn",
        "scored",
        "decided_on_score",
        "target",
        "partial",
        "neutral",
        "empires",
        "eras",
        "markers",
        "timeline",
        "story",
        "stats",
    ] {
        assert_eq!(
            from_compact[field], direct_val[field],
            "{label}: compact field `{field}` mismatch"
        );
    }
    assert!(from_compact["measures"].as_array().unwrap().is_empty());

    // 4. Structural & seat-perspective invariants across all 23 views.
    let n = view.players.len();
    assert_eq!(direct.empires.len(), n, "{label}: empires len");
    assert_eq!(direct.standings.len(), n, "{label}: standings len");
    assert_eq!(direct.stats.len(), n, "{label}: stats len");
    assert_eq!(direct.target, expected_target, "{label}: target");
    assert_eq!(
        direct.team_total.is_some(),
        team_game,
        "{label}: team_total"
    );
    assert!(direct.first_turn <= direct.last_turn, "{label}: turns");
    assert!(direct.empires[0].winner, "{label}: winner ranked first");
    assert!(direct.story.len() <= 8, "{label}: story capped at 8");
    assert!(
        direct.story.windows(2).all(|w| w[0].turn <= w[1].turn),
        "{label}: story turns non-decreasing"
    );
    assert!(
        direct
            .eras
            .windows(2)
            .all(|w| w[0].era < w[1].era && w[0].turn <= w[1].turn),
        "{label}: eras strictly ascending"
    );

    if neutral {
        assert!(direct.neutral, "{label}: neutral flag");
        assert!(direct.empires.iter().all(|e| !e.mine && e.label != "You"));
        assert!(
            direct
                .timeline
                .iter()
                .all(|t| !t.yours && t.tone == "neutral")
        );
        assert!(direct.markers.iter().all(|m| !m.mine));
    } else {
        assert!(!direct.neutral, "{label}: non-neutral flag");
        let you_count = direct.empires.iter().filter(|e| e.label == "You").count();
        assert_eq!(you_count, 1, "{label}: exactly one You");
        let you = direct.empires.iter().find(|e| e.id == view.me).unwrap();
        assert_eq!(you.label, "You", "{label}: viewer labeled You");
        assert!(you.mine, "{label}: viewer is mine");
    }

    // VP chart upper bound matches max(1, target, max series value).
    let vp_measure = &direct.measures[0];
    let max_val = vp_measure
        .lines
        .iter()
        .flat_map(|l| l.values.iter().copied())
        .max()
        .unwrap_or(0);
    let expected_high = max_val
        .max(i64::from(vp_measure.target.unwrap_or(0)))
        .max(1);
    assert_eq!(vp_measure.high, expected_high, "{label}: VP measure high");
}

#[test]
fn all_seats_and_observers_on_postgame_fixtures() {
    struct Fixture {
        name: &'static str,
        raw: &'static str,
        wrapped: bool,
        seats: usize,
        target: Option<u32>,
        team_game: bool,
    }
    let fixtures = [
        Fixture {
            name: "swiss-win",
            raw: SWISS_WIN,
            wrapped: true,
            seats: 8,
            target: Some(10),
            team_game: false,
        },
        Fixture {
            name: "team-win",
            raw: TEAM_WIN,
            wrapped: true,
            seats: 4,
            target: None,
            team_game: true,
        },
        Fixture {
            name: "rival-win",
            raw: RIVAL_WIN,
            wrapped: false,
            seats: 8,
            target: Some(10),
            team_game: false,
        },
    ];
    let mut checked = 0usize;
    for f in fixtures {
        let game = load_game(f.raw, f.wrapped);
        for seat in 0..f.seats {
            let view_json = game.view_json(seat as u8).unwrap();
            check_view(
                &format!("{}:seat-{seat}", f.name),
                &game,
                seat as u8,
                &view_json,
                false,
                f.target,
                f.team_game,
            );
            checked += 1;
        }
        let obs_json = game.observer_view_json().unwrap();
        check_view(
            &format!("{}:observer", f.name),
            &game,
            0,
            &obs_json,
            true,
            f.target,
            f.team_game,
        );
        checked += 1;
    }
    assert_eq!(checked, 23, "expected all 20 seat views + 3 observer views");
}

#[test]
fn unfinished_view_without_history_returns_null() {
    let game = load_game(SWISS_WIN, true);
    let mut view: Value = serde_json::from_str(&game.view_json(0).unwrap()).unwrap();
    view.as_object_mut().unwrap().remove("history");
    let raw = client_call(&view.to_string(), r#"{"m":"game_report","compact":true}"#).unwrap();
    assert_eq!(raw, "null");
}
