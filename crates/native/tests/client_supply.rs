//! Supply on the native screens (#2556; `crates/native/src/supply.rs`): the coins under the top bar and each
//! supply's page, as the web's supply tip says it (`legatum_client::supply`, parity in
//! `app/src/client.wasm.test.ts`).

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

/// Turn 117: Iron revealed, none inside your borders.
const LACKING: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-blue-rects-t117.current.legatum");
/// Iron at work in buildings and a unit, with builds in progress holding some.
const AT_WORK: &str =
    include_str!("../../wasm/tests/fixtures/saves/p893-unseen-attacker-2119.current.legatum");

fn call(session: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(session.call(&request.to_string()).unwrap()).unwrap()
}

fn rows(page: &Value) -> Vec<Value> {
    page["rows"].as_array().unwrap().clone()
}

#[test]
fn a_supply_you_lack_says_who_holds_it_and_shows_the_nearest_deposit() {
    let mut s = ClientSession::load(LACKING).unwrap();
    let snap = call(&mut s, json!({ "m": "close_page" }));
    let coins = snap["supply"]["coins"].as_array().unwrap();
    assert_eq!(coins.len(), 1, "only Iron is revealed: {coins:?}");
    let iron = &coins[0];
    assert_eq!(
        (
            iron["resource"].as_str(),
            iron["spare"].as_i64(),
            iron["alert"].as_bool()
        ),
        (Some("Iron"), Some(0), Some(true))
    );
    assert!(
        iron["spoken"]
            .as_str()
            .unwrap()
            .starts_with("Missing Iron: your Classical and Medieval units"),
        "{iron}"
    );
    assert!(snap["supply"]["page"].is_null());

    let page =
        call(&mut s, json!({ "m": "open_supply", "resource": "Iron" }))["supply"]["page"].clone();
    assert_eq!(page["title"], "Missing Iron");
    let missing = page["missing"].as_str().unwrap();
    assert_eq!(
        missing,
        "Your Classical and Medieval units, Forges and Universities need it."
    );
    let holders = page["holders"].as_str().unwrap();
    assert!(
        holders.contains(" Iron deposits are unclaimed, the nearest one "),
        "{holders}"
    );
    // What uses it is listed, so what waits on it can be found on the map; the dock shows the nearest deposit you could
    // take. The title says there is none, so no spare is counted.
    assert_eq!(page["goes"], "What needs Iron");
    let users = rows(&page);
    assert!(
        !users.is_empty()
            && users
                .iter()
                .all(|r| !r["targets"].as_array().unwrap().is_empty()),
        "{users:?}"
    );
    assert!(
        page["spare"].is_null() && page["nothing"].is_null(),
        "{page}"
    );
    assert!(page["nearest"].is_object(), "{page}");
    assert_eq!(page["supplied_total"], 0);
    // Having none is said once.
    assert!(page["no_deposit"].is_null(), "{page}");
    assert!(
        page["rule"]
            .as_str()
            .unwrap()
            .starts_with("Each Iron deposit inside your borders supplies 2 Iron, 3 with a Mine.")
    );
    // Only the rule's first sentence: the rest is in the Guide.
    assert_eq!(
        page["rule"],
        "Each Iron deposit inside your borders supplies 2 Iron, 3 with a Mine."
    );

    // A supply not revealed yet has no coin and no page.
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
fn each_user_of_a_supply_shows_its_place_on_the_map() {
    let mut s = ClientSession::load(AT_WORK).unwrap();
    let page =
        call(&mut s, json!({ "m": "open_supply", "resource": "Iron" }))["supply"]["page"].clone();
    assert_eq!(page["title"], "4 of 5 Iron at work");
    assert_eq!(page["goes"], "Where your Iron goes");
    let rows = rows(&page);
    let row = |label: &str| {
        rows.iter()
            .find(|r| r["label"] == label)
            .unwrap_or_else(|| panic!("no {label}: {rows:?}"))
            .clone()
    };
    // A building shows its city; a unit is selected; a build in progress holds its supply in its city.
    let forge = row("Forge in Edo");
    assert_eq!(forge["count"], 1);
    assert!(forge["targets"][0]["unit"].is_null() && forge["targets"][0]["at"].is_object());
    let crossbow = row("Crossbowman");
    assert_eq!(crossbow["targets"].as_array().unwrap().len(), 1);
    assert!(crossbow["targets"][0]["unit"].is_u64());
    assert!(row("Saved for the University in Okayama")["targets"][0]["at"].is_object());
    // The spare and what it pays for; each deposit named by its place.
    assert_eq!(page["spare"], 0);
    assert!(
        page["spare_text"]
            .as_str()
            .unwrap()
            .starts_with("Bring another Iron deposit"),
        "{}",
        page["spare_text"]
    );
    let deposits = page["deposits"].as_array().unwrap();
    assert!(
        deposits
            .iter()
            .any(|d| d["label"].as_str().unwrap().starts_with("Iron, ")
                && d["label"].as_str().unwrap().contains(" of ")),
        "{deposits:?}"
    );
    assert_eq!(page["supplied_total"], 5);
    assert!(
        page["missing"].is_null()
            && page["holders"].is_null()
            && page["nearest"].is_null()
            && page["short_note"].is_null()
    );
}
