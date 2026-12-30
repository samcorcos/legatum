//! Stockpiles on the native screens (#2556; `crates/native/src/supply.rs`): the coins under the top bar and each
//! material's page, in the words of the web's stockpile tip (`legatum_client::supply`).

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

/// Turn 117: Iron revealed, none inside your borders and none stored.
const LACKING: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-blue-rects-t117.current.legatum");
/// Iron deposits inside your borders, and a build in progress that costs Iron.
const EARNING: &str =
    include_str!("../../wasm/tests/fixtures/saves/p893-unseen-attacker-2119.current.legatum");

fn call(session: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(session.call(&request.to_string()).unwrap()).unwrap()
}

#[test]
fn a_material_you_have_none_of_says_how_to_earn_it() {
    let mut s = ClientSession::load(LACKING).unwrap();
    let snap = call(&mut s, json!({ "m": "close_page" }));
    let coins = snap["supply"]["coins"].as_array().unwrap();
    assert_eq!(coins.len(), 1, "only Iron is revealed: {coins:?}");
    let iron = &coins[0];
    assert_eq!(
        (
            iron["resource"].as_str(),
            iron["spare"].as_i64(),
            iron["alert"].as_bool(),
            iron["spoken"].as_str()
        ),
        (
            Some("Iron"),
            Some(0),
            Some(true),
            Some("Iron: 0, +0 a turn")
        )
    );
    assert!(snap["supply"]["page"].is_null());

    let page =
        call(&mut s, json!({ "m": "open_supply", "resource": "Iron" }))["supply"]["page"].clone();
    assert_eq!(page["title"], "You have 0");
    assert_eq!(
        page["no_deposit"],
        "Bring an Iron deposit inside your borders."
    );
    assert_eq!(page["supplied_total"], 0);
    assert_eq!(page["rule"], "Each thing that needs Iron costs 10.");
    assert!(
        page["goes"].is_null()
            && page["rows"].as_array().unwrap().is_empty()
            && page["deposits"].as_array().unwrap().is_empty(),
        "{page}"
    );

    // A material not revealed yet has no coin and no page.
    let snap = call(&mut s, json!({ "m": "open_supply", "resource": "Niter" }));
    assert_eq!(snap["notice"], "Niter is not revealed yet.");
    assert_eq!(
        snap["supply"]["page"]["resource"], "Iron",
        "the open page stays"
    );
    let snap = call(&mut s, json!({ "m": "close_page" }));
    assert!(snap["supply"]["page"].is_null());
}

#[test]
fn a_stockpile_page_shows_what_is_set_aside_and_what_comes_in() {
    let mut save: Value = serde_json::from_str(EARNING).unwrap();
    let mut game: Value = serde_json::from_str(save["game"].as_str().unwrap()).unwrap();
    game["players"][0]["stock"] = json!({ "Iron": 104 });
    save["game"] = Value::from(game.to_string());
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    let snap = call(&mut s, json!({ "m": "open_supply", "resource": "Iron" }));
    let coins = snap["supply"]["coins"].as_array().unwrap();
    let iron = coins.iter().find(|c| c["resource"] == "Iron").unwrap();
    let page = &snap["supply"]["page"];
    assert_eq!(page["title"], "You have 104");
    // The builds that set some aside, each with its city's place on the map.
    let rows = page["rows"].as_array().unwrap();
    let university = rows.iter().find(|r| r["label"] == "University in Okayama");
    let university = university.unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(university["count"], 10);
    assert!(university["targets"][0]["at"].is_object());
    let aside = 10 * rows.len() as i64;
    assert_eq!(
        page["goes"],
        format!("{aside} set aside for builds in progress")
    );
    assert_eq!(
        (iron["spare"].as_i64(), iron["total"].as_i64()),
        (Some(104 - aside), Some(104))
    );
    assert_eq!(iron["alert"], false);
    // What comes in, a line for each source.
    assert_eq!(page["supplied"], "+5 a turn");
    assert_eq!(page["supplied_total"], 5);
    assert!(!page["deposits"].as_array().unwrap().is_empty(), "{page}");
    assert!(page["no_deposit"].is_null(), "{page}");
}
