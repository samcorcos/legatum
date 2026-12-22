//! A canvas-2D look-alike for things redrawn every frame: shapes in CSS px turned into triangles (flat colours and the
//! painted washes from one small sheet, so a whole battle is a few draw calls), with paintings and lettering between
//! them in the order they were drawn. No per-frame painting, no shader of its own.

use std::f64::consts::TAU;
use std::ops::Range;
use std::sync::Arc;

use legatum_client::combat_fx::{Pt, rnd};
use tiny_skia::{Pixmap, Transform};

use crate::palette::Rgba;
use crate::pieces::CssCamera;
use crate::pieces::ink::{Ink, Pen};
use crate::scene::{FLAT, Mesh, SPRITE, Vertex};

/// One frame of effects for the GPU: triangles in world px, in runs that each sample one texture.
#[derive(Default)]
pub struct FxFrame {
    pub mesh: Mesh,
    pub runs: Vec<(Arc<Pixmap>, Range<u32>)>,
}

/// The painted washes (`puffSprite` in `combatFxDraw.ts`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wash {
    Dust,
    Smoke,
    Soot,
}

impl Wash {
    /// Light and shade pigments.
    fn pigments(self) -> (Ink, Ink) {
        let rgb = |r, g, b| Ink::rgba(r, g, b, 1.0);
        match self {
            Wash::Dust => (rgb(218, 198, 158), rgb(126, 102, 73)),
            Wash::Smoke => (rgb(208, 210, 201), rgb(92, 101, 104)),
            Wash::Soot => (rgb(148, 139, 122), rgb(56, 50, 43)),
        }
    }
}

/// Each wash is painted 96 px square; the sheet keeps a clear gutter round each.
const PUFF: f64 = 96.0;
const CELL: f64 = 100.0;
const VARIANTS: i64 = 3;

/// An elliptical dab with a broad feather and a slightly denser core (`washDab`).
fn wash_dab(pen: &mut Pen, x: f64, y: f64, rx: f64, ry: f64, ink: Ink, alpha: f64) {
    let at = |k: f64| ink.alpha((alpha * k) as f32);
    pen.radial(
        1.0,
        &[
            (0.0, at(1.0)),
            (0.42, at(0.8)),
            (0.76, at(0.28)),
            (1.0, at(0.0)),
        ],
        Transform::from_row(rx as f32, 0.0, 0.0, ry as f32, x as f32, y as f32),
    );
}

/// Every wash in every variant, side by side.
pub fn wash_sheet() -> Arc<Pixmap> {
    let mut pen = Pen::new(0.0, 0.0, CELL * VARIANTS as f64, CELL * 3.0, 1.0);
    for (row, wash) in [Wash::Dust, Wash::Smoke, Wash::Soot]
        .into_iter()
        .enumerate()
    {
        let (light, shade) = wash.pigments();
        for v in 0..VARIANTS {
            let (ox, oy) = (CELL * v as f64 + 2.0, CELL * row as f64 + 2.0);
            let mut dab = |x: f64, y: f64, rx: f64, ry: f64, ink: Ink, a: f64| {
                wash_dab(&mut pen, ox + x, oy + y, rx, ry, ink, a)
            };
            dab(48.0, 51.0, 39.0, 30.0, shade, 0.78);
            dab(43.0, 43.0, 33.0, 26.0, light, 0.54);
            for i in 0..11 {
                let angle = i as f64 * 2.4 + v as f64 * 1.7;
                let reach = 9.0 + rnd(v, i * 3) * 15.0;
                let x = 47.0 + angle.cos() * reach;
                let y = 48.0 + angle.sin() * reach * 0.73;
                let r = 9.0 + rnd(v, i * 3 + 1) * 10.0;
                let ink = if x + y < 95.0 { light } else { shade };
                dab(x, y, r * 1.28, r, ink, 0.23 + rnd(v, i * 3 + 2) * 0.25);
            }
        }
    }
    Arc::new(pen.pm)
}

/// Draws in CSS px from the viewport's top-left, for one camera.
pub struct Brush {
    frame: FxFrame,
    cam: CssCamera,
    sheet: Arc<Pixmap>,
}

impl Brush {
    pub fn new(cam: CssCamera, sheet: Arc<Pixmap>) -> Brush {
        Brush {
            frame: FxFrame::default(),
            cam,
            sheet,
        }
    }

    pub fn finish(self) -> FxFrame {
        self.frame
    }

    /// A world point on screen.
    pub fn screen(&self, p: Pt) -> Pt {
        self.cam.at(p)
    }

    pub fn camera(&self) -> CssCamera {
        self.cam
    }

    fn world(&self, p: Pt) -> [f32; 2] {
        let c = &self.cam;
        [
            (c.center[0] + (p.x - c.w / 2.0) / c.zoom) as f32,
            (c.center[1] + (p.y - c.h / 2.0) / c.zoom) as f32,
        ]
    }

    /// Triangles over `pts` ((position, texture coordinate) pairs) that sample `pixels`.
    fn triangles(
        &mut self,
        pixels: &Arc<Pixmap>,
        style: u8,
        color: Rgba,
        pts: &[(Pt, [f32; 2])],
        indices: impl Iterator<Item = u32>,
    ) {
        let base = self.frame.mesh.vertices.len() as u32;
        for &(p, uv) in pts {
            let pos = self.world(p);
            self.frame.mesh.vertices.push(Vertex {
                pos,
                color,
                uv,
                style: [style, 0, 0, 0],
            });
        }
        let all = &mut self.frame.mesh.indices;
        let from = all.len() as u32;
        all.extend(indices.map(|i| base + i));
        let to = all.len() as u32;
        match self.frame.runs.last_mut() {
            Some((p, run)) if Arc::ptr_eq(p, pixels) => run.end = to,
            _ => self.frame.runs.push((pixels.clone(), from..to)),
        }
    }

    fn flat(
        &mut self,
        ink: Ink,
        alpha: f64,
        pts: impl Iterator<Item = Pt>,
        indices: impl Iterator<Item = u32>,
    ) {
        let a = (ink.a as f64 * alpha).clamp(0.0, 1.0);
        let color = [
            ink.rgb[0],
            ink.rgb[1],
            ink.rgb[2],
            (a * 255.0).round() as u8,
        ];
        let sheet = self.sheet.clone();
        let pts: Vec<_> = pts.map(|p| (p, [0.0; 2])).collect();
        self.triangles(&sheet, FLAT, color, &pts, indices);
    }

    /// A filled convex polygon.
    pub fn polygon(&mut self, pts: &[Pt], ink: Ink, alpha: f64) {
        let n = pts.len() as u32;
        self.flat(
            ink,
            alpha,
            pts.iter().copied(),
            (1..n.saturating_sub(1)).flat_map(|i| [0, i, i + 1]),
        );
    }

    /// A filled ellipse turned by `ang`.
    pub fn ellipse(&mut self, c: Pt, rx: f64, ry: f64, ang: f64, ink: Ink, alpha: f64) {
        let n = sides(rx.max(ry));
        let pts: Vec<Pt> = (0..n).map(|i| on_ellipse(c, rx, ry, ang, i, n)).collect();
        self.polygon(&pts, ink, alpha);
    }

    pub fn circle(&mut self, c: Pt, r: f64, ink: Ink, alpha: f64) {
        self.ellipse(c, r, r, 0.0, ink, alpha);
    }

    /// The outline of an ellipse, `width` wide.
    #[allow(clippy::too_many_arguments)]
    pub fn ellipse_line(
        &mut self,
        c: Pt,
        rx: f64,
        ry: f64,
        ang: f64,
        width: f64,
        ink: Ink,
        alpha: f64,
    ) {
        let n = sides(rx.max(ry) + width);
        let h = width / 2.0;
        let edge = |r: f64, d: f64| (r + d).max(0.0);
        let pts: Vec<Pt> = (0..n)
            .flat_map(|i| [-h, h].map(|d| on_ellipse(c, edge(rx, d), edge(ry, d), ang, i, n)))
            .collect();
        self.flat(ink, alpha, pts.into_iter(), ribbon(n, true));
    }

    /// A line through `pts` with round caps, one even coat however it bends.
    pub fn line(&mut self, pts: &[Pt], width: f64, ink: Ink, alpha: f64) {
        let mut p: Vec<Pt> = Vec::with_capacity(pts.len());
        for &q in pts {
            if p.last().is_none_or(|l| (l.x - q.x).hypot(l.y - q.y) > 1e-3) {
                p.push(q);
            }
        }
        if p.len() < 2 {
            return;
        }
        let h = width / 2.0;
        let dir = |a: Pt, b: Pt| {
            let d = (b.x - a.x).hypot(b.y - a.y);
            Pt::new((b.x - a.x) / d, (b.y - a.y) / d)
        };
        let n = p.len();
        let mut edge = Vec::with_capacity(2 * n);
        for i in 0..n {
            let a = dir(p[i.max(1) - 1], p[i.max(1)]);
            let b = dir(p[i.min(n - 2)], p[i.min(n - 2) + 1]);
            // The mitre between two segments, held short on a hairpin.
            let k = h / ((1.0 + a.x * b.x + a.y * b.y) / 2.0).sqrt().max(0.35);
            let (mx, my) = (a.x + b.x, a.y + b.y);
            let len = mx.hypot(my).max(1e-9);
            let (nx, ny) = (-my / len * k, mx / len * k);
            edge.push(Pt::new(p[i].x + nx, p[i].y + ny));
            edge.push(Pt::new(p[i].x - nx, p[i].y - ny));
        }
        self.flat(ink, alpha, edge.into_iter(), ribbon(n as u32, false));
        let first = dir(p[0], p[1]);
        let last = dir(p[n - 2], p[n - 1]);
        for (c, d) in [
            (p[0], Pt::new(-first.x, -first.y)),
            (p[n - 1], Pt::new(last.x, last.y)),
        ] {
            let steps = 6;
            let start = d.y.atan2(d.x) - TAU / 4.0;
            let cap: Vec<Pt> = (0..=steps)
                .map(|i| {
                    let a = start + TAU / 2.0 * i as f64 / steps as f64;
                    Pt::new(c.x + h * a.cos(), c.y + h * a.sin())
                })
                .collect();
            self.polygon(&cap, ink, alpha);
        }
    }

    /// One painted puff of `wash`, `r` px in radius.
    pub fn puff(&mut self, wash: Wash, seed: i64, c: Pt, r: f64, alpha: f64) {
        if alpha <= 0.01 || r <= 0.5 {
            return;
        }
        let v = (rnd(seed, 99) * VARIANTS as f64).floor();
        let (w, h) = (self.sheet.width() as f64, self.sheet.height() as f64);
        let (u, t) = (CELL * v + 2.0, CELL * wash as usize as f64 + 2.0);
        let uv = [
            (u / w) as f32,
            (t / h) as f32,
            ((u + PUFF) / w) as f32,
            ((t + PUFF) / h) as f32,
        ];
        let sheet = self.sheet.clone();
        self.quad(&sheet, uv, c, (r, r), 0.0, alpha);
    }

    /// A painting centred on `c`, `w` x `h` px, turned by `ang`.
    pub fn image(&mut self, pm: &Arc<Pixmap>, c: Pt, w: f64, h: f64, ang: f64, alpha: f64) {
        self.quad(pm, [0.0, 0.0, 1.0, 1.0], c, (w / 2.0, h / 2.0), ang, alpha);
    }

    fn quad(
        &mut self,
        pm: &Arc<Pixmap>,
        uv: [f32; 4],
        c: Pt,
        half: (f64, f64),
        ang: f64,
        alpha: f64,
    ) {
        let (sin, cos) = ang.sin_cos();
        let corner = |x: f64, y: f64, u: f32, v: f32| {
            let (x, y) = (x * half.0, y * half.1);
            (
                Pt::new(c.x + x * cos - y * sin, c.y + x * sin + y * cos),
                [u, v],
            )
        };
        let [u0, v0, u1, v1] = uv;
        let pts = [
            corner(-1.0, -1.0, u0, v0),
            corner(1.0, -1.0, u1, v0),
            corner(1.0, 1.0, u1, v1),
            corner(-1.0, 1.0, u0, v1),
        ];
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.triangles(
            pm,
            SPRITE,
            [255, 255, 255, a],
            &pts,
            [0, 1, 2, 0, 2, 3].into_iter(),
        );
    }

    /// Something painted at the device's own pixels (lettering), its origin at `at`, on whole device pixels.
    pub fn painted(&mut self, pm: &Arc<Pixmap>, origin: (f64, f64), dpr: f64, at: Pt, alpha: f64) {
        let (w, h) = (pm.width() as f64 / dpr, pm.height() as f64 / dpr);
        let whole = |v: f64| (v * dpr).round() / dpr;
        let c = Pt::new(
            whole(at.x) - origin.0 / dpr + w / 2.0,
            whole(at.y) - origin.1 / dpr + h / 2.0,
        );
        self.image(pm, c, w, h, 0.0, alpha);
    }
}

/// Enough sides for a round of radius `r` px to look round.
fn sides(r: f64) -> u32 {
    ((r.max(1.0) * 2.5).sqrt() * 4.0).clamp(10.0, 72.0) as u32
}

fn on_ellipse(c: Pt, rx: f64, ry: f64, ang: f64, i: u32, n: u32) -> Pt {
    let (sin, cos) = ang.sin_cos();
    let (y, x) = (TAU * i as f64 / n as f64).sin_cos();
    let (x, y) = (x * rx, y * ry);
    Pt::new(c.x + x * cos - y * sin, c.y + x * sin + y * cos)
}

/// The triangles of a band whose edge points alternate from side to side, `n` pairs, closed into a loop or open.
fn ribbon(n: u32, closed: bool) -> impl Iterator<Item = u32> {
    (0..if closed { n } else { n - 1 }).flat_map(move |i| {
        let (a, b) = (2 * i, 2 * ((i + 1) % n));
        [a, a + 1, b + 1, a, b + 1, b]
    })
}
