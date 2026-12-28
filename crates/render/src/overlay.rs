//! The marks drawn over the map for the turn being planned, as the web map draws them (`app/src/map/render.ts`
//! `draw`): the selected unit's reach (a wash and a dotted edge), lines to the targets of the other units' pending
//! orders, the selected unit's route with its turn roundels (in attack ink for an attack, the last roundel inverted
//! while a tap waits for its second tap), and the selection mark (`drawSelection`, held still).
//!
//! It also draws the dashed hex on each barbarian camp the player knows, and the target of the selected unit's
//! queued shot. The badges, strength cue and target tags it carries are drawn by the pieces, on the units. The marks come from the player's session
//! ([`Marks`], plain data); only [`camp_marks`] reads the player's view. Lines and washes are a [`Mesh`] in world
//! pixels, rebuilt only when the marks or the zoom change (their widths are screen pixels, as on the web); the
//! roundels and the selection mark are painted on the CPU like the pieces ([`crate::pieces::ink`]) and shown as
//! sprites. None of it touches the land chunks: a new selection never repaints the map.
//!
//! The web draws most of these between its land and its units, and the native map does the same (over the painted chunks and
//! their static layers, under units and banners), so a selected unit stands on its mark.
//! On the web a picker's pointed tile, its prices and confirm mark, queued purchases, and the air targets and reticles
//! are drawn over the units and banners ([`Overlay::top`]), and the air rings' labels are placed each frame.

use std::collections::HashMap;
use std::sync::Arc;

use legatum_core::hex::Hex;
use legatum_core::settlement::SiteBand;
use legatum_core::view::PlayerView;
use tiny_skia::{LineCap, LineJoin, Pixmap};

use crate::camera::Camera;
use crate::geom::{self, HEX_SIZE};
use crate::palette::Rgba;
use crate::pieces::SpriteQuad;
use crate::pieces::ink::{self, Align, Baseline, Faces, Ink, Pen, atlas};
use crate::scene::Mesh;
use crate::terrain::art::TerrainArt;

/// What the overlay shows. Built by the session from its selection, preview and pending orders.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Marks {
    /// The selected unit's or city's tile: the selection mark.
    pub selected: Option<Hex>,
    /// The tiles the selected unit can reach this turn, in the order `reach_tiles` gives them, and where it
    /// stands (with Shift held over a route of stops, where that route ends; the edge goes round both).
    pub reach: Vec<Hex>,
    pub reach_from: Option<Hex>,
    /// The selected unit's previewed or ordered route.
    pub route: Option<Route>,
    /// The other units' pending moves and attacks.
    pub pending: Vec<PendingLine>,
    /// The tile the advisor's step points at: a gilt ring (the web's `.advisor-ring.map-target`).
    #[serde(default)]
    pub advisor: Option<Hex>,
    /// The open aircraft's base: its range rings and, while it aims, the tiles it can pick.
    #[serde(default)]
    pub air: Option<AirMarks>,
    /// The barbarian camps the player knows ([`camp_marks`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camps: Vec<CampMark>,
    /// The Settle lens: one per scored site, in tile order (row by row), as `buildLensTiles` lists them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settle: Vec<SettleMark>,
    /// Friendly air superiority lens: explored hexes and the number of Fighters in reach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coverage: Vec<(Hex, u16)>,
    /// The Yields overlay: one per explored tile that yields something (`legatum_client::lens::yield_tiles`). The
    /// web's Rust map only, for now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yields: Vec<YieldTile>,
    /// The target of the selected unit's queued shot: outlined in attack ink.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot: Option<Hex>,
    /// What the pieces draw on the units ([`crate::pieces::layout::Focus::of_marks`]): the orders' badges, the
    /// strength cue and the target tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<UnitMark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strength: Vec<StrengthMark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<TargetTag>,
    /// The tile under the mouse (the web's Rust map; a touch screen has none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<HoverMark>,
    /// The tile pickers (`app/src/map/pickerDraw.ts`). The web's Rust map only: the iPhone picks these tiles in lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pickers: Option<Pickers>,
    /// This turn's air strikes and recons on their targets: a reticle or a plain ring (`render.ts`, the
    /// `pendingLines` of kind strike or recon). The web's Rust map only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_targets: Vec<AirTarget>,
}

/// The tile under the mouse: a hex outline, and a ring in the player's colour when a click there selects
/// (`hover` and `hoverSelect` in `app/src/map/render.ts`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HoverMark {
    pub hex: Hex,
    /// The player's map colour (`mapPlayerColor`), when a click there selects their unit or city.
    pub select: Option<Rgba>,
}

impl HoverMark {
    /// The hover of the turn's marks, ringed in the viewer's colour when a click there selects.
    pub fn of(view: &PlayerView, turn: &legatum_client::marks::TurnMarks) -> Option<HoverMark> {
        let colour = || rgba(crate::pieces::Seats::of(view).color(view.me));
        turn.hover.map(|hex| HoverMark {
            hex,
            select: turn.hover_select.then(colour),
        })
    }
}

/// The tile pickers' marks: a selected city's improvable tiles, a placement or a tile purchase being chosen, and the
/// purchases queued this turn. The page works them out (`app/src/map/tilePickers.ts`); this only draws them.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pickers {
    /// The seat's map colour (`mapPlayerColor`).
    pub colour: Rgba,
    /// The map's width and height: buying a tile dims every other tile.
    pub size: (i32, i32),
    pub improve: Option<ImproveMarks>,
    pub place: Option<PlaceMarks>,
    /// Purchases queued this turn, with their prices.
    pub buys: Vec<PriceMark>,
}

/// `ImproveOverlay` in `app/src/map/render.ts`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ImproveMarks {
    /// Improvable tiles with a resource or to repair: dashed.
    pub candidates: Vec<Hex>,
    /// Tiles the city is improving: solid.
    pub building: Vec<Hex>,
    /// Where a placed wonder will stand: gilt.
    pub sites: Vec<Hex>,
    /// The tile the hovered row points at, and the clicked one: heavy.
    pub hover: Option<Hex>,
    pub pick: Option<Hex>,
}

/// `PlaceOverlay` in `app/src/map/tilePickers.ts`: a wonder's site, an improvement's tile or a tile to buy.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PlaceMarks {
    /// The lit tiles.
    pub candidates: Vec<Hex>,
    pub hover: Option<Hex>,
    /// Buying a tile: every buyable tile with its price (the rest of the map dims).
    pub prices: Option<Vec<PriceMark>>,
    /// The phone's previewed tile, waiting for its second tap.
    pub mark: Option<ConfirmMark>,
}

/// A tile with its Gold price.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PriceMark {
    pub tile: Hex,
    pub price: i32,
    /// The treasury can pay it (a queued purchase always reads so).
    #[serde(default = "yes")]
    pub affordable: bool,
}

fn yes() -> bool {
    true
}

/// A tile waiting for its second tap (`confirmMark.ts`); `ok` false: it cannot be ordered (no ✓, a red ring).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConfirmMark {
    pub tile: Hex,
    pub ok: bool,
}

/// A planned air strike or recon's target.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AirTarget {
    pub hex: Hex,
    /// A strike wears a reticle in attack ink; a recon a plain ring in route ink.
    pub strike: bool,
}

/// A barbarian camp's tile: a dashed hex, so the camp reads with its guard standing on it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CampMark {
    pub hex: Hex,
    /// In sight now; one only remembered is fainter.
    pub visible: bool,
}

/// Every camp the player sees or remembers.
pub fn camp_marks(view: &PlayerView) -> Vec<CampMark> {
    view.barbarian_camps
        .iter()
        .map(|c| CampMark {
            hex: c.pos,
            visible: c.visible,
        })
        .collect()
}

/// A base's range rings and an aim's candidates (`app/src/map/airOverlay.ts`, `AirOverlay`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AirMarks {
    pub center: Hex,
    /// The map's width and height: a ring keeps to the map's tiles.
    pub size: (i32, i32),
    /// Widest first.
    pub rings: Vec<AirRingMark>,
    /// The tiles the aim can pick: strike targets, recon tiles or (web) rebase cities.
    pub candidates: Vec<Hex>,
    /// The candidate tapped or pointed at: heavy and washed.
    pub hot: Option<Hex>,
    /// A strike: candidates in attack ink; otherwise in the seat's colour.
    pub attack: bool,
    /// The seat's colour, for the strike rings.
    pub colour: Rgba,
    /// Each ring's label, in ring order ("Bomber strikes 8 tiles"), on a plate by the ring ([`Overlay::ring_labels`]).
    /// None on the iPhone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// The candidates are drawn over the units and banners, as the web draws them ([`Overlay::top`]). The iPhone draws
    /// them under.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub raised: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AirRingMark {
    pub radius: i32,
    /// A Fighter's ring (it guards as far as it strikes): dashed, in the neutral guard ink. A Bomber's is solid.
    pub guard: bool,
}

/// A scored city site under the Settle lens (`LensTile` in `app/src/map/lenses.ts`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SettleMark {
    pub hex: Hex,
    /// Poor to Exceptional: a paler to deeper green.
    pub band: SiteBand,
    /// One of the top three: ringed in ink.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
    /// Rome: founding here makes the Colonia Victrix (a gilt ring).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colonia: bool,
    /// Out of sight now: the wash is fainter.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faded: bool,
}

pub use legatum_client::lens::YieldTile;
pub use legatum_client::marks::{PendingLine, Route, RouteStep, StrengthMark, TargetTag, UnitMark};

impl Marks {
    /// A click on `hex` picks (a lit improvement, placement or purchase tile, or an open air picker's target): it does
    /// not select what stands there, so the hover gets no select ring.
    pub fn picks(&self, hex: Hex) -> bool {
        self.pick_tiles().any(|h| *h == hex)
    }

    /// The tiles where a click picks (see [`Marks::picks`]): the page's hover cards keep clear of them, so a card
    /// never hides the tiles being chosen between.
    pub fn pick_tiles(&self) -> impl Iterator<Item = &Hex> {
        let pickers = self.pickers.as_ref();
        let improve = pickers
            .and_then(|p| p.improve.as_ref())
            .map(|i| &i.candidates);
        let place = pickers
            .and_then(|p| p.place.as_ref())
            .map(|pl| &pl.candidates);
        let air = self.air.as_ref().map(|a| &a.candidates);
        [improve, place, air].into_iter().flatten().flatten()
    }

    /// The marks of the turn being planned (`legatum_client::marks`), with no air or lens marks.
    pub fn of_turn(turn: legatum_client::marks::TurnMarks) -> Marks {
        Marks {
            selected: turn.selected,
            reach: turn.reach,
            reach_from: turn.reach_from,
            route: turn.route,
            pending: turn.pending,
            shot: turn.shot,
            badges: turn.badges,
            strength: turn.strength,
            tags: turn.tags,
            ..Marks::default()
        }
    }
}

/// The atlas look's overlay inks (`ATLAS.ink` in `app/src/map/style.ts`) and the selection mark's
/// (`map/selectionMark.ts`).
pub mod inks {
    use crate::pieces::ink::Ink;
    pub const ROUTE: Ink = Ink::hex(0x9a3322);
    pub const ATTACK: Ink = Ink::hex(0xa3392a);
    pub const MARKER_FILL: Ink = Ink::hex(0xf4ecd9);
    pub const REACH_FILL: Ink = Ink::rgba(255, 250, 235, 0.28);
    pub const REACH_EDGE: Ink = Ink::hex(0x2b2419);
    pub const SELECT_INK: Ink = Ink::hex(0xffffff);
    pub const SELECT_HALO: Ink = Ink::hex(0x0b1924);
    /// The advisor's ring (`--gilt` in `app/src/ui/vpParts.css`).
    pub const GILT: Ink = Ink::hex(0x8f6f1c);
    /// `GUARD_INK` in `airOverlay.ts`: defence and offence never share a colour.
    pub const GUARD: Ink = Ink::hex(0x5b503f);
    pub const RING_UNDER: Ink = Ink::rgba(255, 250, 240, 0.55);
    /// `ATLAS.ink.hover`.
    pub const HOVER: Ink = Ink::rgba(43, 36, 25, 0.7);
}

/// The Settle lens's washes (`ATLAS.lens` in `app/src/map/style.ts`, the same as the `--settle-*` tokens).
pub mod lens {
    use crate::pieces::ink::Ink;
    use legatum_core::settlement::SiteBand;
    /// A site out of sight is washed at `FADED / WASH` of its band's strength.
    pub const WASH: f32 = 0.6;
    pub const FADED: f32 = 0.38;
    pub const RIM: f32 = 1.0;
    pub const INK: Ink = Ink::hex(0x2b2419);
    pub const PAPER: Ink = Ink::hex(0xf5eedb);
    /// The house gilt (`CAPITAL_GILT`): Rome's Colonia ring.
    pub const GILT: Ink = Ink::hex(0xc9a227);
    /// `MAP_STYLES.atlas.pen.line`.
    pub const PEN_LINE: f32 = 1.5;
    /// The top three's badges ("Best spot", "#2", "#3").
    pub const BADGE: Ink = Ink::hex(0x704509);
    pub const BADGE_TEXT: Ink = Ink::hex(0xfff8df);

    /// Each band's green and how much of it covers the ground.
    pub fn band(band: SiteBand) -> (Ink, f32) {
        match band {
            SiteBand::Poor => (Ink::hex(0x17a05e), 0.26),
            SiteBand::Fair => (Ink::hex(0x0e8a4c), 0.5),
            SiteBand::Good => (Ink::hex(0x097238), 0.66),
            SiteBand::Great => (Ink::hex(0x06552c), 0.77),
            SiteBand::Exceptional => (Ink::hex(0x033820), 0.84),
        }
    }
}

/// `K` in `app/src/map/grid.ts`.
const K: f32 = HEX_SIZE / 27.0;

/// The overlay for one map: the marks, and what was last built from them.
pub struct Overlay {
    art: Option<Arc<TerrainArt>>,
    dpr: f64,
    marks: Arc<Marks>,
    /// Bumped by every change of marks.
    version: u64,
    /// The (version, zoom) the GPU has.
    built: Option<(u64, u32)>,
    selection: Option<(u32, Arc<Painted>)>,
    advisor: Option<(u32, Arc<Painted>)>,
    /// The confirm mark by (ok, hex size) and the price chips, for the zoom in `labels_zoom`; the air rings' labels by
    /// (text, rim colour), kept across zooms.
    confirm: HashMap<(bool, u32), Arc<Painted>>,
    chips: HashMap<(i32, bool, bool, u32), Arc<Painted>>,
    labels: HashMap<(String, u32), Arc<Painted>>,
    labels_zoom: u32,
    /// The marks over the units and banners from the last build, until [`Overlay::top`] takes them.
    top: Option<(Mesh, Vec<SpriteQuad>)>,
    roundels: HashMap<(i32, bool, bool), Arc<Painted>>,
    /// The Settle badges by (rank, Colonia, compact, where the badge sits and its leader in CSS px).
    badges: HashMap<BadgeKey, Arc<Painted>>,
    /// The Yields overlay's clusters by (yields, Settle's heavier rim), for the zoom in `yields_zoom`.
    yield_clusters: HashMap<([i32; 4], bool), Option<Arc<Painted>>>,
    yields_zoom: u32,
}

type BadgeKey = (u8, bool, bool, i32, i32, Option<(i32, i32)>);

struct Painted {
    pixels: Arc<Pixmap>,
    origin: (f64, f64),
}

impl Overlay {
    /// An overlay painted at `dpr` device px per CSS px, lettering its roundels in the art's faces (no art or no
    /// faces: no numerals).
    pub fn new(art: Option<Arc<TerrainArt>>, dpr: f64) -> Overlay {
        Overlay {
            art,
            dpr,
            marks: Arc::new(Marks::default()),
            version: 0,
            built: None,
            selection: None,
            advisor: None,
            confirm: HashMap::new(),
            chips: HashMap::new(),
            labels: HashMap::new(),
            labels_zoom: 0,
            top: None,
            roundels: HashMap::new(),
            badges: HashMap::new(),
            yield_clusters: HashMap::new(),
            yields_zoom: 0,
        }
    }

    /// Show these marks from the next frame. False (and nothing to redo) if they are the ones shown.
    pub fn set(&mut self, marks: Marks) -> bool {
        if *self.marks == marks {
            return false;
        }
        self.marks = Arc::new(marks);
        self.version += 1;
        true
    }

    pub fn marks(&self) -> &Marks {
        &self.marks
    }

    /// What to draw for `camera`, only when it changed since the last call (new marks or a new zoom): the lines and
    /// washes, then the painted marks over them. None: keep what the GPU has.
    pub fn frame(&mut self, camera: &Camera) -> Option<(Mesh, Vec<SpriteQuad>)> {
        let key = (self.version, camera.zoom.to_bits());
        if self.built == Some(key) {
            return None;
        }
        self.built = Some(key);
        Some(self.build(camera.zoom))
    }

    /// The marks drawn over the units and banners (the web draws a picker's pointed tile, prices, confirm mark, air
    /// targets and reticles there), from the last [`Overlay::frame`] or [`Overlay::build`]; None once taken, or when
    /// that build had none to replace.
    pub fn top(&mut self) -> Option<(Mesh, Vec<SpriteQuad>)> {
        self.top.take()
    }

    /// Build the overlay for a camera zoom of `zoom` device px per world px: the marks under the pieces. Those over
    /// them wait in [`Overlay::top`].
    pub fn build(&mut self, zoom: f32) -> (Mesh, Vec<SpriteQuad>) {
        if !zoom.is_finite() || zoom <= 0.0 || !self.dpr.is_finite() || self.dpr <= 0.0 {
            self.top = Some((Mesh::default(), Vec::new()));
            return (Mesh::default(), Vec::new());
        }
        let marks = self.marks.clone();
        // World px per CSS px.
        let k = (self.dpr / zoom as f64) as f32;
        let hex_px = HEX_SIZE as f64 * zoom as f64 / self.dpr;
        let zoom_key = zoom.to_bits();
        if self.labels_zoom != zoom_key {
            self.labels_zoom = zoom_key;
            self.confirm.clear();
            self.chips.clear();
            self.badges.clear();
        }
        let mut m = Mesh::default();
        let mut quads = Vec::new();
        // Over the units and banners.
        let mut t = Mesh::default();
        let mut tq = Vec::new();

        // The air and settlement lenses (`drawLens`, its tint pass), under everything else here as on the web.
        for &(hex, count) in &marks.coverage {
            let ink = if count == 1 {
                Ink::hex(0x57c5ed)
            } else {
                Ink::hex(0x1353a1)
            };
            let wash = ink.alpha((0.26 + 0.12 * f32::from(count)).min(0.7));
            m.polygon(
                &hex_corners(geom::hex_center(hex), HEX_SIZE * 0.96),
                rgba(wash),
            );
        }
        for site in &marks.settle {
            settle_site(&mut m, site, k, hex_px as f32);
        }

        // The Yields overlay's icons, over the Settle tint and under every other painted mark (`drawYieldIcons`).
        self.yield_quads(&marks, hex_px, zoom, &mut quads);

        // Movement reach: a wash plus a dotted edge.
        let reached = !marks.reach.is_empty();
        if reached {
            for h in &marks.reach {
                let c = geom::hex_center(*h);
                m.polygon(&hex_corners(c, HEX_SIZE - 2.0 * K), rgba(inks::REACH_FILL));
            }
            let mut tiles = marks.reach.clone();
            if let Some(from) = marks.reach_from.filter(|f| !tiles.contains(f)) {
                tiles.push(from);
            }
            for line in boundary(&tiles) {
                stroke(
                    &mut m,
                    &line,
                    1.2 * k,
                    rgba(inks::REACH_EDGE),
                    Some(&[1.5 * k, 3.0 * k]),
                    true,
                );
            }
        }

        // Aircraft: the open base's range rings (a vellum stroke under each), then the aim's candidates.
        if let Some(air) = &marks.air {
            for ring in &air.rings {
                let tiles = hexes_within(air.center, ring.radius, air.size);
                let ink: Rgba = if ring.guard {
                    rgba(inks::GUARD.alpha(0.95))
                } else {
                    [air.colour[0], air.colour[1], air.colour[2], 242]
                };
                let dash: Option<[f32; 2]> = ring.guard.then_some([7.0 * k, 5.0 * k]);
                for line in boundary(&tiles) {
                    stroke(&mut m, &line, 5.0 * k, rgba(inks::RING_UNDER), None, true);
                    stroke(
                        &mut m,
                        &line,
                        2.6 * k,
                        ink,
                        dash.as_ref().map(|d| &d[..]),
                        true,
                    );
                }
            }
            let ink = if air.attack {
                rgba(inks::ATTACK)
            } else {
                [air.colour[0], air.colour[1], air.colour[2], 255]
            };
            let m = if air.raised { &mut t } else { &mut m };
            for &h in &air.candidates {
                let c = geom::hex_center(h);
                let hot = air.hot == Some(h);
                let mut ring = hex_corners(c, HEX_SIZE * 0.88).to_vec();
                ring.push(ring[0]);
                if hot {
                    m.polygon(
                        &hex_corners(c, HEX_SIZE * 0.88),
                        [ink[0], ink[1], ink[2], 41],
                    );
                    stroke(m, &ring, 4.5 * k, ink, None, true);
                } else {
                    let faint = [ink[0], ink[1], ink[2], 217];
                    stroke(m, &ring, 2.4 * k, faint, Some(&[3.0 * k, 3.0 * k]), false);
                }
            }
        }

        // The tile pickers under everything they point at (`drawImproveTiles`, `drawPlaceTiles`).
        if let Some(p) = &marks.pickers {
            if let Some(i) = &p.improve {
                improve_tiles(&mut m, i, p.colour, k);
            }
            if let Some(pl) = &p.place {
                place_tiles(&mut m, pl, p.size, k);
            }
        }

        // Barbarian camps: a faint ink wash inside a dashed red hex, fainter where only remembered (render.ts).
        for camp in &marks.camps {
            let (wash, line) = if camp.visible {
                (0.1, 0.9)
            } else {
                (0.06, 0.5)
            };
            let hex = hex_corners(geom::hex_center(camp.hex), HEX_SIZE * 0.9);
            m.polygon(&hex, rgba(atlas::BARB_INK.alpha(wash)));
            let mut ring = hex.to_vec();
            ring.push(ring[0]);
            stroke(
                &mut m,
                &ring,
                atlas::LINE as f32 * k,
                rgba(atlas::BARB_BLOOD.alpha(line)),
                Some(&[5.0 * k, 3.0 * k]),
                false,
            );
        }

        // The tile under the mouse, and the select ring when a click there selects (render.ts, after the camps).
        if let Some(hover) = &marks.hover {
            let c = geom::hex_center(hover.hex);
            hex_outline(&mut m, c, HEX_SIZE * 0.94, 1.6 * k, rgba(inks::HOVER));
            if let Some(colour) = hover.select {
                m.ring(c, HEX_SIZE * 0.66, 2.5 * k, colour);
            }
        }

        // The selected unit's queued shot: its target outlined in attack ink, washed (the ranged mode's target mark).
        if let Some(at) = marks.shot {
            let c = geom::hex_center(at);
            let hex = hex_corners(c, HEX_SIZE * 0.96);
            m.polygon(&hex, rgba(inks::ATTACK.alpha(0.16)));
            let mut ring = hex.to_vec();
            ring.push(ring[0]);
            stroke(
                &mut m,
                &ring,
                1.5 * k,
                rgba(inks::ATTACK.alpha(0.6)),
                None,
                false,
            );
        }

        // Pending moves of other units: a dashed line and a dot. The reach left the round cap set (render.ts).
        for l in &marks.pending {
            let ink = if l.attack { inks::ATTACK } else { inks::ROUTE };
            let (a, b) = (geom::hex_center(l.from), geom::hex_center(l.to));
            stroke(
                &mut m,
                &[a, b],
                1.5 * k,
                rgba(ink.alpha(0.6)),
                Some(&[3.0 * k, 5.0 * k]),
                reached,
            );
            disc(&mut m, b, 3.5 * k, rgba(ink), 3.5 * zoom);
        }

        // The route, rounded through the hex centres, stopping short of the last marker (`drawRoute`).
        if let Some(route) = &marks.route
            && !route.steps.is_empty()
        {
            let ink = if route.attack {
                inks::ATTACK
            } else {
                inks::ROUTE
            };
            let pts: Vec<[f32; 2]> = std::iter::once(route.from)
                .chain(route.steps.iter().map(|s| s.hex))
                .map(geom::hex_center)
                .collect();
            let n = pts.len();
            let (last, prev) = (pts[n - 1], pts[n - 2]);
            let d = ((last[0] - prev[0]).powi(2) + (last[1] - prev[1]).powi(2))
                .sqrt()
                .max(1e-6);
            let cut = (12.0 * k).min(d * 0.5);
            let end = [
                last[0] - (last[0] - prev[0]) / d * cut,
                last[1] - (last[1] - prev[1]) / d * cut,
            ];
            let mut line = vec![pts[0]];
            if n == 2 {
                line.push(end);
            }
            for i in 1..n.saturating_sub(1) {
                let to = if i == n - 2 {
                    end
                } else {
                    mid(pts[i], pts[i + 1])
                };
                quad_to(&mut line, pts[i], to, zoom);
            }
            stroke(
                &mut m,
                &line,
                2.0 * k,
                rgba(ink),
                Some(&[6.0 * k, 4.0 * k]),
                true,
            );
            let last_step = route.steps.len() - 1;
            for (i, st) in route.steps.iter().enumerate() {
                if !st.ends_turn {
                    continue;
                }
                let confirm = route.confirm && i == last_step;
                let p = self.roundel(st.turn, route.attack, confirm);
                quads.push(quad(&p, geom::hex_center(st.hex), zoom));
            }
        }

        // What the pickers point at, over the other marks (`drawImproveHot`, the placement's hovered tile,
        // `drawQueuedBuys`), then the targets of this turn's air orders and the open air picker's tiles.
        if let Some(p) = &marks.pickers {
            if let Some(i) = &p.improve {
                improve_hot(&mut t, i, p.colour, k);
            }
            if let Some(hover) = p.place.as_ref().and_then(|pl| pl.hover) {
                tile_candidates(
                    &mut t,
                    &[hover],
                    Some(hover),
                    rgba(picks::GOLD),
                    k,
                    0.3,
                    4.2,
                );
            }
            for b in &p.buys {
                let c = geom::hex_center(b.tile);
                t.polygon(&hex_corners(c, HEX_SIZE * 0.9), with_alpha(p.colour, 0.16));
                hex_outline(
                    &mut t,
                    c,
                    HEX_SIZE * 0.9,
                    3.0 * k,
                    with_alpha(p.colour, 1.0),
                );
            }
        }
        for target in &marks.air_targets {
            air_reticle(&mut t, target, k, hex_px as f32);
        }

        // The selection mark, over the route.
        if let Some(at) = marks.selected {
            let p = self.selection(hex_px, zoom_key);
            quads.push(quad(&p, geom::hex_center(at), zoom));
        }

        // The phone's tile waiting for its second tap and the Gold prices (zoomed in far enough to read), over the
        // pieces.
        if let Some(p) = &marks.pickers {
            if let Some(mark) = p.place.as_ref().and_then(|pl| pl.mark) {
                let dpr = self.dpr;
                let painted = self
                    .confirm
                    .entry((mark.ok, zoom_key))
                    .or_insert_with(|| Arc::new(paint_confirm(hex_px, mark.ok, dpr)))
                    .clone();
                tq.push(quad(&painted, geom::hex_center(mark.tile), zoom));
            }
            let offered = p.place.as_ref().and_then(|pl| pl.prices.as_ref());
            let chips =
                offered
                    .into_iter()
                    .flatten()
                    .map(|t| (*t, false))
                    .chain(p.buys.iter().map(|t| {
                        (
                            PriceMark {
                                affordable: true,
                                ..*t
                            },
                            true,
                        )
                    }));
            let art = self.art.clone();
            if hex_px >= 22.0
                && let Some(faces) = art.as_ref().and_then(|a| a.pieces.faces.as_ref())
            {
                for (t, queued) in chips {
                    let (dpr, own) = (self.dpr, p.colour);
                    let painted = self
                        .chips
                        .entry((t.price, t.affordable, queued, zoom_key))
                        .or_insert_with(|| {
                            Arc::new(paint_chip(&faces.sans, &t, queued, own, hex_px, dpr))
                        })
                        .clone();
                    tq.push(quad(&painted, geom::hex_center(t.tile), zoom));
                }
            }
        }
        // The Settle lens's badges on the top three (`drawLens`, its labels pass), over everything else here.
        for BadgeSpot { site, x, y, leader } in badge_spots(&marks.settle, k, hex_px) {
            let compact = hex_px < 18.0;
            let key = (
                site.rank.unwrap_or(0),
                site.colonia,
                compact,
                (x * 4.0).round() as i32,
                (y * 4.0).round() as i32,
                leader.map(|(lx, ly)| ((lx * 4.0).round() as i32, (ly * 4.0).round() as i32)),
            );
            let (art, dpr) = (self.art.clone(), self.dpr);
            let p = self
                .badges
                .entry(key)
                .or_insert_with(|| {
                    Arc::new(paint_badge(
                        art.as_ref().and_then(|a| a.pieces.faces.as_ref()),
                        site.rank.unwrap_or(0),
                        site.colonia,
                        compact,
                        (x, y),
                        leader,
                        dpr,
                    ))
                })
                .clone();
            quads.push(quad(&p, geom::hex_center(site.hex), zoom));
        }

        // The advisor's ring, over everything it points at.
        if let Some(at) = marks.advisor {
            let p = self.advisor_ring(hex_px, zoom_key);
            quads.push(quad(&p, geom::hex_center(at), zoom));
        }
        self.top = Some((t, tq));
        (m, quads)
    }

    /// One quad per tile of the Yields overlay, its cluster painted once per zoom for each set of yields.
    fn yield_quads(&mut self, marks: &Marks, hex_px: f64, zoom: f32, quads: &mut Vec<SpriteQuad>) {
        let Some(art) = self.art.clone() else { return };
        if marks.yields.is_empty() || crate::yields::detail(hex_px) == crate::yields::Detail::None {
            return;
        }
        let key = zoom.to_bits();
        if self.yields_zoom != key {
            self.yields_zoom = key;
            self.yield_clusters.clear();
        }
        // A deep Settle green is close to the food ink: the parchment rim is heavier there.
        let heavy = !marks.settle.is_empty();
        let dpr = self.dpr;
        for t in &marks.yields {
            let values = crate::yields::values(t);
            let painted = self
                .yield_clusters
                .entry((values, heavy))
                .or_insert_with(|| {
                    crate::yields::paint(&art.pieces, values, hex_px, heavy, dpr)
                        .map(|(pixels, origin)| Arc::new(Painted { pixels, origin }))
                })
                .clone();
            if let Some(p) = painted {
                let mut q = quad(&p, geom::hex_center(t.hex), zoom);
                if t.faded {
                    q.alpha = 0.7;
                }
                quads.push(q);
            }
        }
    }

    /// The air rings' labels for `camera` on a `w` x `h` device-px target (`airLabelLayout`): each on its ring at the
    /// first bearing on screen clear of the base's tile, the `avoid` rects (CSS px: the banners and the page's panels) and
    /// the labels before it, else at the nearest clear spot on screen; none where there is none. Placed in screen space, so they follow
    /// the camera every frame.
    pub fn ring_labels(
        &mut self,
        camera: &Camera,
        w: f32,
        h: f32,
        avoid: &[(f64, f64, f64, f64)],
    ) -> Vec<SpriteQuad> {
        if !camera.zoom.is_finite()
            || camera.zoom <= 0.0
            || !w.is_finite()
            || w <= 0.0
            || !h.is_finite()
            || h <= 0.0
            || !camera.center[0].is_finite()
            || !camera.center[1].is_finite()
            || !self.dpr.is_finite()
            || self.dpr <= 0.0
        {
            return Vec::new();
        }
        let marks = self.marks.clone();
        let Some(air) = &marks.air else {
            return Vec::new();
        };
        let art = self.art.clone();
        let Some(faces) = art.as_ref().and_then(|a| a.pieces.faces.as_ref()) else {
            return Vec::new();
        };
        let dpr = self.dpr;
        let css = (camera.zoom as f64 / dpr) as f32;
        let bounds = ((w as f64 / dpr), (h as f64 / dpr));
        // World px to CSS px on screen, and back.
        let to_screen = |x: f32, y: f32| {
            (
                ((x - camera.center[0]) * css) as f64 + bounds.0 / 2.0,
                ((y - camera.center[1]) * css) as f64 + bounds.1 / 2.0,
            )
        };
        let centre = geom::hex_center(air.center);
        let (ax, ay) = to_screen(centre[0] - HEX_SIZE, centre[1] - HEX_SIZE);
        let (bx, by) = to_screen(centre[0] + HEX_SIZE, centre[1] + HEX_SIZE);
        let mut occupied: Vec<(f64, f64, f64, f64)> = avoid.to_vec();
        occupied.push((ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs()));
        let mut out = Vec::new();
        for (i, (ring, label)) in air.rings.iter().zip(&air.labels).enumerate() {
            let lw = face_width(&faces.sans, label) + 12.0;
            let spot = label_spot(i, ring.radius, centre, lw, bounds, &occupied, &to_screen);
            let Some((x, y)) = spot else { continue };
            occupied.push((x - lw / 2.0 - 3.0, y - 12.0, lw + 6.0, 24.0));
            let rim = if ring.guard {
                rgba(inks::GUARD.alpha(0.95))
            } else {
                with_alpha(air.colour, 0.95)
            };
            let painted = self
                .labels
                .entry((label.clone(), u32::from_be_bytes(rim)))
                .or_insert_with(|| Arc::new(paint_ring_label(&faces.sans, label, rim, dpr)))
                .clone();
            // Back to the world, the plate's centre on a whole device pixel.
            let (sx, sy) = ((x * dpr).round() / dpr, (y * dpr).round() / dpr);
            let at = [
                camera.center[0] + ((sx - bounds.0 / 2.0) as f32) / css,
                camera.center[1] + ((sy - bounds.1 / 2.0) as f32) / css,
            ];
            out.push(quad(&painted, at, camera.zoom));
        }
        out
    }

    fn roundel(&mut self, turn: i32, attack: bool, confirm: bool) -> Arc<Painted> {
        let (art, dpr) = (self.art.clone(), self.dpr);
        self.roundels
            .entry((turn, attack, confirm))
            .or_insert_with(|| {
                let faces = art.as_ref().and_then(|a| a.pieces.faces.as_ref());
                Arc::new(paint_roundel(faces, turn, attack, confirm, dpr))
            })
            .clone()
    }

    fn advisor_ring(&mut self, hex_px: f64, key: u32) -> Arc<Painted> {
        match &self.advisor {
            Some((k, p)) if *k == key => p.clone(),
            _ => {
                let p = Arc::new(paint_advisor_ring(hex_px, self.dpr));
                self.advisor = Some((key, p.clone()));
                p
            }
        }
    }

    fn selection(&mut self, hex_px: f64, key: u32) -> Arc<Painted> {
        match &self.selection {
            Some((k, p)) if *k == key => p.clone(),
            _ => {
                let p = Arc::new(paint_selection(hex_px, self.dpr));
                self.selection = Some((key, p.clone()));
                p
            }
        }
    }
}

fn rgba(ink: Ink) -> Rgba {
    [
        ink.rgb[0],
        ink.rgb[1],
        ink.rgb[2],
        (ink.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn with_alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8]
}

/// The pickers' inks (`ATLAS.tone` in `app/src/map/style.ts`).
mod picks {
    use crate::pieces::ink::Ink;
    pub const GOLD: Ink = Ink::hex(0x80620d);
    pub const PAPER: Ink = Ink::hex(0xf2ead8);
    pub const VELLUM: Ink = Ink::hex(0xf7f1e3);
    pub const INK: Ink = Ink::hex(0x2b2419);
    pub const RED: Ink = Ink::hex(0x9a3322);
}

/// `LABEL_ANGLES` in `airOverlay.ts`, in degrees: the bearings a ring's label tries first.
const LABEL_ANGLES: [f32; 12] = [
    -60.0, -120.0, 0.0, 180.0, 60.0, 120.0, -30.0, -90.0, -150.0, 150.0, 90.0, 30.0,
];

/// A closed hex ring of radius `r` about `c`, as a 7-point polyline on the stack.
fn hex_ring(c: [f32; 2], r: f32) -> [[f32; 2]; 7] {
    let corners = hex_corners(c, r);
    [
        corners[0], corners[1], corners[2], corners[3], corners[4], corners[5], corners[0],
    ]
}

/// `drawTileCandidates`: dashed rings, the `hot` one heavy and washed. `wash` tints every tile and `ring` thickens the
/// outline (CSS px), for a placement where the lit tiles are the whole choice.
fn tile_candidates(
    m: &mut Mesh,
    tiles: &[Hex],
    hot: Option<Hex>,
    colour: Rgba,
    k: f32,
    wash: f32,
    ring: f32,
) {
    for &h in tiles {
        let c = geom::hex_center(h);
        let r = HEX_SIZE * 0.88;
        if hot == Some(h) {
            m.polygon(
                &hex_corners(c, r),
                with_alpha(colour, (wash * 2.0).max(0.16)),
            );
            hex_outline(m, c, r, 4.5 * k, with_alpha(colour, 1.0));
            continue;
        }
        if wash > 0.0 {
            m.polygon(&hex_corners(c, r), with_alpha(colour, wash));
        }
        stroke(
            m,
            &hex_ring(c, r),
            ring * k,
            with_alpha(colour, 0.85),
            Some(&[3.0 * k, 3.0 * k]),
            false,
        );
    }
}

/// `drawImproveTiles`: the improvable tiles dashed, those being improved solid, placed wonders gilt. The hovered and
/// clicked tiles come later ([`improve_hot`]).
fn improve_tiles(m: &mut Mesh, i: &ImproveMarks, own: Rgba, k: f32) {
    let r = HEX_SIZE * 0.88;
    for &h in &i.candidates {
        if i.hover == Some(h) || i.pick == Some(h) {
            continue;
        }
        let ring = hex_ring(geom::hex_center(h), r);
        let dash = [2.0 * k, 3.0 * k];
        stroke(m, &ring, 1.4 * k, with_alpha(own, 0.6), Some(&dash), false);
    }
    for &h in &i.building {
        hex_outline(m, geom::hex_center(h), r, 2.0 * k, with_alpha(own, 0.9));
    }
    for &h in &i.sites {
        let c = geom::hex_center(h);
        let r = HEX_SIZE * 0.84;
        m.polygon(&hex_corners(c, r), rgba(picks::GOLD.alpha(0.16)));
        hex_outline(m, c, r, 5.0 * k, rgba(picks::PAPER.alpha(0.95)));
        hex_outline(m, c, r, 2.2 * k, rgba(picks::GOLD));
        hex_outline(m, c, HEX_SIZE * 0.66, 1.4 * k, rgba(picks::GOLD));
    }
}

/// `drawImproveHot`: the clicked improvable tile and the hovered row's tile, heavy and washed.
fn improve_hot(m: &mut Mesh, i: &ImproveMarks, own: Rgba, k: f32) {
    let pick = i.pick.filter(|p| i.candidates.contains(p));
    for h in [pick, i.hover].into_iter().flatten() {
        let c = geom::hex_center(h);
        m.polygon(&hex_corners(c, HEX_SIZE * 0.88), with_alpha(own, 0.12));
        hex_outline(m, c, HEX_SIZE * 0.88, 4.5 * k, with_alpha(own, 1.0));
    }
}

/// `drawPlaceTiles`: every eligible tile lit in gold. Buying a tile dims everything but the buyable tiles, and rings
/// the ones the treasury cannot pay in faint ink. The hovered tile comes later.
fn place_tiles(m: &mut Mesh, pl: &PlaceMarks, (w, h): (i32, i32), k: f32) {
    if let Some(prices) = &pl.prices {
        let dim = rgba(picks::INK.alpha(0.22));
        // The web fills the world less a hex of 0.9 on each priced tile; here each other tile is filled whole, and a
        // priced tile only outside its 0.9 hex.
        let priced: std::collections::HashSet<Hex> = prices.iter().map(|p| p.tile).collect();
        let band = HEX_SIZE * 0.1 * 30f32.to_radians().cos();
        for row in 0..h {
            for col in 0..w {
                let tile = Hex::from_offset(col, row);
                let c = geom::hex_center(tile);
                if priced.contains(&tile) {
                    hex_outline(m, c, HEX_SIZE * 0.95, band, dim);
                } else {
                    m.polygon(&hex_corners(c, HEX_SIZE), dim);
                }
            }
        }
        let poor: Vec<Hex> = prices
            .iter()
            .filter(|p| !p.affordable)
            .map(|p| p.tile)
            .collect();
        tile_candidates(m, &poor, None, rgba(picks::INK), k, 0.0, 1.4);
    }
    tile_candidates(m, &pl.candidates, None, rgba(picks::GOLD), k, 0.3, 4.2);
}

/// A planned strike's reticle, or a recon's plain ring, on its target (`render.ts`): a vellum stroke under the ink.
fn air_reticle(m: &mut Mesh, t: &AirTarget, k: f32, hex_px: f32) {
    let [x, y] = geom::hex_center(t.hex);
    let r = (hex_px * 0.4).max(7.0) * k;
    let ink = if t.strike { inks::ATTACK } else { inks::ROUTE };
    for (colour, width) in [(picks::VELLUM, 4.5), (ink, 2.2)] {
        let circle: Vec<[f32; 2]> = (0..=48)
            .map(|i| {
                let a = i as f32 / 48.0 * std::f32::consts::TAU;
                [x + r * a.cos(), y + r * a.sin()]
            })
            .collect();
        stroke(m, &circle, width * k, rgba(colour), None, false);
        if t.strike {
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let tick = [
                    [x + dx * r * 0.55, y + dy * r * 0.55],
                    [x + dx * r * 1.3, y + dy * r * 1.3],
                ];
                stroke(m, &tick, width * k, rgba(colour), None, false);
            }
        }
    }
}

/// `drawConfirmMark`, centred on the tile (CSS px about the origin): the tile's edge in ink on a paper line, and a
/// disc a little above the centre with a paper ✓, or a red ring without it on a tile that cannot be ordered.
fn paint_confirm(hex_px: f64, ok: bool, dpr: f64) -> Painted {
    let r = (hex_px * 0.36).clamp(9.0, 15.0);
    let y = -hex_px * 0.12;
    let ink = if ok { picks::INK } else { picks::RED };
    let reach = (hex_px * 0.9 + 3.0).max(r + 8.0 - y);
    let mut pen = Pen::new(-reach, -reach, reach, reach, dpr);
    let hex: Vec<(f64, f64)> = (0..6)
        .map(|i| {
            let d = geom::corner_dir(i);
            (d[0] as f64 * hex_px * 0.9, d[1] as f64 * hex_px * 0.9)
        })
        .collect();
    for (colour, width) in [(picks::VELLUM.alpha(0.85), 5.0), (ink, 2.5)] {
        pen.stroke_dashed(
            ink::polygon(&hex),
            colour,
            width,
            None,
            LineJoin::Miter,
            LineCap::Butt,
        );
    }
    pen.fill(ink::circle(0.0, y, r + 7.0), picks::VELLUM.alpha(0.55));
    pen.stroke(ink::circle(0.0, y, r + 2.5), ink, 1.5);
    if ok {
        pen.fill(ink::circle(0.0, y, r), ink);
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to((-r * 0.42) as f32, (y + r * 0.02) as f32);
        pb.line_to((-r * 0.12) as f32, (y + r * 0.34) as f32);
        pb.line_to((r * 0.46) as f32, (y - r * 0.32) as f32);
        pen.stroke_dashed(
            pb.finish(),
            picks::VELLUM,
            (r * 0.2).max(2.0),
            None,
            LineJoin::Round,
            LineCap::Round,
        );
    } else {
        pen.fill(ink::circle(0.0, y, r), picks::VELLUM.alpha(0.9));
        pen.stroke(ink::circle(0.0, y, r), ink, (r * 0.22).max(2.5));
    }
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

/// `drawPriceChips`: a tile's Gold price on a plate under its centre (CSS px about the tile's centre). A queued
/// purchase's plate is in the seat's colour; a price the treasury cannot pay is greyed.
fn paint_chip(
    face: &ink::Face,
    t: &PriceMark,
    queued: bool,
    own: Rgba,
    hex_px: f64,
    dpr: f64,
) -> Painted {
    let own = Ink::rgba(own[0], own[1], own[2], 1.0);
    let px = if hex_px >= 40.0 { 12.0 } else { 10.5 };
    let text = t.price.to_string();
    let (tw, th) = (face.width(&text, px) + 19.0, 16.0);
    let (x, y) = (-tw / 2.0, hex_px * 0.42 - th / 2.0);
    let mut pen = Pen::new(x - 1.0, y - 1.0, x + tw + 1.0, y + th + 1.0, dpr);
    let plate = if queued {
        own
    } else {
        picks::VELLUM.alpha(0.96)
    };
    pen.fill(ink::rect(x, y, tw, th), plate);
    let rim = if t.affordable {
        own
    } else {
        picks::INK.alpha(0.45)
    };
    pen.stroke(ink::rect(x + 0.5, y + 0.5, tw - 1.0, th - 1.0), rim, 1.0);
    let coin = if t.affordable {
        picks::GOLD
    } else {
        picks::INK.alpha(0.35)
    };
    pen.fill(ink::circle(x + 8.0, y + th / 2.0, 4.2), coin);
    pen.stroke(
        ink::circle(x + 8.0, y + th / 2.0, 4.2),
        picks::INK.alpha(0.7),
        1.0,
    );
    let ink = if queued {
        picks::VELLUM
    } else if t.affordable {
        picks::INK
    } else {
        picks::INK.alpha(0.6)
    };
    pen.text(
        face,
        &text,
        x + 15.0,
        y + th / 2.0 + 0.5,
        px,
        Align::Left,
        Baseline::Middle,
        ink,
        None,
    );
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

fn face_width(face: &ink::Face, label: &str) -> f64 {
    face.width(label, 11.0).ceil()
}

type CssRect = (f64, f64, f64, f64);

fn overlaps(x: f64, y: f64, w: f64, h: f64, b: &CssRect) -> bool {
    x + w / 2.0 > b.0 && x - w / 2.0 < b.0 + b.2 && y + h / 2.0 > b.1 && y - h / 2.0 < b.1 + b.3
}

/// `airLabelLayout` for ring `i` of `radius` about `centre` (world px), its plate `w` CSS px wide: beside the ring it
/// names. First the ring's own bearings on screen and clear of `occupied`, then every 15 degrees, on the ring and then a
/// half and a whole tile inside and outside it. Where none is clear, the clear spot on screen nearest the ring (not
/// `clearSpot`'s clamp toward its first bearing, which could stand it in a far corner).
fn label_spot(
    i: usize,
    radius: i32,
    centre: [f32; 2],
    w: f64,
    bounds: (f64, f64),
    occupied: &[CssRect],
    to_screen: &dyn Fn(f32, f32) -> (f64, f64),
) -> Option<(f64, f64)> {
    let h = 18.0;
    let tile = 3f32.sqrt() * HEX_SIZE;
    let d = (radius as f32 + 0.5) * tile;
    let (lo_x, hi_x) = (w / 2.0 + 4.0, bounds.0 - w / 2.0 - 4.0);
    let (lo_y, hi_y) = (14.0, bounds.1 - 14.0);
    if lo_x > hi_x || lo_y > hi_y {
        return None;
    }
    let on_screen = |x: f64, y: f64| x >= lo_x && x <= hi_x && y >= lo_y && y <= hi_y;
    let clear = |x: f64, y: f64| !occupied.iter().any(|b| overlaps(x, y, w, h, b));
    let point = |deg: f32, dist: f32| {
        let a = deg.to_radians();
        to_screen(centre[0] + a.cos() * dist, centre[1] + a.sin() * dist)
    };
    let own = (0..LABEL_ANGLES.len()).map(|step| LABEL_ANGLES[(i + step) % LABEL_ANGLES.len()]);
    let bearings: Vec<f32> = own.chain((0..24).map(|k| k as f32 * 15.0)).collect();
    for shift in [0.0, -0.5, 0.5, -1.0, 1.0] {
        let dist = d + shift * tile;
        if dist <= HEX_SIZE {
            continue;
        }
        for &deg in &bearings {
            let (x, y) = point(deg, dist);
            if on_screen(x, y) && clear(x, y) {
                return Some((x, y));
            }
        }
    }
    // The nearest clear spot to the ring: the ring's points pulled onto the screen, and the spots beside whatever
    // covers them, scored by how far each is from the ring.
    let (cx, cy) = to_screen(centre[0], centre[1]);
    let (ex, ey) = to_screen(centre[0] + d, centre[1]);
    let ring = (ex - cx).hypot(ey - cy);
    let off_ring = |x: f64, y: f64| ((x - cx).hypot(y - cy) - ring).abs();
    let samples: Vec<(f64, f64)> = (0..36)
        .map(|k| point(k as f32 * 10.0, d))
        .map(|(x, y)| (x.clamp(lo_x, hi_x), y.clamp(lo_y, hi_y)))
        .collect();
    let xs: Vec<f64> = samples
        .iter()
        .map(|s| s.0)
        .chain(
            occupied
                .iter()
                .flat_map(|b| [b.0 - w / 2.0 - 4.0, b.0 + b.2 + w / 2.0 + 4.0]),
        )
        .map(|x| x.clamp(lo_x, hi_x))
        .collect();
    let ys: Vec<f64> = samples
        .iter()
        .map(|s| s.1)
        .chain(
            occupied
                .iter()
                .flat_map(|b| [b.1 - h / 2.0 - 4.0, b.1 + b.3 + h / 2.0 + 4.0]),
        )
        .map(|y| y.clamp(lo_y, hi_y))
        .collect();
    let mut best = None;
    let mut distance = f64::INFINITY;
    for &x in &xs {
        for &y in &ys {
            let off = off_ring(x, y);
            if off < distance && clear(x, y) {
                (best, distance) = (Some((x, y)), off);
            }
        }
    }
    best
}

/// `drawAirLabels`' plate, centred on the origin: ink text on vellum with a rim in the ring's colour.
fn paint_ring_label(face: &ink::Face, label: &str, rim: Rgba, dpr: f64) -> Painted {
    let w = (face.width(label, 11.0)).ceil() + 12.0;
    let mut pen = Pen::new(-w / 2.0 - 2.0, -11.0, w / 2.0 + 2.0, 11.0, dpr);
    pen.fill(
        ink::rect(-w / 2.0, -9.0, w, 18.0),
        Ink::rgba(247, 241, 227, 0.94),
    );
    let rim = Ink::rgba(rim[0], rim[1], rim[2], rim[3] as f32 / 255.0);
    pen.stroke(ink::rect(-w / 2.0, -9.0, w, 18.0), rim, 1.5);
    pen.text(
        face,
        label,
        0.0,
        0.5,
        11.0,
        Align::Center,
        Baseline::Middle,
        picks::INK,
        None,
    );
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

fn mid(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

/// A painted mark centred on world point `at`, its pixels one for one with device pixels at `zoom`.
fn quad(p: &Painted, at: [f32; 2], zoom: f32) -> SpriteQuad {
    let (w, h) = (p.pixels.width() as f32, p.pixels.height() as f32);
    let x0 = at[0] - p.origin.0 as f32 / zoom;
    let y0 = at[1] - p.origin.1 as f32 / zoom;
    SpriteQuad {
        pixels: p.pixels.clone(),
        rect: [x0, y0, x0 + w / zoom, y0 + h / zoom],
        uv: [0.0, 0.0, 1.0, 1.0],
        alpha: 1.0,
        turn: None,
    }
}

/// One site of the Settle lens, as `drawLens` paints it in its tint pass: a wash the terrain reads through, a thin
/// rim in the band's green, an ink ring with a paper edge on the top three, and a gilt ring inside the hex where Rome's
/// founder makes the Colonia Victrix. `k` is world px per CSS px; `hex_px` the hex radius in CSS px.
fn settle_site(m: &mut Mesh, site: &SettleMark, k: f32, hex_px: f32) {
    let c = geom::hex_center(site.hex);
    let r = HEX_SIZE * 0.93;
    let (green, alpha) = lens::band(site.band);
    let fade = if site.faded {
        lens::FADED / lens::WASH
    } else {
        1.0
    };
    m.polygon(&hex_corners(c, r), rgba(green.alpha(alpha * fade)));
    let rim = green.alpha((0.7 + alpha * 0.3) * fade);
    hex_outline(m, c, r, lens::RIM * 1.4 * k, rgba(rim));
    if site.rank.is_some() {
        hex_outline(m, c, r, (lens::PEN_LINE + 2.4) * k, rgba(lens::PAPER));
        hex_outline(m, c, r, lens::PEN_LINE * k, rgba(lens::INK));
    }
    if site.colonia {
        let a = if site.faded { 0.75 } else { 1.0 };
        let w = (hex_px * 0.14).max(3.6);
        let inner = HEX_SIZE * 0.74;
        hex_outline(m, c, inner, (w + 1.6) * k, rgba(lens::INK.alpha(a)));
        hex_outline(m, c, inner, w * k, rgba(lens::GILT.alpha(a)));
    }
}

/// The badge's width in CSS px (`drawLens`).
fn badge_width(rank: u8, colonia: bool, compact: bool) -> f64 {
    match (rank, colonia, compact) {
        (1, true, true) => 86.0,
        (1, true, false) => 116.0,
        (1, false, true) => 50.0,
        (1, false, false) => 68.0,
        _ => 28.0,
    }
}

/// A badge's place, in CSS px from its hex's centre.
struct BadgeSpot {
    site: SettleMark,
    x: f64,
    y: f64,
    /// Where its leader starts (None: on its own spot, no leader).
    leader: Option<(f64, f64)>,
}

/// Where each of the top three's badges sits (`drawLens`'s labels pass): above its hex, else below, else stepped
/// aside, best rank first, never on another badge. The map has no units under them here and is unbounded:
/// the web also keeps them clear of tokens, the HUD and the screen's edges, which move with the camera.
fn badge_spots(settle: &[SettleMark], k: f32, hex_px: f64) -> Vec<BadgeSpot> {
    let r = hex_px;
    let mut ranked: Vec<&SettleMark> = settle.iter().filter(|s| s.rank.is_some()).collect();
    ranked.sort_by_key(|s| s.rank);
    let compact = r < 18.0;
    let mut placed: Vec<(f64, f64, f64)> = Vec::new();
    let mut out = Vec::new();
    for site in ranked {
        let rank = site.rank.unwrap_or(0);
        let w = badge_width(rank, site.colonia, compact);
        let c = geom::hex_center(site.hex);
        let (bx, by) = (c[0] as f64 / k as f64, c[1] as f64 / k as f64);
        let (above, below) = (by - r * 0.8, by + (r * 0.8).max(11.0));
        let mut candidates: Vec<(f64, f64)> = Vec::new();
        for base in [above, below] {
            for dy in [
                0.0, -22.0, 22.0, -44.0, 44.0, -66.0, 66.0, -88.0, 88.0, -110.0, 110.0,
            ] {
                for dx in [0.0, -1.0, 1.0, -2.0, 2.0] {
                    candidates.push((bx + dx * (w + 8.0), base + dy));
                }
            }
        }
        candidates.sort_by(|a, b| {
            let d = |p: &(f64, f64)| (p.0 - bx).hypot(p.1 - above);
            d(a).total_cmp(&d(b))
        });
        let free = |x: f64, y: f64| {
            placed.iter().all(|&(px, py, pw)| {
                x + w / 2.0 + 2.0 <= px - pw / 2.0
                    || x - w / 2.0 - 2.0 >= px + pw / 2.0
                    || y + 22.0 <= py
                    || y - 22.0 >= py
            })
        };
        let Some(&(x, y)) = candidates.iter().find(|&&(x, y)| free(x, y)) else {
            continue;
        };
        let anchor = if (y - below).abs() < (y - above).abs() {
            below
        } else {
            above
        };
        let leader = (x != bx || y != anchor).then_some((0.0, anchor - by));
        placed.push((x, y, w));
        out.push(BadgeSpot {
            site: *site,
            x: x - bx,
            y: y - by,
            leader,
        });
    }
    out
}

/// One badge (`drawLens`'s labels pass) with its leader from `leader`, all relative to its hex's centre in CSS px.
fn paint_badge(
    faces: Option<&Faces>,
    rank: u8,
    colonia: bool,
    compact: bool,
    at: (f64, f64),
    leader: Option<(f64, f64)>,
    dpr: f64,
) -> Painted {
    let w = badge_width(rank, colonia, compact);
    let (x, y) = at;
    let (lx, ly) = leader.unwrap_or((x, y));
    let mut pen = Pen::new(
        (x - w / 2.0).min(lx) - 2.0,
        (y - 10.0).min(ly) - 2.0,
        (x + w / 2.0).max(lx) + 2.0,
        (y + 10.0).max(ly) + 2.0,
        dpr,
    );
    let fill = if colonia { lens::GILT } else { lens::BADGE };
    if leader.is_some() {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(lx as f32, ly as f32);
        pb.line_to(x as f32, y as f32);
        pen.stroke(pb.finish(), fill, 1.5);
    }
    pen.fill(ink::rect(x - w / 2.0, y - 10.0, w, 20.0), fill);
    if colonia {
        pen.stroke(
            ink::rect(x - w / 2.0 + 0.5, y - 9.5, w - 1.0, 19.0),
            lens::INK,
            1.0,
        );
    }
    if let Some(f) = faces {
        let text = match (rank, colonia) {
            (1, true) => "Best Colonia site".to_string(),
            (1, false) => "Best spot".to_string(),
            (n, _) => format!("#{n}"),
        };
        let px = if compact { 9.0 } else { 12.0 };
        pen.text(
            &f.sans,
            &text,
            x,
            y,
            px,
            Align::Center,
            Baseline::Middle,
            if colonia { lens::INK } else { lens::BADGE_TEXT },
            None,
        );
    }
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

/// A canvas stroke of a closed hex path (mitred joins): the band between the hexes whose edges lie `width / 2`
/// inside and outside the path, as six trapezoids that never overlap, so a translucent outline is even all round.
fn hex_outline(m: &mut Mesh, c: [f32; 2], r: f32, width: f32, color: Rgba) {
    // A hex's edges are r·cos 30° from its centre: moving them by width / 2 moves the corners by that over cos 30°.
    let d = width / 2.0 / (30f32).to_radians().cos();
    let (outer, inner) = (hex_corners(c, r + d), hex_corners(c, (r - d).max(0.0)));
    for i in 0..6 {
        let j = (i + 1) % 6;
        m.polygon(&[outer[i], outer[j], inner[j], inner[i]], color);
    }
}

/// The corners of a pointy-top hex of radius `r` about `c` (`hexPath`).
fn hex_corners(c: [f32; 2], r: f32) -> [[f32; 2]; 6] {
    std::array::from_fn(|i| {
        let d = geom::corner_dir(i);
        [c[0] + d[0] * r, c[1] + d[1] * r]
    })
}

/// The map's tiles within `radius` of `center` (`within` in `app/src/hex.ts`, less those `tileIndex` puts off the map).
fn hexes_within(center: Hex, radius: i32, (w, h): (i32, i32)) -> Vec<Hex> {
    let mut out = Vec::new();
    for dq in -radius..=radius {
        for dr in (-radius).max(-dq - radius)..=radius.min(-dq + radius) {
            let tile = Hex::new(center.q + dq, center.r + dr);
            let (c, r) = tile.to_offset();
            if (0..w).contains(&c) && (0..h).contains(&r) {
                out.push(tile);
            }
        }
    }
    out
}

/// Offset-coordinate neighbour across edge `e` (between corners `e` and `e + 1`: E, SE, SW, W, NW, NE), as
/// `neighborIndex` in `app/src/map/grid.ts`.
fn neighbour(h: Hex, e: usize) -> (i32, i32) {
    const DIRS: [[(i32, i32); 6]; 2] = [
        [(1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1)],
        [(1, 0), (1, 1), (0, 1), (-1, 0), (0, -1), (1, -1)],
    ];
    let (c, r) = h.to_offset();
    let d = DIRS[(r & 1) as usize][e];
    (c + d.0, r + d.1)
}

/// The edge of a set of tiles as chained polylines in world px (`boundary` and `chain` in `grid.ts`, in the same order,
/// so the dots fall where the web's do).
pub fn boundary(tiles: &[Hex]) -> Vec<Vec<[f32; 2]>> {
    let inside: std::collections::HashSet<(i32, i32)> =
        tiles.iter().map(|h| h.to_offset()).collect();
    let mut segs: Vec<[f32; 4]> = Vec::new();
    for h in tiles {
        let c = geom::hex_center(*h);
        for e in 0..6 {
            if inside.contains(&neighbour(*h, e)) {
                continue;
            }
            let (a, b) = (geom::corner_dir(e), geom::corner_dir((e + 1) % 6));
            segs.push([
                c[0] + a[0] * HEX_SIZE,
                c[1] + a[1] * HEX_SIZE,
                c[0] + b[0] * HEX_SIZE,
                c[1] + b[1] * HEX_SIZE,
            ]);
        }
    }
    let key = |x: f32, y: f32| ((x * 4.0).round() as i64, (y * 4.0).round() as i64);
    let mut by_start: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, s) in segs.iter().enumerate() {
        by_start.entry(key(s[0], s[1])).or_default().push(k);
    }
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    for k in 0..segs.len() {
        if used[k] {
            continue;
        }
        used[k] = true;
        let mut pts = vec![[segs[k][0], segs[k][1]], [segs[k][2], segs[k][3]]];
        let (mut cx, mut cy) = (segs[k][2], segs[k][3]);
        loop {
            let next = by_start
                .get(&key(cx, cy))
                .and_then(|c| c.iter().copied().find(|&j| !used[j]));
            let Some(j) = next else { break };
            used[j] = true;
            (cx, cy) = (segs[j][2], segs[j][3]);
            pts.push([cx, cy]);
        }
        out.push(pts);
    }
    out
}

/// A quadratic curve from the last point of `line` through control `c` to `to`, flattened to about 2 device px.
fn quad_to(line: &mut Vec<[f32; 2]>, c: [f32; 2], to: [f32; 2], zoom: f32) {
    let from = *line.last().expect("a start");
    let len = ((c[0] - from[0]).hypot(c[1] - from[1]) + (to[0] - c[0]).hypot(to[1] - c[1])) * zoom;
    let n = ((len / 2.0).ceil() as usize).clamp(1, 64);
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        line.push([
            u * u * from[0] + 2.0 * u * t * c[0] + t * t * to[0],
            u * u * from[1] + 2.0 * u * t * c[1] + t * t * to[1],
        ]);
    }
}

/// A filled circle with edges about `px_radius` device px from the centre.
fn disc(m: &mut Mesh, c: [f32; 2], r: f32, color: Rgba, px_radius: f32) {
    let sides = ((px_radius * 2.0).ceil() as usize).clamp(8, 48);
    m.regular(c, r, sides, 0.0, color);
}

/// Stroke a polyline `width` wide, dashed by `dash` (on, off, ... from the start, as a canvas restarts its dashes on
/// every subpath), with round or butt caps. Joins are mitred; the marks here turn gently or are opaque, so a join's
/// overlap never shows.
fn stroke(
    m: &mut Mesh,
    pts: &[[f32; 2]],
    width: f32,
    color: Rgba,
    dash: Option<&[f32]>,
    round: bool,
) {
    match dash {
        None => stroke_open(m, pts, width, color, round),
        Some(pattern) => {
            for piece in dashes(pts, pattern) {
                stroke_open(m, &piece, width, color, round);
            }
        }
    }
}

/// The "on" pieces of a dashed polyline.
fn dashes(pts: &[[f32; 2]], pattern: &[f32]) -> Vec<Vec<[f32; 2]>> {
    let mut out = Vec::new();
    if pts.is_empty() || pattern.is_empty() || !pattern.iter().all(|v| v.is_finite() && *v > 0.0) {
        return out;
    }
    let period: f32 = pattern.iter().sum();
    if !period.is_finite() || period <= 0.0 {
        return out;
    }
    let (mut k, mut left, mut on) = (0usize, pattern[0], true);
    let mut cur: Vec<[f32; 2]> = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !len.is_finite() || len <= 0.0 {
            continue;
        }
        // Guard against pathological dash counts at extreme zooms (period << segment length).
        if len / period > 4096.0 {
            out.push(vec![a, b]);
            continue;
        }
        let mut t = 0.0;
        while len - t > left {
            let next_t = t + left;
            if left > 0.0 && next_t <= t {
                break;
            }
            t = next_t;
            let p = [
                a[0] + (b[0] - a[0]) * t / len,
                a[1] + (b[1] - a[1]) * t / len,
            ];
            if on {
                cur.push(p);
                out.push(std::mem::take(&mut cur));
            } else {
                cur = vec![p];
            }
            on = !on;
            k = (k + 1) % pattern.len();
            left = pattern[k];
        }
        left -= len - t;
        if on {
            cur.push(b);
        }
    }
    if on && cur.len() > 1 {
        out.push(cur);
    }
    out
}

fn stroke_open(m: &mut Mesh, pts: &[[f32; 2]], width: f32, color: Rgba, round: bool) {
    let mut p: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for &q in pts {
        if p.last()
            .is_none_or(|l: &[f32; 2]| (l[0] - q[0]).hypot(l[1] - q[1]) > 1e-4)
        {
            p.push(q);
        }
    }
    let hw = width / 2.0;
    if p.len() < 2 {
        // A zero-length dash: a round cap draws a dot, a butt cap nothing (as a canvas does).
        if round && let Some(&c) = p.first() {
            m.regular(c, hw, 8, 0.0, color);
        }
        return;
    }
    let dir = |a: [f32; 2], b: [f32; 2]| {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let n = p.len();
    let mut side = Vec::with_capacity(n * 2);
    for i in 0..n {
        let d0 = if i > 0 {
            dir(p[i - 1], p[i])
        } else {
            dir(p[0], p[1])
        };
        let d1 = if i + 1 < n { dir(p[i], p[i + 1]) } else { d0 };
        let (n0, n1) = ([-d0[1], d0[0]], [-d1[1], d1[0]]);
        let mut nm = [n0[0] + n1[0], n0[1] + n1[1]];
        let l = nm[0].hypot(nm[1]);
        let scale = if l < 1e-4 {
            nm = n0;
            1.0
        } else {
            nm = [nm[0] / l, nm[1] / l];
            (1.0 / (nm[0] * n0[0] + nm[1] * n0[1]).max(0.5)).min(2.0)
        };
        let o = [nm[0] * hw * scale, nm[1] * hw * scale];
        side.push([p[i][0] + o[0], p[i][1] + o[1]]);
        side.push([p[i][0] - o[0], p[i][1] - o[1]]);
    }
    let base = m.vertices.len() as u32;
    for &pos in &side {
        m.vertices.push(crate::scene::Vertex {
            pos,
            color,
            uv: [0.0; 2],
            style: m.style,
        });
    }
    for i in 0..n as u32 - 1 {
        let (a, b, c, d) = (
            base + 2 * i,
            base + 2 * i + 1,
            base + 2 * i + 2,
            base + 2 * i + 3,
        );
        m.indices.extend([a, b, d, a, d, c]);
    }
    if round {
        let d_start = dir(p[1], p[0]);
        let d_end = dir(p[n - 2], p[n - 1]);
        cap(m, p[0], d_start, hw, color);
        cap(m, p[n - 1], d_end, hw, color);
    }
}

/// A half disc of radius `r` at `c` bulging toward `d`.
fn cap(m: &mut Mesh, c: [f32; 2], d: [f32; 2], r: f32, color: Rgba) {
    const STEPS: usize = 6;
    let a0 = d[1].atan2(d[0]) - std::f32::consts::FRAC_PI_2;
    let mut pts = [c; STEPS + 2];
    for i in 0..=STEPS {
        let a = a0 + std::f32::consts::PI * i as f32 / STEPS as f32;
        let (s, co) = a.sin_cos();
        pts[i + 1] = [c[0] + r * co, c[1] + r * s];
    }
    m.polygon(&pts, color);
}

/// `roman` in `app/src/brand/roman.ts`.
pub fn roman(n: i32) -> String {
    const ROMAN: [&str; 12] = [
        "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
    ];
    usize::try_from(n - 1)
        .ok()
        .and_then(|i| ROMAN.get(i))
        .map_or_else(|| n.to_string(), |s| s.to_string())
}

/// A turn roundel (`drawRoute`'s turn markers), centred on the origin.
fn paint_roundel(
    faces: Option<&Faces>,
    turn: i32,
    attack: bool,
    confirm: bool,
    dpr: f64,
) -> Painted {
    let color = if attack { inks::ATTACK } else { inks::ROUTE };
    let mut pen = Pen::new(-19.0, -19.0, 19.0, 19.0, dpr);
    let text_ink = if confirm {
        // Touch tap-1 destination: an inverted roundel and a tap-again ring (held still).
        let breath = 0.4;
        pen.stroke(
            ink::circle(0.0, 0.0, 15.0 + breath * 3.0),
            color.alpha(0.48 - breath as f32 * 0.2),
            1.8,
        );
        pen.fill(ink::circle(0.0, 0.0, 12.5), color);
        pen.stroke(ink::circle(0.0, 0.0, 12.5), inks::MARKER_FILL, 1.6);
        inks::MARKER_FILL
    } else {
        pen.fill(ink::circle(0.0, 0.0, 11.0), inks::MARKER_FILL);
        pen.stroke(ink::circle(0.0, 0.0, 11.0), color, 1.4);
        pen.stroke(ink::circle(0.0, 0.0, 8.0), color, 0.6);
        color
    };
    if let Some(f) = faces {
        pen.text(
            &f.display,
            &roman(turn),
            0.0,
            1.0,
            13.0,
            Align::Center,
            Baseline::Middle,
            text_ink,
            None,
        );
    }
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

/// Geometry of the advisor's ring in CSS px: `(circumradius, line_width, halo_spread)`.
///
/// The solid gilt stroke is placed outside both the selection hex's white halo (`0.97` hex + selection halo) and the
/// Settle lens's top-three outline (`0.93` hex + paper outline), with 1 CSS px of clearance so anti-aliased fringes
/// never cover either mark at any zoom or DPR.
fn advisor_ring_geometry(hex_px: f64) -> (f64, f64, f64) {
    // Big and unmissable at close zoom (~6 px, matching the web), thinning down to 1.5 px at far zoom.
    let line = (hex_px * 0.14).clamp(1.5, 6.0);
    // Graduated outer halo extending strictly outside the solid line, scaled with the hex.
    let spread = line * 1.1;
    let half_sqrt3 = 3.0_f64.sqrt() * 0.5;
    let sel_halo = (hex_px * 0.2).clamp(3.0, 6.0);
    let sel_hex_outer = hex_px * 0.97 * half_sqrt3 + sel_halo * 0.5;
    let sel_circle_outer = hex_px * (24.0 / 27.0) * 0.92 + 1.5 + (sel_halo * 0.5 + 1.6) * 0.5;
    let settle_outer_apothem = hex_px * 0.93 * half_sqrt3 + (lens::PEN_LINE as f64 + 2.4) * 0.5;
    let inner_apothem = sel_hex_outer
        .max(sel_circle_outer)
        .max(settle_outer_apothem)
        + 1.0;
    let r = (inner_apothem + line * 0.5) / half_sqrt3;
    (r, line, spread)
}

/// The advisor's ring on a tile: a gilt hex just outside the tile with a soft graduated outer gilt halo, the web's
/// `.advisor-ring.map-target` at rest (the web's pulse is left out: the map redraws only on change). Both the solid
/// gilt line and its outer halo stay strictly outside the selection's white hex stroke and the Settle lens's
/// top-three outline at every zoom, and both line and halo thin smoothly at far zoom.
fn paint_advisor_ring(hex_px: f64, dpr: f64) -> Painted {
    let (r, line, spread) = advisor_ring_geometry(hex_px);
    // Outermost halo corner sits at `r + (line * 0.5 + spread) * (1/sqrt(3) + 0.5)`; pad well past that so neither
    // the solid stroke nor the outer halo ever clips against the pixmap edges at any zoom or DPR.
    let reach = r + (line * 0.5 + spread) * 1.2 + 3.0;
    let mut pen = Pen::new(-reach, -reach, reach, reach, dpr);
    let ring = |radius: f64| -> Vec<(f64, f64)> {
        (0..6)
            .map(|k| {
                let d = geom::corner_dir(k);
                (d[0] as f64 * radius, d[1] as f64 * radius)
            })
            .collect()
    };
    let inv_sqrt3 = 1.0 / 3.0_f64.sqrt();
    // Each halo band is stroked with width `w` at circumradius `r + w / sqrt(3)` so its inner edge sits right on the
    // solid line's centerline `r` (covered by the opaque gilt stroke on top), never extending inward into the tile.
    for &(frac, alpha) in &[(1.0, 0.10), (0.6, 0.16), (0.25, 0.24)] {
        let w = line * 0.5 + spread * frac;
        let pts = ring(r + w * inv_sqrt3);
        pen.stroke_dashed(
            ink::polygon(&pts),
            inks::GILT.alpha(alpha),
            w,
            None,
            LineJoin::Round,
            LineCap::Butt,
        );
    }
    let pts = ring(r);
    pen.stroke_dashed(
        ink::polygon(&pts),
        inks::GILT,
        line,
        None,
        LineJoin::Round,
        LineCap::Butt,
    );
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

/// The selection mark (`drawSelection` with the breath at rest, no orbit and no burst), centred on the origin.
fn paint_selection(hex_px: f64, dpr: f64) -> Painted {
    let r = hex_px * (24.0 / 27.0) * 0.92;
    let ring_r = r + 1.5;
    let halo = (hex_px * 0.2).clamp(3.0, 6.0);
    let line = halo * 0.5;
    let pulse = 0.5f32;
    let reach = hex_px * 0.97 + halo + 2.0;
    let mut pen = Pen::new(-reach, -reach, reach, reach, dpr);
    let hex: Vec<(f64, f64)> = (0..6)
        .map(|k| {
            let d = geom::corner_dir(k);
            (d[0] as f64 * hex_px * 0.97, d[1] as f64 * hex_px * 0.97)
        })
        .collect();
    fn round(pen: &mut Pen, path: Option<tiny_skia::Path>, ink: Ink, w: f64) {
        pen.stroke_dashed(path, ink, w, None, LineJoin::Round, LineCap::Butt)
    }
    pen.fill(
        ink::polygon(&hex),
        inks::SELECT_INK.alpha(0.09 + 0.11 * pulse),
    );
    round(
        &mut pen,
        ink::polygon(&hex),
        inks::SELECT_HALO.alpha(0.9),
        halo,
    );
    round(
        &mut pen,
        ink::polygon(&hex),
        inks::SELECT_INK.alpha(0.82 + 0.18 * pulse),
        line,
    );
    round(
        &mut pen,
        ink::circle(0.0, 0.0, ring_r),
        inks::SELECT_HALO.alpha(0.85),
        line + 1.6,
    );
    round(
        &mut pen,
        ink::circle(0.0, 0.0, ring_r),
        inks::SELECT_INK.alpha(0.92),
        line,
    );
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hovered tile is outlined; a select ring in the player's colour is drawn over it when a click selects.
    #[test]
    fn the_hover_is_outlined_and_ringed_when_a_click_selects() {
        let mut o = Overlay::new(None, 2.0);
        let (bare, _) = o.build(2.0);
        let hex = Hex::from_offset(4, 4);
        o.set(Marks {
            hover: Some(HoverMark { hex, select: None }),
            ..Marks::default()
        });
        let (outlined, _) = o.build(2.0);
        assert_eq!(outlined.vertices.len(), bare.vertices.len() + 6 * 4);
        o.set(Marks {
            hover: Some(HoverMark {
                hex,
                select: Some([1, 2, 3, 255]),
            }),
            ..Marks::default()
        });
        let (ringed, _) = o.build(2.0);
        assert!(ringed.vertices.len() > outlined.vertices.len());
        assert!(ringed.vertices.iter().any(|v| v.color == [1, 2, 3, 255]));
    }

    /// A base's rings and an aim's candidates all draw into the mesh, more for more of them.
    #[test]
    fn air_marks_draw_rings_and_candidates() {
        let mut o = Overlay::new(None, 2.0);
        let (marked, _) = o.build(2.0);
        let base = Hex::from_offset(8, 8);
        let ring = |radius, guard| AirRingMark { radius, guard };
        let air = AirMarks {
            center: base,
            size: (24, 24),
            rings: vec![ring(8, false), ring(5, true)],
            candidates: vec![Hex::from_offset(10, 8), Hex::from_offset(12, 9)],
            hot: Some(Hex::from_offset(10, 8)),
            attack: true,
            colour: [10, 20, 30, 255],
            labels: Vec::new(),
            raised: false,
        };
        o.set(Marks {
            air: Some(air.clone()),
            ..Marks::default()
        });
        let (ringed, _) = o.build(2.0);
        assert!(ringed.vertices.len() > marked.vertices.len());
        // The rings are the edge of every tile within their radius: one closed loop each.
        let size = (24, 24);
        assert_eq!(boundary(&hexes_within(base, 4, size)).len(), 1);
        assert_eq!(hexes_within(base, 4, size).len(), 61);
        // Near the map's edge the ring follows the edge.
        let corner = hexes_within(Hex::from_offset(1, 1), 4, size);
        assert!(corner.len() < 61 && corner.contains(&Hex::from_offset(0, 0)));
        assert!(corner.iter().all(|h| {
            let (c, r) = h.to_offset();
            c >= 0 && r >= 0
        }));
        assert_eq!(boundary(&corner).len(), 1);
    }

    /// The tile pickers draw their tiles into the mesh, a purchase dimming the rest of the map, and a tile waiting for
    /// its second tap wears the confirm mark; air orders' targets wear their reticles.
    #[test]
    fn pickers_draw_their_tiles_and_the_confirm_mark() {
        let mut o = Overlay::new(None, 2.0);
        let (bare, _) = o.build(2.0);
        let colour = [10, 20, 30, 255];
        let improve = ImproveMarks {
            candidates: vec![Hex::from_offset(3, 3), Hex::from_offset(4, 3)],
            building: vec![Hex::from_offset(5, 3)],
            sites: vec![Hex::from_offset(6, 3)],
            hover: None,
            pick: Some(Hex::from_offset(3, 3)),
        };
        o.set(Marks {
            pickers: Some(Pickers {
                colour,
                size: (12, 10),
                improve: Some(improve),
                ..Pickers::default()
            }),
            ..Marks::default()
        });
        let (improving, quads) = o.build(2.0);
        assert!(improving.vertices.len() > bare.vertices.len());
        assert!(quads.is_empty());
        let wonder = PlaceMarks {
            candidates: vec![Hex::from_offset(3, 3), Hex::from_offset(4, 3)],
            hover: Some(Hex::from_offset(4, 3)),
            ..PlaceMarks::default()
        };
        let place = |p: PlaceMarks| Marks {
            pickers: Some(Pickers {
                colour,
                size: (12, 10),
                place: Some(p),
                ..Pickers::default()
            }),
            ..Marks::default()
        };
        o.set(place(wonder.clone()));
        let (lit, _) = o.build(2.0);
        // The hovered tile's mark is drawn over the units and banners.
        let (over, _) = o.top().expect("built");
        assert!(!over.vertices.is_empty());
        o.set(place(PlaceMarks {
            hover: None,
            ..wonder.clone()
        }));
        let (unlit, _) = o.build(2.0);
        assert_eq!(unlit.vertices.len(), lit.vertices.len());
        assert!(o.top().expect("built").0.vertices.is_empty());
        // Buying a tile dims every other tile of the map: far more to draw.
        let price = |q, affordable| PriceMark {
            tile: Hex::from_offset(q, 3),
            price: 40,
            affordable,
        };
        o.set(place(PlaceMarks {
            prices: Some(vec![price(3, true), price(4, false)]),
            ..wonder.clone()
        }));
        let (buying, _) = o.build(2.0);
        assert!(buying.vertices.len() > lit.vertices.len() + 12 * 10 * 4);
        // The phone's previewed tile: one painted mark, over the tile.
        o.set(place(PlaceMarks {
            mark: Some(ConfirmMark {
                tile: Hex::from_offset(4, 3),
                ok: true,
            }),
            hover: None,
            ..wonder
        }));
        let (_, under) = o.build(2.0);
        assert!(under.is_empty());
        let (_, quads) = o.top().expect("built");
        assert_eq!(quads.len(), 1);
        let [x, y] = geom::hex_center(Hex::from_offset(4, 3));
        let r = quads[0].rect;
        assert!(r[0] < x && x < r[2] && r[1] < y && y < r[3]);
        // A strike's reticle and a recon's ring.
        o.set(Marks {
            air_targets: vec![
                AirTarget {
                    hex: Hex::from_offset(5, 5),
                    strike: true,
                },
                AirTarget {
                    hex: Hex::from_offset(7, 5),
                    strike: false,
                },
            ],
            ..Marks::default()
        });
        let (aimed, _) = o.build(2.0);
        assert_eq!(aimed.vertices.len(), bare.vertices.len());
        assert!(!o.top().expect("built").0.vertices.is_empty());
    }

    fn test_art() -> TerrainArt {
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
        TerrainArt::load(&dir).expect("terrain art")
    }

    /// A lit picker tile or an air target picks on a click, so nothing there is offered for selection.
    #[test]
    fn a_lit_picker_tile_picks() {
        let (lit, other) = (Hex::from_offset(3, 3), Hex::from_offset(6, 6));
        let mut marks = Marks {
            pickers: Some(Pickers {
                place: Some(PlaceMarks {
                    candidates: vec![lit],
                    ..PlaceMarks::default()
                }),
                ..Pickers::default()
            }),
            ..Marks::default()
        };
        assert!(marks.picks(lit) && !marks.picks(other));
        marks.pickers = None;
        assert!(!marks.picks(lit));
        marks.air = Some(AirMarks {
            center: other,
            size: (12, 10),
            rings: Vec::new(),
            labels: Vec::new(),
            candidates: vec![lit],
            hot: None,
            attack: true,
            colour: [0, 0, 0, 255],
            raised: true,
        });
        assert!(marks.picks(lit) && !marks.picks(other));
        // The hover cards keep clear of every tile that picks.
        marks.pickers = Some(Pickers {
            improve: Some(ImproveMarks {
                candidates: vec![other],
                ..ImproveMarks::default()
            }),
            ..Pickers::default()
        });
        assert_eq!(
            marks.pick_tiles().copied().collect::<Vec<_>>(),
            [other, lit]
        );
    }

    /// A ring with no clear bearing on screen: its label sits beside the ring, never in a far corner. The base is off
    /// the top right, its ring arcs across the screen, and the ribbon covers the top: `clearSpot`'s clamp toward the
    /// first bearing stood it just under the ribbon in the top-right corner, 150 px off the ring.
    #[test]
    fn ring_label_with_no_clear_bearing_sits_by_its_ring_not_a_corner() {
        let screen = |x: f32, y: f32| (x as f64, y as f64);
        let bounds = (1000.0, 600.0);
        let ribbon = (0.0, 0.0, 1000.0, 80.0);
        let centre = [1500.0, -400.0];
        let tile = 3f64.sqrt() * HEX_SIZE as f64;
        let ring = 14.5 * tile;
        let (x, y) = label_spot(0, 14, centre, 140.0, bounds, &[ribbon], &screen).expect("a spot");
        let off = ((x - 1500.0).hypot(y + 400.0) - ring).abs();
        assert!(off < tile, "({x}, {y}) is {off} px off its ring");
        let corner = [(0.0, 0.0), (1000.0, 0.0), (0.0, 600.0), (1000.0, 600.0)]
            .iter()
            .any(|&(cx, cy): &(f64, f64)| (x - cx).abs() < 150.0 && (y - cy).abs() < 150.0);
        assert!(!corner, "({x}, {y}) is in a corner");
    }

    /// At 1000x600 with the page's real panels (the top bar, the purchase panel, and the seat bar's drawn children: the
    /// ribbon and This Turn, not its whole column), a base in the open map gets both its rings' labels beside their
    /// rings, below the top strip (UI review of #2702).
    #[test]
    fn ring_labels_find_room_beside_the_real_1000x600_panels() {
        // At zoom 0.75, the base at (470, 400) on screen.
        let screen = |x: f32, y: f32| (x as f64 * 0.75, y as f64 * 0.75);
        let bounds = (1000.0, 600.0);
        let tile = 3f64.sqrt() * HEX_SIZE as f64 * 0.75;
        let centre = [470.0f32 / 0.75, 400.0 / 0.75];
        // Measured on the hosted build (`app/e2e-hosted/rustmap.spec.ts`), CSS px from the map's top left.
        let mut occupied: Vec<CssRect> = vec![
            (0.0, 0.0, 1000.0, 52.0),
            (486.0, 62.0, 498.0, 243.0),
            (704.0, 313.0, 280.0, 277.0),
            (16.0, 72.0, 320.0, 185.0),
            (434.0, 364.0, 72.0, 72.0),
        ];
        for (i, (radius, w)) in [(8, 150.0), (5, 220.0)].into_iter().enumerate() {
            let (x, y) = label_spot(i, radius, centre, w, bounds, &occupied, &screen)
                .unwrap_or_else(|| panic!("ring {radius} gets a label"));
            let ring = (radius as f64 + 0.5) * tile;
            let off = ((x - 470.0).hypot(y - 400.0) - ring).abs();
            assert!(
                off <= tile,
                "ring {radius}: ({x}, {y}) is {off} px off its ring"
            );
            assert!(y > 80.0, "ring {radius}: ({x}, {y}) is in the top strip");
            occupied.push((x - w / 2.0 - 3.0, y - 12.0, w + 6.0, 24.0));
        }
    }

    /// Wherever the base and whatever covers the screen, the label is no farther from its ring than a tile beyond the
    /// clear spot nearest the ring (found by a fine scan of the screen), so it never ends far off in a corner.
    #[test]
    fn ring_label_takes_a_clear_spot_near_its_ring() {
        let screen = |x: f32, y: f32| (x as f64, y as f64);
        let (w, h) = (130.0, 18.0);
        let tile = 3f64.sqrt() * HEX_SIZE as f64;
        let covers: [&[CssRect]; 3] = [
            &[],
            &[(0.0, 0.0, 1000.0, 80.0), (0.0, 80.0, 260.0, 520.0)],
            &[
                (0.0, 0.0, 1000.0, 60.0),
                (700.0, 420.0, 300.0, 180.0),
                (300.0, 200.0, 300.0, 160.0),
            ],
        ];
        for bounds in [(1000.0, 600.0), (390.0, 844.0)] {
            for occupied in covers {
                for cx in (-600..=1600).step_by(275) {
                    for cy in (-600..=1400).step_by(250) {
                        for radius in [2, 5, 9, 14] {
                            let centre = [cx as f32, cy as f32];
                            let ring = (radius as f64 + 0.5) * tile;
                            let off = |x: f64, y: f64| {
                                ((x - cx as f64).hypot(y - cy as f64) - ring).abs()
                            };
                            let mut nearest = f64::INFINITY;
                            let mut x = w / 2.0 + 4.0;
                            while x <= bounds.0 - w / 2.0 - 4.0 {
                                let mut y = 14.0;
                                while y <= bounds.1 - 14.0 {
                                    if !occupied.iter().any(|b| overlaps(x, y, w, h, b)) {
                                        nearest = nearest.min(off(x, y));
                                    }
                                    y += 6.0;
                                }
                                x += 6.0;
                            }
                            let spot = label_spot(0, radius, centre, w, bounds, occupied, &screen);
                            let Some((x, y)) = spot else {
                                assert!(nearest.is_infinite(), "no spot, but one is clear");
                                continue;
                            };
                            assert!(!occupied.iter().any(|b| overlaps(x, y, w, h, b)));
                            assert!(
                                off(x, y) <= nearest + tile + 6.0,
                                "base {centre:?} r{radius} on {bounds:?}: ({x}, {y}) is {} off its ring, the nearest clear spot {nearest}",
                                off(x, y)
                            );
                        }
                    }
                }
            }
        }
    }

    /// The air rings' labels stay on screen and clear of the banners: one whose bearing would sit on a banner moves.
    #[test]
    fn ring_labels_stay_on_screen_and_clear_of_banners() {
        let mut o = Overlay::new(Some(Arc::new(test_art())), 1.0);
        let center = Hex::from_offset(10, 10);
        o.set(Marks {
            air: Some(AirMarks {
                center,
                size: (40, 30),
                rings: vec![AirRingMark {
                    radius: 3,
                    guard: false,
                }],
                labels: vec!["Bomber strikes 3 tiles".into()],
                colour: [10, 20, 30, 255],
                candidates: Vec::new(),
                hot: None,
                attack: false,
                raised: true,
            }),
            ..Marks::default()
        });
        let c = geom::hex_center(center);
        let camera = Camera {
            center: c,
            zoom: 1.0,
        };
        let (w, h) = (1000.0, 600.0);
        let rect = |q: &SpriteQuad| {
            let a = camera.world_to_screen(q.rect[0], q.rect[1], w, h);
            let b = camera.world_to_screen(q.rect[2], q.rect[3], w, h);
            (
                a[0] as f64,
                a[1] as f64,
                (b[0] - a[0]) as f64,
                (b[1] - a[1]) as f64,
            )
        };
        let free = o.ring_labels(&camera, w, h, &[]);
        assert_eq!(free.len(), 1);
        let first = rect(&free[0]);
        // A banner over the label's first spot: it moves off it.
        let banner = (first.0 - 4.0, first.1 - 4.0, first.2 + 8.0, first.3 + 8.0);
        let moved = rect(&o.ring_labels(&camera, w, h, &[banner])[0]);
        let apart = moved.0 >= banner.0 + banner.2
            || moved.0 + moved.2 <= banner.0
            || moved.1 >= banner.1 + banner.3
            || moved.1 + moved.3 <= banner.1;
        assert!(apart, "{moved:?} on {banner:?}");
        // The base near the screen's corner: the label stays on screen.
        let corner = Camera {
            center: [c[0] + 480.0, c[1] + 280.0],
            zoom: 1.0,
        };
        let q = &o.ring_labels(&corner, w, h, &[])[0];
        let a = corner.world_to_screen(q.rect[0], q.rect[1], w, h);
        let b = corner.world_to_screen(q.rect[2], q.rect[3], w, h);
        assert!(
            a[0] >= 0.0 && a[1] >= 0.0 && b[0] <= w && b[1] <= h,
            "{a:?} {b:?}"
        );
    }

    #[test]
    fn dashes_split_a_line_into_its_pieces() {
        let pieces = dashes(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], &[6.0, 4.0]);
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0], vec![[0.0, 0.0], [6.0, 0.0]]);
        // The second dash turns the corner.
        assert_eq!(pieces[1], vec![[10.0, 0.0], [10.0, 6.0]]);
    }

    #[test]
    fn the_edge_of_one_tile_is_one_closed_ring() {
        let lines = boundary(&[Hex::from_offset(3, 3)]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 7);
        let (a, b) = (lines[0][0], lines[0][6]);
        assert!((a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3);
        // Two neighbours share no edge.
        let two = boundary(&[Hex::from_offset(3, 3), Hex::from_offset(4, 3)]);
        let edges: usize = two.iter().map(|l| l.len() - 1).sum();
        assert_eq!(edges, 10);
    }

    #[test]
    fn marks_change_only_when_they_differ() {
        let mut o = Overlay::new(None, 2.0);
        let cam = Camera {
            center: [0.0, 0.0],
            zoom: 2.0,
        };
        assert!(o.frame(&cam).is_some(), "the first frame builds");
        assert!(o.frame(&cam).is_none(), "nothing changed");
        let marks = Marks {
            selected: Some(Hex::from_offset(2, 2)),
            ..Marks::default()
        };
        assert!(o.set(marks.clone()));
        assert!(!o.set(marks), "the same marks again");
        let (_, quads) = o.frame(&cam).expect("rebuilt");
        assert_eq!(quads.len(), 1);
        assert!(o.frame(&cam).is_none());
        let zoomed = Camera { zoom: 2.5, ..cam };
        assert!(o.frame(&zoomed).is_some(), "a new zoom rebuilds");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(13), "13");
    }

    #[test]
    fn the_advisor_ring_is_drawn_over_the_selection() {
        let mut o = Overlay::new(None, 2.0);
        let at = Hex::from_offset(3, 2);
        o.set(Marks {
            selected: Some(at),
            advisor: Some(at),
            ..Marks::default()
        });
        let (_, quads) = o.build(2.0);
        assert_eq!(quads.len(), 2);
        let ring = &quads[1];
        // Gilt, and wider than the tile: it reads around a unit or city standing there.
        let c = geom::hex_center(at);
        assert!(ring.rect[0] < c[0] - HEX_SIZE && ring.rect[2] > c[0] + HEX_SIZE);
        let gilt = ring
            .pixels
            .pixels()
            .iter()
            .filter(|p| p.alpha() == 255)
            .count();
        assert!(gilt > 100, "a solid gilt line ({gilt} opaque pixels)");
    }

    #[test]
    fn advisor_ring_halo_stays_outside_the_line() {
        let hex_px = 36.0;
        let dpr = 2.0;
        let p = paint_advisor_ring(hex_px, dpr);
        let alpha_at = |x_css: f64| -> u8 {
            let px = (x_css * dpr + p.origin.0).round() as u32;
            let py = p.origin.1.round() as u32;
            p.pixels.pixel(px, py).expect("in bounds").alpha()
        };
        let half_sqrt3 = 3.0_f64.sqrt() * 0.5;
        let apothem = hex_px * half_sqrt3;
        let (r, line, _) = advisor_ring_geometry(hex_px);
        let ring_apothem = r * half_sqrt3;
        // Settle's top-three ink ring (0.93 * hex) and the selection's white hex (0.97 * hex) must stay completely
        // clear of both the solid gilt line and the halo.
        assert_eq!(
            alpha_at(apothem * 0.93),
            0,
            "Settle top-three ink ring must have no inward halo"
        );
        assert_eq!(
            alpha_at(apothem * 0.97),
            0,
            "selection white hex must have no inward halo"
        );
        // The solid gilt line sits at `ring_apothem`.
        assert_eq!(
            alpha_at(ring_apothem),
            255,
            "solid gilt line at computed ring apothem"
        );
        // Outside the solid line (ring_apothem + line / 2), a soft graduated outer halo fades outward.
        let outer_edge = ring_apothem + line * 0.5;
        let near = alpha_at(outer_edge + 1.0);
        let far = alpha_at(outer_edge + line * 0.85);
        assert!(
            near > 0 && near < 255,
            "near outer halo should be translucent, got {near}"
        );
        assert!(
            far > 0 && far < near,
            "outer halo should fade outward (near={near}, far={far})"
        );
    }

    #[test]
    fn advisor_ring_clears_selection_and_settle_rings_without_clipping() {
        let at = Hex::from_offset(8, 15);
        let c = geom::hex_center(at);
        let half_sqrt3 = 3.0_f64.sqrt() * 0.5;

        let sample_quad = |q: &SpriteQuad, wx: f32, wy: f32| -> tiny_skia::PremultipliedColorU8 {
            let w = q.pixels.width() as f32;
            let h = q.pixels.height() as f32;
            let u = (wx - q.rect[0]) / (q.rect[2] - q.rect[0]);
            let v = (wy - q.rect[1]) / (q.rect[3] - q.rect[1]);
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                return tiny_skia::PremultipliedColorU8::TRANSPARENT;
            }
            let px = (u * w).floor().clamp(0.0, w - 1.0) as u32;
            let py = (v * h).floor().clamp(0.0, h - 1.0) as u32;
            q.pixels.pixel(px, py).expect("in bounds")
        };

        let assert_no_pixmap_clipping = |pm: &Pixmap, label: &str| {
            let (w, h) = (pm.width(), pm.height());
            for x in 0..w {
                assert_eq!(pm.pixel(x, 0).unwrap().alpha(), 0, "{label}: top clipped");
                assert_eq!(
                    pm.pixel(x, h - 1).unwrap().alpha(),
                    0,
                    "{label}: bottom clipped"
                );
            }
            for y in 0..h {
                assert_eq!(pm.pixel(0, y).unwrap().alpha(), 0, "{label}: left clipped");
                assert_eq!(
                    pm.pixel(w - 1, y).unwrap().alpha(),
                    0,
                    "{label}: right clipped"
                );
            }
        };

        for dpr in [2.0_f64, 3.0_f64] {
            for css_zoom in [0.35_f64, 0.5, 0.9, 1.5, 2.0] {
                let zoom = (css_zoom * dpr) as f32;
                let hex_px = HEX_SIZE as f64 * zoom as f64 / dpr;
                let k = (dpr / zoom as f64) as f32;
                let tag = format!("dpr={dpr} css_zoom={css_zoom}");

                // 1. Overlapping selection + advisor quads on the same hex (e.g. "Tap Bern again.").
                let mut o = Overlay::new(None, dpr);
                o.set(Marks {
                    selected: Some(at),
                    advisor: Some(at),
                    ..Marks::default()
                });
                let (_, quads) = o.build(zoom);
                assert_eq!(quads.len(), 2, "{tag}: expected selection + advisor quads");
                let sel = &quads[0];
                let adv = &quads[1];
                assert_no_pixmap_clipping(&adv.pixels, &tag);

                // Every pixel painted by the selection quad (white halo + ink line + inner ring) must have zero
                // gilt alpha in the overlapping advisor quad.
                let mut sel_pixels = 0usize;
                for py in 0..sel.pixels.height() {
                    let wy = sel.rect[1]
                        + ((py as f32 + 0.5) / sel.pixels.height() as f32)
                            * (sel.rect[3] - sel.rect[1]);
                    for px in 0..sel.pixels.width() {
                        if sel.pixels.pixel(px, py).unwrap().alpha() == 0 {
                            continue;
                        }
                        sel_pixels += 1;
                        let wx = sel.rect[0]
                            + ((px as f32 + 0.5) / sel.pixels.width() as f32)
                                * (sel.rect[2] - sel.rect[0]);
                        let adv_a = sample_quad(adv, wx, wy).alpha();
                        assert_eq!(
                            adv_a, 0,
                            "{tag}: advisor ring overlaps selection pixel ({px},{py}) with alpha={adv_a}"
                        );
                    }
                }
                assert!(sel_pixels > 50, "{tag}: selection quad should be non-empty");

                // Along the center row, verify the solid gilt stroke sits cleanly outside the white selection
                // stroke, with the graduated outer halo strictly outside the solid gilt stroke.
                let (r, line, _) = advisor_ring_geometry(hex_px);
                let ring_apothem_world = (r * half_sqrt3) as f32 * k;
                let line_half_world = (line * 0.5) as f32 * k;
                assert_eq!(
                    sample_quad(adv, c[0] + ring_apothem_world, c[1]).alpha(),
                    255,
                    "{tag}: solid gilt stroke should be opaque at its centerline"
                );
                let near_halo = sample_quad(
                    adv,
                    c[0] + ring_apothem_world + line_half_world + 0.8 * k,
                    c[1],
                )
                .alpha();
                let far_halo = sample_quad(
                    adv,
                    c[0] + ring_apothem_world + line_half_world + (line * 0.85) as f32 * k,
                    c[1],
                )
                .alpha();
                assert!(
                    near_halo > 0 && near_halo < 255,
                    "{tag}: near outer halo should be translucent, got {near_halo}"
                );
                assert!(
                    far_halo > 0 && far_halo < near_halo,
                    "{tag}: outer halo should fade outward (near={near_halo}, far={far_halo})"
                );

                // 2. Overlapping Settle 0.93 top-three outline + advisor quad on the same hex.
                let mut o_settle = Overlay::new(None, dpr);
                o_settle.set(Marks {
                    settle: vec![SettleMark {
                        hex: at,
                        band: legatum_core::settlement::SiteBand::Exceptional,
                        rank: Some(1),
                        faded: false,
                        colonia: false,
                    }],
                    advisor: Some(at),
                    ..Marks::default()
                });
                let (mesh, s_quads) = o_settle.build(zoom);
                assert_eq!(
                    s_quads.len(),
                    2,
                    "{tag}: expected Settle badge + advisor quad"
                );
                let s_adv = &s_quads[1];
                assert_no_pixmap_clipping(&s_adv.pixels, &format!("{tag} settle"));

                // Measure the actual Settle 0.93 paper outline's outer apothem from the built mesh (for a pointy-top
                // hex, the rightmost mesh vertex lies on the right flat edge) and confirm zero gilt alpha anywhere
                // inside or on that stroke.
                let settle_outer_world =
                    HEX_SIZE * 0.93 * half_sqrt3 as f32 + (lens::PEN_LINE + 2.4) * 0.5 * k;
                let mesh_right_on_row = mesh
                    .vertices
                    .iter()
                    .map(|v| v.pos[0] - c[0])
                    .fold(0.0_f32, f32::max);
                assert!(
                    (mesh_right_on_row - settle_outer_world).abs() < 0.25 * k,
                    "{tag}: expected Settle paper outline outer edge near {settle_outer_world}, got {mesh_right_on_row}"
                );
                let steps = (settle_outer_world * zoom).ceil() as i32;
                for step in 0..=steps {
                    let wx = c[0] + step as f32 / zoom;
                    let a = sample_quad(s_adv, wx, c[1]).alpha();
                    assert_eq!(
                        a, 0,
                        "{tag}: advisor ring overlaps Settle 0.93 top-three outline at +{step} dev px (alpha={a})"
                    );
                }
            }
        }
    }

    #[test]
    fn advisor_ring_thins_at_far_zoom() {
        let dpr = 2.0;
        let measure_band = |hex_px: f64| -> (f64, f64) {
            let p = paint_advisor_ring(hex_px, dpr);
            let py = p.origin.1.round() as u32;
            let cx = p.origin.0.round() as u32;
            let mut opaque = 0usize;
            let mut non_zero = 0usize;
            for px in cx..p.pixels.width() {
                let a = p.pixels.pixel(px, py).unwrap().alpha();
                if a == 255 {
                    opaque += 1;
                }
                if a > 0 {
                    non_zero += 1;
                }
            }
            (opaque as f64 / dpr, non_zero as f64 / dpr)
        };
        let (far_solid, far_total) = measure_band(10.0);
        let (close_solid, close_total) = measure_band(40.0);
        assert!(
            far_solid <= 2.2,
            "far-zoom solid line should thin toward 1.5 px floor, got {far_solid:.2} px"
        );
        assert!(
            far_total < 4.5,
            "far-zoom total ring + outer halo should scale with hex, got {far_total:.2} px"
        );
        assert!(
            close_solid > far_solid * 2.0 && close_total > far_total * 2.0,
            "ring should scale down at far zoom: far=({far_solid:.2}, {far_total:.2}), close=({close_solid:.2}, {close_total:.2})"
        );
    }
}
