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
    AirMarks, AirRingMark, AirTarget, HoverMark, ImproveMarks, Pickers, PlaceMarks, PriceMark,
    SettleMark, YieldTile,
};
use legatum_render::pieces::{Focus, Seats, SpriteQuad};
use legatum_render::terrain::TerrainArt;
use legatum_render::{Camera, Marks, Overlay};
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

/// Safe device-px-per-world-px camera zoom bounds. Caps selection/overlay `Pen` pixmap sizes.
pub const MIN_ZOOM: f32 = 0.005;
pub const MAX_ZOOM: f32 = 24.0;
/// Safe world-space camera pan bound (>100x the largest 128x128 map).
pub const MAX_WORLD_COORD: f32 = 1_000_000.0;

/// Maximum JSON byte sizes accepted across the FFI boundary.
pub const MAX_VIEW_JSON_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_SMALL_JSON_BYTES: usize = 4 * 1024 * 1024;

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

/// Clamp requested surface dimensions (device px) to `[1, cap]` per side and within [`MAX_SURFACE_PIXELS`],
/// using 64-bit arithmetic so `w * h` can never overflow.
pub fn clamp_surface_size(width: u32, height: u32, device_max_dim: u32) -> (u32, u32) {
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
    if turn.orders.len() > MAX_MAP_TILES {
        return Err("too many orders in turn payload".into());
    }
    for order in &turn.orders {
        if let Order::MoveUnitPath { path, .. } | Order::SetAutomation { path, .. } = order
            && path.len() > MAX_MAP_TILES
        {
            return Err("order path exceeds map tile limit".into());
        }
    }
    if turn.errors.len() > MAX_MAP_TILES {
        return Err("too many error indices in turn payload".into());
    }
    if turn.buys.len() > MAX_MAP_TILES {
        return Err("too many queued buys in turn payload".into());
    }
    if turn.tags.len() > MAX_MAP_TILES {
        return Err("too many target tags in turn payload".into());
    }
    if turn.wings.len() > MAX_MAP_TILES {
        return Err("too many wing marks in turn payload".into());
    }
    if let Some(improve) = &turn.improve
        && (improve.candidates.len() > MAX_MAP_TILES
            || improve.building.len() > MAX_MAP_TILES
            || improve.sites.len() > MAX_MAP_TILES)
    {
        return Err("too many improve picker tiles in turn payload".into());
    }
    if let Some(place) = &turn.place {
        if place.candidates.len() > MAX_MAP_TILES {
            return Err("too many place candidates in turn payload".into());
        }
        if let Some(prices) = &place.prices
            && prices.len() > MAX_MAP_TILES
        {
            return Err("too many place price marks in turn payload".into());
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

/// Non-GPU session state of [`crate::RustMap`]: validated view, turn, lens, avoid rects, and overlay.
pub struct MapSession {
    pub dpr: f64,
    pub view: Option<Arc<PlayerView>>,
    pub turn: Turn,
    pub lens: Lens,
    pub yield_tiles: Option<Vec<YieldTile>>,
    pub overlay: Overlay,
    pub avoid: Vec<(f64, f64, f64, f64)>,
    pub top: Vec<SpriteQuad>,
}

impl MapSession {
    pub fn new(art: Option<Arc<TerrainArt>>, dpr: f64) -> Result<Self, String> {
        let dpr = validate_dpr(dpr)?;
        Ok(Self {
            dpr,
            view: None,
            turn: Turn::default(),
            lens: Lens::default(),
            yield_tiles: None,
            overlay: Overlay::new(art, dpr),
            avoid: Vec::new(),
            top: Vec::new(),
        })
    }

    /// Validate and install a new `PlayerView` JSON. Leaves prior state untouched on error.
    pub fn show_view(&mut self, json: &str) -> Result<(ViewUpdate, Option<PieceUpdate>), String> {
        let view = parse_view(json)?;
        let reset_land = self.view.as_ref().is_some_and(|prev| {
            prev.width != view.width || prev.height != view.height || prev.me != view.me
        });
        if reset_land {
            self.top.clear();
        }
        self.view = Some(view.clone());
        self.yield_tiles = None;
        let piece_update = self.rebuild_marks();
        Ok((ViewUpdate { view, reset_land }, piece_update))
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
        let on_units = Focus::of_marks(&marks);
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
