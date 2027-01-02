//! Deterministic adversarial FFI, viewport, overflow, and memory-safety stress suite for
//! `legatum-map-web`.

use legatum_map_web::guard::{
    DrawDecision, GROUND_SIDE, MAX_MAP_TILES, MAX_PACK_BONES, MAX_PACK_BYTES, MAX_PACK_FILES,
    MAX_PACK_NAME_BYTES, MAX_PACKET_JSON_BYTES, MAX_POSE_UNITS, MAX_SCREEN_COORD, MAX_SHORE_DIM,
    MAX_SURFACE_DIM, MAX_SURFACE_PIXELS, MAX_VIEWPORT_CSS, MAX_WORLD_COORD, MAX_ZOOM,
    MIN_SHORE_DIM, MIN_ZOOM, POSE_BYTES_PER_BONE, POSE_STRIDE, PendingFrames, check_pack_budget,
    clamp_initial_surface, sanitize_aim_for_input, sanitize_aim_output, sanitize_ground_output,
    sanitize_pick_output, sanitize_pose_rows, sanitize_screen_point, sanitize_stand_output,
    sanitize_world_point, validate_draw_frame, validate_ground_size, validate_pack_manifest,
    validate_pack_name, validate_pack_picture_size, validate_packet_json, validate_page,
    validate_page_part, validate_page_place, validate_page_size, validate_shores,
    validate_tile_bytes, validate_view_matrices, validate_view_params,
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

    // Matrix pair guard rejects any non-finite forward or inverse entry (used on wasm32 against
    // the real `legatum_render::View` forward and inverse matrices to block singular views such as
    // `(1e6, 1e6, 1000, 20, 0, 1, 1)` without duplicating projection math in `guard.rs`).
    let id = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    assert!(validate_view_matrices(&id, &id).is_ok());
    let mut bad_inv = id;
    bad_inv[15] = f32::NAN;
    assert!(validate_view_matrices(&id, &bad_inv).is_err());
    bad_inv[15] = f32::INFINITY;
    assert!(validate_view_matrices(&id, &bad_inv).is_err());
    let mut bad_fwd = id;
    bad_fwd[0] = f32::NEG_INFINITY;
    assert!(validate_view_matrices(&bad_fwd, &id).is_err());

    // Normal tabletop views across leans, turns, zooms, and viewport sizes stay accepted.
    for lean in [20.0, 35.0, 50.0, 90.0] {
        for turn in [0.0, 45.0, 180.0, 315.0] {
            for (vw, vh) in [
                (390.0, 844.0),
                (1000.0, 600.0),
                (1440.0, 900.0),
                (3840.0, 2160.0),
            ] {
                for zoom in [0.12, 0.28, 0.8, 1.25, 2.4] {
                    assert!(
                        validate_view_params(900.0, 700.0, zoom, lean, turn, vw, vh).is_ok(),
                        "rejected normal view zoom={zoom} lean={lean} turn={turn} size={vw}x{vh}"
                    );
                }
            }
        }
    }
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

    // Regression (Finding 1): `Shores::texel`/`Shores::dry` requires bilinear sampling (>= 2 texels
    // per axis), so 1x1, 1x8, and 8x1 full textures panic and must be rejected.
    assert!(validate_shores(&[1, 1], &[0, 0, 1, 1], 4).is_err());
    assert!(validate_shores(&[1, 8], &[0, 0, 1, 8], 32).is_err());
    assert!(validate_shores(&[1, 8], &[0, 0, 1, 1], 4).is_err());
    assert!(validate_shores(&[8, 1], &[0, 0, 8, 1], 32).is_err());
    assert!(validate_shores(&[8, 1], &[0, 0, 1, 1], 4).is_err());

    // 1x1 patches inside a >= 2x2 full texture remain valid.
    assert_eq!(
        validate_shores(&[2, 2], &[0, 0, 1, 1], 4).unwrap(),
        ([2, 2], [0, 0, 1, 1])
    );
    assert_eq!(
        validate_shores(&[2, 2], &[1, 1, 1, 1], 4).unwrap(),
        ([2, 2], [1, 1, 1, 1])
    );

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

    // A page that comes in parts: its size, each part and its place.
    assert!(validate_page_size([8192, 4096], 8192).is_ok());
    for (texels, limit) in [
        ([0, 64], 8192),
        ([8192, 8192], 8192),
        ([8193, 64], 16384),
        ([4096, 64], 2048),
    ] {
        assert!(
            validate_page_size(texels, limit).is_err(),
            "accepted {texels:?}"
        );
    }
    assert!(validate_page_part([448, 0], [448, 12]).is_ok());
    for (at, size) in [
        ([0, 0], [0, 448]),
        ([0, 0], [448, 0]),
        ([8000, 0], [448, 448]),
        ([0, u32::MAX], [448, 448]),
    ] {
        assert!(
            validate_page_part(at, size).is_err(),
            "accepted {at:?} {size:?}"
        );
    }
    assert!(validate_page_place(-40.0, -44.0, 4000.0, 3000.0).is_ok());
    for [left, top, width, height] in [
        [f32::NAN, 0.0, 10.0, 10.0],
        [0.0, MAX_WORLD_COORD * 2.0, 10.0, 10.0],
        [0.0, 0.0, 0.0, 10.0],
        [0.0, 0.0, 10.0, f32::INFINITY],
    ] {
        assert!(validate_page_place(left, top, width, height).is_err());
    }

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
fn pack_derived_texture_dimensions_are_validated_before_upload() {
    // Regression (Finding 6): a 393,512-byte pack with 1 bone and 8,193 poses fits the byte budget
    // but derives a 3x8193 Rgba32Float pose texture that exceeds WebGPU's 8192 limit.
    let manifest_8193 = br#"{"format":1,"paint":{"size":[256,256]},"bones":1,"poses":8193}"#;
    let poses_8193_bytes = 8193 * POSE_BYTES_PER_BONE; // 393,264 bytes
    assert!(check_pack_budget(0, manifest_8193.len(), poses_8193_bytes).is_ok());
    assert!(
        validate_pack_manifest("unit-foot", manifest_8193, Some(poses_8193_bytes), 8192).is_err(),
        "1-bone 8193-pose pack must be rejected before GPU upload"
    );

    // Boundary: 1 bone with 8,192 poses fits an 8192-limit device but is rejected on a 4096-limit device.
    let manifest_8192 = br#"{"format":1,"paint":{"size":[256,256]},"bones":1,"poses":8192}"#;
    let poses_8192_bytes = 8192 * POSE_BYTES_PER_BONE;
    assert!(
        validate_pack_manifest("unit-foot", manifest_8192, Some(poses_8192_bytes), 8192).is_ok()
    );
    assert!(
        validate_pack_manifest("unit-foot", manifest_8192, Some(poses_8192_bytes), 4096).is_err()
    );

    // Derived pose texture width (`bones * 3`) also obeys device limit and MAX_PACK_BONES.
    let manifest_128_bones = br#"{"format":1,"paint":{"size":[64,64]},"bones":128,"poses":1}"#;
    assert!(
        validate_pack_manifest(
            "unit-foot",
            manifest_128_bones,
            Some(128 * POSE_BYTES_PER_BONE),
            8192
        )
        .is_ok()
    );
    assert!(
        validate_pack_manifest(
            "unit-foot",
            manifest_128_bones,
            Some(128 * POSE_BYTES_PER_BONE),
            256
        )
        .is_err()
    );
    let manifest_too_many_bones = format!(
        r#"{{"format":1,"paint":{{"size":[64,64]}},"bones":{},"poses":1}}"#,
        MAX_PACK_BONES + 1
    );
    assert!(
        validate_pack_manifest(
            "unit-foot",
            manifest_too_many_bones.as_bytes(),
            Some((MAX_PACK_BONES as usize + 1) * POSE_BYTES_PER_BONE),
            8192
        )
        .is_err()
    );

    // Paint sheet dimensions obey device limit and pixel budget.
    assert!(validate_pack_picture_size(2048, 2048, 8192).is_ok());
    assert!(validate_pack_picture_size(0, 64, 8192).is_err());
    assert!(validate_pack_picture_size(4096, 1024, 2048).is_err());
    assert!(validate_pack_picture_size(8192, 8192, 8192).is_err());
    assert!(
        validate_pack_manifest(
            "unit-foot",
            br#"{"format":1,"paint":{"size":[8192,8192]}}"#,
            None,
            8192
        )
        .is_err()
    );
    // Optional material sheet dimensions obey the same cap and pixel budget as paint.
    assert!(
        validate_pack_manifest(
            "unit-foot",
            br#"{"format":1,"paint":{"size":[1024,1024]},"material":{"size":[2048,1024]}}"#,
            None,
            8192
        )
        .is_ok()
    );
    for bad in [
        &br#"{"format":1,"paint":{"size":[256,256]},"material":{"size":[8192,8192]}}"#[..],
        &br#"{"format":1,"paint":{"size":[256,256]},"material":{"size":[0,64]}}"#[..],
        &br#"{"format":1,"paint":{"size":[256,256]},"material":{"size":[4096,1024]}}"#[..],
        &br#"{"format":1,"paint":{"size":[256,256]},"material":true}"#[..],
    ] {
        let cap = if bad.windows(4).any(|w| w == b"4096") {
            2048
        } else {
            8192
        };
        assert!(
            validate_pack_manifest("unit-foot", bad, None, cap).is_err(),
            "{}",
            std::str::from_utf8(bad).unwrap()
        );
    }

    // Every shipped tabletop pack under assets/tabletop/ must pass validation cleanly.
    let packs_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
    let mut checked = 0usize;
    for entry in std::fs::read_dir(&packs_dir).expect("read assets/tabletop") {
        let dir = entry.expect("dir entry").path();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let manifest_path = dir.join("manifest.json");
        if !manifest_path.is_file() {
            continue;
        }
        let manifest = std::fs::read(&manifest_path).expect("read manifest.json");
        let poses_path = dir.join("poses.f32");
        let poses_len = poses_path.is_file().then(|| {
            std::fs::metadata(&poses_path)
                .expect("stat poses.f32")
                .len() as usize
        });
        assert!(
            validate_pack_manifest(&name, &manifest, poses_len, 8192).is_ok(),
            "shipped pack {name} failed validation"
        );
        checked += 1;
    }
    assert!(
        checked >= 80,
        "expected at least 80 shipped tabletop packs, found {checked}"
    );
}

/// It bends by the poses of the pack it is a finer copy of. No other pack may come without its own.
#[test]
fn only_a_finer_copy_of_a_unit_may_come_without_poses() {
    let list = |bones: u32, more: &str| {
        format!(r#"{{"format":2,"paint":{{"size":[64,64]}},"bones":{bones}{more}}}"#).into_bytes()
    };
    let check = |name: &str, more: &str, poses| {
        validate_pack_manifest(name, &list(24, more), poses, 8192).is_ok()
    };
    let of_foot = r#","poses_of":"unit-foot""#;
    assert!(check("unit-foot-close", of_foot, None));
    // Named wrongly, or not at all.
    assert!(!check("unit-foot-close", "", None));
    assert!(!check(
        "unit-foot-close",
        r#","poses_of":"unit-settler""#,
        None
    ));
    assert!(!check(
        "unit-foot-close",
        r#","poses_of":"unit-foot-close""#,
        None
    ));
    assert!(!check("unit-foot-close", r#","poses_of":7"#, None));
    // Any other pack.
    for name in [
        "unit-foot",
        "unit-settler-close",
        "town-foot-close",
        "works",
    ] {
        assert!(!check(name, of_foot, None), "{name}");
    }
    assert!(!check(
        "town-ancient-close",
        r#","poses_of":"town-ancient""#,
        None
    ));
    // Poses it says nothing of, or says it has and lacks.
    assert!(!check("unit-foot-close", of_foot, Some(48)));
    assert!(!check(
        "unit-foot-close",
        r#","poses_of":"unit-foot","poses":4"#,
        None
    ));
    // Its bones still have to fit.
    let bones = |n| validate_pack_manifest("unit-foot-close", &list(n, of_foot), None, 256).is_ok();
    assert!(bones(85) && !bones(86) && !bones(129));
}

#[test]
fn pose_unit_sanitization_drops_nan_extreme_headings_and_caps_count() {
    let valid_row = [
        0.0f32, 5.0, 120.0, 80.0, 1.5, 0.5, 1.0, 10.0, 20.0, 15.0, 1.0, 125.0, 85.0, 120.0, 80.0,
        0.1, -0.1,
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
        0.0,
        0.0,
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
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    let extreme_pos_row = [
        3.0, 5.0, 1e20, 80.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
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
            assert!(rsw >= MIN_SHORE_DIM && rsh >= MIN_SHORE_DIM);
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
