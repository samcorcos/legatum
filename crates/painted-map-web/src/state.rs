//! Pure-Rust FFI validation, sanitization, and state management shared between the `wasm32`
//! [`crate::RustMap`] wrapper and native deterministic stress tests.

use std::collections::HashSet;
use std::sync::Arc;

use legatum_client::air::{AirPick, air_order_line, air_overlay};
use legatum_client::campaigns::campaign_arrows;
use legatum_client::intent::{TapMode, TapOrder};
use legatum_client::map_tap::{MapTap, map_tap};
use legatum_client::marks::{Picked, Pointer, TargetTag, own_unit, turn_marks_with};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Hex, Order, UnitId};
use legatum_render::overlay::{
    AirMarks, AirRingMark, AirTarget, CampaignArrow, HoverMark, ImproveMarks, Pickers, PlaceMarks,
    PriceMark, SettleMark, YieldTile,
};
use legatum_render::pieces::ink::Face;
use legatum_render::pieces::{Focus, Seats, SpriteQuad};
use legatum_render::terrain::TerrainArt;
use legatum_render::{Camera, Marks, Mesh, Overlay};
use serde::Deserialize;

/// Maximum map side accepted across the FFI boundary (matches `legatum_core::validation`).
pub const MAX_MAP_DIM: i32 = 128;
/// Maximum tile count (`128 * 128`).
pub const MAX_MAP_TILES: usize = (MAX_MAP_DIM as usize) * (MAX_MAP_DIM as usize);
/// Maximum player records in a view (`PlayerId` is `u8`, so at most 256 distinct seats).
pub const MAX_PLAYERS: usize = 256;

/// Valid device-pixel-ratio range accepted from the browser.
pub const MIN_DPR: f64 = 0.125;
pub const MAX_DPR: f64 = 8.0;

/// Maximum single surface dimension (device px) and total pixel budget (covers 8K UHD).
pub const MAX_SURFACE_DIM: u32 = 8192;
pub const MAX_SURFACE_PIXELS: u64 = 36_000_000;
/// Maximum pixel area for a single rasterized campaign-arrow overlay pixmap (64 MiB RGBA).
pub const MAX_CAMPAIGN_ARROW_PIXELS: u64 = 16_000_000;
/// Maximum aggregate pixel area across all campaign-arrow overlay pixmaps in a single frame
/// (~96 MiB RGBA, so even 2x live across a zoom transition stays <= 192 MiB).
pub const MAX_FRAME_CAMPAIGN_ARROW_PIXELS: u64 = 24_000_000;

/// Banner/tag text layout bounds mirroring `crates/render/src/pieces/{layout,banners,units}.rs`.
const MAX_BANNER_FONT_PX: f64 = 16.0;
/// Worst-case fixed CSS width of a zoomed-in banner plate (caps, population, faction glyph,
/// tier-IX walls + 5 upgrade pips, capital star) plus `paint_alarm` siege-ring margin and buffer.
const BANNER_CHROME_RESERVE_CSS: f64 = 280.0;
/// Conservative per-character CSS width fallback when no display font face is loaded.
const FALLBACK_BANNER_CHAR_CSS: f64 = 20.0;
/// Fixed CSS width reserve for target tags (icon marks, pill padding, and `Pen` margins).
const TAG_CHROME_RESERVE_CSS: f64 = 64.0;
const TAG_FONT_PX: f64 = 12.0;
const FALLBACK_TAG_CHAR_CSS: f64 = 16.0;

/// Safe device-px-per-world-px camera zoom bounds. Caps selection/overlay `Pen` pixmap sizes.
pub const MIN_ZOOM: f32 = 0.005;
pub const MAX_ZOOM: f32 = 24.0;
/// Safe world-space camera pan bound (>100x the largest 128x128 map).
pub const MAX_WORLD_COORD: f32 = 1_000_000.0;

/// Maximum JSON byte sizes accepted across the FFI boundary.
/// 128 MiB accommodates worst-case 128x128 300-city late-game observer payloads (~37 MiB)
/// with generous headroom while bounding memory against multi-GB DoS.
pub const MAX_VIEW_JSON_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_SMALL_JSON_BYTES: usize = 4 * 1024 * 1024;

/// Maximum axial coordinate magnitude (`|q|`, `|r|`) accepted across FFI (even before a view is loaded).
/// Covers every tile on a 128x128 map (`q in -64..=127`, `r in 0..=127`) plus generous pointer-margin slack.
pub const MAX_HEX_COORD: i32 = MAX_MAP_DIM * 2;
/// Maximum character length for target tags and wing icons (prevents multi-thousand-px tag pixmaps).
pub const MAX_TAG_CHARS: usize = 64;
/// Maximum character length for city/unit display names.
pub const MAX_LABEL_CHARS: usize = 128;
/// Maximum target tags, path hexes, pending lines, route steps, campaign arrows, and aggregate
/// dashed-line hex distance drawn in a single overlay rebuild.
pub const MAX_TARGET_TAGS: usize = 256;
pub const MAX_TOTAL_PATH_HEXES: usize = 4_096;
pub const MAX_PENDING_LINES: usize = 512;
pub const MAX_OVERLAY_DASH_HEXES: usize = 2_048;
pub const MAX_ROUTE_STEPS: usize = 256;
pub const MAX_CAMPAIGN_ARROWS: usize = 64;

/// Maximum UI avoid-rectangles (page panels over the map) and coordinate magnitude.
pub const MAX_AVOID_RECTS: usize = 256;
pub const MAX_AVOID_COORD: f64 = 1_000_000.0;

/// The lens and overlays on the map (`RustMap::lens`).
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Lens {
    /// The Settle lens's sites, as the page scores them for its lens bar (`useMapLens` `lensTiles`): empty unless
    /// Settle is on.
    pub settle: Vec<SettleMark>,
    pub coverage: Vec<(Hex, u16)>,
    /// The Yields overlay is on.
    pub yields: bool,
}

/// What the player has in hand (`RustMap::turn`), in the web store's words.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Turn {
    /// This seat's orders for the turn.
    pub orders: Vec<Order>,
    pub selected: Option<Picked>,
    /// A tap waiting for its second tap.
    pub tap: Option<TapOrder>,
    /// The tile under the mouse.
    pub hover: Option<Hex>,
    pub mode: TapMode,
    /// A touch screen.
    pub touch: bool,
    /// Where a route dragged from the unit ends.
    pub drag: Option<Hex>,
    /// Shift is held: the route goes on from the end of the queued route of stops.
    pub stops: bool,
    /// Ping is armed.
    pub ping: bool,
    /// The aircraft picker open on the selected base.
    pub air: AirAim,
    /// The tile pickers, as the page works them out (`app/src/map/tilePickers.ts`).
    pub improve: Option<ImproveMarks>,
    pub place: Option<PlaceMarks>,
    pub buys: Vec<PriceMark>,
    /// The indices of the orders that will fail: no line, and their units' badges say so.
    pub errors: Vec<usize>,
    /// The phone's target tags, which the page works out from the forecasts (`map/targetTags.ts`).
    pub tags: Vec<TargetTag>,
    /// Each own city's air-wing answer this turn, as its badge's icon (`wingMarksFor`, which knows the held planes).
    pub wings: Vec<(CityId, String)>,
}

/// The web store's `air`: the aircraft whose picker is open, what it picks, and the target pointed at.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct AirAim {
    pub plane: Option<UnitId>,
    pub what: Option<AirPick>,
    pub hover: Option<Hex>,
}

/// A tap (`RustMap::tap`): what is in hand, the seat, the tile, and whether to order at once (a right-click).
#[derive(Deserialize)]
pub struct Tap {
    #[serde(flatten)]
    pub turn: Turn,
    pub seat: u8,
    pub hex: Hex,
    #[serde(default)]
    pub now: bool,
}

/// Focus and air-wing state derived by [`MapSession::rebuild_marks`] for the piece renderer.
#[derive(Clone, Debug, PartialEq)]
pub struct PieceUpdate {
    pub focus: Focus,
    pub air: Option<UnitId>,
    pub wings: Vec<(CityId, String)>,
}

/// Result of [`MapSession::show_view`]: the validated view and whether map dimensions or viewer seat changed.
pub struct ViewUpdate {
    pub view: Arc<PlayerView>,
    pub reset_land: bool,
}

pub fn rgba(ink: legatum_render::pieces::ink::Ink) -> [u8; 4] {
    let [r, g, b] = ink.rgb;
    let a = if ink.a.is_finite() {
        (ink.a.clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        0
    };
    [r, g, b, a]
}

/// Validate a browser device pixel ratio before constructing painters, caches, or overlays.
pub fn validate_dpr(dpr: f64) -> Result<f64, String> {
    if !dpr.is_finite() || !(MIN_DPR..=MAX_DPR).contains(&dpr) {
        return Err(format!(
            "invalid device pixel ratio {dpr}: expected finite value in {MIN_DPR}..={MAX_DPR}"
        ));
    }
    Ok(dpr)
}

/// Validate requested surface dimensions (device px) against `[1, cap]` per side and
/// [`MAX_SURFACE_PIXELS`], using 64-bit arithmetic so `w * h` can never overflow.
/// Rejects zero or oversized surfaces explicitly instead of clamping width/height independently
/// (which would distort CSS-to-canvas picking while the page keeps its original DPR).
pub fn validate_surface_size(
    width: u32,
    height: u32,
    device_max_dim: u32,
) -> Result<(u32, u32), String> {
    let cap = device_max_dim.clamp(1, MAX_SURFACE_DIM);
    if width == 0 || height == 0 {
        return Err(format!(
            "invalid surface size {width}x{height}: dimensions must be non-zero"
        ));
    }
    if width > cap || height > cap {
        return Err(format!(
            "surface size {width}x{height} exceeds max texture dimension {cap}"
        ));
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_SURFACE_PIXELS {
        return Err(format!(
            "surface size {width}x{height} ({pixels} px) exceeds {MAX_SURFACE_PIXELS}-pixel budget"
        ));
    }
    Ok((width, height))
}

/// Whether `hex`'s axial coordinates lie within [`-MAX_HEX_COORD..=MAX_HEX_COORD`].
pub fn is_bounded_hex(hex: Hex) -> bool {
    (-MAX_HEX_COORD..=MAX_HEX_COORD).contains(&hex.q)
        && (-MAX_HEX_COORD..=MAX_HEX_COORD).contains(&hex.r)
}

fn check_hex(hex: Hex, what: &str) -> Result<(), String> {
    if !is_bounded_hex(hex) {
        return Err(format!(
            "{what} hex ({}, {}) exceeds +/-{MAX_HEX_COORD} coordinate bound",
            hex.q, hex.r
        ));
    }
    Ok(())
}

fn check_text(text: &str, max_chars: usize, what: &str) -> Result<(), String> {
    if text.len() > max_chars * 4 || text.chars().count() > max_chars {
        return Err(format!("{what} exceeds {max_chars}-char limit"));
    }
    Ok(())
}

/// Validate and clamp a camera passed to `draw(x, y, zoom)`.
pub fn validate_camera(x: f32, y: f32, zoom: f32) -> Result<Camera, String> {
    if !x.is_finite() || !y.is_finite() || !zoom.is_finite() || zoom <= 0.0 {
        return Err("invalid camera: center and positive zoom must be finite".into());
    }
    Ok(Camera {
        center: [
            x.clamp(-MAX_WORLD_COORD, MAX_WORLD_COORD),
            y.clamp(-MAX_WORLD_COORD, MAX_WORLD_COORD),
        ],
        zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
    })
}

/// Parse and validate a `PlayerView` JSON payload before passing it to `legatum-render`.
pub fn parse_view(json: &str) -> Result<Arc<PlayerView>, String> {
    if json.len() > MAX_VIEW_JSON_BYTES {
        return Err(format!(
            "view JSON exceeds {MAX_VIEW_JSON_BYTES}-byte limit"
        ));
    }
    let view: PlayerView = serde_json::from_str(json).map_err(|e| e.to_string())?;
    validate_view(&view)?;
    Ok(Arc::new(view))
}

/// Check invariants that `legatum-render` (`TerrainPainter`, `scene::build_with`, `border_colors`) relies on.
pub fn validate_view(view: &PlayerView) -> Result<(), String> {
    if !(1..=MAX_MAP_DIM).contains(&view.width) || !(1..=MAX_MAP_DIM).contains(&view.height) {
        return Err(format!(
            "invalid map dimensions {}x{}: expected 1..={MAX_MAP_DIM}",
            view.width, view.height
        ));
    }
    let expected = (view.width as usize) * (view.height as usize);
    if view.tiles.len() != expected {
        return Err(format!(
            "tile count mismatch: {} tiles for {}x{} map (expected {expected})",
            view.tiles.len(),
            view.width,
            view.height
        ));
    }
    if view.tiles.iter().any(|t| t.explored && t.terrain.is_none()) {
        return Err("invalid tile: explored tile is missing terrain".into());
    }
    if view.players.len() > MAX_PLAYERS {
        return Err(format!(
            "too many players: {} exceeds maximum {MAX_PLAYERS}",
            view.players.len()
        ));
    }
    let mut seen_players = HashSet::with_capacity(view.players.len());
    for p in &view.players {
        if !seen_players.insert(p.id.0) {
            return Err(format!("duplicate player id {}", p.id.0));
        }
    }
    if view.units.len() > MAX_MAP_TILES {
        return Err(format!(
            "too many units: {} exceeds {MAX_MAP_TILES}",
            view.units.len()
        ));
    }
    if view.cities.len() > MAX_MAP_TILES {
        return Err(format!(
            "too many cities: {} exceeds {MAX_MAP_TILES}",
            view.cities.len()
        ));
    }
    if view.barbarian_camps.len() > MAX_MAP_TILES {
        return Err(format!(
            "too many barbarian camps: {} exceeds {MAX_MAP_TILES}",
            view.barbarian_camps.len()
        ));
    }
    if view.aircraft.len() > MAX_MAP_TILES {
        return Err(format!(
            "too many aircraft: {} exceeds {MAX_MAP_TILES}",
            view.aircraft.len()
        ));
    }
    for u in view.units.iter() {
        if view.index(u.pos).is_none() {
            return Err("unit position is outside map bounds".into());
        }
        if let Some(goto) = u.goto
            && view.index(goto).is_none()
        {
            return Err("unit goto target is outside map bounds".into());
        }
        if u.path.len() > MAX_MAP_TILES {
            return Err("unit path exceeds map tile limit".into());
        }
        for &h in &u.path {
            if view.index(h).is_none() {
                return Err("unit path step is outside map bounds".into());
            }
        }
        if let Some(name) = &u.name {
            check_text(name, MAX_LABEL_CHARS, "unit name")?;
        }
    }
    for c in view.cities.iter() {
        if view.index(c.pos).is_none() {
            return Err("city position is outside map bounds".into());
        }
        check_text(&c.name, MAX_LABEL_CHARS, "city name")?;
    }
    for c in view.barbarian_camps.iter() {
        if view.index(c.pos).is_none() {
            return Err("barbarian camp position is outside map bounds".into());
        }
    }
    Ok(())
}

/// Parse and validate a `Lens` JSON payload.
pub fn parse_lens(json: &str) -> Result<Lens, String> {
    if json.len() > MAX_SMALL_JSON_BYTES {
        return Err(format!(
            "lens JSON exceeds {MAX_SMALL_JSON_BYTES}-byte limit"
        ));
    }
    let lens: Lens = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if lens.settle.len() > MAX_MAP_TILES {
        return Err(format!(
            "too many settle marks: {} exceeds {MAX_MAP_TILES}",
            lens.settle.len()
        ));
    }
    for s in &lens.settle {
        check_hex(s.hex, "settle mark")?;
    }
    if lens.coverage.len() > MAX_MAP_TILES {
        return Err("too many air coverage marks".into());
    }
    for &(hex, _) in &lens.coverage {
        check_hex(hex, "air coverage mark")?;
    }
    Ok(lens)
}

/// Parse and validate a `Turn` JSON payload.
pub fn parse_turn(json: &str) -> Result<Turn, String> {
    if json.len() > MAX_SMALL_JSON_BYTES {
        return Err(format!(
            "turn JSON exceeds {MAX_SMALL_JSON_BYTES}-byte limit"
        ));
    }
    let turn: Turn = serde_json::from_str(json).map_err(|e| e.to_string())?;
    validate_turn(&turn)?;
    Ok(turn)
}

pub fn validate_turn(turn: &Turn) -> Result<(), String> {
    if let Some(h) = turn.hover {
        check_hex(h, "hover")?;
    }
    if let Some(h) = turn.drag {
        check_hex(h, "drag")?;
    }
    if let Some(tap) = turn.tap {
        check_hex(tap.target, "tap target")?;
    }
    if let Some(h) = turn.air.hover {
        check_hex(h, "air hover")?;
    }
    if turn.orders.len() > MAX_MAP_TILES {
        return Err("too many orders in turn payload".into());
    }
    let mut total_path_hexes = 0usize;
    for order in &turn.orders {
        match order {
            Order::MoveUnit { to, .. } => check_hex(*to, "order target")?,
            Order::MoveUnitPath { to, path, .. } => {
                check_hex(*to, "order target")?;
                if path.len() > MAX_MAP_TILES {
                    return Err("order path exceeds map tile limit".into());
                }
                total_path_hexes = total_path_hexes.saturating_add(path.len());
                if total_path_hexes > MAX_TOTAL_PATH_HEXES {
                    return Err("aggregate order path length exceeds limit".into());
                }
                for &h in path {
                    check_hex(h, "order path step")?;
                }
            }
            Order::SetAutomation { path, .. } => {
                if path.len() > MAX_MAP_TILES {
                    return Err("order path exceeds map tile limit".into());
                }
                total_path_hexes = total_path_hexes.saturating_add(path.len());
                if total_path_hexes > MAX_TOTAL_PATH_HEXES {
                    return Err("aggregate order path length exceeds limit".into());
                }
                for &h in path {
                    check_hex(h, "automation path step")?;
                }
            }
            Order::SetAutoFire {
                target: Some(h), ..
            } => check_hex(*h, "auto-fire target")?,
            Order::BuyTile { tile, .. } => check_hex(*tile, "buy-tile target")?,
            Order::RangedAttack { target, .. } => check_hex(*target, "ranged target")?,
            Order::AirStrike { target, .. } => check_hex(*target, "air-strike target")?,
            Order::AirRecon { target, .. } => check_hex(*target, "air-recon target")?,
            Order::RenameUnit { name, .. } => check_text(name, MAX_LABEL_CHARS, "unit rename")?,
            _ => {}
        }
    }
    if turn.errors.len() > MAX_MAP_TILES {
        return Err("too many error indices in turn payload".into());
    }
    if turn.buys.len() > MAX_MAP_TILES {
        return Err("too many queued buys in turn payload".into());
    }
    for b in &turn.buys {
        check_hex(b.tile, "queued buy tile")?;
    }
    if turn.tags.len() > MAX_TARGET_TAGS {
        return Err("too many target tags in turn payload".into());
    }
    for tag in &turn.tags {
        check_hex(tag.hex, "target tag")?;
        check_text(&tag.text, MAX_TAG_CHARS, "target tag text")?;
    }
    if turn.wings.len() > MAX_MAP_TILES {
        return Err("too many wing marks in turn payload".into());
    }
    for (_, icon) in &turn.wings {
        check_text(icon, MAX_TAG_CHARS, "wing icon")?;
    }
    if let Some(improve) = &turn.improve {
        if improve.candidates.len() > MAX_MAP_TILES
            || improve.building.len() > MAX_MAP_TILES
            || improve.sites.len() > MAX_MAP_TILES
        {
            return Err("too many improve picker tiles in turn payload".into());
        }
        for &h in improve
            .candidates
            .iter()
            .chain(&improve.building)
            .chain(&improve.sites)
        {
            check_hex(h, "improve picker tile")?;
        }
        if let Some(h) = improve.hover {
            check_hex(h, "improve hover")?;
        }
        if let Some(h) = improve.pick {
            check_hex(h, "improve pick")?;
        }
    }
    if let Some(place) = &turn.place {
        if place.candidates.len() > MAX_MAP_TILES {
            return Err("too many place candidates in turn payload".into());
        }
        for &h in &place.candidates {
            check_hex(h, "place candidate")?;
        }
        if let Some(h) = place.hover {
            check_hex(h, "place hover")?;
        }
        if let Some(prices) = &place.prices {
            if prices.len() > MAX_MAP_TILES {
                return Err("too many place price marks in turn payload".into());
            }
            for p in prices {
                check_hex(p.tile, "place price tile")?;
            }
        }
        if let Some(mark) = place.mark {
            check_hex(mark.tile, "place confirm tile")?;
        }
    }
    Ok(())
}

/// Parse and validate UI panel avoid-rectangles (`{x, y, w, h}[]`, CSS px).
pub fn parse_avoid(rects: &str) -> Result<Vec<(f64, f64, f64, f64)>, String> {
    #[derive(Deserialize)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    if rects.len() > MAX_SMALL_JSON_BYTES {
        return Err(format!(
            "avoid JSON exceeds {MAX_SMALL_JSON_BYTES}-byte limit"
        ));
    }
    let rects: Vec<Rect> = serde_json::from_str(rects).map_err(|e| e.to_string())?;
    if rects.len() > MAX_AVOID_RECTS {
        return Err(format!(
            "too many avoid rects: {} exceeds {MAX_AVOID_RECTS}",
            rects.len()
        ));
    }
    let mut out = Vec::with_capacity(rects.len());
    for r in rects {
        if !r.x.is_finite()
            || !r.y.is_finite()
            || !r.w.is_finite()
            || !r.h.is_finite()
            || r.x.abs() > MAX_AVOID_COORD
            || r.y.abs() > MAX_AVOID_COORD
            || !(0.0..=MAX_AVOID_COORD).contains(&r.w)
            || !(0.0..=MAX_AVOID_COORD).contains(&r.h)
        {
            return Err(
                "invalid avoid rect: coordinates must be finite and dimensions non-negative".into(),
            );
        }
        out.push((r.x, r.y, r.w, r.h));
    }
    Ok(out)
}

/// Serialize banner cover rects to JSON, dropping any degenerate non-finite entries.
pub fn format_banners(covers: &[(f64, f64, f64, f64)]) -> String {
    let rects: Vec<serde_json::Value> = covers
        .iter()
        .filter(|&&(x, y, w, h)| {
            x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() && w >= 0.0 && h >= 0.0
        })
        .map(|&(x, y, w, h)| serde_json::json!({ "x": x, "y": y, "w": w, "h": h }))
        .collect();
    serde_json::Value::Array(rects).to_string()
}

/// Whether a rasterized sprite pixmap is non-empty and fits within both the GPU's
/// `max_texture_dimension_2d` (capped at [`MAX_SURFACE_DIM`]) and [`MAX_SURFACE_PIXELS`].
pub fn sprite_fits_gpu(quad: &SpriteQuad, device_max_dim: u32) -> bool {
    let cap = device_max_dim.clamp(1, MAX_SURFACE_DIM);
    let w = quad.pixels.width();
    let h = quad.pixels.height();
    w > 0 && h > 0 && w <= cap && h <= cap && u64::from(w) * u64::from(h) <= MAX_SURFACE_PIXELS
}

/// Final upload guard: filter out any sprite whose pixmap would violate GPU texture dimension
/// limits or the pixel budget before calling `MapRenderer::set_*`.
pub fn filter_upload_sprites(quads: Vec<SpriteQuad>, device_max_dim: u32) -> Vec<SpriteQuad> {
    quads
        .into_iter()
        .filter(|q| sprite_fits_gpu(q, device_max_dim))
        .collect()
}

fn small_caps_char_advance(face: &Face, ch: char, fs: f64) -> f64 {
    let up: String = ch.to_uppercase().collect();
    let lower = up != ch.to_string();
    let size = if lower { fs * 0.78 } else { fs };
    face.width(&up, size)
}

/// Bound a city or unit display label so its zoomed-in banner plate and siege alarm ring
/// (`fs <= 16.0` CSS px) stay within `device_max_dim` at `dpr`. Normal city names (~25 chars)
/// are left completely untouched across all supported DPRs (`<= 8.0`) on standard GPU limits.
pub fn bound_banner_label(
    name: &str,
    display_face: Option<&Face>,
    dpr: f64,
    device_max_dim: u32,
) -> String {
    if name.is_empty() {
        return String::new();
    }
    let cap = f64::from(device_max_dim.clamp(1, MAX_SURFACE_DIM));
    let max_name_css = (cap / dpr - BANNER_CHROME_RESERVE_CSS).max(0.0);
    let track = if display_face.is_some() {
        MAX_BANNER_FONT_PX * 0.06
    } else {
        0.0
    };
    let char_adv = |ch: char| match display_face {
        Some(face) => small_caps_char_advance(face, ch, MAX_BANNER_FONT_PX),
        None => FALLBACK_BANNER_CHAR_CSS,
    };

    let mut total = 0.0;
    for (count, ch) in name.chars().enumerate() {
        if count > 0 {
            total += track;
        }
        total += char_adv(ch);
    }
    if total <= max_name_css {
        return name.to_string();
    }

    let ellipsis_adv = char_adv('…');
    if ellipsis_adv > max_name_css {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0.0;
    for ch in name.chars() {
        let adv = char_adv(ch);
        let sep = if out.is_empty() { 0.0 } else { track };
        let with_ellipsis = used + sep + adv + track + ellipsis_adv;
        if with_ellipsis > max_name_css {
            break;
        }
        used += sep + adv;
        out.push(ch);
    }
    if out.is_empty() {
        return String::new();
    }
    out.push('…');
    out
}

/// Bound a target-tag string so `paint_tag` stays within `device_max_dim` at `dpr`.
pub fn bound_tag_label(
    text: &str,
    sans_face: Option<&Face>,
    dpr: f64,
    device_max_dim: u32,
) -> String {
    if text.is_empty() {
        return String::new();
    }
    let cap = f64::from(device_max_dim.clamp(1, MAX_SURFACE_DIM));
    let max_tag_css = (cap / dpr - TAG_CHROME_RESERVE_CSS).max(0.0);
    let measure = |s: &str| match sans_face {
        Some(face) => face.width(s, TAG_FONT_PX),
        None => s.chars().count() as f64 * FALLBACK_TAG_CHAR_CSS,
    };
    if measure(text) <= max_tag_css {
        return text.to_string();
    }
    if measure("…") > max_tag_css {
        return String::new();
    }
    let ends: Vec<usize> = text.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
    let mut lo = 0usize;
    let mut hi = ends.len();
    let mut best = 0usize;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let mut candidate = String::with_capacity(ends[mid] + 3);
        candidate.push_str(&text[..ends[mid]]);
        candidate.push('…');
        if measure(&candidate) <= max_tag_css {
            best = ends[mid];
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if best == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(best + 3);
    out.push_str(&text[..best]);
    out.push('…');
    out
}

/// Conservatively compute the `(width, height)` device-pixel pixmap dimensions that
/// `legatum_render::Overlay` will allocate for `arrow` at `(zoom, dpr)` (mirroring
/// `crates/render/src/overlay.rs:1331-1396` plus a 2-pixel rounding margin).
///
/// Returns `None` when the renderer skips rasterizing the arrow altogether (empty army or army
/// already within 1.6 tiles of the target city).
pub fn campaign_arrow_pixmap_size(
    arrow: &CampaignArrow,
    face: Option<&Face>,
    zoom: f32,
    dpr: f64,
) -> Option<(u64, u64)> {
    if arrow.from.is_empty() || !zoom.is_finite() || zoom <= 0.0 || !dpr.is_finite() || dpr <= 0.0 {
        return None;
    }
    let css = f64::from(zoom) / dpr;
    let n = arrow.from.len() as f32;
    let army = arrow
        .from
        .iter()
        .map(|h| legatum_render::geom::hex_center(*h))
        .fold([0.0f32; 2], |t, p| [t[0] + p[0] / n, t[1] + p[1] / n]);
    let city = legatum_render::geom::hex_center(arrow.to);
    let hex_px = f64::from(legatum_render::geom::HEX_SIZE) * css;
    let (dx, dy) = (
        f64::from(city[0] - army[0]) * css,
        f64::from(city[1] - army[1]) * css,
    );
    let len = dx.hypot(dy);
    if !len.is_finite() || len < hex_px * 1.6 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    let a = (ux * hex_px * 0.45, uy * hex_px * 0.45);
    let b = (dx - ux * hex_px * 0.7, dy - uy * hex_px * 0.7);
    let bend = (len * 0.06).min(hex_px * 0.6);
    let ctl = ((a.0 + b.0) / 2.0 - uy * bend, (a.1 + b.1) / 2.0 + ux * bend);
    let far = hex_px < legatum_render::pieces::layout::FAR_HEX_PX;
    let band = (hex_px * 0.34).min(28.0).max(if far { 5.0 } else { 10.0 });
    let head = band * 1.7;
    let (tx, ty) = (b.0 - ctl.0, b.1 - ctl.1);
    let tl = tx.hypot(ty).max(1e-6);
    let (hx, hy) = (tx / tl, ty / tl);
    let neck = (b.0 - hx * head * 0.8, b.1 - hy * head * 0.8);
    let m = (
        0.25 * a.0 + 0.5 * ctl.0 + 0.25 * neck.0,
        0.25 * a.1 + 0.5 * ctl.1 + 0.25 * neck.1,
    );
    let (nx, ny) = (-uy, ux);
    let tag_w = face.map_or_else(
        || arrow.tag.chars().count() as f64 * FALLBACK_TAG_CHAR_CSS,
        |f| f.width(&arrow.tag, 11.0),
    ) + 16.0;
    let off = band / 2.0 + 11.0 + 6.0;
    let tag_c = (m.0 - nx * off, m.1 - ny * off);
    let pad = head + 8.0;
    let xs = [
        a.0,
        b.0,
        ctl.0,
        tag_c.0 - tag_w / 2.0,
        tag_c.0 + tag_w / 2.0,
    ];
    let ys = [a.1, b.1, ctl.1, tag_c.1 - 12.0, tag_c.1 + 12.0];
    let x0 = xs.iter().copied().fold(f64::INFINITY, f64::min) - pad;
    let y0 = ys.iter().copied().fold(f64::INFINITY, f64::min) - pad;
    let x1 = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) + pad;
    let y1 = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) + pad;
    let ox = (-x0 * dpr).ceil().max(0.0);
    let oy = (-y0 * dpr).ceil().max(0.0);
    let wf = (ox + x1 * dpr).ceil().max(1.0);
    let hf = (oy + y1 * dpr).ceil().max(1.0);
    if !wf.is_finite() || !hf.is_finite() || wf > f64::from(u32::MAX) || hf > f64::from(u32::MAX) {
        return Some((u64::MAX, u64::MAX));
    }
    Some(((wf as u64).saturating_add(2), (hf as u64).saturating_add(2)))
}

/// Whether `arrow`'s projected pixmap fits within `device_max_dim` and [`MAX_CAMPAIGN_ARROW_PIXELS`]
/// at `(zoom, dpr)`.
pub fn campaign_arrow_fits(
    arrow: &CampaignArrow,
    face: Option<&Face>,
    zoom: f32,
    dpr: f64,
    device_max_dim: u32,
) -> bool {
    let cap = u64::from(device_max_dim.clamp(1, MAX_SURFACE_DIM));
    match campaign_arrow_pixmap_size(arrow, face, zoom, dpr) {
        None => true,
        Some((w, h)) => w <= cap && h <= cap && w.saturating_mul(h) <= MAX_CAMPAIGN_ARROW_PIXELS,
    }
}

/// Partition `arrows` for a single frame at `(zoom, dpr)` against both the per-arrow limits
/// (`device_max_dim`, [`MAX_CAMPAIGN_ARROW_PIXELS`]) and the aggregate per-frame pixel budget
/// ([`MAX_FRAME_CAMPAIGN_ARROW_PIXELS`]).
///
/// Arrows that fit within the remaining budget are returned to be rasterized; over-budget arrows
/// have their target hex appended to `fallback_targets` (deduplicated) so they render as
/// lightweight vector target rings instead of being dropped silently.
pub fn filter_campaign_arrows(
    arrows: Vec<CampaignArrow>,
    fallback_targets: &mut Vec<Hex>,
    face: Option<&Face>,
    zoom: f32,
    dpr: f64,
    device_max_dim: u32,
) -> Vec<CampaignArrow> {
    let cap = u64::from(device_max_dim.clamp(1, MAX_SURFACE_DIM));
    let mut remaining_pixels = MAX_FRAME_CAMPAIGN_ARROW_PIXELS;
    let mut kept = Vec::with_capacity(arrows.len());
    for arrow in arrows {
        let fits = match campaign_arrow_pixmap_size(&arrow, face, zoom, dpr) {
            None => true,
            Some((w, h)) => {
                let px = w.saturating_mul(h);
                if w <= cap && h <= cap && px <= MAX_CAMPAIGN_ARROW_PIXELS && px <= remaining_pixels
                {
                    remaining_pixels -= px;
                    true
                } else {
                    false
                }
            }
        };
        if fits {
            kept.push(arrow);
        } else if !fallback_targets.contains(&arrow.to) {
            fallback_targets.push(arrow.to);
        }
    }
    kept
}

/// Non-GPU session state of [`crate::RustMap`]: validated view, turn, lens, avoid rects, and overlay.
pub struct MapSession {
    pub dpr: f64,
    pub max_tex_dim: u32,
    art: Option<Arc<TerrainArt>>,
    pub view: Option<Arc<PlayerView>>,
    pub turn: Turn,
    pub lens: Lens,
    pub yield_tiles: Option<Vec<YieldTile>>,
    pub overlay: Overlay,
    /// Unfiltered sanitized marks for the current view/turn/lens, retained so per-frame zoom
    /// filtering of campaign arrows never discards a campaign when the user zooms back out.
    base_marks: Marks,
    overlay_filter_key: Option<(u32, u32)>,
    pub avoid: Vec<(f64, f64, f64, f64)>,
    pub top: Vec<SpriteQuad>,
}

impl MapSession {
    pub fn new(art: Option<Arc<TerrainArt>>, dpr: f64) -> Result<Self, String> {
        Self::with_max_tex_dim(art, dpr, MAX_SURFACE_DIM)
    }

    pub fn with_max_tex_dim(
        art: Option<Arc<TerrainArt>>,
        dpr: f64,
        device_max_dim: u32,
    ) -> Result<Self, String> {
        let dpr = validate_dpr(dpr)?;
        let max_tex_dim = device_max_dim.clamp(1, MAX_SURFACE_DIM);
        Ok(Self {
            dpr,
            max_tex_dim,
            art: art.clone(),
            view: None,
            turn: Turn::default(),
            lens: Lens::default(),
            yield_tiles: None,
            overlay: Overlay::new(art, dpr),
            base_marks: Marks::default(),
            overlay_filter_key: None,
            avoid: Vec::new(),
            top: Vec::new(),
        })
    }

    fn display_face(&self) -> Option<&Face> {
        self.art
            .as_ref()
            .and_then(|a| a.pieces.faces.as_ref())
            .map(|f| &f.display)
    }

    fn sans_face(&self) -> Option<&Face> {
        self.art
            .as_ref()
            .and_then(|a| a.pieces.faces.as_ref())
            .map(|f| &f.sans)
    }

    /// Validate and install a new `PlayerView` JSON. Leaves prior state untouched on error.
    /// On map-dimension or seat change, clears all prior turn, lens, and overlay state so nothing
    /// from the previous seat can leak across transitions. Display names are bounded for the
    /// active `(dpr, max_tex_dim)` so city banners and alarms stay within GPU texture limits.
    pub fn show_view(&mut self, json: &str) -> Result<(ViewUpdate, Option<PieceUpdate>), String> {
        if json.len() > MAX_VIEW_JSON_BYTES {
            return Err(format!(
                "view JSON exceeds {MAX_VIEW_JSON_BYTES}-byte limit"
            ));
        }
        let mut view: PlayerView = serde_json::from_str(json).map_err(|e| e.to_string())?;
        validate_view(&view)?;
        let display_face = self.display_face();
        for city in &mut view.cities {
            city.name = bound_banner_label(&city.name, display_face, self.dpr, self.max_tex_dim);
        }
        for unit in &mut view.units {
            if let Some(name) = &mut unit.name {
                *name = bound_banner_label(name, display_face, self.dpr, self.max_tex_dim);
            }
        }
        let view = Arc::new(view);
        let reset_land = self.view.as_ref().is_some_and(|prev| {
            prev.width != view.width || prev.height != view.height || prev.me != view.me
        });
        if reset_land {
            self.turn = Turn::default();
            self.lens = Lens::default();
            self.top.clear();
            self.base_marks = Marks::default();
            self.overlay_filter_key = None;
            self.overlay.set(Marks::default());
        }
        self.view = Some(view.clone());
        self.yield_tiles = None;
        let piece_update = self.rebuild_marks();
        Ok((ViewUpdate { view, reset_land }, piece_update))
    }

    /// Build the overlay for `camera` while filtering out any campaign arrow whose projected
    /// pixmap would exceed `device_max_dim`, [`MAX_CAMPAIGN_ARROW_PIXELS`], or the aggregate
    /// per-frame [`MAX_FRAME_CAMPAIGN_ARROW_PIXELS`] budget **before** `Overlay::frame` allocates
    /// a pixmap. Over-budget arrows fall back to lightweight vector target rings
    /// (`Marks::campaigns`) for the active zoom without discarding the campaign from session
    /// state, so zooming back out restores the full campaign arrows automatically.
    pub fn overlay_frame(
        &mut self,
        camera: &Camera,
        device_max_dim: u32,
    ) -> Option<(Mesh, Vec<SpriteQuad>)> {
        let cap = device_max_dim.clamp(1, MAX_SURFACE_DIM);
        let key = (camera.zoom.to_bits(), cap);
        if self.overlay_filter_key != Some(key) {
            self.overlay_filter_key = Some(key);
            if !self.base_marks.campaign_arrows.is_empty() {
                let face = self.sans_face();
                let mut filtered = self.base_marks.clone();
                let arrows = std::mem::take(&mut filtered.campaign_arrows);
                filtered.campaign_arrows = filter_campaign_arrows(
                    arrows,
                    &mut filtered.campaigns,
                    face,
                    camera.zoom,
                    self.dpr,
                    cap,
                );
                self.overlay.set(filtered);
            }
        }
        self.overlay
            .frame(camera)
            .map(|(mesh, quads)| (mesh, filter_upload_sprites(quads, cap)))
    }

    /// Validate and install new lens/overlay state. Leaves prior state untouched on error.
    pub fn set_lens(&mut self, json: &str) -> Result<Option<PieceUpdate>, String> {
        self.lens = parse_lens(json)?;
        Ok(self.rebuild_marks())
    }

    /// Validate and install new turn/hand state. Leaves prior state untouched on error.
    pub fn set_turn(&mut self, json: &str) -> Result<Option<PieceUpdate>, String> {
        self.turn = parse_turn(json)?;
        Ok(self.rebuild_marks())
    }

    /// Validate and install UI avoid-rectangles. Leaves prior state untouched on error.
    pub fn set_avoid(&mut self, rects: &str) -> Result<(), String> {
        self.avoid = parse_avoid(rects)?;
        Ok(())
    }

    /// The tiles where a click picks (`{q, r}[]`).
    pub fn picks_json(&self) -> String {
        let tiles: Vec<&Hex> = self.overlay.marks().pick_tiles().collect();
        serde_json::to_string(&tiles).unwrap_or_else(|_| "[]".into())
    }

    /// Resolve a tap JSON against the current view. With no view yet, returns `Select`.
    pub fn tap(&self, json: &str) -> Result<String, String> {
        if json.len() > MAX_SMALL_JSON_BYTES {
            return Err(format!(
                "tap JSON exceeds {MAX_SMALL_JSON_BYTES}-byte limit"
            ));
        }
        let tap: Tap = serde_json::from_str(json).map_err(|e| e.to_string())?;
        validate_turn(&tap.turn)?;
        let answer = match &self.view {
            None => MapTap::Select,
            Some(view) => {
                let unit = match tap.turn.selected {
                    Some(Picked::Unit(id)) => own_unit(view, id),
                    _ => None,
                };
                map_tap(
                    view,
                    &tap.turn.orders,
                    unit,
                    tap.turn.tap.as_ref(),
                    tap.seat,
                    tap.turn.mode,
                    tap.hex,
                    tap.now,
                )
            }
        };
        serde_json::to_string(&answer).map_err(|e| e.to_string())
    }

    /// Rebuild overlay marks and piece focus/air state for the current view, turn, and lens.
    pub fn rebuild_marks(&mut self) -> Option<PieceUpdate> {
        let view = self.view.as_ref()?;
        let t = &self.turn;
        let pointer = Pointer {
            selected: t.selected,
            tap: t.tap,
            hover: t.hover.filter(|_| !t.touch),
            mode: t.mode,
            drag: t.drag,
            stops: t.stops,
            ping: t.ping,
        };
        let own = rgba(Seats::of(view).color(view.me));
        let base = match t.selected {
            Some(Picked::City(id)) => Some(id),
            Some(Picked::Air(id)) => view.aircraft.iter().find(|a| a.id == id).map(|a| a.city),
            _ => None,
        };
        let air = base
            .and_then(|city| {
                let a = &t.air;
                air_overlay(view, city, a.plane, a.what, a.hover, &t.orders)
            })
            .map(|o| AirMarks {
                center: o.center,
                size: (view.width, view.height),
                rings: o
                    .rings
                    .iter()
                    .map(|r| AirRingMark {
                        radius: r.radius,
                        guard: r.guard,
                    })
                    .collect(),
                labels: o.rings.into_iter().map(|r| r.label).collect(),
                hot: o.hover.filter(|_| o.pick.is_some()),
                attack: o.pick == Some(AirPick::Strike),
                candidates: o.candidates,
                colour: own,
                raised: true,
            });
        let air_targets = t
            .orders
            .iter()
            .filter_map(|o| {
                let strike = matches!(o, Order::AirStrike { .. });
                let line = air_order_line(view, o)?;
                (strike || matches!(o, Order::AirRecon { .. })).then_some(AirTarget {
                    hex: line.to,
                    strike,
                })
            })
            .collect();
        let pickers =
            (t.improve.is_some() || t.place.is_some() || !t.buys.is_empty()).then(|| Pickers {
                colour: own,
                size: (view.width, view.height),
                improve: t.improve.clone(),
                place: t.place.clone(),
                buys: t.buys.clone(),
            });
        let turn = turn_marks_with(view, &t.orders, &t.errors, &pointer, |o| {
            air_order_line(view, o)
        })
        .with_tags(t.tags.clone());
        let yields = if self.lens.yields {
            self.yield_tiles
                .get_or_insert_with(|| legatum_client::lens::yield_tiles(view))
                .clone()
        } else {
            Vec::new()
        };
        let mut marks = Marks {
            settle: self.lens.settle.clone(),
            coverage: self.lens.coverage.clone(),
            yields,
            camps: legatum_render::overlay::camp_marks(view),
            air,
            air_targets,
            pickers,
            campaign_arrows: campaign_arrows(view, &t.orders),
            hover: HoverMark::of(view, &turn),
            ..Marks::of_turn(turn)
        };
        if let Some(hex) = marks.hover.map(|h| h.hex)
            && marks.picks(hex)
            && let Some(h) = &mut marks.hover
        {
            h.select = None;
        }
        // Bound every drawable endpoint to the loaded map and cap aggregate dashed/path work.
        let on_map = |h: Hex| view.index(h).is_some();
        let mut dash_hexes: usize = 0;
        if let Some(route) = &mut marks.route {
            if !on_map(route.from) || route.steps.is_empty() {
                marks.route = None;
            } else {
                let mut prev = route.from;
                let mut kept = Vec::with_capacity(route.steps.len().min(MAX_ROUTE_STEPS));
                for step in route.steps.iter().take(MAX_ROUTE_STEPS) {
                    if !on_map(step.hex) {
                        break;
                    }
                    let seg = prev.distance(step.hex).max(1) as usize;
                    if dash_hexes.saturating_add(seg) > MAX_OVERLAY_DASH_HEXES {
                        break;
                    }
                    dash_hexes += seg;
                    prev = step.hex;
                    kept.push(*step);
                }
                if kept.is_empty() {
                    marks.route = None;
                } else {
                    route.steps = kept;
                }
            }
        }
        let mut kept_pending = Vec::with_capacity(marks.pending.len().min(MAX_PENDING_LINES));
        for line in marks.pending {
            if kept_pending.len() >= MAX_PENDING_LINES {
                break;
            }
            if !on_map(line.from) || !on_map(line.to) {
                continue;
            }
            let dist = line.from.distance(line.to).max(1) as usize;
            if dash_hexes.saturating_add(dist) > MAX_OVERLAY_DASH_HEXES {
                continue;
            }
            dash_hexes += dist;
            kept_pending.push(line);
        }
        marks.pending = kept_pending;
        marks.shot = marks.shot.filter(|&h| on_map(h));
        marks.selected = marks.selected.filter(|&h| on_map(h));
        marks.reach.retain(|&h| on_map(h));
        marks.reach_from = marks.reach_from.filter(|&h| on_map(h));
        marks.air_targets.retain(|t| on_map(t.hex));
        marks.air_targets.truncate(MAX_PENDING_LINES);
        marks.settle.retain(|s| on_map(s.hex));
        marks.coverage.retain(|&(hex, _)| on_map(hex));
        marks.tags.retain(|t| on_map(t.hex));
        marks.tags.truncate(MAX_TARGET_TAGS);
        let sans_face = self
            .art
            .as_ref()
            .and_then(|a| a.pieces.faces.as_ref())
            .map(|f| &f.sans);
        for tag in &mut marks.tags {
            tag.text = bound_tag_label(&tag.text, sans_face, self.dpr, self.max_tex_dim);
        }
        marks.campaign_arrows.retain_mut(|c| {
            if !on_map(c.to) {
                return false;
            }
            c.from.retain(|&h| on_map(h));
            !c.from.is_empty()
        });
        marks.campaign_arrows.truncate(MAX_CAMPAIGN_ARROWS);
        if let Some(pickers) = &mut marks.pickers {
            if let Some(improve) = &mut pickers.improve {
                improve.candidates.retain(|&h| on_map(h));
                improve.building.retain(|&h| on_map(h));
                improve.sites.retain(|&h| on_map(h));
                improve.hover = improve.hover.filter(|&h| on_map(h));
                improve.pick = improve.pick.filter(|&h| on_map(h));
            }
            if let Some(place) = &mut pickers.place {
                place.candidates.retain(|&h| on_map(h));
                place.hover = place.hover.filter(|&h| on_map(h));
                if let Some(prices) = &mut place.prices {
                    prices.retain(|p| on_map(p.tile));
                }
                place.mark = place.mark.filter(|m| on_map(m.tile));
            }
            pickers.buys.retain(|b| on_map(b.tile));
        }
        let on_units = Focus::of_marks(&marks);
        self.base_marks = marks.clone();
        self.overlay_filter_key = None;
        self.overlay.set(marks);
        let focus = Focus {
            selected_unit: match t.selected {
                Some(Picked::Unit(id)) => Some(id),
                _ => None,
            },
            selected_city: match t.selected {
                Some(Picked::City(id)) => Some(id),
                _ => None,
            },
            hover: pointer.hover,
            touch: t.touch,
            ..on_units
        };
        let air = match t.selected {
            Some(Picked::Air(id)) => Some(id),
            _ => None,
        };
        Some(PieceUpdate {
            focus,
            air,
            wings: t.wings.clone(),
        })
    }
}
