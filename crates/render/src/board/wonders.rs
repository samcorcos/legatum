//! Natural wonders: ground with a shape and a paint of its own, one hex each.
use super::{
    land::{OPEN, SEA},
    pack::Pack,
    packets::Sight,
    relief::smooth,
};
use crate::geom::{self, HEX_SIZE};
use legatum_core::wonders::Wonder;
use std::{collections::BTreeMap, f32::consts::FRAC_PI_3};

/// Texels across a wonder's paint, and across its heights.
pub const PAINT: u32 = 512;
const SIDE: usize = 256;
/// The map units they cover, about the hex's middle.
const SPAN: f32 = 2. * HEX_SIZE;

/// Stands where a town has its fires (`towns::fires`), for the shader to paint and move the water of a wonder's model.
pub const WATER: u16 = 13;

/// The wonders that have a shape, as the pack lists them (`ULURU`, `CANYON`, `FUJI`, `CAUSEWAY`, `BAY` and `REEF` in ground.wgsl).
const KINDS: [Wonder; 8] = [
    Wonder::Uluru,
    Wonder::GrandCanyon,
    Wonder::VictoriaFalls,
    Wonder::MountFuji,
    Wonder::GiantsCauseway,
    Wonder::IguazuFalls,
    Wonder::HaLongBay,
    Wonder::GreatBarrierReef,
];

/// The files with their paint, in that order.
pub fn paints() -> [String; KINDS.len()] {
    KINDS.map(|k| format!("{k:?}.webp"))
}

/// How high each wonder's ground lies over open ground, in map units, row by row from the north-west. The reef's is what
/// stands out of the sea, and so is the bay's.
#[derive(Default)]
pub struct Shapes(Vec<(Wonder, Vec<f32>)>);

impl Shapes {
    /// Take the shapes out of the wonders' pack. Their paint is a picture each (`paints`).
    pub fn read(pack: &Pack, files: &BTreeMap<String, Vec<u8>>) -> Result<Self, String> {
        let kinds: Vec<Wonder> = serde_json::from_value(pack.manifest["wonders"].clone())
            .map_err(|e| format!("wonders: {e}"))?;
        if kinds[..] != KINDS {
            return Err("wonders: not in the order of ground.wgsl".into());
        }
        let highs = files.get("high.u16").map_or(&[][..], |f| f.as_chunks().0);
        if highs.len() != kinds.len() * SIDE * SIDE {
            return Err("wonders: high.u16 is damaged".into());
        }
        let high = |t: &[u8; 2]| (2. * f32::from(u16::from_le_bytes(*t)) / 65535. - 0.5) * HEX_SIZE;
        let own = highs.as_chunks::<{ SIDE * SIDE }>().0.iter();
        let shape =
            |(kind, own): (Wonder, &[[u8; 2]; SIDE * SIDE])| (kind, own.iter().map(high).collect());
        Ok(Self(kinds.into_iter().zip(own).map(shape).collect()))
    }

    /// Which wonder with a shape stands on a hex, counted from 0.
    pub fn on(&self, sight: &Sight, tile: u32) -> Option<usize> {
        let k = sight.wonders.binary_search_by_key(&tile, |w| w.0).ok()?;
        self.0.iter().position(|s| s.0 == sight.wonders[k].1)
    }

    /// Every hex with one, and which.
    pub fn all(&self, sight: &Sight) -> impl Iterator<Item = (u32, Wonder)> {
        let shaped = |w: &(u32, Wonder)| self.0.iter().any(|s| s.0 == w.1);
        sight.wonders.iter().copied().filter(shaped)
    }

    /// Whether a wonder lies in the sea, which covers all of it but its highest parts.
    pub fn wet(&self, wonder: usize) -> bool {
        foot(self.0[wonder].0) != OPEN
    }

    /// How high the ground of one lies at a place from its hex's middle, with these roads. One that goes round by the back
    /// is let in level from side to side.
    pub fn with(&self, wonder: usize, at: [f32; 2], roads: u8) -> f32 {
        let own = self.at(wonder, at);
        use Wonder::*;
        let ringed = matches!(
            self.0[wonder].0,
            VictoriaFalls | GiantsCauseway | IguazuFalls
        );
        let round = ringed.then(|| along(at, roads)).flatten();
        let Some(bearing) = round else {
            return own;
        };
        let [x, y] = ring(bearing);
        let let_in = 1. - smooth(2.9, 5.4, (at[0] - x).hypot(at[1] - y));
        if let_in == 0. {
            return own;
        }
        let near = (-2..=2).map(|k| self.at(wonder, ring(bearing + 0.064 * k as f32)));
        own + (near.sum::<f32>() / 5. - own) * let_in
    }

    fn at(&self, wonder: usize, [x, y]: [f32; 2]) -> f32 {
        let high = &self.0[wonder].1;
        let texel = |v: f32| ((v / SPAN + 0.5) * SIDE as f32 - 0.5).clamp(0., SIDE as f32 - 1.001);
        let (u, v) = (texel(x), texel(y));
        let (i, j) = (u as usize, v as usize);
        let line = |j: usize| {
            let [a, b] = [i, i + 1].map(|i| high[j * SIDE + i]);
            a + (b - a) * u.fract()
        };
        line(j) + (line(j + 1) - line(j)) * v.fract()
    }
}

/// How far out a place lies from its hex's middle, 1 at the sides.
fn out([x, y]: [f32; 2]) -> f32 {
    x.abs().max(0.5 * x.abs() + 0.866_025_4 * y.abs()) / (geom::HEX_W / 2.)
}

/// How much of the height at a place from its hex's middle is the wonder's.
pub fn share(at: [f32; 2]) -> f32 {
    1. - smooth(0.93, 0.99, out(at))
}

/// How much of the way to level the open land has come at a place from a wonder's hex's middle, `uneven` further out.
pub fn level(at: [f32; 2], uneven: f32) -> f32 {
    1. - smooth(1., 1.18, out(at) + uneven)
}

/// Whether the wonder's paint covers all of the ground there (`wondered` in ground.wgsl).
pub fn painted(at: [f32; 2]) -> bool {
    out(at) < 0.64
}

/// Where the road round the back of a wonder runs, at a bearing clockwise from the east, from its hex's middle: just inside the
/// hex's edge (`ring_at` in ground.wgsl).
fn ring(bearing: f32) -> [f32; 2] {
    let (s, c) = (-bearing).sin_cos();
    let sides = [c, 0.5 * c + 0.866_025_4 * s, 0.5 * c - 0.866_025_4 * s];
    let round = sides.iter().map(|e| e.powi(6)).sum::<f32>().powf(-1. / 6.);
    let own = 1. + ((1. - 5. * bearing).sin() + (2. - 3. * bearing).sin()) / 2.;
    let far = 0.779 * HEX_SIZE * round * (1. - 0.015 * own);
    [far * c, -far * s]
}

/// The bearing of the nearest place on that road, if there is one here. It goes round by the back, from the first of its
/// sides to the last, and never between the south-east and south-west ones, where the river leaves.
fn along([x, y]: [f32; 2], roads: u8) -> Option<f32> {
    // Sixths of the way round, from the south-west side.
    let led = |k: &u8| roads >> ((k + 2) % 6) & 1 != 0;
    let (first, last) = ((0..6).find(led)?, (0..6).rev().find(led)?);
    let at = (y.atan2(x) / FRAC_PI_3 - 2.).rem_euclid(6.);
    let at = if at > 5.5 { at - 6. } else { at };
    Some((at.clamp(f32::from(first), f32::from(last)) + 2.) * FRAC_PI_3)
}

/// Where the one bridge over the Grand Canyon stands, from its hex's middle, and which way its road runs. Only there if
/// roads lead to both sides (`from_wonder_road` in ground.wgsl).
pub fn crossing(wonder: Wonder, roads: u8) -> Option<([f32; 2], f32)> {
    let both = roads & 0b11_0001 != 0 && roads & 0b00_1110 != 0;
    (wonder == Wonder::GrandCanyon && both).then_some(([-17.64, -0.9], -35.5f32.to_radians()))
}

/// How far a piece stands above the ground of one, whose top is a model.
pub fn sunk(wonder: Wonder) -> f32 {
    match wonder {
        Wonder::HaLongBay => 1.,
        _ => 0.,
    }
}

/// Where a piece on one stands, from the hex's middle.
pub fn stand(wonder: Wonder) -> [f32; 2] {
    match wonder {
        Wonder::GrandCanyon => [2.9, -14.4],
        Wonder::VictoriaFalls => [0., -16.9],
        Wonder::GiantsCauseway => [7.2, -12.4],
        Wonder::IguazuFalls => [2.2, -16.2],
        Wonder::HaLongBay => [1.8, -15.1],
        Wonder::GreatBarrierReef => [1.4, -9.4],
        _ => [0.; 2],
    }
}

/// How high open ground or the sea lies where the model of one stands.
pub fn foot(wonder: Wonder) -> f32 {
    match wonder {
        Wonder::GreatBarrierReef | Wonder::HaLongBay | Wonder::GiantsCauseway => SEA,
        _ => OPEN,
    }
}

/// Whether one that is not on the coast has water of its own, which joins any sea beside it.
pub fn bayed(wonder: Wonder) -> bool {
    matches!(wonder, Wonder::HaLongBay | Wonder::GiantsCauseway)
}

/// How far inland of a bay's shore a place lies, from its hex's middle, less than 0 in the water. The bay is open toward each
/// side where the sea is, in the order of a hex's edges. Elsewhere it has an uneven shore, and it leaves a road its ground.
pub fn bay(wonder: Wonder, at: [f32; 2], sea: [bool; 6], roads: u8) -> f32 {
    // Where its shore lies in from the hex's sides, and how fast the land rises from it. The Causeway's cove has no rocks to
    // hide a bank, so its land slopes down to it.
    let (shore, steep) = match wonder {
        Wonder::GiantsCauseway => (10.5, 0.7),
        _ => (5.2, 1.),
    };
    let side = |k: usize| {
        let (s, c) = (k as f32 * FRAC_PI_3).sin_cos();
        let (out, along) = (at[0] * c + at[1] * s, at[1] * c - at[0] * s);
        let own = 1.7 * k as f32;
        let uneven = 1.9 * (0.19 * along + own).sin() + 1.2 * (0.43 * along + 2.3 * own).sin();
        let strand = if sea[k] { -5. } else { shore + uneven };
        out - (geom::HEX_W / 2. - strand)
    };
    // The sides run into one another in a curve.
    let both = |a: f32, b: f32| {
        let near = (1. - (a - b).abs() / 9.).max(0.);
        a.max(b) + near * near * 9. / 4.
    };
    let shore = steep * (0..6).map(side).fold(f32::MIN, both);
    let road = along(at, roads).map_or(f32::MIN, |bearing| {
        let [x, y] = ring(bearing);
        4.6 - (at[0] - x).hypot(at[1] - y)
    });
    // The Causeway's headland stands on land, which ends under its cliff.
    let head = match wonder {
        Wonder::GiantsCauseway => {
            let [x, y] = [at[0] + 3.6, at[1] + 7.];
            (0.858 * x - 0.513 * y).min(0.632 * x - 0.775 * y) - 0.8
        }
        _ => f32::MIN,
    };
    shore.max(road).max(head)
}

/// Whether the model of one has water that never stands still.
pub fn flows(wonder: Wonder) -> bool {
    matches!(wonder, Wonder::VictoriaFalls | Wonder::IguazuFalls)
}
