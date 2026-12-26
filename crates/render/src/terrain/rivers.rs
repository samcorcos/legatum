//! Rivers along hex edges, painted into the chunks as the web map paints them: a port of `app/src/map/riverArt.ts`
//! (`buildRiverNetwork`: the edge-and-vertex network, mouths on the coast, discharge from headwaters down, softened
//! corners, meander and widths; `drawRivers`: five tapered watercolour strokes). Each short step of a stroke is its
//! own round-capped line on the web, so its caps overlap the next step's; here each step is one capsule, composited
//! in the same order.

use std::collections::HashMap;

use legatum_core::view::TileView;

use super::geom::corners;
use super::sprite::{Canvas, premul};
use super::style::K;
use crate::noise::{HEX_SIZE, center_x, center_y, neighbor_index};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pt {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    Temperate,
    Arid,
    Alpine,
}

/// One quadratic piece of a river, with its widths at either end (world px).
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    p0: Pt,
    pc: Pt,
    p1: Pt,
    w0: f64,
    w1: f64,
    estuary: bool,
    biome: Biome,
    /// Bounding box (world px).
    pub rect: [f64; 4],
}

impl Curve {
    /// A compact signature (`curveSig`), to tell which curves changed between two networks.
    pub fn sig(&self) -> [i64; 10] {
        let q = |v: f64| crate::noise::js_round(v * 10.0) as i64;
        [
            q(self.p0.x),
            q(self.p0.y),
            q(self.pc.x),
            q(self.pc.y),
            q(self.p1.x),
            q(self.p1.y),
            q(self.w0),
            q(self.w1),
            self.biome as i64,
            self.estuary as i64,
        ]
    }
}

/// How far the meander can carry a curve past its box.
pub const WARP_PAD: f64 = 12.0 * K;

struct Vertex {
    x: f64,
    y: f64,
    wx: f64,
    wy: f64,
    mouth: bool,
    water_dir: Option<Pt>,
    edges: Vec<usize>,
    dist: f64,
    discharge: f64,
}

struct Edge {
    v0: usize,
    v1: usize,
    mx: f64,
    my: f64,
    w0: f64,
    wm: f64,
    w1: f64,
    biome: Biome,
}

/// JS `ToInt32` of a double (`x | 0`).
fn to_i32(x: f64) -> i32 {
    (x.trunc() as i128).rem_euclid(1 << 32) as u32 as i32
}

/// Deterministic hash in [-1, 1] (`hash2`). The web multiplies in doubles before `| 0`, so the second product
/// loses its low bits as the web's does.
fn hash2(ix: i64, iy: i64, salt: i64) -> f64 {
    let h = to_i32(
        ix as f64 * 374_761_393.0 + iy as f64 * 668_265_263.0 + salt as f64 * 1_442_695_041.0,
    );
    let h = to_i32((h ^ ((h as u32) >> 13) as i32) as f64 * 1_274_126_177.0);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4_294_967_295.0 * 2.0 - 1.0
}

fn round(v: f64) -> i64 {
    crate::noise::js_round(v) as i64
}

fn width_from_discharge(discharge: f64, headwater: bool) -> f64 {
    if headwater {
        0.7 * K
    } else {
        (4.8 * K).min((1.45 + discharge.max(0.0).sqrt() * 0.95) * K)
    }
}

fn meander(x: f64, y: f64, s: f64) -> Pt {
    let dx = (y * 0.068 + x * 0.029).sin() * 5.4
        + (y * 0.145 - x * 0.092).cos() * 2.6
        + (y * 0.29 + x * 0.23).sin() * 0.95;
    let dy = (x * 0.064 - y * 0.031).cos() * 5.4
        + (x * 0.138 + y * 0.097).sin() * 2.6
        + (x * 0.27 - y * 0.24).cos() * 0.95;
    Pt {
        x: dx * K * s,
        y: dy * K * s,
    }
}

fn is_water(t: Option<&TileView>) -> bool {
    use legatum_core::types::Terrain;
    matches!(
        t.and_then(|t| t.terrain),
        Some(Terrain::Ocean | Terrain::Coast)
    )
}

/// `buildRiverNetwork` over the explored tiles: every river curve, in the web's order.
pub fn build(tiles: &[TileView], w: i32, h: i32) -> Vec<Curve> {
    use legatum_core::types::Terrain;
    let mut by_key: HashMap<(i64, i64), usize> = HashMap::new();
    let mut verts: Vec<Vertex> = Vec::new();
    let mut edge_keys: std::collections::HashSet<(usize, usize)> = Default::default();
    let mut edges: Vec<Edge> = Vec::new();
    let mut mouth_vec: HashMap<usize, (f64, f64)> = HashMap::new();
    let cr = corners();
    let mut vertex = |verts: &mut Vec<Vertex>, x: f64, y: f64| -> usize {
        let (qx, qy) = (round(x * 4.0), round(y * 4.0));
        if let Some(&id) = by_key.get(&(qx, qy)) {
            return id;
        }
        let id = verts.len();
        verts.push(Vertex {
            x,
            y,
            wx: x + hash2(qx, qy, 11) * 4.2 * K,
            wy: y + hash2(qx, qy, 29) * 4.2 * K,
            mouth: false,
            water_dir: None,
            edges: Vec::new(),
            dist: 1e9,
            discharge: 1.0,
        });
        by_key.insert((qx, qy), id);
        id
    };
    for (i, t) in tiles.iter().enumerate() {
        let mask = t.river;
        if mask == 0 || !t.explored {
            continue;
        }
        let (cx, cy) = (center_x(i, w), center_y(i, w));
        for d in 0..6 {
            if mask & (1 << d) == 0 {
                continue;
            }
            // Core direction d (E, NE, NW, W, SW, SE) is grid edge (6 - d) % 6.
            let e = (6 - d) % 6;
            let (c0, c1) = (cr[e], cr[(e + 1) % 6]);
            let v0 = vertex(&mut verts, cx + c0[0] * HEX_SIZE, cy + c0[1] * HEX_SIZE);
            let v1 = vertex(&mut verts, cx + c1[0] * HEX_SIZE, cy + c1[1] * HEX_SIZE);
            for (vid, corner) in [(v0, e), (v1, (e + 1) % 6)] {
                let (vx, vy) = (verts[vid].x, verts[vid].y);
                for adj in [corner, (corner + 5) % 6] {
                    if let Some(nb) = neighbor_index(i, adj, w, h)
                        && is_water(tiles.get(nb))
                    {
                        verts[vid].mouth = true;
                        let acc = mouth_vec.entry(vid).or_insert((0.0, 0.0));
                        acc.0 += center_x(nb, w) - vx;
                        acc.1 += center_y(nb, w) - vy;
                    }
                }
            }
            let key = (v0.min(v1), v0.max(v1));
            if !edge_keys.insert(key) {
                continue;
            }
            let (a, b) = (&verts[v0], &verts[v1]);
            let (mid_x, mid_y) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let (ex, ey) = (b.x - a.x, b.y - a.y);
            let len = match ex.hypot(ey) {
                0.0 => 1.0,
                l => l,
            };
            let perp = hash2(round(mid_x * 2.0), round(mid_y * 2.0), 47) * 5.2 * K;
            let t2 = neighbor_index(i, e, w, h).and_then(|j| tiles[j].terrain);
            let either = |x: Terrain| t.terrain == Some(x) || t2 == Some(x);
            let biome = if either(Terrain::Tundra) || either(Terrain::Mountains) {
                Biome::Alpine
            } else if either(Terrain::Desert) {
                Biome::Arid
            } else {
                Biome::Temperate
            };
            let eid = edges.len();
            edges.push(Edge {
                v0,
                v1,
                mx: mid_x + (-ey / len) * perp,
                my: mid_y + (ex / len) * perp,
                w0: 2.0 * K,
                wm: 2.0 * K,
                w1: 2.0 * K,
                biome,
            });
            verts[v0].edges.push(eid);
            verts[v1].edges.push(eid);
        }
    }
    if edges.is_empty() {
        return Vec::new();
    }
    for (id, v) in verts.iter_mut().enumerate() {
        if v.mouth {
            v.wx = v.x;
            v.wy = v.y;
            if let Some(&(dx, dy)) = mouth_vec.get(&id) {
                let len = match dx.hypot(dy) {
                    0.0 => 1.0,
                    l => l,
                };
                v.water_dir = Some(Pt {
                    x: dx / len,
                    y: dy / len,
                });
            }
        }
    }
    // Distance from the mouths, breadth first.
    let mut queue: Vec<usize> = Vec::new();
    for (id, v) in verts.iter_mut().enumerate() {
        if v.mouth {
            v.dist = 0.0;
            queue.push(id);
        }
    }
    let mut qi = 0;
    while qi < queue.len() {
        let vid = queue[qi];
        qi += 1;
        let d = verts[vid].dist;
        for k in 0..verts[vid].edges.len() {
            let e = &edges[verts[vid].edges[k]];
            let nb = if e.v0 == vid { e.v1 } else { e.v0 };
            if verts[nb].dist > d + 1.0 {
                verts[nb].dist = d + 1.0;
                queue.push(nb);
            }
        }
    }
    // Discharge, headwaters first (a stable sort, as the web's).
    let mut order: Vec<usize> = (0..verts.len()).collect();
    order.sort_by(|&a, &b| verts[b].dist.total_cmp(&verts[a].dist));
    for vid in order {
        if verts[vid].mouth {
            continue;
        }
        let (mut best, mut best_d) = (None, verts[vid].dist);
        for &eid in &verts[vid].edges {
            let e = &edges[eid];
            let nb = if e.v0 == vid { e.v1 } else { e.v0 };
            if verts[nb].dist < best_d {
                best_d = verts[nb].dist;
                best = Some(nb);
            }
        }
        if let Some(b) = best {
            verts[b].discharge += verts[vid].discharge;
        }
    }
    // Soften the corners of two-edge vertices a little.
    let next: Vec<(f64, f64)> = verts
        .iter()
        .enumerate()
        .map(|(id, v)| {
            if v.mouth || v.edges.len() != 2 {
                return (v.wx, v.wy);
            }
            let other = |eid: usize| {
                let e = &edges[eid];
                &verts[if e.v0 == id { e.v1 } else { e.v0 }]
            };
            let (a, b) = (other(v.edges[0]), other(v.edges[1]));
            let (ax, ay) = ((a.wx + b.wx) * 0.5, (a.wy + b.wy) * 0.5);
            (v.wx * 0.78 + ax * 0.22, v.wy * 0.78 + ay * 0.22)
        })
        .collect();
    for (v, (x, y)) in verts.iter_mut().zip(next) {
        v.wx = x;
        v.wy = y;
    }
    for e in &mut edges {
        let (a, b) = (&verts[e.v0], &verts[e.v1]);
        let (mid_x, mid_y) = ((a.wx + b.wx) * 0.5, (a.wy + b.wy) * 0.5);
        let (ex, ey) = (b.wx - a.wx, b.wy - a.wy);
        let len = match ex.hypot(ey) {
            0.0 => 1.0,
            l => l,
        };
        let perp = hash2(round(mid_x * 2.0), round(mid_y * 2.0), 47) * 5.8 * K;
        e.mx = mid_x + (-ey / len) * perp;
        e.my = mid_y + (ex / len) * perp;
        e.w0 = width_from_discharge(a.discharge, a.edges.len() == 1 && !a.mouth);
        e.w1 = width_from_discharge(b.discharge, b.edges.len() == 1 && !b.mouth);
        e.wm = (e.w0 + e.w1) * 0.5;
    }
    let mut curves = Vec::new();
    let mut push = |p0: Pt, pc: Pt, p1: Pt, w0: f64, w1: f64, biome: Biome, estuary: bool| {
        let pad = w0.max(w1) * 2.5 + 4.0 * K;
        curves.push(Curve {
            p0,
            pc,
            p1,
            w0,
            w1,
            estuary,
            biome,
            rect: [
                p0.x.min(pc.x).min(p1.x) - pad,
                p0.y.min(pc.y).min(p1.y) - pad,
                p0.x.max(pc.x).max(p1.x) + pad,
                p0.y.max(pc.y).max(p1.y) + pad,
            ],
        });
    };
    for (id, v) in verts.iter().enumerate() {
        let vp = Pt { x: v.wx, y: v.wy };
        let em = |e: &Edge| Pt { x: e.mx, y: e.my };
        let half = |e: &Edge| Pt {
            x: (e.mx + v.wx) * 0.5,
            y: (e.my + v.wy) * 0.5,
        };
        let tip = |d: Pt| Pt {
            x: v.wx + d.x * HEX_SIZE * 0.34,
            y: v.wy + d.y * HEX_SIZE * 0.34,
        };
        match v.edges.len() {
            2 => {
                let (e0, e1) = (&edges[v.edges[0]], &edges[v.edges[1]]);
                push(em(e0), vp, em(e1), e0.wm, e1.wm, e0.biome, false);
            }
            1 => {
                let e = &edges[v.edges[0]];
                let vw = if e.v0 == id { e.w0 } else { e.w1 };
                match (v.mouth, v.water_dir) {
                    (true, Some(d)) => push(em(e), vp, tip(d), e.wm, vw * 1.18, e.biome, true),
                    _ => push(vp, half(e), em(e), vw, e.wm, e.biome, false),
                }
            }
            n if n >= 3 => {
                let vw = width_from_discharge(v.discharge, false);
                for &eid in &v.edges {
                    let e = &edges[eid];
                    push(em(e), half(e), vp, e.wm, vw, e.biome, false);
                }
                if let (true, Some(d)) = (v.mouth, v.water_dir) {
                    let t = tip(d);
                    let mid = Pt {
                        x: (v.wx + t.x) * 0.5,
                        y: (v.wy + t.y) * 0.5,
                    };
                    push(vp, mid, t, vw, vw * 1.18, edges[v.edges[0]].biome, true);
                }
            }
            _ => {}
        }
    }
    curves
}

fn quad(p0: Pt, pc: Pt, p1: Pt, t: f64) -> Pt {
    let u = 1.0 - t;
    Pt {
        x: u * u * p0.x + 2.0 * u * t * pc.x + t * t * p1.x,
        y: u * u * p0.y + 2.0 * u * t * pc.y + t * t * p1.y,
    }
}

fn organic(c: &Curve, t: f64, warp: f64, taper: bool) -> Pt {
    let b = quad(c.p0, c.pc, c.p1, t);
    if warp <= 0.0 {
        return b;
    }
    let s = if taper { warp * (1.0 - t) } else { warp };
    let m = meander(b.x, b.y, s);
    Pt {
        x: b.x + m.x,
        y: b.y + m.y,
    }
}

fn width_mod(p: Pt) -> f64 {
    1.0 + (p.x * 0.095 - p.y * 0.082).sin() * 0.22 + (p.x * 0.19 + p.y * 0.16).cos() * 0.12
}

/// The chunk being painted: world to device px.
pub struct View {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub s: f64,
    /// One CSS pixel in world units.
    pub px: f64,
}

/// One pre-sampled river stroke capsule in device px.
pub struct RiverCapsule {
    a: (f64, f64),
    b: (f64, f64),
    r: f64,
    col: super::raster::Px,
    ymin: f64,
    ymax: f64,
}

/// Precomputed river stroke capsules for one chunk, ready to replay across parallel row bands without re-evaluating
/// meander trig per band.
pub fn prepare(curves: &[Curve], v: &View) -> Vec<RiverCapsule> {
    let vis: Vec<&Curve> = curves
        .iter()
        .filter(|c| {
            !(c.rect[2] + WARP_PAD < v.x0
                || c.rect[0] - WARP_PAD > v.x1
                || c.rect[3] + WARP_PAD < v.y0
                || c.rect[1] - WARP_PAD > v.y1)
        })
        .collect();
    if vis.is_empty() {
        return Vec::new();
    }
    let min_w = (0.95 * K).max(1.05 * v.px);
    let w_at = |w: f64| w.max(min_w);
    let mut out = Vec::with_capacity(vis.len() * 60);
    #[allow(clippy::too_many_arguments)]
    let mut stroke = |c: &Curve,
                      w0: f64,
                      w1: f64,
                      off: (f64, f64),
                      steps: usize,
                      warp: f64,
                      taper: bool,
                      col: [u8; 3],
                      a: f32| {
        let col = premul(col, a);
        let dev = |p: Pt| ((p.x + off.0 - v.x0) * v.s, (p.y + off.1 - v.y0) * v.s);
        let mut prev = organic(c, 0.0, warp, taper);
        let mut prev_dev = dev(prev);
        for k in 1..=steps {
            let t = k as f64 / steps as f64;
            let next = organic(c, t, warp, taper);
            let next_dev = dev(next);
            let tm = (k as f64 - 0.5) / steps as f64;
            let mid = Pt {
                x: (prev.x + next.x) * 0.5,
                y: (prev.y + next.y) * 0.5,
            };
            let lw = (0.4f64).max((w0 + (w1 - w0) * tm) * width_mod(mid));
            let r = lw * v.s * 0.5;
            let ymin = prev_dev.1.min(next_dev.1) - r - 1.0;
            let ymax = prev_dev.1.max(next_dev.1) + r + 1.0;
            out.push(RiverCapsule {
                a: prev_dev,
                b: next_dev,
                r,
                col,
                ymin,
                ymax,
            });
            prev = next;
            prev_dev = next_dev;
        }
    };
    // 1. The green floodplain.
    for c in vis.iter().filter(|c| !c.estuary) {
        stroke(
            c,
            w_at(c.w0) * 2.8,
            w_at(c.w1) * 2.8,
            (0.0, 0.0),
            12,
            0.92,
            false,
            [88, 110, 64],
            0.24,
        );
    }
    // 2. The silty bank.
    for c in vis.iter().filter(|c| !c.estuary) {
        stroke(
            c,
            w_at(c.w0) * 1.65,
            w_at(c.w1) * 1.65,
            (-0.45 * K, -0.35 * K),
            12,
            1.0,
            false,
            [174, 166, 134],
            0.28,
        );
    }
    // 3. The bank's shadow.
    let sh = 0.55 * K;
    for c in vis.iter().filter(|c| !c.estuary) {
        stroke(
            c,
            w_at(c.w0) * 1.28,
            w_at(c.w1) * 1.28,
            (sh, sh),
            12,
            1.0,
            false,
            [54, 62, 52],
            0.34,
        );
    }
    // 4. The water, by biome; an estuary pales into the shallows.
    for c in &vis {
        if c.estuary {
            stroke(
                c,
                w_at(c.w0) * 1.05,
                w_at(c.w1) * 1.75,
                (0.0, 0.0),
                8,
                1.0,
                true,
                [136, 164, 166],
                0.92,
            );
        } else {
            let col = match c.biome {
                Biome::Temperate => [92, 122, 118],
                Biome::Arid => [78, 112, 98],
                Biome::Alpine => [104, 134, 142],
            };
            stroke(
                c,
                w_at(c.w0),
                w_at(c.w1),
                (0.0, 0.0),
                12,
                1.0,
                false,
                col,
                0.92,
            );
        }
    }
    // 5. The deeper channel.
    for c in vis.iter().filter(|c| !c.estuary) {
        let (col, a) = match c.biome {
            Biome::Temperate => ([60, 88, 86], 0.58),
            Biome::Arid => ([48, 80, 68], 0.60),
            Biome::Alpine => ([70, 100, 110], 0.56),
        };
        stroke(
            c,
            w_at(c.w0) * 0.54,
            w_at(c.w1) * 0.54,
            (0.0, 0.0),
            12,
            1.04,
            false,
            col,
            a,
        );
    }
    out
}

/// Replay [`prepare`]d capsules clipped to `out`'s row band.
pub fn draw_prepared(out: &mut Canvas, capsules: &[RiverCapsule]) {
    let band_top = out.y0 as f64;
    let band_bot = (out.y0 + out.h) as f64;
    for cap in capsules {
        if cap.ymax < band_top || cap.ymin > band_bot {
            continue;
        }
        out.capsule(cap.a, cap.b, cap.r, cap.col);
    }
}

/// `drawRivers` for the curves reaching the chunk.
pub fn draw(out: &mut Canvas, curves: &[Curve], v: &View) {
    let capsules = prepare(curves, v);
    draw_prepared(out, &capsules);
}
