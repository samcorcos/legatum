//! Now and then a ridden horse with nothing to do lowers its head and grazes, each in its own time. One that is picked, has orders
//! or fights has its head up.
//!
//! A pack has no such movement. As it arrives it is given [`STEPS`] more poses, from almost upright to the muzzle by the stone, just
//! before its standing clip. A horse goes down and up through them, so its neck keeps its length wherever it is called away.
use super::{idle::Idle, models::Clip, pack::Bend, relief};
use crate::noise::hash3;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

const NECK: usize = 2;
const HEAD: usize = 3;
/// Poses below pose zero.
const STEPS: u16 = 12;
/// Seconds between one meal and the next, how long one lasts, and how long the head takes down and up.
const ROUND: f32 = 34.;
const MEAL: f32 = 11.;
const [DOWN, UP]: [f32; 2] = [2.8, 2.2];
/// The first share of the way down only brings the horse and its rider from their standing clip to pose zero.
const SETTLES: f32 = 0.2;
/// Seconds in which a horse that is called has its head up, and one that has to leave at once.
const CALLED: f32 = 0.9;
const LEAVES: f32 = 0.3;

/// Where the neck and the head turn (north and up), and how far each does at the lowest, in degrees.
struct Rig {
    neck: [f32; 2],
    head: [f32; 2],
    turns: [f32; 2],
}

/// Only horses whose riders sit at rest. One doesn't graze under a drawn bow (the Keshig) or a raised sabre (the Cavalry).
fn rig(name: &str) -> Option<Rig> {
    let [neck, head, turns] = match name {
        "unit-horseman" => [[8.871, 21.628], [15.817, 31.254], [-100., 45.]],
        "unit-cataphract" => [[9.052, 22.013], [16.139, 31.835], [-100., 45.]],
        "unit-cuirassier" => [[9.05, 22.01], [16.709, 31.383], [-100., 45.]],
        // His horse has a shorter neck, behind cloth.
        "unit-rider" => [[6.349, 22.341], [13.819, 30.931], [-88., 38.]],
        _ => return None,
    };
    Some(Rig { neck, head, turns })
}

/// A bone turned about a joint that lies at `at` north and up, so far that north goes up.
fn hung(from: [f32; 12], [n, u]: [f32; 2], degrees: f32) -> [f32; 12] {
    let (s, c) = degrees.to_radians().sin_cos();
    let turn = [
        [1., 0., 0., 0.],
        [0., c, -s, n - c * n + s * u],
        [0., s, c, u - s * n - c * u],
    ];
    let mut out = [0.; 12];
    for (i, v) in out.iter_mut().enumerate() {
        let (row, k) = (4 * (i / 4), i % 4);
        *v = (0..3).map(|j| from[row + j] * turn[j][k]).sum::<f32>();
        if k == 3 {
            *v += from[row + 3];
        }
    }
    out
}

/// Give a pack its poses. Its standing clip has to stay last, so it moves up by as many. Returns the first of them.
pub fn prepare(
    name: &str,
    bend: Option<&mut Bend>,
    clips: &mut BTreeMap<String, Clip>,
    idle: &mut Option<Idle>,
) -> Option<u16> {
    let (rig, bend, clip) = (rig(name)?, bend?, clips.get_mut("idle")?);
    let Some(Idle::Own(own)) = idle else {
        return None;
    };
    let (width, first) = (bend.bones as usize * 12, clip.first);
    let rest = bend.poses[..width].to_vec();
    let bone = |pose: &[f32], k: usize| -> [f32; 12] { pose.as_chunks::<12>().0[k] };
    let mut rows = Vec::with_capacity(usize::from(STEPS) * width);
    for step in 1..=STEPS {
        let share = f32::from(step) / f32::from(STEPS);
        let start = rows.len();
        rows.extend_from_slice(&rest);
        // In pose zero every bone lies as the corners are written, so the head's joint is where the neck takes it.
        let neck = hung(bone(&rest, NECK), rig.neck, rig.turns[0] * share);
        let head = hung(neck, rig.head, rig.turns[1] * share * share);
        for (k, m) in [(NECK, neck), (HEAD, head)] {
            rows[start + 12 * k..][..12].copy_from_slice(&m);
        }
    }
    let at = usize::from(first) * width;
    bend.poses.splice(at..at, rows);
    clip.first += STEPS;
    own.first += STEPS;
    Some(first)
}

/// When this unit's round began, and its number.
fn round(id: u32, seconds: f32) -> (f32, i32) {
    let way = seconds / ROUND + hash3(id as i32, 3, 1) as f32;
    ((way - way.floor()) * ROUND, way.floor() as i32)
}

/// How far down a head is that nobody has called, from 0 to 1.
fn low(id: u32, seconds: f32) -> f32 {
    let (t, number) = round(id, seconds);
    // Somewhere else in each round, so that no two horses that once grazed together go on doing so.
    let since = t - (ROUND - MEAL) * hash3(id as i32, number, 5) as f32;
    let nibbles = 0.05 * (0.5 - 0.5 * (TAU * since / 2.6).cos());
    relief::smooth(0., DOWN, since) * (1. - relief::smooth(MEAL - UP, MEAL, since))
        * (1. - nibbles)
}

/// Who has been called, on the board's clock: since when, and until when. That is the end of the round in which they were let go, so
/// that no head drops the moment the player looks elsewhere.
#[derive(Default)]
pub struct Grazing(BTreeMap<u32, [f32; 2]>);

impl Grazing {
    /// Everyone who should have their head up from now on, until the next call.
    pub fn call(&mut self, ids: &[u32], now: f32) {
        for (id, [_, until]) in &mut self.0 {
            if *until == f32::INFINITY && !ids.contains(id) {
                *until = now + ROUND - round(*id, now).0;
            }
        }
        self.0.retain(|_, [_, until]| *until > now);
        for &id in ids {
            self.alert(id, now)[1] = f32::INFINITY;
        }
    }

    fn alert(&mut self, id: u32, now: f32) -> &mut [f32; 2] {
        let end = now + ROUND - round(id, now).0;
        let called = self.0.entry(id).or_insert([now, end]);
        if called[1] <= now {
            *called = [now, end];
        }
        called
    }

    /// The two poses of a unit, how far it is between them, and the weight of its standing clip: as they were unless its horse grazes.
    /// `first` is what [`prepare`] gave, and `moves` whether it does anything but stand.
    pub fn give(
        &mut self,
        first: Option<u16>,
        (id, moves): (u32, bool),
        now: f32,
        (rows, part): ([u16; 2], u8),
        blend: &mut [u8; 4],
        idle: Option<Idle>,
    ) -> ([u16; 2], u8) {
        let as_it_was = (rows, part);
        let (Some(first), Some(idle), true) = (first, idle, now > 0.) else {
            return as_it_was;
        };
        if moves {
            self.alert(id, now);
        }
        let called = self.0.get(&id).filter(|c| now < c[1]);
        let since = called.map(|c| now - c[0]);
        let down = low(id, now) * since.map_or(1., |s| 1. - relief::smooth(0., CALLED, s));
        if down <= 0. {
            return as_it_was;
        }
        // Pose zero comes before the first of the poses.
        let step = ((down - SETTLES) / (1. - SETTLES)).max(0.) * f32::from(STEPS);
        let row = |n: f32| if n < 1. { 0 } else { first + n as u16 - 1 };
        if moves {
            // It had no warning. From the nearest pose straight into the movement.
            let gone = since.unwrap_or(0.) / LEAVES;
            if gone >= 1. {
                return as_it_was;
            }
            *blend = [0; 4];
            let to = rows[usize::from(part > 127)];
            return ([row(step.round()), to], (255. * gone.max(0.)) as u8);
        }
        *blend = idle.under(id, now, (255. * (1. - relief::smooth(0., SETTLES, down))) as u8);
        let whole = step.floor().min(f32::from(STEPS - 1));
        ([row(whole), row(whole + 1.)], (255. * (step - whole)) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{cast, models, pack};
    use super::*;

    const HORSES: [&str; 4] = ["horseman", "cataphract", "cuirassier", "rider"];
    const DT: f32 = 1. / 60.;

    struct Horse {
        pack: pack::Pack,
        first: u16,
        clip: Clip,
        idle: Option<Idle>,
    }

    fn horse(piece: &str) -> Horse {
        let name = format!("unit-{piece}");
        let mut pack = pack::Pack::read(&pack::files(&name)).unwrap();
        let mut clips: BTreeMap<String, Clip> =
            serde_json::from_value(pack.manifest["clips"].clone()).unwrap();
        let mut idle = Some(Idle::Own(clips["idle"]));
        let first = prepare(&name, pack.bend.as_mut(), &mut clips, &mut idle).unwrap();
        let clip = clips["idle"];
        Horse { pack, first, clip, idle }
    }

    fn place(pack: &pack::Pack, row: usize, at: usize) -> glam::Vec3 {
        let b = pack.bend.as_ref().unwrap();
        let (hold, p) = (&b.holds[at], glam::Vec3::from(pack.corners[at].position));
        (hold.bones.into_iter().zip(hold.shares))
            .map(|(bone, share)| {
                let m = &b.poses[(row * b.bones as usize + usize::from(bone)) * 12..][..12];
                let axis = |i| glam::Vec4::from_slice(&m[i..]).dot(p.extend(1.));
                glam::vec3(axis(0), axis(4), axis(8)) * (f32::from(share) / 255.)
            })
            .sum()
    }

    #[test]
    fn a_head_goes_down_on_its_own_joints_and_nothing_else_moves() {
        for piece in cast::PIECES {
            assert_eq!(rig(&format!("unit-{piece}")).is_some(), HORSES.contains(&piece));
        }
        for piece in HORSES {
            let rig = rig(&format!("unit-{piece}")).unwrap();
            let Horse { pack, first, clip, idle } = horse(piece);
            let b = pack.bend.as_ref().unwrap();
            let (width, bones) = (b.bones as usize * 12, b.bones as usize);
            let pose = |row: usize, k: usize| &b.poses[row * width + 12 * k..][..12];
            // The standing clip is still the last, and whole.
            assert!(Idle::own(clip, (b.poses.len() / width) as u32).is_some());
            assert!(matches!(idle, Some(Idle::Own(c)) if c.first == clip.first && c.first == first + STEPS));
            // The joints are where the pack's own march turns the bones about them.
            for row in 1..60 {
                for (joint, [on, bone]) in [(rig.neck, [1, NECK]), (rig.head, [NECK, HEAD])] {
                    let at = |k| {
                        let p = glam::vec4(0., joint[0], joint[1], 1.);
                        let axis = |i| glam::Vec4::from_slice(&pose(row, k)[i..]).dot(p);
                        glam::vec3(axis(0), axis(4), axis(8))
                    };
                    // The Cuirassier's head hangs a hair off the middle, as does nothing that shows.
                    assert!(at(on).distance(at(bone)) < 0.02, "{piece} {bone} row {row}");
                }
            }
            for row in usize::from(first)..usize::from(clip.first) {
                for k in (0..bones).filter(|k| ![NECK, HEAD].contains(k)) {
                    assert_eq!(pose(row, k), pose(0, k), "{piece} bone {k}");
                }
            }
            // The muzzle goes far enough to see at any zoom, and stays above the stone, whose top is at 2.77.
            let lowest = usize::from(clip.first) - 1;
            let mut drop = 0_f32;
            for (at, hold) in b.holds.iter().enumerate() {
                if hold.bones.iter().zip(hold.shares).any(|(k, s)| s > 0 && [2, 3].contains(k)) {
                    let [then, now] = [0, lowest].map(|row| place(&pack, row, at));
                    drop = drop.max(then.z - now.z);
                    assert!(now.z > 2.9, "{piece} at {now}");
                }
            }
            assert!((15.0..26.).contains(&drop), "{piece}: {drop}");
        }
    }

    #[test]
    fn horses_graze_now_and_then_and_not_together() {
        let share = |id| {
            let n = (0..60_000).filter(|n| low(id, *n as f32 / 10.) > 0.5).count();
            n as f32 / 60_000.
        };
        for id in 0..20 {
            assert!((0.2..0.3).contains(&share(id)), "{id}: {}", share(id));
        }
        // Of twenty side by side, seldom more than half at once.
        let many = |t: &i32| (0..20).filter(|id| low(*id, *t as f32) > 0.5).count() > 10;
        assert!((1..3000).filter(many).count() < 60);
        for (id, n) in [(3, 5000), (4, 9000)] {
            for n in 0..n {
                let t = n as f32 * DT;
                assert!((low(id, t) - low(id, t + DT)).abs() < 0.02, "{id} at {t}");
            }
        }
    }

    /// When this horse next has its head right down.
    fn grazing_at(id: u32) -> f32 {
        (1..100_000).map(|n| n as f32 * DT).find(|t| low(id, *t) > 0.94).unwrap()
    }

    #[test]
    fn a_called_horse_lifts_its_head_and_keeps_it_up() {
        let Horse { first, idle, .. } = horse("horseman");
        let mut grazing = Grazing::default();
        let mut row = |g: &mut Grazing, moves, now| {
            let mut blend = [0; 4];
            let (rows, part) = g.give(Some(first), (7, moves), now, ([500, 501], 3), &mut blend, idle);
            (rows, part, blend)
        };
        let t = grazing_at(7);
        let (rows, ..) = row(&mut grazing, false, t);
        assert!(rows[0] >= first + STEPS - 3, "{rows:?}");
        grazing.call(&[7], t);
        assert_eq!(row(&mut grazing, false, t).0, rows, "no jump");
        assert_eq!(row(&mut grazing, false, t + CALLED), ([500, 501], 3, [0; 4]));
        // Let go again, it waits for its next round.
        grazing.call(&[], t + 1.);
        let mut now = t + 1.;
        while round(7, now).1 == round(7, t).1 {
            assert_eq!(row(&mut grazing, false, now).0, [500, 501]);
            now += 0.1;
        }
        assert!((0..400).any(|n| row(&mut grazing, false, now + n as f32 / 10.).0 != [500, 501]));
        // Without a warning it goes straight from there into its movement.
        let mut sudden = Grazing::default();
        let (rows, part, blend) = row(&mut sudden, true, t);
        assert!(rows[0] >= first + STEPS - 3 && rows[1] == 500 && part == 0 && blend == [0; 4]);
        assert_eq!(row(&mut sudden, true, t + LEAVES + 0.01).0, [500, 501]);
        // On a stopped clock, and in a pack without the poses, nothing changes.
        assert_eq!(row(&mut Grazing::default(), false, 0.).0, [500, 501]);
        let other = Grazing::default().give(None, (7, false), t, ([5, 6], 1), &mut [0; 4], idle);
        assert_eq!(other, ([5, 6], 1));
        let _ = models::TOWN;
    }
}
