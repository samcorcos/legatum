//! The map's dynamic pieces, drawn as the web map draws them over its land: units (the painted miniatures zoomed
//! in, the class roundels zoomed out) and city banners (the lettered banners zoomed in, the seals and names zoomed
//! out), and the bonus on a natural wonder ([`wonders`]). A port of the unit and banner parts of `app/src/map/render.ts` `draw` and of `app/src/map/sprites.ts`.
//!
//! Each piece is painted on the CPU once (tiny-skia, at the device pixel ratio, as the web paints its cached sprite
//! canvases) and shown by the GPU as a textured square ([`crate::gpu::MapRenderer::set_sprites`]). Pieces keep the
//! web's screen sizes, so they are laid out again for every camera ([`layout`]), cheaply; a piece at a new size is
//! painted ahead of the land ([`crate::work::spawn_first`]), and until it is back its last painting stands
//! in, scaled (`family`, else `kin`). The pieces around a turn's fights are asked for before the camera goes there ([`Pieces::warm`]).
//!
//! Selection, reach, routes, pending orders and a queued shot's outline are `crate::overlay`'s. Not drawn yet: the
//! attack preview and the target mark under the pointer; plain moves and idle animation; the siege ring's
//! breathing; veteran name ribbons; Rome's Colonia and Egypt's tomb seals; the Yam station badge. A zoomed-in banner
//! fades over a unit behind it by what is in hand ([`Focus`], `bannerUnitOverlapAlpha`): on a touch screen only over the
//! selected unit; with a mouse to 42%, further over the selected or hovered one.

pub mod art;
pub mod banners;
pub mod fx;
pub mod ink;
pub mod layout;
pub mod units;
pub mod wonders;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};

use legatum_client::combat_fx::{CombatPlan, Cue};
use legatum_client::diplomacy::people_hidden;
use legatum_core::types::{Faction, PlayerId};
use legatum_core::view::PlayerView;
use tiny_skia::Pixmap;

pub use art::PieceArt;
pub use fx::PieceFx;
use ink::{Ink, Pen};
use layout::HEX_SIZE;
pub use layout::{CssCamera, Focus, Piece, Placed};

use crate::camera::Camera;
use crate::noise::js_round;
use crate::terrain::art::TerrainArt;

/// Each player's colours on the map, by player id: the faction whose colour it wears (`colorFactions`), its map
/// colour (`mapPlayerColor`) and its ink (`playerInk`).
#[derive(Clone)]
pub struct Seats {
    /// The faction each player plays, and the faction whose colour it wears.
    plays: [Option<Faction>; 256],
    wears: [Option<Faction>; 256],
}

/// `FACTION_PALETTE`: (colour, ink).
fn palette(f: Faction) -> (Ink, Ink) {
    let (c, i) = match f {
        Faction::Sparta => (0xe5534b, 0xcf3d35),
        Faction::Athens => (0x4aa8ff, 0x1b6fb8),
        Faction::Byzantium => (0xa97ff0, 0x7c4fd0),
        Faction::Celts => (0x3fd6a4, 0x168a63),
        Faction::Mongols => (0xf2a63b, 0xc4571a),
        Faction::India => (0xe86fb8, 0xc23f92),
        Faction::Aztecs => (0xb9d24a, 0x6b8a1f),
        Faction::Germany => (0xd8dde3, 0x5f6b7a),
        Faction::Switzerland => (0x1fa3a8, 0x12858c),
        Faction::Egypt => (0x3aa774, 0x1e6549),
        Faction::Rome => (0xb87f67, 0x84462d),
        Faction::Russia => (0x5c70e6, 0x3043b2),
        Faction::Inca => (0xc43b78, 0x8f1f52),
    };
    (Ink::hex(c), Ink::hex(i))
}

impl Seats {
    pub fn of(view: &PlayerView) -> Seats {
        let mut players: Vec<(u8, Faction)> =
            view.players.iter().map(|p| (p.id.0, p.faction)).collect();
        players.sort_by_key(|p| p.0);
        let factions: Vec<Faction> = players.iter().map(|p| p.1).collect();
        let mut free = Faction::ALL.iter().filter(|f| !factions.contains(f));
        let mut seen = Vec::new();
        let mut wears = [None; 256];
        let mut plays = [None; 256];
        for &(id, f) in &players {
            plays[id as usize] = Some(f);
            let wf = if seen.contains(&f) {
                free.next().copied().unwrap_or(f)
            } else {
                seen.push(f);
                f
            };
            wears[id as usize] = Some(wf);
        }
        // An empire not met yet has no people on the map: grey, a "?" for its emblem, generic figures.
        for p in view.players.iter().filter(|p| people_hidden(view, p)) {
            plays[p.id.0 as usize] = None;
            wears[p.id.0 as usize] = None;
        }
        Seats { plays, wears }
    }

    pub fn player_faction(&self, p: PlayerId) -> Option<Faction> {
        self.plays[p.0 as usize]
    }

    /// `mapPlayerColor`: the faction colour mixed 30% toward umber; grey for no seat.
    pub fn color(&self, p: PlayerId) -> Ink {
        match self.wears[p.0 as usize] {
            Some(f) => palette(f).0.mix(ink::atlas::UMBER, 0.3),
            None => Ink::hex(0x888888),
        }
    }

    /// `playerInk`: barbarians brick red, no seat grey.
    pub fn ink(&self, p: PlayerId) -> Ink {
        if p == PlayerId::BARBARIAN {
            return Ink::hex(0xb3261e);
        }
        self.wears[p.0 as usize].map_or(Ink::hex(0x888888), |f| palette(f).1)
    }

    /// `mapPlayerTint`: the map colour mixed toward paper.
    pub fn tint(&self, p: PlayerId, paper: f64) -> Ink {
        self.color(p).mix(ink::atlas::PAPER, paper)
    }
}

/// A painted piece: premultiplied pixels and the device pixel its anchor falls on.
pub struct Painted {
    pub pixels: Arc<Pixmap>,
    pub origin: (f64, f64),
}

/// Paint one piece at `dpr`.
pub fn paint(art: &TerrainArt, piece: &Piece, dpr: f64) -> Painted {
    let pa = &art.pieces;
    let pen: Pen = match piece {
        Piece::Unit(u) => units::paint_unit(pa, u, dpr),
        Piece::Pip(p) => units::paint_pip(pa, p, dpr),
        Piece::Banner(b) => banners::paint_banner(pa, b, dpr),
        Piece::Seal(s) => banners::paint_seal(pa, s, dpr),
        Piece::Name(n) => banners::paint_name(pa, n, dpr),
        Piece::Wing(w) => banners::paint_wing(pa, w, dpr),
        Piece::Wonder(w) => wonders::paint(pa, w, dpr),
        Piece::Bar(b) => banners::paint_bar(pa, b, dpr),
        Piece::Alarm(a) => banners::paint_alarm(pa, a, dpr),
        Piece::Lock(w2) => units::paint_lock(pa, *w2, dpr),
        Piece::Tag(t) => units::paint_tag(pa, t, dpr),
        Piece::Strength(s) => units::paint_strength(pa, s, dpr),
    };
    let (pixels, origin) = pen.finish();
    Painted { pixels, origin }
}

/// The same piece at any size, and its size: what stands in while a new painting is made.
fn family(piece: &Piece) -> (Piece, f64) {
    match piece {
        // At any health too: a bar that drains shows its last value while the next one paints.
        Piece::Unit(u) => (
            Piece::Unit(units::UnitLook {
                q2: 0,
                hp: 0,
                badge: units::Badge::None,
                ..u.clone()
            }),
            u.q2 as f64,
        ),
        // Whatever a turn or a blow changes on it too: the first hit adds a bar.
        Piece::Banner(b) => (
            Piece::Banner(banners::BannerLook {
                fs2: 0,
                spec: banners::Spec {
                    pop: None,
                    ..b.spec.clone()
                },
                meters: Vec::new(),
                bar: None,
                siege: false,
            }),
            b.fs2 as f64,
        ),
        Piece::Seal(s) => (
            Piece::Seal(banners::SealLook { r2: 0, ..s.clone() }),
            s.r2 as f64,
        ),
        Piece::Pip(p) => (Piece::Pip(units::PipLook { hp: 0, ..p.clone() }), 1.0),
        Piece::Name(_)
        | Piece::Wing(_)
        | Piece::Wonder(_)
        | Piece::Bar(_)
        | Piece::Alarm(_)
        | Piece::Lock(_)
        | Piece::Tag(_)
        | Piece::Strength(_) => (piece.clone(), 1.0),
    }
}

/// The same city, or the same kind of unit, however it looks now: what stands in when no [`family`] painting does. A
/// captured city changes colours and emblem, new Walls redraw its banner, a seal shows a new
/// population, and a unit gains a rank or digs in.
fn kin(piece: &Piece) -> Option<Piece> {
    let named = |spec: &banners::Spec| banners::Spec {
        name: spec.name.clone(),
        pop: None,
        color: [0; 3],
        tint: [0; 3],
        capital: None,
        glyph: None,
        wall_tier: 0,
        wall_upgrades: 0,
        constantinople: false,
    };
    match family(piece).0 {
        Piece::Unit(u) => Some(Piece::Unit(units::UnitLook {
            rank: 0,
            fortified: false,
            stack: 0,
            embarked: false,
            ..u
        })),
        Piece::Pip(p) => Some(Piece::Pip(units::PipLook {
            rank: 0,
            has_strength: false,
            ..p
        })),
        Piece::Banner(b) => Some(Piece::Banner(banners::BannerLook {
            spec: named(&b.spec),
            ..b
        })),
        Piece::Seal(s) => Some(Piece::Seal(banners::SealLook {
            spec: named(&s.spec),
            ..s
        })),
        _ => None,
    }
}

/// A piece on screen for the GPU: its pixels over a world rectangle `[x0, y0, x1, y1]`,
/// sampling normalized texture coordinates `[u0, v0, u1, v1]`, at an opacity.
#[derive(Clone)]
pub struct SpriteQuad {
    pub pixels: Arc<Pixmap>,
    pub rect: [f32; 4],
    /// Normalized UV rectangle `[u0, v0, u1, v1]` within `pixels` (`[0.0, 0.0, 1.0, 1.0]` for
    /// single-canvas sprites; inset by 1 texel for seamlessly tiled sprites with a painted gutter).
    pub uv: [f32; 4],
    pub alpha: f32,
    /// Turned by this many radians about a world point.
    pub turn: Option<([f32; 2], f32)>,
}

/// A piece placed on screen and, for a fallen unit, how far it has toppled (radians, and its foot).
type Standing = (Placed, Option<(f64, f64)>);

/// How tall a damage figure is at `hex_px` CSS px a hex.
pub fn figure_size(hex_px: f64) -> f64 {
    js_round((hex_px * 0.5).clamp(12.0, 18.0))
}

/// Painted pieces kept beyond those on screen (the web keeps 600 sprites).
const KEEP: usize = 600;

/// The pieces of one game as one player sees it: laid out for each frame's camera, painted off the drawing thread.
pub struct Pieces {
    art: Arc<TerrainArt>,
    dpr: f64,
    background: bool,
    view: Option<Arc<PlayerView>>,
    seats: Option<Seats>,
    /// Precomputed per-view/per-standing layout tables (besieged cities, wonder tiles, unit stacks, city specs).
    view_cache: Option<layout::ViewCache>,
    /// The moment of the playback shown, if one is on.
    fx: Option<PieceFx>,
    /// Where the units and banners of the last frame stood.
    spots: layout::Spots,
    ready: HashMap<Piece, (Arc<Painted>, u64)>,
    /// The last painted size of each piece, for stand-ins.
    latest: HashMap<Piece, (Arc<Painted>, f64)>,
    /// The last painting of each piece's [`kin`], when `latest` has none.
    kin: HashMap<Piece, (Arc<Painted>, f64)>,
    pending: HashSet<Piece>,
    tx: mpsc::Sender<(Piece, Painted)>,
    rx: mpsc::Receiver<(Piece, Painted)>,
    frame: u64,
    focus: layout::Focus,
    /// The selected aircraft, painted on its base (`aircraftAsUnit`), and each wing's answer this turn.
    air: Option<legatum_core::UnitId>,
    wings: Vec<(legatum_core::types::CityId, String)>,
    /// The view with the selected aircraft among its units, while one is selected.
    shown: Option<Arc<PlayerView>>,
    /// A frame has shown every piece it placed.
    arrived: bool,
}

impl Pieces {
    /// Pieces painted at `dpr`, off the drawing thread (the app) or on the caller's before returning (tests, tools).
    pub fn new(art: Arc<TerrainArt>, dpr: f64, background: bool) -> Pieces {
        let (tx, rx) = mpsc::channel();
        Pieces {
            art,
            dpr,
            background,
            view: None,
            seats: None,
            view_cache: None,
            fx: None,
            spots: layout::Spots::default(),
            ready: HashMap::new(),
            latest: HashMap::new(),
            kin: HashMap::new(),
            pending: HashSet::new(),
            tx,
            rx,
            frame: 0,
            focus: layout::Focus::default(),
            air: None,
            wings: Vec::new(),
            shown: None,
            arrived: false,
        }
    }

    /// What the player has in hand, for the banners' fade. True if it changed.
    pub fn set_focus(&mut self, focus: layout::Focus) -> bool {
        if self.focus == focus {
            return false;
        }
        self.focus = focus;
        true
    }

    /// The selected aircraft, painted on its base as the web paints it, and each own city's wing badge answer this
    /// turn (its icon). True if either changed.
    pub fn set_air(
        &mut self,
        selected: Option<legatum_core::UnitId>,
        wings: Vec<(legatum_core::types::CityId, String)>,
    ) -> bool {
        let changed = self.air != selected || self.wings != wings;
        self.air = selected;
        self.wings = wings;
        if changed {
            self.show_air();
        }
        changed
    }

    fn show_air(&mut self) {
        self.shown = None;
        if let (Some(id), Some(view)) = (self.air, &self.view)
            && let Some(unit) = view
                .aircraft
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| legatum_client::air::aircraft_as_unit(view, a))
        {
            let mut shown = PlayerView::clone(view);
            shown.units.push(unit);
            self.shown = Some(Arc::new(shown));
        }
        self.rebuild_view_cache();
    }

    fn rebuild_view_cache(&mut self) {
        self.view_cache = match (&self.view, &self.seats) {
            (Some(view), Some(seats)) => {
                let standing = self.shown.as_ref().unwrap_or(view);
                Some(layout::ViewCache::of(view, standing, seats))
            }
            _ => None,
        };
    }

    /// Show this view from now on.
    pub fn update(&mut self, view: &PlayerView) {
        self.update_shared(Arc::new(view.clone()));
    }

    /// [`Pieces::update`] with a view the caller already shares (no copy).
    pub fn update_shared(&mut self, view: Arc<PlayerView>) {
        self.seats = Some(Seats::of(&view));
        self.view = Some(view);
        self.show_air();
    }

    /// Show the pieces as they stand at this moment of a playback (None: at rest, as the view has them).
    pub fn set_fx(&mut self, fx: Option<PieceFx>) {
        self.fx = fx;
    }

    /// The shown game's colours.
    pub fn seats(&self) -> Option<&Seats> {
        self.seats.as_ref()
    }

    /// Whether no piece is still painting.
    pub fn settled(&self) -> bool {
        self.pending.is_empty()
    }

    /// Whether the first pieces are in: a frame has shown every piece it placed. It stays true from then on.
    pub fn arrived(&self) -> bool {
        self.arrived
    }

    fn collect(&mut self) {
        while let Ok((piece, painted)) = self.rx.try_recv() {
            self.pending.remove(&piece);
            let painted = Arc::new(painted);
            let (fam, size) = family(&piece);
            self.latest.insert(fam, (painted.clone(), size));
            if let Some(kin) = kin(&piece) {
                self.kin.insert(kin, (painted.clone(), size));
            }
            self.ready.insert(piece, (painted, self.frame));
        }
    }

    /// What is placed on screen for `camera` on a `w` x `h` device-px target, before painting.
    pub fn placed(&self, camera: &Camera, w: f32, h: f32) -> Vec<Placed> {
        self.lay_out(camera, w, h).0
    }

    /// The city banners' covers on screen as the last frame ([`Pieces::visible`]) drew them, in CSS px (`x, y, w, h`).
    pub fn banner_covers(&self) -> Vec<(f64, f64, f64, f64)> {
        self.spots.covers()
    }

    /// Put each damage figure by what took the damage, as the last frame ([`Pieces::visible`]) drew it for `camera`.
    pub fn place_cues(&self, cues: &mut [Cue], camera: &Camera, w: f32, h: f32) {
        let cam = CssCamera::of(camera, self.dpr, w, h);
        let size = figure_size(HEX_SIZE * cam.zoom);
        self.spots.place(cues, size, &cam);
    }

    fn lay_out(&self, camera: &Camera, w: f32, h: f32) -> (Vec<Placed>, layout::Spots) {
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
            return Default::default();
        }
        let (Some(view), Some(seats), Some(cache)) = (&self.view, &self.seats, &self.view_cache)
        else {
            return Default::default();
        };
        let cam = CssCamera::of(camera, self.dpr, w, h);
        let towns = self.art.cities.as_ref();
        let fx = self.fx.as_ref();
        let wings = &self.wings;
        layout::layout_cached(
            view,
            self.shown.as_ref().unwrap_or(view),
            seats,
            &self.art.pieces,
            towns,
            cam,
            fx,
            &self.focus,
            wings,
            cache,
        )
    }

    /// What is placed on screen, the fallen among it with how far each has toppled (radians, and its foot).
    fn placed_with_fallen(
        &self,
        camera: &Camera,
        w: f32,
        h: f32,
    ) -> (Vec<Standing>, layout::Spots) {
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
            return Default::default();
        }
        let (placed, spots) = self.lay_out(camera, w, h);
        let mut placed: Vec<Standing> = placed.into_iter().map(|p| (p, None)).collect();
        if let (Some(fx), Some(view), Some(seats)) = (&self.fx, &self.view, &self.seats) {
            let cam = CssCamera::of(camera, self.dpr, w, h);
            // Over the living units, under every name and banner.
            let units = |p: &(Placed, _)| {
                matches!(
                    p.0.piece,
                    Piece::Unit(_) | Piece::Pip(_) | Piece::Strength(_)
                )
            };
            let at = placed.iter().rposition(units).map_or(0, |i| i + 1);
            let fallen = fx::ghosts(fx, view, seats, &self.art.pieces, cam)
                .into_iter()
                .map(|g| (g.placed, Some((g.turn, g.foot))));
            placed.splice(at..at, fallen);
        }
        (placed, spots)
    }

    /// Ask for every piece not painted that `plan` will show at each of `stops`: a moment (ms on the turn's clock) and
    /// where the camera's centre is by then. Call as the playback starts, so its units are there before their shots.
    pub fn warm(
        &mut self,
        plan: &CombatPlan,
        camera: &Camera,
        stops: impl IntoIterator<Item = (f64, [f32; 2])>,
        w: f32,
        h: f32,
    ) {
        let shown = self.fx.take();
        for (t, center) in stops {
            self.fx = Some(PieceFx::at(plan, t));
            let camera = Camera { center, ..*camera };
            let (placed, _) = self.placed_with_fallen(&camera, w, h);
            self.request_missing(&placed);
        }
        self.fx = shown;
    }

    fn request_missing(&mut self, placed: &[Standing]) {
        for (p, _) in placed {
            if !self.ready.contains_key(&p.piece) && !self.pending.contains(&p.piece) {
                self.request(p.piece.clone());
            }
        }
    }

    /// The pieces to draw for `camera` on a `w` x `h` device-px target, bottom first. Asks for the ones not painted.
    pub fn visible(&mut self, camera: &Camera, w: f32, h: f32) -> Vec<SpriteQuad> {
        let (mut out, tags) = self.visible_layers(camera, w, h);
        out.extend(tags);
        out
    }

    /// [`Pieces::visible`], with the target tags apart, for a map that draws marks between them and the other pieces.
    pub fn visible_layers(
        &mut self,
        camera: &Camera,
        w: f32,
        h: f32,
    ) -> (Vec<SpriteQuad>, Vec<SpriteQuad>) {
        self.frame += 1;
        self.collect();
        let d = self.dpr;
        let (placed, spots) = self.placed_with_fallen(camera, w, h);
        self.spots = spots;
        self.request_missing(&placed);
        // Painted on this thread: they are back already.
        self.collect();
        let all = placed.len();
        let mut out = Vec::with_capacity(all);
        let mut tags = Vec::new();
        for (p, topple) in placed {
            let shown = match self.ready.get_mut(&p.piece) {
                Some((painted, seen)) => {
                    *seen = self.frame;
                    Some((painted.clone(), 1.0))
                }
                None => {
                    let (fam, size) = family(&p.piece);
                    self.latest
                        .get(&fam)
                        .or_else(|| self.kin.get(&kin(&p.piece)?))
                        .map(|(painted, was)| (painted.clone(), size / was))
                }
            };
            let Some((painted, k)) = shown else { continue };
            // The anchor on a whole device pixel, so a piece shows its painted pixels one for one.
            let (ax, ay) = ((p.x * d).round(), (p.y * d).round());
            let (pw, ph) = (
                painted.pixels.width() as f64,
                painted.pixels.height() as f64,
            );
            let (x0, y0) = (ax - painted.origin.0 * k, ay - painted.origin.1 * k);
            let a = camera.screen_to_world(x0 as f32, y0 as f32, w, h);
            let b = camera.screen_to_world((x0 + pw * k) as f32, (y0 + ph * k) as f32, w, h);
            let layer = if matches!(p.piece, Piece::Tag(_)) {
                &mut tags
            } else {
                &mut out
            };
            layer.push(SpriteQuad {
                pixels: painted.pixels.clone(),
                rect: [a[0], a[1], b[0], b[1]],
                uv: [0.0, 0.0, 1.0, 1.0],
                alpha: p.alpha,
                turn: topple.filter(|t| t.0 != 0.0).map(|(turn, foot)| {
                    let feet = camera.screen_to_world(ax as f32, (ay + foot * d) as f32, w, h);
                    (feet, turn as f32)
                }),
            });
        }
        self.arrived |= self.view.is_some() && out.len() + tags.len() == all;
        self.evict();
        (out, tags)
    }

    fn request(&mut self, piece: Piece) {
        self.pending.insert(piece.clone());
        let (art, dpr, tx) = (self.art.clone(), self.dpr, self.tx.clone());
        // The small marks (a bar, an alarm, a padlock, a tag, a strength mark) and a marked far pip
        // paint here at once: one that appears or changes never leaves a gap for a frame, and a
        // marked pip never falls back to a cached unmarked pip that still wears its rank badge
        // beneath `Piece::Strength`.
        let small = matches!(
            piece,
            Piece::Bar(_)
                | Piece::Alarm(_)
                | Piece::Lock(_)
                | Piece::Tag(_)
                | Piece::Strength(_)
                | Piece::Pip(units::PipLook {
                    has_strength: true,
                    ..
                })
        );
        if self.background && !small {
            crate::work::spawn_first(move || {
                let painted = paint(&art, &piece, dpr);
                let _ = tx.send((piece, painted));
            });
        } else {
            let painted = paint(&art, &piece, dpr);
            let _ = tx.send((piece, painted));
        }
    }

    fn evict(&mut self) {
        if self.ready.len() <= KEEP {
            return;
        }
        let mut seen: Vec<u64> = self.ready.values().map(|v| v.1).collect();
        seen.sort_unstable();
        let cut = seen[seen.len() - KEEP];
        self.ready.retain(|_, v| v.1 >= cut);
        if self.latest.len() > KEEP {
            self.latest.clear();
        }
        if self.kin.len() > KEEP {
            self.kin.clear();
        }
    }
}
