//! The unit orders the native screens give beyond moving (`crates/native/src/unit_orders.rs`), each driven through
//! the session's JSON requests on a small staged game, as the SwiftUI tray sends them: promote a veteran, upgrade,
//! disband, heal, pillage, raze a captured city, a ranged shot and auto-fire from a city, auto-explore, a route with
//! stops, and the Declare War prompt when a unit attacks an empire at Peace.

use legatum_core::diplomacy::{RelationState, SecurityTreaty};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::{
    CityId, Faction, GameSetup, GameState, Hex, ImprovementKind, PlayerId, TechId, Terrain, UnitId,
    UnitKind,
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
            r.state = RelationState::War;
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

/// The keys of the tray's buttons, and of the orders More opens the unit page for.
fn keys(snap: &Value, list: &str) -> Vec<String> {
    snap["selected"][list]
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .map(|a| a["key"].as_str().unwrap().to_string())
        .collect()
}

fn action<'a>(snap: &'a Value, key: &str) -> &'a Value {
    ["actions", "more"]
        .iter()
        .flat_map(|list| snap["selected"][*list].as_array().into_iter().flatten())
        .find(|a| a["key"] == key)
        .unwrap_or_else(|| panic!("no {key} in {}", snap["selected"]))
}

fn orders_of(snap: &Value) -> Vec<Value> {
    snap["orders"].as_array().unwrap().clone()
}

fn has_order(snap: &Value, kind: &str) -> bool {
    orders_of(snap).iter().any(|o| o["type"] == kind)
}

/// A city of `owner` on `pos` (its tiles claimed).
fn city(state: &mut GameState, owner: PlayerId, pos: Hex) -> CityId {
    let settler = spawn_unit(state, owner, UnitKind::Settler, pos);
    legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).expect("a city")
}

#[test]
fn a_veteran_is_promoted_from_its_tray_and_still_acts() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        state.units.get_mut(&unit).unwrap().xp = 20;
    });
    let snap = select(&mut s, unit);
    let promotion = &snap["selected"]["promotion"];
    assert_eq!(promotion["open"], true, "{}", snap["selected"]);
    let choices = promotion["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 2);
    assert!(!choices[0]["summary"].as_str().unwrap().is_empty());
    assert_eq!(
        promotion["note"],
        "Free: it still acts. Kept when it upgrades."
    );

    // Put off: Promote is one of the buttons and brings it back.
    let snap = order(&mut s, "put_off_promotion");
    assert_eq!(snap["selected"]["promotion"]["open"], false);
    assert!(keys(&snap, "actions").contains(&"show_promotion".to_string()));
    let snap = order(&mut s, "show_promotion");
    assert_eq!(snap["selected"]["promotion"]["open"], true);

    let perk = choices[0]["perk"].clone();
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": unit.0, "perk": perk}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(
        orders_of(&snap).contains(&json!({"type": "PromoteUnit", "unit": unit.0, "perk": perk}))
    );
    assert!(snap["selected"]["promotion"].is_null());
    // Free: the unit still waits for its order this turn.
    assert!(
        snap["units_needing_orders"]
            .as_array()
            .unwrap()
            .contains(&json!(unit.0))
    );
    // A perk that is not on offer is refused.
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": unit.0, "perk": "Ace"}),
    );
    assert!(snap["notice"].is_string());
}

#[test]
fn upgrade_costs_gold_and_says_why_when_it_cannot() {
    let mut archer = UnitId(0);
    let mut away = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        archer = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        away = spawn_unit(state, ME, UnitKind::Spearman, at(16, 10));
        // An improved Iron deposit at home: the Phalangite's Iron.
        let mine = state.map.get_mut(at(4, 4).neighbors()[3]).unwrap();
        mine.resource = Some(legatum_core::resources::Resource::Iron);
        mine.improved = true;
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
    });
    let snap = select(&mut s, archer);
    let upgrade = action(&snap, "upgrade");
    assert!(upgrade["why"].is_null(), "{upgrade}");
    assert!(upgrade["sub"].as_str().unwrap().ends_with(" Gold"));
    assert!(keys(&snap, "actions").contains(&"upgrade".to_string()));
    let snap = order(&mut s, "upgrade");
    assert!(has_order(&snap, "UpgradeUnit"), "{}", snap["notice"]);
    assert_eq!(action(&snap, "upgrade")["on"], true);
    assert!(
        snap["selected"]["status"]
            .as_str()
            .unwrap()
            .starts_with("Upgrades to ")
    );
    // A second tap takes it back.
    let snap = order(&mut s, "upgrade");
    assert!(!has_order(&snap, "UpgradeUnit"));

    // Outside your land: in More, greyed, with the core's reason.
    let snap = select(&mut s, away);
    let upgrade = action(&snap, "upgrade");
    assert!(keys(&snap, "more").contains(&"upgrade".to_string()));
    assert_eq!(upgrade["why"], "Not in your territory", "{upgrade}");
    assert!(upgrade["why_full"].is_string());
    let snap = order(&mut s, "upgrade");
    assert!(!has_order(&snap, "UpgradeUnit"));
    assert!(snap["notice"].is_string());
}

#[test]
fn more_opens_the_unit_page_and_its_upgrade_goes_back_to_the_tray() {
    let mut home = UnitId(0);
    let mut away = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        home = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        away = spawn_unit(state, ME, UnitKind::Spearman, at(16, 10));
        let mine = state.map.get_mut(at(4, 4).neighbors()[3]).unwrap();
        mine.resource = Some(legatum_core::resources::Resource::Iron);
        mine.improved = true;
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
    });
    assert!(select(&mut s, home)["unit_page"].is_null());
    let snap = order(&mut s, "page");
    let page = &snap["unit_page"];
    assert_eq!(page["name"], "Spearman");
    assert_eq!(page["kicker"], "Melee line · Ancient era");
    let tiles: Vec<_> = page["tiles"].as_array().unwrap().iter().collect();
    assert_eq!(tiles[0]["key"], "strength");
    assert_eq!(tiles[0]["icon"], "fortify");
    assert_eq!(page["art"], "units/spearman-256.png");
    assert_eq!(snap["selected"]["art"], page["art"]);
    let upgrade = &page["upgrade"];
    assert!(upgrade["why"].is_null(), "{upgrade}");
    // The price is the sum of its steps.
    let steps = upgrade["steps"].as_array().unwrap();
    let total: i64 = steps.iter().map(|p| p["amount"].as_i64().unwrap()).sum();
    assert_eq!(upgrade["price"], format!("{total} Gold"));
    assert_eq!(upgrade["uses"], "Uses 1 Iron");
    assert_eq!(page["call"]["key"], "upgrade");
    // The call is not listed again; what did not fit the tray is.
    let listed = |page: &Value| -> Vec<String> {
        page["orders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["key"].as_str().unwrap().into())
            .collect()
    };
    assert_eq!(listed(page), ["explore", "disband"]);

    // Upgrading puts the page away: the tray shows the order, pressed.
    let snap = order(&mut s, "upgrade");
    assert!(has_order(&snap, "UpgradeUnit"), "{}", snap["notice"]);
    assert!(snap["unit_page"].is_null());
    assert_eq!(action(&snap, "upgrade")["on"], true);
    // Opened again, it says so and asks nothing.
    let page = order(&mut s, "page")["unit_page"].clone();
    assert_eq!(page["upgrade"]["queued"], true);
    assert!(page["call"].is_null());
    // Put down, the unit's order keeps its row over the turn button, with its cancel.
    let strip = call(&mut s, json!({"m": "deselect"}))["economy"]["strip"].to_string();
    assert!(strip.contains("Upgrades to "), "{strip}");
    select(&mut s, home);
    order(&mut s, "page");
    // Put away, the unit is still in hand.
    let snap = call(&mut s, json!({"m": "close_page"}));
    assert!(snap["unit_page"].is_null());
    assert_eq!(snap["selected"]["id"], home.0);

    // Away from home the page says why; the refused order leaves it open.
    select(&mut s, away);
    let page = order(&mut s, "page")["unit_page"].clone();
    assert_eq!(
        page["upgrade"]["why"],
        "Units upgrade only in your territory."
    );
    let rows = page["orders"].as_array().unwrap();
    let siege = rows.iter().find(|a| a["key"] == "siege").unwrap();
    assert_eq!(
        siege["why_full"],
        "Siege can be added only in your territory."
    );
    assert_eq!(
        siege["sub"],
        "Full damage to Walls up to level I · Uses 1 Iron"
    );
    assert!(page["call"].is_null());
    // Said in the upgrade's own words above, so it is no row.
    assert!(!listed(&page).contains(&"upgrade".to_string()));
    assert!(listed(&page).contains(&"disband".to_string()));
    let snap = order(&mut s, "upgrade");
    assert!(snap["notice"].is_string());
    assert!(snap["unit_page"].is_object());
    // Selecting another unit puts it away.
    assert!(select(&mut s, home)["unit_page"].is_null());
}

/// The card shows the price, so the page gives the order too while the dock answers the promotion.
#[test]
fn an_upgrade_waits_beside_a_promotion_on_the_unit_page() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        state.units.get_mut(&unit).unwrap().xp = 20;
        let mine = state.map.get_mut(at(4, 4).neighbors()[3]).unwrap();
        mine.resource = Some(legatum_core::resources::Resource::Iron);
        mine.improved = true;
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
    });
    select(&mut s, unit);
    let page = order(&mut s, "page")["unit_page"].clone();
    assert_eq!(page["call"]["key"], "promote");
    let rows = page["orders"].as_array().unwrap();
    let upgrade: Vec<_> = rows.iter().filter(|o| o["key"] == "upgrade").collect();
    assert_eq!(upgrade.len(), 1, "{page}");
    assert_eq!(upgrade[0]["sub"], page["upgrade"]["price"]);
    let snap = order(&mut s, "upgrade");
    assert!(has_order(&snap, "UpgradeUnit"), "{}", snap["notice"]);
}

/// Upgrade and Siege short of the same Iron: the card says it in full, Siege's row in short.
#[test]
fn a_missing_supply_is_explained_once_on_the_unit_page() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
    });
    select(&mut s, unit);
    let page = order(&mut s, "page")["unit_page"].clone();
    let why = "Needs 1 Iron, and you have none. Bring an Iron deposit inside your borders.";
    assert_eq!(page["upgrade"]["why"], why);
    assert!(page["upgrade"]["uses"].is_null());
    let rows = page["orders"].as_array().unwrap();
    let siege = rows.iter().find(|a| a["key"] == "siege").unwrap();
    assert_eq!(siege["why_full"], "Needs 1 Iron.");
    assert_eq!(siege["sub"], "Full damage to Walls up to level I");
}

/// The same with all the Iron in use: neither the count nor the builds that hold some are repeated here.
#[test]
fn a_supply_all_in_use_is_explained_shortly_on_the_unit_page() {
    use legatum_core::ProductionItem;
    use legatum_core::resources::{Resource, shortage};
    for held in [false, true] {
        let mut unit = UnitId(0);
        let mut core = String::new();
        let mut s = staged(false, |state| {
            let home = city(state, ME, at(4, 4));
            unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
            for col in 6..10 {
                spawn_unit(state, ME, UnitKind::Phalangite, at(col, 8));
            }
            let mine = state.map.get_mut(at(4, 4).neighbors()[3]).unwrap();
            mine.resource = Some(Resource::Iron);
            mine.improved = true;
            if held {
                state.cities.get_mut(&home).unwrap().producing = Some(ProductionItem::Unit {
                    unit: UnitKind::Phalangite,
                });
            }
            let p = state.player_mut(ME);
            p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
            p.gold = 500;
            core = shortage(state, ME, Resource::Iron, None).expect("no Iron to spare");
        });
        assert!(core.starts_with("No Iron to spare: all "), "{core}");
        assert_eq!(core.contains(" held for "), held, "{core}");
        select(&mut s, unit);
        let page = order(&mut s, "page")["unit_page"].clone();
        let why = "No Iron to spare. Bring another Iron deposit inside your borders, or build a Mine on one.";
        assert_eq!(page["upgrade"]["why"], why, "{core}");
        let rows = page["orders"].as_array().unwrap();
        let siege = rows.iter().find(|a| a["key"] == "siege").unwrap();
        assert_eq!(siege["why_full"], "No spare Iron.");
    }
}

#[test]
fn explore_from_the_unit_page_moves_on_and_keeps_its_row() {
    let mut first = UnitId(0);
    let mut next = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        first = spawn_unit(state, ME, UnitKind::Spearman, at(6, 4));
        next = spawn_unit(state, ME, UnitKind::Spearman, at(8, 8));
    });
    select(&mut s, first);
    assert!(order(&mut s, "page")["unit_page"].is_object());
    let snap = order(&mut s, "explore");
    assert!(has_order(&snap, "SetAutomation"), "{}", snap["notice"]);
    assert!(snap["unit_page"].is_null());
    assert_eq!(snap["selected"]["id"], next.0);
    let strip = snap["economy"]["strip"].as_array().unwrap();
    let row = strip
        .iter()
        .find(|r| r["line"] == "Explores on its own")
        .unwrap_or_else(|| panic!("no row in {strip:?}"));
    assert_eq!(row["cancel"], json!({"m": "cancel_order", "unit": first.0}));
}

#[test]
fn the_unit_page_names_what_the_upgrade_still_needs() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(4, 4));
    });
    select(&mut s, unit);
    let page = order(&mut s, "page")["unit_page"].clone();
    assert!(page["upgrade"]["price"].is_null());
    let why = page["upgrade"]["why"].as_str().unwrap();
    assert_eq!(why, "Needs Mathematics.");
    assert!(page["city"]["name"].is_string());
}

#[test]
fn the_unit_page_lists_promotions_held_and_on_offer() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        state.units.get_mut(&unit).unwrap().xp = 20;
    });
    select(&mut s, unit);
    order(&mut s, "put_off_promotion");
    let page = order(&mut s, "page")["unit_page"].clone();
    assert_eq!(page["rank"], "Level 1 · +10% strength");
    let strength = &page["tiles"][0];
    let parts = strength["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2, "{strength}");
    let sum: i64 = parts.iter().map(|p| p["amount"].as_i64().unwrap()).sum();
    assert_eq!(strength["value"], sum.to_string());
    let choices = page["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 2);
    // The page chooses it too (the dock's Choose takes the perk picked there), as the tray does.
    assert_eq!(page["call"]["key"], "promote");
    let snap = order(&mut s, "show_promotion");
    assert!(snap["unit_page"].is_null());
    assert_eq!(snap["selected"]["promotion"]["open"], true);
    call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": unit.0, "perk": choices[0]["perk"]}),
    );
    let page = order(&mut s, "page")["unit_page"].clone();
    assert_eq!(page["perks"][0]["name"], choices[0]["name"]);
    assert_eq!(page["perks"][0]["chosen_now"], true);
    assert!(page["choices"].as_array().unwrap().is_empty());
}

#[test]
fn disband_is_in_more_and_asks_first() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
    });
    let snap = select(&mut s, unit);
    assert!(keys(&snap, "more").contains(&"disband".to_string()));
    let disband = action(&snap, "disband");
    assert!(
        disband["confirm"]
            .as_str()
            .unwrap()
            .contains("gone for good")
    );
    let snap = order(&mut s, "disband");
    assert!(has_order(&snap, "DisbandUnit"));
    assert_eq!(snap["selected"]["status"], "Disbands when you end the turn");
    // Once ordered it stays on the tray, pressed, with no question and no saving under it; a tap takes it back.
    assert!(keys(&snap, "actions").contains(&"disband".to_string()));
    let disband = action(&snap, "disband");
    assert_eq!(disband["label"], "Disband");
    assert_eq!(disband["on"], true);
    assert!(disband["confirm"].is_null() && disband["sub"].is_null());
    // Its pressed orb takes it back, so there is no Cancel order beside it.
    assert!(!keys(&snap, "actions").contains(&"cancel".to_string()));
    let snap = order(&mut s, "disband");
    assert!(!has_order(&snap, "DisbandUnit"));
    // With another order queued, Disband is still offered, says what it replaces, and replaces it.
    order(&mut s, "sleep");
    let snap = select(&mut s, unit);
    assert!(has_order(&snap, "SleepUnit"));
    assert!(keys(&snap, "more").contains(&"disband".to_string()));
    assert_eq!(
        action(&snap, "disband")["confirm"],
        "Disband this Spearman? It is gone for good. Replaces its Fortify order."
    );
    let snap = order(&mut s, "disband");
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let mine: Vec<_> = snap["orders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["unit"] == unit.0)
        .collect();
    assert_eq!(mine, [&json!({"type": "DisbandUnit", "unit": unit.0})]);
    let snap = call(&mut s, json!({"m": "end_turn"}));
    assert!(
        snap["units_needing_orders"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u != unit.0)
    );
}

/// A Scout sleeps rather than fortifies, and its Disband question names its order the way its orb does.
#[test]
fn a_sleeping_scouts_disband_names_its_sleep_order() {
    let mut scout = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        scout = spawn_unit(state, ME, UnitKind::Scout, at(5, 4));
    });
    let snap = select(&mut s, scout);
    assert_eq!(action(&snap, "sleep")["label"], "Sleep");
    order(&mut s, "sleep");
    let snap = select(&mut s, scout);
    assert!(has_order(&snap, "SleepUnit"));
    assert_eq!(
        action(&snap, "disband")["confirm"],
        "Disband this Scout? It is gone for good. Replaces its Sleep order."
    );
}

#[test]
fn heal_rests_until_healed_and_is_refused_at_full_health() {
    let (mut hurt, mut fit) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        hurt = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        state.units.get_mut(&hurt).unwrap().hp = 40;
        fit = spawn_unit(state, ME, UnitKind::Spearman, at(3, 4));
    });
    let snap = select(&mut s, fit);
    assert!(!keys(&snap, "actions").contains(&"heal".to_string()));
    let snap = order(&mut s, "heal");
    assert!(snap["notice"].as_str().unwrap().contains("full health"));

    let snap = select(&mut s, hurt);
    let heal = action(&snap, "heal");
    assert!(
        heal["sub"].as_str().unwrap().starts_with("Full in "),
        "{heal}"
    );
    assert!(heal["why_full"].as_str().unwrap().starts_with("Heals "));
    let snap = order(&mut s, "heal");
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "SleepUnit", "unit": hurt.0, "until_healed": true}))
    );
}

#[test]
fn pillage_pays_what_its_button_says() {
    let mut unit = UnitId(0);
    let mut s = staged(true, |state| {
        city(state, FOE, at(12, 8));
        let tile = at(12, 8).neighbors()[0];
        let t = state.map.get_mut(tile).unwrap();
        assert_eq!(t.owner, Some(FOE));
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
        unit = spawn_unit(state, ME, UnitKind::Spearman, tile);
        state.units.get_mut(&unit).unwrap().hp = 60;
    });
    let snap = select(&mut s, unit);
    let pillage = action(&snap, "pillage");
    assert!(pillage["why"].is_null(), "{pillage}");
    assert_eq!(pillage["sub"], "+40 health");
    let snap = twice(&mut s, &press(&snap, "pillage"));
    assert!(has_order(&snap, "Pillage"), "{}", snap["notice"]);
    assert_eq!(
        snap["selected"]["status"],
        "Pillages this tile when you end the turn"
    );
    let snap = twice(&mut s, &press(&snap, "pillage"));
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);
}

#[test]
fn a_captured_city_can_be_razed_from_its_page() {
    let mut taken = CityId(0);
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        city(state, FOE, at(18, 4));
        taken = city(state, FOE, at(12, 10));
        state.cities.get_mut(&taken).unwrap().owner = ME;
    });
    let snap = call(&mut s, json!({"m": "open_city", "city": taken.0}));
    let raze = &snap["raze"];
    assert_eq!(raze["city"], taken.0);
    assert_eq!(raze["step"], "off");
    assert_eq!(raze["captured_this_turn"], false);
    assert!(raze["status"].is_null());
    assert_eq!(
        raze["rule"],
        "A razed city loses 1 population a turn and you gain 10 Gold for each. At 0 population it is gone."
    );
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "raze", "city": taken.0, "razing": true}),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert_eq!(snap["raze"]["step"], "starting");
    assert!(orders_of(&snap).contains(&json!({"type": "Raze", "city": taken.0, "razing": true})));
    // Asking for what it already does takes the order back.
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "raze", "city": taken.0, "razing": false}),
    );
    assert_eq!(snap["raze"]["step"], "off");
    assert!(!has_order(&snap, "Raze"));
    // Your own founded city has no raze toggle.
    let own = snap["cities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] != taken.0)
        .unwrap()["id"]
        .clone();
    let snap = call(&mut s, json!({"m": "open_city", "city": own}));
    assert!(snap["raze"].is_null());
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "raze", "city": own, "razing": true}),
    );
    assert_eq!(snap["notice"], "Only a city you captured can be razed.");
}

#[test]
fn an_archer_fires_on_a_tap_and_auto_fires_from_its_city() {
    let (mut archer, mut foe) = (UnitId(0), UnitId(0));
    let mut s = staged(true, |state| {
        city(state, ME, at(6, 6));
        archer = spawn_unit(state, ME, UnitKind::Archer, at(6, 6));
        foe = spawn_unit(state, FOE, UnitKind::Spearman, at(8, 6));
    });
    let target = at(8, 6);
    // Ranged Attack is the tray's first orb, filled, and aims at the target in reach.
    let snap = select(&mut s, archer);
    let first = &snap["selected"]["actions"][0];
    assert_eq!(first["key"], "aim", "{}", snap["selected"]);
    assert_eq!(first["label"], "Ranged Attack");
    assert_eq!(first["primary"], true);
    let snap = order(&mut s, "aim");
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["notice"]);
    assert_eq!(snap["preview"]["to"], hex(target));
    call(&mut s, json!({"m": "deselect"}));
    select(&mut s, archer);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let preview = &snap["preview"];
    assert_eq!(preview["ranged"], true, "{snap}");
    assert_eq!(preview["attack"], true);
    assert!(preview["forecast"].is_object());
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "RangedAttack", "unit": archer.0, "target": hex(target)})),
        "{}",
        snap["notice"]
    );
    let _ = foe;

    let snap = select(&mut s, archer);
    assert_eq!(snap["selected"]["status"], "Fires when you end the turn");
    let auto = action(&snap, "auto_fire");
    assert_eq!(auto["label"], "Auto-fire");
    let snap = order(&mut s, "auto_fire");
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "SetAutoFire", "unit": archer.0, "enabled": true}))
    );
    let snap = select(&mut s, archer);
    assert_eq!(action(&snap, "auto_fire")["label"], "Stop auto-fire");
}

#[test]
fn a_scout_explores_on_its_own_when_the_turn_ends() {
    let mut scout = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        // A rival with a city, or the game ends with this turn.
        city(state, FOE, at(18, 12));
        scout = spawn_unit(state, ME, UnitKind::Scout, at(5, 5));
    });
    let snap = select(&mut s, scout);
    assert_eq!(action(&snap, "explore")["label"], "Explore");
    let snap = order(&mut s, "explore");
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "SetAutomation", "unit": scout.0, "automation": "Explore"}))
    );
    assert!(
        !snap["units_needing_orders"]
            .as_array()
            .unwrap()
            .contains(&json!(scout.0))
    );
    let before = at(5, 5);
    let snap = call(&mut s, json!({"m": "end_turn"}));
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let snap = select(&mut s, scout);
    assert_ne!(
        snap["selected"]["pos"],
        hex(before),
        "the scout moved on its own"
    );
    assert_eq!(snap["selected"]["status"], "Explores on its own");
    assert_eq!(action(&snap, "explore")["label"], "Stop exploring");
    let snap = order(&mut s, "explore");
    assert!(
        snap["units_needing_orders"]
            .as_array()
            .unwrap()
            .contains(&json!(scout.0))
    );
}

#[test]
fn a_route_takes_stops() {
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(5, 5));
    });
    select(&mut s, unit);
    // No route yet: Add a stop says how to start one.
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "stops", "unit": unit.0, "on": true}),
    );
    assert!(snap["notice"].as_str().unwrap().contains("route"));
    let first = at(7, 5);
    call(&mut s, json!({"m": "tap", "hex": hex(first)}));
    let snap = order(&mut s, "confirm");
    assert!(has_order(&snap, "MoveUnitPath") || has_order(&snap, "MoveUnit"));
    let snap = select(&mut s, unit);
    assert_eq!(action(&snap, "stops")["label"], "Add a stop");
    let snap = call(
        &mut s,
        json!({"m": "unit_order", "do": "stops", "unit": unit.0, "on": true}),
    );
    assert_eq!(snap["selected"]["adding_stops"], true);
    let second = at(6, 7);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(second)}));
    let route = orders_of(&snap)
        .into_iter()
        .find(|o| o["type"] == "MoveUnitPath")
        .unwrap_or_else(|| panic!("{}", snap["orders"]));
    assert_eq!(route["stop_on_block"], true);
    assert_eq!(route["to"], hex(second));
    let path = route["path"].as_array().unwrap();
    assert!(
        path.contains(&hex(first)),
        "the route passes the first stop"
    );
    assert_eq!(snap["selected"]["status"], "Follows its route with stops");
    assert_eq!(snap["selected"]["adding_stops"], true);
    // A tap on the route's end finishes.
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(second)}));
    assert_eq!(snap["selected"]["adding_stops"], false);
}

/// A game where War is declared now (at Peace, no guarantee left), next turn (allied: leaving takes a turn), or not
/// at all (`Guarded`: the Peace guarantee lasts another turn).
#[derive(PartialEq)]
enum Ties {
    Peace,
    Allied,
    Guarded,
}

fn at_peace(ties: Ties, attacker: UnitKind, from: Hex) -> (ClientSession, UnitId, Hex) {
    let mut unit = UnitId(0);
    let s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, attacker, from);
        spawn_unit(state, FOE, UnitKind::Spearman, at(11, 6));
        let until = if ties == Ties::Guarded {
            state.turn + 1
        } else {
            0
        };
        let pair = [state.team_of(ME), state.team_of(FOE)];
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.guarantee_until = until;
            if ties == Ties::Allied && pair.contains(&r.a) && pair.contains(&r.b) {
                r.state = RelationState::Alliance;
                r.security = Some(SecurityTreaty {
                    id: 1,
                    started_turn: 0,
                    protected_until: 0,
                    coalition_target: None,
                });
            }
        }
    });
    (s, unit, at(11, 6))
}

#[test]
fn attacking_an_empire_at_peace_asks_to_declare_war() {
    let (mut s, unit, target) = at_peace(Ties::Peace, UnitKind::Spearman, at(10, 6));
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let prompt = &snap["war_prompt"];
    assert!(prompt.is_object(), "{snap}");
    assert!(prompt["empire"].is_string());
    // Keep the Peace: nothing is queued.
    let snap = order(&mut s, "keep_peace");
    assert!(snap["war_prompt"].is_null());
    assert!(orders_of(&snap).is_empty());
    // Ask again, and declare.
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let prompt = snap["war_prompt"].clone();
    if let Some(why) = prompt["blocked"].as_str() {
        panic!("War is blocked: {why}");
    }
    // War starts now: the attack goes with the declaration, and the page shows the fight.
    assert_eq!(prompt["confirm"], "Declare War and attack");
    assert_eq!(
        prompt["attack"],
        "War starts now. Your Spearman attacks their Spearman this turn."
    );
    assert!(prompt["forecast"].is_object(), "{prompt}");
    assert!(prompt["lines"].is_array());
    assert!(prompt["replaces"].is_null());
    let snap = order(&mut s, "declare_war");
    assert!(snap["war_prompt"].is_null());
    assert!(has_order(&snap, "DeclareWar"), "{}", snap["notice"]);
    assert!(
        orders_of(&snap).contains(&json!({"type": "MoveUnit", "unit": unit.0, "to": hex(target)})),
        "{}",
        snap["orders"]
    );
    let snap = select(&mut s, unit);
    let status = snap["selected"]["status"].as_str().unwrap();
    assert!(
        status.starts_with("Attacks ")
            && status.ends_with("’s Spearman when you end the turn · Declaring War"),
        "{status}"
    );
    // The race shows the declaration through the diplomacy path, with its cancel.
    let race = call(&mut s, json!({"m": "open_rivals"}));
    assert!(
        race.to_string().contains("Declaring War"),
        "{}",
        race["rivals"]
    );
    call(&mut s, json!({"m": "close_rivals"}));
    // With War queued, a tap on them attacks with no second prompt.
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    assert!(snap["war_prompt"].is_null());
}

#[test]
fn war_next_turn_queues_no_melee_attack_and_says_to_attack_then() {
    let (mut s, unit, target) = at_peace(Ties::Allied, UnitKind::Spearman, at(10, 6));
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let prompt = snap["war_prompt"].clone();
    assert!(prompt["blocked"].is_null(), "{prompt}");
    assert_eq!(
        prompt["attack"],
        "War starts next turn. Order your Spearman to attack then."
    );
    assert_eq!(prompt["confirm"], "Declare War");
    assert!(prompt["forecast"].is_null());
    let snap = order(&mut s, "declare_war");
    assert!(has_order(&snap, "DeclareWar"), "{}", snap["notice"]);
    assert!(!has_order(&snap, "MoveUnit"), "{}", snap["orders"]);
}

#[test]
fn war_next_turn_queues_no_shot_and_says_to_fire_then() {
    let (mut s, unit, target) = at_peace(Ties::Allied, UnitKind::Archer, at(9, 6));
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let prompt = snap["war_prompt"].clone();
    assert!(prompt["blocked"].is_null(), "{prompt}");
    assert_eq!(
        prompt["attack"],
        "War starts next turn. Order your Archer to fire then."
    );
    assert_eq!(prompt["confirm"], "Declare War");
    let snap = order(&mut s, "declare_war");
    assert!(has_order(&snap, "DeclareWar"), "{}", snap["notice"]);
    assert!(!has_order(&snap, "RangedAttack"), "{}", snap["orders"]);
}

#[test]
fn a_ranged_war_now_fires_with_the_declaration() {
    let (mut s, unit, target) = at_peace(Ties::Peace, UnitKind::Archer, at(9, 6));
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let prompt = snap["war_prompt"].clone();
    assert_eq!(
        prompt["attack"],
        "War starts now. Your Archer fires on their Spearman this turn."
    );
    assert_eq!(prompt["confirm"], "Declare War and fire");
    let snap = order(&mut s, "declare_war");
    assert!(
        orders_of(&snap)
            .contains(&json!({"type": "RangedAttack", "unit": unit.0, "target": hex(target)})),
        "{}",
        snap["orders"]
    );
}

#[test]
fn war_that_cannot_be_declared_says_why_and_queues_nothing() {
    let (mut s, unit, target) = at_peace(Ties::Guarded, UnitKind::Spearman, at(10, 6));
    select(&mut s, unit);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let prompt = snap["war_prompt"].clone();
    let blocked = prompt["blocked"].as_str().expect("a reason");
    assert!(
        blocked.starts_with("Peace with ") && blocked.ends_with('.'),
        "{blocked}"
    );
    assert!(prompt["attack"].is_null() && prompt["forecast"].is_null());
    let snap = order(&mut s, "declare_war");
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);
}

#[test]
fn a_founder_has_found_city_as_its_filled_orb() {
    let mut settler = UnitId(0);
    let mut s = staged(false, |state| {
        settler = spawn_unit(state, ME, UnitKind::Settler, at(8, 8));
    });
    let snap = select(&mut s, settler);
    let first = &snap["selected"]["actions"][0];
    assert_eq!(first["key"], "found", "{}", snap["selected"]);
    assert_eq!(first["label"], "Found city");
    assert_eq!(first["primary"], true);
    assert!(snap["selected"]["actions"].as_array().unwrap().len() <= 4);
}

#[test]
fn a_finished_game_selects_no_unit() {
    let (settler, home) = (Hex::from_offset(12, 4), Hex::from_offset(4, 4));
    let mut s = staged(true, |state| {
        city(state, ME, home);
        spawn_unit(state, ME, UnitKind::Spearman, home);
        spawn_unit(state, ME, UnitKind::Settler, settler);
        state.finished = true;
    });
    call(&mut s, json!({ "m": "dismiss_moment" }));
    // No tray and no forecast: a tap on a Settler, then beside it, offers nothing.
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(settler)}));
    assert!(snap["selected"].is_null(), "{}", snap["selected"]);
    let snap = call(
        &mut s,
        json!({"m": "tap", "hex": hex(Hex::from_offset(13, 4))}),
    );
    assert!(snap["preview"].is_null(), "{}", snap["preview"]);
    // A garrison never takes the tap from its city.
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(home)}));
    assert_eq!(snap["selected"]["kind"], "city", "{}", snap["selected"]);
}

#[test]
fn a_blocked_founder_says_why_in_short_on_the_orb_and_in_full_above() {
    let mut settler = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(8, 8));
        settler = spawn_unit(state, ME, UnitKind::Settler, at(9, 8));
    });
    let snap = select(&mut s, settler);
    let found = action(&snap, "found");
    assert_eq!(found["why"], "Too close", "{found}");
    assert_eq!(found["primary"], false);
    let full = found["why_full"].as_str().unwrap();
    assert_eq!(snap["selected"]["status"], full);
}

/// Any Roman melee unit can found a city, and the advisor may still say "Tap Fortify" (#2431).
#[test]
fn a_roman_melee_unit_keeps_fortify_beside_found_city() {
    let (mut soldier, mut settler) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        state.player_mut(ME).faction = Faction::Rome;
        soldier = spawn_unit(state, ME, UnitKind::Spearman, at(8, 8));
        settler = spawn_unit(state, ME, UnitKind::Settler, at(12, 8));
    });
    let snap = select(&mut s, soldier);
    let shown = keys(&snap, "actions");
    for key in ["found", "sleep", "skip"] {
        assert!(shown.iter().any(|k| k == key), "no {key} in {shown:?}");
    }
    assert_eq!(action(&snap, "sleep")["label"], "Fortify");
    let snap = order(&mut s, "sleep");
    assert!(has_order(&snap, "SleepUnit"), "{}", snap["orders"]);
    // The order given, the tray moves on to the Settler.
    assert_eq!(snap["selected"]["id"], settler.0);
    assert!(!keys(&snap, "actions").contains(&"sleep".to_string()));
    let snap = select(&mut s, soldier);
    assert_eq!(action(&snap, "sleep")["on"], true);
}

/// A wounded Roman soldier cannot found: the orders it can give keep their places and the dashed Found city goes to More.
#[test]
fn a_blocked_found_city_never_takes_a_roman_soldiers_other_orders() {
    let (mut soldier, mut settler) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        state.player_mut(ME).faction = Faction::Rome;
        soldier = spawn_unit(state, ME, UnitKind::Spearman, at(8, 8));
        state.units.get_mut(&soldier).unwrap().hp = 50;
        // A Settler too close to a city.
        city(state, ME, at(12, 8));
        settler = spawn_unit(state, ME, UnitKind::Settler, at(13, 8));
    });
    let snap = select(&mut s, soldier);
    assert_eq!(keys(&snap, "actions"), ["heal", "explore", "sleep", "skip"]);
    assert!(keys(&snap, "more").contains(&"found".to_string()));
    // The unit page says why.
    let page = order(&mut s, "page")["unit_page"].clone();
    let found = page["orders"].as_array().unwrap();
    let found = found.iter().find(|o| o["key"] == "found").unwrap();
    let why = found["why_full"].as_str().unwrap();
    assert!(why.ends_with('.'), "{found}");
    // Once, under its own name: the line at the top is only for what the unit was told.
    assert_eq!(page.to_string().matches(why).count(), 1, "{page}");
    assert!(page["status"].is_null());
    // In the tray (nothing else to do there), it is on the page all the same.
    let snap = select(&mut s, settler);
    assert!(keys(&snap, "actions").contains(&"found".to_string()));
    let page = order(&mut s, "page")["unit_page"].clone();
    let rows = page["orders"].as_array().unwrap();
    assert!(rows.iter().any(|o| o["key"] == "found"), "{page}");
}

/// Orders the map does not draw keep a row over the turn button once their unit is put down: a tap selects the unit,
/// and the × takes the order back whatever is selected.
#[test]
fn queued_unit_orders_leave_a_trace_with_its_own_cancel() {
    let mut units = [UnitId(0); 5];
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        city(state, FOE, at(12, 8));
        let farm = at(12, 8).neighbors()[0];
        let t = state.map.get_mut(farm).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
        let mine = state.map.get_mut(at(4, 4).neighbors()[3]).unwrap();
        mine.resource = Some(legatum_core::resources::Resource::Iron);
        mine.improved = true;
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
        units = [
            spawn_unit(state, ME, UnitKind::Spearman, at(5, 4)),
            spawn_unit(state, ME, UnitKind::Spearman, farm),
            spawn_unit(state, ME, UnitKind::Archer, at(4, 4)),
            spawn_unit(state, ME, UnitKind::Scout, at(5, 5)),
            spawn_unit(state, ME, UnitKind::Spearman, at(3, 4)),
        ];
        state.units.get_mut(&units[1]).unwrap().hp = 60;
        state.units.get_mut(&units[4]).unwrap().hp = 40;
    });
    for (unit, what, kind, title, line, cancel) in [
        (
            units[0],
            "upgrade",
            "UpgradeUnit",
            "Spearman",
            "Upgrades to Phalangite at turn end",
            "Cancel upgrading Spearman",
        ),
        (
            units[0],
            "disband",
            "DisbandUnit",
            "Spearman",
            "Disbands at turn end",
            "Cancel disbanding Spearman",
        ),
        (
            units[1],
            "pillage",
            "Pillage",
            "Spearman",
            "Pillages at turn end",
            "Cancel pillaging with Spearman",
        ),
        (
            units[2],
            "auto_fire",
            "SetAutoFire",
            "Archer",
            "Fires from its city each turn",
            "Cancel auto-fire for Archer",
        ),
        (
            units[3],
            "explore",
            "SetAutomation",
            "Scout",
            "Explores on its own",
            "Cancel exploring with Scout",
        ),
        (
            units[4],
            "heal",
            "SleepUnit",
            "Spearman",
            "Rests until healed",
            "Cancel healing Spearman",
        ),
    ] {
        select(&mut s, unit);
        let snap = order(&mut s, what);
        assert!(has_order(&snap, kind), "{what}: {}", snap["notice"]);
        let snap = call(&mut s, json!({"m": "deselect"}));
        let strip = snap["economy"]["strip"].as_array().unwrap();
        assert_eq!(strip.len(), 1, "{what}: {strip:?}");
        let row = strip[0].clone();
        assert_eq!(row["title"], title);
        assert_eq!(row["line"], line);
        assert_eq!(row["cancel_label"], cancel);
        let snap = call(&mut s, row["open"].clone());
        assert_eq!(snap["selected"]["id"], unit.0, "a tap selects the unit");
        call(&mut s, json!({"m": "deselect"}));
        let snap = call(&mut s, row["cancel"].clone());
        assert!(!has_order(&snap, kind), "{what}: the × takes it back");
        assert!(snap["economy"]["strip"].as_array().unwrap().is_empty());
    }

    // Several fold into one row that counts orders, whose list holds every one.
    for (unit, what) in [
        (units[0], "disband"),
        (units[1], "pillage"),
        (units[4], "heal"),
    ] {
        select(&mut s, unit);
        order(&mut s, what);
    }
    let snap = call(&mut s, json!({"m": "deselect"}));
    let strip = snap["economy"]["strip"].as_array().unwrap();
    assert_eq!(strip.len(), 2);
    assert_eq!(strip[1]["title"], "2 more orders at turn end");
    let snap = call(&mut s, strip[1]["open"].clone());
    let rows = snap["economy"]["queued"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    // The × on the last row closes the list, and the next order does not bring it back.
    for row in rows {
        call(&mut s, row["cancel"].clone());
    }
    select(&mut s, units[4]);
    let snap = order(&mut s, "heal");
    assert!(snap["economy"]["queued"].is_null());
    // A tap in the list goes to the unit on the map.
    let snap = call(&mut s, json!({"m": "open_queued"}));
    let rows = snap["economy"]["queued"]["rows"].as_array().unwrap();
    let snap = call(&mut s, rows[0]["open"].clone());
    assert!(snap["economy"]["queued"].is_null(), "the list closes");
}

/// The tray names the order by the web's `canUnitFortify`: a Scout or a unit at sea sleeps.
#[test]
fn a_scout_and_a_unit_at_sea_show_sleep() {
    let (mut scout, mut afloat) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        scout = spawn_unit(state, ME, UnitKind::Scout, at(8, 8));
        state.map.get_mut(at(12, 8)).unwrap().terrain = Terrain::Coast;
        afloat = spawn_unit(state, ME, UnitKind::Spearman, at(12, 8));
    });
    for unit in [scout, afloat] {
        let snap = select(&mut s, unit);
        assert_eq!(
            action(&snap, "sleep")["label"],
            "Sleep",
            "{}",
            snap["selected"]
        );
    }
}

/// The keys a Swift snapshot struct cannot decode without: its `let` fields that are not optional.
fn swift_needs(source: &str, name: &str) -> Vec<String> {
    let start = source
        .find(&format!("struct {name}: Decodable"))
        .unwrap_or_else(|| panic!("no struct {name}"));
    let body = &source[start..];
    let body = &body[..body.find("\n}").unwrap()];
    let keys: Vec<String> = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix("let ")?.split_once(": "))
        .filter(|(_, kind)| !kind.ends_with('?'))
        .map(|(key, _)| {
            key.chars()
                .flat_map(|c| {
                    let gap = c.is_uppercase().then_some('_');
                    gap.into_iter().chain(c.to_lowercase())
                })
                .collect()
        })
        .collect();
    assert!(!keys.is_empty(), "{name} has no fields");
    keys
}

/// One missing key makes the phone refuse the whole snapshot ("The game stopped working.").
#[test]
fn the_unit_page_has_every_key_its_swift_structs_need() {
    const PAGE: &str = include_str!(
        "../../../mobile/ios/App/LegatumEngine/Sources/LegatumEngine/NativeUnitPage.swift"
    );
    const ORDERS: &str = include_str!(
        "../../../mobile/ios/App/LegatumEngine/Sources/LegatumEngine/UnitOrders.swift"
    );
    const CITY: &str = include_str!(
        "../../../mobile/ios/App/LegatumEngine/Sources/LegatumEngine/NativeCity.swift"
    );
    let has = |source: &str, name: &str, value: &Value| {
        for key in swift_needs(source, name) {
            let field = &value[key.as_str()];
            assert!(!field.is_null(), "{name} needs {key}: {value}");
        }
    };
    let mut unit = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        unit = spawn_unit(state, ME, UnitKind::Spearman, at(4, 4));
        state.units.get_mut(&unit).unwrap().xp = 20;
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
    });
    select(&mut s, unit);
    let offered = order(&mut s, "page")["unit_page"].clone();
    has(PAGE, "UnitPageSnapshot", &offered);
    has(PAGE, "UnitPageTile", &offered["tiles"][0]);
    has(CITY, "YieldPart", &offered["tiles"][0]["parts"][0]);
    has(PAGE, "UnitPageClass", &offered["class_rule"]);
    has(PAGE, "UnitPageUpgrade", &offered["upgrade"]);
    has(PAGE, "UnitPageCity", &offered["city"]);
    has(ORDERS, "UnitOrderPerk", &offered["choices"][0]);
    has(ORDERS, "UnitOrderAction", &offered["call"]);
    has(ORDERS, "UnitOrderAction", &offered["orders"][0]);
    let perk = offered["choices"][0]["perk"].clone();
    call(
        &mut s,
        json!({"m": "unit_order", "do": "promote", "unit": unit.0, "perk": perk}),
    );
    let held = order(&mut s, "page")["unit_page"].clone();
    has(PAGE, "UnitPagePerk", &held["perks"][0]);
}

#[test]
fn a_second_tap_on_the_selected_units_tile_goes_on_to_its_city() {
    let (mut home, mut spearman) = (CityId(0), UnitId(0));
    let mut s = staged(false, |state| {
        home = city(state, ME, at(6, 6));
        spearman = spawn_unit(state, ME, UnitKind::Spearman, at(6, 6));
    });
    // The first tap takes the unit standing there, the next goes on to the city (the web's `tileCycle`).
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(at(6, 6))}));
    assert_eq!(snap["selected"]["kind"], "unit", "{}", snap["selected"]);
    assert_eq!(snap["selected"]["id"], spearman.0);
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(at(6, 6))}));
    assert_eq!(snap["selected"]["kind"], "city", "{}", snap["selected"]);
    assert_eq!(snap["selected"]["id"], home.0);
    assert!(snap["preview"].is_null(), "{}", snap["preview"]);
}

/// Send `request` twice, as a quick second tap does: the second changes nothing and says nothing.
fn twice(s: &mut ClientSession, request: &Value) -> Value {
    let once = call(s, request.clone());
    let again = call(s, request.clone());
    for part in ["orders", "place", "war_prompt"] {
        assert_eq!(again[part], once[part], "{request}: {part}");
    }
    assert!(again["notice"].is_null(), "{request}: {}", again["notice"]);
    again
}

/// Every order of a unit names it and the state it wants: a second tap neither takes the order back nor gives it to
/// the unit selected next.
#[test]
fn an_order_sent_twice_is_given_once() {
    let (mut spear, mut scout, mut archer, mut settler, mut hurt) =
        (UnitId(0), UnitId(0), UnitId(0), UnitId(0), UnitId(0));
    let mut s = staged(true, |state| {
        city(state, ME, at(4, 4));
        archer = spawn_unit(state, ME, UnitKind::Archer, at(4, 4));
        spear = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        scout = spawn_unit(state, ME, UnitKind::Scout, at(3, 4));
        hurt = spawn_unit(state, ME, UnitKind::Spearman, at(4, 5));
        state.units.get_mut(&hurt).unwrap().hp = 40;
        settler = spawn_unit(state, ME, UnitKind::Settler, at(12, 10));
        spawn_unit(state, FOE, UnitKind::Spearman, at(6, 4));
        let mine = state.map.get_mut(at(4, 4).neighbors()[3]).unwrap();
        mine.resource = Some(legatum_core::resources::Resource::Iron);
        mine.improved = true;
        let p = state.player_mut(ME);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.gold = 500;
    });
    for (unit, what, kind) in [
        (spear, "skip", "SkipUnit"),
        (spear, "sleep", "SleepUnit"),
        (spear, "upgrade", "UpgradeUnit"),
        (spear, "disband", "DisbandUnit"),
        (hurt, "heal", "SleepUnit"),
        (scout, "explore", "SetAutomation"),
        (archer, "auto_fire", "SetAutoFire"),
        (settler, "found", "FoundCity"),
    ] {
        let snap = select(&mut s, unit);
        let snap = twice(&mut s, &press(&snap, what));
        assert_eq!(orders_of(&snap).len(), 1, "{what}: {}", snap["orders"]);
        assert!(has_order(&snap, kind), "{what}: {}", snap["orders"]);
        // Pressed again on purpose, it is taken back, once.
        let snap = select(&mut s, unit);
        let back = press(&snap, what);
        assert_eq!(back["on"], false, "{what}");
        let snap = twice(&mut s, &back);
        // Auto-fire's stop is an order of its own.
        if what != "auto_fire" && what != "explore" {
            assert!(orders_of(&snap).is_empty(), "{what}: {}", snap["orders"]);
        }
        call(&mut s, json!({"m": "cancel_order", "unit": unit.0}));
    }
    // The orb aims once, and a stop is added once.
    let snap = select(&mut s, archer);
    let snap = twice(&mut s, &press(&snap, "aim"));
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["preview"]);
    assert!(orders_of(&snap).is_empty());
    // An order for a unit that is not the one selected does nothing.
    select(&mut s, spear);
    for request in [
        json!({"m": "skip", "unit": archer.0, "on": true}),
        json!({"m": "unit_order", "unit": archer.0, "do": "disband", "on": true}),
    ] {
        assert!(orders_of(&twice(&mut s, &request)).is_empty(), "{request}");
    }
}

/// Move, Attack and Ranged Attack order the preview on screen, once.
#[test]
fn confirm_orders_only_the_preview_on_screen() {
    let (mut spear, mut other) = (UnitId(0), UnitId(0));
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        spear = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
        other = spawn_unit(state, ME, UnitKind::Spearman, at(9, 9));
    });
    select(&mut s, spear);
    let shown = call(&mut s, json!({"m": "tap", "hex": hex(at(6, 4))}));
    let confirm = press(&shown, "confirm");
    // The preview moved on before the tap arrived: it stays, and nothing is ordered.
    let snap = call(&mut s, json!({"m": "tap", "hex": hex(at(5, 5))}));
    assert_ne!(snap["place"], shown["place"]);
    let snap = twice(&mut s, &confirm);
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);
    assert_eq!(snap["preview"]["to"], hex(at(5, 5)));
    let snap = twice(&mut s, &press(&snap, "confirm"));
    assert_eq!(orders_of(&snap).len(), 1, "{}", snap["orders"]);
    assert_eq!(
        snap["selected"]["id"], other.0,
        "the next unit has no order"
    );
}

/// While the screen settles, a tap on the map previews but never orders.
#[test]
fn a_map_tap_gives_no_order_while_the_screen_settles() {
    let mut spear = UnitId(0);
    let mut s = staged(false, |state| {
        city(state, ME, at(4, 4));
        spear = spawn_unit(state, ME, UnitKind::Spearman, at(5, 4));
    });
    select(&mut s, spear);
    let tap = |settling: bool| json!({"m": "tap", "hex": hex(at(6, 4)), "settling": settling});
    let shown = call(&mut s, tap(true));
    assert_eq!(shown["preview"]["to"], hex(at(6, 4)));
    let snap = call(&mut s, tap(true));
    assert!(orders_of(&snap).is_empty(), "{}", snap["orders"]);
    assert_eq!(snap["preview"]["to"], hex(at(6, 4)));
    let snap = call(&mut s, tap(false));
    assert_eq!(orders_of(&snap).len(), 1, "{}", snap["orders"]);
}

/// Declare War answers the prompt on screen, once.
#[test]
fn declare_war_answers_only_the_prompt_on_screen() {
    let (mut s, unit, target) = at_peace(Ties::Peace, UnitKind::Spearman, at(10, 6));
    select(&mut s, unit);
    let shown = call(&mut s, json!({"m": "tap", "hex": hex(target)}));
    let declare = press(&shown, "declare_war");
    let mut stale = declare.clone();
    stale["target"] = hex(at(1, 1));
    let snap = twice(&mut s, &stale);
    assert!(snap["war_prompt"].is_object() && orders_of(&snap).is_empty());
    let snap = twice(&mut s, &declare);
    assert!(snap["war_prompt"].is_null());
    assert_eq!(orders_of(&snap).len(), 2, "{}", snap["orders"]);
}
