//! The painted map in the browser: `legatum-render` drawing on an `OffscreenCanvas` with WebGPU, or WebGL2 where
//! there is none. The web app runs it in a worker behind `?rustmap=1` (`app/src/rustmap/rustmap.worker.ts`), which hands it
//! one player's filtered view, the camera, and a way to read the art. The page tells it what the player has in hand
//! ([`RustMap::turn`]): it draws the selection, reach, route and pending orders the iPhone draws
//! (`legatum_client::marks`), and answers what a tap does (`legatum_client::map_tap`). The page also says which lens
//! is on ([`RustMap::lens`]): it draws the Settle lens's sites and the Yields overlay's icons.
#![cfg(target_arch = "wasm32")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use legatum_client::air::{AirPick, air_order_line, air_overlay};
use legatum_client::campaigns::campaign_arrows;
use legatum_client::intent::{TapMode, TapOrder};
use legatum_client::map_tap::map_tap;
use legatum_client::marks::{Picked, Pointer, TargetTag, own_unit, turn_marks_with};
use legatum_core::view::PlayerView;
use legatum_core::{Hex, Order, UnitId};
use legatum_render::overlay::{
    AirMarks, AirRingMark, AirTarget, HoverMark, ImproveMarks, Pickers, PlaceMarks, PriceMark,
    SettleMark, YieldTile,
};
use legatum_render::pieces::{Focus, Seats};
use legatum_render::terrain::TerrainArt;
use legatum_render::{
    Camera, Chunks, MapRenderer, Marks, Overlay, Pieces, build_with, files, work,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// The folder the art is offered under (`app/src/rustmap/art.ts`).
const TERRAIN: &str = "terrain";
/// New chunk textures a frame, as on iPhone.
const CHUNK_UPLOADS_PER_FRAME: usize = 2;
/// Frames in a row the canvas may give nothing to draw on.
const MISSES: u32 = 10;

#[wasm_bindgen]
pub struct RustMap {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Frames in a row with nothing to draw on.
    misses: u32,
    backend: wgpu::Backend,
    renderer: MapRenderer,
    art: Arc<TerrainArt>,
    dpr: f64,
    /// The land and the pieces, once a view has been shown.
    land: Option<(Chunks, Pieces)>,
    view: Option<Arc<PlayerView>>,
    /// What the player has in hand, as the page last said.
    turn: Turn,
    /// The lens and overlays, as the page last said.
    lens: Lens,
    /// The Yields overlay's tiles for the view shown, worked out once it is on.
    yield_tiles: Option<Vec<YieldTile>>,
    overlay: Overlay,
    /// The page's panels over the map (CSS px, `x, y, w, h`), which the air rings' labels keep clear of.
    avoid: Vec<(f64, f64, f64, f64)>,
    /// The overlay's painted marks over the pieces, from its last build.
    top: Vec<legatum_render::pieces::SpriteQuad>,
}

/// The lens and overlays on the map ([`RustMap::lens`]).
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Lens {
    /// The Settle lens's sites, as the page scores them for its lens bar (`useMapLens` `lensTiles`): empty unless
    /// Settle is on.
    settle: Vec<SettleMark>,
    /// The Yields overlay is on.
    yields: bool,
}

/// What the player has in hand ([`RustMap::turn`]), in the web store's words.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Turn {
    /// This seat's orders for the turn.
    orders: Vec<Order>,
    selected: Option<Picked>,
    /// A tap waiting for its second tap.
    tap: Option<TapOrder>,
    /// The tile under the mouse.
    hover: Option<Hex>,
    mode: TapMode,
    /// A touch screen.
    touch: bool,
    /// Where a route dragged from the unit ends.
    drag: Option<Hex>,
    /// Shift is held: the route goes on from the end of the queued route of stops.
    stops: bool,
    /// Ping is armed.
    ping: bool,
    /// The aircraft picker open on the selected base.
    air: AirAim,
    /// The tile pickers, as the page works them out (`app/src/map/tilePickers.ts`).
    improve: Option<ImproveMarks>,
    place: Option<PlaceMarks>,
    buys: Vec<PriceMark>,
    /// The indices of the orders that will fail: no line, and their units' badges say so.
    errors: Vec<usize>,
    /// The phone's target tags, which the page works out from the forecasts (`map/targetTags.ts`).
    tags: Vec<TargetTag>,
    /// Each own city's air-wing answer this turn, as its badge's icon (`wingMarksFor`, which knows the held planes).
    wings: Vec<(legatum_core::CityId, String)>,
}

/// The web store's `air`: the aircraft whose picker is open, what it picks, and the target pointed at.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct AirAim {
    plane: Option<UnitId>,
    what: Option<AirPick>,
    hover: Option<Hex>,
}

/// A tap ([`RustMap::tap`]): what is in hand, the seat, the tile, and whether to order at once (a right-click).
#[derive(Deserialize)]
struct Tap {
    #[serde(flatten)]
    turn: Turn,
    seat: u8,
    hex: Hex,
    #[serde(default)]
    now: bool,
}

fn rgba(ink: legatum_render::pieces::ink::Ink) -> [u8; 4] {
    let [r, g, b] = ink.rgb;
    [r, g, b, (ink.a.clamp(0.0, 1.0) * 255.0).round() as u8]
}

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
impl RustMap {
    /// A map on `canvas`, painted at `dpr` device px per CSS px. `listed` names the art files whose folders the
    /// renderer looks through; `read(path)` gives any file's bytes, or undefined. `webgl` leaves WebGPU out.
    /// `lost(why)` is called if the browser takes the graphics device away.
    pub async fn create(
        canvas: web_sys::OffscreenCanvas,
        dpr: f64,
        webgl: bool,
        listed: Vec<String>,
        read: js_sys::Function,
        lost: js_sys::Function,
    ) -> Result<RustMap, JsError> {
        std::panic::set_hook(Box::new(|info| {
            web_sys::console::error_1(&info.to_string().into());
        }));
        files::offer(
            listed.into_iter().map(PathBuf::from).collect(),
            Box::new(move |path| {
                let bytes = read.call1(&JsValue::NULL, &path.into()).ok()?;
                Some(bytes.dyn_into::<js_sys::Uint8Array>().ok()?.to_vec())
            }),
        );
        let backends = if webgl {
            wgpu::Backends::GL
        } else {
            wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL
        };
        // A canvas keeps the first kind of context it gives, so WebGPU is ruled out before the surface is made.
        let instance = wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
        .await;
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
            .map_err(js)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(js)?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("legatum map"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(js)?;
        device.set_device_lost_callback(move |reason, message| {
            let why = format!("graphics device lost ({reason:?}): {message}");
            let _ = lost.call1(&JsValue::NULL, &why.into());
        });
        let caps = surface.get_capabilities(&adapter);
        // Blend in gamma space, as a browser canvas does (legatum_render::gpu): a plain, non-sRGB target.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() == *f)
            .ok_or_else(|| js("no plain surface format"))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            color_space: Default::default(),
        };
        surface.configure(&device, &config);
        let mut renderer = MapRenderer::new(&device, &queue, format);
        renderer.set_chunk_budget(Some(CHUNK_UPLOADS_PER_FRAME));
        let art = Arc::new(TerrainArt::load(Path::new(TERRAIN)).map_err(js)?);
        Ok(RustMap {
            surface,
            device,
            queue,
            config,
            misses: 0,
            backend: adapter.get_info().backend,
            renderer,
            overlay: Overlay::new(Some(art.clone()), dpr),
            top: Vec::new(),
            avoid: Vec::new(),
            art,
            dpr,
            land: None,
            view: None,
            turn: Turn::default(),
            lens: Lens::default(),
            yield_tiles: None,
        })
    }

    /// Which graphics API draws the map: `webgpu` or `webgl2`.
    pub fn backend(&self) -> String {
        match self.backend {
            wgpu::Backend::BrowserWebGpu => "webgpu".into(),
            _ => "webgl2".into(),
        }
    }

    /// Show a player's view (the JSON of the web app's filtered `PlayerView`). Every view after the first must be
    /// the same player's of the same game: what is already painted stays up until its repaint.
    pub fn show(&mut self, view: &str) -> Result<(), JsError> {
        let view: Arc<PlayerView> = Arc::new(serde_json::from_str(view).map_err(js)?);
        let mesh = build_with(&view, true);
        self.renderer.set_mesh(&self.device, &mesh);
        match &mut self.land {
            Some((chunks, pieces)) => {
                chunks.update_shared(view.clone());
                pieces.update_shared(view.clone());
            }
            None => {
                let chunks = Chunks::new(&view, self.art.clone(), self.dpr, true);
                let mut pieces = Pieces::new(self.art.clone(), self.dpr, true);
                pieces.update_shared(view.clone());
                self.land = Some((chunks, pieces));
            }
        }
        self.view = Some(view);
        self.yield_tiles = None;
        self.mark();
        Ok(())
    }

    /// The lens and overlays (JSON: `{settle, yields}`, `settle` the Settle lens's sites as
    /// `legatum_render::overlay::SettleMark`, `yields` whether the Yields overlay is on).
    pub fn lens(&mut self, lens: &str) -> Result<(), JsError> {
        self.lens = serde_json::from_str(lens).map_err(js)?;
        self.mark();
        Ok(())
    }

    /// What the player has in hand (JSON: `Turn` in `app/src/rustmap/input.ts`: `orders`, `selected` as
    /// `{kind: "unit" | "city" | "air", id}`, `tap`, `hover`, `mode`, `touch`, the aircraft picker `air`, and the tile
    /// pickers `improve`, `place` and `buys`, the failing orders' indices `errors`, and the phone's target
    /// `tags`): the marks and the banners' fade follow it.
    pub fn turn(&mut self, turn: &str) -> Result<(), JsError> {
        self.turn = serde_json::from_str(turn).map_err(js)?;
        self.mark();
        Ok(())
    }

    /// The city banners as the last frame drew them (JSON `{x, y, w, h}[]`, CSS px from the canvas's top left), for the
    /// page's hover cards to keep clear of (MapCanvas's `banners`).
    pub fn banners(&self) -> String {
        let covers = self
            .land
            .as_ref()
            .map(|(_, pieces)| pieces.banner_covers())
            .unwrap_or_default();
        let rects: Vec<serde_json::Value> = covers
            .iter()
            .map(|&(x, y, w, h)| serde_json::json!({ "x": x, "y": y, "w": w, "h": h }))
            .collect();
        serde_json::Value::Array(rects).to_string()
    }

    /// The tiles where a click picks (JSON `{q, r}[]`: lit improvement, placement or purchase tiles and the open air
    /// picker's targets, `Marks::pick_tiles`), for the page's hover cards to keep clear of.
    pub fn picks(&self) -> String {
        let tiles: Vec<&Hex> = self.overlay.marks().pick_tiles().collect();
        serde_json::to_string(&tiles).unwrap_or_else(|_| "[]".into())
    }

    /// The page's panels over the map (JSON `{x, y, w, h}[]`, CSS px from the canvas's top left).
    pub fn avoid(&mut self, rects: &str) -> Result<(), JsError> {
        #[derive(Deserialize)]
        struct Rect {
            x: f64,
            y: f64,
            w: f64,
            h: f64,
        }
        let rects: Vec<Rect> = serde_json::from_str(rects).map_err(js)?;
        self.avoid = rects.into_iter().map(|r| (r.x, r.y, r.w, r.h)).collect();
        Ok(())
    }

    /// What a tap does (JSON: what [`RustMap::turn`] takes, with `seat`, `hex` and `now`), as JSON
    /// (`legatum_client::map_tap::MapTap`). With no view yet, it selects.
    pub fn tap(&self, tap: &str) -> Result<String, JsError> {
        let tap: Tap = serde_json::from_str(tap).map_err(js)?;
        let answer = match &self.view {
            None => legatum_client::map_tap::MapTap::Select,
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
        serde_json::to_string(&answer).map_err(js)
    }

    /// The marks and the banners' fade for the view and what is in hand.
    fn mark(&mut self) {
        let Some(view) = &self.view else { return };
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
        // A city or an aircraft selected: its hangar's rings, and the targets of the picker open on it.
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
        // On a lit picker tile a click picks, so it offers nothing for selection.
        if let Some(hex) = marks.hover.map(|h| h.hex)
            && marks.picks(hex)
            && let Some(h) = &mut marks.hover
        {
            h.select = None;
        }
        let on_units = Focus::of_marks(&marks);
        self.overlay.set(marks);
        if let Some((_, pieces)) = &mut self.land {
            pieces.set_focus(Focus {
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
            });
            let plane = match t.selected {
                Some(Picked::Air(id)) => Some(id),
                _ => None,
            };
            pieces.set_air(plane, t.wings.clone());
        }
    }

    /// The canvas changed size (device px).
    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    /// Draw one frame centred on world point (`x`, `y`) at `zoom` device px per world px. True once everything on
    /// screen is shown in its own painting; until then, call [`RustMap::paint`] and draw again.
    pub fn draw(&mut self, x: f32, y: f32, zoom: f32) -> Result<bool, JsError> {
        let Some((chunks, pieces)) = &mut self.land else {
            return Ok(true);
        };
        let camera = Camera {
            center: [x, y],
            zoom,
        };
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        if let Some((mesh, quads)) = self.overlay.frame(&camera) {
            self.renderer
                .set_overlay(&self.device, &self.queue, &mesh, &quads);
            if let Some((mesh, quads)) = self.overlay.top() {
                self.renderer.set_top_mesh(&self.device, &mesh);
                self.top = quads;
            }
        }
        let land = chunks.visible(&camera, w, h);
        self.renderer.set_chunks(&self.device, &self.queue, &land);
        let (quads, tags) = pieces.visible_layers(&camera, w, h);
        self.renderer.set_sprites(&self.device, &self.queue, &quads);
        // The marks over the pieces, and the air rings' labels on screen, clear of the banners just drawn.
        let mut top = self.top.clone();
        let mut avoid = pieces.banner_covers();
        avoid.extend_from_slice(&self.avoid);
        top.extend(self.overlay.ring_labels(&camera, w, h, &avoid));
        // The phone's target tags go over the picker marks, so a reticle never covers one (render.ts).
        top.extend(tags);
        self.renderer
            .set_top_sprites(&self.device, &self.queue, &top);
        let settled = chunks.settled() && pieces.settled() && self.renderer.chunks_current(&land);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                self.misses += 1;
                if self.misses > MISSES {
                    return Err(js("the canvas gives nothing to draw on"));
                }
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
        };
        self.misses = 0;
        let target = frame.texture.create_view(&Default::default());
        let (w, h) = (self.config.width, self.config.height);
        self.renderer
            .draw(&self.device, &self.queue, &target, w, h, &camera);
        self.queue.present(frame);
        Ok(settled)
    }

    /// Paint one waiting chunk or piece. False if none was waiting.
    pub fn paint(&mut self) -> bool {
        work::run_next()
    }
}
