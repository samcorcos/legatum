//! Deterministic adversarial stress, fuzzing & FFI-safety integration suite for `crates/native`
//! (issue #3291).
//!
//! Covers:
//! 1. C-ABI / FFI boundary safety across every exported `extern "C"` entry point (null pointers,
//!    stale/double-freed handles, cross-owner isolation, invalid UTF-8, deeply nested/truncated/
//!    malformed JSON, boundary/non-finite numeric arguments, rapid lifecycle/teardown).
//! 2. Multi-turn session, view, screen & observer lifecycle stress sweeping every screen builder
//!    under normal, fogged, boundary, team, eliminated, and finished states, plus determinism.
//! 3. Online, cloud & saves state-machine fuzzing (corrupted/truncated/out-of-order frames, chunks,
//!    HTTP replies, reconnects, mismatched rules versions, path-traversal campaign IDs).

use legatum_client::envelope::{EnvelopeInfo, build_envelope};
use legatum_core::view::PlayerView;
use legatum_core::{Hex, Order, RULES_VERSION};
use legatum_native::cloud::{legatum_cloud_call, legatum_cloud_new};
use legatum_native::fonts::legatum_font_unpack;
use legatum_native::icons::legatum_icon;
use legatum_native::map::{
    legatum_map_cover, legatum_map_fights, legatum_map_focus, legatum_map_frame, legatum_map_free,
    legatum_map_new, legatum_map_pan, legatum_map_pick, legatum_map_place, legatum_map_presented,
    legatum_map_render, legatum_map_resize, legatum_map_set_advisor_hidden, legatum_map_set_art,
    legatum_map_set_still, legatum_map_show, legatum_map_showing, legatum_map_sounds,
    legatum_map_tap, legatum_map_touch, legatum_map_zoom,
};
use legatum_native::observer::{
    legatum_observer_call, legatum_observer_free, legatum_observer_new,
};
use legatum_native::online::seat::{Conn, GameEvent, SeatLink, backoff_ms};
use legatum_native::online::wire::{
    KIND_CLOSE, KIND_DATA, KIND_OPEN, Reassembly, chunk_text, decode_frame, encode_frame,
    parse_lobby,
};
use legatum_native::online::{
    legatum_online_call, legatum_online_choose_save, legatum_online_client, legatum_online_free,
    legatum_online_free_bytes, legatum_online_new, legatum_online_receive, legatum_online_save,
    legatum_online_take_out,
};
use legatum_native::saves::{self, SaveMeta};
use legatum_native::session::{
    CLIENT_OWNER, ClientSession, legatum_client_add_note, legatum_client_autosave,
    legatum_client_call, legatum_client_cloud_note, legatum_client_continue,
    legatum_client_drop_last_note, legatum_client_earlier_turns, legatum_client_feedback,
    legatum_client_free, legatum_client_last_note, legatum_client_load,
    legatum_client_load_earlier, legatum_client_new, legatum_client_open_file,
    legatum_client_open_synced, legatum_client_queue_upload, legatum_client_save,
    legatum_client_seal, legatum_save_humans, legatum_saves_keep, legatum_saves_latest,
};
use legatum_native::worldmap::{
    WorldMap, legatum_map_minimap, legatum_map_minimap_free, legatum_map_minimap_go,
    world_snapshot, write_minimap_raw,
};
use legatum_native::{
    PROTOCOL, call_as, legatum_engine_call, legatum_engine_free, legatum_engine_release,
};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;

const SAVED_AT: i64 = 1_766_300_000_000;

/// Deterministic xorshift64* PRNG for repeatable adversarial fuzz inputs.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            out.extend_from_slice(&self.next_u64().to_le_bytes());
        }
        out.truncate(len);
        out
    }
}

fn take_cstr(ptr: *mut c_char) -> String {
    assert!(!ptr.is_null(), "expected non-null C string");
    // SAFETY: `ptr` was returned by a `legatum_*` FFI entry point and is freed once.
    let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_owned();
    unsafe { legatum_engine_free(ptr) };
    s
}

fn take_opt_cstr(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(take_cstr(ptr))
    }
}

fn engine_c_call(owner: u32, req: &str) -> Value {
    let c = CString::new(req).unwrap();
    // SAFETY: `c` is a valid NUL-terminated string.
    let raw = unsafe { legatum_engine_call(owner, c.as_ptr()) };
    serde_json::from_str(&take_cstr(raw)).expect("engine answer must be valid JSON")
}

fn fast_setup(seed: u64, human_count: usize) -> String {
    let players: Vec<Value> = [
        ("Rome", 0, "Human 1"),
        ("Egypt", 1, "Rival 1"),
        ("Sparta", 2, "Rival 2"),
        ("Mongols", 3, "Rival 3"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (faction, team, name))| {
        let is_human = i < human_count;
        let team = if human_count >= 2 && i < 2 { 0 } else { *team };
        json!({
            "name": name,
            "faction": faction,
            "team": team,
            "is_human": is_human,
            "difficulty": "Normal"
        })
    })
    .collect();
    json!({
        "seed": seed.to_string(),
        "width": 32,
        "height": 22,
        "turn_limit": 250,
        "deals": true,
        "players": players
    })
    .to_string()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "legatum-native-stress-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        Self(temp_dir(name))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ============================================================================
// 1. C-ABI / FFI BOUNDARY SAFETY
// ============================================================================

#[test]
fn ffi_engine_null_utf8_malformed_and_boundary_inputs_never_panic() {
    let owner = 9001;
    // Freeing null is a safe no-op.
    // SAFETY: null is explicitly allowed.
    unsafe { legatum_engine_free(ptr::null_mut()) };

    // Null request pointer produces a structured JSON error.
    // SAFETY: null request is explicitly guarded.
    let ans: Value = serde_json::from_str(&take_cstr(unsafe {
        legatum_engine_call(owner, ptr::null())
    }))
    .unwrap();
    assert_eq!(ans["ok"], false);

    // Invalid UTF-8 C strings (NUL-terminated) produce a structured JSON error.
    let bad_utf8: [&[u8]; 4] = [
        b"\xff\xfe\x00",
        b"\xe2\x82\x00",
        b"{\"m\":\"\xc0\xaf\"}\x00",
        b"\x80\x81\x82\x00",
    ];
    for raw in bad_utf8 {
        // SAFETY: each slice is NUL-terminated.
        let out = unsafe { legatum_engine_call(owner, raw.as_ptr().cast()) };
        let parsed: Value = serde_json::from_str(&take_cstr(out)).unwrap();
        assert_eq!(parsed["ok"], false, "invalid UTF-8 must fail cleanly");
        assert!(parsed["e"].as_str().unwrap().contains("UTF-8"));
    }

    // Empty, truncated, deeply nested, and malformed JSON payloads.
    let deep_open = "[".repeat(400);
    let deep_nested = format!(
        "{}{}",
        "{\"a\":".repeat(200),
        "1".to_string() + &"}".repeat(200)
    );
    let malformed = [
        "",
        "   ",
        "{",
        "null",
        "[]",
        "42",
        r#"{"m": 123}"#,
        r#"{"m": null}"#,
        r#"{"m": "unknown_method"}"#,
        r#"{"m": "turn"}"#,
        r#"{"m": "turn", "h": 0}"#,
        r#"{"m": "turn", "h": -1}"#,
        r#"{"m": "turn", "h": 4294967296}"#,
        r#"{"m": "turn", "h": "1"}"#,
        r#"{"m": "turn", "h": 999999999}"#,
        deep_open.as_str(),
        deep_nested.as_str(),
    ];
    for req in malformed {
        let parsed = engine_c_call(owner, req);
        assert_eq!(parsed["ok"], false, "expected error for {req}");
        assert!(parsed["e"].is_string());
    }

    // Exercise EVERY static method in lib.rs::handle with missing, wrong-type, huge, and negative args.
    let static_methods = [
        "new",
        "load",
        "standard_setup",
        "combat_projection",
        "settlement_sites",
        "settlement_sites_full",
        "settlement_site",
        "site_blocker",
        "site_blockers",
        "known_threats",
        "units_can_reach",
        "client_call",
        "lobby_call",
        "music_call",
        "city_fire_on_unit",
        "production_cost",
        "replay_tape",
        "explore_step",
        "campaign_orders",
        "advisor_orders",
        "city_automation_orders",
        "mission_trees",
        "visible_events_json",
    ];
    let bad_arg_lists = [
        json!([]),
        json!([null, null, null, null, null]),
        json!(["", -1, -1, -1, ""]),
        json!(["{bad", 1e30, -1e30, 99999999999999_u64, "{}"]),
        json!(["{}", 256, "nope", 1.5, true]),
        json!([123, "bad", [], {}, false]),
    ];
    for m in static_methods {
        for args in &bad_arg_lists {
            let req = json!({ "m": m, "a": args }).to_string();
            let parsed = engine_c_call(owner, &req);
            assert!(
                parsed.get("ok").and_then(Value::as_bool).is_some(),
                "method {m} with {args} must return ok bool"
            );
        }
    }

    // Regression: huge float integers like 1e30 / -1e30 / 2^63 must fail in `Args::int` itself
    // ("must be a whole number"), distinct from downstream narrowing errors ("is out of range").
    for req in [
        r#"{"m":"production_cost","a":["{}",1e30,"{}"]}"#,
        r#"{"m":"production_cost","a":["{}",9223372036854775808.0,"{}"]}"#,
        r#"{"m":"settlement_sites","a":["{}",-1e30,"{}"]}"#,
    ] {
        let res = engine_c_call(owner, req);
        assert_eq!(res["ok"], false, "expected rejection for {req}");
        let err = res["e"].as_str().unwrap();
        assert!(
            err.contains("must be a whole number"),
            "expected Args::int rejection for {req}, got: {err}"
        );
    }
    // Contrast: valid in-range i64 integers that exceed u8/u32 bounds hit downstream narrowing.
    for req in [
        r#"{"m":"production_cost","a":["{}",256,"{}"]}"#,
        r#"{"m":"settlement_sites","a":["{}",-1,"{}"]}"#,
    ] {
        let res = engine_c_call(owner, req);
        assert_eq!(res["ok"], false, "expected narrowing rejection for {req}");
        let err = res["e"].as_str().unwrap();
        assert!(
            err.contains("is out of range"),
            "expected narrowing error for {req}, got: {err}"
        );
    }

    // Create a live game handle and exercise EVERY game method with adversarial args,
    // cross-owner isolation, double-free, and release teardown.
    assert_eq!(
        engine_c_call(owner, r#"{"m":"protocol"}"#)["v"],
        json!(PROTOCOL)
    );
    let setup = fast_setup(77, 1);
    let created = engine_c_call(owner, &json!({ "m": "new", "a": [setup] }).to_string());
    assert_eq!(created["ok"], true, "{created}");
    let h = created["v"].as_u64().unwrap();

    // Cross-owner access is refused cleanly.
    let other_owner = owner + 1;
    assert_eq!(
        engine_c_call(other_owner, &json!({ "m": "turn", "h": h }).to_string())["ok"],
        false
    );
    // Free from wrong owner is a safe no-op that does NOT drop the real owner's game.
    assert_eq!(
        engine_c_call(other_owner, &json!({ "m": "free", "h": h }).to_string())["ok"],
        true
    );
    assert_eq!(
        engine_c_call(owner, &json!({ "m": "turn", "h": h }).to_string())["ok"],
        true
    );

    let game_methods = [
        "player_settlement_sites",
        "player_settlement_site",
        "player_site_blocker",
        "player_site_blockers",
        "player_units_can_reach",
        "player_city_fire_snapshot",
        "player_city_fire_on_unit",
        "player_raze_lost_aircraft",
        "view",
        "observer_view_for",
        "validate",
        "forecast",
        "assault",
        "combined_forecast",
        "end_turn",
        "training_begin",
        "training_step",
        "training_finish",
        "suggest_deal_gold",
        "suggest_trade_gold",
        "record_turn_time",
        "record_frame_time",
        "nope_method",
    ];
    for m in game_methods {
        for args in [
            json!([]),
            json!([
                255,
                999999,
                i32::MAX,
                i32::MIN,
                "{bad",
                "{bad",
                "{bad",
                "{bad"
            ]),
            json!([-1, -1, 1e30, -1e30, null, 42, true, []]),
        ] {
            let req = json!({ "m": m, "h": h, "a": args }).to_string();
            let parsed = engine_c_call(owner, &req);
            assert!(
                parsed.get("ok").and_then(Value::as_bool).is_some(),
                "game method {m} failed to return envelope: {parsed}"
            );
        }
    }

    // Valid read-only methods succeed and double-free is safe.
    for m in [
        "observer_view",
        "plan_ahead",
        "training_game_id",
        "save",
        "archive",
        "public_archive",
        "fork_archive",
        "hash",
        "turn",
    ] {
        let parsed = engine_c_call(owner, &json!({ "m": m, "h": h }).to_string());
        assert_eq!(parsed["ok"], true, "method {m}: {parsed}");
    }
    assert_eq!(
        engine_c_call(owner, &json!({ "m": "free", "h": h }).to_string())["ok"],
        true
    );
    // Double free and post-free calls are safe.
    assert_eq!(
        engine_c_call(owner, &json!({ "m": "free", "h": h }).to_string())["ok"],
        true
    );
    assert_eq!(
        engine_c_call(owner, &json!({ "m": "turn", "h": h }).to_string())["ok"],
        false
    );

    // Rapid open/create/release churn.
    for i in 0..8 {
        let made = engine_c_call(owner, &json!({ "m": "new", "a": [setup] }).to_string());
        assert_eq!(made["ok"], true);
        if i % 2 == 0 {
            assert_eq!(engine_c_call(owner, r#"{"m":"open"}"#)["ok"], true);
        } else {
            legatum_engine_release(owner);
        }
        assert_eq!(
            engine_c_call(owner, &json!({ "m": "turn", "h": made["v"] }).to_string())["ok"],
            false
        );
    }
    legatum_engine_release(owner);
    legatum_engine_release(other_owner);
}

#[test]
fn ffi_client_map_icon_font_observer_cloud_and_online_null_and_bad_args_are_safe() {
    let tmp = TempDir::new("ffi-nulls");
    let bad_utf8 = b"\xff\xfe\x00";
    let empty_c = CString::new("").unwrap();
    let dir_c = CString::new(tmp.path().to_str().unwrap()).unwrap();

    // ---- legatum_client_* with null pointers & invalid UTF-8 ----
    let mut err: *mut c_char = ptr::null_mut();
    unsafe {
        assert!(legatum_client_new(ptr::null(), ptr::null_mut()).is_null());
        assert!(legatum_client_new(ptr::null(), &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        err = ptr::null_mut();
        assert!(legatum_client_new(bad_utf8.as_ptr().cast(), &mut err).is_null());
        assert!(take_opt_cstr(err).unwrap().contains("UTF-8"));

        err = ptr::null_mut();
        assert!(legatum_client_load(ptr::null(), 0, &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        err = ptr::null_mut();
        assert!(legatum_client_load(bad_utf8.as_ptr(), 2, &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        let ans: Value = serde_json::from_str(&take_cstr(legatum_client_call(
            ptr::null_mut(),
            ptr::null(),
        )))
        .unwrap();
        assert_eq!(ans["ok"], false);

        assert!(legatum_client_save(ptr::null_mut(), i64::MIN).is_null());
        assert_eq!(
            legatum_client_autosave(ptr::null_mut(), ptr::null(), i64::MAX),
            0
        );

        err = ptr::null_mut();
        assert!(legatum_client_continue(ptr::null(), &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        err = ptr::null_mut();
        assert!(legatum_client_continue(bad_utf8.as_ptr().cast(), &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        assert!(legatum_saves_latest(ptr::null()).is_null());
        assert!(legatum_saves_latest(bad_utf8.as_ptr().cast()).is_null());
        assert!(legatum_saves_latest(dir_c.as_ptr()).is_null());

        assert_eq!(
            legatum_saves_keep(ptr::null(), ptr::null(), ptr::null(), 0),
            0
        );
        assert_eq!(
            legatum_saves_keep(
                dir_c.as_ptr(),
                bad_utf8.as_ptr().cast(),
                bad_utf8.as_ptr(),
                2
            ),
            0
        );

        err = ptr::null_mut();
        assert!(legatum_client_open_file(ptr::null(), 0, &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());
        assert_eq!(legatum_save_humans(ptr::null(), 0), 0);
        assert_eq!(legatum_save_humans(bad_utf8.as_ptr(), 2), 0);

        err = ptr::null_mut();
        assert!(legatum_client_open_synced(ptr::null(), 0, ptr::null(), &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        assert!(legatum_client_cloud_note(ptr::null_mut()).is_null());
        assert!(legatum_client_earlier_turns(ptr::null_mut(), ptr::null(), 0, 0).is_null());

        err = ptr::null_mut();
        assert!(
            legatum_client_load_earlier(ptr::null_mut(), ptr::null(), 0, 0, &mut err).is_null()
        );
        assert!(take_opt_cstr(err).is_some());

        assert_eq!(
            legatum_client_queue_upload(ptr::null_mut(), ptr::null()),
            -1
        );
        assert_eq!(legatum_client_feedback(ptr::null_mut(), 1), 0);
        assert_eq!(legatum_client_add_note(ptr::null_mut(), ptr::null(), 0), 0);
        assert_eq!(legatum_client_drop_last_note(ptr::null_mut()), 0);
        assert!(legatum_client_last_note(ptr::null_mut()).is_null());
        assert_eq!(
            legatum_client_seal(ptr::null_mut(), ptr::null(), 64, ptr::null()),
            0
        );
        legatum_client_free(ptr::null_mut());
    }

    // Live client boundary tests: invalid UTF-8 calls, extreme timestamps, seal px=0/u32::MAX.
    let setup_c = CString::new(fast_setup(101, 1)).unwrap();
    let mut err = ptr::null_mut();
    let client = unsafe { legatum_client_new(setup_c.as_ptr(), &mut err) };
    assert!(!client.is_null());
    assert!(err.is_null());
    unsafe {
        let bad_call: Value = serde_json::from_str(&take_cstr(legatum_client_call(
            client,
            bad_utf8.as_ptr().cast(),
        )))
        .unwrap();
        assert_eq!(bad_call["ok"], false);
        assert!(bad_call["e"].as_str().unwrap().contains("UTF-8"));

        let null_req: Value =
            serde_json::from_str(&take_cstr(legatum_client_call(client, ptr::null()))).unwrap();
        assert_eq!(null_req["ok"], false);

        // Extreme saved_at_ms & now_ms & utc_offset_s.
        for ms in [i64::MIN, -1_000_000, 0, SAVED_AT, i64::MAX] {
            let saved = take_opt_cstr(legatum_client_save(client, ms));
            assert!(saved.is_some(), "save failed for saved_at_ms={ms}");
        }
        for (now_ms, offset) in [
            (i64::MIN, i32::MIN),
            (0, 0),
            (SAVED_AT, -43_200),
            (i64::MAX, i32::MAX),
        ] {
            let earlier = take_opt_cstr(legatum_client_earlier_turns(
                client,
                dir_c.as_ptr(),
                now_ms,
                offset,
            ));
            assert!(earlier.is_some());
            let parsed: Value = serde_json::from_str(&earlier.unwrap()).unwrap();
            assert!(parsed["turns"].is_array());
        }

        // Feedback & notes boundary cases.
        assert_eq!(legatum_client_feedback(client, -1), 0);
        assert_eq!(legatum_client_feedback(client, i32::MIN), 0);
        assert_eq!(legatum_client_feedback(client, i32::MAX), 1);
        assert_eq!(legatum_client_feedback(client, 0), 0);
        assert_eq!(legatum_client_add_note(client, ptr::null(), 0), 0);
        assert_eq!(
            legatum_client_add_note(client, bad_utf8.as_ptr().cast(), 0),
            0
        );
        let emoji_note = CString::new("🏛️".repeat(700)).unwrap();
        assert_eq!(
            legatum_client_add_note(client, emoji_note.as_ptr(), i64::MAX),
            1
        );
        let last = take_opt_cstr(legatum_client_last_note(client)).unwrap();
        assert!(last.encode_utf16().count() <= 1000);
        assert_eq!(legatum_client_drop_last_note(client), 0);
        assert_eq!(legatum_client_drop_last_note(client), 0);
        assert!(legatum_client_last_note(client).is_null());

        // Cloud note returns valid JSON request.
        let note_json: Value =
            serde_json::from_str(&take_cstr(legatum_client_cloud_note(client))).unwrap();
        assert_eq!(note_json["m"], "mark");

        // Regression: legatum_client_seal must reject px == 0 and px > 1024 cleanly (no OOM).
        let terrain_c = CString::new(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../app/public/terrain")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        let out_png = CString::new(tmp.path().join("seal.png").to_str().unwrap()).unwrap();
        assert_eq!(
            legatum_client_seal(client, terrain_c.as_ptr(), 0, out_png.as_ptr()),
            0
        );
        assert_eq!(
            legatum_client_seal(client, terrain_c.as_ptr(), 1025, out_png.as_ptr()),
            0
        );
        assert_eq!(
            legatum_client_seal(client, terrain_c.as_ptr(), u32::MAX, out_png.as_ptr()),
            0
        );
        assert_eq!(
            legatum_client_seal(client, bad_utf8.as_ptr().cast(), 32, out_png.as_ptr()),
            0
        );
        assert_eq!(
            legatum_client_seal(client, terrain_c.as_ptr(), 32, bad_utf8.as_ptr().cast()),
            0
        );
        assert_eq!(
            legatum_client_seal(client, terrain_c.as_ptr(), 32, out_png.as_ptr()),
            1
        );
        legatum_client_free(client);
    }

    // ---- legatum_map_* & legatum_map_minimap* with null map, null out-ptrs, NaN/Inf ----
    unsafe {
        assert!(legatum_map_new(ptr::null_mut(), 0, 0).is_null());
        assert!(legatum_map_new(ptr::null_mut(), u32::MAX, u32::MAX).is_null());
        legatum_map_resize(ptr::null_mut(), 0, 0);
        assert_eq!(legatum_map_show(ptr::null_mut(), 0), 0);
        legatum_map_pan(ptr::null_mut(), f32::NAN, f32::INFINITY);
        legatum_map_touch(ptr::null_mut());
        legatum_map_set_still(ptr::null_mut(), 1);
        legatum_map_set_advisor_hidden(ptr::null_mut(), 1);
        legatum_map_set_advisor_hidden(ptr::null_mut(), 0);
        legatum_map_cover(ptr::null_mut(), f32::NEG_INFINITY, f32::NAN);
        assert_eq!(legatum_map_fights(ptr::null_mut()), 0.0);
        legatum_map_zoom(ptr::null_mut(), f32::NAN, f32::INFINITY, f32::NEG_INFINITY);
        assert_eq!(
            legatum_map_pick(
                ptr::null_mut(),
                f32::NAN,
                0.0,
                ptr::null_mut(),
                ptr::null_mut()
            ),
            0
        );
        assert_eq!(
            legatum_map_tap(
                ptr::null_mut(),
                0.0,
                f32::INFINITY,
                ptr::null_mut(),
                ptr::null_mut()
            ),
            0
        );
        assert_eq!(
            legatum_map_place(
                ptr::null_mut(),
                i32::MAX,
                i32::MIN,
                ptr::null_mut(),
                ptr::null_mut()
            ),
            0
        );
        legatum_map_focus(ptr::null_mut(), i32::MIN, i32::MAX, 1);
        assert_eq!(legatum_map_render(ptr::null_mut()), 0);
        assert!(legatum_map_frame(ptr::null_mut(), f64::NAN).is_null());
        assert!(legatum_map_sounds(ptr::null_mut()).is_null());
        assert_eq!(legatum_map_presented(ptr::null_mut()), 0);
        assert_eq!(
            legatum_map_set_art(ptr::null_mut(), ptr::null(), f64::NAN),
            0
        );
        assert_eq!(
            legatum_map_set_art(ptr::null_mut(), bad_utf8.as_ptr().cast(), 2.0),
            0
        );
        assert_eq!(legatum_map_showing(ptr::null_mut()), 0);
        // Regression: null width/height pointers to legatum_map_minimap must return null cleanly.
        assert!(
            legatum_map_minimap(
                ptr::null_mut(),
                100.0,
                100.0,
                2.0,
                ptr::null_mut(),
                ptr::null_mut()
            )
            .is_null()
        );
        legatum_map_minimap_free(ptr::null_mut(), u32::MAX, u32::MAX);
        legatum_map_minimap_go(ptr::null_mut(), f32::NAN, -1.0, f32::INFINITY, 0.0, 1);
        legatum_map_free(ptr::null_mut());
    }

    // ---- legatum_icon & legatum_font_unpack ----
    let mut buf = vec![0u8; 64 * 64 * 4];
    let traversal = CString::new("../../etc/passwd").unwrap();
    let valid_icon = CString::new("yield-food").unwrap();
    let terrain_c = CString::new(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/public/terrain")
            .to_str()
            .unwrap(),
    )
    .unwrap();
    unsafe {
        assert_eq!(
            legatum_icon(ptr::null(), ptr::null(), 32, ptr::null_mut()),
            0
        );
        assert_eq!(
            legatum_icon(terrain_c.as_ptr(), valid_icon.as_ptr(), 0, buf.as_mut_ptr()),
            0
        );
        assert_eq!(
            legatum_icon(
                terrain_c.as_ptr(),
                valid_icon.as_ptr(),
                1025,
                buf.as_mut_ptr()
            ),
            0
        );
        assert_eq!(
            legatum_icon(
                terrain_c.as_ptr(),
                valid_icon.as_ptr(),
                u32::MAX,
                buf.as_mut_ptr()
            ),
            0
        );
        assert_eq!(
            legatum_icon(terrain_c.as_ptr(), traversal.as_ptr(), 32, buf.as_mut_ptr()),
            0
        );
        assert_eq!(
            legatum_icon(
                terrain_c.as_ptr(),
                bad_utf8.as_ptr().cast(),
                32,
                buf.as_mut_ptr()
            ),
            0
        );
        assert_eq!(
            legatum_icon(
                terrain_c.as_ptr(),
                valid_icon.as_ptr(),
                32,
                buf.as_mut_ptr()
            ),
            1
        );

        let mut out_len = 0usize;
        assert!(legatum_font_unpack(ptr::null(), 0, &mut out_len).is_null());
        assert!(legatum_font_unpack(b"wOFF".as_ptr(), 4, ptr::null_mut()).is_null());
        // Fuzz WOFF decoder with corrupt headers and random bytes.
        let mut rng = Rng::new(0xF017_C0DE);
        let mut crafted: Vec<Vec<u8>> = vec![
            vec![],
            b"wOFF".to_vec(),
            b"wOFF\x00\x01\x00\x00\x00\x00\x00\x44\x00\xff\x00\x00".to_vec(),
            [b"wOFF".as_slice(), &[0xff; 64]].concat(),
        ];
        for n in [1, 4, 16, 44, 60, 128, 256] {
            let mut v = b"wOFF".to_vec();
            v.extend_from_slice(&rng.bytes(n));
            crafted.push(v);
            crafted.push(rng.bytes(n));
        }
        for sample in &crafted {
            let mut len = 0usize;
            let p = legatum_font_unpack(sample.as_ptr(), sample.len(), &mut len);
            if !p.is_null() {
                legatum_online_free_bytes(p, len);
            }
        }
        legatum_online_free_bytes(ptr::null_mut(), 0);
    }

    // ---- legatum_observer_* null & bad inputs ----
    unsafe {
        let mut err = ptr::null_mut();
        assert!(legatum_observer_new(ptr::null(), &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        err = ptr::null_mut();
        assert!(legatum_observer_new(bad_utf8.as_ptr().cast(), &mut err).is_null());
        assert!(take_opt_cstr(err).unwrap().contains("UTF-8"));

        // Setup with a human seat must be refused cleanly.
        err = ptr::null_mut();
        assert!(legatum_observer_new(setup_c.as_ptr(), &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        let ans: Value = serde_json::from_str(&take_cstr(legatum_observer_call(
            ptr::null_mut(),
            empty_c.as_ptr(),
        )))
        .unwrap();
        assert_eq!(ans["ok"], false);
        legatum_observer_free(ptr::null_mut());
    }

    // ---- legatum_cloud_* null & bad inputs ----
    unsafe {
        assert!(legatum_cloud_new(ptr::null(), dir_c.as_ptr()).is_null());
        assert!(legatum_cloud_new(dir_c.as_ptr(), ptr::null()).is_null());
        assert!(legatum_cloud_new(bad_utf8.as_ptr().cast(), dir_c.as_ptr()).is_null());
        let ans: Value =
            serde_json::from_str(&take_cstr(legatum_cloud_call(ptr::null_mut(), ptr::null())))
                .unwrap();
        assert_eq!(ans["ok"], false);
    }

    // ---- legatum_online_* null & bad inputs ----
    unsafe {
        assert!(legatum_online_new(ptr::null()).is_null());
        assert!(legatum_online_new(bad_utf8.as_ptr().cast()).is_null());
        assert!(legatum_online_new(empty_c.as_ptr()).is_null());

        let ans: Value = serde_json::from_str(&take_cstr(legatum_online_call(
            ptr::null_mut(),
            ptr::null(),
            f64::NAN,
        )))
        .unwrap();
        assert_eq!(ans["ok"], false);

        let ans: Value = serde_json::from_str(&take_cstr(legatum_online_receive(
            ptr::null_mut(),
            0,
            ptr::null(),
            10,
            f64::INFINITY,
        )))
        .unwrap();
        assert_eq!(ans["ok"], false);

        let ans: Value = serde_json::from_str(&take_cstr(legatum_online_choose_save(
            ptr::null_mut(),
            ptr::null(),
            0,
            f64::NEG_INFINITY,
        )))
        .unwrap();
        assert_eq!(ans["ok"], false);

        let mut err = ptr::null_mut();
        assert!(legatum_online_save(ptr::null_mut(), 0, &mut err).is_null());
        assert!(take_opt_cstr(err).is_some());

        let mut out_len = 0usize;
        assert!(legatum_online_take_out(ptr::null_mut(), &mut out_len).is_null());
        assert!(legatum_online_client(ptr::null_mut()).is_null());
        legatum_online_free(ptr::null_mut());
    }
}

// ============================================================================
// 2. SESSION, VIEW, SCREEN & OBSERVER LIFECYCLE STRESS
// ============================================================================

/// Fetch the current `PlayerView` of a local `ClientSession` via the engine JSON bridge.
fn local_player_view(session: &ClientSession) -> PlayerView {
    let ans: Value = serde_json::from_str(&call_as(
        CLIENT_OWNER,
        &json!({"m": "view", "h": session.handle(), "a": [0]}).to_string(),
    ))
    .unwrap();
    assert_eq!(ans["ok"], true, "{ans}");
    serde_json::from_str(ans["v"].as_str().unwrap()).unwrap()
}

/// Start an online guest `Online` FFI handle already connected and seeded with a custom `PlayerView`
/// (allowing us to drive eliminated, finished, all-fog, and hostile-validation states end-to-end).
struct GuestHarness {
    online: *mut legatum_native::online::Online,
    gen_id: u32,
}

impl GuestHarness {
    fn with_view(room: &str, view: &PlayerView, welcome_orders: Value) -> Self {
        let cfg = CString::new(
            json!({
                "relay": "https://relay.example.test",
                "build": "test-build",
                "rules_version": RULES_VERSION,
                "protocol": 1,
                "name": "GuestPlayer",
                "kept": {
                    "room": room,
                    "seat": 0,
                    "name": "GuestPlayer",
                    "token": "tok-1"
                }
            })
            .to_string(),
        )
        .unwrap();
        let online = unsafe { legatum_online_new(cfg.as_ptr()) };
        assert!(!online.is_null());
        let call = |req: Value, now: f64| -> Value {
            let c = CString::new(req.to_string()).unwrap();
            serde_json::from_str(&take_cstr(unsafe {
                legatum_online_call(online, c.as_ptr(), now)
            }))
            .unwrap()
        };
        let joined = call(
            json!({"m": "join", "room": room, "playing": true, "locked": false}),
            100.0,
        );
        assert_eq!(joined["ok"], true);
        let gen_id = joined["v"]["socket"]["gen"].as_u64().unwrap() as u32;
        assert_eq!(
            call(json!({"m": "opened", "gen": gen_id}), 200.0)["ok"],
            true
        );

        let welcome = json!({
            "type": "welcome",
            "seat": 0,
            "game_id": format!("game-{room}"),
            "orders": welcome_orders,
            "observer_perspectives": true
        })
        .to_string();
        let view_msg = json!({
            "type": "view",
            "view": view,
            "observer": false,
            "perspective": null
        })
        .to_string();
        for (i, msg) in [welcome, view_msg].iter().enumerate() {
            let parsed: Value = serde_json::from_str(&take_cstr(unsafe {
                legatum_online_receive(
                    online,
                    gen_id,
                    msg.as_ptr(),
                    msg.len(),
                    300.0 + i as f64 * 10.0,
                )
            }))
            .unwrap();
            assert_eq!(parsed["ok"], true, "{parsed}");
        }
        assert!(!unsafe { legatum_online_client(online) }.is_null());
        Self { online, gen_id }
    }

    fn session_mut(&mut self) -> &mut ClientSession {
        let ptr = unsafe { legatum_online_client(self.online) };
        assert!(!ptr.is_null());
        // SAFETY: owned by `self.online` and accessed exclusively via `&mut self`.
        unsafe { &mut *ptr }
    }

    fn pump(&self, now: f64) {
        let c = CString::new(r#"{"m":"pump"}"#).unwrap();
        let parsed: Value = serde_json::from_str(&take_cstr(unsafe {
            legatum_online_call(self.online, c.as_ptr(), now)
        }))
        .unwrap();
        assert_eq!(parsed["ok"], true);
    }

    fn try_receive_json(&self, msg: Value, now: f64) -> Value {
        let s = msg.to_string();
        serde_json::from_str(&take_cstr(unsafe {
            legatum_online_receive(self.online, self.gen_id, s.as_ptr(), s.len(), now)
        }))
        .unwrap()
    }

    fn receive_json(&self, msg: Value, now: f64) {
        let parsed = self.try_receive_json(msg, now);
        assert_eq!(parsed["ok"], true, "{parsed}");
    }
}

impl Drop for GuestHarness {
    fn drop(&mut self) {
        unsafe { legatum_online_free(self.online) };
    }
}

/// Sweep every screen and major request category on a live `ClientSession`, asserting valid JSON
/// serialization and zero panics across normal, fogged, boundary, eliminated, and finished states.
fn sweep_all_screens(session: &mut ClientSession, view: &PlayerView, label: &str) {
    let view = view.clone();
    let own_city = view
        .cities
        .iter()
        .find(|c| c.owner == view.me)
        .map(|c| c.id);
    let foreign_city = view
        .cities
        .iter()
        .find(|c| c.owner != view.me)
        .map(|c| c.id);
    let own_unit = view.units.iter().find(|u| u.owner == view.me).map(|u| u.id);
    let own_plane = view
        .aircraft
        .iter()
        .find(|a| a.owner == view.me)
        .map(|a| a.id);
    let other_team = view
        .players
        .iter()
        .find(|p| p.team != view.team)
        .map(|p| p.team);
    let teammate = view
        .players
        .iter()
        .find(|p| p.team == view.team && p.id != view.me)
        .map(|p| p.id);
    let fog_hex = view
        .tiles
        .iter()
        .enumerate()
        .find(|(_, t)| !t.visible)
        .map(|(i, _)| {
            let w = view.width.max(1) as usize;
            Hex::from_offset((i % w) as i32, (i / w) as i32)
        })
        .unwrap_or_else(|| Hex::new(0, 0));

    let mut requests: Vec<Value> = vec![
        json!({"m": "snapshot"}),
        // Dismiss any waiting moments so pages can open.
        json!({"m": "dismiss_moment", "rest": true}),
        // Unit selection, cycling, decisions, orders, unit page.
        json!({"m": "next_unit"}),
        json!({"m": "next_decision"}),
        json!({"m": "deselect"}),
        json!({"m": "select_unit", "unit": 999_999}),
        json!({"m": "select_city", "city": 999_999}),
        json!({"m": "confirm", "unit": 999_999, "target": {"q": 0, "r": 0}, "ranged": false}),
        json!({"m": "cancel_order"}),
        json!({"m": "rename", "unit": 999_999, "name": "Legio X 🏛️"}),
        json!({"m": "cancel_rename", "unit": 999_999}),
        json!({"m": "cancel_promotion", "unit": 999_999}),
        // Look & taps on fogged, explored, and extreme out-of-bounds hexes.
        json!({"m": "tap", "hex": fog_hex}),
        json!({"m": "tap", "hex": {"q": -999, "r": 999}, "settling": true}),
        json!({"m": "tap", "hex": {"q": i32::MAX, "r": i32::MIN}}),
        // Lists, report, top bar, turn list, advisor.
        json!({"m": "open_cities"}),
        json!({"m": "close_page"}),
        json!({"m": "open_army"}),
        json!({"m": "close_page"}),
        json!({"m": "open_report"}),
        json!({"m": "close_page"}),
        json!({"m": "open_gold"}),
        json!({"m": "close_page"}),
        json!({"m": "open_this_turn"}),
        json!({"m": "open_decision", "decision": "nonexistent"}),
        json!({"m": "cancel_given", "orders": "[]"}),
        json!({"m": "put_back", "orders": "[]"}),
        json!({"m": "undo", "id": 999_999}),
        json!({"m": "close_page"}),
        json!({"m": "advisor_on", "on": true}),
        json!({"m": "advisor_seen", "id": "intro"}),
        json!({"m": "advisor_skip", "id": "intro"}),
        json!({"m": "advisor_reset"}),
        // Research page & sub-requests.
        json!({"m": "open_research"}),
        json!({"m": "open_tech", "tech": "BronzeWorking"}),
        json!({"m": "close_tech", "all": true}),
        json!({"m": "close_picker"}),
        // Production page with invalid city (picker stays closed).
        json!({"m": "open_production", "city": 999_999}),
        json!({"m": "close_picker"}),
        // Rivals, ledger, empire, deals, diplomacy & coalition.
        json!({"m": "open_rivals"}),
        json!({"m": "open_ledger"}),
        json!({"m": "pledge_coalition"}),
        json!({"m": "join_coalition"}),
        json!({"m": "cancel_coalition", "part": "pledge", "team": 0}),
        json!({"m": "open_empire", "team": 250}),
        json!({"m": "open_deal", "team": 250, "gold": i32::MAX}),
        json!({"m": "deal_term", "key": "gold", "mine": true, "amount": i32::MIN}),
        json!({"m": "deal_term", "key": "nope", "mine": false, "amount": 50}),
        json!({"m": "deal_take_it"}),
        json!({"m": "offer_deal"}),
        json!({"m": "close_deal"}),
        json!({"m": "close_rivals"}),
        json!({"m": "give_gold", "team": 250, "amount": -100}),
        json!({"m": "cancel_gift", "team": 250}),
        json!({"m": "cancel_diplomacy", "team": 250}),
        json!({"m": "cancel_answer", "proposal": 999_999}),
        // Team & Age cards.
        json!({"m": "open_teammate", "player": 250}),
        json!({"m": "give_gold_to", "to": 250, "amount": 50}),
        json!({"m": "cancel_gift_to", "to": 250}),
        json!({"m": "open_age_pay", "era": 0}),
        json!({"m": "open_age_pay", "era": 255}),
        json!({"m": "pick_veteran", "unit": 999_999}),
        json!({"m": "pay_age_card"}),
        json!({"m": "cancel_age_payment"}),
        json!({"m": "close_page"}),
        // Economy goal & misc.
        json!({"m": "open_goal"}),
        json!({"m": "close_page"}),
        // Air & campaigns (invalid IDs + real plane if any).
        json!({"m": "open_air", "plane": 999_999}),
        json!({"m": "stop_aim"}),
        json!({"m": "air_strike", "plane": 999_999, "target": {"q": 0, "r": 0}}),
        json!({"m": "air_recon", "plane": 999_999, "target": {"q": 0, "r": 0}}),
        json!({"m": "rebase", "plane": 999_999, "to": 999_999}),
        json!({"m": "upgrade_aircraft", "plane": 999_999}),
        json!({"m": "hold_air", "plane": 999_999, "on": true}),
        json!({"m": "cancel_air_order", "plane": 999_999}),
        json!({"m": "disband_aircraft", "plane": 999_999, "on": true}),
        json!({"m": "set_campaign", "units": [999_999], "city": 999_999}),
        json!({"m": "launch_campaign"}),
        json!({"m": "decline_campaign"}),
        // Moments & end screen.
        json!({"m": "show_end"}),
        json!({"m": "dismiss_moment", "rest": true}),
        // Supplies & lenses.
        json!({"m": "open_supply", "resource": "Iron"}),
        json!({"m": "open_supply", "resource": "Niter"}),
        json!({"m": "open_supply", "resource": "Coal"}),
        json!({"m": "open_supply", "resource": "Oil"}),
        json!({"m": "open_supply", "resource": "Silicon"}),
        json!({"m": "close_page"}),
    ];

    for lens in ["settle", "default"] {
        requests.push(json!({"m": "set_lens", "lens": lens}));
    }

    if let Some(city) = own_city {
        requests.extend([
            json!({"m": "select_city", "city": city}),
            json!({"m": "open_city", "city": city}),
            json!({"m": "buy_tile", "city": city, "tile": {"q": 999, "r": 999}, "on": true}),
            json!({"m": "open_production", "city": city}),
            json!({"m": "close_build"}),
            json!({"m": "close_picker"}),
            json!({"m": "automate", "city": city, "on": true}),
            json!({"m": "automate", "city": city, "on": false}),
            json!({"m": "close_page", "city": city}),
        ]);
    }
    if let Some(city) = foreign_city {
        requests.extend([
            json!({"m": "open_city", "city": city}),
            json!({"m": "look_attack", "city": city}),
            json!({"m": "look_shoot", "city": city}),
            json!({"m": "look_war", "city": city}),
        ]);
    }
    if let Some(unit) = own_unit {
        requests.extend([
            json!({"m": "select_unit", "unit": unit}),
            json!({"m": "unit_order", "unit": unit, "do": "page"}),
            json!({"m": "close_page"}),
            json!({"m": "skip", "unit": unit, "on": true}),
            json!({"m": "select_unit", "unit": unit}),
            json!({"m": "skip", "unit": unit, "on": false}),
            json!({"m": "select_unit", "unit": unit}),
            json!({"m": "sleep", "unit": unit, "on": true}),
            json!({"m": "select_unit", "unit": unit}),
            json!({"m": "sleep", "unit": unit, "on": false}),
            json!({"m": "select_unit", "unit": unit}),
            json!({"m": "found", "unit": unit, "on": true}),
            json!({"m": "select_unit", "unit": unit}),
            json!({"m": "found", "unit": unit, "on": false}),
        ]);
    }
    if let Some(plane) = own_plane {
        requests.push(json!({"m": "open_air", "plane": plane}));
        requests.push(json!({"m": "close_page"}));
    }
    if let Some(team) = other_team {
        requests.extend([
            json!({"m": "open_empire", "team": team}),
            json!({"m": "open_deal", "team": team, "gold": 50}),
            json!({"m": "deal_kind", "kind": "OpenBorders"}),
            json!({"m": "deal_term", "key": "gold", "mine": true, "amount": 25}),
            json!({"m": "deal_take_it"}),
            json!({"m": "close_deal"}),
            json!({"m": "close_rivals"}),
        ]);
    }
    if let Some(ally) = teammate {
        requests.extend([
            json!({"m": "open_teammate", "player": ally}),
            json!({"m": "close_page"}),
        ]);
    }

    // Every valid request in the sweep MUST dispatch cleanly and serialize to a JSON object.
    for req in requests {
        let raw = req.to_string();
        let snap = session
            .call(&raw)
            .unwrap_or_else(|e| panic!("{label}: valid request failed for {raw}: {e}"));
        let val = serde_json::to_value(&snap)
            .unwrap_or_else(|e| panic!("{label}: snapshot serialize failed for {raw}: {e}"));
        assert!(val.is_object(), "{label}: snapshot must be JSON object");
    }

    // Separate expected-error probes: invalid enums, missing required fields, and unknown methods
    // must fail cleanly with a structured error (never an internal panic).
    let expected_error_probes = [
        json!({"m": "set_lens", "lens": "InvalidLens"}),
        json!({"m": "unit_order", "do": "page"}),
        json!({"m": "close_build"}),
        json!({"m": "open_supply", "resource": "Horses"}),
        json!({"m": "unknown_screen_request"}),
    ];
    for probe in expected_error_probes {
        let raw = probe.to_string();
        let err = session
            .call(&raw)
            .expect_err(&format!("{label}: expected error for probe {raw}"));
        assert!(
            !err.starts_with("internal error:"),
            "{label}: panic on probe {raw}: {err}"
        );
    }

    // Also exercise WorldMap (minimap & world_snapshot) directly against this view, including
    // regression checks for NaN/Inf/0/negative sizes, checked pixel budgets, and live null
    // output-pointer guards.
    let _ws = world_snapshot(&view);
    let mut wm = WorldMap::default();
    wm.set_view(Arc::new(view));
    assert!(
        wm.draw(120.0, 90.0, 2.0, Some([0.0, 0.0, 200.0, 150.0]))
            .is_some()
    );
    assert!(wm.world_point(120.0, 90.0, 60.0, 45.0).is_some());
    for (mw, mh, dpr, x, y) in [
        (0.0, 90.0, 1.0, 0.0, 0.0),
        (120.0, 0.0, 1.0, 0.0, 0.0),
        (-10.0, 90.0, 1.0, 0.0, 0.0),
        (120.0, -5.0, 1.0, 0.0, 0.0),
        (f32::NAN, 90.0, 1.0, 0.0, 0.0),
        (120.0, f32::INFINITY, 1.0, 0.0, 0.0),
        (120.0, 90.0, 0.0, 0.0, 0.0),
        (120.0, 90.0, -2.0, 0.0, 0.0),
        (120.0, 90.0, f32::NAN, 0.0, 0.0),
        (120.0, 90.0, f32::INFINITY, f32::NAN, f32::INFINITY),
        // Large finite scaled sizes that exceed MAX_MINIMAP_DIM or MAX_MINIMAP_PIXELS:
        (10_000.0, 10_000.0, 2.0, 0.0, 0.0),
        (3_500.0, 3_500.0, 1.0, 0.0, 0.0),
        (120.0, 90.0, 1e10, 0.0, 0.0),
        (f32::MAX, f32::MAX, 3.0, 0.0, 0.0),
    ] {
        assert!(
            wm.draw(mw, mh, dpr, None).is_none(),
            "{label}: invalid or oversized draw dims ({mw}, {mh}, {dpr}) must return None"
        );
        let _ = wm.world_point(mw, mh, x, y);
    }

    // Exercise the exact output-pointer null guard used by `legatum_map_minimap` against a LIVE
    // non-null `WorldMap` (not just a null `NativeMap`).
    unsafe {
        let mut w: u32 = 0xDEAD_BEEF;
        let mut h: u32 = 0xCAFE_BABE;
        assert!(
            write_minimap_raw(&mut wm, 120.0, 90.0, 2.0, None, ptr::null_mut(), &mut h).is_null()
        );
        assert_eq!(
            h, 0xCAFE_BABE,
            "{label}: height must stay untouched on null width"
        );
        assert!(
            write_minimap_raw(&mut wm, 120.0, 90.0, 2.0, None, &mut w, ptr::null_mut()).is_null()
        );
        assert_eq!(
            w, 0xDEAD_BEEF,
            "{label}: width must stay untouched on null height"
        );
        assert!(
            write_minimap_raw(
                &mut wm,
                120.0,
                90.0,
                2.0,
                None,
                ptr::null_mut(),
                ptr::null_mut()
            )
            .is_null()
        );

        let px = write_minimap_raw(&mut wm, 120.0, 90.0, 2.0, None, &mut w, &mut h);
        assert!(
            !px.is_null(),
            "{label}: live write_minimap_raw must render valid dims"
        );
        assert!(w > 0 && h > 0);
        legatum_map_minimap_free(px, w, h);
    }
}

#[test]
fn session_multiturn_screen_sweep_determinism_and_boundary_views() {
    let setup = fast_setup(3291, 1);
    let mut s1 = ClientSession::new(&setup).unwrap();
    let mut s2 = ClientSession::new(&setup).unwrap();

    // Disable background thread nondeterminism of `plan_ahead` status label while checking exact snapshots.
    s1.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    s2.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();

    // Early game sweep on turn 1.
    let v1 = local_player_view(&s1);
    sweep_all_screens(&mut s1, &v1, "turn-1");
    let v2 = local_player_view(&s2);
    sweep_all_screens(&mut s2, &v2, "turn-1-det");

    // Advance 12 turns into mid-game (settling, building, researching, scouting, combat),
    // sweeping every screen at early and mid-game checkpoints.
    let tmp = TempDir::new("autosave-turns");
    for turn in 1..=12 {
        for s in [&mut s1, &mut s2] {
            // Pick a build if any city is idle, and a tech if research is idle.
            let snap = s.call(r#"{"m":"dismiss_moment","rest":true}"#).unwrap();
            if let Some(city) = snap.cities.first() {
                let p = s
                    .call(&json!({"m": "open_production", "city": city.id}).to_string())
                    .unwrap();
                if let Some(page) = p.production_page
                    && let Some(item) = page.rows.first().map(|r| r.item)
                {
                    let _ =
                        s.call(&json!({"m": "build", "city": city.id, "item": item}).to_string());
                }
                let _ = s.call(r#"{"m":"close_picker"}"#);
            }
            if snap.research.queue.is_empty() {
                let r = s.call(r#"{"m":"open_research"}"#).unwrap();
                if let Some(page) = r.research_page
                    && let Some(tech) = page
                        .eras
                        .iter()
                        .flat_map(|e| &e.techs)
                        .find(|t| {
                            t.state == legatum_native::session::research_page::TechState::Open
                        })
                        .map(|t| t.tech)
                {
                    let _ = s.call(&json!({"m": "research", "tech": tech}).to_string());
                }
                let _ = s.call(r#"{"m":"close_picker"}"#);
            }
            // Move or found with the first waiting unit when possible.
            let next = s.call(r#"{"m":"next_unit"}"#).unwrap();
            if let Some(legatum_native::session::Selected::Unit { id, found, .. }) = next.selected {
                if found.as_ref().is_some_and(|f| f.ok) {
                    let _ = s.call(&json!({"m": "found", "unit": id, "on": true}).to_string());
                } else if let Some(&dest) = next.reach.first() {
                    let _ = s.call(&json!({"m": "tap", "hex": dest}).to_string());
                    let _ = s.call(&json!({"m": "tap", "hex": dest}).to_string());
                }
            }
            s.call(r#"{"m":"end_turn"}"#).unwrap();
        }
        if turn == 6 || turn == 12 {
            s1.autosave(tmp.path(), SAVED_AT + i64::from(turn) * 60_000)
                .unwrap();
            let v1 = local_player_view(&s1);
            sweep_all_screens(&mut s1, &v1, &format!("turn-{turn}"));
            let v2 = local_player_view(&s2);
            sweep_all_screens(&mut s2, &v2, &format!("turn-{turn}-det"));
        }
    }

    // Determinism check: snapshots (modulo wall-clock `last_turn.ms`), engine hashes, and saves
    // (modulo wall-clock `archive` metadata) match identically.
    let mut snap1 = serde_json::to_value(s1.call(r#"{"m":"snapshot"}"#).unwrap()).unwrap();
    let mut snap2 = serde_json::to_value(s2.call(r#"{"m":"snapshot"}"#).unwrap()).unwrap();
    for snap in [&mut snap1, &mut snap2] {
        if let Some(last) = snap.get_mut("last_turn").and_then(Value::as_object_mut) {
            last.remove("ms");
        }
    }
    assert_eq!(snap1, snap2, "snapshots must be deterministic");
    let strip_archive = |raw: String| -> (Value, Value) {
        let mut env: Value = serde_json::from_str(&raw).unwrap();
        let mut game: Value = serde_json::from_str(env["game"].as_str().unwrap()).unwrap();
        game.as_object_mut().unwrap().remove("archive");
        env.as_object_mut().unwrap().remove("game");
        (env, game)
    };
    assert_eq!(
        strip_archive(s1.save(SAVED_AT).unwrap()),
        strip_archive(s2.save(SAVED_AT).unwrap()),
        "saves must be deterministic across all game state and AI memory"
    );

    // Earlier turns & rewind flow via C ABI.
    let loaded = ClientSession::continue_newest(tmp.path()).unwrap();
    let earlier = loaded.earlier_turns(tmp.path(), SAVED_AT + 1_000_000, 0);
    assert!(!earlier.turns.is_empty());
    let mut rewound = loaded
        .load_earlier(tmp.path(), earlier.turns[0].turn, SAVED_AT + 2_000_000)
        .unwrap();
    assert_eq!(
        rewound.call(r#"{"m":"snapshot"}"#).unwrap().turn,
        earlier.turns[0].turn
    );

    // 2-human permanent team setup exercises Teammate & AgePay screens.
    let mut team_session = ClientSession::new(&fast_setup(3292, 2)).unwrap();
    let tv = local_player_view(&team_session);
    sweep_all_screens(&mut team_session, &tv, "team-2h");

    // Eliminated, finished, empty-unit/city, and all-fogged boundary PlayerViews via online guest FFI.
    let base_view = local_player_view(&s1);

    let mut eliminated_view = base_view.clone();
    eliminated_view
        .cities
        .retain(|c| c.owner != eliminated_view.me);
    eliminated_view
        .units
        .retain(|u| u.owner != eliminated_view.me);
    eliminated_view.aircraft.clear();
    if let Some(me) = eliminated_view
        .players
        .iter_mut()
        .find(|p| p.id == eliminated_view.me)
    {
        me.alive = false;
    }
    let mut elim_guest = GuestHarness::with_view("elim", &eliminated_view, json!([]));
    sweep_all_screens(elim_guest.session_mut(), &eliminated_view, "eliminated");

    let mut finished_fog_view = base_view.clone();
    finished_fog_view.finished = true;
    finished_fog_view.cities.clear();
    finished_fog_view.units.clear();
    finished_fog_view.aircraft.clear();
    for tile in &mut finished_fog_view.tiles {
        tile.visible = false;
        tile.explored = false;
    }
    let mut fin_guest = GuestHarness::with_view("finfog", &finished_fog_view, json!([]));
    sweep_all_screens(
        fin_guest.session_mut(),
        &finished_fog_view,
        "finished-all-fog",
    );

    // Regression: a live guest session receiving a hostile view update with no player matching
    // `view.me` must NOT abort/panic in `legatum_client_seal`; it must return 0 without writing.
    let seal_guest = GuestHarness::with_view("seal-missing-me", &base_view, json!([]));
    let terrain_c = CString::new(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/public/terrain")
            .to_str()
            .unwrap(),
    )
    .unwrap();
    let ok_seal_path = tmp.path().join("guest-seal-ok.png");
    let ok_seal_c = CString::new(ok_seal_path.to_str().unwrap()).unwrap();
    let client_ptr = unsafe { legatum_online_client(seal_guest.online) };
    assert!(!client_ptr.is_null());
    assert_eq!(
        unsafe { legatum_client_seal(client_ptr, terrain_c.as_ptr(), 32, ok_seal_c.as_ptr()) },
        1
    );
    assert!(ok_seal_path.exists());

    let mut missing_me_view = base_view;
    missing_me_view
        .players
        .retain(|p| p.id != missing_me_view.me);
    let _recv = seal_guest.try_receive_json(
        json!({
            "type": "view",
            "view": missing_me_view,
            "observer": false,
            "perspective": null
        }),
        400.0,
    );
    let missing_seal_path = tmp.path().join("guest-seal-missing-me.png");
    let missing_seal_c = CString::new(missing_seal_path.to_str().unwrap()).unwrap();
    let client_ptr_after = unsafe { legatum_online_client(seal_guest.online) };
    assert!(!client_ptr_after.is_null());
    // Verify the live session actually holds the view missing `me` (guarded snapshot hits `known player`).
    let snap_req = CString::new(r#"{"m":"snapshot"}"#).unwrap();
    let snap_ans: Value = serde_json::from_str(&take_cstr(unsafe {
        legatum_client_call(client_ptr_after, snap_req.as_ptr())
    }))
    .unwrap();
    assert_eq!(snap_ans["ok"], false);
    assert!(
        snap_ans["e"].as_str().unwrap().contains("known player"),
        "expected missing-me view precondition in snapshot, got: {snap_ans}"
    );
    assert_eq!(
        unsafe {
            legatum_client_seal(
                client_ptr_after,
                terrain_c.as_ptr(),
                32,
                missing_seal_c.as_ptr(),
            )
        },
        0,
        "legatum_client_seal must return 0 cleanly when view.me is absent from players"
    );
    assert!(
        !missing_seal_path.exists(),
        "legatum_client_seal must not write a file when view.me is missing"
    );
}

#[test]
fn observer_c_abi_lifecycle_perspectives_and_rewind_determinism() {
    let ai_only = CString::new(fast_setup(4404, 0)).unwrap();
    let mut err = ptr::null_mut();
    let obs = unsafe { legatum_observer_new(ai_only.as_ptr(), &mut err) };
    assert!(!obs.is_null());
    assert!(err.is_null());

    let call_obs = |req: Value| -> Value {
        let c = CString::new(req.to_string()).unwrap();
        let raw = unsafe { legatum_observer_call(obs, c.as_ptr()) };
        serde_json::from_str(&take_cstr(raw)).unwrap()
    };

    // Malformed & invalid UTF-8 observer requests fail cleanly.
    let bad_utf8 = b"\xff\xfe\x00";
    let bad: Value = serde_json::from_str(&take_cstr(unsafe {
        legatum_observer_call(obs, bad_utf8.as_ptr().cast())
    }))
    .unwrap();
    assert_eq!(bad["ok"], false);
    assert_eq!(call_obs(json!({"m": "nope"}))["ok"], false);

    // Back at turn 1 is a safe no-op.
    let s0 = call_obs(json!({"m": "back"}));
    assert_eq!(s0["ok"], true);
    assert_eq!(s0["v"]["turn"], 1);

    // Step forward 5 turns, toggle speed/still/play, switch perspectives including out-of-range.
    let mut hashes = Vec::new();
    for i in 0..5 {
        let snap = call_obs(json!({"m": "step"}));
        assert_eq!(snap["ok"], true, "step {i}: {snap}");
        let hash = unsafe { &*obs }.hash();
        hashes.push((snap["v"]["turn"].as_u64().unwrap(), hash));
        let _ = call_obs(json!({"m": "speed"}));
        let _ = call_obs(json!({"m": "still", "on": i % 2 == 0}));
        let _ = call_obs(json!({"m": "play", "on": i % 2 == 1}));
        let _ = call_obs(json!({"m": "perspective", "who": i as u8}));
        // Out-of-range perspective must fail cleanly without crashing or corrupting state.
        let oob = call_obs(json!({"m": "perspective", "who": 250}));
        assert_eq!(oob["ok"], false);
        let god = call_obs(json!({"m": "perspective", "who": null}));
        assert_eq!(god["ok"], true);
    }

    // Stepping back and forward again restores the exact recorded state hashes.
    for _ in 0..3 {
        assert_eq!(call_obs(json!({"m": "back"}))["ok"], true);
    }
    for (expected_turn, expected_hash) in &hashes[2..] {
        let snap = call_obs(json!({"m": "step"}));
        assert_eq!(snap["ok"], true);
        assert_eq!(snap["v"]["turn"].as_u64().unwrap(), *expected_turn);
        assert_eq!(unsafe { &*obs }.hash(), *expected_hash);
    }

    unsafe { legatum_observer_free(obs) };
}

// ============================================================================
// 3. ONLINE, CLOUD & SAVES STATE-MACHINE FUZZING
// ============================================================================

#[test]
fn online_protocol_frames_chunks_timestamps_and_validation_fuzzing() {
    // ---- Wire framing & chunking regression tests ----
    for short in [0usize, 1, 2, 3, 4] {
        assert!(decode_frame(&vec![0xAA; short]).is_none());
    }
    let frame = encode_frame(42, KIND_DATA, b"hello");
    assert_eq!(
        decode_frame(&frame),
        Some((42, KIND_DATA, b"hello".as_slice()))
    );

    // Regression: chunk_text with limit 0..=3 on multibyte UTF-8 must terminate and round-trip!
    let multi = "αβγ🏛️日本語é";
    for limit in [0usize, 1, 2, 3, 4, 5, 16] {
        let chunks = chunk_text(multi, 7, limit);
        assert!(!chunks.is_empty());
        let mut r = Reassembly::default();
        let mut reassembled = None;
        for c in &chunks {
            if let Some(done) = r.take(c) {
                reassembled = Some(done);
            }
        }
        assert_eq!(
            reassembled.as_deref(),
            Some(multi),
            "chunk_text failed round-trip at limit={limit}"
        );
    }

    // Corrupted, out-of-order, duplicate, zero-piece, over-piece, and oversized chunk streams.
    let mut r = Reassembly::default();
    let hostile_chunks = [
        r#"{"type":"chunk","id":1,"i":0,"n":0,"data":"a"}"#.to_string(),
        r#"{"type":"chunk","id":1,"i":0,"n":1025,"data":"a"}"#.to_string(),
        r#"{"type":"chunk","id":1,"i":2,"n":2,"data":"a"}"#.to_string(),
        r#"{"type":"chunk","id":1,"i":1,"n":2,"data":"b"}"#.to_string(),
        r#"{"type":"chunk","id":1,"i":0,"n":2,"data":"a"}"#.to_string(),
        r#"{"type":"chunk","id":2,"i":1,"n":2,"data":"wrong-id"}"#.to_string(),
        r#"{"type":"chunk","id":3,"i":0,"n":2,"data":"a"}"#.to_string(),
        r#"{"type":"chunk","id":3,"i":0,"n":2,"data":"dup0"}"#.to_string(),
        r#"{"type":"chunk","id":3,"i":1,"n":3,"data":"wrong-n"}"#.to_string(),
        r#"{"type":"chunk","bad":true}"#.to_string(),
    ];
    for c in &hostile_chunks {
        let _ = r.take(c);
    }
    // Oversized reassembly (>16 MB): deliver ALL 40/40 chunks so the sequence would have
    // completed if the 16 MB cap were absent, asserting every chunk returns None.
    let big_piece = "x".repeat(512 * 1024);
    for i in 0..40u64 {
        let msg = format!(r#"{{"type":"chunk","id":99,"i":{i},"n":40,"data":"{big_piece}"}}"#);
        assert!(
            r.take(&msg).is_none(),
            "oversized chunk {i}/40 must never complete"
        );
    }
    // Reassembly recovers cleanly for a subsequent valid chunked message.
    let recovery = chunk_text("recovered-after-oversize", 100, 8);
    let mut recovered = None;
    for c in &recovery {
        if let Some(done) = r.take(c) {
            recovered = Some(done);
        }
    }
    assert_eq!(recovered.as_deref(), Some("recovered-after-oversize"));

    // Lobby JSON parser fuzzing.
    for body in [
        "",
        "not json",
        "{}",
        r#"{"rooms":null}"#,
        r#"{"rooms":[123,null,{},{"room":"abcd","players":-5,"turn":1e30,"locked":"yes"}]}"#,
    ] {
        let _ = parse_lobby(body);
    }

    // ---- SeatLink adversarial message, checked perspective/timer casts & reconnect fuzzing ----
    let base_session = ClientSession::new(&fast_setup(555, 1)).unwrap();
    let view = local_player_view(&base_session);

    let mut link = SeatLink::new("Tester", false);
    assert_eq!(backoff_ms(0), 500.0);
    assert_eq!(backoff_ms(u32::MAX), 8000.0);
    link.opened(0.0);

    // Checked casts on a VALID deserializable PlayerView + seats message:
    // perspective=256 must map to None (never truncate to Some(0)), and
    // turn_seconds_left=u64::MAX must map to None (never truncate to u32::MAX).
    link.receive(
        &json!({"type": "welcome", "seat": 0, "game_id": "g-checked", "orders": []}).to_string(),
    );
    link.receive(
        &json!({"type": "view", "view": &view, "observer": true, "perspective": 256}).to_string(),
    );
    match link.events.pop_front() {
        Some(GameEvent::View { watch, .. }) => {
            assert!(watch.observer);
            assert_eq!(
                watch.perspective, None,
                "perspective 256 must not truncate to player 0"
            );
        }
        other => panic!("expected GameEvent::View for perspective=256, got {other:?}"),
    }
    link.receive(
        &json!({"type": "view", "view": &view, "observer": true, "perspective": 2}).to_string(),
    );
    match link.events.pop_front() {
        Some(GameEvent::View { watch, .. }) => {
            assert!(watch.observer);
            assert_eq!(watch.perspective, Some(2));
        }
        other => panic!("expected GameEvent::View for perspective=2, got {other:?}"),
    }
    link.receive(&json!({"type": "seats", "seats": [], "turn_seconds_left": u64::MAX}).to_string());
    assert_eq!(link.seconds_left, None);
    match link.events.pop_front() {
        Some(GameEvent::Seats { seconds_left, .. }) => {
            assert_eq!(
                seconds_left, None,
                "u64::MAX turn_seconds_left must not truncate to u32::MAX"
            );
        }
        other => panic!("expected GameEvent::Seats for u64::MAX timer, got {other:?}"),
    }
    link.receive(&json!({"type": "seats", "seats": [], "turn_seconds_left": 90}).to_string());
    assert_eq!(link.seconds_left, Some(90));
    match link.events.pop_front() {
        Some(GameEvent::Seats { seconds_left, .. }) => assert_eq!(seconds_left, Some(90)),
        other => panic!("expected GameEvent::Seats for valid timer, got {other:?}"),
    }

    let bad_server_msgs = [
        "",
        "{truncated",
        "[]",
        r#"{"type":"view","view":{"garbage":true}}"#,
        r#"{"type":"welcome","seat":0,"game_id":"g1","orders":"not-an-array"}"#,
        r#"{"type":"view","view":{"garbage":true},"observer":true,"perspective":256}"#,
        r#"{"type":"seats","seats":"bad","turn_seconds_left":18446744073709551615}"#,
        r#"{"type":"turn","turn":0}"#,
        r#"{"type":"validation","errors":"bad"}"#,
        r#"{"type":"forecast","req_id":"bad","forecast":null}"#,
        r#"{"type":"error","code":"unknown_code","message":"oops"}"#,
        r#"{"type":"error","code":"join_code_needed","message":""}"#,
        r#"{"type":"error","code":"wrong_join_code","message":""}"#,
        r#"{"type":"error","code":"removed","message":""}"#,
        r#"{"type":"error","code":"invalid_seat_credential","message":""}"#,
        r#"{"type":"error","code":"seat_taken","message":""}"#,
    ];
    for msg in bad_server_msgs {
        link.receive(msg);
    }
    link.closed(1000, "", 50.0);
    assert_eq!(link.conn, Conn::Taken);
    link.restart();
    link.closed(1013, "too many connections from one address", 100.0);
    assert_eq!(link.conn, Conn::Closed);
    link.restart();
    link.closed(4029, "rate", 200.0);
    link.closed(4029, "rate", 35_000.0);
    assert!(link.stopped);

    // ---- Regression: hostile online validation error with OOB index in edit_plan ----
    let unit = view.units.iter().find(|u| u.owner == view.me).unwrap().id;
    let mut guest = GuestHarness::with_view("oob-val", &view, json!([]));
    // Select our unit and queue SkipUnit so `pump()` transmits it to the host and pushes it onto `validating`.
    guest
        .session_mut()
        .call(&json!({"m": "select_unit", "unit": unit}).to_string())
        .unwrap();
    let after_skip = guest
        .session_mut()
        .call(&json!({"m": "skip", "unit": unit, "on": true}).to_string())
        .unwrap();
    assert!(
        after_skip.orders.contains(&Order::SkipUnit { unit }),
        "expected SkipUnit to be queued before validation"
    );
    guest.pump(400.0);
    // Host replies with a hostile validation error whose `index` (99999) is out of bounds.
    guest.receive_json(
        json!({
            "type": "validation",
            "errors": [{"index": 99_999, "message": "hostile out-of-bounds error"}]
        }),
        450.0,
    );
    // Assert the host notice arrived and SkipUnit remained queued despite the OOB error index.
    let after_val = guest.session_mut().call(r#"{"m":"snapshot"}"#).unwrap();
    assert_eq!(
        after_val.notice.as_deref(),
        Some("hostile out-of-bounds error")
    );
    assert!(after_val.orders.contains(&Order::SkipUnit { unit }));

    // Skip advanced selection to another unit; explicitly reselect `unit` so SleepUnit actually
    // enters `edit_plan` (and reads the cached OOB validation error without panicking!).
    let reselected = guest
        .session_mut()
        .call(&json!({"m": "select_unit", "unit": unit}).to_string())
        .unwrap();
    assert!(matches!(
        reselected.selected,
        Some(legatum_native::session::Selected::Unit { id, .. }) if id == unit
    ));
    let after_sleep = guest
        .session_mut()
        .call(&json!({"m": "sleep", "unit": unit, "on": true}).to_string())
        .unwrap();
    assert_eq!(after_sleep.notice, None);
    assert!(
        !after_sleep.orders.contains(&Order::SkipUnit { unit }),
        "SkipUnit must be replaced by SleepUnit via edit_plan"
    );
    assert!(
        after_sleep.orders.contains(&Order::SleepUnit {
            unit,
            until_healed: false,
        }),
        "expected SleepUnit after edit_plan transition, got: {:?}",
        after_sleep.orders
    );
    // Reselect and clear SleepUnit cleanly too.
    guest
        .session_mut()
        .call(&json!({"m": "select_unit", "unit": unit}).to_string())
        .unwrap();
    let after_clear = guest
        .session_mut()
        .call(&json!({"m": "sleep", "unit": unit, "on": false}).to_string())
        .unwrap();
    assert!(!after_clear.orders.contains(&Order::SleepUnit {
        unit,
        until_healed: false,
    }));

    // Regression: guest reconnect deadline must remain finite (now + 500ms) after NaN/±Inf clocks.
    let call_guest = |req: Value, now: f64| -> Value {
        let c = CString::new(req.to_string()).unwrap();
        let raw = unsafe { legatum_online_call(guest.online, c.as_ptr(), now) };
        serde_json::from_str(&take_cstr(raw)).unwrap()
    };
    assert_eq!(call_guest(json!({"m": "tick"}), 1000.0)["ok"], true);
    assert_eq!(call_guest(json!({"m": "tick"}), f64::NAN)["ok"], true);
    assert_eq!(call_guest(json!({"m": "tick"}), f64::INFINITY)["ok"], true);
    assert_eq!(
        call_guest(json!({"m": "tick"}), f64::NEG_INFINITY)["ok"],
        true
    );
    let closed_guest = call_guest(
        json!({"m": "closed", "gen": guest.gen_id, "code": 1006, "reason": "drop"}),
        f64::INFINITY,
    );
    assert_eq!(closed_guest["ok"], true);
    assert!(closed_guest["v"]["socket"].is_null());
    assert_eq!(closed_guest["v"]["connection"], "reconnecting");
    // Before 1000 + 500ms: still waiting.
    let before_due = call_guest(json!({"m": "tick"}), 1499.0);
    assert_eq!(before_due["ok"], true);
    assert!(
        before_due["v"]["socket"].is_null(),
        "guest must not reconnect before 1500ms"
    );
    // Exactly at 1000 + 500ms: reconnect socket opens with next gen!
    let at_due = call_guest(json!({"m": "tick"}), 1500.0);
    assert_eq!(at_due["ok"], true);
    assert_eq!(
        at_due["v"]["socket"]["gen"].as_u64(),
        Some(u64::from(guest.gen_id) + 1),
        "guest must reconnect at exact 1500ms deadline after non-finite clocks"
    );

    // ---- Full Online C-ABI state-machine fuzzing (host + guest + NaN/Inf clocks + bad frames) ----
    let cfg = CString::new(
        json!({
            "relay": "https://relay.example.test",
            "build": "test-build",
            "rules_version": RULES_VERSION,
            "protocol": 1,
            "name": "HostPlayer",
            "kept": null
        })
        .to_string(),
    )
    .unwrap();
    let online = unsafe { legatum_online_new(cfg.as_ptr()) };
    assert!(!online.is_null());

    let call_online = |req: Value, now: f64| -> Value {
        let c = CString::new(req.to_string()).unwrap();
        let raw = unsafe { legatum_online_call(online, c.as_ptr(), now) };
        serde_json::from_str(&take_cstr(raw)).unwrap()
    };

    // Regression: NaN / +Infinity / -Infinity clocks must NOT poison `online.now`!
    assert_eq!(call_online(json!({"m": "tick"}), f64::NAN)["ok"], true);
    assert_eq!(call_online(json!({"m": "tick"}), f64::INFINITY)["ok"], true);
    assert_eq!(
        call_online(json!({"m": "tick"}), f64::NEG_INFINITY)["ok"],
        true
    );
    assert_eq!(call_online(json!({"m": "tick"}), 1000.0)["ok"], true);

    // Choose invalid/non-UTF-8 saves to host.
    let bad_save = b"\xff\xfenot a save";
    let chose: Value = serde_json::from_str(&take_cstr(unsafe {
        legatum_online_choose_save(online, bad_save.as_ptr(), bad_save.len(), f64::INFINITY)
    }))
    .unwrap();
    assert_eq!(chose["ok"], true);
    assert!(chose["v"]["notice"].is_string());

    // Start hosting, feed corrupted/error HTTP responses, then succeed and open tunnel.
    let hosted = call_online(json!({"m": "host"}), 2000.0);
    assert_eq!(hosted["ok"], true);
    let http_id = hosted["v"]["http"][0]["id"].as_u64().unwrap();
    // Stale/unknown HTTP ID is ignored safely.
    assert_eq!(
        call_online(
            json!({"m": "http_done", "id": 999999, "status": 500, "body": "oops"}),
            2100.0
        )["ok"],
        true
    );
    // Complete announce with room + host_key.
    let announced = call_online(
        json!({
            "m": "http_done",
            "id": http_id,
            "status": 200,
            "body": r#"{"room":"abcd1234","host_key":"secretkey"}"#
        }),
        2200.0,
    );
    assert_eq!(announced["ok"], true);
    let gen_id = announced["v"]["socket"]["gen"].as_u64().unwrap() as u32;

    // Stale gen opened/closed/receive must be ignored safely.
    assert_eq!(
        call_online(json!({"m": "opened", "gen": gen_id + 5}), 2300.0)["ok"],
        true
    );
    assert_eq!(
        call_online(json!({"m": "opened", "gen": gen_id}), 2400.0)["ok"],
        true
    );

    // Fuzz the host tunnel with truncated, random, duplicate, unknown-kind, non-UTF-8, and >64KB frames.
    let mut rng = Rng::new(0x0111_BEEF);
    let oversized = encode_frame(7, KIND_DATA, &vec![b'A'; 70 * 1024]);
    let fuzz_frames: Vec<Vec<u8>> = vec![
        vec![],
        vec![1, 2, 3],
        encode_frame(0, KIND_OPEN, &[]),
        encode_frame(7, KIND_OPEN, &[]),
        encode_frame(7, KIND_OPEN, &[]), // duplicate open
        encode_frame(7, KIND_DATA, b"\xff\xfe\xfd"),
        encode_frame(7, KIND_DATA, b"{broken json"),
        encode_frame(7, KIND_DATA, br#"{"type":"join","seat":999,"token":"bad"}"#),
        encode_frame(999, KIND_DATA, b"unknown conn"),
        encode_frame(999, KIND_CLOSE, &[]),
        encode_frame(7, 255, b"unknown kind"),
        oversized,
        encode_frame(7, KIND_CLOSE, &[]),
        rng.bytes(13),
        rng.bytes(64),
    ];
    for (i, frame) in fuzz_frames.iter().enumerate() {
        let now = if i == 0 {
            f64::NAN
        } else if i == 1 {
            f64::INFINITY
        } else {
            2500.0 + i as f64 * 10.0
        };
        let raw =
            unsafe { legatum_online_receive(online, gen_id, frame.as_ptr(), frame.len(), now) };
        let parsed: Value = serde_json::from_str(&take_cstr(raw)).unwrap();
        assert_eq!(parsed["ok"], true, "frame {i} failed: {parsed}");
    }
    // Null pointer with len == 0 is explicitly supported by legatum_online_receive.
    let empty_recv: Value = serde_json::from_str(&take_cstr(unsafe {
        legatum_online_receive(online, gen_id, ptr::null(), 0, 3000.0)
    }))
    .unwrap();
    assert_eq!(empty_recv["ok"], true);

    // Drain outgoing frames and free them via legatum_online_free_bytes.
    loop {
        let mut len = 0usize;
        let ptr = unsafe { legatum_online_take_out(online, &mut len) };
        if ptr.is_null() {
            break;
        }
        unsafe { legatum_online_free_bytes(ptr, len) };
    }

    // Tunnel disconnect after non-finite clocks: reconnect deadline must be 3500 + 1000ms = 4500ms.
    assert_eq!(call_online(json!({"m": "tick"}), f64::NAN)["ok"], true);
    assert_eq!(call_online(json!({"m": "tick"}), f64::INFINITY)["ok"], true);
    let closed_host = call_online(
        json!({"m": "closed", "gen": gen_id, "code": 1006, "reason": "drop"}),
        3500.0,
    );
    assert_eq!(closed_host["ok"], true);
    assert!(closed_host["v"]["socket"].is_null());
    let host_before = call_online(json!({"m": "tick"}), 4499.0);
    assert_eq!(host_before["ok"], true);
    assert!(
        host_before["v"]["socket"].is_null(),
        "host tunnel must not reconnect before 4500ms"
    );
    let host_due = call_online(json!({"m": "tick"}), 4500.0);
    assert_eq!(host_due["ok"], true);
    assert_eq!(
        host_due["v"]["socket"]["gen"].as_u64(),
        Some(u64::from(gen_id) + 1),
        "host tunnel must reconnect at exact 4500ms deadline"
    );
    assert_eq!(call_online(json!({"m": "leave"}), 11_000.0)["ok"], true);

    unsafe { legatum_online_free(online) };
}

#[test]
fn saves_and_envelopes_corrupted_rules_version_and_path_traversal_fuzzing() {
    let tmp = TempDir::new("saves-fuzz");

    // Create a valid 1-human save and a valid 2-human save for envelope mutation tests.
    let mut s1 = ClientSession::new(&fast_setup(8801, 1)).unwrap();
    let valid_1h = s1.save(SAVED_AT).unwrap();
    let mut s2 = ClientSession::new(&fast_setup(8802, 2)).unwrap();
    let valid_2h = s2.save(SAVED_AT).unwrap();

    assert_eq!(
        unsafe { legatum_save_humans(valid_1h.as_ptr(), valid_1h.len()) },
        1
    );
    assert_eq!(
        unsafe { legatum_save_humans(valid_2h.as_ptr(), valid_2h.len()) },
        2
    );

    // Multi-human save is refused cleanly by open_file (must be hosted online).
    assert!(ClientSession::open_file(&valid_2h).is_err());

    // Mismatched save_version (rules version), future envelope version, corrupted JSON, truncated
    // saves, and malformed liveFeedback entries.
    let mut env_bad_rules: Value = serde_json::from_str(&valid_1h).unwrap();
    let game_str = env_bad_rules["game"].as_str().unwrap().to_string();
    let mut game_val: Value = serde_json::from_str(&game_str).unwrap();
    assert_eq!(game_val["save_version"], json!(RULES_VERSION));
    for bad_ver in [
        0u32,
        1,
        RULES_VERSION.saturating_sub(1),
        RULES_VERSION + 1,
        u32::MAX,
    ] {
        game_val["save_version"] = json!(bad_ver);
        env_bad_rules["game"] = json!(game_val.to_string());
        let txt = env_bad_rules.to_string();
        assert!(
            ClientSession::open_file(&txt).is_err(),
            "save_version={bad_ver} must be refused"
        );
        assert!(
            ClientSession::load(&txt).is_err(),
            "load with save_version={bad_ver} must fail"
        );
    }

    let mut env_future: Value = serde_json::from_str(&valid_1h).unwrap();
    env_future["version"] = json!(999);
    assert!(ClientSession::open_file(&env_future.to_string()).is_err());

    let mut env_bad_feedback: Value = serde_json::from_str(&valid_1h).unwrap();
    env_bad_feedback["liveFeedback"] = json!([
        null,
        123,
        {"turn": "bad", "text": "skip"},
        {"turn": 1, "ts": "invalid", "text": "  kept   note  ", "focus": {"hex": [99999, -99999]}}
    ]);
    let loaded = ClientSession::open_file(&env_bad_feedback.to_string()).unwrap();
    assert_eq!(loaded.notes().len(), 1);
    assert_eq!(loaded.notes()[0]["text"], "kept note");

    // Truncated prefixes of a valid save never panic.
    for cut in [0, 1, 5, 20, valid_1h.len() / 2, valid_1h.len() - 1] {
        let mut end = cut.min(valid_1h.len());
        while !valid_1h.is_char_boundary(end) {
            end -= 1;
        }
        let slice = &valid_1h[..end];
        assert!(ClientSession::load(slice).is_err());
        assert!(ClientSession::open_file(slice).is_err());
        let _ = unsafe { legatum_save_humans(slice.as_ptr(), slice.len()) };
    }

    // Path-traversal and invalid campaign IDs in saves::keep & saves::read.
    let bad_campaigns = ["", "../escape", "a/b", "a\\b", "has space", &"a".repeat(65)];
    for bad in bad_campaigns {
        let meta = SaveMeta {
            campaign: bad.into(),
            turn: 1,
            saved_at: "2026-12-21T00:00:00.000Z".into(),
            label: "P1".into(),
            faction: Some("Rome".into()),
            humans: Some(1),
            orders: false,
            finished: false,
        };
        assert!(saves::keep(tmp.path(), &meta, &valid_1h).is_err());
        assert!(saves::read(tmp.path(), &meta).is_err());
    }

    // Corrupted .meta.json and orphaned .save files in the autosave folder are ignored cleanly.
    fs::write(tmp.path().join("corrupt.1.meta.json"), "{broken").unwrap();
    fs::write(tmp.path().join("corrupt.1.save"), "{broken").unwrap();
    fs::write(tmp.path().join("orphan.2.save"), &valid_1h).unwrap();
    assert_eq!(saves::latest(tmp.path()), None);
    assert!(ClientSession::continue_newest(tmp.path()).is_err());
}

#[test]
fn cloud_sync_state_machine_corrupt_disk_out_of_order_and_traversal_fuzzing() {
    let saves_dir = TempDir::new("cloud-saves");
    let state_dir = TempDir::new("cloud-state");

    // Corrupt sync.json on disk must not crash Cloud::new.
    fs::write(state_dir.path().join("sync.json"), "{not valid json!!!").unwrap();
    // Sentinel file outside `state_dir` that must NEVER be deleted by path-traversal `opened`.
    let sentinel = saves_dir.path().join("do-not-delete.sending");
    fs::write(&sentinel, b"keep me").unwrap();

    let saves_c = CString::new(saves_dir.path().to_str().unwrap()).unwrap();
    let state_c = CString::new(state_dir.path().to_str().unwrap()).unwrap();
    let cloud = unsafe { legatum_cloud_new(saves_c.as_ptr(), state_c.as_ptr()) };
    assert!(!cloud.is_null());

    let call_cloud = |req: Value| -> Value {
        let c = CString::new(req.to_string()).unwrap();
        let raw = unsafe { legatum_cloud_call(cloud, c.as_ptr()) };
        serde_json::from_str(&take_cstr(raw)).unwrap()
    };

    // Malformed & invalid UTF-8 requests fail gracefully.
    let bad_utf8 = b"\xff\xfe\x00";
    let bad: Value = serde_json::from_str(&take_cstr(unsafe {
        legatum_cloud_call(cloud, bad_utf8.as_ptr().cast())
    }))
    .unwrap();
    assert_eq!(bad["ok"], false);
    assert_eq!(call_cloud(json!({"m": "nope"}))["ok"], false);

    // Sign in and hammer out-of-order / corrupted server responses.
    assert_eq!(
        call_cloud(json!({
            "m": "session",
            "account": {"id": "acc-1", "email": "player@example.test"}
        }))["ok"],
        true
    );

    // Regression: path-traversal campaign in `opened` must be rejected and NOT delete sentinel!
    let rel_escape = format!(
        "../{}/do-not-delete",
        saves_dir.path().file_name().unwrap().to_str().unwrap()
    );
    let _ = call_cloud(json!({"m": "opened", "campaign": rel_escape, "ok": true}));
    let _ = call_cloud(json!({"m": "mark", "campaign": "../escape", "note": "new"}));
    let _ = call_cloud(json!({"m": "remove", "campaign": "../escape"}));
    assert!(
        sentinel.exists(),
        "path-traversal campaign in Cloud::opened must not delete external files"
    );

    // Keep one real autosave so upload/conflict/409/413/401/0 transitions all run.
    let valid_env = build_envelope(
        "{}".into(),
        EnvelopeInfo {
            turn: 3,
            names: vec!["Player 1".into()],
            saved_at_ms: SAVED_AT,
            ..Default::default()
        },
    )
    .to_text();
    let meta = SaveMeta {
        campaign: "camp-fuzz-1".into(),
        turn: 3,
        saved_at: legatum_client::envelope::iso_timestamp(SAVED_AT),
        label: "Player 1".into(),
        faction: Some("Rome".into()),
        humans: Some(1),
        orders: false,
        finished: false,
    };
    saves::keep(saves_dir.path(), &meta, &valid_env).unwrap();

    let sequence = [
        json!({"m": "mark", "campaign": "camp-fuzz-1", "note": "new"}),
        json!({"m": "list"}),
        json!({"m": "listed", "status": 0, "body": ""}),
        json!({"m": "listed", "status": 500, "body": "<html>err</html>"}),
        json!({"m": "listed", "status": 200, "body": "{corrupt"}),
        json!({"m": "listed", "status": 200, "body": r#"{"saves":[]}"#}),
        json!({"m": "next"}),
        json!({"m": "sent", "campaign": "camp-fuzz-1", "status": 0, "body": ""}),
        json!({"m": "sent", "campaign": "camp-fuzz-1", "status": 413, "body": "{}"}),
        json!({"m": "mark", "campaign": "camp-fuzz-1", "note": "rewound"}),
        json!({"m": "next"}),
        json!({"m": "sent", "campaign": "camp-fuzz-1", "status": 409, "body": r#"{"reason":"deleted"}"#}),
        json!({"m": "sync_local", "campaign": "camp-fuzz-1"}),
        json!({"m": "next"}),
        json!({"m": "sent", "campaign": "camp-fuzz-1", "status": 409, "body": "{}"}),
        json!({"m": "downloaded", "status": 500}),
        json!({"m": "downloaded", "status": 401}),
        json!({"m": "session", "account": {"id": "acc-1", "email": "player@example.test"}}),
        json!({"m": "removed", "campaign": "camp-fuzz-1", "status": 500}),
        json!({"m": "removed", "campaign": "camp-fuzz-1", "status": 200}),
        json!({"m": "code_sent", "status": 0, "body": ""}),
        json!({"m": "verified", "status": 200, "body": "not json"}),
        json!({"m": "account_deleted", "status": 0, "body": "", "never_left": false}),
        json!({"m": "page", "now_ms": i64::MIN, "utc_offset_s": i32::MIN, "syncing": true}),
        json!({"m": "page", "now_ms": i64::MAX, "utc_offset_s": i32::MAX, "syncing": false}),
        json!({"m": "sign_out"}),
    ];
    for req in sequence {
        let parsed = call_cloud(req.clone());
        assert!(
            parsed.get("ok").and_then(Value::as_bool).is_some(),
            "cloud request {req} did not return valid envelope: {parsed}"
        );
    }

    // Also confirm `call_as` wrapper never leaks panics on extreme nested calls.
    let ans: Value = serde_json::from_str(&call_as(0, r#"{"m":"protocol"}"#)).unwrap();
    assert_eq!(ans["ok"], true);

    // SAFETY: `cloud` came from `Box::into_raw(Box::new(Cloud))` in `legatum_cloud_new`.
    drop(unsafe { Box::from_raw(cloud) });
}
