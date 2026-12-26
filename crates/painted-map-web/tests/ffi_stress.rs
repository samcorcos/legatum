//! Deterministic adversarial FFI, viewport, DPR, and memory-safety stress suite for
//! `legatum-painted-map-web`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use legatum_core::campaigns;
use legatum_core::diplomacy::RelationState;
use legatum_core::game::{blank_game, new_game, spawn_unit};
use legatum_core::hex::Hex;
use legatum_core::rules::cities::found_city;
use legatum_core::state::{GameSetup, Map};
use legatum_core::types::{Faction, PlayerId, TeamId, TechId, Terrain, UnitKind};
use legatum_core::view::{PlayerView, observer_view_for, player_view};
use legatum_painted_map_web::state::{
    MAX_AVOID_RECTS, MAX_DPR, MAX_FRAME_CAMPAIGN_ARROW_PIXELS, MAX_HEX_COORD, MAX_MAP_DIM,
    MAX_MAP_TILES, MAX_OVERLAY_DASH_HEXES, MAX_PENDING_LINES, MAX_PLAYERS, MAX_SMALL_JSON_BYTES,
    MAX_SURFACE_DIM, MAX_SURFACE_PIXELS, MAX_TAG_CHARS, MAX_VIEW_JSON_BYTES, MAX_WORLD_COORD,
    MAX_ZOOM, MIN_DPR, MIN_ZOOM, MapSession, bound_banner_label, campaign_arrow_fits,
    campaign_arrow_pixmap_size, filter_campaign_arrows, filter_upload_sprites, format_banners,
    parse_avoid, parse_lens, parse_turn, parse_view, sprite_fits_gpu, validate_camera,
    validate_dpr, validate_surface_size,
};
use legatum_render::overlay::CampaignArrow;
use legatum_render::terrain::TerrainArt;
use legatum_render::{Pieces, build_with};

fn shipped_art() -> Arc<TerrainArt> {
    static ART: OnceLock<Arc<TerrainArt>> = OnceLock::new();
    ART.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
        Arc::new(TerrainArt::load(&dir).expect("load shipped terrain art and fonts"))
    })
    .clone()
}

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound
    }

    fn next_f32(&mut self, lo: f32, hi: f32) -> f32 {
        let t = (self.next_u64() >> 40) as f32 / ((1u64 << 24) as f32);
        lo + (hi - lo) * t
    }
}

fn sample_view(width: i32, height: i32, seed: u64, seat: PlayerId) -> PlayerView {
    let mut setup = GameSetup::standard(seed, [Faction::Athens, Faction::Sparta]);
    setup.players.truncate(2);
    setup.width = width;
    setup.height = height;
    let state = new_game(&setup);
    player_view(&state, seat)
}

#[test]
fn dpr_validation_rejects_degenerate_and_extreme_values() {
    for bad in [
        0.0,
        -0.0,
        -1.0,
        -1e-6,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MIN_POSITIVE,
        1e-12,
        MIN_DPR - 1e-6,
        MAX_DPR + 1e-6,
        16.0,
        500.0,
        1e9,
        f64::MAX,
    ] {
        assert!(
            validate_dpr(bad).is_err(),
            "expected dpr={bad:?} to be rejected"
        );
        assert!(
            MapSession::new(None, bad).is_err(),
            "expected MapSession::new to reject dpr={bad:?}"
        );
    }

    for good in [0.125, 0.25, 0.5, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 8.0] {
        assert_eq!(validate_dpr(good).unwrap(), good);
        assert!(MapSession::new(None, good).is_ok());
    }
}

#[test]
fn surface_size_validation_rejects_zero_and_oversized_without_distorting_picking() {
    // Regression (Finding 7): zero and oversized surfaces are rejected explicitly so the app's
    // fallback handles them instead of clamping width/height independently and distorting picking.
    for (w, h, max_dim) in [
        (0, 0, 8192),
        (0, 600, 8192),
        (800, 0, 8192),
        (u32::MAX, u32::MAX, 8192),
        (u32::MAX, 1, 8192),
        (1, u32::MAX, 8192),
        (100_000, 100_000, 16384),
        (MAX_SURFACE_DIM + 1, 100, 16384),
        (100, MAX_SURFACE_DIM + 1, 16384),
        (8192, 8192, 16384), // 67M px exceeds MAX_SURFACE_PIXELS
        (4096, 4096, 2048),  // exceeds device limit
        (100, 100, 0),       // cap clamps to 1 -> 100x100 rejected
    ] {
        assert!(
            validate_surface_size(w, h, max_dim).is_err(),
            "expected ({w}, {h}, max_dim={max_dim}) to be rejected"
        );
    }

    // Standard display resolutions up through 8K UHD pass untouched (exact 1:1 picking).
    for (w, h) in [
        (1000, 600),
        (1440, 900),
        (2880, 1800),
        (3840, 2160),
        (5120, 2880),
        (7680, 4320),
    ] {
        assert_eq!(validate_surface_size(w, h, 8192).unwrap(), (w, h));
        assert!(u64::from(w) * u64::from(h) <= MAX_SURFACE_PIXELS);
    }
}

#[test]
fn camera_validation_rejects_nan_inf_nonpositive_zoom_and_bounds_overlay_pixmaps() {
    for (x, y, zoom) in [
        (f32::NAN, 0.0, 1.0),
        (0.0, f32::NAN, 1.0),
        (0.0, 0.0, f32::NAN),
        (f32::INFINITY, 0.0, 1.0),
        (0.0, f32::NEG_INFINITY, 1.0),
        (0.0, 0.0, f32::INFINITY),
        (0.0, 0.0, f32::NEG_INFINITY),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, -0.0),
        (0.0, 0.0, -1.0),
        (0.0, 0.0, -f32::MIN_POSITIVE),
    ] {
        assert!(
            validate_camera(x, y, zoom).is_err(),
            "expected camera ({x}, {y}, {zoom}) to be rejected"
        );
    }

    // Extreme finite zoom/pan values clamp safely and never panic Overlay::frame/Pen::new.
    let mut session = MapSession::new(None, 2.0).unwrap();
    let view = sample_view(16, 12, 42, PlayerId(0));
    let unit_id = view.units.first().map(|u| u.id.0).unwrap_or(1);
    let view_json = serde_json::to_string(&view).unwrap();
    session.show_view(&view_json).unwrap();
    session
        .set_turn(&format!(
            r#"{{"selected":{{"kind":"unit","id":{unit_id}}},"hover":{{"q":2,"r":2}}}}"#
        ))
        .unwrap();

    for (x, y, zoom) in [
        (0.0, 0.0, f32::MIN_POSITIVE),
        (0.0, 0.0, 1e-30),
        (0.0, 0.0, 1000.0),
        (0.0, 0.0, f32::MAX),
        (f32::MAX, -f32::MAX, 1.0),
        (-1e30, 1e30, 2.0),
    ] {
        let cam = validate_camera(x, y, zoom).unwrap();
        assert!(cam.center[0].abs() <= MAX_WORLD_COORD);
        assert!(cam.center[1].abs() <= MAX_WORLD_COORD);
        assert!((MIN_ZOOM..=MAX_ZOOM).contains(&cam.zoom));
        if let Some((mesh, quads)) = session.overlay.frame(&cam) {
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.pos[0].is_finite() && v.pos[1].is_finite())
            );
            assert!(quads.iter().all(|q| q.rect.iter().all(|c| c.is_finite())));
        }
        let _ = session.overlay.top();
        let labels = session
            .overlay
            .ring_labels(&cam, 1440.0, 900.0, &session.avoid);
        assert!(labels.iter().all(|q| q.rect.iter().all(|c| c.is_finite())));
    }
}

#[test]
fn show_view_rejects_malformed_and_inconsistent_views_atomically() {
    let mut session = MapSession::new(None, 1.0).unwrap();
    let base = sample_view(16, 12, 7, PlayerId(0));
    let base_json = serde_json::to_string(&base).unwrap();
    session.show_view(&base_json).unwrap();
    let original_turn_marker = session.view.as_ref().unwrap().width;

    // Malformed JSON payloads.
    for bad_json in ["", "{", "null", "[]", "{}", r#"{"width":"oops"}"#] {
        assert!(session.show_view(bad_json).is_err());
    }

    // Oversized JSON payload rejected before deserializing.
    let huge = " ".repeat(MAX_VIEW_JSON_BYTES + 1);
    assert!(parse_view(&huge).is_err());

    // Zero, negative, and > MAX_MAP_DIM dimensions.
    for (w, h) in [
        (0, 0),
        (0, 10),
        (10, 0),
        (-1, 1),
        (1, -5),
        (i32::MIN, 1),
        (MAX_MAP_DIM + 1, 10),
        (10, MAX_MAP_DIM + 1),
        (10_000, 10_000),
    ] {
        let mut bad = base.clone();
        bad.width = w;
        bad.height = h;
        let json = serde_json::to_string(&bad).unwrap();
        assert!(session.show_view(&json).is_err(), "accepted {w}x{h}");
    }

    // Mismatched tiles.len() != width * height (both shorter and longer).
    {
        let mut short = base.clone();
        short.tiles.pop();
        assert!(
            session
                .show_view(&serde_json::to_string(&short).unwrap())
                .is_err()
        );

        let mut long = base.clone();
        let extra = long.tiles[0].clone();
        long.tiles.push(extra);
        assert!(
            session
                .show_view(&serde_json::to_string(&long).unwrap())
                .is_err()
        );
    }

    // Regression: explored tile with terrain = None would panic in TerrainPainter::terrain_color.
    {
        let mut missing_terrain = base.clone();
        missing_terrain.tiles[0].explored = true;
        missing_terrain.tiles[0].terrain = None;
        assert!(
            session
                .show_view(&serde_json::to_string(&missing_terrain).unwrap())
                .is_err()
        );
    }

    // Regression: > 256 players would panic with index OOB in border_colors; duplicate IDs also rejected.
    {
        let mut dup = base.clone();
        let first = dup.players[0].clone();
        dup.players.push(first);
        assert!(
            session
                .show_view(&serde_json::to_string(&dup).unwrap())
                .is_err()
        );

        let mut too_many = base.clone();
        too_many.players.clear();
        for i in 0..=MAX_PLAYERS {
            let mut p = base.players[0].clone();
            p.id = PlayerId((i % 256) as u8);
            too_many.players.push(p);
        }
        assert!(
            session
                .show_view(&serde_json::to_string(&too_many).unwrap())
                .is_err()
        );
    }

    // Atomic rollback: the valid view installed first is completely intact.
    assert_eq!(session.view.as_ref().unwrap().width, original_turn_marker);
}

#[test]
fn show_view_requests_land_reset_on_dimension_or_seat_change() {
    let mut session = MapSession::new(None, 2.0).unwrap();

    let v1 = sample_view(20, 14, 11, PlayerId(0));
    let (u1, _) = session
        .show_view(&serde_json::to_string(&v1).unwrap())
        .unwrap();
    assert!(!u1.reset_land, "first view has no prior land to reset");

    // Same dimensions and same seat -> incremental update.
    let (u2, _) = session
        .show_view(&serde_json::to_string(&v1).unwrap())
        .unwrap();
    assert!(!u2.reset_land);

    // Regression: shrinking map dimensions must reset land (avoiding OOB panic in TerrainPainter::update).
    let smaller = sample_view(16, 12, 12, PlayerId(0));
    let (u3, _) = session
        .show_view(&serde_json::to_string(&smaller).unwrap())
        .unwrap();
    assert!(u3.reset_land);
    assert!(session.top.is_empty());

    // Growing map dimensions must also reset land.
    let larger = sample_view(24, 16, 13, PlayerId(0));
    let (u4, _) = session
        .show_view(&serde_json::to_string(&larger).unwrap())
        .unwrap();
    assert!(u4.reset_land);

    // Switching viewer seat on the same map size must reset land AND clear ALL prior turn, lens,
    // picker, and overlay state so nothing from seat 0 leaks into seat 1 (Finding 3 regression).
    let seat0_unit = larger.units.first().map(|u| u.id.0).unwrap_or(1);
    session
        .set_turn(
            &serde_json::json!({
                "selected": {"kind": "unit", "id": seat0_unit},
                "improve": {
                    "candidates": [{"q": 1, "r": 1}],
                    "hover": {"q": 1, "r": 1}
                },
                "tags": [{"hex": {"q": 1, "r": 1}, "text": "−40 ✕", "tone": "kill"}],
                "wings": [[1, "strike"]]
            })
            .to_string(),
        )
        .unwrap();
    session
        .set_lens(
            &serde_json::json!({
                "yields": true,
                "settle": [{"hex": {"q": 2, "r": 2}, "band": "Exceptional", "rank": 1}]
            })
            .to_string(),
        )
        .unwrap();
    assert!(
        session.picks_json().contains("\"q\":1"),
        "expected seat 0 improve candidate in picks_json before switch"
    );
    assert!(!session.overlay.marks().settle.is_empty());

    let other_seat = sample_view(24, 16, 13, PlayerId(1));
    let (u5, piece_update) = session
        .show_view(&serde_json::to_string(&other_seat).unwrap())
        .unwrap();
    assert!(u5.reset_land);
    assert_eq!(
        session.picks_json(),
        "[]",
        "seat 0 improve candidates must not leak into seat 1 picks_json"
    );
    assert!(
        session.overlay.marks().settle.is_empty(),
        "seat 0 Settle marks must not leak into seat 1"
    );
    assert!(!session.lens.yields);
    assert!(session.lens.settle.is_empty());
    assert!(session.turn.improve.is_none());
    assert!(session.turn.orders.is_empty());
    assert!(session.turn.selected.is_none());
    assert!(session.turn.tags.is_empty());
    assert!(session.turn.wings.is_empty());
    let pu = piece_update.expect("piece update after show_view");
    assert!(pu.focus.selected_unit.is_none());
    assert!(pu.focus.selected_city.is_none());
    assert!(pu.focus.tags.is_empty());
    assert!(pu.wings.is_empty());
}

#[test]
fn pre_view_operations_and_banner_sanitization_never_panic() {
    let mut session = MapSession::new(None, 1.5).unwrap();
    assert_eq!(session.picks_json(), "[]");
    assert_eq!(
        session.tap(r#"{"seat":0,"hex":{"q":0,"r":0}}"#).unwrap(),
        r#"{"action":"select"}"#
    );
    assert!(
        session
            .set_turn(r#"{"hover":{"q":3,"r":4},"touch":false}"#)
            .unwrap()
            .is_none()
    );
    assert!(
        session
            .set_lens(r#"{"yields":true,"settle":[]}"#)
            .unwrap()
            .is_none()
    );
    session
        .set_avoid(r#"[{"x":0,"y":0,"w":240,"h":80}]"#)
        .unwrap();

    // Non-finite or negative banner covers must be dropped rather than serialized as JSON null.
    let json = format_banners(&[
        (10.0, 20.0, 120.0, 32.0),
        (f64::NAN, 0.0, 10.0, 10.0),
        (0.0, f64::INFINITY, 10.0, 10.0),
        (0.0, 0.0, -5.0, 10.0),
        (0.0, 0.0, 10.0, f64::NEG_INFINITY),
    ]);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 1);
}

#[test]
fn avoid_turn_lens_and_tap_reject_hostile_and_oversized_payloads() {
    let mut session = MapSession::new(None, 1.0).unwrap();
    let view = sample_view(16, 12, 99, PlayerId(0));
    session
        .show_view(&serde_json::to_string(&view).unwrap())
        .unwrap();

    // Avoid rects: negative dims, extreme coords, too many rects, oversized JSON.
    session
        .set_avoid(r#"[{"x":10,"y":20,"w":300,"h":60}]"#)
        .unwrap();
    for bad in [
        "not json",
        r#"[{"x":0,"y":0,"w":-1,"h":10}]"#,
        r#"[{"x":0,"y":0,"w":10,"h":-1}]"#,
        r#"[{"x":1e308,"y":0,"w":10,"h":10}]"#,
        r#"[{"x":0,"y":0,"w":1e308,"h":10}]"#,
    ] {
        assert!(session.set_avoid(bad).is_err(), "accepted avoid={bad}");
    }
    let too_many_avoid = format!(
        "[{}]",
        vec![r#"{"x":0,"y":0,"w":1,"h":1}"#; MAX_AVOID_RECTS + 1].join(",")
    );
    assert!(parse_avoid(&too_many_avoid).is_err());
    assert_eq!(
        session.avoid.len(),
        1,
        "failed avoid must preserve prior rects"
    );

    // Oversized JSON caps on lens/turn/tap.
    let huge_small = " ".repeat(MAX_SMALL_JSON_BYTES + 1);
    assert!(parse_lens(&huge_small).is_err());
    assert!(parse_turn(&huge_small).is_err());
    assert!(session.tap(&huge_small).is_err());

    // Oversized collections in lens and turn.
    let too_many_settle = format!(
        r#"{{"yields":false,"settle":[{}]}}"#,
        vec![r#"{"hex":{"q":0,"r":0},"band":"Good"}"#; MAX_MAP_TILES + 1].join(",")
    );
    assert!(parse_lens(&too_many_settle).is_err());

    let too_many_errors = format!(
        r#"{{"errors":[{}]}}"#,
        vec!["0"; MAX_MAP_TILES + 1].join(",")
    );
    assert!(parse_turn(&too_many_errors).is_err());

    let oversized_path = format!(
        r#"{{"orders":[{{"type":"MoveUnitPath","unit":1,"to":{{"q":0,"r":0}},"path":[{}],"stop_on_block":false}}]}}"#,
        vec![r#"{"q":0,"r":0}"#; MAX_MAP_TILES + 1].join(",")
    );
    assert!(parse_turn(&oversized_path).is_err());

    // Regression (Finding 2): extreme hex coordinates in MoveUnit / orders / pickers / tags / lens
    // must be rejected both post-view AND pre-view, never reaching marks.pending or dashes().
    let real_unit = view.units.first().expect("view has at least one unit").id.0;
    for bad_q in [i32::MAX, i32::MIN, 10_000, -10_000, MAX_HEX_COORD + 1] {
        let bad_move = serde_json::json!({
            "orders": [{"type": "MoveUnit", "unit": real_unit, "to": {"q": bad_q, "r": 0}}]
        })
        .to_string();
        assert!(
            session.set_turn(&bad_move).is_err(),
            "MoveUnit with q={bad_q} must be rejected"
        );
        let mut pre_view = MapSession::new(None, 1.0).unwrap();
        assert!(
            pre_view.set_turn(&bad_move).is_err(),
            "pre-view MoveUnit with q={bad_q} must be rejected"
        );
    }

    // Regression (Finding 2): 1,024 'W' tag text must be rejected before painting a 13,042 px texture.
    let huge_tag = "W".repeat(1024);
    let huge_tag_turn = serde_json::json!({
        "tags": [{"hex": {"q": 0, "r": 0}, "text": huge_tag, "tone": "hit"}]
    })
    .to_string();
    assert!(session.set_turn(&huge_tag_turn).is_err());
    let over_limit_tag = "W".repeat(MAX_TAG_CHARS + 1);
    assert!(
        parse_turn(
            &serde_json::json!({
                "tags": [{"hex": {"q": 0, "r": 0}, "text": over_limit_tag, "tone": "hit"}]
            })
            .to_string()
        )
        .is_err()
    );
    // Realistic tags within MAX_TAG_CHARS pass.
    let valid_tag = "W".repeat(MAX_TAG_CHARS);
    assert!(
        parse_turn(
            &serde_json::json!({
                "tags": [{"hex": {"q": 0, "r": 0}, "text": valid_tag, "tone": "kill"}]
            })
            .to_string()
        )
        .is_ok()
    );

    // Pre-view turn with in-bound-but-off-map order target (q=200) is filtered out when a 16x12 view loads.
    {
        let mut pre = MapSession::new(None, 1.0).unwrap();
        let pre_turn = serde_json::json!({
            "orders": [{"type": "MoveUnit", "unit": real_unit, "to": {"q": 200, "r": 0}}]
        })
        .to_string();
        pre.set_turn(&pre_turn).unwrap();
        pre.show_view(&serde_json::to_string(&view).unwrap())
            .unwrap();
        assert!(
            pre.overlay.marks().pending.is_empty(),
            "off-map pre-view MoveUnit must not enter marks.pending"
        );
        let cam = validate_camera(0.0, 0.0, 1.0).unwrap();
        if let Some((mesh, _)) = pre.overlay.frame(&cam) {
            assert!(mesh.vertices.len() < 10_000);
        }
    }

    // Hostile view with off-map unit goto or oversized city name is rejected by show_view.
    {
        let mut bad_goto = view.clone();
        bad_goto.units[0].goto = Some(Hex::new(10_000, 0));
        assert!(
            session
                .show_view(&serde_json::to_string(&bad_goto).unwrap())
                .is_err()
        );
        if !view.cities.is_empty() {
            let mut bad_city = view.clone();
            bad_city.cities[0].name = "W".repeat(1024);
            assert!(
                session
                    .show_view(&serde_json::to_string(&bad_city).unwrap())
                    .is_err()
            );
        }
    }

    // Hostile but bounded turn payloads (unknown IDs, OOB error indices, bounded off-map Hex) must not panic
    // and must filter off-map endpoints out of marks.
    let hostile_turn = serde_json::json!({
        "selected": {"kind": "unit", "id": 999_999},
        "hover": {"q": MAX_HEX_COORD, "r": -MAX_HEX_COORD},
        "drag": {"q": -MAX_HEX_COORD, "r": MAX_HEX_COORD},
        "errors": [0, 1, 999_999, usize::MAX],
        "improve": {
            "candidates": [{"q": 200, "r": 0}],
            "building": [{"q": 0, "r": -200}],
            "sites": [{"q": -200, "r": 200}],
            "hover": {"q": 200, "r": 0},
            "pick": {"q": 200, "r": 0}
        },
        "buys": [{"tile": {"q": 200, "r": -200}, "price": i32::MAX, "affordable": false}],
        "tags": [{"hex": {"q": 0, "r": 0}, "text": "−99", "tone": "kill"}],
        "wings": [[999_999, "strike"]]
    })
    .to_string();
    session.set_turn(&hostile_turn).unwrap();
    assert_eq!(session.picks_json(), "[]");
    let cam = validate_camera(0.0, 0.0, 1.0).unwrap();
    let _ = session.overlay.frame(&cam);
    let _ = session.overlay.top();

    // Hostile tap with unknown seat/unit/extreme hex returns valid JSON without panicking.
    let tap_res = session
        .tap(
            &serde_json::json!({
                "selected": {"kind": "unit", "id": 999_999},
                "seat": 255,
                "hex": {"q": i32::MAX, "r": i32::MIN},
                "now": true
            })
            .to_string(),
        )
        .unwrap();
    let _: serde_json::Value = serde_json::from_str(&tap_res).unwrap();
}

#[test]
fn overlay_aggregate_dash_work_is_bounded_across_many_cross_map_orders() {
    // Build a 128x128 map with 600 units all ordered across the entire map diagonal.
    let mut setup = GameSetup::standard(2026, [Faction::Athens, Faction::Sparta]);
    setup.players.truncate(2);
    setup.width = 128;
    setup.height = 128;
    setup.barbarians = false;
    let mut state = blank_game(&setup, Map::new(128, 128, Terrain::Grassland));
    let mut orders = Vec::new();
    let far_corner = Hex::from_offset(127, 127);
    for i in 0..600i32 {
        let pos = Hex::from_offset(i % 30, i / 30);
        let id = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, pos);
        orders.push(serde_json::json!({
            "type": "MoveUnit",
            "unit": id.0,
            "to": {"q": far_corner.q, "r": far_corner.r}
        }));
    }
    let view = observer_view_for(&state, PlayerId(0));
    let mut session = MapSession::new(None, 1.0).unwrap();
    session
        .show_view(&serde_json::to_string(&view).unwrap())
        .unwrap();
    session
        .set_turn(&serde_json::json!({ "orders": orders }).to_string())
        .unwrap();

    let pending = &session.overlay.marks().pending;
    assert!(pending.len() <= MAX_PENDING_LINES);
    let total_hexes: usize = pending
        .iter()
        .map(|l| l.from.distance(l.to).max(1) as usize)
        .sum();
    assert!(
        total_hexes <= MAX_OVERLAY_DASH_HEXES,
        "aggregate dash hex distance {total_hexes} exceeded {MAX_OVERLAY_DASH_HEXES}"
    );
    let cam = validate_camera(0.0, 0.0, 1.0).unwrap();
    if let Some((mesh, _)) = session.overlay.frame(&cam) {
        assert!(
            mesh.vertices.len() < 100_000,
            "expected bounded overlay vertices, got {}",
            mesh.vertices.len()
        );
    }
}

#[test]
fn large_dense_observer_payload_above_32_mib_is_accepted() {
    // Regression (Finding 4): a real 128x128 late-game observer_view_for with 300 cities and full
    // production options exceeds the old 32 MiB cap (~37+ MiB) and must be accepted cleanly.
    let mut setup = GameSetup::standard(2026, [Faction::Athens, Faction::Sparta]);
    setup.players.truncate(2);
    setup.width = 128;
    setup.height = 128;
    setup.barbarians = false;
    let mut state = blank_game(&setup, Map::new(128, 128, Terrain::Grassland));
    state.player_mut(PlayerId(0)).techs.extend(TechId::ALL);
    state.player_mut(PlayerId(1)).techs.extend(TechId::ALL);
    state.turn = 180;

    let mut founded = 0usize;
    'outer: for row in (2..126).step_by(6) {
        for col in (2..126).step_by(6) {
            if founded >= 300 {
                break 'outer;
            }
            let owner = PlayerId((founded % 2) as u8);
            let settler = spawn_unit(
                &mut state,
                owner,
                UnitKind::Settler,
                Hex::from_offset(col, row),
            );
            if found_city(&mut state, settler, &mut Vec::new()).is_ok() {
                founded += 1;
            }
        }
    }
    assert_eq!(founded, 300, "expected 300 founded cities on 128x128 map");

    let view = observer_view_for(&state, PlayerId(0));
    assert_eq!(view.tiles.len(), 128 * 128);
    assert!(
        view.tiles.iter().all(|t| t.explored && t.terrain.is_some()),
        "observer_view_for must mark every tile explored with terrain"
    );
    let json = serde_json::to_string(&view).unwrap();
    assert!(
        json.len() > 32 * 1024 * 1024,
        "expected 300-city late-game observer JSON > 32 MiB, got {} bytes",
        json.len()
    );
    let parsed = parse_view(&json).expect("valid large observer payload must be accepted");
    assert_eq!(parsed.cities.len(), 300);
    assert_eq!(parsed.width, 128);
    assert_eq!(parsed.height, 128);
}

#[test]
fn deterministic_rapid_churn_and_dense_map_stress() {
    let mut rng = Rng(0x3310_cafe_beef_0001);
    let mut session = MapSession::new(None, 2.0).unwrap();

    // Dense multi-player observer view with 100% explored tiles + terrain so overlays, yields, and
    // mesh builders exercise the full map (Finding 4).
    let mut setup = GameSetup::standard(2026, [Faction::Athens, Faction::Sparta]);
    setup.players.truncate(2);
    setup.width = 36;
    setup.height = 24;
    let dense_state = new_game(&setup);
    let dense = observer_view_for(&dense_state, PlayerId(0));
    assert_eq!(dense.tiles.len(), 36 * 24);
    assert!(
        dense
            .tiles
            .iter()
            .all(|t| t.explored && t.terrain.is_some()),
        "dense observer view must have 100% explored tiles with terrain"
    );
    let dense_json = serde_json::to_string(&dense).unwrap();
    let small = sample_view(16, 12, 2027, PlayerId(1));
    let small_json = serde_json::to_string(&small).unwrap();

    session.show_view(&dense_json).unwrap();
    let unit_ids: Vec<u32> = dense.units.iter().map(|u| u.id.0).collect();
    let city_ids: Vec<u32> = dense.cities.iter().map(|c| c.id.0).collect();

    for step in 0..120usize {
        // Periodically swap views/seats and rebuild flat/painted scene meshes.
        if step % 40 == 0 {
            let use_small = (step / 40) % 2 == 1;
            let (upd, _) = session
                .show_view(if use_small { &small_json } else { &dense_json })
                .unwrap();
            let mesh = build_with(&upd.view, step % 80 == 0);
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.pos[0].is_finite() && v.pos[1].is_finite())
            );
        }

        // Churn turn state: selection, hover, drag, touch, pickers, errors.
        let selected = match rng.next_usize(4) {
            0 if !unit_ids.is_empty() => {
                let id = unit_ids[rng.next_usize(unit_ids.len())];
                serde_json::json!({"kind": "unit", "id": id})
            }
            1 if !city_ids.is_empty() => {
                let id = city_ids[rng.next_usize(city_ids.len())];
                serde_json::json!({"kind": "city", "id": id})
            }
            2 => serde_json::json!({"kind": "air", "id": 9999}),
            _ => serde_json::Value::Null,
        };
        let q = (rng.next_usize(36) as i32) - 4;
        let r = (rng.next_usize(24) as i32) - 4;
        let turn_json = serde_json::json!({
            "selected": selected,
            "hover": {"q": q, "r": r},
            "touch": step % 3 == 0,
            "stops": step % 5 == 0,
            "ping": step % 7 == 0,
            "improve": if step % 4 == 0 {
                serde_json::json!({
                    "candidates": [{"q": q, "r": r}, {"q": q + 1, "r": r}],
                    "hover": {"q": q, "r": r}
                })
            } else {
                serde_json::Value::Null
            }
        })
        .to_string();
        session.set_turn(&turn_json).unwrap();

        // Churn lens state (Settle sites + Yields toggle).
        let lens_json = serde_json::json!({
            "yields": step % 2 == 0,
            "settle": if step % 3 == 0 {
                serde_json::json!([
                    {"hex": {"q": q, "r": r}, "band": "Exceptional", "rank": 1, "colonia": true},
                    {"hex": {"q": q + 1, "r": r}, "band": "Good", "rank": 2, "faded": true}
                ])
            } else {
                serde_json::json!([])
            }
        })
        .to_string();
        session.set_lens(&lens_json).unwrap();

        // Churn viewport resize validation and camera zoom/pan.
        let rw = (rng.next_u64() as u32) % 20_000;
        let rh = (rng.next_u64() as u32) % 20_000;
        if let Ok((cw, ch)) = validate_surface_size(rw, rh, 8192) {
            assert_eq!((cw, ch), (rw, rh));
            assert!(cw >= 1 && ch >= 1 && u64::from(cw) * u64::from(ch) <= MAX_SURFACE_PIXELS);
        }

        let cx = rng.next_f32(-5000.0, 5000.0);
        let cy = rng.next_f32(-5000.0, 5000.0);
        let zoom = if step % 30 == 0 {
            50.0
        } else if step % 30 == 15 {
            1e-4
        } else {
            rng.next_f32(0.2, 4.8)
        };
        let cam = validate_camera(cx, cy, zoom).unwrap();
        if let Some((mesh, quads)) = session.overlay.frame(&cam) {
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.pos[0].is_finite() && v.pos[1].is_finite())
            );
            assert!(quads.iter().all(|q| q.rect.iter().all(|c| c.is_finite())));
        }
        let _ = session.overlay.top();

        // Verify picks and tap outputs remain valid JSON.
        let picks: serde_json::Value = serde_json::from_str(&session.picks_json()).unwrap();
        assert!(picks.is_array());
        let tap_out = session
            .tap(
                &serde_json::json!({
                    "selected": selected,
                    "seat": 0,
                    "hex": Hex::new(q, r),
                    "now": step % 2 == 1
                })
                .to_string(),
            )
            .unwrap();
        let _: serde_json::Value = serde_json::from_str(&tap_out).unwrap();
    }
}

#[test]
fn campaign_arrows_respect_gpu_texture_limit_and_restore_on_zoom_out() {
    // Regression (R2 Blocker 1): 80x32 grassland map with Spearman at (4, 12) campaigning against
    // a known enemy city at (75, 12) during war. At DPR 2 and CSS zoom 1 (device zoom 2),
    // Overlay::frame would allocate an ~8780x74 pixmap (and ~17552x133 at CSS zoom 2), exceeding
    // an 8192 px GPU texture limit. Pre-checking projected dimensions before rasterization must
    // substitute a safe target-ring fallback at over-budget zooms and restore the arrow on zoom-out.
    let mut setup = GameSetup::standard(3313, [Faction::Athens, Faction::Sparta]);
    setup.players.truncate(2);
    setup.players[1].team = TeamId(1);
    setup.width = 80;
    setup.height = 32;
    setup.barbarians = false;
    let mut state = blank_game(&setup, Map::new(80, 32, Terrain::Grassland));

    let spearman = spawn_unit(
        &mut state,
        PlayerId(0),
        UnitKind::Spearman,
        Hex::from_offset(4, 12),
    );
    let enemy_city_hex = Hex::from_offset(75, 12);
    let settler = spawn_unit(&mut state, PlayerId(1), UnitKind::Settler, enemy_city_hex);
    let city_id = found_city(&mut state, settler, &mut Vec::new()).expect("found enemy city");

    // Put the two sides at war and mark the enemy city explored for seat 0.
    let (t0, t1) = (state.team_of(PlayerId(0)), state.team_of(PlayerId(1)));
    if let Some(d) = &mut state.diplomacy {
        d.meet(t0, t1);
        if let Some(r) = d.relations.iter_mut().find(|r| r.between(t0, t1)) {
            r.state = RelationState::War;
        }
    }
    let idx = state.map.index(enemy_city_hex).expect("city tile index");
    state.player_mut(PlayerId(0)).explored.set(idx);

    campaigns::check(
        &state,
        PlayerId(0),
        spearman,
        Some(city_id),
        &BTreeSet::new(),
    )
    .expect("campaign order must be valid under game rules");
    campaigns::apply(&mut state, PlayerId(0), spearman, Some(city_id));

    let view = player_view(&state, PlayerId(0));
    let view_json = serde_json::to_string(&view).unwrap();
    let art = shipped_art();
    let sans = art.pieces.faces.as_ref().map(|f| &f.sans);

    let dpr = 2.0;
    let max_tex_dim = 8192u32;
    let mut session = MapSession::with_max_tex_dim(Some(art.clone()), dpr, max_tex_dim).unwrap();
    session.show_view(&view_json).unwrap();

    assert_eq!(
        session.overlay.marks().campaign_arrows.len(),
        1,
        "expected one campaign arrow in base marks"
    );
    let arrow = session.overlay.marks().campaign_arrows[0].clone();

    // Confirm the pre-check catches CSS zoom 1 (device zoom 2) and CSS zoom 2 (device zoom 4)
    // BEFORE Overlay::frame ever allocates a giant pixmap.
    let (w_z1, _) = campaign_arrow_pixmap_size(&arrow, sans, 2.0, dpr).expect("arrow size at z1");
    let (w_z2, _) = campaign_arrow_pixmap_size(&arrow, sans, 4.0, dpr).expect("arrow size at z2");
    assert!(w_z1 > u64::from(max_tex_dim), "expected w_z1={w_z1} > 8192");
    assert!(w_z2 > u64::from(max_tex_dim), "expected w_z2={w_z2} > 8192");
    assert!(!campaign_arrow_fits(&arrow, sans, 2.0, dpr, max_tex_dim));
    assert!(!campaign_arrow_fits(&arrow, sans, 4.0, dpr, max_tex_dim));

    let center = legatum_render::geom::hex_center(Hex::from_offset(40, 12));

    // CSS zoom 1 (device zoom 2): over-budget arrow is replaced by lightweight target ring;
    // zero emitted sprites exceed 8192 px.
    let cam_z1 = validate_camera(center[0], center[1], 2.0).unwrap();
    let (mesh_z1, quads_z1) = session
        .overlay_frame(&cam_z1, max_tex_dim)
        .expect("overlay built at CSS zoom 1");
    assert!(
        quads_z1.iter().all(|q| sprite_fits_gpu(q, max_tex_dim)),
        "no emitted overlay sprite may exceed 8192 px at CSS zoom 1"
    );
    assert!(
        session.overlay.marks().campaign_arrows.is_empty(),
        "over-budget arrow must not be rasterized at CSS zoom 1"
    );
    assert_eq!(
        session.overlay.marks().campaigns,
        vec![enemy_city_hex],
        "over-budget arrow must fall back to target city ring"
    );
    assert!(
        !mesh_z1.vertices.is_empty(),
        "target ring fallback must produce vector mesh geometry"
    );

    // CSS zoom 2 (device zoom 4): still over-budget, still zero oversized sprites.
    let cam_z2 = validate_camera(center[0], center[1], 4.0).unwrap();
    let (mesh_z2, quads_z2) = session
        .overlay_frame(&cam_z2, max_tex_dim)
        .expect("overlay built at CSS zoom 2");
    assert!(
        quads_z2.iter().all(|q| sprite_fits_gpu(q, max_tex_dim)),
        "no emitted overlay sprite may exceed 8192 px at CSS zoom 2"
    );
    assert!(session.overlay.marks().campaign_arrows.is_empty());
    assert_eq!(session.overlay.marks().campaigns, vec![enemy_city_hex]);
    assert!(!mesh_z2.vertices.is_empty());

    // Zoom back out to CSS zoom 0.5 (device zoom 1): full campaign arrow is restored!
    assert!(campaign_arrow_fits(&arrow, sans, 1.0, dpr, max_tex_dim));
    let cam_z05 = validate_camera(center[0], center[1], 1.0).unwrap();
    let (_mesh_z05, quads_z05) = session
        .overlay_frame(&cam_z05, max_tex_dim)
        .expect("overlay rebuilt at CSS zoom 0.5");
    assert_eq!(
        session.overlay.marks().campaign_arrows.len(),
        1,
        "zooming back out must restore the campaign arrow"
    );
    assert!(
        session.overlay.marks().campaigns.is_empty(),
        "target ring fallback must clear once the campaign arrow fits again"
    );
    assert!(
        !quads_z05.is_empty(),
        "restored campaign arrow must emit a rendered sprite quad"
    );
    for q in &quads_z05 {
        let (w, h) = (q.pixels.width(), q.pixels.height());
        assert!(
            w > 0 && h > 0 && w <= max_tex_dim && h <= max_tex_dim,
            "restored campaign arrow quad {w}x{h} must fit within {max_tex_dim}"
        );
    }
}

#[test]
fn oversized_city_banners_and_tags_are_bounded_at_high_dpr_and_guarded_before_upload() {
    // Regression (R2 Blocker 2): an accepted 128-'W' city name with the shipped display font at
    // DPR 4 and CSS zoom 2.4 previously produced an 8278x168 banner (> 8192 px wgpu limit).
    // Bounding rendered labels by (dpr, max_tex_dim) keeps actual Pieces::visible_layers output
    // strictly <= 8192 px at BOTH DPR 4 and DPR 8 while leaving real Legatum city names untouched,
    // and filter_upload_sprites enforces the final GPU dimension/pixel budget before upload.
    let art = shipped_art();
    let display_face = art.pieces.faces.as_ref().map(|f| &f.display);
    assert!(
        display_face.is_some(),
        "shipped terrain art must include display font faces"
    );

    // Real Legatum city names remain 100% untouched even at DPR 8 on an 8192 px device.
    for real_name in [
        "Constantinople",
        "Augusta Taurinorum",
        "Herakleia Trachinia",
    ] {
        for dpr in [1.0, 2.0, 4.0, 8.0] {
            assert_eq!(
                bound_banner_label(real_name, display_face, dpr, 8192),
                real_name,
                "real city name {real_name:?} must stay untouched at dpr={dpr}"
            );
        }
    }

    let mut setup = GameSetup::standard(3314, [Faction::Athens, Faction::Sparta]);
    setup.players.truncate(2);
    setup.width = 24;
    setup.height = 16;
    setup.barbarians = false;
    let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));

    let long_pos = Hex::from_offset(8, 8);
    let s1 = spawn_unit(&mut state, PlayerId(0), UnitKind::Settler, long_pos);
    let long_city_id = found_city(&mut state, s1, &mut Vec::new()).expect("found city 1");
    let normal_pos = Hex::from_offset(14, 8);
    let s2 = spawn_unit(&mut state, PlayerId(0), UnitKind::Settler, normal_pos);
    let normal_city_id = found_city(&mut state, s2, &mut Vec::new()).expect("found city 2");

    let mut view = observer_view_for(&state, PlayerId(0));
    for c in &mut view.cities {
        if c.id == long_city_id {
            c.name = "W".repeat(128);
            // Worst-case banner chrome: original capital star + level 9 walls + 5 upgrades + siege.
            c.original_capital = true;
            c.walls = true;
            c.walls_level = 9;
            c.walls_upgrades = 5;
            c.population = 12;
        } else if c.id == normal_city_id {
            c.name = "Herakleia Trachinia".into();
        }
    }
    let view_json = serde_json::to_string(&view).unwrap();
    let center = legatum_render::geom::hex_center(long_pos);
    let max_tex_dim = 8192u32;

    for dpr in [4.0f64, 8.0f64] {
        let mut session = MapSession::with_max_tex_dim(Some(art.clone()), dpr, max_tex_dim)
            .expect("create session");
        let (update, _) = session
            .show_view(&view_json)
            .expect("128-W city view must be accepted and bounded");

        let bounded_long = update
            .view
            .cities
            .iter()
            .find(|c| c.id == long_city_id)
            .expect("long city present");
        let bounded_normal = update
            .view
            .cities
            .iter()
            .find(|c| c.id == normal_city_id)
            .expect("normal city present");
        assert_eq!(
            bounded_normal.name, "Herakleia Trachinia",
            "normal city name must stay intact at dpr={dpr}"
        );
        assert!(
            bounded_long.name.ends_with('…') && bounded_long.name.chars().count() < 128,
            "128-W city name must be cleanly truncated at dpr={dpr}, got len={}",
            bounded_long.name.chars().count()
        );

        // Also attach a max-length 64-'W' target tag to exercise tag bounding at high DPR.
        let tag_turn = serde_json::json!({
            "tags": [{
                "hex": {"q": long_pos.q, "r": long_pos.r},
                "text": "W".repeat(MAX_TAG_CHARS),
                "tone": "kill"
            }]
        })
        .to_string();
        let piece_update = session
            .set_turn(&tag_turn)
            .expect("max-length tag accepted")
            .expect("piece update");

        // Synchronous Pieces renderer at CSS zoom 2.4 (`device zoom = 2.4 * dpr`).
        let mut pieces = Pieces::new(art.clone(), dpr, false);
        pieces.update_shared(update.view);
        pieces.set_focus(piece_update.focus);
        pieces.set_air(piece_update.air, piece_update.wings);

        let device_zoom = (2.4 * dpr) as f32;
        let cam = validate_camera(center[0], center[1], device_zoom).unwrap();
        // Keep a consistent 1000x600 CSS px viewport at both DPR 4 and DPR 8 so city banners and
        // target tags are on screen.
        let (vp_w, vp_h) = ((1000.0 * dpr) as f32, (600.0 * dpr) as f32);
        let (quads, tags) = pieces.visible_layers(&cam, vp_w, vp_h);
        assert!(
            !quads.is_empty(),
            "expected city banner sprites rendered at dpr={dpr}"
        );
        assert!(
            !tags.is_empty(),
            "expected target tag sprite rendered at dpr={dpr}"
        );

        for quad in quads.iter().chain(tags.iter()) {
            let (w, h) = (quad.pixels.width(), quad.pixels.height());
            assert!(
                sprite_fits_gpu(quad, max_tex_dim),
                "rendered sprite {w}x{h} at dpr={dpr} exceeded {max_tex_dim} px or pixel budget"
            );
        }

        // Verify the final GPU upload filter keeps all valid sprites at max_tex_dim = 8192 and
        // drops sprites exceeding a tighter device limit (e.g. 256 px).
        let kept_all = filter_upload_sprites(quads.clone(), max_tex_dim);
        assert_eq!(kept_all.len(), quads.len());

        let tight_cap = 256u32;
        let filtered = filter_upload_sprites(quads.clone(), tight_cap);
        assert!(
            filtered.len() < quads.len(),
            "expected final upload filter to drop >256 px banner sprites at dpr={dpr}"
        );
        for q in &filtered {
            assert!(q.pixels.width() <= tight_cap && q.pixels.height() <= tight_cap);
        }
    }
}

#[test]
fn campaign_arrows_respect_aggregate_per_frame_pixel_budget() {
    // Regression (R3 Finding): 40 individually-fitting diagonal campaign arrows on an 80x72 map
    // (~14.5M px each at device zoom 1.70 -> 1.71) would previously consume ~4.66 GB across a
    // zoom transition, exceeding wasm32's 4 GiB address space. The aggregate per-frame pixel
    // budget caps total rasterized arrow area to MAX_FRAME_CAMPAIGN_ARROW_PIXELS (24M px, ~96 MiB
    // RGBA; <= 192 MiB across a 2x transition), falls overflow arrows back to vector target rings,
    // and restores all 40 arrows automatically when zooming back out.
    let art = shipped_art();
    let sans = art.pieces.faces.as_ref().map(|f| &f.sans);
    let dpr = 2.0;
    let max_tex_dim = 8192u32;

    // 40 distinct diagonal campaign arrows across an 80x72 map, each individually fitting within
    // MAX_CAMPAIGN_ARROW_PIXELS (16M px) at device zoom 1.70 and 1.71 while exceeding the
    // aggregate per-frame budget (24M px) in combination.
    let arrows: Vec<CampaignArrow> = (0..40i32)
        .map(|i| {
            let from = Hex::from_offset(2 + (i % 5), 2 + (i / 5));
            let to = Hex::from_offset(42 + (i % 5), 38 + (i / 5));
            CampaignArrow {
                from: vec![from],
                to,
                label: format!("Campaign {i}"),
                tag: format!("C{i}"),
            }
        })
        .collect();

    // Every arrow individually fits at both device zoom 1.70 and 1.71.
    for zoom in [1.70f32, 1.71f32] {
        for arrow in &arrows {
            assert!(
                campaign_arrow_fits(arrow, sans, zoom, dpr, max_tex_dim),
                "each test arrow must individually fit at zoom={zoom}"
            );
        }
        let mut fallback = Vec::new();
        let kept =
            filter_campaign_arrows(arrows.clone(), &mut fallback, sans, zoom, dpr, max_tex_dim);
        let kept_pixels: u64 = kept
            .iter()
            .filter_map(|a| campaign_arrow_pixmap_size(a, sans, zoom, dpr))
            .map(|(w, h)| w.saturating_mul(h))
            .sum();
        assert!(
            kept_pixels <= MAX_FRAME_CAMPAIGN_ARROW_PIXELS,
            "aggregate pixels {kept_pixels} at zoom={zoom} exceeded {MAX_FRAME_CAMPAIGN_ARROW_PIXELS}"
        );
        assert!(
            !kept.is_empty() && kept.len() < arrows.len(),
            "expected some arrows kept and overflow arrows routed to fallback at zoom={zoom}, kept={}",
            kept.len()
        );
        assert_eq!(
            kept.len() + fallback.len(),
            arrows.len(),
            "every overflow arrow must fall back to a target ring (none dropped silently)"
        );
    }

    // Zooming back out to device zoom 0.2 restores all 40 arrows automatically.
    let mut fallback_out = Vec::new();
    let kept_out = filter_campaign_arrows(
        arrows.clone(),
        &mut fallback_out,
        sans,
        0.2,
        dpr,
        max_tex_dim,
    );
    let kept_out_pixels: u64 = kept_out
        .iter()
        .filter_map(|a| campaign_arrow_pixmap_size(a, sans, 0.2, dpr))
        .map(|(w, h)| w.saturating_mul(h))
        .sum();
    assert_eq!(
        kept_out.len(),
        arrows.len(),
        "zooming out to 0.2 must restore all 40 campaign arrows"
    );
    assert!(
        fallback_out.is_empty(),
        "no fallback rings should remain once all 40 arrows fit at zoom 0.2"
    );
    assert!(kept_out_pixels <= MAX_FRAME_CAMPAIGN_ARROW_PIXELS);
}
