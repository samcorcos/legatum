//! The forecast on the native screens (`crates/native/src/fight.rs`): both sides with their pictures, and at an
//! empire at Peace the fight the Declare War page shows, a city's shot included.

use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::{
    BuildingKind, Faction, GameSetup, GameState, Hex, PlayerId, Terrain, UnitId, UnitKind,
};
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(2);

fn call(s: &mut ClientSession, request: Value) -> Value {
    let snap = s.call(&request.to_string());
    serde_json::to_value(snap.unwrap_or_else(|e| panic!("{request}: {e}"))).unwrap()
}

/// Your Spearman beside their walled city, at War or at Peace.
fn at_their_city(war: bool) -> (ClientSession, UnitId, Hex) {
    near_their_city(war, Hex::from_offset(10, 6))
}

fn near_their_city(war: bool, from: Hex) -> (ClientSession, UnitId, Hex) {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
    setup.players[1].is_human = false;
    (setup.width, setup.height) = (24, 16);
    let mut state: GameState = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    if war {
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = legatum_core::diplomacy::RelationState::War;
        }
    }
    let mut found = |owner, pos| {
        let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
        legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new()).unwrap()
    };
    let to = Hex::from_offset(11, 6);
    found(ME, Hex::from_offset(4, 4));
    let town = found(FOE, to);
    let town = state.cities.get_mut(&town).unwrap();
    town.buildings.insert(BuildingKind::Walls);
    let unit = spawn_unit(&mut state, ME, UnitKind::Spearman, from);
    legatum_core::visibility::update_explored(&mut state);
    legatum_core::visibility::reveal_all_to_team(&mut state, ME);
    let mut save = serde_json::to_value(&state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    call(&mut s, json!({"m": "select_unit", "unit": unit.0}));
    (s, unit, to)
}

fn sum(terms: &Value) -> i64 {
    let terms = terms.as_array().expect("terms");
    terms.iter().map(|t| t["value"].as_i64().unwrap()).sum()
}

#[test]
fn an_attack_on_a_city_shows_both_sides_with_pictures_and_walls() {
    let (mut s, _, to) = at_their_city(true);
    let snap = call(&mut s, json!({"m": "tap", "hex": {"q": to.q, "r": to.r}}));
    let f = &snap["preview"]["forecast"];
    assert_eq!(f["you"]["name"], "Spearman", "{f}");
    assert_eq!(f["you_picture"]["icon"], "unit-spearman");
    assert!(
        f["you_picture"]["art"]
            .as_str()
            .unwrap()
            .starts_with("units/")
    );
    assert_eq!(f["them_picture"]["icon"], "city");
    assert!(f["them"]["walls"]["hp"].as_i64().unwrap() > 0);
    for side in ["you", "them"] {
        let strength = &f["why"][side];
        assert_eq!(json!(sum(&strength["terms"])), strength["total"], "{side}");
    }
}

/// The page that offers War on a city at Peace shows the same fight as an attack on it at War: the core opens the War
/// before the attack, so the city's shot falls on the attacker either way.
#[test]
fn attacking_a_city_at_peace_offers_war_with_the_fight_it_would_be() {
    let (mut s, _, to) = at_their_city(true);
    let hex = json!({"q": to.q, "r": to.r});
    let at_war = call(&mut s, json!({"m": "tap", "hex": hex}))["preview"]["forecast"].clone();
    let (mut s, unit, _) = at_their_city(false);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex}));
    assert!(snap["notice"].is_null(), "no dead end: {}", snap["notice"]);
    let prompt = &snap["war_prompt"];
    assert_eq!(prompt["confirm"], "Declare War and attack", "{prompt}");
    assert_eq!(prompt["forecast"], at_war);
    let parts = &prompt["forecast"]["why"]["health"][0]["split"];
    assert_eq!(parts[0]["label"], "City fire", "{parts}");

    let snap = call(&mut s, json!({"m": "unit_order", "do": "declare_war"}));
    let orders = snap["orders"].to_string();
    assert!(orders.contains("DeclareWar"), "{orders}");
    let attack = json!({"type": "MoveUnit", "unit": unit.0, "to": hex});
    assert!(
        snap["orders"].as_array().unwrap().contains(&attack),
        "{orders}"
    );
}

/// An attack that cannot arrive this turn claims no fight, at War or while it asks to declare one (#1551).
#[test]
fn an_attack_from_far_away_says_when_it_arrives_and_shows_no_fight() {
    let far = Hex::from_offset(6, 6);
    let (mut s, _, to) = near_their_city(true, far);
    let hex = json!({"q": to.q, "r": to.r});
    let snap = call(&mut s, json!({"m": "tap", "hex": hex}));
    let f = &snap["preview"]["forecast"];
    assert_eq!(
        (&f["mark"], &f["verb"]),
        (&json!("later"), &json!("Confirm")),
        "{f}"
    );
    assert!(f["you"].is_null() && f["why"]["you"].is_null());
    let (mut s, ..) = near_their_city(false, far);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex}));
    let prompt = &snap["war_prompt"];
    assert!(prompt["forecast"].is_null(), "{prompt}");
    let attack = prompt["attack"].as_str().unwrap();
    assert!(
        attack.starts_with("War starts now. Your Spearman reaches "),
        "{attack}"
    );
    assert!(
        attack.ends_with("attacks then. This turn it only moves."),
        "{attack}"
    );
}
