//! Deterministic adversarial FFI, viewport, overflow, and memory-safety stress suite for
//! `legatum-map-web`.

use legatum_map_web::guard::{
    DrawDecision, GROUND_SIDE, MAX_MAP_TILES, MAX_PACK_BYTES, MAX_PACK_FILES, MAX_PACK_NAME_BYTES,
    MAX_PACKET_JSON_BYTES, MAX_POSE_UNITS, MAX_SCREEN_COORD, MAX_SHORE_DIM, MAX_SURFACE_DIM,
    MAX_SURFACE_PIXELS, MAX_VIEWPORT_CSS, MAX_WORLD_COORD, MAX_ZOOM, MIN_ZOOM, POSE_STRIDE,
    PendingFrames, check_pack_budget, clamp_initial_surface, sanitize_aim_for_input,
    sanitize_aim_output, sanitize_ground_output, sanitize_pick_output, sanitize_pose_rows,
    sanitize_screen_point, sanitize_stand_output, sanitize_world_point, validate_draw_frame,
    validate_ground_size, validate_pack_name, validate_packet_json, validate_page, validate_shores,
    validate_tile_bytes, validate_view_params,
};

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

    fn next_f32(&mut self, lo: f32, hi: f32) -> f32 {
        let t = (self.next_u64() >> 40) as f32 / ((1u64 << 24) as f32);
        lo + (hi - lo) * t
    }
}

#[test]
fn initial_surface_clamping_prevents_zero_overflow_and_oom() {
    for (w, h, limit) in [
        (0, 0, 8192),
        (0, 900, 8192),
        (1440, 0, 8192),
        (u32::MAX, u32::MAX, 8192),
        (u32::MAX, 1, 8192),
        (1, u32::MAX, 8192),
        (8192, 8192, 16384),
        (16384, 16384, 16384),
        (4096, 4096, 2048),
        (100, 100, 0),
        (u32::MAX, u32::MAX, u32::MAX),
    ] {
        let (cw, ch) = clamp_initial_surface(w, h, limit);
        let cap = limit.clamp(1, MAX_SURFACE_DIM);
        assert!((1..=cap).contains(&cw));
        assert!((1..=cap).contains(&ch));
        assert!(u64::from(cw) * u64::from(ch) <= MAX_SURFACE_PIXELS);
    }

    for (w, h) in [(1000, 600), (1440, 900), (3840, 2160), (7680, 4320)] {
        assert_eq!(clamp_initial_surface(w, h, 8192), (w, h));
    }
}

#[test]
fn draw_view_validation_blocks_oom_and_nan_clock_poisoning() {
    // Zero-sized canvas skips cleanly when clock is finite.
    assert_eq!(
        validate_draw_frame(0, 0, 1.0, 8192).unwrap(),
        DrawDecision::Skip
    );
    assert_eq!(
        validate_draw_frame(0, 900, 0.0, 8192).unwrap(),
        DrawDecision::Skip
    );
    assert_eq!(
        validate_draw_frame(1440, 0, 42.5, 8192).unwrap(),
        DrawDecision::Skip
    );

    // Regression: non-finite seconds must be rejected before poisoning Board.drawn / Uniform.seconds.
    for bad_sec in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(validate_draw_frame(1440, 900, bad_sec, 8192).is_err());
        assert!(validate_draw_frame(0, 0, bad_sec, 8192).is_err());
    }

    // Regression: oversized viewports and u32::MAX must be rejected before GPU target allocation.
    for (w, h, limit) in [
        (u32::MAX, u32::MAX, 8192),
        (u32::MAX, 1, 8192),
        (1, u32::MAX, 8192),
        (MAX_SURFACE_DIM + 1, 100, 16384),
        (100, MAX_SURFACE_DIM + 1, 16384),
        (8192, 8192, 8192), // 67M px exceeds 36M pixel budget
        (4096, 100, 2048),  // exceeds device limit
    ] {
        assert!(
            validate_draw_frame(w, h, 1.0, limit).is_err(),
            "expected ({w}, {h}, limit={limit}) to be rejected"
        );
    }

    // Normal desktop/retina/8K viewports pass.
    for (w, h) in [(1000, 600), (1440, 900), (3840, 2160), (7680, 4320)] {
        assert_eq!(
            validate_draw_frame(w, h, 12.5, 8192).unwrap(),
            DrawDecision::Draw([w, h])
        );
    }
}

#[test]
fn set_view_validation_blocks_matrix_overflow_and_nan() {
    // Valid baseline.
    assert!(validate_view_params(900.0, 700.0, 1.25, 50.0, 0.0, 1440.0, 900.0).is_ok());
    assert!(validate_view_params(-500.0, 500.0, 0.28, 20.0, -720.0, 390.0, 844.0).is_ok());

    // Non-finite values in any slot.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(validate_view_params(bad, 0.0, 1.0, 50.0, 0.0, 800.0, 600.0).is_err());
        assert!(validate_view_params(0.0, bad, 1.0, 50.0, 0.0, 800.0, 600.0).is_err());
        assert!(validate_view_params(0.0, 0.0, bad, 50.0, 0.0, 800.0, 600.0).is_err());
        assert!(validate_view_params(0.0, 0.0, 1.0, bad, 0.0, 800.0, 600.0).is_err());
        assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, bad, 800.0, 600.0).is_err());
        assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, bad, 600.0).is_err());
        assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, 800.0, bad).is_err());
    }

    // Regression: extreme finite values that overflow View::matrix() to inf/NaN.
    assert!(validate_view_params(0.0, 0.0, f32::MIN_POSITIVE, 50.0, 0.0, 1440.0, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, 1e-36, 50.0, 0.0, 1440.0, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, 0.0, 50.0, 0.0, 1440.0, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, -1.0, 50.0, 0.0, 1440.0, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, MAX_ZOOM * 2.0, 50.0, 0.0, 1440.0, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, MIN_ZOOM * 0.5, 50.0, 0.0, 1440.0, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, f32::MAX, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, 1440.0, f32::MAX).is_err());
    assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, 0.5, 900.0).is_err());
    assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, 1440.0, 0.0).is_err());
    assert!(validate_view_params(0.0, 0.0, 1.0, 50.0, 0.0, MAX_VIEWPORT_CSS + 1.0, 900.0).is_err());
    assert!(
        validate_view_params(MAX_WORLD_COORD * 2.0, 0.0, 1.0, 50.0, 0.0, 800.0, 600.0).is_err()
    );
    assert!(
        validate_view_params(0.0, -MAX_WORLD_COORD * 2.0, 1.0, 50.0, 0.0, 800.0, 600.0).is_err()
    );
}

#[test]
fn shore_rectangle_validation_blocks_wasm32_overflow_wraparound() {
    // Regression: on wasm32 (32-bit usize), u32::MAX + 2 wrapped to 1 <= 1024 and bypassed fits!
    assert!(validate_shores(&[1024, 1024], &[u32::MAX, 0, 2, 1], 8).is_err());
    assert!(validate_shores(&[1024, 1024], &[0, u32::MAX, 1, 2], 8).is_err());
    assert!(validate_shores(&[1024, 1024], &[u32::MAX - 10, 0, 20, 1], 80).is_err());

    // Regression: 32-bit w * h * 4 wraparound attempts.
    assert!(validate_shores(&[8192, 8192], &[0, 0, 0x4000_0001, 1], 4).is_err());
    assert!(validate_shores(&[8192, 8192], &[0, 0, 65536, 65536], 0).is_err());

    // Wrong slice arity, zero dims, out-of-bounds, mismatched byte count.
    assert!(validate_shores(&[1024], &[0, 0, 1, 1], 4).is_err());
    assert!(validate_shores(&[1024, 1024], &[0, 0, 1], 4).is_err());
    assert!(validate_shores(&[0, 1024], &[0, 0, 1, 1], 4).is_err());
    assert!(validate_shores(&[MAX_SHORE_DIM + 1, 16], &[0, 0, 1, 1], 4).is_err());
    assert!(validate_shores(&[16, 16], &[0, 0, 0, 1], 0).is_err());
    assert!(validate_shores(&[16, 16], &[0, 0, 1, 0], 0).is_err());
    assert!(validate_shores(&[16, 16], &[15, 0, 2, 1], 8).is_err());
    assert!(validate_shores(&[16, 16], &[0, 0, 4, 4], 60).is_err());
    assert!(validate_shores(&[16, 16], &[0, 0, 4, 4], 68).is_err());

    // Valid full and partial rectangles (including 8192x8192 without allocating).
    assert_eq!(
        validate_shores(&[16, 16], &[2, 3, 4, 5], 4 * 5 * 4).unwrap(),
        ([16, 16], [2, 3, 4, 5])
    );
    assert_eq!(
        validate_shores(
            &[MAX_SHORE_DIM, MAX_SHORE_DIM],
            &[0, 0, MAX_SHORE_DIM, MAX_SHORE_DIM],
            (MAX_SHORE_DIM as usize) * (MAX_SHORE_DIM as usize) * 4,
        )
        .unwrap(),
        (
            [MAX_SHORE_DIM, MAX_SHORE_DIM],
            [0, 0, MAX_SHORE_DIM, MAX_SHORE_DIM]
        )
    );
}

#[test]
fn coordinate_sanitizers_never_propagate_nan_or_inf() {
    for bad in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        MAX_WORLD_COORD * 2.0,
    ] {
        assert!(sanitize_world_point(bad, 0.0).is_none());
        assert!(sanitize_world_point(0.0, bad).is_none());
        assert!(sanitize_aim_for_input(bad, 0.0, 0.0, 100.0, 100.0).is_none());
        assert!(sanitize_aim_for_input(0.0, 0.0, bad, 100.0, 100.0).is_none());
    }
    for bad in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        MAX_SCREEN_COORD * 2.0,
    ] {
        assert!(sanitize_screen_point(bad, 10.0).is_none());
        assert!(sanitize_screen_point(10.0, bad).is_none());
        assert!(sanitize_aim_for_input(0.0, 0.0, 0.0, bad, 10.0).is_none());
    }

    // Output sanitizers guarantee finite results and preserve stand's 2-element ABI.
    assert_eq!(sanitize_ground_output(f32::NAN), 0.0);
    assert_eq!(sanitize_ground_output(f32::INFINITY), 0.0);
    assert_eq!(sanitize_ground_output(12.5), 12.5);

    assert_eq!(sanitize_stand_output([f32::NAN, 1.0]), vec![0.0, 0.0]);
    assert_eq!(sanitize_stand_output([1.0, f32::INFINITY]), vec![0.0, 0.0]);
    assert_eq!(sanitize_stand_output([3.5, -4.5]), vec![3.5, -4.5]);

    assert!(sanitize_pick_output(Some(([f32::NAN, 0.0], 0))).is_empty());
    assert!(sanitize_pick_output(Some(([0.0, f32::INFINITY], 1))).is_empty());
    assert_eq!(
        sanitize_pick_output(Some(([10.0, 20.0], 5))),
        vec![10.0, 20.0, 5.0]
    );

    assert!(sanitize_aim_output(Some([f32::NAN, 0.0])).is_empty());
    assert!(sanitize_aim_output(Some([f32::NEG_INFINITY, 0.0])).is_empty());
    assert_eq!(sanitize_aim_output(Some([50.0, 60.0])), vec![50.0, 60.0]);
}

#[test]
fn ground_page_packet_tile_and_pack_guards() {
    // Regression: ground canvas MUST be exactly 1024x1024.
    assert!(validate_ground_size(GROUND_SIDE, GROUND_SIDE).is_ok());
    for (w, h) in [
        (0, 0),
        (512, 512),
        (1024, 1023),
        (1023, 1024),
        (2048, 2048),
        (u32::MAX, 1024),
    ] {
        assert!(
            validate_ground_size(w, h).is_err(),
            "accepted ground {w}x{h}"
        );
    }

    // Page validation: texels, pixel budget, and finite world rect.
    assert!(validate_page([2048, 1024], -40.0, -44.0, 4000.0, 3000.0, 8192).is_ok());
    assert!(validate_page([0, 1024], 0.0, 0.0, 100.0, 100.0, 8192).is_err());
    assert!(validate_page([8192, 8192], 0.0, 0.0, 100.0, 100.0, 8192).is_err());
    assert!(validate_page([4096, 100], 0.0, 0.0, 100.0, 100.0, 2048).is_err());
    assert!(validate_page([512, 512], f32::NAN, 0.0, 100.0, 100.0, 8192).is_err());
    assert!(validate_page([512, 512], 0.0, 0.0, 0.0, 100.0, 8192).is_err());
    assert!(validate_page([512, 512], 0.0, 0.0, -10.0, 100.0, 8192).is_err());
    assert!(validate_page([512, 512], f32::MAX, 0.0, 100.0, 100.0, 8192).is_err());

    // Packet JSON and tile byte buffer size caps.
    assert!(validate_packet_json("{}").is_ok());
    let oversized_json = " ".repeat(MAX_PACKET_JSON_BYTES + 1);
    assert!(validate_packet_json(&oversized_json).is_err());

    let ok_tiles = vec![0u8; MAX_MAP_TILES];
    assert!(validate_tile_bytes(&ok_tiles).is_ok());
    let too_many_tiles = vec![0u8; MAX_MAP_TILES + 1];
    assert!(validate_tile_bytes(&too_many_tiles).is_err());

    // Pack name and budget guards.
    assert!(validate_pack_name("works").is_ok());
    assert!(validate_pack_name("landmark-marib-dam").is_ok());
    for bad_name in [
        "",
        "../secret",
        "a/b",
        "a\\b",
        "bad\0name",
        &"x".repeat(MAX_PACK_NAME_BYTES + 1),
    ] {
        assert!(
            validate_pack_name(bad_name).is_err(),
            "accepted {bad_name:?}"
        );
    }
    assert!(check_pack_budget(0, 0, 1024).is_ok());
    assert!(check_pack_budget(MAX_PACK_FILES, 0, 1).is_err());
    assert!(check_pack_budget(0, MAX_PACK_BYTES, 1).is_err());
    assert!(check_pack_budget(0, 10, usize::MAX).is_err());
}

#[test]
fn pose_unit_sanitization_drops_nan_extreme_headings_and_caps_count() {
    let valid_row = [
        0.0f32, 5.0, 120.0, 80.0, 1.5, 0.5, 1.0, 10.0, 20.0, 15.0, 1.0, 125.0, 85.0,
    ];
    let nan_row = [
        1.0,
        5.0,
        f32::NAN,
        80.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
    ];
    // Regression: heading = f32::MAX caused (heading - rest + PI).rem_euclid(TAU) = NaN.
    let extreme_heading_row = [
        2.0,
        5.0,
        100.0,
        80.0,
        f32::MAX,
        1.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
    ];
    let extreme_pos_row = [
        3.0, 5.0, 1e20, 80.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,
    ];

    let mut input = Vec::new();
    input.extend_from_slice(&valid_row);
    input.extend_from_slice(&nan_row);
    input.extend_from_slice(&extreme_heading_row);
    input.extend_from_slice(&extreme_pos_row);
    input.extend_from_slice(&[1.0, 2.0, 3.0]); // trailing partial row

    let out = sanitize_pose_rows(&input);
    assert_eq!(out, valid_row);

    // Row count cap.
    let huge: Vec<f32> = valid_row
        .iter()
        .copied()
        .cycle()
        .take((MAX_POSE_UNITS + 10) * POSE_STRIDE)
        .collect();
    assert_eq!(
        sanitize_pose_rows(&huge).len(),
        MAX_POSE_UNITS * POSE_STRIDE
    );
}

#[test]
fn pending_frames_saturating_accounting_never_underflows() {
    let p = PendingFrames::new();
    assert!(!p.has_pending());
    assert!(!p.busy());
    assert_eq!(p.count(), 0);

    // Spurious extra completions at zero must never underflow to u32::MAX.
    p.complete();
    p.complete();
    assert!(!p.has_pending());
    assert!(!p.busy());
    assert_eq!(p.count(), 0);

    p.begin();
    assert!(p.has_pending());
    assert!(!p.busy());
    p.begin();
    assert!(p.has_pending());
    assert!(p.busy());

    p.complete();
    assert!(p.has_pending());
    assert!(!p.busy());
    p.complete();
    assert!(!p.has_pending());
    assert!(!p.busy());
    p.complete();
    assert_eq!(p.count(), 0);
}

#[test]
fn deterministic_adversarial_churn_stress() {
    let mut rng = Rng(0x3310_dead_beef_9999);
    let specials = [
        0.0f32,
        -0.0,
        1.0,
        -1.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        f32::MIN_POSITIVE,
        1e-4,
        500.0,
        1e7,
    ];

    for i in 0..2000usize {
        let pick_f = |r: &mut Rng| -> f32 {
            if (r.next_u64() & 3) == 0 {
                specials[(r.next_u64() as usize) % specials.len()]
            } else {
                r.next_f32(-2000.0, 2000.0)
            }
        };

        let (aim_x, aim_y) = (pick_f(&mut rng), pick_f(&mut rng));
        let zoom = pick_f(&mut rng);
        let lean = pick_f(&mut rng);
        let turn = pick_f(&mut rng);
        let vw = pick_f(&mut rng);
        let vh = pick_f(&mut rng);
        if validate_view_params(aim_x, aim_y, zoom, lean, turn, vw, vh).is_ok() {
            assert!(aim_x.abs() <= MAX_WORLD_COORD && aim_y.abs() <= MAX_WORLD_COORD);
            assert!((MIN_ZOOM..=MAX_ZOOM).contains(&zoom));
            assert!((1.0..=MAX_VIEWPORT_CSS).contains(&vw));
            assert!((1.0..=MAX_VIEWPORT_CSS).contains(&vh));
        }

        let w = if i % 5 == 0 {
            u32::MAX
        } else {
            (rng.next_u64() as u32) % 16_384
        };
        let h = if i % 7 == 0 {
            u32::MAX
        } else {
            (rng.next_u64() as u32) % 16_384
        };
        let (cw, ch) = clamp_initial_surface(w, h, 8192);
        assert!(cw >= 1 && ch >= 1 && u64::from(cw) * u64::from(ch) <= MAX_SURFACE_PIXELS);

        let sec = pick_f(&mut rng);
        if let Ok(DrawDecision::Draw([dw, dh])) = validate_draw_frame(w, h, sec, 8192) {
            assert!(sec.is_finite());
            assert!(dw >= 1 && dh >= 1 && u64::from(dw) * u64::from(dh) <= MAX_SURFACE_PIXELS);
        }

        let sw = (rng.next_u64() as u32) % 10_000;
        let sh = (rng.next_u64() as u32) % 10_000;
        let sx = if i % 11 == 0 {
            u32::MAX
        } else {
            (rng.next_u64() as u32) % 10_000
        };
        let sy = (rng.next_u64() as u32) % 10_000;
        let pw = (rng.next_u64() as u32) % 64;
        let ph = (rng.next_u64() as u32) % 64;
        let len = (pw as usize).saturating_mul(ph as usize).saturating_mul(4);
        if let Ok(([rsw, rsh], [rx, ry, rpw, rph])) =
            validate_shores(&[sw, sh], &[sx, sy, pw, ph], len)
        {
            assert!(u64::from(rx) + u64::from(rpw) <= u64::from(rsw));
            assert!(u64::from(ry) + u64::from(rph) <= u64::from(rsh));
        }

        let g = sanitize_ground_output(pick_f(&mut rng));
        assert!(g.is_finite());
        let st = sanitize_stand_output([pick_f(&mut rng), pick_f(&mut rng)]);
        assert_eq!(st.len(), 2);
        assert!(st[0].is_finite() && st[1].is_finite());
    }
}
