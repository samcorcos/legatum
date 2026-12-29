//! Legatum's engine as native code, for the iPhone app (issue 2280).
//!
//! The app's JavaScript reaches the engine through one synchronous call: a JSON request naming a method of
//! `legatum_wasm::Game` (or one of its free functions) and its arguments, answered with a JSON result. This is the
//! same engine the website runs as WebAssembly, so saves, hashes and rules are identical; it only runs as compiled
//! code, which iOS allows even when Lockdown Mode turns WebAssembly off in the app's web view.
//!
//! Request: `{"m": "end_turn", "h": 1, "a": ["{}"]}` (`h`, the game handle, only for a game's own methods).
//! Answer: `{"ok": true, "v": <value>}` or `{"ok": false, "e": "<message>"}`. `new` and `load` answer a handle;
//! `free` drops one. The JavaScript side is `app/src/platform/nativeEngine.ts`.
//!
//! Each game belongs to the web view that made it (the `owner` the app passes in; 0 for `call`). A new page in a web
//! view starts with `open`, which drops that web view's earlier games: a reload, or WebKit restarting a crashed page,
//! leaves the old page's handles unreachable (its JavaScript can no longer free them). The app calls
//! `legatum_engine_release` when a web view goes away. A handle answers only its own web view.

pub mod art;
pub mod city;
pub mod cloud;
pub mod deal;
pub mod feedback;
pub mod fonts;
pub mod icons;
pub mod lens;
pub mod lists;
pub mod map;
pub mod moments;
pub mod observer;
pub mod online;
mod playback;
pub mod report;
pub mod rivals;
pub mod saves;
pub mod session;
pub mod sound;
pub mod worldmap;

use legatum_wasm::Game;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Bumped when the request or answer format changes; the app checks it before using the native engine.
pub const PROTOCOL: u32 = 1;

thread_local! {
    // `Game` is not `Send` (it holds `Rc`s), so the games live on the one thread that calls in.
    static GAMES: RefCell<HashMap<u32, (u32, Game)>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u32> = const { Cell::new(1) };
}

/// Answer one request for web view 0 (the test binary's only caller).
pub fn call(request: &str) -> String {
    call_as(0, request)
}

/// Answer one request from web view `owner`. Never panics: an engine panic becomes an error answer.
pub fn call_as(owner: u32, request: &str) -> String {
    let result =
        catch_unwind(AssertUnwindSafe(|| handle(owner, request))).unwrap_or_else(|payload| {
            Err(format!(
                "internal error: {}",
                legatum_wasm::panic_message(&*payload)
            ))
        });
    match result {
        Ok(v) => json!({ "ok": true, "v": v }).to_string(),
        Err(e) => json!({ "ok": false, "e": e }).to_string(),
    }
}

struct Args<'a>(&'a [Value]);

impl Args<'_> {
    fn get(&self, i: usize) -> Option<&Value> {
        self.0.get(i).filter(|v| !v.is_null())
    }
    fn s(&self, i: usize) -> Result<&str, String> {
        self.get(i)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("argument {i} must be a string"))
    }
    fn os(&self, i: usize) -> Result<Option<String>, String> {
        self.get(i)
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("argument {i} must be a string"))
            })
            .transpose()
    }
    fn int(&self, i: usize) -> Result<i64, String> {
        let v = self
            .get(i)
            .ok_or_else(|| format!("argument {i} is missing"))?;
        v.as_i64()
            .or_else(|| {
                v.as_f64()
                    .filter(|f| {
                        f.is_finite()
                            && f.fract() == 0.0
                            && *f >= i64::MIN as f64
                            && *f < 9_223_372_036_854_775_808.0
                    })
                    .map(|f| f as i64)
            })
            .ok_or_else(|| format!("argument {i} must be a whole number"))
    }
    fn u8(&self, i: usize) -> Result<u8, String> {
        u8::try_from(self.int(i)?).map_err(|_| format!("argument {i} is out of range"))
    }
    fn u32(&self, i: usize) -> Result<u32, String> {
        u32::try_from(self.int(i)?).map_err(|_| format!("argument {i} is out of range"))
    }
    fn i32(&self, i: usize) -> Result<i32, String> {
        i32::try_from(self.int(i)?).map_err(|_| format!("argument {i} is out of range"))
    }
    fn oi32(&self, i: usize) -> Result<Option<i32>, String> {
        if self.get(i).is_none() {
            Ok(None)
        } else {
            self.i32(i).map(Some)
        }
    }
    fn f64(&self, i: usize) -> Result<f64, String> {
        self.get(i)
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("argument {i} must be a number"))
    }
    fn bool(&self, i: usize) -> Result<bool, String> {
        self.get(i)
            .and_then(Value::as_bool)
            .ok_or_else(|| format!("argument {i} must be a boolean"))
    }
}

/// A new game handle, from the one counter that `GAMES` and the online views share.
pub(crate) fn next_handle() -> u32 {
    NEXT.with(|n| {
        let h = n.get();
        n.set(h.wrapping_add(1).max(1));
        h
    })
}

pub(crate) fn adopt(owner: u32, game: Game) -> Value {
    let handle = next_handle();
    GAMES.with(|g| g.borrow_mut().insert(handle, (owner, game)));
    json!(handle)
}

/// Drop every game that web view `owner` holds.
pub fn release(owner: u32) {
    GAMES.with(|g| g.borrow_mut().retain(|_, (o, _)| *o != owner));
}

fn handle(owner: u32, request: &str) -> Result<Value, String> {
    let req: Value = serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
    let method = req
        .get("m")
        .and_then(Value::as_str)
        .ok_or("bad request: no method")?;
    let empty = Vec::new();
    let a = Args(req.get("a").and_then(Value::as_array).unwrap_or(&empty));
    let s = |v: String| Ok(Value::String(v));

    // Functions that need no game.
    match method {
        "protocol" => return Ok(json!(PROTOCOL)),
        "open" => {
            release(owner);
            return Ok(json!(PROTOCOL));
        }
        "new" => return Game::new(a.s(0)?).map(|game| adopt(owner, game)),
        "load" => return Game::load(a.s(0)?).map(|game| adopt(owner, game)),
        "standard_setup" => {
            return Game::standard_setup(a.s(0)?, a.s(1)?, a.s(2)?, a.s(3)?, a.s(4)?).and_then(s);
        }
        // The native game screens' title and New game page: the factions to choose from (the setup rules are
        // `lobby_call`, whose GameSetup JSON goes to `legatum_client_new`).
        "factions" => {
            return Ok(Value::Array(
                legatum_core::Faction::ALL
                    .into_iter()
                    .map(|f| {
                        json!({ "id": format!("{f:?}"), "name": legatum_core::data::faction_name(f) })
                    })
                    .collect(),
            ));
        }
        "combat_projection" => return Game::combat_projection(a.s(0)?).and_then(s),
        "settlement_sites" => {
            return Game::settlement_sites(a.s(0)?, a.u32(1)?, a.s(2)?).and_then(s);
        }
        "settlement_sites_full" => {
            return Game::settlement_sites_full(a.s(0)?, a.u32(1)?, a.s(2)?).and_then(s);
        }
        "settlement_site" => {
            return Game::settlement_site(a.s(0)?, a.u32(1)?, a.i32(2)?, a.i32(3)?, a.s(4)?)
                .and_then(s);
        }
        "site_blocker" => return Game::site_blocker(a.s(0)?, a.i32(1)?, a.i32(2)?).and_then(s),
        "site_blockers" => return Game::site_blockers(a.s(0)?).and_then(s),
        "known_threats" => return Game::known_threats(a.s(0)?).and_then(s),
        "units_can_reach" => {
            return Game::units_can_reach(a.s(0)?, a.s(1)?, a.i32(2)?, a.i32(3)?).and_then(s);
        }
        "client_call" => return Game::client_call(a.s(0)?, a.s(1)?).and_then(s),
        "lobby_call" => return legatum_client::lobby::lobby_call(a.s(0)?).and_then(s),
        // The native screens' music (`NativeSound.swift`): what plays now, and after what just happened.
        "music_call" => return legatum_client::music::music_call(a.s(0)?).and_then(s),
        "city_fire_on_unit" => return Game::city_fire_on_unit(a.s(0)?, a.u32(1)?).and_then(s),
        "production_cost" => {
            return Game::production_cost(a.s(0)?, a.u8(1)?, a.s(2)?).map(|v| json!(v));
        }
        "replay_tape" => return Game::replay_tape(a.s(0)?).and_then(s),
        "explore_step" => return legatum_wasm::explore_step(a.s(0)?, a.u32(1)?).and_then(s),
        "advisor_orders" => return legatum_wasm::advisor_orders(a.s(0)?).and_then(s),
        "city_automation_orders" => {
            return legatum_wasm::city_automation_orders(a.s(0)?, a.s(1)?).and_then(s);
        }
        "mission_trees" => return s(legatum_wasm::mission_trees()),
        "visible_events_json" => {
            return legatum_wasm::visible_events_json(a.s(0)?, a.s(1)?, a.s(2)?).and_then(s);
        }
        _ => {}
    }

    // A game's own methods.
    let h = req
        .get("h")
        .and_then(Value::as_u64)
        .and_then(|h| u32::try_from(h).ok())
        .ok_or("bad request: no game handle")?;
    GAMES.with(|games| {
        let mut games = games.borrow_mut();
        let g = match games.get_mut(&h) {
            Some((o, g)) if *o == owner => g,
            _ if method == "free" => return Ok(Value::Null),
            _ => return Err("this game was already closed".into()),
        };
        if method == "free" {
            games.remove(&h);
            return Ok(Value::Null);
        }
        match method {
            "player_settlement_sites" => g
                .player_settlement_sites(a.u8(0)?, a.u32(1)?, a.s(2)?)
                .and_then(s),
            "player_settlement_site" => g
                .player_settlement_site(a.u8(0)?, a.u32(1)?, a.i32(2)?, a.i32(3)?, a.s(4)?)
                .and_then(s),
            "player_site_blocker" => g
                .player_site_blocker(a.u8(0)?, a.i32(1)?, a.i32(2)?)
                .and_then(s),
            "player_game_report" => g
                .player_game_report(a.u8(0)?, a.bool(1)?, a.bool(2)?)
                .and_then(s),
            "player_site_blockers" => g.player_site_blockers(a.u8(0)?).and_then(s),
            "player_units_can_reach" => g
                .player_units_can_reach(a.u8(0)?, a.s(1)?, a.i32(2)?, a.i32(3)?)
                .and_then(s),
            "player_city_fire_snapshot" => g.player_city_fire_snapshot(a.u8(0)?).and_then(s),
            "player_city_fire_on_unit" => {
                g.player_city_fire_on_unit(a.u8(0)?, a.u32(1)?).and_then(s)
            }
            "player_raze_lost_aircraft" => g
                .player_raze_lost_aircraft(a.u8(0)?, a.u32(1)?, a.s(2)?)
                .and_then(s),
            "view" => g.view(a.u8(0)?).and_then(s),
            "observer_view" => g.observer_view().and_then(s),
            "observer_view_for" => g.observer_view_for(a.u8(0)?).and_then(s),
            "validate" => g.validate(a.u8(0)?, a.s(1)?).and_then(s),
            "forecast" => g
                .forecast(
                    a.u8(0)?,
                    a.u32(1)?,
                    a.i32(2)?,
                    a.i32(3)?,
                    a.s(4)?,
                    a.os(5)?,
                    a.os(6)?,
                )
                .and_then(s),
            "assault" => g
                .assault(
                    a.u8(0)?,
                    a.u32(1)?,
                    a.i32(2)?,
                    a.i32(3)?,
                    a.s(4)?,
                    a.s(5)?,
                    a.os(6)?,
                    a.os(7)?,
                )
                .and_then(s),
            "combined_forecast" => g
                .combined_forecast(
                    a.u8(0)?,
                    a.i32(1)?,
                    a.i32(2)?,
                    a.s(3)?,
                    a.os(4)?,
                    a.os(5)?,
                    a.os(6)?,
                )
                .and_then(s),
            "end_turn" => g.end_turn(a.s(0)?).and_then(s),
            "continue_after_victory" => g.continue_after_victory().map(|()| Value::Null),
            "end_early" => g.end_early().map(|()| Value::Null),
            "plan_ahead" => g.plan_ahead().map(|v| json!(v)),
            "training_game_id" => s(g.training_game_id()),
            "training_begin" => g.training_begin(a.f64(0)?).and_then(s),
            "training_step" => g.training_step(a.u32(0)?, a.f64(1)?).and_then(s),
            "training_finish" => g.training_finish(a.f64(0)?).and_then(s),
            "suggest_deal_gold" => g
                .suggest_deal_gold(a.u8(0)?, a.u8(1)?, a.s(2)?, a.oi32(3)?)
                .and_then(s),
            "settlement_answer" => g.settlement_answer(a.u8(0)?, a.u8(1)?, a.s(2)?).and_then(s),
            "suggest_trade_gold" => g
                .suggest_trade_gold(
                    a.u8(0)?,
                    a.u8(1)?,
                    a.s(2)?,
                    a.oi32(3)?,
                    a.os(4)?,
                    a.oi32(5)?,
                )
                .and_then(s),
            "save" => g.save().and_then(s),
            "archive" => g.archive().and_then(s),
            "public_archive" => g.public_archive().and_then(s),
            "record_turn_time" => g
                .record_turn_time(a.u32(0)?, a.s(1)?, a.u32(2)?, a.u8(3)?, a.s(4)?, a.os(5)?)
                .map(|()| Value::Null),
            "record_frame_time" => g.record_frame_time(a.s(0)?).map(|()| Value::Null),
            "fork_archive" => {
                g.fork_archive();
                Ok(Value::Null)
            }
            "hash" => s(g.hash()),
            "turn" => Ok(json!(g.turn())),
            other => Err(format!("unknown engine method: {other}")),
        }
    })
}

/// C entry point for the iPhone app: answer one JSON request from web view `owner`. The answer must go back to
/// `legatum_engine_free`.
///
/// # Safety
/// `request` must be a valid NUL-terminated string, and every call must come from the same thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_engine_call(owner: u32, request: *const c_char) -> *mut c_char {
    let answer = if request.is_null() {
        call_as(owner, "")
    } else {
        // SAFETY: the caller passes a valid NUL-terminated string.
        match unsafe { CStr::from_ptr(request) }.to_str() {
            Ok(text) => call_as(owner, text),
            Err(_) => json!({ "ok": false, "e": "bad request: not UTF-8" }).to_string(),
        }
    };
    // JSON escapes control characters, so the answer holds no NUL byte.
    CString::new(answer).unwrap_or_default().into_raw()
}

/// Drop every game web view `owner` holds, when the web view goes away. Same thread as `legatum_engine_call`.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_engine_release(owner: u32) {
    release(owner);
}

/// Free an answer from `legatum_engine_call`.
///
/// # Safety
/// `answer` must come from `legatum_engine_call` and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_engine_free(answer: *mut c_char) {
    if !answer.is_null() {
        // SAFETY: the pointer came from `CString::into_raw` in `legatum_engine_call`.
        drop(unsafe { CString::from_raw(answer) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(request: Value) -> Value {
        let answer: Value = serde_json::from_str(&call(&request.to_string())).unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        answer["v"].clone()
    }

    #[test]
    fn plays_turns_and_matches_a_direct_game() {
        let setup = ok(json!({ "m": "standard_setup", "a": ["11", "Rome", "Mongols", "A", "B"] }));
        let mut parsed: Value = serde_json::from_str(setup.as_str().unwrap()).unwrap();
        for (i, p) in parsed["players"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            p["is_human"] = json!(i == 0);
        }
        let setup = parsed.to_string();
        let h = ok(json!({ "m": "new", "a": [setup] }));
        let mut direct = Game::new(&setup).unwrap();
        for _ in 0..3 {
            ok(json!({ "m": "end_turn", "h": h, "a": ["{}"] }));
            direct.end_turn("{}").unwrap();
        }
        assert_eq!(ok(json!({ "m": "turn", "h": h })), json!(direct.turn()));
        assert_eq!(ok(json!({ "m": "hash", "h": h })), json!(direct.hash()));
        let view = ok(json!({ "m": "view", "h": h, "a": [0] }));
        assert!(view.as_str().unwrap().starts_with('{'));
        // A save made natively loads back into a new game with the same state.
        let save = ok(json!({ "m": "save", "h": h }));
        let h2 = ok(json!({ "m": "load", "a": [save] }));
        assert_eq!(ok(json!({ "m": "hash", "h": h2 })), json!(direct.hash()));
        ok(json!({ "m": "free", "h": h2 }));
        let gone: Value =
            serde_json::from_str(&call(&json!({ "m": "turn", "h": h2 }).to_string())).unwrap();
        assert_eq!(gone["ok"], false);
    }

    #[test]
    fn errors_carry_the_engine_message() {
        let answer: Value = serde_json::from_str(&call(r#"{"m":"load","a":["{}"]}"#)).unwrap();
        assert_eq!(answer["ok"], false);
        assert!(!answer["e"].as_str().unwrap().is_empty());
        let answer: Value = serde_json::from_str(&call("not json")).unwrap();
        assert!(answer["e"].as_str().unwrap().starts_with("bad request"));
        let answer: Value = serde_json::from_str(&call(r#"{"m":"nope","h":1}"#)).unwrap();
        assert_eq!(answer["ok"], false);
    }

    fn game(owner: u32) -> Value {
        let setup = ok(json!({ "m": "standard_setup", "a": ["5", "Rome", "Mongols", "A", "B"] }));
        let answer: Value = serde_json::from_str(&call_as(
            owner,
            &json!({ "m": "new", "a": [setup] }).to_string(),
        ))
        .unwrap();
        answer["v"].clone()
    }

    fn turn(owner: u32, h: &Value) -> Value {
        serde_json::from_str(&call_as(owner, &json!({ "m": "turn", "h": h }).to_string())).unwrap()
    }

    #[test]
    fn a_new_page_or_a_closed_web_view_drops_only_its_own_games() {
        let (mine, other) = (game(41), game(42));
        // A handle answers only the web view that made it.
        assert_eq!(turn(42, &mine)["ok"], false);
        // A new page in web view 41 (a reload, or a crashed page restarted) drops 41's games, not 42's.
        call_as(41, r#"{"m":"open"}"#);
        assert_eq!(turn(41, &mine)["ok"], false);
        assert_eq!(turn(42, &other)["ok"], true);
        legatum_engine_release(42);
        assert_eq!(turn(42, &other)["ok"], false);
        GAMES.with(|g| assert!(g.borrow().values().all(|(o, _)| *o != 41 && *o != 42)));
    }

    /// The native New game page's calls: every faction, and a new lobby whose GameSetup (its seed exact as text) the
    /// native session can play.
    #[test]
    fn the_native_title_lists_factions_and_the_lobby_starts_a_game() {
        let factions = ok(json!({ "m": "factions" }));
        let ids: Vec<&str> = factions
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids.len(), legatum_core::Faction::ALL.len());
        assert_eq!(
            ids[0], "Switzerland",
            "the web's default faction comes first"
        );
        assert_eq!(factions[0]["name"], "Switzerland");

        let page: Value = serde_json::from_str(
            ok(json!({ "m": "lobby_call", "a": [r#"{"m":"new","mode":"solo","seed":"18446744073709551615","level":"Hard"}"#] }))
                .as_str()
                .unwrap(),
        )
        .unwrap();
        let request = json!({ "m": "setup", "lobby": page["lobby"] }).to_string();
        let setup = ok(json!({ "m": "lobby_call", "a": [request] }));
        let setup: Value = serde_json::from_str(setup.as_str().unwrap()).unwrap();
        assert_eq!(
            setup["seed"], "18446744073709551615",
            "the seed stays exact"
        );
        let players = setup["players"].as_array().unwrap();
        assert_eq!(players.len(), 6);
        assert_eq!(players[0]["is_human"], true);
        for p in players.iter().skip(1) {
            assert_eq!(p["is_human"], false);
            assert_eq!(p["difficulty"], "Hard");
        }

        let mut session = session::ClientSession::new(&setup.to_string()).unwrap();
        let snap = session.call(r#"{"m":"next_unit"}"#).unwrap();
        assert!(snap.selected.is_some(), "the player has a unit to order");

        let bad: Value =
            serde_json::from_str(&call(r#"{"m":"lobby_call","a":["{\"m\":\"setup\"}"]}"#)).unwrap();
        assert_eq!(bad["ok"], false);
    }

    #[test]
    fn c_entry_points_round_trip() {
        let request = CString::new(r#"{"m":"protocol"}"#).unwrap();
        // SAFETY: a valid C string in, and the answer is freed once.
        let answer = unsafe { legatum_engine_call(7, request.as_ptr()) };
        let text = unsafe { CStr::from_ptr(answer) }
            .to_str()
            .unwrap()
            .to_owned();
        unsafe { legatum_engine_free(answer) };
        assert_eq!(text, format!(r#"{{"ok":true,"v":{PROTOCOL}}}"#));
    }
}
