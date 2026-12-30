//! The forecast on the native screens (`crates/native/src/fight.rs`): both sides with their pictures, and at an
//! empire at Peace the fight the Declare War page shows, a city's shot included.

use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::{
    BuildingKind, Faction, GameSetup, GameState, Hex, PlayerId, Terrain, UnitId, UnitKind,
};
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

mod press;
use press::press;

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
    staged(war, from, |_| {})
}

fn staged(war: bool, from: Hex, more: impl FnOnce(&mut GameState)) -> (ClientSession, UnitId, Hex) {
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
    more(&mut state);
    // Their border grew over your units, so none of them holds up a War (rules 198).
    let staged = state.units.keys().copied().collect::<Vec<_>>();
    state.diplomacy.as_mut().unwrap().grown_over.extend(staged);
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

#[test]
fn a_barbarian_defender_is_drawn_as_a_raider() {
    let camp = Hex::from_offset(9, 6);
    let (mut s, _, _) = staged(true, Hex::from_offset(8, 6), |state| {
        spawn_unit(state, PlayerId::BARBARIAN, UnitKind::Pikeman, camp);
    });
    let snap = call(&mut s, json!({"m": "tap", "hex": camp}));
    let f = &snap["preview"]["forecast"];
    assert_eq!(
        f["them_picture"]["art"], "units/barbarian-pikeman-256.png",
        "{f}"
    );
    assert_eq!(f["you_picture"]["art"], "units/spearman-256.png");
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
    assert_eq!(prompt["attack"], "War starts now.");
    let parts = &prompt["forecast"]["why"]["health"][0]["split"];
    assert_eq!(parts[0]["label"], "City fire", "{parts}");

    let snap = call(&mut s, press(&snap, "declare_war"));
    let orders = snap["orders"].to_string();
    assert!(orders.contains("DeclareWar"), "{orders}");
    let attack = json!({"type": "MoveUnit", "unit": unit.0, "to": hex});
    assert!(
        snap["orders"].as_array().unwrap().contains(&attack),
        "{orders}"
    );
}

/// The page asks "Declare War on the Inca?", as the web's plate does (#2883).
#[test]
fn the_war_page_names_a_people_with_the() {
    let (_, _, to) = at_their_city(false);
    let (mut s, ..) = staged(false, to.neighbor(3), |s| {
        s.players[usize::from(FOE.0)].faction = Faction::Inca;
    });
    let snap = call(&mut s, json!({"m": "tap", "hex": {"q": to.q, "r": to.r}}));
    assert_eq!(snap["war_prompt"]["empire"], "the Inca", "{snap}");
}

/// War needs no contact, so a city in the fog offers it before you have met its owner: the page never says whose it is,
/// and neither does the line about the ally who would defend it (#2805).
#[test]
fn the_war_page_never_names_an_empire_not_met() {
    use legatum_core::diplomacy::RelationState;
    let mut setup = GameSetup::standard(2, [Faction::Switzerland, Faction::Byzantium]);
    setup.players[1].is_human = false;
    (setup.width, setup.height) = (24, 16);
    let mut state: GameState = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    let ally = PlayerId(3);
    state.players[usize::from(FOE.0)].faction = Faction::Inca;
    state.players[usize::from(ally.0)].faction = Faction::Mongols;
    let to = Hex::from_offset(18, 6);
    for (owner, pos) in [
        (ME, Hex::from_offset(3, 4)),
        (FOE, to),
        (ally, Hex::from_offset(18, 12)),
    ] {
        let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
        legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new()).unwrap();
    }
    let unit = spawn_unit(&mut state, ME, UnitKind::Spearman, Hex::from_offset(6, 6));
    let them = [state.team_of(FOE), state.team_of(ally)];
    for r in &mut state.diplomacy.as_mut().unwrap().relations {
        if them.contains(&r.a) && them.contains(&r.b) {
            r.state = RelationState::Alliance;
            r.security = Some(legatum_core::diplomacy::SecurityTreaty {
                id: 1,
                started_turn: 0,
                protected_until: 0,
                coalition_target: None,
            });
        }
    }
    legatum_core::visibility::update_explored(&mut state);
    legatum_core::visibility::reveal_all_to_team(&mut state, ME);
    let mut save = serde_json::to_value(&state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    call(&mut s, json!({"m": "select_unit", "unit": unit.0}));
    let snap = call(&mut s, json!({"m": "tap", "hex": {"q": to.q, "r": to.r}}));
    let prompt = &snap["war_prompt"];
    assert_eq!(prompt["empire"], "an unknown empire", "{snap}");
    assert_eq!(
        prompt["lines"],
        json!(["An unknown empire would defend them and be at War with you."])
    );
    for name in ["Inca", "Mongol"] {
        assert!(!prompt.to_string().contains(name), "{prompt}");
    }
}

/// Their own page does too, on its queued War (#2883).
#[test]
fn an_empires_page_names_a_people_with_the() {
    let (_, _, to) = at_their_city(false);
    let (mut s, ..) = staged(false, to.neighbor(3), |s| {
        s.players[usize::from(FOE.0)].faction = Faction::Inca;
    });
    let team = legatum_core::TeamId(1);
    call(&mut s, json!({"m": "open_empire", "team": team}));
    let snap = call(&mut s, json!({"m": "declare_war", "team": team}));
    let page = &snap["empire"];
    assert_eq!(page["name"], "Inca", "the page's title has no article");
    let line = "War on the Inca when you end the turn.";
    assert_eq!(page["war"]["queued_line"], line, "{page}");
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
        (&json!("later"), &json!("Move")),
        "{f}"
    );
    assert!(f["you"].is_null() && f["why"]["you"].is_null());
    let (mut s, ..) = near_their_city(false, far);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex}));
    let prompt = &snap["war_prompt"];
    assert!(prompt["forecast"].is_null(), "{prompt}");
    // The button promises the move alone, and it is not an attack's haptic.
    assert_eq!(prompt["confirm"], "Declare War and move");
    assert_eq!(prompt["attacks"], false);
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

/// Once War is declared, its enemies are aimed at like any others: the first tap previews, the second orders, and a
/// double tap never sends a second unit.
#[test]
fn after_a_declaration_the_first_tap_on_the_enemy_only_previews() {
    let to = Hex::from_offset(11, 6);
    for kind in [UnitKind::Spearman, UnitKind::Archer] {
        let mut second = UnitId(0);
        let beside = to
            .neighbors()
            .into_iter()
            .find(|h| h.distance(at_first()) > 1);
        let (mut s, first, _) = staged(false, at_first(), |state| {
            second = spawn_unit(state, ME, kind, beside.unwrap());
        });
        let tap = json!({"m": "tap", "hex": {"q": to.q, "r": to.r}});
        let snap = call(&mut s, tap.clone());
        let snap = call(&mut s, press(&snap, "declare_war"));
        let ordered = |snap: &Value| {
            let orders = snap["orders"].as_array().unwrap().clone();
            let unit = |o: &Value| o["unit"].as_u64().map(|u| UnitId(u as u32));
            orders.iter().filter_map(unit).collect::<Vec<_>>()
        };
        assert_eq!(ordered(&snap), [first], "{}", snap["orders"]);

        call(&mut s, json!({"m": "select_unit", "unit": second.0}));
        let snap = call(&mut s, tap.clone());
        assert_eq!(ordered(&snap), [first], "one tap orders nothing");
        assert!(snap["war_prompt"].is_null());
        let f = &snap["preview"]["forecast"];
        assert!(
            f["you"].is_object() && f["them"].is_object(),
            "{} {}",
            snap["preview"],
            snap["notice"]
        );
        let snap = call(&mut s, tap);
        assert_eq!(ordered(&snap), [first, second], "{}", snap["orders"]);
        assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    }
}

fn at_first() -> Hex {
    Hex::from_offset(10, 6)
}

/// Only Switzerland can combine a declaration with a march through the surrounding ridge.
#[test]
fn a_target_the_unit_cannot_reach_offers_war_alone() {
    let from = Hex::from_offset(8, 6);
    let prompt_for = |faction| {
        let (mut s, _, to) = staged(false, from, |state| {
            state.player_mut(ME).faction = faction;
            for h in from.neighbors() {
                state.map.get_mut(h).unwrap().terrain = Terrain::Mountains;
            }
        });
        let snap = call(&mut s, json!({"m": "tap", "hex": {"q": to.q, "r": to.r}}));
        (s, snap)
    };
    let (_, swiss) = prompt_for(Faction::Switzerland);
    assert_eq!(swiss["war_prompt"]["confirm"], "Declare War and move");

    let (mut s, snap) = prompt_for(Faction::Athens);
    let prompt = &snap["war_prompt"];
    assert_eq!(prompt["attack"], "Your Spearman can't get there.", "{snap}");
    assert_eq!(prompt["confirm"], "Declare War");
    assert_eq!(prompt["attacks"], false);
    assert!(prompt["forecast"].is_null());
    let snap = call(&mut s, press(&snap, "declare_war"));
    let orders = snap["orders"].as_array().unwrap();
    assert_eq!(orders.len(), 1, "{orders:?}");
    assert_eq!(orders[0]["type"], "DeclareWar");
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
}

/// The map keeps an aimed attack's unit and target in sight, and nothing once the preview is gone.
#[test]
fn an_aimed_attack_is_what_the_map_keeps_in_sight() {
    let (mut s, _, to) = at_their_city(true);
    let tiles = |s: &ClientSession| legatum_native::session::subject(s.handle());
    assert!(tiles(&s).is_empty());
    call(&mut s, json!({"m": "tap", "hex": {"q": to.q, "r": to.r}}));
    assert_eq!(tiles(&s), [at_first(), to]);
    call(&mut s, json!({"m": "deselect"}));
    assert!(tiles(&s).is_empty());
}

/// This turn says "Attacks", not "Moves to", for an attack that goes with its War: on a city, and on a unit.
#[test]
fn an_attack_with_its_declaration_is_listed_as_an_attack() {
    let said = |s: &mut ClientSession, at: Hex| {
        let snap = call(s, json!({"m": "tap", "hex": {"q": at.q, "r": at.r}}));
        let snap = call(s, press(&snap, "declare_war"));
        let kinds: Vec<&Value> = snap["orders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| &o["type"])
            .collect();
        assert_eq!(kinds, ["DeclareWar", "MoveUnit"]);
        let list = call(s, json!({"m": "open_this_turn"}));
        let rows = list["turn_list"]["page"]["orders"]
            .as_array()
            .unwrap()
            .clone();
        let row = rows.iter().find(|r| r["title"] == "Spearman").unwrap();
        let line = row["line"].as_str().unwrap().to_string();
        assert_eq!(row["cancel_label"], format!("Cancel: Spearman, {line}"));
        line
    };
    let (mut s, _, city) = staged(false, at_first(), |state| {
        let theirs = state.cities.values_mut().find(|c| c.owner == FOE);
        theirs.unwrap().name = "Sardica".into();
    });
    assert_eq!(said(&mut s, city), "Attacks Sardica");

    let beside = Hex::from_offset(9, 6);
    let (mut s, ..) = staged(false, at_first(), |state| {
        spawn_unit(state, FOE, UnitKind::Spearman, beside);
    });
    let line = said(&mut s, beside);
    assert!(
        line.starts_with("Attacks ") && line.ends_with("Spearman"),
        "{line}"
    );
}
