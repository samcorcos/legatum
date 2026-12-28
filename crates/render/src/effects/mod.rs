//! A turn's fights over the map: missiles, clashes, losses, captures, loot, aircraft and the damage cues, as
//! `app/src/map/combatFxDraw.ts` (and the cues in `render.ts`) draw them. What happens when is
//! `legatum_client::combat_fx`; this turns one moment of it into triangles ([`FxFrame`]) drawn over the units and
//! banners ([`crate::gpu::MapRenderer::set_effects`]). Cached art, no particles kept from frame to frame. A turn's
//! lettering and aircraft are painted ahead on a thread of their own ([`Effects::warm`]).
//!
//! The units themselves (gliding, lunging, falling, their bars draining) are [`crate::pieces`]', from
//! [`crate::pieces::PieceFx`].
//!
//! Lettering is Cormorant 700 and Libre Franklin 700, the faces the map already carries; the web sets the "Intercepted"
//! slip in Cormorant 600 and 500 and "Razed" and looted Gold in the browser's serif (Gold is in Libre Franklin here:
//! Cormorant's old-style figures are too small to read at that size).

mod air;
mod brush;
mod combat;

pub use brush::FxFrame;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use legatum_client::combat_fx::{
    CAPTURE_MS, CombatPlan, Cue, LOOT_MS, Pt, ShotKind, Tone, death_pos, fx_live, intercept_end,
    world,
};
use legatum_core::types::{PlayerId, UnitKind};
use tiny_skia::{BlendMode, FilterQuality, Pixmap, PixmapPaint, Transform};

use crate::camera::Camera;
use crate::pieces::ink::{Align, Baseline, Ink, Pen, atlas};
use crate::pieces::layout::{CUE_LIFT, FAR_HEX_PX, HEX_SIZE};
use crate::pieces::{CssCamera, Seats, figure_size};
use crate::terrain::art::TerrainArt;
use crate::{files, work};
use brush::Brush;

/// `ATLAS.tone.bad`, `good` and `gold`.
const SPARK: Ink = Ink::hex(0xd6362b);
const GOOD: Ink = Ink::hex(0x2f7a2b);
const GOLD_TONE: Ink = Ink::hex(0x80620d);
/// How far a far mark sits below the hex centre (`CITY_DROP`).
const CITY_DROP: f64 = 18.0;

/// Something painted once: its pixels and the device pixel its anchor falls on.
type Painted = (Arc<Pixmap>, (f64, f64));

/// A plan-view painting: its halvings (each with a clear pixel round it), largest first, with the size of each,
/// margin and all, as a share of the painting's longer side.
type Plan = Vec<(Arc<Pixmap>, f64, f64)>;

/// Letters kept painted: more than a turn's. A zoom repaints the few on screen at each new size.
const KEEP: usize = 256;

/// How far apart (ms) the moments are that [`Effects::warm`] draws: every letter and aircraft shows for longer.
const WARM_STEP: f64 = 50.0;

#[derive(Clone)]
struct FxArt {
    art: Arc<TerrainArt>,
    dpr: f64,
    sheet: Arc<Pixmap>,
    plans: HashMap<&'static str, Plan>,
    letters: HashMap<String, Painted>,
    /// The turn's paintings are on their way: draw what is at hand, paint nothing.
    waiting: bool,
}

impl FxArt {
    /// The painting of `slug` (`units/air/<slug>-plan.png`, nose to the right) for drawing `size` CSS px long.
    fn plan_of(&mut self, slug: &'static str, size: f64) -> Option<(Arc<Pixmap>, f64, f64)> {
        if self.waiting && !self.plans.contains_key(slug) {
            return None;
        }
        let dir = &self.art.pieces.plans;
        let levels = self.plans.entry(slug).or_insert_with(|| {
            plan_levels(&dir.join(format!("{slug}-plan.png"))).unwrap_or_default()
        });
        // The smallest painting no smaller than what is drawn.
        let want = size * self.dpr;
        let fits =
            |l: &&(Arc<Pixmap>, f64, f64)| l.0.width().max(l.0.height()) as f64 - 2.0 >= want;
        levels.iter().rev().find(fits).or(levels.first()).cloned()
    }

    fn plan(&mut self, craft: UnitKind, size: f64) -> Option<(Arc<Pixmap>, f64, f64)> {
        self.plan_of(crate::pieces::art::unit_art(craft)?, size)
    }

    fn drone(&mut self, size: f64) -> Option<(Arc<Pixmap>, f64, f64)> {
        self.plan_of("drone", size)
    }

    fn display_width(&self, text: &str, px: f64) -> Option<f64> {
        let faces = self.art.pieces.faces.as_ref()?;
        Some(faces.display.width(text, px))
    }

    fn painted(
        &mut self,
        key: String,
        paint: impl FnOnce(&TerrainArt, f64) -> Pen,
    ) -> Option<Painted> {
        if self.waiting {
            return self.letters.get(&key).cloned();
        }
        if self.letters.len() > KEEP {
            self.letters.clear();
        }
        let (art, dpr) = (&self.art, self.dpr);
        let painted = self
            .letters
            .entry(key)
            .or_insert_with(|| paint(art, dpr).finish());
        Some(painted.clone())
    }
}

fn plan_levels(path: &std::path::Path) -> Option<Plan> {
    let img = files::image(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut pm = Pixmap::new(w, h)?;
    for (to, from) in pm.pixels_mut().iter_mut().zip(img.pixels()) {
        let [r, g, b, a] = from.0;
        *to = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    let paint = |quality| PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::Source,
        quality,
    };
    let mut out = Plan::new();
    loop {
        let (w, h) = (pm.width(), pm.height());
        let mut padded = Pixmap::new(w + 2, h + 2)?;
        padded.draw_pixmap(
            1,
            1,
            pm.as_ref(),
            &paint(FilterQuality::Nearest),
            Transform::identity(),
            None,
        );
        let long = w.max(h) as f64;
        out.push((
            Arc::new(padded),
            (w + 2) as f64 / long,
            (h + 2) as f64 / long,
        ));
        if w.min(h) < 24 {
            return Some(out);
        }
        let mut half = Pixmap::new(w / 2, h / 2)?;
        let k = Transform::from_scale((w / 2) as f32 / w as f32, (h / 2) as f32 / h as f32);
        half.draw_pixmap(0, 0, pm.as_ref(), &paint(FilterQuality::Bilinear), k, None);
        pm = half;
    }
}

/// One moment being drawn.
struct Fx<'a> {
    brush: &'a mut Brush,
    art: &'a mut FxArt,
    seats: &'a Seats,
    hex_px: f64,
    far: bool,
}

impl Fx<'_> {
    fn color_of(&self, p: PlayerId) -> Ink {
        self.seats.color(p)
    }

    /// Cormorant lettering on its baseline, centred on `at`.
    fn display(&mut self, text: &str, px: f64, ink: Ink, at: Pt, alpha: f64) {
        self.lettering(text, px, ink, None, at, alpha, Baseline::Alphabetic);
    }

    /// Cormorant lettering in a vellum halo, centred on `at`.
    fn words(&mut self, text: &str, px: f64, ink: Ink, at: Pt, alpha: f64) {
        let halo = Some((atlas::VELLUM, 3.0));
        self.lettering(text, px, ink, halo, at, alpha, Baseline::Middle);
    }

    #[allow(clippy::too_many_arguments)]
    fn lettering(
        &mut self,
        text: &str,
        px: f64,
        ink: Ink,
        halo: Option<(Ink, f64)>,
        at: Pt,
        alpha: f64,
        base: Baseline,
    ) {
        if alpha <= 0.0 {
            return;
        }
        let key = format!("d|{text}|{px}|{}|{}", ink.key(), halo.is_some());
        let Some((pm, origin)) = self.art.painted(key, |art, dpr| {
            let half = text.chars().count() as f64 * px * 0.6 + 8.0;
            let mut pen = Pen::new(-half, -px * 1.5, half, px * 1.5, dpr);
            if let Some(f) = &art.pieces.faces {
                pen.text(
                    &f.display,
                    text,
                    0.0,
                    0.0,
                    px,
                    Align::Center,
                    base,
                    ink,
                    halo,
                );
            }
            pen
        }) else {
            return;
        };
        self.brush.painted(&pm, origin, self.art.dpr, at, alpha);
    }

    /// "−40" and the Gold icon, the number ending just right of `at`.
    fn gold_taken(&mut self, gold: i32, size: f64, icon: Ink, at: Pt, alpha: f64) {
        if alpha <= 0.0 {
            return;
        }
        let Some((pm, origin)) = self.art.painted(format!("g|{gold}|{size}"), |art, dpr| {
            let text = format!("\u{2212}{gold}");
            let mut pen = Pen::new(-size * 5.0, -size * 1.5, size * 1.5, size * 1.5, dpr);
            if let Some(f) = &art.pieces.faces {
                let x = size * 0.1 - f.sans.width(&text, size);
                let halo = Some((atlas::VELLUM, 3.0));
                let (left, mid) = (Align::Left, Baseline::Middle);
                pen.text(&f.sans, &text, x, 0.0, size, left, mid, atlas::INK, halo);
            }
            let side = size * 1.1;
            if let Some(sp) = art.pieces.tinted("yield-gold", icon, (side * dpr).ceil()) {
                pen.image(&sp, size * 0.2, -size * 0.55, side, side, 1.0);
            }
            pen
        }) else {
            return;
        };
        self.brush.painted(&pm, origin, self.art.dpr, at, alpha);
    }

    /// A damage cue where the map has placed it, or over its bare tile.
    fn cue(&mut self, c: &Cue) {
        let px = figure_size(self.hex_px);
        let ink = match c.tone {
            Tone::Bad => SPARK,
            Tone::Good => GOOD,
            Tone::Neutral => atlas::INK,
        };
        let key = format!("c|{}|{px}|{}", c.text, ink.key());
        let Some((pm, origin)) = self.art.painted(key, |art, dpr| {
            let half = c.text.chars().count() as f64 * px * 0.6 + 8.0;
            let mut pen = Pen::new(-half, -px * 1.5, half, px * 1.5, dpr);
            if let Some(f) = &art.pieces.faces {
                let halo = Some((atlas::VELLUM, 4.0));
                let (mid, base) = (Align::Center, Baseline::Middle);
                pen.text(&f.sans, &c.text, 0.0, 0.0, px, mid, base, ink, halo);
            }
            pen
        }) else {
            return;
        };
        let p = c.spot.unwrap_or_else(|| {
            let p = self.brush.screen(world(c.hex));
            Pt::new(p.x, p.y - self.hex_px * CUE_LIFT)
        });
        let at = Pt::new(p.x, p.y - c.rise);
        self.brush.painted(&pm, origin, self.art.dpr, at, c.alpha);
    }

    /// `drawCombatFx`.
    fn plan(&mut self, plan: &CombatPlan, t: f64, (w, h): (f64, f64)) {
        let m = self.hex_px * 3.0;
        let cam = self.brush.camera();
        let on = |p: Pt| {
            let s = cam.at(p);
            s.x > -m && s.x < w + m && s.y > -m && s.y < h + m
        };
        let mut missiles = combat::Missiles::default();
        for s in &plan.shots {
            let lead = if s.kind == ShotKind::Bombs {
                s.flight
            } else {
                50.0
            };
            let shown = (s.launch - lead..=s.launch + s.flight + 1700.0).contains(&t);
            if shown && (on(s.from) || on(s.to)) {
                self.shot(s, t, &mut missiles);
            }
        }
        for c in &plan.clashes {
            if (c.t - c.step_ms..=c.t + 1300.0).contains(&t) && (on(c.from) || on(c.to)) {
                self.clash(c, t);
            }
        }
        for d in &plan.deaths {
            if (d.t..=d.t + 2000.0).contains(&t) {
                let at = death_pos(plan, d);
                if on(at) {
                    self.death(d, t, at);
                }
            }
        }
        for x in &plan.intercepts {
            if (x.t0..=intercept_end(x)).contains(&t) && (on(x.meet) || on(x.base)) {
                self.intercept(x, t);
            }
        }
        for c in &plan.captures {
            if (c.t..c.t + CAPTURE_MS * 1.5).contains(&t) && on(c.at) {
                self.capture(c, t);
            }
        }
        for l in &plan.loots {
            if (l.t..l.t + LOOT_MS + 400.0).contains(&t) && (on(l.at) || on(l.to)) {
                self.loot(l, t);
            }
        }
        for b in &plan.breaches {
            if on(b.at) {
                self.breach(b, t);
            }
        }
        // Missiles in flight, all in three coats: trails under shafts under heads.
        missiles.draw(self.brush);
    }
}

/// The effects of one map, drawn at one device pixel ratio.
pub struct Effects {
    art: FxArt,
    /// The turn's paintings, being made.
    warming: Option<Receiver<FxArt>>,
}

impl Effects {
    pub fn new(art: Arc<TerrainArt>, dpr: f64) -> Effects {
        Effects {
            art: FxArt {
                art,
                dpr,
                sheet: brush::wash_sheet(),
                plans: HashMap::new(),
                letters: HashMap::new(),
                waiting: false,
            },
            warming: None,
        }
    }

    /// Paint everything a turn's playback will letter or fly, at `camera`'s zoom, on a thread of its own: it takes
    /// too long for a frame. Until it is done, what is missing is not drawn. Call as the playback starts; after a
    /// zoom, a frame paints the new sizes it needs itself.
    pub fn warm(
        &mut self,
        plan: Option<&CombatPlan>,
        cues: &[Cue],
        seats: &Seats,
        camera: &Camera,
    ) {
        let art = FxArt {
            letters: HashMap::new(),
            waiting: false,
            ..self.art.clone()
        };
        let (plan, cues) = (plan.cloned(), cues.to_vec());
        let (seats, camera) = (seats.clone(), *camera);
        // Not rayon: its threads may be busy repainting the land the turn changed.
        let (tx, rx) = channel();
        work::spawn_alone("legatum effects", move || {
            let mut ahead = Effects { art, warming: None };
            // A screen wide enough to hold every fight.
            let side = 1e6;
            let mut frame = |plan, cues: &[Cue]| {
                ahead.frame(plan, cues, &seats, &camera, side, side);
            };
            frame(None, &cues);
            if let Some(plan) = &plan {
                let moments = (0..).map(|i| i as f64 * WARM_STEP);
                for t in moments.take_while(|&t| fx_live(plan, t)) {
                    frame(Some((plan, t)), &[]);
                }
            }
            let _ = tx.send(ahead.art);
        });
        self.warming = Some(rx);
        self.art.waiting = true;
    }

    /// Take up what [`Effects::warm`] painted, if it is done or `wait` is set.
    fn collect(&mut self, wait: bool) {
        let Some(rx) = &self.warming else {
            return;
        };
        let done = if wait {
            rx.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            rx.try_recv()
        };
        match done {
            Err(TryRecvError::Empty) => return,
            Ok(art) => self.art = art,
            // It stopped short: the frames paint for themselves.
            Err(TryRecvError::Disconnected) => {}
        }
        self.warming = None;
        self.art.waiting = false;
    }

    /// Wait for what is being painted ahead, and count the paintings at hand (tests).
    pub fn settle(&mut self) -> usize {
        self.collect(true);
        self.art.letters.len() + self.art.plans.len()
    }

    /// What to draw over the pieces for `camera` on a `w` x `h` device-px target: `plan` as it stands at `t` ms (None
    /// with nothing playing), then the damage `cues`, already timed (`cues_at`).
    pub fn frame(
        &mut self,
        plan: Option<(&CombatPlan, f64)>,
        cues: &[Cue],
        seats: &Seats,
        camera: &Camera,
        w: f32,
        h: f32,
    ) -> FxFrame {
        self.collect(false);
        if !camera.zoom.is_finite()
            || camera.zoom <= 0.0
            || !w.is_finite()
            || w <= 0.0
            || !h.is_finite()
            || h <= 0.0
            || !camera.center[0].is_finite()
            || !camera.center[1].is_finite()
            || !self.art.dpr.is_finite()
            || self.art.dpr <= 0.0
        {
            return FxFrame::default();
        }
        let cam = CssCamera::of(camera, self.art.dpr, w, h);
        let hex_px = HEX_SIZE * cam.zoom;
        let mut brush = Brush::new(cam, self.art.sheet.clone());
        let mut fx = Fx {
            brush: &mut brush,
            art: &mut self.art,
            seats,
            hex_px,
            far: hex_px < FAR_HEX_PX,
        };
        if let Some((plan, t)) = plan {
            fx.plan(plan, t, (cam.w, cam.h));
        }
        for c in cues {
            // The plate over an interception already says it.
            if c.alpha > 0.0 && !(c.air && plan.is_some_and(|(p, _)| !p.intercepts.is_empty())) {
                fx.cue(c);
            }
        }
        brush.finish()
    }
}
