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
use press::press;
use serde_json::{Value, json};

mod press;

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
    assert_eq!(
        look["line"]["text"],
        "Out of sight. Send a unit to see its strength."
    );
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
fn a_barbarian_is_drawn_as_a_raider() {
    let mut raider = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(3, 3));
        raider = spawn_unit(state, PlayerId::BARBARIAN, UnitKind::Pikeman, at(4, 4));
    });
    let snap = call(&mut s, json!({"m": "look_unit", "unit": raider.0}));
    let look = &snap["look"]["unit"];
    assert_eq!(look["owner"]["text"], "Barbarians", "{look}");
    assert_eq!(look["picture"]["art"], "units/barbarian-pikeman-256.png");
    let snap = hold(&mut s, at(4, 4));
    let row = &snap["look"]["tile"]["rows"][0];
    assert_eq!(
        row["picture"]["art"], "units/barbarian-pikeman-256.png",
        "{row}"
    );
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
    let snap = call(&mut s, json!({"m": "look_attack", "city": town.0}));
    assert!(snap["war_prompt"].is_object());
    nothing_ordered(&snap);
    call(&mut s, json!({"m": "unit_order", "do": "keep_peace"}));
    // With nothing in hand, Declare War asks too, and declares only War.
    let bare = call(&mut s, json!({"m": "deselect"}));
    let snap = tap(&mut s, at(10, 6));
    // Its buttons come up under the finger, so a quick second tap waits.
    assert_ne!(snap["place"], bare["place"]);
    assert!(snap["look"]["city"]["attack"].is_null());
    assert_eq!(snap["look"]["city"]["declare_war"], true);
    let snap = call(&mut s, json!({"m": "look_war", "city": town.0}));
    assert_eq!(snap["war_prompt"]["confirm"], "Declare War");
    assert!(snap["war_prompt"]["attack"].is_null());
    nothing_ordered(&snap);
    let snap = call(&mut s, press(&snap, "declare_war"));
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
    let snap = call(&mut s, json!({"m": "look_attack", "city": town.0}));
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["preview"]);
    // The forecast takes the tray's place.
    assert!(snap["look"]["city"].is_null());
    assert_eq!(snap["selected"]["id"], unit.0);
    nothing_ordered(&snap);
    let snap = call(&mut s, press(&snap, "confirm"));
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

/// Byzantium at War with one empire and at Peace with the next, with a third not met: the game the card pages of the
/// screenshot tour open (`mobile/ios/screens/LookPages.swift`), and the state behind the tests below.
struct Showcase {
    state: GameState,
    mine: CityId,
    archer: UnitId,
    settler: UnitId,
    /// The enemy's walled capital, two tiles from the archer, with a garrison.
    enemy: CityId,
    guard: UnitId,
    /// Two towns of the empire at Peace: one Byzantium can buy, one it can't afford.
    town: CityId,
    dear: CityId,
}

const PEER: PlayerId = PlayerId(3);
const STRANGER: PlayerId = PlayerId(4);
/// Iron on a river, with an enemy on it.
const IRON: (i32, i32) = (8, 8);
/// Iron on a river, empty.
const DEPOSIT: (i32, i32) = (7, 5);
/// Low on the screen when the map stands on the capital.
const LOW: (i32, i32) = (5, 12);

fn showcase() -> Showcase {
    let mut setup = GameSetup::standard(1, [Faction::Byzantium, Faction::Switzerland]);
    setup.players[1].is_human = false;
    setup.players[STRANGER.0 as usize].faction = Faction::Rome;
    (setup.width, setup.height) = (24, 16);
    let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    let mine = city(&mut state, ME, at(4, 6));
    let enemy = city(&mut state, FOE, at(10, 6));
    city(&mut state, PEER, at(18, 3));
    let town = city(&mut state, PEER, at(4, 10));
    let dear = city(&mut state, PEER, at(7, 2));
    let far = city(&mut state, STRANGER, at(20, 13));
    // Byzantium's land reaches both towns.
    for (c, r) in [(4, 8), (5, 4), (6, 3)] {
        let t = state.map.get_mut(at(c, r)).unwrap();
        (t.owner, t.city) = (Some(ME), Some(mine));
    }
    let c = state.cities.get_mut(&enemy).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    c.population = 5;
    (c.walls_level, c.walls_damage, c.hp) = (1, 30, 150);
    state.cities.get_mut(&dear).unwrap().population = 9;
    state.players[0].gold = 200;
    let known = [
        legatum_core::TechId::IronWorking,
        legatum_core::TechId::Masonry,
    ];
    state.player_mut(ME).techs.extend(known);
    let guard = spawn_unit(&mut state, FOE, UnitKind::Spearman, at(10, 6));
    let foe = spawn_unit(&mut state, FOE, UnitKind::Spearman, at(IRON.0, IRON.1));
    state.units.get_mut(&foe).unwrap().hp = 70;
    let archer = spawn_unit(&mut state, ME, UnitKind::Archer, at(8, 6));
    let settler = spawn_unit(&mut state, ME, UnitKind::Settler, at(5, 7));
    // Someone to see each town.
    spawn_unit(&mut state, ME, UnitKind::Spearman, at(5, 8));
    spawn_unit(&mut state, ME, UnitKind::Spearman, at(6, 3));
    for (c, r) in [IRON, DEPOSIT] {
        let h = at(c, r);
        state.map.get_mut(h).unwrap().resource = Some(legatum_core::resources::Resource::Iron);
        state.map.set_river_edge(h, 0);
    }
    state.map.get_mut(at(LOW.0, LOW.1)).unwrap().terrain = Terrain::Hills;
    // A scout has been to the stranger's land and past the low tile, and gone home.
    let scout = spawn_unit(&mut state, ME, UnitKind::Scout, at(19, 13));
    legatum_core::visibility::update_explored(&mut state);
    state.units.get_mut(&scout).unwrap().pos = at(LOW.0, LOW.1);
    legatum_core::visibility::update_explored(&mut state);
    state.units.get_mut(&scout).unwrap().pos = at(3, 6);
    spawn_unit(&mut state, STRANGER, UnitKind::Spearman, at(20, 13));
    assert_eq!(state.cities[&far].owner, STRANGER);
    let teams = [ME, FOE, PEER, STRANGER].map(|p| state.team_of(p));
    let d = state.diplomacy.as_mut().unwrap();
    d.meet(teams[0], teams[1]);
    d.meet(teams[0], teams[2]);
    for r in &mut d.relations {
        if r.between(teams[0], teams[1]) {
            r.state = RelationState::War;
        }
    }
    legatum_core::visibility::update_explored(&mut state);
    // Seeing its land met the stranger: it stays unmet for its page.
    let contacts = &mut state.diplomacy.as_mut().unwrap().contacts;
    contacts.as_mut().unwrap().remove(&(teams[0], teams[3]));
    Showcase {
        state,
        mine,
        archer,
        settler,
        enemy,
        guard,
        town,
        dear,
    }
}

fn opened(state: &GameState) -> ClientSession {
    let mut save = serde_json::to_value(state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    call(&mut s, json!({"m": "deselect"}));
    s
}

/// The tour's save (`LEGATUM_WRITE_SAVE=1` writes it, after a change of the rules version or of `showcase`).
#[test]
fn the_tours_save_opens_and_has_what_its_pages_show() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves/look-cards.current.legatum");
    let game = showcase();
    if std::env::var_os("LEGATUM_WRITE_SAVE").is_some() {
        let mut save = serde_json::to_value(&game.state).unwrap();
        save["save_version"] = json!(legatum_core::RULES_VERSION);
        let envelope = json!({
            "client": "wasm", "format": "legatum-save", "game": save.to_string(), "names": ["Player 1"],
            "savedAt": "2026-12-23T00:00:00.000Z", "turn": game.state.turn, "version": 1,
        });
        std::fs::write(&path, envelope.to_string()).unwrap();
    }
    let text = std::fs::read_to_string(&path).unwrap();
    let envelope: Value = serde_json::from_str(&text).unwrap();
    let mut s = ClientSession::load(envelope["game"].as_str().unwrap()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    select(&mut s, game.archer);
    let snap = call(&mut s, json!({"m": "look_city", "city": game.enemy.0}));
    let look = &snap["look"]["city"];
    assert_eq!(look["attack"], "Attack", "{look}");
    assert!(
        look["walls"].is_object() && look["ink"].is_string(),
        "{look}"
    );
    assert_eq!(look["garrison"][0]["unit"], game.guard.0);
    assert_eq!(look["line"]["text"], "Original capital: hold it for 1 VP");
    // The numbers written in LookPages.swift.
    let pages = include_str!("../../../mobile/ios/screens/LookPages.swift");
    for (name, id) in [
        ("enemy", game.enemy.0),
        ("town", game.town.0),
        ("dear", game.dear.0),
        ("archer", game.archer.0),
    ] {
        assert!(
            pages.contains(&format!("let {name} = {id}\n")),
            "{name} = {id}"
        );
    }
    for (name, (c, r)) in [
        ("iron", IRON),
        ("deposit", DEPOSIT),
        ("low", LOW),
        ("stranger", (20, 13)),
    ] {
        let h = at(c, r);
        let want = format!("let {name} = [\"q\": {}, \"r\": {}]\n", h.q, h.r);
        assert!(pages.contains(&want), "{want}");
    }
}

/// The tour's save as the app opens it, then one of the tour's requests.
fn tour_look(q: i32, r: i32) -> Value {
    let text = include_str!("../../wasm/tests/fixtures/saves/look-cards.current.legatum");
    let envelope: Value = serde_json::from_str(text).unwrap();
    let mut s = ClientSession::load(envelope["game"].as_str().unwrap()).unwrap();
    call(&mut s, json!({"m": "deselect"}));
    call(&mut s, json!({"m": "look", "hex": {"q": q, "r": r}}))
}

/// `look-low` (LookPages.swift): the card low on the screen.
#[test]
fn the_tours_low_tile_opens() {
    let snap = tour_look(-1, 12);
    assert_eq!(snap["look"]["tile"]["name"], "Hills", "{}", snap["look"]);
}

/// `look-stranger` (LookPages.swift): fogged land of an empire not met.
#[test]
fn the_tours_unmet_land_opens() {
    let snap = tour_look(14, 13);
    let look = &snap["look"];
    let owner = &look["tile"]["owner"];
    assert_eq!(owner["text"], "An unknown empire", "{look}");
}

#[test]
fn an_empire_not_met_is_never_named() {
    let mut game = showcase();
    // Every card that names an owner: land with a deposit, a wonder, a goal city, and a unit in plain sight.
    let stranger_land = at(21, 13);
    game.state.map.get_mut(stranger_land).unwrap().resource =
        Some(legatum_core::resources::Resource::Iron);
    let near = at(6, 9);
    let scout = spawn_unit(&mut game.state, STRANGER, UnitKind::Spearman, near);
    let u = game.state.units.get_mut(&scout).unwrap();
    u.name = Some("Titus of Rome".into());
    legatum_core::visibility::update_explored(&mut game.state);
    let teams = [ME, STRANGER].map(|p| game.state.team_of(p));
    let contacts = &mut game.state.diplomacy.as_mut().unwrap().contacts;
    contacts.as_mut().unwrap().remove(&(teams[0], teams[1]));
    let far = game
        .state
        .cities
        .values()
        .find(|c| c.owner == STRANGER)
        .unwrap()
        .id;
    // A city's own name stands on the map.
    game.state.cities.get_mut(&far).unwrap().name = "Farhaven".into();
    let mut s = opened(&game.state);
    let mut said = String::new();
    let snap = hold(&mut s, stranger_land);
    let tile = &snap["look"]["tile"];
    assert_eq!(tile["owner"]["text"], "An unknown empire", "{tile}");
    assert!(tile["owner"]["faction"].is_null() && tile["owner"]["relation"].is_null());
    assert!(
        texts(&tile["about"]).contains("An unknown empire holds this deposit."),
        "{tile}"
    );
    said += &tile.to_string();
    let snap = hold(&mut s, at(20, 13));
    assert!(snap["look"]["tile"]["rows"][0]["faction"].is_null());
    said += &snap["look"]["tile"]["owner"].to_string();
    let snap = call(&mut s, json!({"m": "look_city", "city": far.0}));
    let look = &snap["look"]["city"];
    assert_eq!(look["owner"]["text"], "An unknown empire", "{look}");
    assert!(look["ink"].is_null() && look["diplomacy"].is_null());
    assert!(look["buy"].is_null() && look["declare_war"] == false);
    said += &look.to_string();
    let snap = hold(&mut s, near);
    let row = &snap["look"]["tile"]["here"][0];
    assert_eq!(row["name"], "Unknown Spearman");
    said += &snap["look"]["tile"].to_string();
    let snap = call(&mut s, json!({"m": "look_unit", "unit": scout.0}));
    assert_eq!(snap["look"]["unit"]["name"], "Spearman");
    assert_eq!(snap["look"]["unit"]["owner"]["text"], "An unknown empire");
    said += &snap["look"]["unit"].to_string();
    for word in ["Rome", "Roman", "Titus", "AI 3"] {
        assert!(!said.contains(word), "{word}: {said}");
    }
}

#[test]
fn a_settler_stays_in_hand_and_a_decision_puts_the_look_away() {
    let game = showcase();
    let mut s = opened(&game.state);
    select(&mut s, game.settler);
    let snap = tap(&mut s, at(4, 10));
    assert_eq!(
        snap["look"]["city"]["city"], game.town.0,
        "{}",
        snap["look"]
    );
    assert_eq!(snap["selected"]["id"], game.settler.0);
    // A tap elsewhere is the Settler's again, and the tray makes way for its forecast.
    let snap = tap(&mut s, at(6, 8));
    assert!(snap["preview"].is_object() && snap["look"]["city"].is_null());
    tap(&mut s, at(4, 10));
    let snap = call(&mut s, json!({"m": "close_look"}));
    assert_eq!(snap["selected"]["id"], game.settler.0);
    tap(&mut s, at(4, 10));
    let snap = call(&mut s, json!({"m": "next_decision"}));
    assert_eq!(
        snap["look"],
        json!({"tile": null, "city": null, "unit": null})
    );
    assert!(
        s.call(&json!({"m": "look_city", "city": game.mine.0}).to_string())
            .is_ok()
    );
}

#[test]
fn a_shot_that_cannot_be_made_is_not_offered_and_says_why() {
    let mut game = showcase();
    game.state.units.get_mut(&game.archer).unwrap().moves_left = 0;
    let mut s = opened(&game.state);
    select(&mut s, game.archer);
    let snap = call(&mut s, json!({"m": "look_city", "city": game.enemy.0}));
    let look = &snap["look"]["city"];
    assert!(look["attack"].is_null(), "{look}");
    // The line that matters most stays the capital's; a plain town says why there is no shot.
    assert_eq!(look["line"]["icon"], "capital");
    game.state
        .cities
        .get_mut(&game.enemy)
        .unwrap()
        .original_capital = false;
    game.state.cities.get_mut(&game.enemy).unwrap().is_capital = false;
    let mut s = opened(&game.state);
    select(&mut s, game.archer);
    let snap = call(&mut s, json!({"m": "look_city", "city": game.enemy.0}));
    assert_eq!(
        snap["look"]["city"]["line"]["text"],
        "Archer has no moves left. Fire next turn."
    );
}

#[test]
fn byzantiums_three_buttons() {
    let game = showcase();
    let mut s = opened(&game.state);
    let look = |s: &mut ClientSession, city: CityId| {
        call(s, json!({"m": "look_city", "city": city.0}))["look"]["city"].clone()
    };
    let town = look(&mut s, game.town);
    assert!(
        town["buy"]["reason"].is_null() && town["buy"]["never"] == false,
        "{town}"
    );
    let dear = look(&mut s, game.dear);
    let why = dear["buy"]["reason"].as_str().unwrap_or_default();
    assert!(why.starts_with("Needs "), "{dear}");
    assert_ne!(dear["line"]["text"], why, "said once, under the button");
    call(
        &mut s,
        json!({"m": "buy_city", "city": game.town.0, "on": true}),
    );
    let town = look(&mut s, game.town);
    assert_eq!(town["buy"]["queued"], true);
    assert!(
        town["line"]["text"]
            .as_str()
            .unwrap()
            .ends_with(" at turn end")
    );
}

#[test]
fn a_units_row_and_its_card_give_one_strength() {
    let mut game = showcase();
    game.state.units.get_mut(&game.guard).unwrap().xp = 60;
    let mut s = opened(&game.state);
    let snap = hold(&mut s, at(10, 6));
    let row = snap["look"]["tile"]["here"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["unit"] == game.guard.0)
        .cloned()
        .unwrap();
    let snap = call(&mut s, json!({"m": "look_unit", "unit": game.guard.0}));
    let unit = &snap["look"]["unit"];
    assert!(unit["rank"].is_string(), "{unit}");
    let tiles = unit["tiles"].as_array().unwrap();
    let strength = tiles.iter().find(|t| t["key"] == "strength").unwrap();
    let said = format!("strength {}", strength["value"].as_str().unwrap());
    let detail = row["detail"].as_str().unwrap();
    assert!(
        detail.split(" · ").any(|part| part == said),
        "{detail}: {said}"
    );
}

#[test]
fn an_attack_more_than_a_turn_away_is_a_move() {
    let mut game = showcase();
    // Two tiles off over hills: this turn's order only brings it next to the city.
    let spear = spawn_unit(&mut game.state, ME, UnitKind::Spearman, at(10, 4));
    for (c, r) in [(9, 5), (10, 5), (11, 5)] {
        game.state.map.get_mut(at(c, r)).unwrap().terrain = Terrain::Hills;
    }
    let mut s = opened(&game.state);
    select(&mut s, spear);
    let snap = call(&mut s, json!({"m": "look_city", "city": game.enemy.0}));
    assert_eq!(snap["look"]["city"]["attack"], "Move", "{}", snap["look"]);
    let snap = call(&mut s, json!({"m": "look_attack", "city": game.enemy.0}));
    assert!(snap["preview"].is_object(), "the first tap, not the order");
}

#[test]
fn after_the_game_a_tap_on_a_rival_city_opens_it() {
    let mut game = showcase();
    game.state.finished = true;
    let mut s = opened(&game.state);
    // The end covers the map until it is put away.
    while call(&mut s, json!({"m": "snapshot"}))["moment"].is_object() {
        call(&mut s, json!({"m": "dismiss_moment", "act": false}));
    }
    let snap = tap(&mut s, at(10, 6));
    let look = &snap["look"]["city"];
    assert_eq!(look["city"], game.enemy.0, "{}", snap["look"]);
    assert!(look["attack"].is_null() && look["declare_war"] == false);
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
    assert_eq!(tile["here"][0]["opens"], true);
    let city = tap(&mut s, at(10, 6))["look"]["city"].clone();
    has("LookCity", &city);
    has("LookBar", &city["health"]);
    let unit = tap(&mut s, at(10, 6))["look"]["unit"].clone();
    has("LookUnit", &unit);
}
