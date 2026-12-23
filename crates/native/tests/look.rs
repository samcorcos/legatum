//! What a tap and a long press show of a place that is not yours (`crates/native/src/look.rs`), driven through the
//! session's JSON requests on small staged games, as the SwiftUI map sends them. Nothing the player's view hides is
//! ever shown, and no tap or press here gives an order by itself.

use legatum_core::diplomacy::RelationState;
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::{
    BuildingKind, CityId, Faction, GameSetup, GameState, Hex, PlayerId, ProductionItem, Terrain,
    UnitId, UnitKind,
};
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

const ME: PlayerId = PlayerId(0);
const MATE: PlayerId = PlayerId(1);
const FOE: PlayerId = PlayerId(2);

fn at(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

fn hex(h: Hex) -> Value {
    json!({"q": h.q, "r": h.r})
}

/// A 24 x 16 grassland game, seats 0 and 1 against 2 and 3, staged by `build`, played from seat 0.
fn staged(war: bool, build: impl FnOnce(&mut GameState)) -> ClientSession {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
    setup.players[1].is_human = false;
    (setup.width, setup.height) = (24, 16);
    let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    if war {
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::War;
        }
    }
    build(&mut state);
    legatum_core::visibility::update_explored(&mut state);
    let mut save = serde_json::to_value(&state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    call(&mut s, json!({"m": "deselect"}));
    s
}

fn call(s: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(
        s.call(&request.to_string())
            .unwrap_or_else(|e| panic!("{request}: {e}")),
    )
    .unwrap()
}

fn tap(s: &mut ClientSession, h: Hex) -> Value {
    call(s, json!({"m": "tap", "hex": hex(h)}))
}

/// A long press.
fn hold(s: &mut ClientSession, h: Hex) -> Value {
    call(s, json!({"m": "look", "hex": hex(h)}))
}

fn select(s: &mut ClientSession, unit: UnitId) -> Value {
    call(s, json!({"m": "select_unit", "unit": unit.0}))
}

fn city(state: &mut GameState, owner: PlayerId, pos: Hex) -> CityId {
    let settler = spawn_unit(state, owner, UnitKind::Settler, pos);
    legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).expect("a city")
}

fn nothing_ordered(snap: &Value) {
    assert_eq!(snap["orders"], json!([]), "an order was given");
}

fn texts(lines: &Value) -> String {
    lines
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every key anywhere in a JSON value.
fn keys(v: &Value) -> Vec<String> {
    match v {
        Value::Object(o) => o
            .iter()
            .flat_map(|(k, v)| std::iter::once(k.clone()).chain(keys(v)))
            .collect(),
        Value::Array(a) => a.iter().flat_map(keys).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_tap_on_a_rival_city_shows_what_is_seen_and_never_what_it_builds() {
    let (mut town, mut guard) = (CityId(0), UnitId(0));
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        town = city(state, FOE, at(10, 6));
        guard = spawn_unit(state, FOE, UnitKind::Spearman, at(10, 6));
        spawn_unit(state, ME, UnitKind::Spearman, at(8, 6));
        let c = state.cities.get_mut(&town).unwrap();
        c.producing = Some(ProductionItem::Building {
            building: BuildingKind::Granary,
        });
        c.food_stored = 7;
    });
    let snap = tap(&mut s, at(10, 6));
    let look = &snap["look"]["city"];
    assert_eq!(look["city"], town.0, "{}", snap["look"]);
    assert_eq!(look["owner"]["relation"]["kind"], "war");
    assert_eq!(look["visible"], true);
    assert!(look["strength"].as_i64().unwrap() > 0);
    assert_eq!(look["garrison"][0]["unit"], guard.0);
    let said = look.to_string();
    assert!(!said.contains("Granary"), "{said}");
    for private in ["producing", "production", "food_stored", "gold"] {
        assert!(
            !keys(look).iter().any(|k| k == private),
            "{private}: {said}"
        );
    }
    nothing_ordered(&snap);
    // A second tap goes on to the unit inside, a third comes round.
    let snap = tap(&mut s, at(10, 6));
    let unit = &snap["look"]["unit"];
    assert_eq!(unit["unit"], guard.0, "{}", snap["look"]);
    assert_eq!(unit["hp"], 100);
    assert!(snap["look"]["city"].is_null());
    assert_eq!(tap(&mut s, at(10, 6))["look"]["city"]["city"], town.0);
    // The × puts it away.
    let snap = call(&mut s, json!({"m": "close_look"}));
    assert!(snap["look"]["city"].is_null());
}

#[test]
fn a_city_out_of_sight_shows_no_figures_and_no_garrison() {
    let (mut town, mut guard) = (CityId(0), UnitId(0));
    let mut s = staged(true, |state| {
        city(state, ME, at(3, 3));
        town = city(state, FOE, at(18, 10));
        let scout = spawn_unit(state, ME, UnitKind::Scout, at(17, 10));
        legatum_core::visibility::update_explored(state);
        // The scout leaves; the city grows, is hurt and gets a garrison behind the fog.
        state.units.get_mut(&scout).unwrap().pos = at(4, 3);
        let c = state.cities.get_mut(&town).unwrap();
        c.population = 9;
        c.hp = 41;
        guard = spawn_unit(state, FOE, UnitKind::Horseman, at(18, 10));
    });
    let snap = tap(&mut s, at(18, 10));
    let look = &snap["look"]["city"];
    assert_eq!(look["city"], town.0, "{}", snap["look"]);
    assert_eq!(look["visible"], false);
    for figure in [
        "population",
        "strength",
        "health",
        "walls",
        "fire",
        "bounty",
    ] {
        assert!(look[figure].is_null(), "{figure}: {look}");
    }
    assert_eq!(look["garrison"], json!([]));
    assert_eq!(look["line"]["text"], "Out of sight: details may be old");
    // A second tap finds no unit: nothing gives the garrison away.
    let snap = tap(&mut s, at(18, 10));
    assert!(snap["look"]["unit"].is_null());
    // Nor does asking for it by its number, nor the tile card.
    let snap = call(&mut s, json!({"m": "look_unit", "unit": guard.0}));
    assert!(snap["look"]["unit"].is_null());
    let snap = hold(&mut s, at(18, 10));
    let tile = &snap["look"]["tile"];
    let here = tile["here"].as_array().unwrap();
    assert_eq!(here.len(), 1, "{tile}");
    assert_eq!(here[0]["detail"], "Out of sight");
    assert!(texts(&tile["lines"]).contains("Out of sight: owner and Walls are current"));
    assert!(!tile.to_string().contains("Horseman"));
}

#[test]
fn unexplored_land_tells_nothing() {
    let mut hidden = UnitId(0);
    let mut s = staged(true, |state| {
        city(state, ME, at(3, 3));
        city(state, FOE, at(18, 10));
        hidden = spawn_unit(state, FOE, UnitKind::Spearman, at(16, 10));
    });
    for h in [at(16, 10), at(18, 10)] {
        for snap in [hold(&mut s, h), tap(&mut s, h)] {
            assert_eq!(
                snap["look"],
                json!({"tile": null, "city": null, "unit": null})
            );
            nothing_ordered(&snap);
        }
    }
    let snap = call(&mut s, json!({"m": "look_unit", "unit": hidden.0}));
    assert!(snap["look"]["unit"].is_null());
    // Off the map.
    assert!(hold(&mut s, Hex { q: 900, r: 900 })["look"]["tile"].is_null());
}

#[test]
fn a_long_press_says_what_a_tile_is_and_a_tap_puts_the_card_away() {
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        let t = state.map.get_mut(at(5, 6)).unwrap();
        t.terrain = Terrain::Hills;
        t.resource = Some(legatum_core::resources::Resource::Copper);
    });
    // A tap on empty land shows nothing, as on the web's phone.
    let snap = tap(&mut s, at(5, 6));
    assert!(snap["look"]["tile"].is_null());
    let snap = hold(&mut s, at(5, 6));
    let tile = &snap["look"]["tile"];
    assert_eq!(tile["name"], "Copper");
    assert_eq!(tile["kind"], "Bonus resource");
    assert_eq!(tile["terrain"], "Hills");
    assert!(tile["place"].as_str().unwrap().contains(" of "), "{tile}");
    assert!(tile["yields"].as_str().unwrap().contains("Production"));
    assert_eq!(tile["picture"]["art"], "resources/copper-256.png");
    assert_eq!(
        tile["lines"][0]["text"],
        format!(
            "Costs 2 moves · +{} defence",
            Terrain::Hills.defense_bonus()
        )
    );
    assert!(texts(&tile["about"]).contains("Unclaimed: bring it inside your borders"));
    let snap = tap(&mut s, at(6, 7));
    assert!(snap["look"]["tile"].is_null());
    nothing_ordered(&snap);
    // Your own land and city.
    let snap = hold(&mut s, at(4, 4));
    let tile = &snap["look"]["tile"];
    assert_eq!(tile["owner"]["text"], "Your territory");
    assert!(tile["place"].is_null());
    let mine = tile["here"][0].clone();
    assert_eq!(mine["own"], true);
    let snap = call(&mut s, json!({"m": "look_city", "city": mine["city"]}));
    assert!(snap["city_page"].is_object());
    assert!(snap["look"]["tile"].is_null());
    // A page covers the map: a press that reaches it does nothing.
    assert!(hold(&mut s, at(5, 6))["look"]["tile"].is_null());
}

#[test]
fn a_long_press_with_a_unit_in_hand_previews_and_only_a_confirm_orders() {
    let mut unit = UnitId(0);
    let mut s = staged(true, |state| {
        city(state, ME, at(3, 3));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(8, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, at(9, 6));
    });
    select(&mut s, unit);
    // On an enemy: the forecast, and the unit stays in hand.
    let snap = hold(&mut s, at(9, 6));
    assert_eq!(snap["preview"]["attack"], true, "{}", snap["preview"]);
    assert!(snap["preview"]["forecast"].is_object());
    assert_eq!(snap["selected"]["id"], unit.0);
    assert!(snap["look"]["tile"].is_object());
    nothing_ordered(&snap);
    // Pressing again, there or elsewhere, never confirms.
    nothing_ordered(&hold(&mut s, at(9, 6)));
    let snap = hold(&mut s, at(8, 7));
    assert_eq!(snap["preview"]["to"], hex(at(8, 7)));
    nothing_ordered(&snap);
    // The × drops the preview and keeps the unit.
    let snap = call(&mut s, json!({"m": "close_look"}));
    assert!(snap["preview"].is_null());
    assert_eq!(snap["selected"]["id"], unit.0);
    // A tap on the pressed tile is the second tap.
    hold(&mut s, at(8, 7));
    let snap = tap(&mut s, at(8, 7));
    assert_eq!(snap["orders"][0]["type"], "MoveUnit", "{}", snap["orders"]);
    assert!(snap["look"]["tile"].is_null());
}

#[test]
fn a_city_at_peace_offers_the_attack_and_asks_before_war() {
    let (mut unit, mut town) = (UnitId(0), CityId(0));
    let mut s = staged(false, |state| {
        city(state, ME, at(3, 3));
        town = city(state, FOE, at(10, 6));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(8, 6));
    });
    select(&mut s, unit);
    // A long press at Peace never asks about War.
    let snap = hold(&mut s, at(10, 6));
    assert!(snap["war_prompt"].is_null());
    assert!(snap["preview"].is_null());
    let row = snap["look"]["tile"]["here"][0].clone();
    assert_eq!(row["city"], town.0);
    let snap = call(&mut s, json!({"m": "look_city", "city": town.0}));
    let look = &snap["look"]["city"];
    assert_eq!(look["owner"]["relation"]["kind"], "peace");
    assert_eq!(look["attack"], "Attack…", "{look}");
    assert_eq!(look["declare_war"], false);
    assert!(look["diplomacy"].is_number());
    let snap = call(&mut s, json!({"m": "look_attack"}));
    assert!(snap["war_prompt"].is_object());
    nothing_ordered(&snap);
    call(&mut s, json!({"m": "unit_order", "do": "keep_peace"}));
    // With nothing in hand, Declare War asks too, and declares only War.
    call(&mut s, json!({"m": "deselect"}));
    let snap = tap(&mut s, at(10, 6));
    assert!(snap["look"]["city"]["attack"].is_null());
    assert_eq!(snap["look"]["city"]["declare_war"], true);
    let snap = call(&mut s, json!({"m": "look_war"}));
    assert_eq!(snap["war_prompt"]["confirm"], "Declare War");
    assert!(snap["war_prompt"]["attack"].is_null());
    nothing_ordered(&snap);
    let snap = call(&mut s, json!({"m": "unit_order", "do": "declare_war"}));
    let orders = snap["orders"].as_array().unwrap();
    assert_eq!(orders.len(), 1, "{orders:?}");
    assert_eq!(orders[0]["type"], "DeclareWar");
    // The tray stays open and says so.
    assert_eq!(
        snap["look"]["city"]["owner"]["relation"]["text"],
        "War declared"
    );
}

#[test]
fn at_war_the_citys_attack_is_the_first_tap() {
    let mut unit = UnitId(0);
    let mut town = CityId(0);
    let mut s = staged(true, |state| {
        city(state, ME, at(3, 3));
        town = city(state, FOE, at(10, 6));
        unit = spawn_unit(state, ME, UnitKind::Archer, at(8, 6));
    });
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "look_city", "city": town.0}));
    assert_eq!(snap["look"]["city"]["attack"], "Attack");
    let snap = call(&mut s, json!({"m": "look_attack"}));
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["preview"]);
    // The forecast takes the tray's place.
    assert!(snap["look"]["city"].is_null());
    assert_eq!(snap["selected"]["id"], unit.0);
    nothing_ordered(&snap);
    let snap = call(&mut s, json!({"m": "confirm"}));
    assert_eq!(snap["orders"][0]["type"], "RangedAttack");
}

#[test]
fn a_teammates_city_and_unit_offer_no_war() {
    let mut theirs = UnitId(0);
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        city(state, MATE, at(9, 4));
        theirs = spawn_unit(state, MATE, UnitKind::Spearman, at(7, 7));
    });
    let snap = tap(&mut s, at(9, 4));
    let look = &snap["look"]["city"];
    let whose = look["owner"]["text"].as_str().unwrap();
    assert!(whose.starts_with("Capital of "), "{whose}");
    assert!(look["owner"]["relation"].is_null());
    assert!(look["attack"].is_null() && look["diplomacy"].is_null());
    assert_eq!(look["declare_war"], false);
    let snap = tap(&mut s, at(7, 7));
    let look = &snap["look"]["unit"];
    assert_eq!(look["unit"], theirs.0);
    let whose = look["owner"]["text"].as_str().unwrap();
    assert!(whose.starts_with("Commanded by "), "{whose}");
    assert!(look["class_rule"].is_null());
    // What its owner told it stays private.
    for private in ["standing_order", "goto", "path", "automation", "campaign"] {
        assert!(
            !keys(look).iter().any(|k| k == private),
            "{private}: {look}"
        );
    }
}

/// The keys a Swift struct cannot decode without: its `let` fields that are not optional.
fn swift_needs(source: &str, name: &str) -> Vec<String> {
    let start = source
        .find(&format!("struct {name}: Decodable"))
        .unwrap_or_else(|| panic!("no struct {name}"));
    let body = &source[start..];
    let body = &body[..body.find("\n}").unwrap()];
    body.lines()
        // The struct's own fields, not a nested one's.
        .filter_map(|l| {
            l.strip_prefix("    let ")
                .or(l.strip_prefix("let "))?
                .split_once(": ")
        })
        .filter(|(_, kind)| !kind.ends_with('?'))
        .map(|(key, _)| {
            key.chars()
                .flat_map(|c| {
                    let gap = c.is_uppercase().then_some('_');
                    gap.into_iter().chain(c.to_lowercase())
                })
                .collect()
        })
        .collect()
}

/// One missing key makes the phone refuse the whole snapshot ("The game stopped working.").
#[test]
fn the_looks_have_every_key_their_swift_structs_need() {
    const LOOK: &str = include_str!(
        "../../../mobile/ios/App/LegatumEngine/Sources/LegatumEngine/NativeLook.swift"
    );
    let has = |name: &str, value: &Value| {
        let needed = swift_needs(LOOK, name);
        assert!(!needed.is_empty(), "{name} has no fields");
        for key in needed {
            assert!(
                !value[key.as_str()].is_null(),
                "{name} needs {key}: {value}"
            );
        }
    };
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        city(state, FOE, at(10, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, at(10, 6));
        spawn_unit(state, ME, UnitKind::Spearman, at(8, 6));
    });
    let tile = hold(&mut s, at(10, 6))["look"]["tile"].clone();
    has("LookTile", &tile);
    has("LookOwner", &tile["owner"]);
    has("LookLine", &tile["lines"][0]);
    has("LookOccupant", &tile["here"][0]);
    let city = tap(&mut s, at(10, 6))["look"]["city"].clone();
    has("LookCity", &city);
    has("LookBar", &city["health"]);
    let unit = tap(&mut s, at(10, 6))["look"]["unit"].clone();
    has("LookUnit", &unit);
}
