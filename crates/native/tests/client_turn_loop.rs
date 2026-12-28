//! A whole game opening played only through the native screens' C entry points (`legatum_client_*`), the
//! way the SwiftUI app will: every move, city founding, build and research is chosen from the snapshots.
//! Checks the game is deterministic with and without the AI planned ahead on a background thread, that a
//! save loads back and plays on identically, and prints the End turn times.

use legatum_core::Hex;
use legatum_native::session::{
    ClientSession, legatum_client_call, legatum_client_free, legatum_client_load,
    legatum_client_new, legatum_client_save,
};
use legatum_native::{call_as, legatum_engine_free};
use serde_json::{Value, json};

mod press;
use press::{choose_promotions, press};
use std::ffi::{CStr, CString, c_char};
use std::time::Instant;

const TURNS: u32 = 40;
const SAVE_TURN: u32 = 20;
/// Every save in the test is stamped with this time, so saves can be compared byte for byte.
const SAVED_AT: i64 = 1_766_300_000_000;

/// Take a C string from the engine and free it.
fn take(text: *mut c_char) -> String {
    assert!(!text.is_null());
    // SAFETY: a valid NUL-terminated string from the engine, freed once.
    let out = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
    unsafe { legatum_engine_free(text) };
    out
}

struct Client(*mut ClientSession);

impl Client {
    fn new(setup: &str) -> Client {
        let setup = CString::new(setup).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: a valid string and a writable error pointer.
        let client = unsafe { legatum_client_new(setup.as_ptr(), &mut error) };
        assert!(error.is_null(), "{}", take(error));
        Client(client)
    }

    fn load(save: &str) -> Client {
        let mut error = std::ptr::null_mut();
        // SAFETY: `save.len()` readable bytes and a writable error pointer.
        let client = unsafe { legatum_client_load(save.as_ptr(), save.len(), &mut error) };
        assert!(error.is_null(), "{}", take(error));
        Client(client)
    }

    fn call(&self, request: Value) -> Value {
        let text = CString::new(request.to_string()).unwrap();
        // SAFETY: a live session and a valid string.
        let answer: Value =
            serde_json::from_str(&take(unsafe { legatum_client_call(self.0, text.as_ptr()) }))
                .unwrap();
        assert_eq!(answer["ok"], true, "{request}: {answer}");
        answer["v"].clone()
    }

    fn save(&self) -> String {
        // SAFETY: a live session.
        take(unsafe { legatum_client_save(self.0, SAVED_AT) })
    }

    /// Wait for the background AI plan, as a player who is still thinking would.
    fn wait_for_plan(&self) {
        // SAFETY: a live session, used from this thread only.
        unsafe { &*self.0 }.wait_for_plan();
    }

    fn handle(&self) -> u32 {
        // SAFETY: a live session.
        unsafe { &*self.0 }.handle()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: freed once.
        unsafe { legatum_client_free(self.0) };
    }
}

fn setup(seed: &str) -> String {
    let setup = legatum_wasm::standard_setup_json(seed, "Egypt", "Rome", "Player", "B").unwrap();
    let mut setup: Value = serde_json::from_str(&setup).unwrap();
    setup["players"][1]["is_human"] = json!(false);
    setup.to_string()
}

fn hex(v: &Value) -> Hex {
    serde_json::from_value(v.clone()).unwrap()
}

/// The first row that can be chosen, preferring `want` (by name) when it can.
fn pick(rows: &Value, want: &[&str]) -> Option<Value> {
    let open: Vec<&Value> = rows
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["blocked"].is_null())
        .collect();
    want.iter()
        .find_map(|w| open.iter().find(|r| r["name"] == *w))
        .or(open.first())
        .map(|r| r["item"].clone())
}

#[derive(Default)]
struct Record {
    /// The state hash after each turn.
    hashes: Vec<String>,
    /// End turn wall time, ms, per turn, as the caller saw it.
    end_turn_ms: Vec<f64>,
    /// How long the test still waited for the AI's plan after its own decisions, ms, per turn.
    plan_wait_ms: Vec<f64>,
    /// The session's own breakdown of each End turn (`last_turn.ms`).
    parts: Vec<Value>,
    attacks: u32,
    moves: u32,
    founded: u32,
    builds: u32,
    research: u32,
    cities: usize,
    /// The save made at `SAVE_TURN`, mid-turn with orders pending.
    mid_save: Option<String>,
}

/// Give one unit an order from its snapshot: found a city if it can, attack a neighbour it would likely
/// beat, else go as far as it can this turn, else wait.
fn order_unit(c: &Client, unit: &Value, rec: &mut Record) {
    let s = c.call(json!({ "m": "select_unit", "unit": unit }));
    let sel = &s["selected"];
    assert_eq!(sel["id"], *unit, "{s}");
    if sel["found"]["ok"] == true {
        let after = c.call(press(&s, "found"));
        assert!(after["notice"].is_null(), "{after}");
        rec.founded += 1;
        return;
    }
    let pos = hex(&sel["pos"]);
    if sel["military"] == true {
        for n in pos.neighbors() {
            let p = c.call(json!({ "m": "tap", "hex": n }));
            let preview = &p["preview"];
            if preview["attack"] == true && preview["forecast"]["mark"] == "win" {
                // A second tap on the target confirms.
                let after = c.call(json!({ "m": "tap", "hex": n }));
                if after["notice"].is_null() {
                    rec.attacks += 1;
                    return;
                }
            }
        }
        c.call(json!({ "m": "select_unit", "unit": unit }));
    }
    let mut reach: Vec<Hex> = s["reach"].as_array().unwrap().iter().map(hex).collect();
    reach.sort_by_key(|h| (-h.distance(pos), *h));
    for to in reach.into_iter().take(3) {
        let p = c.call(json!({ "m": "tap", "hex": to }));
        if p["preview"].is_null() {
            c.call(json!({ "m": "select_unit", "unit": unit }));
            continue;
        }
        let after = c.call(press(&p, "confirm"));
        if after["notice"].is_null() {
            rec.moves += 1;
            return;
        }
    }
    let s = c.call(json!({ "m": "select_unit", "unit": unit }));
    let after = c.call(press(&s, "skip"));
    assert!(after["notice"].is_null(), "{after}");
}

/// Answer every decision of the turn from the snapshots. With `save_after`, save after that many.
fn decide(c: &Client, rec: &mut Record, save_after: Option<usize>) {
    // Nothing opens under a game moment: each is put away first.
    let mut s = c.call(json!({ "m": "snapshot" }));
    while !s["moment"].is_null() {
        s = c.call(json!({ "m": "dismiss_moment" }));
    }
    // A city that has grown enough switches to a Settler while the empire is small.
    let cities = s["cities"].as_array().unwrap();
    if cities.len() < 4 {
        for city in cities {
            if city["producing"]["name"] == "Settler" {
                continue;
            }
            let p = c.call(json!({ "m": "open_production", "city": city["id"] }));
            let rows = p["production_page"]["rows"].as_array().unwrap();
            if let Some(row) = rows
                .iter()
                .find(|r| r["name"] == "Settler" && r["blocked"].is_null())
            {
                let after =
                    c.call(json!({ "m": "build", "city": city["id"], "item": row["item"] }));
                assert!(after["notice"].is_null(), "{after}");
                rec.builds += 1;
            } else {
                c.call(json!({ "m": "close_picker" }));
            }
        }
    }
    let mut handled = 0;
    loop {
        if save_after == Some(handled) {
            rec.mid_save = Some(c.save());
        }
        let s = c.call(json!({ "m": "snapshot" }));
        if s["can_end_turn"] == true {
            break;
        }
        assert!(handled < 200, "decisions never run out: {}", s["decisions"]);
        let d = &s["decisions"][0];
        match d["kind"].as_str().unwrap() {
            "city" => {
                let p = c.call(json!({ "m": "open_production", "city": d["id"] }));
                let few = s["cities"].as_array().unwrap().len() < 4;
                let want: &[&str] = if few {
                    &["Settler", "Royal Granary", "Granary", "Farm", "Grow"]
                } else {
                    &[]
                };
                let item = pick(&p["production_page"]["rows"], want).expect("something to build");
                let after = c.call(json!({ "m": "build", "city": d["id"], "item": item }));
                assert!(after["notice"].is_null(), "{after}");
                assert!(after["production_page"].is_null());
                rec.builds += 1;
            }
            "research" => {
                let p = c.call(json!({ "m": "open_research" }));
                let eras = p["research_page"]["eras"].as_array().unwrap();
                let tech = eras
                    .iter()
                    .flat_map(|e| e["techs"].as_array().unwrap())
                    .find(|t| t["state"] == "open")
                    .expect("something to research");
                let after = c.call(json!({ "m": "research", "tech": tech["tech"] }));
                assert!(after["notice"].is_null(), "{after}");
                c.call(json!({ "m": "close_picker" }));
                rec.research += 1;
            }
            "unit" => order_unit(c, &d["id"], rec),
            "promotion" => choose_promotions(|request| c.call(request)),
            // An offer or a call to arms: the bot declines (client_diplomacy.rs plays the rest).
            "diplomacy" => {
                let after = c.call(json!({ "m": "answer", "proposal": d["id"], "accept": false }));
                assert!(after["notice"].is_null(), "{after}");
            }
            other => panic!("unexpected decision {other}"),
        }
        handled += 1;
    }
}

/// The orders the session will submit, checked by the engine itself.
fn assert_orders_valid(c: &Client, orders: &Value) {
    let me = 0;
    let request = json!({ "m": "validate", "h": c.handle(), "a": [me, orders.to_string()] });
    let answer: Value = serde_json::from_str(&call_as(
        legatum_native::session::CLIENT_OWNER,
        &request.to_string(),
    ))
    .unwrap();
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(answer["v"].as_str().unwrap(), "[]", "refused orders");
}

/// Play from the session's current turn through turn `TURNS`.
fn play(c: &Client, plan_ahead: bool, save_at: Option<u32>) -> Record {
    play_until(c, plan_ahead, save_at, TURNS)
}

/// Play from the session's current turn through turn `last`.
fn play_until(c: &Client, plan_ahead: bool, save_at: Option<u32>, last: u32) -> Record {
    let mut rec = Record::default();
    c.call(json!({ "m": "plan_ahead", "on": plan_ahead }));
    loop {
        let s = c.call(json!({ "m": "snapshot" }));
        let turn = s["turn"].as_u64().unwrap() as u32;
        if turn > last || s["finished"] == true {
            rec.cities = s["cities"].as_array().unwrap().len();
            return rec;
        }
        decide(c, &mut rec, (save_at == Some(turn)).then_some(2));
        let s = c.call(json!({ "m": "snapshot" }));
        assert_orders_valid(c, &s["orders"]);
        if plan_ahead {
            let waited = Instant::now();
            c.wait_for_plan();
            rec.plan_wait_ms
                .push(waited.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(c.call(json!({ "m": "snapshot" }))["plan_ahead"], "ready");
        }
        let start = Instant::now();
        let after = c.call(json!({ "m": "end_turn" }));
        rec.end_turn_ms.push(start.elapsed().as_secs_f64() * 1000.0);
        let last = &after["last_turn"];
        assert_eq!(last["turn"], turn, "{last}");
        assert_eq!(after["turn"], turn + 1);
        assert_eq!(last["planned_ahead"], plan_ahead);
        assert!(after["orders"].as_array().unwrap().is_empty());
        rec.hashes.push(last["hash"].as_str().unwrap().to_owned());
        rec.parts.push(last["ms"].clone());
    }
}

fn summary(label: &str, rec: &Record) -> String {
    let ms = &rec.end_turn_ms;
    let mut sorted = ms.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mean = |xs: &mut dyn Iterator<Item = f64>| {
        let all: Vec<f64> = xs.collect();
        all.iter().sum::<f64>() / all.len().max(1) as f64
    };
    let part = |name: &str| mean(&mut rec.parts.iter().map(|p| p[name].as_f64().unwrap()));
    format!(
        "{label}: mean {:.1} ms, median {:.1} ms, max {:.1} ms over {} turns \
         (mean wait {:.1}, resolve {:.1}, view {:.1}, save for the next plan {:.1})",
        mean(&mut ms.iter().copied()),
        sorted[sorted.len() / 2],
        sorted[sorted.len() - 1],
        ms.len(),
        part("wait"),
        part("resolve"),
        part("view"),
        part("plan_start"),
    )
}

/// An engine save without its archive's identity (a new game's id and start time are the clock's).
fn without_identity(save: &str) -> Value {
    let envelope: Value = serde_json::from_str(save).unwrap();
    let mut game: Value = serde_json::from_str(envelope["game"].as_str().unwrap()).unwrap();
    let metadata = &mut game["archive"]["metadata"];
    metadata["game_id"] = Value::Null;
    metadata["created_at"] = Value::Null;
    game
}

#[test]
fn forty_turns_through_the_client_abi_are_deterministic_and_survive_a_save() {
    let setup = setup("5");

    // A: the AI planned ahead on a background thread every turn, with a save mid-turn at SAVE_TURN.
    let a = Client::new(&setup);
    let start_save = a.save();
    let ra = play(&a, true, Some(SAVE_TURN));
    let final_a = a.save();
    println!(
        "A: {} moves, {} attacks, {} cities founded, {} builds, {} research picks, {} cities",
        ra.moves, ra.attacks, ra.founded, ra.builds, ra.research, ra.cities
    );
    assert_eq!(ra.hashes.len(), TURNS as usize);
    assert!(ra.cities >= 2, "only {} cities by turn {TURNS}", ra.cities);
    assert!(
        ra.moves > 20 && ra.builds > 3 && ra.research > 2,
        "a real game"
    );

    // B: the same game from its first save with no planning ahead: the same saves, byte for byte.
    let b = Client::load(&start_save);
    let rb = play(&b, false, None);
    assert_eq!(rb.hashes, ra.hashes);
    assert_eq!(b.save(), final_a, "plan-ahead changed the game");

    // C: the mid-turn save, loaded and played on (planning ahead), ends where A ended.
    let mid = ra.mid_save.clone().expect("a save at SAVE_TURN");
    let envelope: Value = serde_json::from_str(&mid).unwrap();
    assert_eq!(envelope["format"], "legatum-save");
    assert!(
        !envelope["pendingOrders"][0].as_array().unwrap().is_empty(),
        "the save keeps the turn's orders"
    );
    let c = Client::load(&mid);
    assert_eq!(
        c.call(json!({ "m": "snapshot" }))["orders"],
        envelope["pendingOrders"][0]
    );
    let rc = play(&c, true, None);
    assert_eq!(rc.hashes[..], ra.hashes[SAVE_TURN as usize - 1..]);
    assert_eq!(c.save(), final_a, "a save and load changed the game");

    // D: a new game from the same seed, without planning ahead: the same game.
    let d = Client::new(&setup);
    let rd = play(&d, false, None);
    assert_eq!(rd.hashes, ra.hashes);
    assert_eq!(without_identity(&d.save()), without_identity(&final_a));

    println!("{}", summary("End turn, AI planned ahead", &ra));
    println!("{}", summary("End turn, AI planned at End turn", &rb));
}

#[test]
fn the_map_shows_the_sessions_game_and_bad_requests_are_answered() {
    let c = Client::new(&setup("9"));
    assert_eq!(
        legatum_native::map::pick_game(legatum_native::session::CLIENT_OWNER),
        Some((c.handle(), 0))
    );
    let text = CString::new("{\"m\":\"fly\"}").unwrap();
    // SAFETY: a live session and a valid string.
    let answer: Value =
        serde_json::from_str(&take(unsafe { legatum_client_call(c.0, text.as_ptr()) })).unwrap();
    assert_eq!(answer["ok"], false);
    // A refused action is a notice, not an error.
    let s = c.call(json!({ "m": "select_unit", "unit": 99_999 }));
    assert_eq!(s["notice"], "That unit is not yours.");
    // Not a save.
    let mut error = std::ptr::null_mut();
    let junk = b"{\"format\":\"legatum-save\"}";
    // SAFETY: readable bytes and a writable error pointer.
    let none = unsafe { legatum_client_load(junk.as_ptr(), junk.len(), &mut error) };
    assert!(none.is_null());
    assert!(!take(error).is_empty());
    let handle = c.handle();
    drop(c);
    assert_eq!(
        legatum_native::map::pick_game(legatum_native::session::CLIENT_OWNER),
        None,
        "game {handle} closed with its session"
    );
}

/// A late Standard game (Switzerland, turn 141, from a playtest): a few turns played through the ABI with
/// and without planning ahead give the same game; prints the End turn times.
#[test]
fn a_late_game_plays_the_same_with_the_ai_planned_ahead() {
    let save = include_str!("../../wasm/tests/fixtures/saves/p892-sea-rect-t141.current.legatum");
    let turns = 3;
    let a = Client::load(save);
    let first = c_turn(&a);
    let ra = play_until(&a, true, None, first + turns - 1);
    let b = Client::load(save);
    let rb = play_until(&b, false, None, first + turns - 1);
    let started = Instant::now();
    let text = b.save();
    println!(
        "Turn {first}+: a save (what each autosave writes) took {:.1} ms, {} KB",
        started.elapsed().as_secs_f64() * 1000.0,
        text.len() / 1024
    );
    assert_eq!(ra.hashes.len(), turns as usize);
    assert_eq!(rb.hashes, ra.hashes);
    // This save's archive is from an older build, so each load starts a new one (a new id and time).
    assert_eq!(without_identity(&b.save()), without_identity(&a.save()));
    println!(
        "Turn {first}+: {}",
        summary("End turn, AI planned ahead", &ra)
    );
    println!(
        "Turn {first}+: the AI's plan was still running for {:?} ms after the player's orders",
        ra.plan_wait_ms
            .iter()
            .map(|m| m.round())
            .collect::<Vec<_>>()
    );
    println!(
        "Turn {first}+: {}",
        summary("End turn, AI planned at End turn", &rb)
    );
}

fn c_turn(c: &Client) -> u32 {
    c.call(json!({ "m": "snapshot" }))["turn"].as_u64().unwrap() as u32
}
