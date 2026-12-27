//! The map's lenses played only through the native screens' session requests, the way the SwiftUI map tools do
//! (`crates/native/src/lens.rs`, `NativeMapTools.swift`).

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

fn call(session: &mut ClientSession, request: Value) -> Value {
    let snapshot = session
        .call(&request.to_string())
        .unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::to_value(snapshot).unwrap()
}

const ZOOM_SCOUT: &str =
    include_str!("../../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
/// The player's Spearman waiting for orders in the save, and its Scout.
const SPEARMAN: u64 = 3;
const SCOUT: u64 = 2;

fn load(save: &str) -> ClientSession {
    ClientSession::load(save).expect("the save loads")
}

/// The save with its Spearman turned into a Settler, so a founder waits for orders.
fn with_settler(save: &str) -> ClientSession {
    let mut envelope: Value = serde_json::from_str(save).unwrap();
    let mut game: Value = serde_json::from_str(envelope["game"].as_str().unwrap()).unwrap();
    game["units"][SPEARMAN.to_string()]["kind"] = json!("Settler");
    envelope["game"] = json!(game.to_string());
    load(&envelope.to_string())
}

#[test]
fn the_air_lens_marks_only_friendly_fighter_coverage() {
    let mut session = load(include_str!(
        "../../wasm/tests/fixtures/saves/p892-sea-rect-t141-air.current.legatum"
    ));
    assert!(session.marks().coverage.is_empty());
    let snapshot = call(&mut session, json!({"m":"set_lens", "lens":"air"}));
    assert_eq!(snapshot["lens"]["has_fighters"], true);
    let marks = session.marks();
    assert!(marks.settle.is_empty());
    assert!(!marks.coverage.is_empty());
    assert!(
        marks
            .coverage
            .iter()
            .all(|(hex, count)| *count == 1 && hex.distance(legatum_core::Hex::new(9, 23)) <= 5)
    );
    call(&mut session, json!({"m":"set_lens", "lens":"default"}));
    assert!(session.marks().coverage.is_empty());
}

#[test]
fn the_settle_lens_ranks_the_best_sites_and_marks_them_on_the_map() {
    let mut session = load(ZOOM_SCOUT);
    let s = call(&mut session, json!({ "m": "snapshot" }));
    assert_eq!(s["lens"]["lens"], "default");
    assert!(s["lens"]["best"].as_array().unwrap().is_empty());
    // The World map button's VoiceOver actions go to the capital and any city under attack.
    assert!(s["world"]["capital"]["name"].is_string(), "{}", s["world"]);
    assert!(s["world"]["alarms"].is_array());
    assert!(
        session.marks().settle.is_empty(),
        "no tint under the Default lens"
    );

    let s = call(&mut session, json!({ "m": "set_lens", "lens": "settle" }));
    assert_eq!(s["lens"]["lens"], "settle");
    assert_eq!(
        s["lens"]["from_capital"], true,
        "no founder: scored from the capital"
    );
    let best = s["lens"]["best"].as_array().unwrap();
    assert_eq!(best.len(), 3, "{best:?}");
    for (i, b) in best.iter().enumerate() {
        assert_eq!(b["rank"], i as u64 + 1);
    }
    let marks = session.marks().settle;
    assert!(marks.len() > best.len(), "the Settle lens tints every site");
    let ranked = marks.iter().filter(|m| m.rank.is_some()).count();
    assert_eq!(ranked, best.len(), "the ranked rings are the sheet's sites");

    let s = call(&mut session, json!({ "m": "set_lens", "lens": "default" }));
    assert_eq!(s["lens"]["lens"], "default");
    assert!(session.marks().settle.is_empty());
}

#[test]
fn a_selected_founder_brings_the_settle_lens_until_another_unit_is_taken_up() {
    let mut session = with_settler(ZOOM_SCOUT);
    let s = call(
        &mut session,
        json!({ "m": "select_unit", "unit": SPEARMAN }),
    );
    assert_eq!(s["selected"]["unit"], "Settler");
    assert_eq!(
        s["lens"]["lens"], "settle",
        "a founder brings the Settle lens"
    );
    assert_eq!(s["lens"]["from_capital"], false);
    assert_eq!(s["lens"]["founder"], "Settler");
    assert!(!s["lens"]["best"].as_array().unwrap().is_empty());

    // Turned off for this founder, it stays off while it is in hand.
    let s = call(&mut session, json!({ "m": "set_lens", "lens": "default" }));
    assert_eq!(s["lens"]["lens"], "default");
    let s = call(&mut session, json!({ "m": "snapshot" }));
    assert_eq!(s["lens"]["lens"], "default");

    // Another unit taken up ends the founder's own choice; taken up again, the founder brings Settle again.
    let s = call(&mut session, json!({ "m": "select_unit", "unit": SCOUT }));
    assert_eq!(s["lens"]["lens"], "default");
    let s = call(
        &mut session,
        json!({ "m": "select_unit", "unit": SPEARMAN }),
    );
    assert_eq!(s["lens"]["lens"], "settle");
}

const SIEGE: &str =
    include_str!("../../wasm/tests/fixtures/saves/siege-constantinople.current.legatum");
const LISTS_LONG: &str = include_str!("../../wasm/tests/fixtures/saves/lists-long.current.legatum");
const ALLIANCE_LOOP: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum");
const LOOK_CARDS: &str = include_str!("../../wasm/tests/fixtures/saves/look-cards.current.legatum");

#[test]
fn settle_lens_stays_on_for_campaign_offer_promotion_forecast_and_look_surfaces() {
    // Campaign member card (siege-constantinople: units 25, 32 against Constantinople, city 5; select unit 32 which
    // has no pending promotion so CampaignCardView is not shadowed by UnitOrderPromotionTray).
    let mut siege = load(SIEGE);
    call(&mut siege, json!({ "m": "set_lens", "lens": "settle" }));
    call(
        &mut siege,
        json!({ "m": "set_campaign", "units": [25, 32], "city": 5 }),
    );
    let s = call(&mut siege, json!({ "m": "select_unit", "unit": 32 }));
    assert_eq!(s["lens"]["lens"], "settle");
    assert_eq!(s["campaign"]["member"], true);
    assert_ne!(
        s["selected"]["promotion"]["open"],
        json!(true),
        "a pending promotion would shadow CampaignCardView"
    );
    assert!(!siege.marks().settle.is_empty());

    // Forecast strip (siege-constantinople: unit 16 tapping (15, 17)).
    let mut forecast = load(SIEGE);
    call(&mut forecast, json!({ "m": "set_lens", "lens": "settle" }));
    call(&mut forecast, json!({ "m": "select_unit", "unit": 16 }));
    let s = call(
        &mut forecast,
        json!({ "m": "tap", "hex": { "q": 15, "r": 17 } }),
    );
    assert_eq!(s["lens"]["lens"], "settle");
    assert!(s["preview"]["forecast"]["them"].is_object());
    assert!(!forecast.marks().settle.is_empty());

    // Campaign offer (lists-long, turn 140: send 3 combat units toward hostile Essen (13, 16)).
    let mut offer = load(LISTS_LONG);
    call(&mut offer, json!({ "m": "set_lens", "lens": "settle" }));
    // Ordinary Close without a pending offer emits no sheet cue (header X falls back to select; quiet redraws are silent).
    call(&mut offer, json!({ "m": "open_rivals" }));
    let ordinary_close = call(&mut offer, json!({ "m": "close_rivals" }));
    assert!(ordinary_close["campaign_offer"].is_null());
    assert!(
        ordinary_close["feel"].is_null(),
        "ordinary close without offer must not emit sheet"
    );
    let mut third = Value::Null;
    for unit in [153, 155, 157] {
        call(&mut offer, json!({ "m": "select_unit", "unit": unit }));
        let p = call(
            &mut offer,
            json!({ "m": "tap", "hex": { "q": 13, "r": 16 } }),
        );
        assert!(p["preview"].is_object(), "unit {unit}: {}", p["notice"]);
        third = call(
            &mut offer,
            json!({ "m": "confirm", "unit": unit, "target": { "q": 13, "r": 16 }, "ranged": false }),
        );
    }
    // The 3rd attack confirm opens the campaign offer plate, but order feedback keeps priority (one cue per action).
    assert!(
        third["campaign_offer"].is_object(),
        "no offer on 3rd confirm: {}",
        third["notice"]
    );
    assert_eq!(third["feel"], "commit");
    // An unchanged redraw does not re-fire the sheet cue.
    let s = call(&mut offer, json!({ "m": "snapshot" }));
    assert_eq!(s["lens"]["lens"], "settle");
    assert!(s["campaign_offer"].is_object(), "no offer: {}", s["notice"]);
    assert!(s["feel"].is_null(), "unchanged redraw must not emit feel");
    assert!(!offer.marks().settle.is_empty());
    // Revealing the campaign offer plate standalone (with no order change) plays the sheet cue once.
    call(&mut offer, json!({ "m": "open_rivals" }));
    let revealed = call(&mut offer, json!({ "m": "close_rivals" }));
    assert!(revealed["campaign_offer"].is_object());
    assert_eq!(revealed["feel"], "sheet");
    assert!(call(&mut offer, json!({ "m": "snapshot" }))["feel"].is_null());

    // Promotion chooser (p892-alliance-loop-t20: first promotion decision).
    let mut promo = load(ALLIANCE_LOOP);
    call(&mut promo, json!({ "m": "set_lens", "lens": "settle" }));
    let s = call(&mut promo, json!({ "m": "snapshot" }));
    let promo_unit = s["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["kind"] == "promotion")
        .expect("a promotion waiting in alliance-loop")["id"]
        .as_u64()
        .unwrap();
    let s = call(
        &mut promo,
        json!({ "m": "select_unit", "unit": promo_unit }),
    );
    assert_eq!(s["lens"]["lens"], "settle");
    assert_eq!(s["selected"]["promotion"]["open"], true);
    assert!(!promo.marks().settle.is_empty());

    // Look card (look-cards: long-press tile (5, 5)).
    let mut look = load(LOOK_CARDS);
    call(&mut look, json!({ "m": "set_lens", "lens": "settle" }));
    let s = call(&mut look, json!({ "m": "look", "hex": { "q": 5, "r": 5 } }));
    assert_eq!(s["lens"]["lens"], "settle");
    assert!(s["look"]["tile"].is_object());
    assert!(!look.marks().settle.is_empty());
}
