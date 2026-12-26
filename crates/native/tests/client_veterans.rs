//! Veterans and the Keshig on the native screens (`crates/native/src/unit_orders.rs`, `unit_page.rs`, `air.rs`),
//! driven through the session's JSON requests as the SwiftUI pages send them: a perk chosen on the unit page, a
//! veteran named, an aircraft's perks, name and Disband, each with its row in the queued strip, and the Keshig's
//! Ranged Attack orb.

use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{Aircraft, Map};
use legatum_core::{
    CityId, Faction, GameSetup, GameState, Hex, PlayerId, Terrain, UnitId, UnitKind, VeteranPerk,
};
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

mod press;
use press::press;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(2);

fn at(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

fn hex(h: Hex) -> Value {
    json!({"q": h.q, "r": h.r})
}

/// A 24 x 16 grassland game, Switzerland against the rest, staged by `build`, played from seat 0.
fn staged(war: bool, build: impl FnOnce(&mut GameState)) -> ClientSession {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
    setup.players[1].is_human = false;
    (setup.width, setup.height) = (24, 16);
    let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    if war {
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = legatum_core::diplomacy::RelationState::War;
        }
    }
    build(&mut state);
    legatum_core::visibility::update_explored(&mut state);
    let mut save = serde_json::to_value(&state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    s
}

fn call(s: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(
        s.call(&request.to_string())
            .unwrap_or_else(|e| panic!("{request}: {e}")),
    )
    .unwrap()
}

fn order(s: &mut ClientSession, what: &str) -> Value {
    let snap = call(s, json!({"m": "snapshot"}));
    call(s, press(&snap, what))
}

fn select(s: &mut ClientSession, unit: UnitId) -> Value {
    call(s, json!({"m": "select_unit", "unit": unit.0}))
}

fn orders_of(snap: &Value) -> Vec<Value> {
    snap["orders"].as_array().unwrap().clone()
}

fn city(state: &mut GameState, owner: PlayerId, pos: Hex) -> CityId {
    let settler = spawn_unit(state, owner, UnitKind::Settler, pos);
    legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).expect("a city")
}

fn plane(state: &mut GameState, kind: UnitKind, city: CityId, xp: u32) -> UnitId {
    let id = state.alloc_unit_id();
    state.aircraft.push(Aircraft {
        id,
        kind,
        city,
        hp: 100,
        xp,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    id
}

/// The orders given, as This turn lists them once no unit is selected.
fn given(s: &mut ClientSession) -> Vec<Value> {
    call(s, json!({"m": "deselect"}));
    let snap = call(s, json!({"m": "open_this_turn"}));
    let rows = snap["turn_list"]["page"]["orders"].as_array().unwrap();
    let rows = rows.clone();
    call(s, json!({"m": "close_page"}));
    rows
}

/// The row of an order given whose line is `line`.
fn strip_row(s: &mut ClientSession, line: &str) -> Value {
    let rows = given(s);
    let row = rows.iter().find(|r| r["line"] == line);
    row.unwrap_or_else(|| panic!("no {line:?} in {rows:?}"))
        .clone()
}

fn no_strip_row(s: &mut ClientSession, line: &str) {
    let rows = given(s);
    assert!(rows.iter().all(|r| r["line"] != line), "{rows:?}");
}

#[test]
fn a_perk_is_chosen_on_the_unit_page_and_keeps_its_row_until_cancelled() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        state.units.get_mut(&unit).unwrap().xp = 20;
    });
    select(&mut s, unit);
    order(&mut s, "put_off_promotion");
    let page = order(&mut s, "page")["unit_page"].clone();
    // The dock chooses the perk picked on the page, in the tray's word.
    assert_eq!(page["call"]["key"], "promote", "{page}");
    assert_eq!(page["call"]["label"], "Choose");
    assert_eq!(
        page["promotion_note"],
        "Free: it still acts. Kept when it upgrades."
    );
    let choices = page["choices"].as_array().unwrap().clone();
    assert_eq!(choices.len(), 2);
    let perk = choices[1]["perk"].clone();
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": unit.0, "perk": perk}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(
        orders_of(&snap).contains(&json!({"type": "PromoteUnit", "unit": unit.0, "perk": perk}))
    );
    // Given from the page, it puts the page away; the unit still has its order to give.
    assert!(snap["unit_page"].is_null());
    assert!(snap["selected"]["promotion"].is_null());

    let line = format!("Takes {} at turn end", choices[1]["name"].as_str().unwrap());
    let row = strip_row(&mut s, &line);
    assert_eq!(row["title"], "Spearman");
    assert_eq!(row["open"], json!({"m": "select_unit", "unit": unit.0}));
    let snap = call(&mut s, row["cancel"].clone());
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);
    no_strip_row(&mut s, &line);
    // Offered again.
    assert!(select(&mut s, unit)["selected"]["promotion"].is_object());
}

#[test]
fn a_veteran_at_level_3_is_named_from_its_page() {
    let (mut vet, mut young) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        // A rival lives on, so the turn ends with the game still going.
        city(state, FOE, at(18, 10));
        vet = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        young = spawn_unit(state, ME, UnitKind::Spearman, at(6, 4));
        let u = state.units.get_mut(&vet).unwrap();
        u.xp = 100;
        u.promotions = vec![
            VeteranPerk::Bulwark,
            VeteranPerk::HoldTheLine,
            VeteranPerk::Stalwart,
        ];
    });
    select(&mut s, young);
    let page = order(&mut s, "page")["unit_page"].clone();
    assert!(page["rename"].is_null(), "only a level 3 veteran: {page}");
    let snap = call(
        &mut s,
        json!({"m": "rename", "unit": young.0, "name": "Pikes"}),
    );
    assert_eq!(snap["notice"], "Only a veteran at level 3 can be named.");
    assert!(orders_of(&snap).is_empty());

    select(&mut s, vet);
    let page = order(&mut s, "page")["unit_page"].clone();
    let rename = &page["rename"];
    assert_eq!(rename["unit"], vet.0, "{page}");
    assert_eq!(rename["label"], "Name unit");
    assert_eq!(rename["name"], "");
    assert_eq!(rename["max"], 32);
    // Refused in a sentence, and nothing queued.
    for (typed, why) in [
        ("   ", "Type a name first."),
        (&*"x".repeat(33), "A name has at most 32 letters."),
    ] {
        let snap = call(&mut s, json!({"m": "rename", "unit": vet.0, "name": typed}));
        assert_eq!(snap["notice"], why);
        assert!(orders_of(&snap).is_empty());
    }
    // A free action: the page stays, with the new name, and the unit's order is still to give.
    let snap = call(
        &mut s,
        json!({"m": "rename", "unit": vet.0, "name": "  The   Iron Wall "}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "RenameUnit", "unit": vet.0, "name": "The Iron Wall"}))
    );
    let page = &snap["unit_page"];
    assert_eq!(page["name"], "The Iron Wall", "{page}");
    // A name of its own never loses it its picture.
    assert_eq!(page["art"], "units/spearman-256.png");
    assert!(
        page["kicker"].as_str().unwrap().starts_with("Spearman · "),
        "{page}"
    );
    assert_eq!(page["rename"]["label"], "Rename");
    assert_eq!(page["rename"]["name"], "The Iron Wall");
    assert!(
        snap["units_needing_orders"]
            .as_array()
            .unwrap()
            .contains(&json!(vet.0))
    );

    let row = strip_row(&mut s, "Named “The Iron Wall” at turn end");
    assert_eq!(row["title"], "Spearman");
    let snap = call(&mut s, row["cancel"].clone());
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);

    // The name takes when the turn ends.
    call(
        &mut s,
        json!({"m": "rename", "unit": vet.0, "name": "Old Guard"}),
    );
    let snap = call(&mut s, json!({"m": "end_turn"}));
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    select(&mut s, vet);
    let snap = order(&mut s, "page");
    let page = &snap["unit_page"];
    assert_eq!(page["name"], "Old Guard", "{snap}");
    // Its own name again takes nothing.
    let snap = call(
        &mut s,
        json!({"m": "rename", "unit": vet.0, "name": "Old Guard"}),
    );
    assert!(orders_of(&snap).iter().all(|o| o["type"] != "RenameUnit"));
}

#[test]
fn an_aircraft_chooses_its_perk_and_takes_a_name_on_its_page() {
    let (mut fighter, mut ace) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        let home = city(state, ME, at(4, 4));
        fighter = plane(state, UnitKind::Fighter, home, 20);
        ace = plane(state, UnitKind::Fighter, home, 100);
        let a = state.aircraft.iter_mut().find(|a| a.id == ace).unwrap();
        a.promotions = vec![
            VeteranPerk::Dogfighter,
            VeteranPerk::GroundCrew,
            VeteranPerk::Ace,
        ];
    });
    // A promotion waiting is a decision, as on the web's This turn.
    let snap = call(&mut s, json!({"m": "snapshot"}));
    assert!(
        snap["decisions"].to_string().contains("Fighter in "),
        "{}",
        snap["decisions"]
    );
    let page = call(&mut s, json!({"m": "open_air", "plane": fighter.0}))["air_page"].clone();
    let promotion = &page["promotion"];
    assert_eq!(
        promotion["note"], "Free: it still flies. Kept when it upgrades.",
        "{page}"
    );
    let choices = promotion["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 2);
    assert!(page["rename"].is_null(), "level 1: {page}");
    // Not on offer: refused.
    let snap = call(
        &mut s,
        json!({"m": "promote_aircraft", "plane": fighter.0, "perk": "Bulwark"}),
    );
    assert_eq!(snap["notice"], "That promotion is not on offer.");
    let perk = choices[0]["perk"].clone();
    let snap = call(
        &mut s,
        json!({"m": "promote_aircraft", "plane": fighter.0, "perk": perk}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(
        orders_of(&snap).contains(&json!({"type": "PromoteUnit", "unit": fighter.0, "perk": perk}))
    );
    // Free: the page stays, the perk is listed as chosen, and its one order is still free.
    let page = &snap["air_page"];
    assert!(page["promotion"].is_null(), "{page}");
    assert_eq!(page["perks"][0]["chosen_now"], true);
    assert_eq!(page["ordered"], false);
    let row = strip_row(
        &mut s,
        &format!("Takes {} at turn end", choices[0]["name"].as_str().unwrap()),
    );
    assert_eq!(row["open"], json!({"m": "open_air", "plane": fighter.0}));
    assert!(row["title"].as_str().unwrap().starts_with("Fighter in "));
    let snap = call(&mut s, row["cancel"].clone());
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);

    // The ace, at level 3, takes a name.
    let page = call(&mut s, json!({"m": "open_air", "plane": ace.0}))["air_page"].clone();
    assert_eq!(page["rename"]["label"], "Name it", "{page}");
    assert_eq!(page["perks"].as_array().unwrap().len(), 3);
    let snap = call(
        &mut s,
        json!({"m": "rename", "unit": ace.0, "name": "Red Kite"}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert_eq!(
        snap["air_page"]["name"], "Fighter",
        "the name takes at turn end"
    );
    assert_eq!(snap["air_page"]["rename"]["name"], "Red Kite");
    strip_row(&mut s, "Named “Red Kite” at turn end");
}

#[test]
fn an_aircraft_is_disbanded_from_its_page_and_kept_again() {
    let mut bomber = UnitId(0);
    let mut second = CityId(0);
    let mut s = staged(false, |state| {
        let home = city(state, ME, at(4, 4));
        second = city(state, ME, at(10, 8));
        city(state, FOE, at(18, 10));
        bomber = plane(state, UnitKind::Bomber, home, 0);
    });
    let page = call(&mut s, json!({"m": "open_air", "plane": bomber.0}))["air_page"].clone();
    let disband = &page["disband"];
    assert_eq!(
        disband["confirm"],
        "Disband this Bomber? It is gone for good."
    );
    assert_eq!(disband["frees"], "Frees a hangar slot and 1 Oil");
    assert_eq!(disband["on"], false);

    // A quick second tap disbands it still.
    call(
        &mut s,
        json!({"m": "disband_aircraft", "plane": bomber.0, "on": true}),
    );
    let snap = call(
        &mut s,
        json!({"m": "disband_aircraft", "plane": bomber.0, "on": true}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(orders_of(&snap).contains(&json!({"type": "DisbandUnit", "unit": bomber.0})));
    let page = &snap["air_page"];
    assert_eq!(page["ordered"], true, "{page}");
    assert_eq!(page["disband"]["on"], true);
    assert_eq!(page["status"], "Disbands at turn end");

    let row = strip_row(&mut s, "Disbands at turn end");
    assert!(
        row["title"].as_str().unwrap().starts_with("Bomber in "),
        "{row}"
    );
    assert_eq!(row["open"], json!({"m": "open_air", "plane": bomber.0}));
    let snap = call(&mut s, row["cancel"].clone());
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);

    // Asked again, then taken back from the page.
    call(
        &mut s,
        json!({"m": "disband_aircraft", "plane": bomber.0, "on": true}),
    );
    let back = json!({"m": "disband_aircraft", "plane": bomber.0, "on": false});
    call(&mut s, back.clone());
    let snap = call(&mut s, back);
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);

    // With another order given, Disband is refused rather than replacing it.
    call(&mut s, json!({"m": "open_air", "plane": bomber.0}));
    let snap = call(
        &mut s,
        json!({"m": "rebase", "plane": bomber.0, "to": second.0}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let snap = call(
        &mut s,
        json!({"m": "disband_aircraft", "plane": bomber.0, "on": true}),
    );
    assert_eq!(snap["notice"], "Cancel its order first.");
    let rebase = json!({"type": "Rebase", "plane": bomber.0, "to": second.0});
    assert_eq!(orders_of(&snap), vec![rebase]);
    call(&mut s, json!({"m": "cancel_air_order", "plane": bomber.0}));

    // Disbanded at the end of the turn.
    call(
        &mut s,
        json!({"m": "disband_aircraft", "plane": bomber.0, "on": true}),
    );
    let snap = call(&mut s, json!({"m": "end_turn"}));
    assert_eq!(snap["finished"], false);
    assert!(
        snap["aircraft"].as_array().is_none_or(|a| a.is_empty()),
        "{}",
        snap["aircraft"]
    );
}

/// A Mongol Keshig with Spearmen of a rival at War 1 and 2 tiles away.
fn keshig() -> (ClientSession, UnitId, Hex, Hex) {
    let mut keshig = UnitId(0);
    let (near, far) = (at(7, 6), at(8, 6));
    let s = staged(true, |state| {
        state.player_mut(ME).faction = Faction::Mongols;
        keshig = spawn_unit(state, ME, UnitKind::Cataphract, at(6, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, near);
        spawn_unit(state, FOE, UnitKind::Spearman, far);
    });
    (s, keshig, near, far)
}

#[test]
fn the_keshig_has_its_ranged_attack_orb_and_charges_on_a_tap() {
    let (mut s, keshig, near, far) = keshig();
    assert_eq!(at(6, 6).distance(far), 2);
    let snap = select(&mut s, keshig);
    let actions = snap["selected"]["actions"].as_array().unwrap();
    let aim = actions
        .iter()
        .find(|a| a["key"] == "aim")
        .unwrap_or_else(|| panic!("no Ranged Attack in {}", snap["selected"]));
    assert_eq!(aim["label"], "Ranged Attack");
    // Never the filled orb: a tap on an enemy charges, the order a Keshig is most often given.
    assert_eq!(aim["primary"], false);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(near)}));
    assert_eq!(snap["preview"]["ranged"], false, "{}", snap["preview"]);

    // The orb aims at the nearest target; a tap on another target in reach moves the aim; a second tap fires.
    let snap = order(&mut s, "aim");
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["preview"]);
    assert_eq!(snap["preview"]["to"], hex(near));
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(far)}));
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["preview"]);
    assert_eq!(snap["preview"]["to"], hex(far));
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(far)}));
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "RangedAttack", "unit": keshig.0, "target": hex(far)})),
        "{}",
        snap["orders"]
    );
    // Its orb then takes the shot back.
    select(&mut s, keshig);
    let snap = order(&mut s, "aim");
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);
}

#[test]
fn a_keshig_with_nothing_to_shoot_has_no_orb() {
    let mut keshig = UnitId(0);
    let mut s = staged(true, |state| {
        state.player_mut(ME).faction = Faction::Mongols;
        keshig = spawn_unit(state, ME, UnitKind::Cataphract, at(6, 6));
    });
    let snap = select(&mut s, keshig);
    let all = format!(
        "{}{}",
        snap["selected"]["actions"], snap["selected"]["more"]
    );
    assert!(!all.contains("\"aim\""), "{all}");
}

/// A unit held in a captured city can't be tapped on the map, so the turn button and This turn ask for its promotion
/// (#2805). Put off, it is still asked for, and either one opens the choice again.
#[test]
fn a_held_units_promotion_is_a_decision_the_turn_button_opens() {
    let (mut held, mut free) = (UnitId(0), UnitId(0));
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        city(state, FOE, at(18, 10));
        let taken = city(state, FOE, at(10, 8));
        let c = state.cities.get_mut(&taken).unwrap();
        c.owner = ME;
        c.occupied_from = Some(FOE);
        held = spawn_unit(state, ME, UnitKind::Spearman, at(10, 8));
        free = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        for id in [held, free] {
            state.units.get_mut(&id).unwrap().xp = 20;
        }
        legatum_core::rules::occupation::hold_locked_units(state);
    });
    let read = json!({"enabled": true, "seen": ["report", "howToWin"], "practice": {}});
    call(&mut s, json!({"m": "advisor_memory", "memory": read}));
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(at(10, 8))}));
    assert_ne!(snap["selected"]["id"], json!(held.0), "a tap skips it");
    let snap = call(&mut s, json!({"m": "deselect"}));
    let of = |snap: &Value, kind: &str| -> Vec<u64> {
        let list = snap["decisions"].as_array().unwrap();
        list.iter()
            .filter(|d| d["kind"] == kind)
            .map(|d| d["id"].as_u64().unwrap())
            .collect()
    };
    assert_eq!(
        of(&snap, "promotion"),
        [u64::from(held.0), u64::from(free.0)]
    );
    // The free one needs orders too, and counts once.
    assert!(of(&snap, "unit").is_empty(), "{}", snap["decisions"]);
    assert_eq!(snap["decisions"][0]["id"], json!(held.0));
    // The advisor names the turn button by what it reads.
    assert_eq!(snap["top"]["next"]["kicker"], "Promote");
    assert_eq!(snap["top"]["next"]["what"], "Spearman");
    assert_eq!(snap["advisor"]["id"], "promotion", "{}", snap["advisor"]);

    let snap = call(&mut s, json!({"m": "open_this_turn"}));
    let rows = snap["turn_list"]["page"]["needs"].as_array().unwrap();
    let subs: Vec<&Value> = rows
        .iter()
        .filter(|r| r["rest"] == "can be promoted")
        .map(|r| &r["sub"])
        .collect();
    assert_eq!(subs.len(), 2, "{rows:?}");
    assert!(!subs[0].as_str().unwrap().contains("Needs orders"));
    assert!(subs[1].as_str().unwrap().starts_with("Needs orders · "));

    let snap = call(&mut s, json!({"m": "next_decision"}));
    assert_eq!(snap["selected"]["id"], json!(held.0));
    assert_eq!(snap["selected"]["promotion"]["open"], json!(true));
    assert_eq!(
        snap["selected"]["promotion"]["note"],
        "Free. Kept when it upgrades."
    );
    let snap = order(&mut s, "put_off_promotion");
    assert_eq!(snap["selected"]["promotion"]["open"], json!(false));
    let snap = call(&mut s, json!({"m": "next_decision"}));
    assert_eq!(snap["selected"]["promotion"]["open"], json!(true));

    let perk = snap["selected"]["promotion"]["choices"][0]["perk"].clone();
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": held.0, "perk": perk}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert_eq!(of(&snap, "promotion"), [u64::from(free.0)]);
    // One promotion chosen, the lesson is not repeated for the next.
    let snap = call(&mut s, json!({"m": "deselect"}));
    assert_ne!(snap["advisor"]["id"], "promotion");
    // With its promotion chosen, the free unit still asks for its orders.
    let perk =
        call(&mut s, json!({"m": "next_decision"}))["selected"]["promotion"]["choices"][0]["perk"]
            .clone();
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": free.0, "perk": perk}),
    );
    assert_eq!(of(&snap, "unit"), [u64::from(free.0)]);
    let snap = call(&mut s, json!({"m": "end_turn"}));
    let seen = snap["advisor_memory"]["seen"].as_array().unwrap();
    assert!(seen.contains(&json!("promotion")), "{seen:?}");
}
