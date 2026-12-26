//! Pure-Rust FFI validation, overflow guards, and frame-slot accounting shared between the
//! `wasm32` [`crate::WebMap`] wrapper and native deterministic stress tests.
//!
//! Kept free of `legatum-render/landscape` so native workspace builds never unify the optional
//! 3D-map feature into `legatum-native`.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

/// Maximum map side and tile count (matches `legatum_render::board::packets::Sight`).
pub const MAX_MAP_DIM: usize = 128;
pub const MAX_MAP_TILES: usize = MAX_MAP_DIM * MAX_MAP_DIM;

/// Exact side length of an installed 2D open-ground texture (`crates/render/src/board/ground.rs`).
pub const GROUND_SIDE: u32 = 1024;

/// Minimum and maximum shore texture dimensions (`crates/render/src/board/land.rs`).
/// Bilinear sampling in `Shores::texel`/`Shores::dry` requires at least 2 texels per axis.
pub const MIN_SHORE_DIM: u32 = 2;
pub const MAX_SHORE_DIM: u32 = 8192;

/// Maximum surface/page texture side (device px) and total pixel budget (covers 8K UHD).
pub const MAX_SURFACE_DIM: u32 = 8192;
pub const MAX_SURFACE_PIXELS: u64 = 36_000_000;

/// View parameter bounds that prevent `f32` overflow/NaN in `View::matrix()` and shaders.
pub const MAX_WORLD_COORD: f32 = 1_000_000.0;
pub const MIN_ZOOM: f32 = 1e-3;
pub const MAX_ZOOM: f32 = 1e3;
pub const MAX_VIEWPORT_CSS: f32 = 16_384.0;
pub const MAX_SCREEN_COORD: f32 = 10_000_000.0;

/// Maximum JSON packet size (bytes) accepted across the FFI boundary.
pub const MAX_PACKET_JSON_BYTES: usize = 16 * 1024 * 1024;

/// Numbers per unit row in `pose_units` (`legatum_render::board::POSE`).
pub const POSE_STRIDE: usize = 13;
/// Maximum posed unit rows accepted per frame.
pub const MAX_POSE_UNITS: usize = MAX_MAP_TILES;

/// Pack upload bounds to guard WASM linear memory and GPU texture limits against hostile bundles.
pub const MAX_PACK_NAME_BYTES: usize = 128;
pub const MAX_PACK_FILES: usize = 256;
pub const MAX_PACK_BYTES: usize = 64 * 1024 * 1024;
/// Matches `crates/render/src/board/pack.rs::BONES` and `models.rs` pose texture layout (`3 * bones` x `poses`).
pub const MAX_PACK_BONES: u32 = 128;
pub const MAX_PACK_TEX_DIM: u32 = MAX_SURFACE_DIM;
pub const POSE_TEXELS_PER_BONE: u32 = 3;
pub const POSE_BYTES_PER_BONE: usize = 12 * 4;

/// Camera constants matching `crates/render/src/view.rs`.
const VIEW_LOWEST_LEAN: f32 = 20.0;
const VIEW_STRAIGHT_DOWN: f32 = 90.0;
const VIEW_LENS_DEG: f32 = 39.6;

/// What `draw_view` should do after validating viewport dimensions and clock time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawDecision {
    /// Zero-sized canvas: skip cleanly without error (preserves browser minimized-tab behavior).
    Skip,
    /// Valid non-zero device-pixel viewport.
    Draw([u32; 2]),
}

/// Clamp initial canvas dimensions for `open_map` to `[1, cap]` and [`MAX_SURFACE_PIXELS`].
pub fn clamp_initial_surface(width: u32, height: u32, device_max_dim: u32) -> (u32, u32) {
    let cap = device_max_dim.clamp(1, MAX_SURFACE_DIM);
    let mut w = width.clamp(1, cap);
    let mut h = height.clamp(1, cap);
    let pixels = u64::from(w) * u64::from(h);
    if pixels > MAX_SURFACE_PIXELS {
        let scale = (MAX_SURFACE_PIXELS as f64 / pixels as f64).sqrt();
        w = ((w as f64 * scale).floor() as u32).clamp(1, cap);
        h = ((h as f64 * scale).floor() as u32).clamp(1, cap);
        while u64::from(w) * u64::from(h) > MAX_SURFACE_PIXELS && (w > 1 || h > 1) {
            if w >= h {
                w -= 1;
            } else {
                h -= 1;
            }
        }
    }
    (w, h)
}

/// Validate `draw_view(w, h, seconds)` before touching the surface or GPU render targets.
pub fn validate_draw_frame(
    w: u32,
    h: u32,
    seconds: f32,
    device_max_dim: u32,
) -> Result<DrawDecision, &'static str> {
    if !seconds.is_finite() {
        return Err("Invalid frame time");
    }
    if w == 0 || h == 0 {
        return Ok(DrawDecision::Skip);
    }
    let cap = device_max_dim.clamp(1, MAX_SURFACE_DIM);
    if w > cap || h > cap || u64::from(w) * u64::from(h) > MAX_SURFACE_PIXELS {
        return Err("Invalid viewport size");
    }
    Ok(DrawDecision::Draw([w, h]))
}

/// Validate both forward and inverse view matrices (column-major) are completely finite.
pub fn validate_view_matrices(
    forward: &[f32; 16],
    inverse: &[f32; 16],
) -> Result<(), &'static str> {
    if !forward.iter().all(|v| v.is_finite()) || !inverse.iter().all(|v| v.is_finite()) {
        return Err("Invalid view");
    }
    Ok(())
}

/// Pure-Rust mirror of `legatum_render::View::matrix()` (column-major) so native tests and guards
/// detect singular or overflowing projections before mutating the board.
fn candidate_view_matrix(
    aim_x: f32,
    aim_y: f32,
    zoom: f32,
    lean: f32,
    turn: f32,
    width: f32,
    height: f32,
) -> Option<[f32; 16]> {
    let lean = lean.clamp(VIEW_LOWEST_LEAN, VIEW_STRAIGHT_DOWN);
    let turn = turn.rem_euclid(360.0);
    let (sin, cos) = if lean >= VIEW_STRAIGHT_DOWN {
        (1.0_f32, 0.0_f32)
    } else {
        lean.to_radians().sin_cos()
    };
    let (east, north) = turn.to_radians().sin_cos();
    let depth = width.max(height) / 2.0 / (VIEW_LENS_DEG / 2.0).to_radians().tan();
    let ahead = [east * cos, -north * cos, -sin];
    let away = depth / zoom;
    let at = [
        aim_x - ahead[0] * away,
        aim_y - ahead[1] * away,
        -ahead[2] * away,
    ];
    if !depth.is_finite() || depth <= 0.0 || !away.is_finite() || !at.iter().all(|v| v.is_finite())
    {
        return None;
    }
    let right = [north, east, 0.0];
    let up = [east * sin, -north * sin, cos];
    let near = away * 0.1;
    let far = away * 4.0 + 12_000.0;
    let deep = far / (far - near);
    let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let row = |axis: [f32; 3], by: f32| -> [f32; 4] {
        [
            axis[0] * by,
            axis[1] * by,
            axis[2] * by,
            -dot3(axis, at) * by,
        ]
    };
    let r0 = row(right, 2.0 * depth / width);
    let r1 = row(up, 2.0 * depth / height);
    let r3 = row(ahead, 1.0);
    let r2 = [
        r3[0] * deep,
        r3[1] * deep,
        r3[2] * deep,
        r3[3] * deep - near * deep,
    ];
    // Transpose rows into column-major order, matching `Mat4::from_cols(r0, r1, r2, r3).transpose()`.
    let cols = [
        r0[0], r1[0], r2[0], r3[0], r0[1], r1[1], r2[1], r3[1], r0[2], r1[2], r2[2], r3[2], r0[3],
        r1[3], r2[3], r3[3],
    ];
    cols.iter().all(|v| v.is_finite()).then_some(cols)
}

/// Invert a column-major 4x4 `f32` matrix via 2x2 minors, returning `None` if singular or non-finite.
fn invert_mat4(m: &[f32; 16]) -> Option<[f32; 16]> {
    let s0 = m[0] * m[5] - m[4] * m[1];
    let s1 = m[0] * m[6] - m[4] * m[2];
    let s2 = m[0] * m[7] - m[4] * m[3];
    let s3 = m[1] * m[6] - m[5] * m[2];
    let s4 = m[1] * m[7] - m[5] * m[3];
    let s5 = m[2] * m[7] - m[6] * m[3];

    let c5 = m[10] * m[15] - m[14] * m[11];
    let c4 = m[9] * m[15] - m[13] * m[11];
    let c3 = m[9] * m[14] - m[13] * m[10];
    let c2 = m[8] * m[15] - m[12] * m[11];
    let c1 = m[8] * m[14] - m[12] * m[10];
    let c0 = m[8] * m[13] - m[12] * m[9];

    let det = s0 * c5 - s1 * c4 + s2 * c3 + s3 * c2 - s4 * c1 + s5 * c0;
    if !det.is_finite() || det == 0.0 {
        return None;
    }
    let inv_det = 1.0 / det;
    if !inv_det.is_finite() {
        return None;
    }
    let inv = [
        (m[5] * c5 - m[6] * c4 + m[7] * c3) * inv_det,
        (-m[1] * c5 + m[2] * c4 - m[3] * c3) * inv_det,
        (m[13] * s5 - m[14] * s4 + m[15] * s3) * inv_det,
        (-m[9] * s5 + m[10] * s4 - m[11] * s3) * inv_det,
        (-m[4] * c5 + m[6] * c2 - m[7] * c1) * inv_det,
        (m[0] * c5 - m[2] * c2 + m[3] * c1) * inv_det,
        (-m[12] * s5 + m[14] * s2 - m[15] * s1) * inv_det,
        (m[8] * s5 - m[10] * s2 + m[11] * s1) * inv_det,
        (m[4] * c4 - m[5] * c2 + m[7] * c0) * inv_det,
        (-m[0] * c4 + m[1] * c2 - m[3] * c0) * inv_det,
        (m[12] * s4 - m[13] * s2 + m[15] * s0) * inv_det,
        (-m[8] * s4 + m[9] * s2 - m[11] * s0) * inv_det,
        (-m[4] * c3 + m[5] * c1 - m[6] * c0) * inv_det,
        (m[0] * c3 - m[1] * c1 + m[2] * c0) * inv_det,
        (-m[12] * s3 + m[13] * s1 - m[14] * s0) * inv_det,
        (m[8] * s3 - m[9] * s1 + m[10] * s0) * inv_det,
    ];
    inv.iter().all(|v| v.is_finite()).then_some(inv)
}

/// Validate `set_view` arguments so neither `View::matrix()` nor its inverse (`back` uniform)
/// can overflow or become singular (`NaN`/`inf`).
#[allow(clippy::too_many_arguments)]
pub fn validate_view_params(
    aim_x: f32,
    aim_y: f32,
    zoom: f32,
    lean: f32,
    turn: f32,
    width: f32,
    height: f32,
) -> Result<(), &'static str> {
    let all = [aim_x, aim_y, zoom, lean, turn, width, height];
    if !all.iter().all(|v| v.is_finite()) {
        return Err("Invalid view");
    }
    if aim_x.abs() > MAX_WORLD_COORD || aim_y.abs() > MAX_WORLD_COORD {
        return Err("Invalid view");
    }
    if !(MIN_ZOOM..=MAX_ZOOM).contains(&zoom) {
        return Err("Invalid view");
    }
    if !(1.0..=MAX_VIEWPORT_CSS).contains(&width) || !(1.0..=MAX_VIEWPORT_CSS).contains(&height) {
        return Err("Invalid view");
    }
    let forward = candidate_view_matrix(aim_x, aim_y, zoom, lean, turn, width, height)
        .ok_or("Invalid view")?;
    let inverse = invert_mat4(&forward).ok_or("Invalid view")?;
    validate_view_matrices(&forward, &inverse)
}

/// Validate `ground(x, y)` coordinates. Returns `None` for non-finite inputs so the caller returns `0.0`.
pub fn sanitize_world_point(x: f32, y: f32) -> Option<[f32; 2]> {
    (x.is_finite() && y.is_finite() && x.abs() <= MAX_WORLD_COORD && y.abs() <= MAX_WORLD_COORD)
        .then_some([x, y])
}

/// Sanitize a ground height returned to JS (`0.0` if non-finite).
pub fn sanitize_ground_output(z: f32) -> f32 {
    if z.is_finite() { z } else { 0.0 }
}

/// Sanitize a 2D point returned by `stand(x, y)` (always a finite 2-element `Vec<f32>`).
pub fn sanitize_stand_output(p: [f32; 2]) -> Vec<f32> {
    if p[0].is_finite() && p[1].is_finite() {
        p.to_vec()
    } else {
        vec![0.0, 0.0]
    }
}

/// Validate `pick(px, py)` screen coordinates.
pub fn sanitize_screen_point(px: f32, py: f32) -> Option<[f32; 2]> {
    (px.is_finite()
        && py.is_finite()
        && px.abs() <= MAX_SCREEN_COORD
        && py.abs() <= MAX_SCREEN_COORD)
        .then_some([px, py])
}

/// Sanitize a `pick` hit before returning `[x, y, tile]` to JS (empty if non-finite).
pub fn sanitize_pick_output(hit: Option<([f32; 2], u32)>) -> Vec<f32> {
    match hit {
        Some(([x, y], tile)) if x.is_finite() && y.is_finite() => vec![x, y, tile as f32],
        _ => Vec::new(),
    }
}

/// Validate `aim_for(x, y, z, px, py)` arguments.
pub fn sanitize_aim_for_input(
    x: f32,
    y: f32,
    z: f32,
    px: f32,
    py: f32,
) -> Option<([f32; 2], f32, [f32; 2])> {
    let to = sanitize_world_point(x, y)?;
    let screen = sanitize_screen_point(px, py)?;
    (z.is_finite() && z.abs() <= MAX_WORLD_COORD).then_some((to, z, screen))
}

/// Sanitize `aim_for` output (empty if non-finite).
pub fn sanitize_aim_output(aim: Option<[f32; 2]>) -> Vec<f32> {
    match aim {
        Some([x, y]) if x.is_finite() && y.is_finite() => vec![x, y],
        _ => Vec::new(),
    }
}

/// Validate `update_shores(size, place, texels)` using 64-bit arithmetic so `at + len` and `w * h * 4`
/// cannot overflow 32-bit `usize` on `wasm32`.
pub fn validate_shores(
    size: &[u32],
    place: &[u32],
    texels_len: usize,
) -> Result<([u32; 2], [u32; 4]), &'static str> {
    let (Ok(size), Ok(place)) = (<[u32; 2]>::try_from(size), <[u32; 4]>::try_from(place)) else {
        return Err("Invalid shore rectangle");
    };
    let [sw, sh] = size;
    let [x, y, w, h] = place;
    if sw < MIN_SHORE_DIM
        || sh < MIN_SHORE_DIM
        || sw > MAX_SHORE_DIM
        || sh > MAX_SHORE_DIM
        || w == 0
        || h == 0
    {
        return Err("Invalid shore rectangle");
    }
    let x_end = u64::from(x) + u64::from(w);
    let y_end = u64::from(y) + u64::from(h);
    if x_end > u64::from(sw) || y_end > u64::from(sh) {
        return Err("Invalid shore rectangle");
    }
    let expected_bytes = u64::from(w) * u64::from(h) * 4;
    if expected_bytes != texels_len as u64 {
        return Err("Invalid shore rectangle");
    }
    Ok((size, place))
}

/// Validate `install_page` canvas texels and world rectangle before GPU texture allocation/upload.
pub fn validate_page(
    texels: [u32; 2],
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    device_max_dim: u32,
) -> Result<(), &'static str> {
    let cap = device_max_dim.clamp(1, MAX_SURFACE_DIM);
    if texels[0] == 0
        || texels[1] == 0
        || texels[0] > cap
        || texels[1] > cap
        || u64::from(texels[0]) * u64::from(texels[1]) > MAX_SURFACE_PIXELS
    {
        return Err("Invalid page");
    }
    let all = [left, top, width, height];
    if !all.iter().all(|v| v.is_finite())
        || left.abs() > MAX_WORLD_COORD
        || top.abs() > MAX_WORLD_COORD
        || width <= 0.0
        || height <= 0.0
        || width > MAX_WORLD_COORD
        || height > MAX_WORLD_COORD
        || !(left + width).is_finite()
        || !(top + height).is_finite()
    {
        return Err("Invalid page");
    }
    Ok(())
}

/// Validate an open-ground canvas is strictly 1024x1024 before copying into the 1024x1024 GPU array layer.
pub fn validate_ground_size(width: u32, height: u32) -> Result<(), &'static str> {
    if width == GROUND_SIDE && height == GROUND_SIDE {
        Ok(())
    } else {
        Err("Invalid ground size")
    }
}

/// Validate a JSON packet string size before deserializing in WASM linear memory.
pub fn validate_packet_json(json: &str) -> Result<(), &'static str> {
    if json.len() > MAX_PACKET_JSON_BYTES {
        return Err("Packet too large");
    }
    Ok(())
}

/// Validate per-tile byte arrays (`update_roads`, `update_borders`).
pub fn validate_tile_bytes(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() > MAX_MAP_TILES {
        return Err("Tile buffer too large");
    }
    Ok(())
}

/// Validate pack metadata before extracting files and uploading textures.
pub fn validate_pack_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty()
        || name.len() > MAX_PACK_NAME_BYTES
        || name.contains('\0')
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
    {
        return Err("Invalid pack name");
    }
    Ok(())
}

/// Validate one pack file entry count and cumulative byte budget.
pub fn check_pack_budget(
    file_count: usize,
    total_bytes: usize,
    next_bytes: usize,
) -> Result<usize, &'static str> {
    if file_count >= MAX_PACK_FILES {
        return Err("Pack has too many files");
    }
    let updated = total_bytes
        .checked_add(next_bytes)
        .ok_or("Pack size overflow")?;
    if updated > MAX_PACK_BYTES {
        return Err("Pack exceeds byte limit");
    }
    Ok(updated)
}

/// Validate a pack's `ImageBitmap` dimensions against device texture limits and pixel budget.
pub fn validate_pack_picture_size(
    width: u32,
    height: u32,
    device_max_dim: u32,
) -> Result<(), &'static str> {
    let cap = device_max_dim.clamp(1, MAX_PACK_TEX_DIM);
    if width == 0
        || height == 0
        || width > cap
        || height > cap
        || u64::from(width) * u64::from(height) > MAX_SURFACE_PIXELS
    {
        return Err("Invalid pack picture size");
    }
    Ok(())
}

/// Validate every GPU texture dimension derived from a pack's `manifest.json` (and optional `poses.f32`)
/// before uploading to WebGPU (`crates/render/src/board/models.rs`):
/// - `paint.webp` sheet: `[w, h]` within `1..=cap` and `MAX_SURFACE_PIXELS`
/// - `poses.f32` pose texture: `[bones * 3, poses]` (or `[3, 1]` when still) within `1..=cap` and
///   `MAX_SURFACE_PIXELS`, matching `poses.f32` byte length.
pub fn validate_pack_manifest(
    manifest_bytes: &[u8],
    poses_bytes_len: Option<usize>,
    device_max_dim: u32,
) -> Result<(), &'static str> {
    let cap = device_max_dim.clamp(1, MAX_PACK_TEX_DIM);
    let manifest: serde_json::Value =
        serde_json::from_slice(manifest_bytes).map_err(|_| "Invalid pack manifest")?;
    let size_arr = manifest
        .get("paint")
        .and_then(|p| p.get("size"))
        .and_then(|s| s.as_array())
        .filter(|arr| arr.len() == 2)
        .ok_or("Invalid pack paint size")?;
    let pw = size_arr[0]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("Invalid pack paint size")?;
    let ph = size_arr[1]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("Invalid pack paint size")?;
    validate_pack_picture_size(pw, ph, cap)?;

    let bones = match manifest.get("bones") {
        None => 0u32,
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("Invalid pack bones")?,
    };
    if bones == 0 {
        // Still packs allocate a 3x1 pose texture; ensure device cap allows it.
        if u64::from(POSE_TEXELS_PER_BONE) > u64::from(cap) {
            return Err("Pack pose texture exceeds device limit");
        }
        return Ok(());
    }
    if bones > MAX_PACK_BONES {
        return Err("Pack bones exceed limit");
    }
    let poses = manifest
        .get("poses")
        .and_then(|v| v.as_u64())
        .ok_or("Invalid pack poses")?;
    let across = u64::from(bones) * u64::from(POSE_TEXELS_PER_BONE);
    if poses == 0
        || across > u64::from(cap)
        || poses > u64::from(cap)
        || across.saturating_mul(poses) > MAX_SURFACE_PIXELS
    {
        return Err("Pack pose texture exceeds device limit");
    }
    let len = poses_bytes_len.ok_or("Pack missing poses.f32")?;
    let expected = poses
        .checked_mul(u64::from(bones))
        .and_then(|n| n.checked_mul(POSE_BYTES_PER_BONE as u64))
        .ok_or("Pack pose size overflow")?;
    if expected != len as u64 {
        return Err("Pack poses.f32 size mismatch");
    }
    Ok(())
}

/// Filter `pose_units` rows so extreme floats (`heading = f32::MAX`, huge positions) cannot produce
/// `NaN` rotations or `inf` matrices downstream, and cap row count to [`MAX_POSE_UNITS`].
pub fn sanitize_pose_rows(rows: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(rows.len().min(MAX_POSE_UNITS * POSE_STRIDE));
    for chunk in rows
        .as_chunks::<POSE_STRIDE>()
        .0
        .iter()
        .take(MAX_POSE_UNITS)
    {
        if !chunk.iter().all(|v| v.is_finite()) {
            continue;
        }
        let &[
            _unit,
            _home,
            x,
            y,
            heading,
            _turned,
            _clip,
            _done,
            _total,
            rolled,
            _fade,
            gear_x,
            gear_y,
        ] = chunk;
        if [x, y, heading, rolled, gear_x, gear_y]
            .iter()
            .any(|v| v.abs() > MAX_WORLD_COORD)
        {
            continue;
        }
        out.extend_from_slice(chunk);
    }
    out
}

/// In-flight GPU frame counter with saturating completion so a spurious callback can never underflow to `u32::MAX`.
#[derive(Clone, Default)]
pub struct PendingFrames(Arc<AtomicU32>);

impl PendingFrames {
    pub fn new() -> Self {
        Self(Arc::new(AtomicU32::new(0)))
    }

    pub fn has_pending(&self) -> bool {
        self.0.load(Ordering::Relaxed) != 0
    }

    pub fn busy(&self) -> bool {
        self.0.load(Ordering::Relaxed) >= 2
    }

    pub fn count(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn begin(&self) {
        let _ = self
            .0
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_add(1))
            });
    }

    pub fn complete(&self) {
        let _ = self
            .0
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_sub(1))
            });
    }
}
