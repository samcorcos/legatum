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

/// Maximum shore texture dimension (`crates/render/src/board/land.rs`).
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

/// Pack upload bounds to guard WASM linear memory against hostile/corrupt bundles.
pub const MAX_PACK_NAME_BYTES: usize = 128;
pub const MAX_PACK_FILES: usize = 256;
pub const MAX_PACK_BYTES: usize = 64 * 1024 * 1024;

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

/// Validate `set_view` arguments so `View::matrix()` cannot overflow to `inf` or `NaN`.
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
    Ok(())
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
    if sw == 0 || sh == 0 || sw > MAX_SHORE_DIM || sh > MAX_SHORE_DIM || w == 0 || h == 0 {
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
