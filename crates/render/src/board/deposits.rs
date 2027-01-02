//! Mineral deposit outcrops embedded in hills and mineral-bearing tiles.
//!
//! Each visible mineral deposit (`Copper`, `Iron`, `Stone`, `Coal`, `Niter`, `Silicon`) gets its own
//! geological silhouette and atlas-muted mineral palette built as a self-contained procedural [`Pack`],
//! so outcrops share the board's lighting, shadows, ground-blend skirts, and fog washing without extra
//! asset fetches. Outcrops are placed only for mineral deposits already present in the seat's filtered
//! [`Sight`]: one bold main outcrop embedded in the camera-facing front hillside (clear of an infantry
//! base and well inside its own hex), paired with a compact companion rock on the same front sector
//! that stays clearly inside the hex edge while clearing even the widest unit base (`20 + 1`). At draw
//! time, [`Outcrop::clear_scale`] shrinks or skips any outcrop entered by an active unit stand in `room`.
use super::pack::{Corner, Level, Model, Pack, Pictures};
use super::packets::{Deposit, Sight};
use super::scatter::{self, from_road};
use crate::geom;
use crate::noise::rnd;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, PI, TAU};
use std::sync::OnceLock;
use wgpu::{Extent3d, Queue, TexelCopyBufferLayout, TexelCopyTextureInfo};

pub const PACK_NAME: &str = "deposits";
/// Clearance from hex center for the widest unit manifest base (radius 20.0 + 1.0 margin).
pub const WIDE_STAND: f32 = 21.0;
/// Minimum clearance from hex center for the main outcrop so it clears an infantry base
/// (`10.836 + 1.0`) while remaining embedded in the camera-facing hillside; runtime
/// [`Outcrop::clear_scale`] shrinks or skips it when a wider unit stands on the tile.
pub const UNIT_STAND: f32 = 12.2;
/// Maximum hex-edge coordinate for the main outcrop (well inside the 31.18 hex border).
pub const MAIN_HEX_LIMIT: f32 = 26.5;
/// Maximum hex-edge coordinate for the compact outer companion rock, keeping it clearly on its
/// own side of the 31.18 hex border (~4 units of margin inside the edge).
pub const SIDE_HEX_LIMIT: f32 = 27.2;
/// Minimum shrink ratio before [`Outcrop::clear_scale`] skips an outcrop covered by a unit stand.
const MIN_SHRINK: f32 = 0.25;
const TEX_W: u32 = 256;
const BAND_H: u32 = 64;
const TEX_H: u32 = BAND_H * 6;
/// Buried skirt depth so larger main outcrops stay half-buried in steep hill slopes even at 20° lean.
const SKIRT_Z: f32 = -5.2;

const ALL_DEPOSITS: [Deposit; 6] = [
    Deposit::Stone,
    Deposit::Copper,
    Deposit::Iron,
    Deposit::Coal,
    Deposit::Niter,
    Deposit::Silicon,
];

/// One mineral outcrop standing on a tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcrop {
    pub tile: u32,
    pub deposit: Deposit,
    pub main: bool,
    pub at: [f32; 2],
    pub scale: f32,
    pub turn: f32,
    /// Clear footprint radius in map units, for tufts and trees to keep clear of it.
    pub radius: f32,
}

impl Outcrop {
    pub fn model(&self) -> &'static str {
        model_name(self.deposit, self.main)
    }

    /// Scale to draw this outcrop at so its full rotated footprint stays at least `s.base + 1.0`
    /// from every unit stand in `room`. Shrinks down to [`MIN_SHRINK`] of `self.scale`, or returns
    /// `None` to skip the outcrop if a stand covers it.
    pub fn clear_scale(&self, room: &[scatter::Stand]) -> Option<f32> {
        let mut scale = self.scale;
        let min_scale = self.scale * MIN_SHRINK;
        let model_r = footprint(self.deposit, self.main).radius;
        for s in room {
            let need = s.base + 1.0;
            let rel = [self.at[0] - s.at[0], self.at[1] - s.at[1]];
            let center_dist = rel[0].hypot(rel[1]);
            if center_dist >= need + model_r * scale {
                continue;
            }
            if center_dist < need + 0.25 {
                return None;
            }
            if nearest_to_origin(self.deposit, self.main, rel, scale, self.turn) >= need {
                continue;
            }
            if nearest_to_origin(self.deposit, self.main, rel, min_scale, self.turn) < need {
                return None;
            }
            let (mut lo, mut hi) = (min_scale, scale);
            for _ in 0..8 {
                let mid = 0.5 * (lo + hi);
                if nearest_to_origin(self.deposit, self.main, rel, mid, self.turn) >= need {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            scale = lo;
        }
        Some(scale)
    }
}

pub fn model_name(deposit: Deposit, main: bool) -> &'static str {
    match (deposit, main) {
        (Deposit::Stone, true) => "stone-main",
        (Deposit::Stone, false) => "stone-side",
        (Deposit::Copper, true) => "copper-main",
        (Deposit::Copper, false) => "copper-side",
        (Deposit::Iron, true) => "iron-main",
        (Deposit::Iron, false) => "iron-side",
        (Deposit::Coal, true) => "coal-main",
        (Deposit::Coal, false) => "coal-side",
        (Deposit::Niter, true) => "niter-main",
        (Deposit::Niter, false) => "niter-side",
        (Deposit::Silicon, true) => "silicon-main",
        (Deposit::Silicon, false) => "silicon-side",
    }
}

fn band_index(deposit: Deposit) -> u32 {
    match deposit {
        Deposit::Stone => 0,
        Deposit::Copper => 1,
        Deposit::Iron => 2,
        Deposit::Coal => 3,
        Deposit::Niter => 4,
        Deposit::Silicon => 5,
    }
}

/// Maps local `(u, v)` in `[0, 1]` into the mineral's horizontal strip on the procedural atlas.
fn uv_in_band(deposit: Deposit, u: f32, v: f32) -> [u16; 2] {
    let b = band_index(deposit) as f32;
    let margin = 1.5 / BAND_H as f32;
    let v_local = margin + v.clamp(0., 1.) * (1. - 2. * margin);
    let v_atlas = (b + v_local) / 6.;
    [
        (u.rem_euclid(1.) * u16::MAX as f32).round() as u16,
        (v_atlas.clamp(0., 1.) * u16::MAX as f32).round() as u16,
    ]
}

fn norm_i8(n: [f32; 3], ao: f32) -> [i8; 4] {
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-5);
    let q = |v: f32| (v / len * 127.).round().clamp(-127., 127.) as i8;
    [
        q(n[0]),
        q(n[1]),
        q(n[2]),
        (ao.clamp(0., 1.) * 127.).round() as i8,
    ]
}

fn ground_blend(z: f32) -> u8 {
    // Smoothly melts the buried foot into the hillside paint; upper faces show pure mineral colour.
    let t = ((0.65 - z) / 2.6).clamp(0., 1.);
    (t * t * (3. - 2. * t) * 215.).round() as u8
}

#[derive(Clone, Copy)]
struct RockStyle {
    flat_top: f32,
    jagged: f32,
    gloss: u8,
}

#[derive(Clone, Copy)]
struct RockLobe {
    offset: [f32; 2],
    size: [f32; 3],
    yaw: f32,
    sides: usize,
    v_range: [f32; 2],
    seed: i64,
}

#[derive(Clone, Copy)]
struct CrystalSpire {
    base: [f32; 3],
    radius: f32,
    shaft: f32,
    tip_extra: f32,
    lean: [f32; 2],
    yaw: f32,
    gloss: u8,
}

struct ModelSpec {
    style: RockStyle,
    lobes: &'static [RockLobe],
    crystals: &'static [CrystalSpire],
}

/// Rock-lobe and crystal tables for each `(deposit, main)`.
/// `main` models are bold hillside-embedded clusters readable at zoom 0.9 without medallions;
/// `side` models are compact companion rocks that clear even a radius-20 unit base (`WIDE_STAND`)
/// while remaining well inside `SIDE_HEX_LIMIT`.
fn model_spec(deposit: Deposit, main: bool) -> ModelSpec {
    const fn lobe(
        offset: [f32; 2],
        size: [f32; 3],
        yaw: f32,
        sides: usize,
        v_range: [f32; 2],
        seed: i64,
    ) -> RockLobe {
        RockLobe {
            offset,
            size,
            yaw,
            sides,
            v_range,
            seed,
        }
    }
    const fn spire(
        base: [f32; 3],
        radius: f32,
        shaft: f32,
        tip_extra: f32,
        lean: [f32; 2],
        yaw: f32,
        gloss: u8,
    ) -> CrystalSpire {
        CrystalSpire {
            base,
            radius,
            shaft,
            tip_extra,
            lean,
            yaw,
            gloss,
        }
    }

    // Pale bedded limestone ledges: stepped sedimentary slabs emerging from the slope.
    const STONE: RockStyle = RockStyle {
        flat_top: 0.62,
        jagged: 0.70,
        gloss: 22,
    };
    const STONE_MAIN: &[RockLobe] = &[
        lobe([-0.5, 0.2], [6.4, 4.1, 5.8], 0.14, 8, [0.0, 1.0], 101),
        lobe([3.5, -0.7], [4.7, 3.1, 4.1], -0.22, 7, [0.0, 0.95], 102),
        lobe([-3.8, -0.6], [3.7, 2.6, 3.1], 0.42, 6, [0.0, 0.90], 103),
    ];
    const STONE_SIDE: &[RockLobe] = &[
        lobe([0.0, 0.0], [3.4, 2.4, 3.3], 0.22, 7, [0.0, 1.0], 104),
        lobe([1.7, 0.4], [2.0, 1.5, 2.2], -0.28, 6, [0.0, 0.92], 105),
    ];

    // Antique weathered bronze-copper crags with calm dusty sage-verdigris patina.
    const COPPER: RockStyle = RockStyle {
        flat_top: 0.20,
        jagged: 0.88,
        gloss: 72,
    };
    const COPPER_MAIN: &[RockLobe] = &[
        lobe([0.0, 0.0], [6.0, 4.0, 7.2], 0.18, 8, [0.0, 1.0], 201),
        lobe([3.6, 0.7], [4.2, 2.9, 5.1], 0.65, 7, [0.0, 1.0], 202),
        lobe([-3.5, -0.8], [3.8, 2.7, 4.3], -0.45, 7, [0.0, 0.96], 203),
    ];
    const COPPER_SIDE: &[RockLobe] = &[
        lobe([0.0, 0.0], [3.2, 2.3, 4.0], -0.20, 7, [0.0, 1.0], 204),
        lobe([-1.7, 0.4], [1.9, 1.5, 2.6], 0.44, 6, [0.0, 0.95], 205),
    ];

    // Medium-dark metallic gunmetal iron-slate & restrained dark ferric rust-umber blocky ore ledges.
    const IRON: RockStyle = RockStyle {
        flat_top: 0.45,
        jagged: 0.76,
        gloss: 62,
    };
    const IRON_MAIN: &[RockLobe] = &[
        lobe([-0.4, 0.1], [6.1, 4.1, 6.6], -0.14, 7, [0.0, 1.0], 301),
        lobe([3.7, -0.7], [4.3, 3.0, 4.9], 0.36, 6, [0.0, 1.0], 302),
        lobe([-3.5, 0.8], [3.6, 2.6, 3.9], -0.52, 6, [0.0, 0.94], 303),
    ];
    const IRON_SIDE: &[RockLobe] = &[
        lobe([0.0, 0.0], [3.3, 2.4, 3.8], 0.18, 7, [0.0, 1.0], 304),
        lobe([1.7, -0.4], [1.9, 1.5, 2.5], -0.36, 6, [0.0, 0.92], 305),
    ];

    // Glossy charcoal-black cleaved anthracite coal seams & chunky lumps.
    const COAL: RockStyle = RockStyle {
        flat_top: 0.36,
        jagged: 0.82,
        gloss: 142,
    };
    const COAL_MAIN: &[RockLobe] = &[
        lobe([0.0, 0.0], [5.9, 4.1, 6.3], 0.12, 8, [0.0, 1.0], 401),
        lobe([-3.5, 0.8], [4.0, 2.9, 4.6], 0.55, 7, [0.0, 1.0], 402),
        lobe([3.6, -0.7], [3.8, 2.7, 4.2], -0.38, 7, [0.0, 0.96], 403),
    ];
    const COAL_SIDE: &[RockLobe] = &[
        lobe([0.0, 0.0], [3.2, 2.3, 3.6], -0.24, 7, [0.0, 1.0], 404),
        lobe([-1.6, -0.4], [1.9, 1.5, 2.4], 0.38, 6, [0.0, 0.94], 405),
    ];

    // Rugged dark-umber rock crag streaked with chalky saltpetre crust & jagged efflorescence.
    const NITER: RockStyle = RockStyle {
        flat_top: 0.18,
        jagged: 0.86,
        gloss: 26,
    };
    const NITER_MAIN: &[RockLobe] = &[
        lobe([-0.3, 0.1], [6.1, 3.8, 5.9], 0.20, 8, [0.0, 0.88], 501),
        lobe([3.4, 0.8], [4.2, 2.8, 4.3], -0.35, 7, [0.0, 0.86], 502),
        lobe([-3.6, -0.7], [3.6, 2.5, 3.5], 0.52, 6, [0.0, 0.82], 503),
    ];
    const NITER_MAIN_CRYSTALS: &[CrystalSpire] = &[
        spire([0.6, -0.2, 2.1], 1.28, 2.3, 1.15, [0.22, -0.14], 0.4, 36),
        spire([-1.6, 0.5, 1.8], 1.10, 1.9, 1.00, [-0.26, 0.14], 1.6, 36),
    ];
    const NITER_SIDE: &[RockLobe] = &[
        lobe([0.0, 0.0], [3.2, 2.2, 3.4], -0.18, 7, [0.0, 0.86], 504),
        lobe([1.7, -0.4], [1.9, 1.4, 2.3], 0.42, 6, [0.0, 0.84], 505),
    ];
    const NITER_SIDE_CRYSTALS: &[CrystalSpire] = &[spire(
        [-0.2, 0.1, 1.3],
        0.78,
        1.4,
        0.72,
        [-0.18, -0.16],
        0.9,
        36,
    )];

    // Cool slate-granite host boulder with bold hexagonal blue-white quartz crystal spires.
    const SILICON: RockStyle = RockStyle {
        flat_top: 0.48,
        jagged: 0.66,
        gloss: 28,
    };
    const SILICON_MAIN: &[RockLobe] = &[
        lobe([0.0, 0.0], [5.8, 4.1, 4.0], 0.14, 8, [0.0, 0.33], 601),
        lobe([3.3, 0.7], [3.7, 2.8, 2.9], -0.35, 6, [0.0, 0.33], 602),
    ];
    const SILICON_MAIN_CRYSTALS: &[CrystalSpire] = &[
        spire([0.1, -0.1, 2.0], 1.88, 5.2, 2.20, [0.08, -0.08], 0.2, 174),
        spire([-2.1, 0.5, 1.5], 1.48, 4.1, 1.80, [-0.26, 0.12], 1.1, 174),
        spire([2.2, 0.4, 1.4], 1.38, 3.6, 1.65, [0.24, 0.14], 2.0, 174),
        spire([-0.6, -1.3, 1.3], 1.15, 3.0, 1.40, [-0.10, -0.22], 0.7, 174),
    ];
    const SILICON_SIDE: &[RockLobe] = &[lobe(
        [0.0, 0.0],
        [3.1, 2.3, 2.4],
        -0.20,
        7,
        [0.0, 0.33],
        603,
    )];
    const SILICON_SIDE_CRYSTALS: &[CrystalSpire] = &[
        spire([0.0, 0.0, 1.2], 1.12, 3.1, 1.45, [0.14, -0.12], 0.5, 174),
        spire([-1.0, 0.4, 0.9], 0.84, 2.2, 1.05, [-0.22, 0.16], 1.7, 174),
    ];

    match (deposit, main) {
        (Deposit::Stone, true) => ModelSpec {
            style: STONE,
            lobes: STONE_MAIN,
            crystals: &[],
        },
        (Deposit::Stone, false) => ModelSpec {
            style: STONE,
            lobes: STONE_SIDE,
            crystals: &[],
        },
        (Deposit::Copper, true) => ModelSpec {
            style: COPPER,
            lobes: COPPER_MAIN,
            crystals: &[],
        },
        (Deposit::Copper, false) => ModelSpec {
            style: COPPER,
            lobes: COPPER_SIDE,
            crystals: &[],
        },
        (Deposit::Iron, true) => ModelSpec {
            style: IRON,
            lobes: IRON_MAIN,
            crystals: &[],
        },
        (Deposit::Iron, false) => ModelSpec {
            style: IRON,
            lobes: IRON_SIDE,
            crystals: &[],
        },
        (Deposit::Coal, true) => ModelSpec {
            style: COAL,
            lobes: COAL_MAIN,
            crystals: &[],
        },
        (Deposit::Coal, false) => ModelSpec {
            style: COAL,
            lobes: COAL_SIDE,
            crystals: &[],
        },
        (Deposit::Niter, true) => ModelSpec {
            style: NITER,
            lobes: NITER_MAIN,
            crystals: NITER_MAIN_CRYSTALS,
        },
        (Deposit::Niter, false) => ModelSpec {
            style: NITER,
            lobes: NITER_SIDE,
            crystals: NITER_SIDE_CRYSTALS,
        },
        (Deposit::Silicon, true) => ModelSpec {
            style: SILICON,
            lobes: SILICON_MAIN,
            crystals: SILICON_MAIN_CRYSTALS,
        },
        (Deposit::Silicon, false) => ModelSpec {
            style: SILICON,
            lobes: SILICON_SIDE,
            crystals: SILICON_SIDE_CRYSTALS,
        },
    }
}

struct MeshBuilder {
    corners: Vec<Corner>,
    indices: Vec<u16>,
    base_corner: u32,
}

impl MeshBuilder {
    fn new(corners_len: usize) -> Self {
        Self {
            corners: Vec::new(),
            indices: Vec::new(),
            base_corner: corners_len as u32,
        }
    }

    /// Push one flat-shaded outward-facing triangle in left-handed tabletop coordinates (`x` east, `y` south, `z` up).
    fn tri(
        &mut self,
        pts: [[f32; 3]; 3],
        uvs: [[u16; 2]; 3],
        gloss: u8,
        ao: [f32; 3],
        center: [f32; 3],
        blend_skirt: bool,
    ) {
        let ab = [
            pts[1][0] - pts[0][0],
            pts[1][1] - pts[0][1],
            pts[1][2] - pts[0][2],
        ];
        let ac = [
            pts[2][0] - pts[0][0],
            pts[2][1] - pts[0][1],
            pts[2][2] - pts[0][2],
        ];
        // In left-handed coordinates, outward normal is oriented away from `center`.
        let mut n = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        let mid = [
            (pts[0][0] + pts[1][0] + pts[2][0]) / 3. - center[0],
            (pts[0][1] + pts[1][1] + pts[2][1]) / 3. - center[1],
            (pts[0][2] + pts[1][2] + pts[2][2]) / 3. - center[2],
        ];
        if n[0] * mid[0] + n[1] * mid[1] + n[2] * mid[2] < 0. {
            n = [-n[0], -n[1], -n[2]];
        }
        let start = self.corners.len() as u16;
        for k in 0..3 {
            let p = pts[k];
            let through = if blend_skirt { ground_blend(p[2]) } else { 0 };
            self.corners.push(Corner {
                position: p,
                normal: norm_i8(n, ao[k]),
                uv: uvs[k],
                extra: [0, gloss, through, 0],
            });
        }
        self.indices.extend([start, start + 1, start + 2]);
    }

    /// Push a faceted rock lobe with a buried skirt, mid-shoulder ring, upper ridge ring, and closed cap.
    fn add_rock(&mut self, deposit: Deposit, style: RockStyle, lobe: RockLobe) {
        let RockStyle {
            flat_top,
            jagged,
            gloss,
        } = style;
        let RockLobe {
            offset,
            size: [rx, ry, high],
            yaw,
            sides,
            v_range,
            seed,
        } = lobe;
        let (sy, cy) = yaw.sin_cos();
        let rot = |x: f32, y: f32| [offset[0] + cy * x - sy * y, offset[1] + sy * x + cy * y];
        let mut rings: [Vec<([f32; 3], f32, f32)>; 4] = Default::default();
        let [v0, v1] = v_range;
        let z_levels = [SKIRT_Z, 0.35 * high, 0.78 * high, high];
        let r_scales = [1.14, 1.0, 0.70 + 0.18 * flat_top, 0.16 + 0.44 * flat_top];
        let tilt_x = (rnd(seed, 1, 71) as f32 - 0.5) * 0.24 * rx * (1. - 0.7 * flat_top);
        let tilt_y = (rnd(seed, 2, 71) as f32 - 0.5) * 0.24 * ry * (1. - 0.7 * flat_top);

        for (ri, ((&z_base, &r_sc), ring)) in z_levels
            .iter()
            .zip(&r_scales)
            .zip(rings.iter_mut())
            .enumerate()
        {
            let v_t = ri as f32 / 3.;
            let v = v0 + (v1 - v0) * v_t;
            for s in 0..sides {
                let jitter_a =
                    (rnd(seed, s as i64, 11) as f32 - 0.5) * 0.42 * jagged / sides as f32;
                let a = TAU * (s as f32 / sides as f32) + jitter_a;
                let radial =
                    1. + (rnd(seed + ri as i64 * 17, s as i64, 23) as f32 - 0.5) * 0.42 * jagged;
                let lx = a.cos() * rx * r_sc * radial + tilt_x * v_t;
                let ly = a.sin() * ry * r_sc * radial + tilt_y * v_t;
                let dz = if ri == 0 {
                    0.
                } else {
                    (rnd(seed + ri as i64 * 31, s as i64, 37) as f32 - 0.5)
                        * 0.26
                        * high
                        * jagged
                        * (1. - 0.65 * flat_top)
                };
                let [wx, wy] = rot(lx, ly);
                let u = s as f32 / sides as f32 + 0.08 * ri as f32;
                ring.push(([wx, wy, z_base + dz], u, v));
            }
        }
        let center = [offset[0], offset[1], 0.25 * high];
        let ao_ring = [0.55, 0.76, 0.92, 1.0];
        for ri in 0..3 {
            for s in 0..sides {
                let next = (s + 1) % sides;
                let (a, ua, va) = rings[ri][s];
                let (b, ub, vb) = rings[ri][next];
                let (c, uc, vc) = rings[ri + 1][next];
                let (d, ud, vd) = rings[ri + 1][s];
                let uvs1 = [
                    uv_in_band(deposit, ua, va),
                    uv_in_band(deposit, ub, vb),
                    uv_in_band(deposit, uc, vc),
                ];
                let uvs2 = [
                    uv_in_band(deposit, ua, va),
                    uv_in_band(deposit, uc, vc),
                    uv_in_band(deposit, ud, vd),
                ];
                self.tri(
                    [a, b, c],
                    uvs1,
                    gloss,
                    [ao_ring[ri], ao_ring[ri], ao_ring[ri + 1]],
                    center,
                    true,
                );
                self.tri(
                    [a, c, d],
                    uvs2,
                    gloss,
                    [ao_ring[ri], ao_ring[ri + 1], ao_ring[ri + 1]],
                    center,
                    true,
                );
            }
        }
        let top_x = offset[0] + cy * tilt_x - sy * tilt_y;
        let top_y = offset[1] + sy * tilt_x + cy * tilt_y;
        let cap = [top_x, top_y, high * (1. + 0.08 * (1. - flat_top))];
        let cap_uv = uv_in_band(deposit, 0.5, v1);
        for s in 0..sides {
            let next = (s + 1) % sides;
            let (a, ua, va) = rings[3][s];
            let (b, ub, vb) = rings[3][next];
            self.tri(
                [a, b, cap],
                [
                    uv_in_band(deposit, ua, va),
                    uv_in_band(deposit, ub, vb),
                    cap_uv,
                ],
                gloss,
                [0.95, 0.95, 1.0],
                center,
                false,
            );
        }
    }

    /// Push a crisp 6-sided quartz crystal prism with pyramidal termination, tilted along `lean`.
    fn add_crystal(&mut self, deposit: Deposit, spire: CrystalSpire) {
        let CrystalSpire {
            base,
            radius,
            shaft,
            tip_extra,
            lean,
            yaw,
            gloss,
        } = spire;
        let up_raw = [lean[0], lean[1], 1.];
        let ulen = (up_raw[0] * up_raw[0] + up_raw[1] * up_raw[1] + up_raw[2] * up_raw[2]).sqrt();
        let up = [up_raw[0] / ulen, up_raw[1] / ulen, up_raw[2] / ulen];
        let ref_x = [yaw.cos(), yaw.sin(), 0.];
        let d = ref_x[0] * up[0] + ref_x[1] * up[1];
        let t1_raw = [ref_x[0] - d * up[0], ref_x[1] - d * up[1], -d * up[2]];
        let t1_len = (t1_raw[0] * t1_raw[0] + t1_raw[1] * t1_raw[1] + t1_raw[2] * t1_raw[2])
            .sqrt()
            .max(1e-5);
        let t1 = [t1_raw[0] / t1_len, t1_raw[1] / t1_len, t1_raw[2] / t1_len];
        let t2 = [
            up[1] * t1[2] - up[2] * t1[1],
            up[2] * t1[0] - up[0] * t1[2],
            up[0] * t1[1] - up[1] * t1[0],
        ];
        let pt = |a: f32, r: f32, h: f32| {
            let (s, c) = a.sin_cos();
            [
                base[0] + up[0] * h + (t1[0] * c + t2[0] * s) * r,
                base[1] + up[1] * h + (t1[1] * c + t2[1] * s) * r,
                base[2] + up[2] * h + (t1[2] * c + t2[2] * s) * r,
            ]
        };
        let bot: [[f32; 3]; 6] =
            std::array::from_fn(|k| pt(k as f32 * FRAC_PI_3, radius * 1.05, -0.6));
        let top: [[f32; 3]; 6] =
            std::array::from_fn(|k| pt(k as f32 * FRAC_PI_3, radius * 0.90, shaft));
        let tip = pt(0., 0., shaft + tip_extra);
        let center = pt(0., 0., shaft * 0.45);
        for k in 0..6 {
            let next = (k + 1) % 6;
            let u0 = k as f32 / 6.;
            let u1 = (k + 1) as f32 / 6.;
            self.tri(
                [bot[k], bot[next], top[next]],
                [
                    uv_in_band(deposit, u0, 0.42),
                    uv_in_band(deposit, u1, 0.42),
                    uv_in_band(deposit, u1, 0.84),
                ],
                gloss,
                [0.78, 0.78, 0.96],
                center,
                false,
            );
            self.tri(
                [bot[k], top[next], top[k]],
                [
                    uv_in_band(deposit, u0, 0.42),
                    uv_in_band(deposit, u1, 0.84),
                    uv_in_band(deposit, u0, 0.84),
                ],
                gloss,
                [0.78, 0.96, 0.96],
                center,
                false,
            );
            self.tri(
                [top[k], top[next], tip],
                [
                    uv_in_band(deposit, u0, 0.84),
                    uv_in_band(deposit, u1, 0.84),
                    uv_in_band(deposit, (u0 + u1) * 0.5, 0.98),
                ],
                gloss,
                [0.96, 0.96, 1.0],
                center,
                false,
            );
        }
    }

    fn finish(self, all_corners: &mut Vec<Corner>, all_indices: &mut Vec<u16>) -> Model {
        let idx_start = all_indices.len() as u32;
        let radius = self
            .corners
            .iter()
            .map(|c| c.position[0].hypot(c.position[1]))
            .fold(1.0f32, f32::max);
        let high = self
            .corners
            .iter()
            .map(|c| c.position[2])
            .fold(1.0f32, f32::max);
        let level = Level {
            corners: self.base_corner..self.base_corner + self.corners.len() as u32,
            indices: idx_start..idx_start + self.indices.len() as u32,
            under: 0,
            out: true,
        };
        all_corners.extend(self.corners);
        all_indices.extend(self.indices);
        Model {
            radius,
            high,
            levels: vec![level],
        }
    }
}

fn build_model(
    deposit: Deposit,
    main: bool,
    corners: &mut Vec<Corner>,
    indices: &mut Vec<u16>,
) -> Model {
    let spec = model_spec(deposit, main);
    let mut b = MeshBuilder::new(corners.len());
    for &lobe in spec.lobes {
        b.add_rock(deposit, spec.style, lobe);
    }
    for &spire in spec.crystals {
        b.add_crystal(deposit, spire);
    }
    b.finish(corners, indices)
}

/// Build only the 12 procedural mineral meshes, without painting the atlas texture.
fn meshes() -> Pack {
    let mut corners = Vec::new();
    let mut indices = Vec::new();
    let mut models = BTreeMap::new();
    for deposit in ALL_DEPOSITS {
        for main in [true, false] {
            let model = build_model(deposit, main, &mut corners, &mut indices);
            models.insert(model_name(deposit, main).into(), model);
        }
    }
    Pack {
        models,
        corners,
        indices,
        bend: None,
        from: vec![],
        from_holds: vec![],
        grows_from: None,
        round: None,
        size: [TEX_W, TEX_H],
        material: None,
        manifest: serde_json::json!({ "format": 1 }),
    }
}

/// Smooth deterministic value noise in `[0, 1]` for procedural mineral painting.
fn tex_noise(x: f32, y: f32, salt: i64) -> f32 {
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let at = |dx, dy| rnd(ix + dx, iy + dy, salt) as f32;
    let a = at(0, 0) * (1. - sx) + at(1, 0) * sx;
    let b = at(0, 1) * (1. - sx) + at(1, 1) * sx;
    a * (1. - sy) + b * sy
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0., 1.);
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Paint the `TEX_W x TEX_H` RGBA8 sRGB texture atlas with muted historical-atlas mineral pigments.
fn paint_atlas() -> Vec<u8> {
    let mut pixels = vec![0u8; (TEX_W * TEX_H * 4) as usize];
    for deposit in ALL_DEPOSITS {
        let band = band_index(deposit);
        let y0 = band * BAND_H;
        for ly in 0..BAND_H {
            let v = (ly as f32 + 0.5) / BAND_H as f32;
            for x in 0..TEX_W {
                let u = (x as f32 + 0.5) / TEX_W as f32;
                let n1 = tex_noise(u * 10., v * 5., 700 + band as i64 * 13);
                let n2 = tex_noise(u * 24., v * 12., 701 + band as i64 * 13);
                let n3 = tex_noise(u * 52., v * 26., 702 + band as i64 * 13);
                let grain = 0.55 * n1 + 0.30 * n2 + 0.15 * n3;
                let rgb = match deposit {
                    Deposit::Stone => {
                        // Warm pale cream-buff limestone with deeper weathered sedimentary bedding seams.
                        let base =
                            lerp3([146., 138., 122.], [224., 214., 188.], 0.30 + 0.70 * grain);
                        // Few beds, bent and broken, with cracks across them: even rings would look like a stack of discs.
                        let strata = ((v * 2.3 + 0.9 * n1).fract() - 0.5).abs();
                        let crack = ((u * 5. + 0.8 * n2 + 0.5 * v).fract() - 0.5).abs();
                        let seam = (1. - smoothstep(0.02, 0.11, strata))
                            .max(0.8 * (1. - smoothstep(0.01, 0.05, crack)))
                            * smoothstep(0.32, 0.6, n2);
                        let weathered = lerp3(base, [108., 100., 86.], 0.6 * seam);
                        lerp3(
                            weathered,
                            [234., 226., 202.],
                            0.24 * smoothstep(0.60, 0.95, v),
                        )
                    }
                    Deposit::Copper => {
                        // Antique weathered bronze-copper ore streaked with calm dusty sage-verdigris patina.
                        let ore = lerp3([118., 72., 36.], [176., 112., 54.], grain);
                        let patina_mask = smoothstep(0.40, 0.68, 0.54 * n1 + 0.46 * n2 + 0.22 * v);
                        let verdigris = lerp3([74., 122., 106.], [106., 152., 132.], n2);
                        let c = lerp3(ore, verdigris, 0.78 * patina_mask);
                        // Dark oxidised pockets in crevices.
                        lerp3(c, [58., 38., 24.], 0.30 * (1. - smoothstep(0.16, 0.36, n3)))
                    }
                    Deposit::Iron => {
                        // Medium-dark metallic gunmetal iron-slate with restrained dark ferric rust-umber seams
                        // (kept well away from saturated enemy-base crimson and clearly lighter than Coal).
                        let rust = lerp3([86., 60., 50.], [116., 78., 62.], grain);
                        let slate = lerp3([78., 82., 90.], [126., 132., 142.], 0.35 + 0.65 * n3);
                        let vein = smoothstep(0.30, 0.58, 0.55 * n1 + 0.45 * (1. - n2) + 0.12 * v);
                        lerp3(rust, slate, 0.86 * vein)
                    }
                    Deposit::Coal => {
                        // Deep blue-black anthracite with cool slate-blue fractured highlights (no brown/rust).
                        let deep = lerp3([24., 28., 36.], [52., 60., 72.], grain);
                        let facet = smoothstep(0.52, 0.82, 0.5 * n2 + 0.5 * n3 + 0.16 * v);
                        lerp3(deep, [92., 104., 122.], 0.68 * facet)
                    }
                    Deposit::Niter => {
                        // Lower/mid rock: dark umber-slate earth crag streaked irregularly with chalky saltpetre crust.
                        // Upper band (used by efflorescence crystals): warm chalk-ivory saltpetre.
                        let rock = lerp3([56., 46., 38.], [96., 80., 64.], grain);
                        let streak = smoothstep(0.50, 0.74, 0.60 * n1 + 0.40 * n2 + 0.18 * v);
                        let nitre = lerp3([212., 202., 178.], [238., 230., 210.], n3);
                        let c = lerp3(rock, nitre, 0.82 * streak);
                        let crystal_tip = smoothstep(0.76, 0.90, v);
                        lerp3(c, nitre, 0.92 * crystal_tip)
                    }
                    Deposit::Silicon => {
                        // Lower third: cool medium-dark slate-granite host rock (contrasts even on snow/tundra).
                        // Upper two-thirds: pale icy blue-white quartz crystals.
                        if v < 0.36 {
                            lerp3([94., 100., 110.], [138., 144., 154.], grain)
                        } else {
                            let qv = (v - 0.36) / 0.64;
                            let crystal =
                                lerp3([154., 196., 226.], [238., 246., 254.], 0.30 + 0.70 * qv);
                            let streak = smoothstep(0.42, 0.76, 0.6 * n2 + 0.4 * n3);
                            lerp3(crystal, [112., 162., 200.], 0.36 * (1. - qv) * streak)
                        }
                    }
                };
                let idx = ((y0 + ly) * TEX_W + x) as usize * 4;
                pixels[idx] = rgb[0].round().clamp(0., 255.) as u8;
                pixels[idx + 1] = rgb[1].round().clamp(0., 255.) as u8;
                pixels[idx + 2] = rgb[2].round().clamp(0., 255.) as u8;
                pixels[idx + 3] = 255;
            }
        }
    }
    pixels
}

/// Build the self-contained procedural `deposits` pack and its RGBA8 sRGB paint sheet.
pub fn pack() -> (Pack, Vec<u8>) {
    (meshes(), paint_atlas())
}

/// Upload callback for `Models::install` using the in-memory procedural paint sheet.
pub fn upload_pictures<'a>(
    q: &'a Queue,
    pixels: &'a [u8],
) -> impl Fn(&str, [u32; 2], TexelCopyTextureInfo) -> Result<(), String> + 'a {
    move |file, size, to| {
        if file != "paint.webp" || size != [TEX_W, TEX_H] {
            return Err(format!("Unexpected deposit sheet {file} {size:?}"));
        }
        q.write_texture(
            to,
            pixels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * TEX_W),
                rows_per_image: None,
            },
            Extent3d {
                width: TEX_W,
                height: TEX_H,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }
}

/// Helper to install the procedural deposits pack onto `models`.
pub fn install(
    d: &wgpu::Device,
    q: &Queue,
    models: &mut super::models::Models,
) -> Result<(), String> {
    let (pack, pixels) = pack();
    let copy = upload_pictures(q, &pixels);
    models.install(d, q, PACK_NAME, pack, &copy as Pictures<'_>)
}

/// 2D convex hull of a model's full mesh footprint, in CCW order, plus its bounding radius.
struct Footprint {
    hull: Vec<[f32; 2]>,
    radius: f32,
}

fn cross2(o: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Monotone-chain 2D convex hull (CCW) of all vertex XY coordinates in a model.
fn convex_hull(mut pts: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4);
    if pts.len() <= 2 {
        return pts;
    }
    let mut lower: Vec<[f32; 2]> = Vec::new();
    for p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0. {
            lower.pop();
        }
        lower.push(*p);
    }
    let mut upper: Vec<[f32; 2]> = Vec::new();
    for p in pts.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0. {
            upper.pop();
        }
        upper.push(*p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn footprints() -> &'static [[Footprint; 2]; 6] {
    static FOOTPRINTS: OnceLock<[[Footprint; 2]; 6]> = OnceLock::new();
    FOOTPRINTS.get_or_init(|| {
        let p = meshes();
        std::array::from_fn(|bi| {
            let dep = ALL_DEPOSITS[bi];
            std::array::from_fn(|si| {
                let main = si == 0;
                let m = &p.models[model_name(dep, main)];
                let l = &m.levels[0];
                let pts: Vec<[f32; 2]> = p.corners
                    [l.corners.start as usize..l.corners.end as usize]
                    .iter()
                    .map(|c| [c.position[0], c.position[1]])
                    .collect();
                Footprint {
                    hull: convex_hull(pts),
                    radius: m.radius,
                }
            })
        })
    })
}

fn footprint(deposit: Deposit, main: bool) -> &'static Footprint {
    &footprints()[band_index(deposit) as usize][usize::from(!main)]
}

fn hex_edge(p: [f32; 2]) -> f32 {
    p[0].abs().max(0.5 * p[0].abs() + 0.866_025_4 * p[1].abs())
}

/// Transform a local XY point exactly as `models.wgsl::placed` does (`at + turned(p * scale, turn)`).
fn place_xy(p: [f32; 2], at: [f32; 2], scale: f32, turn: f32) -> [f32; 2] {
    let (s, c) = turn.sin_cos();
    [
        at[0] + (c * p[0] - s * p[1]) * scale,
        at[1] + (s * p[0] + c * p[1]) * scale,
    ]
}

fn seg_dist_origin(a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    if len2 <= 1e-10 {
        return a[0].hypot(a[1]);
    }
    let t = (-(a[0] * ab[0] + a[1] * ab[1]) / len2).clamp(0., 1.);
    (a[0] + ab[0] * t).hypot(a[1] + ab[1] * t)
}

/// Exact distance from the origin `(0, 0)` to the nearest point of the rotated, scaled rock footprint.
/// Returns `0.0` if `(0, 0)` lies inside the footprint.
pub fn nearest_to_origin(
    deposit: Deposit,
    main: bool,
    local: [f32; 2],
    scale: f32,
    turn: f32,
) -> f32 {
    let hull = &footprint(deposit, main).hull;
    let n = hull.len();
    let mut inside = true;
    let mut best = f32::MAX;
    for i in 0..n {
        let a = place_xy(hull[i], local, scale, turn);
        let b = place_xy(hull[(i + 1) % n], local, scale, turn);
        if cross2(a, b, [0., 0.]) < 0. {
            inside = false;
        }
        best = best.min(seg_dist_origin(a, b));
    }
    if inside { 0. } else { best }
}

/// Farthest hex-edge coordinate of any vertex of the rotated, scaled rock footprint.
fn max_hex_edge(deposit: Deposit, main: bool, local: [f32; 2], scale: f32, turn: f32) -> f32 {
    footprint(deposit, main)
        .hull
        .iter()
        .map(|&p| hex_edge(place_xy(p, local, scale, turn)))
        .fold(0f32, f32::max)
}

fn angular_distance(a: f32, b: f32) -> f32 {
    let mut d = (a - b).rem_euclid(TAU);
    if d > PI {
        d = TAU - d;
    }
    d
}

/// Place mineral outcrops on `tile` if `sight` reveals a mineral deposit there.
///
/// - **Main outcrop (`main = true`):** sits clearly inside its own hex (`MAIN_HEX_LIMIT`) on the
///   camera-facing front hillside (`y > 0`), half-buried in the slope and clear of an infantry base
///   (`UNIT_STAND = 12.2`), roads, rivers, solid works, and the top-center medallion slot.
/// - **Companion outcrop (`main = false`):** a compact rock of the same mineral tucked beside the
///   main outcrop on the same front sector, clearing even the widest unit base (`WIDE_STAND = 21.0`)
///   while staying clearly on its own side of the hex edge (`SIDE_HEX_LIMIT = 27.2`).
#[allow(clippy::too_many_arguments)]
pub fn outcrops(
    sight: &Sight,
    tile: u32,
    town: bool,
    wonder: bool,
    (road, strays): (u8, [f32; 2]),
    from_work: impl Fn([f32; 2]) -> f32,
    river: impl Fn([f32; 2]) -> f32,
) -> Vec<Outcrop> {
    if town || wonder {
        return Vec::new();
    }
    let Some(deposit) = sight.mineral(tile) else {
        return Vec::new();
    };
    let [w, _] = sight.size;
    let (col, row) = (tile as i32 % w, tile as i32 / w);
    let [mx, my] = geom::center(col, row);
    let r = |salt: i64| rnd(col.into(), row.into(), 830 + salt) as f32;

    let mut placed: Vec<Outcrop> = Vec::new();
    let mut main_bearing = FRAC_PI_2;

    // 1. Main outcrop: bold formation embedded in the camera-facing front hillside (45°..135° south),
    // well inside its own hex and clear of an infantry base (10.84 + 1).
    {
        let model_r = footprint(deposit, true).radius;
        let base_a = 0.78 + r(1) * 1.58; // ~45° SE through 90° S to ~135° SW
        let flip = if r(60) < 0.5 { 0. } else { PI };
        let tilt = (r(40) - 0.5) * 0.28;
        let mut chosen = None;

        // First search strictly on the camera-facing front hillside; only fall back to the full ring
        // if roads/rivers/works block the entire southern slope.
        'main_search: for front_only in [true, false] {
            for &scale_mult in &[1.00f32, 0.92, 0.84] {
                let scale = scale_mult * (0.95 + 0.08 * r(10));
                let rad = model_r * scale;
                let rings: &[f32] = if front_only {
                    &[18.2, 17.4, 19.0, 16.6, 19.8]
                } else {
                    &[18.6, 17.6, 19.6, 20.6]
                };
                for &ring_r in rings {
                    let steps = if front_only { 7 } else { 12 };
                    for k in 0..steps {
                        let a = if front_only {
                            // Fan gently around the tile's natural front bearing within ~35°..145°.
                            let offset = match k {
                                0 => 0.,
                                1 => 0.22,
                                2 => -0.22,
                                3 => 0.44,
                                4 => -0.44,
                                5 => 0.66,
                                _ => -0.66,
                            };
                            (base_a + offset).clamp(0.58, 2.56)
                        } else {
                            base_a + k as f32 * (TAU / 12.)
                        };
                        let ax = ring_r * a.cos();
                        let ay = ring_r * a.sin();
                        // Keep the top-center resource medallion slot clear.
                        if ax.abs() < 6.5 && (-27. ..-13.).contains(&ay) {
                            continue;
                        }
                        if from_road([ax, ay], road, strays) < scatter::ROAD + rad * 0.60 {
                            continue;
                        }
                        let world = [mx + ax, my + ay];
                        if river(world) < 2.2 + rad * 0.55 {
                            continue;
                        }
                        if from_work([ax, ay]) < rad * 0.55 + 1.5 {
                            continue;
                        }
                        let tangent = a + FRAC_PI_2;
                        for turn in [
                            tangent + flip + tilt,
                            tangent + flip,
                            tangent + flip + PI,
                            tangent + flip + 0.16,
                            tangent + flip - 0.16,
                        ] {
                            if nearest_to_origin(deposit, true, [ax, ay], scale, turn) < UNIT_STAND
                            {
                                continue;
                            }
                            if max_hex_edge(deposit, true, [ax, ay], scale, turn) > MAIN_HEX_LIMIT {
                                continue;
                            }
                            main_bearing = a;
                            chosen = Some(Outcrop {
                                tile,
                                deposit,
                                main: true,
                                at: world,
                                scale,
                                turn,
                                radius: rad,
                            });
                            break 'main_search;
                        }
                    }
                }
            }
        }
        if let Some(outcrop) = chosen {
            placed.push(outcrop);
        }
    }

    // 2. Compact companion rock: tucked beside the main outcrop on the same front sector so the pair
    // reads as one tight group on flat land and empty hills, while clearing even the widest unit base
    // (`WIDE_STAND = 21.0`) and staying clearly on its own side of the hex edge (`SIDE_HEX_LIMIT`).
    {
        let model_r = footprint(deposit, false).radius;
        let flip = if r(61) < 0.5 { 0. } else { PI };
        // Front/side hex corners sorted by closeness to `main_bearing` so the companion stays tight
        // beside the main outcrop rather than scattered to an opposite corner.
        let mut corners = [
            FRAC_PI_2,       // 90° S
            0.5 * FRAC_PI_3, // 30° SE
            2.5 * FRAC_PI_3, // 150° SW
            5.5 * FRAC_PI_3, // 330° NE
            3.5 * FRAC_PI_3, // 210° NW
        ];
        corners.sort_by(|&a, &b| {
            angular_distance(a, main_bearing).total_cmp(&angular_distance(b, main_bearing))
        });
        let all_corners = [
            corners[0],
            corners[1],
            corners[2],
            corners[3],
            corners[4],
            4.5 * FRAC_PI_3, // 270° N fallback only
        ];
        let mut chosen = None;
        'side_search: for (pass, &scale_mult) in [1.00f32, 0.90, 0.80].iter().enumerate() {
            let scale = scale_mult * (0.96 + 0.08 * r(11));
            let rad = model_r * scale;
            let corner_count = if pass == 0 { 5 } else { 6 };
            for &corner_a in &all_corners[..corner_count] {
                for &ring_r in &[24.6f32, 25.2, 24.0, 25.8, 26.4] {
                    // Gently pull angle slightly toward `main_bearing` first to tighten the pair.
                    let toward = if (main_bearing - corner_a).sin() >= 0. {
                        0.08
                    } else {
                        -0.08
                    };
                    for da in [toward, 0., -toward, 0.14, -0.14] {
                        let a = corner_a + da;
                        let ax = ring_r * a.cos();
                        let ay = ring_r * a.sin();
                        if pass == 0 && ax.abs() < 6.5 && (-27. ..-13.).contains(&ay) {
                            continue;
                        }
                        if from_road([ax, ay], road, strays) < scatter::ROAD + rad * 0.60 {
                            continue;
                        }
                        let world = [mx + ax, my + ay];
                        if river(world) < 2.2 + rad * 0.55 {
                            continue;
                        }
                        if from_work([ax, ay]) < rad * 0.55 + 1.5 {
                            continue;
                        }
                        if placed.iter().any(|o| {
                            (o.at[0] - world[0]).hypot(o.at[1] - world[1]) < o.radius + rad + 0.6
                        }) {
                            continue;
                        }
                        let tangent = a + FRAC_PI_2;
                        for turn in [
                            tangent + flip,
                            tangent + flip + PI,
                            tangent + flip + 0.18,
                            tangent + flip - 0.18,
                        ] {
                            if nearest_to_origin(deposit, false, [ax, ay], scale, turn) < WIDE_STAND
                            {
                                continue;
                            }
                            if max_hex_edge(deposit, false, [ax, ay], scale, turn) > SIDE_HEX_LIMIT
                            {
                                continue;
                            }
                            chosen = Some(Outcrop {
                                tile,
                                deposit,
                                main: false,
                                at: world,
                                scale,
                                turn,
                                radius: rad,
                            });
                            break 'side_search;
                        }
                    }
                }
            }
        }
        if let Some(outcrop) = chosen {
            placed.push(outcrop);
        }
    }

    placed
}

#[cfg(test)]
mod tests {
    use super::super::packets::Resource;
    use super::*;
    use legatum_core::types::{PlayerId, Terrain};
    use std::path::Path;

    fn test_sight(resources: Vec<(u32, Resource)>) -> Sight {
        Sight {
            format: super::super::packets::FORMAT,
            seat: PlayerId(0),
            size: [12, 10],
            tiles: vec![Some((Terrain::Hills, true, 0)); 120],
            wonders: vec![],
            resources,
        }
    }

    fn resource_of(deposit: Deposit) -> Resource {
        match deposit {
            Deposit::Stone => Resource::Stone,
            Deposit::Copper => Resource::Copper,
            Deposit::Iron => Resource::Iron,
            Deposit::Coal => Resource::Coal,
            Deposit::Niter => Resource::Niter,
            Deposit::Silicon => Resource::Silicon,
        }
    }

    /// Read every distinct `base.radius` from `assets/tabletop/unit-*/manifest.json`.
    fn manifest_base_radii() -> Vec<f32> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
        let mut radii: Vec<f32> = Vec::new();
        for entry in std::fs::read_dir(&root).expect("read assets/tabletop") {
            let entry = entry.unwrap();
            let name = entry.file_name();
            if !name.to_string_lossy().starts_with("unit-") {
                continue;
            }
            let manifest = entry.path().join("manifest.json");
            if !manifest.exists() {
                continue;
            }
            let json: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
            if let Some(r) = json["base"]["radius"].as_f64() {
                let r = r as f32;
                if !radii.iter().any(|&v| (v - r).abs() < 1e-3) {
                    radii.push(r);
                }
            }
        }
        radii.sort_by(f32::total_cmp);
        radii
    }

    #[test]
    fn procedural_pack_has_valid_meshes_and_distinct_mineral_colours() {
        let (pack, pixels) = pack();
        assert_eq!(pixels.len(), (TEX_W * TEX_H * 4) as usize);
        assert_eq!(pack.models.len(), 12);
        for deposit in ALL_DEPOSITS {
            for main in [true, false] {
                let name = model_name(deposit, main);
                let m = &pack.models[name];
                assert!(
                    m.radius > 2. && m.radius < 12.,
                    "{name}: radius {}",
                    m.radius
                );
                assert!(m.high > 2. && m.high < 11., "{name}: high {}", m.high);
                let l = &m.levels[0];
                let slice = &pack.corners[l.corners.start as usize..l.corners.end as usize];
                // Skirt extends deep enough never to float on a steep hill.
                let min_z = slice.iter().map(|c| c.position[2]).fold(f32::MAX, f32::min);
                assert!(min_z <= -4.5, "{name}: min_z {min_z}");
                assert!(
                    slice
                        .iter()
                        .all(|c| c.position.iter().all(|v| v.is_finite()))
                );
                let idx = &pack.indices[l.indices.start as usize..l.indices.end as usize];
                assert!(idx.len().is_multiple_of(3));
                assert!(idx.iter().all(|&i| u32::from(i) < l.corners.len() as u32));
            }
        }
        // Verify each mineral's atlas strip has a distinct mean RGB signature, and that Iron and
        // Copper stay restrained (no enemy-base bright red or neon teal).
        let mean = |deposit: Deposit| -> [f32; 3] {
            let y0 = band_index(deposit) * BAND_H;
            let mut sum = [0f64; 3];
            let count = f64::from(TEX_W * BAND_H);
            for y in y0..y0 + BAND_H {
                for x in 0..TEX_W {
                    let i = (y * TEX_W + x) as usize * 4;
                    for k in 0..3 {
                        sum[k] += f64::from(pixels[i + k]);
                    }
                }
            }
            [0, 1, 2].map(|k| (sum[k] / count) as f32)
        };
        let iron = mean(Deposit::Iron);
        assert!(
            iron[0] - iron[1] < 18.,
            "Iron red chroma too strong (close to enemy base red): {iron:?}"
        );
        let copper = mean(Deposit::Copper);
        assert!(
            copper[1] - copper[0] < 20.,
            "Copper teal chroma too strong: {copper:?}"
        );
        for (i, &dep_a) in ALL_DEPOSITS.iter().enumerate() {
            for &dep_b in ALL_DEPOSITS.iter().skip(i + 1) {
                let (a, b) = (mean(dep_a), mean(dep_b));
                let dist =
                    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                assert!(
                    dist > 22.,
                    "{dep_a:?} ({a:?}) too close to {dep_b:?} ({b:?}): dist {dist}",
                );
            }
        }
    }

    const NO_ROAD: (u8, [f32; 2]) = (0, [0.; 2]);

    #[test]
    fn outcrops_only_appear_on_visible_deposits_and_clear_units_roads_and_mines() {
        let sight = test_sight(vec![(5, Resource::Copper), (6, Resource::Iron)]);
        // Plain hill (tile 4) gets zero outcrops.
        assert!(outcrops(&sight, 4, false, false, NO_ROAD, |_| f32::MAX, |_| f32::MAX).is_empty());
        // Town or wonder suppresses outcrops.
        assert!(outcrops(&sight, 5, true, false, NO_ROAD, |_| f32::MAX, |_| f32::MAX).is_empty());
        assert!(outcrops(&sight, 5, false, true, NO_ROAD, |_| f32::MAX, |_| f32::MAX).is_empty());
        // Copper hill gets outcrops clear of center, road, river, and mine.
        let [mx, my] = geom::center(5, 0);
        // An east-west road across the hex, that wanders off its line.
        let (road, strays) = (0b001001, [2., 3.]);
        let work = |[ax, ay]: [f32; 2]| (ax).hypot(ay + 20.) - 10.;
        let river = |[_, y]: [f32; 2]| (y - (my + 26.)).abs();
        let list = outcrops(&sight, 5, false, false, (road, strays), work, river);
        assert!(!list.is_empty());
        for o in &list {
            let local = [o.at[0] - mx, o.at[1] - my];
            assert!(
                nearest_to_origin(o.deposit, o.main, local, o.scale, o.turn) >= UNIT_STAND,
                "outcrop entered unit stand: {o:?}"
            );
            assert!(from_road(local, road, strays) >= scatter::ROAD + o.radius * 0.60);
            assert!(work(local) >= o.radius * 0.55 + 1.5);
            assert!(river(o.at) >= 2.2 + o.radius * 0.55);
        }
    }

    #[test]
    fn every_unit_manifest_base_radius_is_cleared_for_all_six_minerals() {
        let p = meshes();
        let radii = manifest_base_radii();
        assert!(
            radii.len() >= 5,
            "expected all 5 manifest base radii (10.84, 13, 15.62, 18, 20), found {radii:?}"
        );
        let min_base = radii[0];
        let max_base = *radii.last().unwrap();
        assert!(
            max_base >= 20.0,
            "expected widest unit base >= 20, got {max_base}"
        );

        // Verify brute-force transformed mesh corners match nearest_to_origin across all 6 minerals & 72 turns.
        for dep in ALL_DEPOSITS {
            for main in [true, false] {
                let m = &p.models[model_name(dep, main)];
                let l = &m.levels[0];
                let slice = &p.corners[l.corners.start as usize..l.corners.end as usize];
                for step in 0..72 {
                    let turn = step as f32 * (TAU / 72.);
                    let local = [25.0, 0.0];
                    let exact = nearest_to_origin(dep, main, local, 1.0, turn);
                    let brute_min_corner = slice
                        .iter()
                        .map(|c| {
                            let w = place_xy([c.position[0], c.position[1]], local, 1.0, turn);
                            w[0].hypot(w[1])
                        })
                        .fold(f32::MAX, f32::min);
                    assert!(
                        exact <= brute_min_corner + 1e-3,
                        "{dep:?} main={main} turn={turn}: hull dist {exact} exceeded corner {brute_min_corner}"
                    );
                }
            }
        }

        // Check placement and runtime `clear_scale` across 120 tiles for all 6 minerals
        // against every base radius read from the unit manifests.
        for dep in ALL_DEPOSITS {
            let resources: Vec<(u32, Resource)> = (0..120).map(|t| (t, resource_of(dep))).collect();
            let sight = test_sight(resources);
            for tile in 0..120u32 {
                let [mx, my] = geom::center(tile as i32 % 12, tile as i32 / 12);
                let list = outcrops(
                    &sight,
                    tile,
                    false,
                    false,
                    NO_ROAD,
                    |_| f32::MAX,
                    |_| f32::MAX,
                );
                assert_eq!(
                    list.len(),
                    2,
                    "{dep:?} tile {tile} expected main + compact side outcrop, got {}",
                    list.len()
                );
                let main = list.iter().find(|o| o.main).expect("main outcrop");
                let side = list.iter().find(|o| !o.main).expect("side outcrop");
                let main_local = [main.at[0] - mx, main.at[1] - my];
                let side_local = [side.at[0] - mx, side.at[1] - my];
                // Main sits on the camera-facing front slope, clearly inside its own hex.
                assert!(
                    main_local[1] > 4.0,
                    "{dep:?} tile {tile} main outcrop not on camera-facing front slope: {main_local:?}"
                );
                assert!(
                    max_hex_edge(dep, true, main_local, main.scale, main.turn)
                        <= MAIN_HEX_LIMIT + 1e-2,
                    "{dep:?} tile {tile} main outcrop too close to hex edge"
                );
                // Side sits clearly on its own side of the hex edge and stays grouped with main.
                assert!(
                    max_hex_edge(dep, false, side_local, side.scale, side.turn)
                        <= SIDE_HEX_LIMIT + 1e-2,
                    "{dep:?} tile {tile} side outcrop too close to hex edge"
                );
                let pair_dist = (main.at[0] - side.at[0]).hypot(main.at[1] - side.at[1]);
                assert!(
                    pair_dist < 32.0,
                    "{dep:?} tile {tile} outcrops too scattered across hex: dist {pair_dist:.1}"
                );

                for &base in &radii {
                    let need = base + 1.0;
                    let stand = scatter::Stand {
                        at: [mx, my],
                        base,
                        high: 2.772,
                    };
                    let mut visible = 0usize;
                    let mut main_full = false;
                    for o in &list {
                        let Some(scale) = o.clear_scale(&[stand]) else {
                            continue;
                        };
                        visible += 1;
                        if o.main && (scale - o.scale).abs() < 1e-4 {
                            main_full = true;
                        }
                        let local = [o.at[0] - mx, o.at[1] - my];
                        let m = &p.models[o.model()];
                        let l = &m.levels[0];
                        let slice = &p.corners[l.corners.start as usize..l.corners.end as usize];
                        let hex_cap = if o.main {
                            MAIN_HEX_LIMIT
                        } else {
                            SIDE_HEX_LIMIT
                        };
                        for c in slice {
                            let w = place_xy([c.position[0], c.position[1]], local, scale, o.turn);
                            let r = w[0].hypot(w[1]);
                            assert!(
                                r >= need - 1e-3,
                                "{dep:?} tile {tile} base={base} main={} vertex r={r:.2} < {need}",
                                o.main
                            );
                            assert!(
                                hex_edge(w) <= hex_cap + 1e-2,
                                "{dep:?} tile {tile} base={base} main={} vertex outside limit {hex_cap}: {}",
                                o.main,
                                hex_edge(w)
                            );
                        }
                        let dist = nearest_to_origin(o.deposit, o.main, local, scale, o.turn);
                        assert!(
                            dist >= need - 1e-3,
                            "{dep:?} tile {tile} base={base} main={} nearest edge {dist:.2} < {need}",
                            o.main
                        );
                    }
                    assert!(
                        visible > 0,
                        "{dep:?} tile {tile} had no visible outcrop beside unit base={base}"
                    );
                    if (base - min_base).abs() < 1e-3 {
                        assert!(
                            main_full && visible == 2,
                            "{dep:?} tile {tile} infantry base must leave main + side at full scale"
                        );
                    }
                }

                // Also verify an off-center wide unit stepping over an outcrop shrinks or skips it cleanly.
                let dir_x = side.at[0] - mx;
                let dir_y = side.at[1] - my;
                let len = dir_x.hypot(dir_y).max(1.);
                let off_stand = scatter::Stand {
                    at: [mx + dir_x / len * 10., my + dir_y / len * 10.],
                    base: max_base,
                    high: 2.772,
                };
                for o in &list {
                    if let Some(scale) = o.clear_scale(&[off_stand]) {
                        let rel = [o.at[0] - off_stand.at[0], o.at[1] - off_stand.at[1]];
                        let dist = nearest_to_origin(o.deposit, o.main, rel, scale, o.turn);
                        assert!(
                            dist >= max_base + 1.0 - 1e-3,
                            "{dep:?} tile {tile} off-center stand entered: {dist:.2}"
                        );
                    }
                }
            }
        }
    }
}
