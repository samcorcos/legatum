//! The stone travels with the piece. A foot bearing weight stays on that stone.
use super::{
    models::Clip,
    pack::{Bend, Hold},
    relief,
};
use std::f32::consts::TAU;

/// How a pack says it walks and rolls: `gait` in its manifest, beside `clips`. Without one its legs are looked for by the
/// number of its bones ([`prepare`]), and it has no wheels.
///
/// Fields it does not know are let through, as in the rest of a manifest: a page from an older build reads today's packs. In our own
/// packs a test finds them (`unknown_gait_fields_are_let_through_but_not_in_our_own_packs` in models.rs).
#[derive(Clone, Debug, serde::Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub struct Gait {
    /// Rounds of the `march` clip per hex. A half means the clip spans two hexes. The chariot team takes one full round per hex.
    #[serde(default = "once")]
    pub cycles: f32,
    /// While a foot bears weight, the clip draws it back over the stone under the body, so that each leads in turn. Nothing is held.
    #[serde(default)]
    pub passes: bool,
    #[serde(default)]
    pub feet: Vec<Foot>,
    #[serde(default)]
    pub wheels: Vec<Wheel>,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

/// One leg. It stands as in pose zero, except for the part of the round in which the clip lifts it.
#[derive(Clone, Debug, serde::Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub struct Foot {
    /// From the hip or shoulder down. The last is the foot.
    pub bones: Vec<usize>,
    /// The share of the round at which it leaves the stone, and for how much of the round it is off it.
    pub lift: f32,
    pub swing: f32,
    /// Two swings in one round of the upper body, evenly spaced.
    #[serde(default)]
    pub twice: bool,
}

/// One that turns by the ground it covers, on the march and as the piece turns on its spot. Every other movement of its bone
/// comes on top, so no clip turns it.
#[derive(Clone, Debug, serde::Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub struct Wheel {
    pub bone: u32,
    /// Its middle, in the measures of `mesh.v`. The axle lies across the piece, along x.
    pub axle: [f32; 3],
    pub radius: f32,
    /// How far it turns into a corner, as a share of what a front wheel does: 1 on a front axle, less on a second one behind it.
    #[serde(default)]
    pub steer: f32,
}

/// A belt whose paint runs along it by the ground covered, as a wheel turns. It keeps its shape.
#[derive(Clone, Debug, serde::Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub struct Track {
    pub bone: u32,
    /// How far right of the middle it runs.
    pub x: f32,
    /// The length of one link, in map units.
    pub link: f32,
    /// How far it is in the sheet, in shares of its width and height, from one link to the next one ahead of it on the top run. The
    /// belt is painted as one strip round the loop, all its links alike, with one more before its first.
    pub ahead: [f32; 2],
}

fn once() -> f32 {
    1.
}

/// A corner held by a bone from this number on hangs on a wheel or a track (models.wgsl).
pub(super) const WHEEL: usize = 128;
const WHEELS: usize = 64;
/// The ground after which the count of it starts again, in map units. Every wheel turns a whole number of times on it, so none jumps.
const LAP: f32 = 2048.;
/// The largest wheel for which that is within 2% of its real rate.
const BROAD: f32 = 13.;

/// The ground covered, as the shader takes it: the low byte, then the high one.
pub fn rolled(ground: f32) -> [u8; 2] {
    ((ground.rem_euclid(LAP) / LAP * 65536.) as u32 as u16).to_le_bytes()
}

impl Foot {
    /// How much of the clip it takes at a point of the round. It bears weight where that is 0.
    fn lifted(&self, phase: f32) -> f32 {
        let period = if self.twice { 0.5 } else { 1. };
        let k = (phase - self.lift).rem_euclid(period) / self.swing;
        // It lands and lifts on a row, though a third or a 48th is never quite one in these numbers.
        let edge = k.min(1. - k);
        if edge < 1e-3 {
            0.
        } else {
            relief::smooth(0., 0.3, edge)
        }
    }
}

impl Gait {
    pub fn check(&self, bones: u32, march: Option<&Clip>) -> Result<(), String> {
        let mut own: Vec<usize> = (self.feet.iter().flat_map(|f| f.bones.iter().copied()))
            .chain(self.wheels.iter().map(|w| w.bone as usize))
            .chain(self.tracks.iter().map(|t| t.bone as usize))
            .collect();
        let count = own.len();
        own.sort_unstable();
        own.dedup();
        if count == 0 || own.len() < count || own[0] == 0 || own[count - 1] >= bones as usize {
            return Err("a gait whose bones are missing, shared or the stone".into());
        }
        if !(self.cycles > 0. && self.cycles <= 4. && (2. * self.cycles).fract() == 0.) {
            return Err("a gait that ends a hex in the middle of a step".into());
        }
        let whole = |f: &Foot| {
            !f.bones.is_empty()
                && (0. ..1.).contains(&f.lift)
                && f.swing > 0.
                && f.swing <= if f.twice { 0.25 } else { 0.5 }
        };
        if !self.feet.iter().all(whole) {
            return Err("a foot that is off the ground too long, or never".into());
        }
        if self.feet.iter().any(|f| f.twice)
            && !(self.passes
                && self.cycles == 0.5
                && self.feet.len() == 2
                && self.feet.iter().all(|f| f.twice))
        {
            return Err(
                "a two-step walk needs two passing feet, each lifting twice in two hexes".into(),
            );
        }
        if self.passes && self.feet.is_empty() {
            return Err("a walk without feet".into());
        }
        if !self.feet.is_empty() {
            let clip = march
                .filter(|c| c.round)
                .ok_or("feet without a march that goes round")?;
            let down = |f: &Foot, row: u16| {
                f.lifted(f32::from(row % clip.count) / f32::from(clip.count)) == 0.
            };
            if !(self.feet.iter()).all(|f| (0..clip.count).any(|row| !down(f, row))) {
                return Err("a foot that no row of the march lifts".into());
            }
            for row in 0..clip.count {
                // Between two rows a foot stands only if it does in both.
                let bears = |f: &&Foot| down(f, row) && down(f, row + 1);
                let bear = self.feet.iter().filter(bears).count();
                if 2 * bear < self.feet.len() {
                    return Err(format!(
                        "only {bear} feet bear it after row {row} of the march"
                    ));
                }
            }
        }
        let round = |w: &Wheel| {
            (0.5..=BROAD).contains(&w.radius)
                && w.axle.iter().all(|v| v.is_finite())
                && (-1. ..=1.).contains(&w.steer)
        };
        if self.wheels.len() + self.tracks.len() > WHEELS || !self.wheels.iter().all(round) {
            return Err("a wheel that cannot turn".into());
        }
        // Links longer than the piece's own stone, or so far apart in the sheet, are a slip of the pen.
        let runs = |t: &Track| {
            let far = t.ahead[0].hypot(t.ahead[1]);
            t.x.is_finite() && (0.2..=20.).contains(&t.link) && far > 0. && far < 0.25
        };
        if !self.tracks.iter().all(runs) {
            return Err("a track that cannot run".into());
        }
        Ok(())
    }

    /// Keep each foot that bears weight where it stands on the stone, unless the feet pass under him.
    pub fn plant(&self, bend: &mut Bend, clip: &Clip) {
        if self.passes {
            return;
        }
        let width = bend.bones as usize * 12;
        let (rest, walk) = bend.poses.split_at_mut(usize::from(clip.first) * width);
        let rows = walk.chunks_exact_mut(width).take(clip.count.into());
        for (i, pose) in rows.enumerate() {
            let phase = i as f32 / f32::from(clip.count);
            for foot in &self.feet {
                let amount = foot.lifted(phase);
                for at in foot.bones.iter().map(|b| b * 12) {
                    for (m, &base) in pose[at..at + 12].iter_mut().zip(&rest[at..]) {
                        *m = base + amount * (*m - base);
                    }
                }
            }
        }
    }

    /// Tell the shader of the wheels and tracks: their corners by the number of the bone that holds them, and what moves each in columns
    /// after the last bone, the last first. This has to come after everything else that touches the poses. It gives back
    /// how many bones wide they are now.
    pub fn mount(&self, bend: &mut Bend) -> Result<u32, String> {
        let wheels = self.wheels.iter().map(|w| {
            let [x, y, z] = w.axle;
            let turns = (LAP / (TAU * w.radius)).round();
            (w.bone, [x, y, z, turns, w.bone as f32, 0., w.steer, 0.])
        });
        let tracks = self.tracks.iter().map(|t| {
            let ([u, v], links) = (t.ahead, (LAP / t.link).round());
            (t.bone, [t.x, 0., 0., links, t.bone as f32, 1., u, v])
        });
        let parts: Vec<(u32, [f32; 8])> = wheels.chain(tracks).collect();
        let (old, more) = (bend.bones as usize * 12, parts.len());
        if more == 0 {
            return Ok(bend.bones);
        }
        self.hang(&mut bend.holds)?;
        let mut poses = Vec::with_capacity(bend.poses.len() / old * (old + 12 * more));
        for (row, pose) in bend.poses.chunks_exact(old).enumerate() {
            poses.extend_from_slice(pose);
            for (_, part) in parts.iter().rev() {
                let mut told = [0.; 12];
                if row == 0 {
                    told[..8].copy_from_slice(part);
                }
                poses.extend(told);
            }
        }
        bend.poses = poses;
        Ok(bend.bones + more as u32)
    }

    /// Hang what goes with a wheel or a track on its number from [`WHEEL`] up.
    pub fn hang(&self, holds: &mut [Hold]) -> Result<(), String> {
        let parts = self.wheels.iter().map(|w| w.bone);
        let parts: Vec<u32> = parts.chain(self.tracks.iter().map(|t| t.bone)).collect();
        for hold in holds {
            for i in 0..4 {
                let here = |&p: &u32| p == u32::from(hold.bones[i]);
                let Some(k) = parts.iter().position(here).filter(|_| hold.shares[i] > 0) else {
                    continue;
                };
                hold.bones[i] = (WHEEL + k) as u8;
                // The shader looks for a track in the first place.
                if k >= self.wheels.len() {
                    if hold.shares[i] < 255 {
                        return Err("a track with a corner that hangs on something else too".into());
                    }
                    hold.bones.swap(0, i);
                    hold.shares.swap(0, i);
                }
            }
        }
        Ok(())
    }
}

/// A blow can start in mid-step. Keep the existing idle blend and ease what remains of the walk back to rest.
pub fn close(rest: u8, ms: f32) -> u8 {
    255 - (f32::from(255 - rest) * relief::smooth(0., 210., ms)).round() as u8
}

/// The caller counts half rounds using [`Gait::cycles`]. A soldier with [`Foot::twice`] takes two steps
/// per half round. A horse without a gait needs a full round per hex to bring its hind legs through.
pub fn step(share: f32, steps: f32, bones: u32) -> (f32, u8) {
    let steps = if bones == 32 { 2. * steps } else { steps };
    let edge = steps * share.min(1. - share);
    let rest = 1. - relief::smooth(0., 0.25, edge);
    (0.0625 + 0.5 * steps * share, (255. * rest).round() as u8)
}

/// How far ahead in its march a unit always is, in rounds of the clip, so that those who set off together don't lift the same foot
/// together. It never changes: a step is as long and as quick as ever, and only the blend at either end (`step`) sees another foot.
///
/// The step of a foot soldier looks the same again after half a round ([`Foot::twice`]), and he may be nearly anywhere in it: only from an
/// eighth of a round to three sixteenths a blow that cuts his march short finds his feet too far from where he stands. Anyone else keeps
/// within a quarter of a round: further on, the feet of a Settler or a Cavalry horse dart to their place at twice the speed as it sets
/// off or stops.
pub fn apart(id: u32, gait: Option<&Gait>) -> f32 {
    // By the golden ratio, units trained one after another are never close.
    let own = (f64::from(id) * 0.618_033_988_749_895).fract() as f32;
    if gait.is_some_and(|g| g.feet.iter().any(|f| f.twice)) {
        0.4375 * own + 0.1875
    } else {
        0.25 * own - 0.0625
    }
}

// Legacy walks were authored with the legs planted as in the mesh. The pose
// between orders can change independently of that walk.
const PLANTED: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];

/// The packs walk on a treadmill. Keep their swing, but bring each chain back
/// to its planted pose for support. Do this once, before uploading the poses.
/// The gun has two extra bones ahead of its crew, the rider one fewer ahead
/// of the horse's legs. Leave wheel rotations and all other clips alone.
pub fn prepare(name: &str, bend: &mut Bend, clip: &Clip) {
    let gun = name == "unit-gun";
    let (first, lift): (usize, &[f32]) = match bend.bones {
        20..=25 => (if gun { 12 } else { 10 }, &[0.0625, 0.5625]),
        32 => (
            if name == "unit-rider" { 5 } else { 6 },
            &[0.68, 0., 0.47, 0.64],
        ),
        _ => return,
    };
    let width = bend.bones as usize * 12;
    let walk = &mut bend.poses[usize::from(clip.first) * width..];
    for (i, pose) in walk
        .chunks_exact_mut(width)
        .take(clip.count.into())
        .enumerate()
    {
        let phase = i as f32 / f32::from(clip.count);
        // The human rig has an arm between the leg chains. Only touch the
        // three bones of each leg. Blending opposed rotations can flatten a spear.
        let spacing = if bend.bones == 32 { 3 } else { 6 };
        for (leg, start) in lift.iter().enumerate() {
            let amount = 0.85 * (TAU * (phase - start)).sin().max(0.).powi(2);
            let at = (first + leg * spacing) * 12;
            for (m, base) in pose[at..at + 36]
                .iter_mut()
                .zip(PLANTED.into_iter().cycle())
            {
                *m = base + amount * (*m - base);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{cast, pack};

    #[test]
    fn one_step_per_hex_without_stopping_at_the_bends() {
        for steps in [1., 3.] {
            assert_eq!(step(0., steps, 24), (0.0625, 255));
            for i in 1..(4. * steps) as u32 {
                let (phase, rest) = step(i as f32 / (4. * steps), steps, 24);
                assert_eq!(rest, 0);
                assert_eq!(phase, 0.0625 + i as f32 / 8.);
            }
            assert_eq!(step(1., steps, 24), (0.0625 + steps / 2., 255));
        }
    }

    /// How far apart two moments of a march are, where it looks the same again after a `round`.
    fn between(a: f32, b: f32, round: f32) -> f32 {
        let off = (a - b).rem_euclid(round);
        off.min(round - off)
    }

    #[test]
    fn units_that_march_together_are_never_in_step() {
        let foot = |twice| Foot {
            bones: vec![1],
            lift: 0.,
            swing: 0.25,
            twice,
        };
        let gait = |twice| Gait {
            cycles: 0.5,
            passes: true,
            feet: vec![foot(twice)],
            wheels: vec![],
            tracks: vec![],
        };
        for (gait, round) in [(Some(gait(true)), 0.5), (Some(gait(false)), 1.), (None, 1.)] {
            let own = |id| apart(id, gait.as_ref());
            for id in 0..2000 {
                assert_eq!(own(id), own(id));
                assert!(gait.as_ref().is_some_and(|g| g.feet[0].twice) || own(id).abs() < 0.1876);
                // Five trained one after another, in any order side by side.
                for next in id + 1..id + 5 {
                    let off = between(own(id), own(next), round);
                    assert!(off > 0.035, "{id} and {next}: {off}");
                }
            }
        }
    }

    /// How much of 255 a corner hangs on these bones, in whichever place it names them.
    fn share(hold: &pack::Hold, bones: &[usize]) -> u32 {
        (hold.bones.iter().zip(hold.shares))
            .filter(|(b, _)| bones.contains(&usize::from(**b)))
            .map(|(_, share)| u32::from(share))
            .sum()
    }

    // The chariot's mesh has a raised hoof. Pose zero sets it down.
    fn standing_height(b: &Bend, foot: usize, position: [f32; 3]) -> f32 {
        let z = glam::Vec4::from_slice(&b.poses[foot * 12 + 8..]);
        z.dot(glam::Vec3::from(position).extend(1.))
    }

    // A point on the sole, measured in the same coordinates and with the
    // same two pose rows and standing weight as the vertex shader.
    fn hoof_travel(pack: &pack::Pack, clip: &Clip, foot: usize, declared: bool) -> f32 {
        let b = pack.bend.as_ref().unwrap();
        let (hold, corner) = b
            .holds
            .iter()
            .zip(&pack.corners)
            .filter(|(h, _)| share(h, &[foot]) > 200)
            .min_by(|(_, a), (_, z)| {
                standing_height(b, foot, a.position)
                    .total_cmp(&standing_height(b, foot, z.position))
            })
            .expect("a vertex on the hoof");
        let point = glam::Vec3::from(corner.position).extend(1.);
        let at = |row: u16| {
            let mut position = glam::Vec3::ZERO;
            for (bone, weight) in hold.bones.into_iter().zip(hold.shares) {
                if weight == 0 {
                    continue;
                }
                let start = (usize::from(row) * b.bones as usize + usize::from(bone)) * 12;
                let m = &b.poses[start..start + 12];
                let axis = |i| glam::Vec4::from_slice(&m[i..]).dot(point);
                position += glam::vec3(axis(0), axis(4), axis(8)) * (f32::from(weight) / 255.);
            }
            position
        };
        (0..=60)
            .map(|tick| {
                let share = tick as f32 / 60.;
                // The whole round, which may take a pack that says how it walks more than one hex.
                let (phase, rest) = if declared {
                    (share, 0)
                } else {
                    step(share, 1., b.bones)
                };
                let ([a, z], part) = clip.at(phase);
                let moving = at(a).lerp(at(z), f32::from(part) / 255.);
                moving.distance(at(0)) * (1. - f32::from(rest) / 255.)
            })
            .fold(0., f32::max)
    }

    /// The same for a pack that says how it walks: a foot that bears weight is where it stands, with every corner of its sole, and
    /// nothing but the legs is touched.
    fn stands_on_its_feet(name: &str, pack: &pack::Pack, clip: &Clip, gait: &Gait, old: &[f32]) {
        let b = pack.bend.as_ref().unwrap();
        let width = b.bones as usize * 12;
        let bone = |row: usize, k: usize| &b.poses[row * width + k * 12..][..12];
        for i in 0..clip.count {
            let (row, phase) = (
                usize::from(clip.first + i),
                f32::from(i) / f32::from(clip.count),
            );
            for foot in gait.feet.iter().filter(|_| !gait.passes) {
                let bears = foot.lifted(phase) == 0.;
                for &k in &foot.bones {
                    assert!(!bears || bone(row, k) == bone(0, k), "{name} row {row}");
                }
            }
            for k in 0..b.bones as usize {
                if gait.passes || !gait.feet.iter().any(|f| f.bones.contains(&k)) {
                    let at = row * width + k * 12;
                    assert_eq!(&old[at..at + 12], bone(row, k), "{name} row {row} bone {k}");
                }
            }
        }
        if gait.passes {
            passes_under(name, pack, clip, gait);
        }
        for foot in &gait.feet {
            let sole = foot.bones[foot.bones.len() - 1];
            assert!(
                hoof_travel(pack, clip, sole, true) > 1.,
                "{name}: bone {sole}"
            );
            let slips = slips(pack, foot);
            assert!(slips.is_none(), "{name}: the sole at {slips:?}");
        }
    }

    /// Feet that pass under the body: one that bears weight lies on the stone and only goes back, straight, and each leads in turn.
    fn passes_under(name: &str, pack: &pack::Pack, clip: &Clip, gait: &Gait) {
        let b = pack.bend.as_ref().unwrap();
        let (width, count) = (b.bones as usize * 12, usize::from(clip.count));
        let stone = |what: &str| pack.manifest["base"][what].as_f64().unwrap() as f32;
        let high = stone("high");
        // The middle of a sole, its height over the stone and its reach, at a half row of the march.
        let sole = |half: usize, foot: &Foot| {
            let bone = foot.bones[foot.bones.len() - 1];
            let row = |i: usize| (usize::from(clip.first) + i % count) * width + bone * 12;
            let [a, z] = [half / 2, half.div_ceil(2)].map(|i| &b.poses[row(i)..][..12]);
            let m: Vec<f32> = a.iter().zip(z).map(|(a, z)| (a + z) / 2.).collect();
            let axis = |i: usize, p: glam::Vec4| glam::Vec4::from_slice(&m[i..]).dot(p);
            let (mut sum, mut low, mut far, mut n) = (glam::Vec2::ZERO, f32::MAX, 0_f32, 0.);
            for (corner, hold) in pack.corners.iter().zip(&b.holds) {
                if share(hold, &[bone]) > 240 && standing_height(b, bone, corner.position) < 3.6 {
                    let p = glam::Vec3::from(corner.position).extend(1.);
                    let at = glam::vec2(axis(0, p), axis(4, p));
                    (sum, low, far, n) =
                        (sum + at, low.min(axis(8, p)), far.max(at.length()), n + 1.);
                }
            }
            (sum / n, low - high, far)
        };
        for foot in &gait.feet {
            let bears = |i: usize| foot.lifted((i % count) as f32 / count as f32) == 0.;
            let (mut back, mut side) = (0., [f32::MAX, f32::MIN]);
            for i in 0..count {
                let (at, low, far) = sole(2 * i, foot);
                assert!(low > -0.02, "{name} row {i}: a sole {low} in the stone");
                // Four-legged pieces stand wide. The walker's feet already reach 19.25 at rest.
                let limit = if gait.feet.len() > 2 {
                    20.
                } else if bears(i) {
                    stone("radius") - 0.3 // Never near the rim.
                } else {
                    stone("radius") // The gunner walks beside his gun, on a stone much wider than a man's.
                };
                assert!(far < limit, "{name} row {i}: a sole at {far}");
                if bears(i) {
                    assert!(low < 0.05, "{name} row {i}: a sole {low} over the stone");
                    side = [side[0].min(at.x), side[1].max(at.x)];
                }
                if bears(i) && bears(i + 1) {
                    let way = at.y - sole(2 * i + 2, foot).0.y;
                    assert!(way > -0.05, "{name} row {i}: a sole goes ahead by {}", -way);
                    back += way;
                }
            }
            assert!(back > 2., "{name}: a sole passes back by {back} only");
            assert!(
                side[1] - side[0] < 0.15,
                "{name}: a sole wanders by {side:?}"
            );
        }
        for half in 0..2 * count {
            let low = (gait.feet.iter().map(|f| sole(half, f).1)).fold(f32::MAX, f32::min);
            assert!(
                low < 0.05,
                "{name} row {}: he floats by {low}",
                half as f32 / 2.
            );
        }
        if let [one, other] = &gait.feet[..] {
            let lead = |i| sole(2 * i, one).0.y - sole(2 * i, other).0.y;
            let leads = || (0..count).map(lead);
            let (least, most) = (leads().fold(0., f32::min), leads().fold(0., f32::max));
            assert!(
                least < -2. && most > 2.,
                "{name}: one foot always leads, {least} to {most}"
            );
        }
    }

    /// A corner of a foot's sole that something else than that leg carries too.
    fn slips(pack: &pack::Pack, foot: &Foot) -> Option<[f32; 3]> {
        let sole = &foot.bones[foot.bones.len() - 1..];
        // The stone's top is at 2.77.
        let b = pack.bend.as_ref().unwrap();
        (b.holds.iter().zip(&pack.corners))
            .filter(|(h, c)| share(h, sole) > 0 && standing_height(b, sole[0], c.position) < 3.6)
            .find(|(h, _)| share(h, &foot.bones) <= 240)
            .map(|(_, c)| c.position)
    }

    #[test]
    #[should_panic(expected = "a sole at")]
    fn a_walker_cannot_step_beyond_the_rim() {
        let (gait, clip, mut pack) = walker(|_| ()).unwrap();
        let b = pack.bend.as_mut().unwrap();
        let at = usize::from(clip.first) * b.bones as usize + 6;
        b.poses[at * 12 + 3] += 10.;
        passes_under("unit-walker", &pack, &clip, &gait);
    }

    #[test]
    fn a_sole_is_found_wherever_a_corner_names_it() {
        let (gait, clip, mut pack) = walker(|_| ()).unwrap();
        let old = pack.bend.as_ref().unwrap().poses.clone();
        gait.plant(pack.bend.as_mut().unwrap(), &clip);
        for hold in &mut pack.bend.as_mut().unwrap().holds {
            hold.bones.rotate_right(1);
            hold.shares.rotate_right(1);
        }
        stands_on_its_feet("unit-walker", &pack, &clip, &gait, &old);
        // Half of one low corner goes to the next leg, which then drags it along.
        let [foot, other] = [&gait.feet[0], &gait.feet[1]];
        let (sole, next) = (foot.bones[2], other.bones[2]);
        let low = (pack.corners.iter().zip(&pack.bend.as_ref().unwrap().holds))
            .position(|(c, h)| c.position[2] < 3.6 && share(h, &[sole]) > 240)
            .unwrap();
        for [first, second] in [[sole, next], [next, sole]] {
            pack.bend.as_mut().unwrap().holds[low] = pack::Hold {
                bones: [first as u8, second as u8, 0, 0],
                shares: [128, 127, 0, 0],
            };
            assert_eq!(slips(&pack, foot), Some(pack.corners[low].position));
        }
    }

    fn walker(change: impl Fn(&mut serde_json::Value)) -> Result<(Gait, Clip, pack::Pack), String> {
        let pack = pack::Pack::read(&pack::files("unit-walker")).unwrap();
        // One foot at a time, each where the clip lifts it.
        let foot = |last: usize, lift: f32| serde_json::json!({"bones": [last - 2, last - 1, last], "lift": lift, "swing": 0.1875});
        let mut gait = serde_json::json!({"cycles": 1, "feet": [foot(6, 0.125), foot(9, 0.3125), foot(15, 0.625), foot(12, 0.8125)]});
        change(&mut gait);
        let gait: Gait = serde_json::from_value(gait).map_err(|e| e.to_string())?;
        let clip: Clip = serde_json::from_value(pack.manifest["clips"]["march"].clone()).unwrap();
        gait.check(pack.bend.as_ref().unwrap().bones, Some(&clip))?;
        Ok((gait, clip, pack))
    }

    #[test]
    fn a_pack_that_says_how_it_walks_does_so() {
        let (gait, clip, mut pack) = walker(|_| ()).unwrap();
        let old = pack.bend.as_ref().unwrap().poses.clone();
        gait.plant(pack.bend.as_mut().unwrap(), &clip);
        let b = pack.bend.as_ref().unwrap();
        for i in 0..clip.count {
            let up = |f: &Foot| f.lifted(f32::from(i) / f32::from(clip.count)) > 0.;
            assert!(gait.feet.iter().filter(|f| up(f)).count() <= 1);
        }
        assert_ne!(old, b.poses);
        stands_on_its_feet("unit-walker", &pack, &clip, &gait, &old);
        for foot in &gait.feet {
            assert_eq!(foot.lifted(foot.lift), 0.);
            assert_eq!(foot.lifted(foot.lift + 0.09), 1.);
            assert_eq!(foot.lifted(foot.lift + 0.2), 0.);
        }
    }

    /// The feet of these pass under them. Each leads in turn, level on the stone while it bears weight, and no joint opens.
    #[test]
    fn a_man_whose_feet_pass_under_him_stays_whole() {
        let mut walkers = 0;
        for piece in cast::PIECES {
            let name = format!("unit-{piece}");
            let gait = pack::Pack::read(&pack::files(&name)).unwrap().manifest["gait"].clone();
            if gait["passes"] == true && gait["feet"].as_array().unwrap().len() == 2 {
                stays_whole(&name);
                walkers += 1;
            }
        }
        assert!(walkers >= 2, "only {walkers} walk so");
    }

    fn stays_whole(name: &str) {
        use glam::{DMat3, DVec3, dvec3};
        type Part = (DMat3, DVec3);
        let mut pack = pack::Pack::read(&pack::files(name)).unwrap();
        let read = |what: &serde_json::Value| what.to_string();
        let gait: &Gait = &serde_json::from_str(&read(&pack.manifest["gait"])).unwrap();
        let [march, idle]: [Clip; 2] = ["march", "idle"]
            .map(|c| serde_json::from_str(&read(&pack.manifest["clips"][c])).unwrap());
        let b = pack.bend.as_mut().unwrap();
        gait.check(b.bones, Some(&march)).unwrap();
        assert!(gait.passes && gait.feet.iter().all(|f| f.bones.len() == 1));

        let width = b.bones as usize * 12;
        let rows = |poses: &[f32]| -> Vec<Vec<Part>> {
            let part = |m: &[f32]| {
                let v = |i: usize| dvec3(m[i].into(), m[i + 1].into(), m[i + 2].into());
                let turn = DMat3::from_cols(v(0), v(4), v(8)).transpose();
                (turn, dvec3(m[3].into(), m[7].into(), m[11].into()))
            };
            let row = |r: &[f32]| r.as_chunks::<12>().0.iter().map(|m| part(m)).collect();
            poses.chunks_exact(width).map(row).collect()
        };
        let mix = |a: &[Part], z: &[Part], k: f64| -> Vec<Part> {
            let part = |(a, z): (&Part, &Part)| (a.0 * (1. - k) + z.0 * k, a.1.lerp(z.1, k));
            a.iter().zip(z).map(part).collect()
        };
        // How far a bone is from a turn without stretch.
        let bent = |m: &DMat3| {
            (m.transpose() * *m - DMat3::IDENTITY)
                .to_cols_array()
                .iter()
                .fold(0., |most: f64, v| most.max(v.abs()))
        };
        let written = b.poses.clone();
        gait.plant(b, &march);
        assert_eq!(written, b.poses, "nothing of him is held");
        let all = rows(&b.poses);
        let (first, count) = (usize::from(march.first), usize::from(march.count));
        let walk = &all[first..first + count];
        let foot = |f: &Foot| f.bones[0];

        // A hit on the march used to put the Scout's feet back under him in a single frame (18 px).
        // Check the approach as well as that last frame. East at 1.25x, 30 Hz, with eight frame offsets.
        if gait.feet[0].twice {
            let screen = |v: DVec3| {
                let (s, c) = 50_f64.to_radians().sin_cos();
                let f = 500. / 19.8_f64.to_radians().tan();
                glam::dvec2(v.y, -v.x * s - v.z * c) * (f / (f / 1.25 + v.x * c - v.z * s))
            };
            let level = pack.models.values().next().unwrap().levels.last().unwrap();
            for k in gait.feet.iter().map(foot) {
                let soles: Vec<_> = level
                    .corners
                    .clone()
                    .map(|i| i as usize)
                    .filter(|&i| {
                        share(&b.holds[i], &[k]) == 255 && pack.corners[i].position[2] < 3.802
                    })
                    .map(|i| DVec3::from(pack.corners[i].position.map(f64::from)))
                    .collect();
                assert!(!soles.is_empty(), "{name} foot {k}");
                let standing = all[usize::from(idle.first)][k];
                let ends = [225., 250., 300., 375., 425.];
                for (end, own) in (ends.into_iter())
                    .flat_map(|end| (0..9).map(move |id| (end, apart(id, Some(gait)))))
                {
                    for offset in 0..8 {
                        let mut last = standing;
                        for tick in 0..=14 {
                            let left = (tick as f32 - offset as f32 / 8.).max(0.) * 1000. / 30.;
                            let (phase, rest) = step((end - left).max(0.) / 500., 1., 0);
                            let ([a, b], part) = march.at(phase + own);
                            let weight = f64::from(close(rest, left)) / 255.;
                            let (a, b) = (all[usize::from(a)][k], all[usize::from(b)][k]);
                            let t = f64::from(part) / 255.;
                            let now = (
                                (a.0 * (1. - t) + b.0 * t) * (1. - weight) + standing.0 * weight,
                                a.1.lerp(b.1, t).lerp(standing.1, weight),
                            );
                            for p in &soles {
                                let px = screen(last.0 * *p + last.1)
                                    .distance(screen(now.0 * *p + now.1));
                                assert!(
                                    px < 5.,
                                    "{name} foot {k}, interrupted at {end} ms, {own} ahead: {px} px"
                                );
                            }
                            last = now;
                        }
                    }
                }
            }
        }

        for (i, row) in walk.iter().enumerate() {
            for k in gait.feet.iter().map(foot) {
                let (now, next) = (row[k].0, walk[(i + 1) % count][k].0);
                assert!(
                    bent(&now) < 1e-4,
                    "{name} row {i}: foot {k} is out of shape"
                );
                assert!(
                    (now.determinant() - 1.).abs() < 1e-4,
                    "{name} row {i}: foot {k}"
                );
                let turn = now.transpose() * next;
                let trace = turn.x_axis.x + turn.y_axis.y + turn.z_axis.z;
                let angle = ((trace - 1.) / 2.).clamp(-1., 1.).acos().to_degrees();
                assert!(angle < 20., "{name} row {i}: foot {k} turns by {angle}");
            }
        }

        // All that a move draws: between two rows, and as he sets off and stops, from any moment of his standing.
        let mut drawn: Vec<Vec<Part>> = walk.to_vec();
        let own = [1, 2, 8].map(|id| apart(id, Some(gait)));
        let mut in_step = 0;
        for (own, steps, tick) in ([0., own[0], own[1], own[2]].into_iter())
            .flat_map(|own| [1., 2.].map(|hexes| (own, 2. * gait.cycles * hexes)))
            .flat_map(|(own, steps)| (0..=240).map(move |tick| (own, steps, tick)))
        {
            let (phase, rest) = step(tick as f32 / 240., steps, 0);
            let ([a, z], part) = march.at(phase + own);
            let on = f64::from(part) / 255.;
            let moving = mix(&all[usize::from(a)], &all[usize::from(z)], on);
            for stand in (0..idle.count).step_by(if rest > 0 { 6 } else { 24 }) {
                let still = &all[usize::from(idle.first + stand)];
                drawn.push(mix(&moving, still, f64::from(rest) / 255.));
            }
            if own == 0. {
                in_step = drawn.len();
            }
        }
        // The gun's carriage and wheel come before its gunner's own bones.
        let ahead = foot(&gait.feet[0]) - 12;
        for (what, limb, body) in [
            ("left hip", 10, 1),
            ("left knee", 11, 10),
            ("left ankle", 12, 11),
            ("right hip", 16, 1),
            ("right knee", 17, 16),
            ("right ankle", 18, 17),
        ] {
            let (limb, body) = (limb + ahead, body + ahead);
            // The one point that both bones put in the same place in every row. A knee has a line of those; the small share keeps to one.
            let apart = |r: &[Part]| (r[limb].0 - r[body].0, r[limb].1 - r[body].1);
            let (mut square, mut sum) = (DMat3::IDENTITY * 1e-6, DVec3::ZERO);
            for (turn, way) in walk.iter().chain(&all[..1]).map(|r| apart(r)) {
                square += turn.transpose() * turn;
                sum -= turn.transpose() * way;
            }
            let joint = square.inverse() * sum;
            let gap = |r: &Vec<Part>| {
                let (turn, way) = apart(r);
                (turn * joint + way).length()
            };
            let most = drawn.iter().map(gap).fold(0., f64::max);
            assert!(most < 0.01, "{name}: his {what} parts by {most}");
        }
        // Halfway between two turns a bone is a little short. The Settler rolls hers from heel to toe, so some moments of her walk lie
        // further from how she stands. Seen for 60 ms as she sets off or stops, that is less than any horse's hoof loses (0.74).
        let limit = if name == "unit-settler" { 0.85 } else { 0.95 };
        for k in gait.feet.iter().map(foot) {
            for (rows, limit) in [(&drawn[..in_step], 0.95), (&drawn[in_step..], limit)] {
                let least = (rows.iter().map(|r| r[k].0.determinant())).fold(1., f64::min);
                assert!(least > limit, "{name}: foot {k} shrinks to {least}");
            }
        }
    }

    #[test]
    fn a_gait_nothing_could_walk_with_is_refused() {
        type Harm = fn(&mut serde_json::Value);
        let harms: [(&str, Harm); 16] = [
            ("nothing", |g| g["feet"] = serde_json::json!([])),
            ("a walk without feet", |g| {
                (g["passes"], g["feet"]) = (true.into(), serde_json::json!([]));
                g["wheels"] = serde_json::json!([{"bone": 1, "axle": [0, 0, 5], "radius": 5}])
            }),
            ("the stone as a leg", |g| {
                g["feet"][0]["bones"][0] = 0.into()
            }),
            ("a bone that is not there", |g| {
                g["feet"][0]["bones"][2] = 16.into()
            }),
            ("one bone in two legs", |g| {
                g["feet"][0]["bones"][2] = 9.into()
            }),
            ("half a step", |g| g["cycles"] = 0.75.into()),
            ("a leap", |g| {
                for k in 0..3 {
                    g["feet"][k]["lift"] = 0.into();
                }
            }),
            ("a foot that is never down", |g| {
                g["feet"][0]["swing"] = 0.9.into()
            }),
            ("a foot that is never up", |g| {
                g["feet"][0]["swing"] = 0.into()
            }),
            ("two feet that lift between the same rows", |g| {
                // Each stands where the other has just left the stone, but between those rows neither does.
                for (k, lift) in [(0, 0.99), (1, 0.01), (2, 0.99), (3, 0.01)] {
                    g["feet"][k]["lift"] = lift.into();
                    g["feet"][k]["swing"] = 0.5.into();
                }
            }),
            ("a foot that lifts between two rows only", |g| {
                g["feet"][0]["swing"] = 0.01.into()
            }),
            (
                "a wheel too large to keep its rate",
                |g| {
                    g["wheels"] = serde_json::json!([{"bone": 1, "axle": [0, 0, 24], "radius": 24}])
                },
            ),
            ("a track whose links lie on one spot of the sheet", |g| {
                g["tracks"] = serde_json::json!([{"bone": 1, "x": 9, "link": 2, "ahead": [0, 0]}])
            }),
            (
                "a track that is a foot",
                |g| {
                    g["tracks"] =
                        serde_json::json!([{"bone": 4, "x": 9, "link": 2, "ahead": [0, 0.01]}])
                },
            ),
            (
                "a wheel without a rim",
                |g| g["wheels"] = serde_json::json!([{"bone": 1, "axle": [0, 0, 5], "radius": 0}]),
            ),
            (
                "a wheel that is a foot",
                |g| g["wheels"] = serde_json::json!([{"bone": 4, "axle": [0, 0, 5], "radius": 5}]),
            ),
        ];
        for (what, harm) in harms {
            assert!(walker(harm).is_err(), "{what}");
        }
        let wheels: Gait = serde_json::from_value(
            serde_json::json!({"wheels": [{"bone": 1, "axle": [0, 0, 5], "radius": 5}]}),
        )
        .unwrap();
        assert_eq!(wheels.check(2, None), Ok(()));
        let (gait, clip, pack) = walker(|_| ()).unwrap();
        let bones = pack.bend.unwrap().bones;
        assert!(gait.check(bones, None).is_err(), "feet without a march");
        let once = Clip {
            round: false,
            ..clip
        };
        assert!(gait.check(bones, Some(&once)).is_err(), "a march that ends");
        // The review's case: every row has a foot down, and between the first two there is none.
        let pair = |lift, bone: usize| Foot {
            bones: vec![bone],
            lift,
            swing: 0.5,
            twice: false,
        };
        let short = Clip { count: 8, ..clip };
        // So is one that lands on the row where the next lifts, wherever that row is.
        for row in 0..48_u8 {
            let first = f32::from(row) / 48.;
            let gait = Gait {
                passes: false,
                cycles: 1.,
                feet: vec![pair(first, 1), pair((first + 0.5) % 1., 2)],
                wheels: vec![],
                tracks: vec![],
            };
            assert_eq!(gait.check(3, Some(&clip)), Ok(()), "row {row}");
        }
        for (first, stands) in [(0., true), (0.0625, false)] {
            let gait = Gait {
                passes: false,
                cycles: 1.,
                feet: vec![pair(first, 1), pair(first + 0.5, 2)],
                wheels: vec![],
                tracks: vec![],
            };
            assert_eq!(gait.check(3, Some(&short)).is_ok(), stands, "{first}");
        }
    }

    #[test]
    fn a_track_is_found_wherever_a_corner_names_it() {
        let gait: Gait = serde_json::from_value(serde_json::json!({
            "wheels": [{"bone": 2, "axle": [0, 0, 5], "radius": 5}],
            "tracks": [{"bone": 1, "x": 9, "link": 2, "ahead": [0, 0.01]}]}))
        .unwrap();
        let mounted = |bones, shares| {
            let holds = vec![pack::Hold { bones, shares }];
            let mut bend = Bend {
                bones: 3,
                holds,
                poses: vec![0.; 36],
            };
            gait.mount(&mut bend).map(|_| bend.holds[0])
        };
        let hold = |bones, shares| Ok(pack::Hold { bones, shares });
        let [belt, wheel] = [WHEEL as u8 + 1, WHEEL as u8];
        assert_eq!(
            mounted([0, 1, 0, 0], [0, 255, 0, 0]),
            hold([belt, 0, 0, 0], [255, 0, 0, 0])
        );
        // The stone's corner only names it, with no weight.
        let stone = ([1, 0, 0, 0], [0, 255, 0, 0]);
        assert_eq!(mounted(stone.0, stone.1), hold(stone.0, stone.1));
        assert_eq!(
            mounted([0, 2, 0, 0], [55, 200, 0, 0]),
            hold([0, wheel, 0, 0], [55, 200, 0, 0])
        );
        assert!(mounted([0, 1, 0, 0], [55, 200, 0, 0]).is_err());
    }

    #[test]
    fn the_ground_covered_starts_again_without_a_jump() {
        let read = |ground| u16::from_le_bytes(rolled(ground));
        assert_eq!([0., 1024., LAP, -LAP / 4.].map(read), [0, 32768, 0, 49152]);
        assert_eq!(read(-1e-9), 0);
        // A wheel is off by less than one part in a hundred for that.
        for radius in (5..=130).map(|r| r as f32 / 10.) {
            let turns = LAP / (TAU * radius);
            assert!((turns.round() / turns - 1.).abs() < 0.02, "{radius}");
        }
    }

    #[test]
    fn legacy_walk_is_independent_of_the_pose_between_orders() {
        let name = "unit-rider";
        let pack = pack::Pack::read(&pack::files(name)).unwrap();
        let clip = serde_json::from_value(pack.manifest["clips"]["march"].clone()).unwrap();
        let mut b = pack.bend.unwrap();
        let width = b.bones as usize * 12;
        let original = b.poses.clone();
        prepare(name, &mut b, &clip);
        let expected = std::mem::replace(&mut b.poses, original);
        b.poses[7 * 12 + 11] += 2.;
        prepare(name, &mut b, &clip);
        assert_eq!(b.poses[width..], expected[width..]);
    }

    #[test]
    fn a_supporting_foot_stays_on_the_stone_and_wheels_keep_their_shape() {
        for piece in cast::PIECES {
            let name = format!("unit-{piece}");
            let mut pack = pack::Pack::read(&pack::files(&name)).unwrap();
            let gait: Option<Gait> = (pack.manifest.get("gait")).map(|g| {
                serde_json::from_value(g.clone()).unwrap_or_else(|e| panic!("{name}: {e}"))
            });
            let Some(march) = pack.manifest["clips"].get("march") else {
                let bones = pack.bend.as_ref().unwrap().bones;
                let whole = gait.map_or(Ok(()), |g| g.check(bones, None));
                assert_eq!(whole, Ok(()), "{name}");
                continue;
            };
            let clip: Clip = serde_json::from_value(march.clone()).unwrap();
            let b = pack.bend.as_mut().unwrap();
            let width = b.bones as usize * 12;
            let old = b.poses.clone();
            match &gait {
                Some(gait) => {
                    gait.check(b.bones, Some(&clip)).expect(&name);
                    gait.plant(b, &clip);
                }
                None => prepare(&name, b, &clip),
            }
            if let Some(gait) = gait {
                stands_on_its_feet(&name, &pack, &clip, &gait, &old);
                continue;
            }
            let b = pack.bend.as_mut().unwrap();
            let feet: &[usize] = match piece {
                "gun" => &[14, 20],
                "rider" => &[7, 10, 13, 16],
                "walker" => &[6, 9, 12, 15],
                _ if b.bones == 32 => &[8, 11, 14, 17],
                _ if (20..=25).contains(&b.bones) => &[12, 18],
                _ => {
                    assert_eq!(old, b.poses);
                    continue;
                }
            };
            let mut lifts = vec![0; feet.len()];
            for i in usize::from(clip.first)..usize::from(clip.first + clip.count) {
                let at = i * width;
                // Every non-leg matrix must match its full-volume authored
                // pose exactly, including the arms, weapon, shield and axle.
                for k in 0..b.bones as usize {
                    if feet.iter().any(|&foot| (foot - 2..=foot).contains(&k)) {
                        continue;
                    }
                    let j = at + 12 * k;
                    assert_eq!(
                        old[j..j + 12],
                        b.poses[j..j + 12],
                        "{name} row {i} bone {k}"
                    );
                }
                let mut planted = 0;
                for (j, &foot) in feet.iter().enumerate() {
                    let k = foot * 12;
                    if PLANTED == b.poses[at + k..at + k + 12] {
                        planted += 1;
                    } else {
                        lifts[j] += 1;
                    }
                }
                assert!(planted > 0, "{name} row {i}");
            }
            assert!(lifts.iter().all(|&n| n > 0));
            let end = usize::from(clip.first + clip.count) * width;
            assert_eq!(old[end..], b.poses[end..]);
            if b.bones == 32 {
                let moving = feet
                    .iter()
                    .filter(|&&k| hoof_travel(&pack, &clip, k, false) > 1.)
                    .count();
                assert!(moving >= 2, "{name} moved only {moving} hooves in one hex");
            }
        }
    }
}
