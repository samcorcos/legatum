//! How a piece stands. A pack's own `idle` clip plays if it has one. Any other person
//! breathes between two small departures from pose zero, made once when the pack arrives. The
//! ordinary skinning pass interpolates either for both the model and its shadow.
use super::{models::Clip, pack::Bend, relief};
use crate::noise::hash3;
use std::f32::consts::TAU;

/// The upper body tips about the waist. Keep the pelvis, legs and stone exactly as authored.
/// Guns (including the crew), vehicles and aircraft have no such rig, and every rider and the chariot have clips of their own.
pub fn prepare(name: &str, bend: &mut Bend) -> Option<[u16; 2]> {
    if !name.starts_with("unit-") || name == "unit-gun" {
        return None;
    }
    if !(20..=25).contains(&bend.bones) {
        return None;
    }
    let waist = 22.;
    let width = bend.bones as usize * 12;
    let first = u16::try_from(bend.poses.len() / width).ok()?;
    let rows = [first, first.checked_add(1)?];
    for sign in [-1_f32, 1.] {
        bend.poses.extend_from_within(..width);
        let start = bend.poses.len() - width;
        for (bone, m) in bend.poses[start..]
            .as_chunks_mut::<12>()
            .0
            .iter_mut()
            .enumerate()
        {
            if !matches!(bone, 2..=9 | 13..=15 | 19..) {
                continue;
            }
            // Compose the same small forward lean and breath with each upper bone,
            // so a spear, shield and the hands holding them stay together.
            let (s, c) = (sign * 0.045).sin_cos();
            m[11] -= waist;
            for k in 4..8 {
                (m[k], m[k + 4]) = (c * m[k] - s * m[k + 4], s * m[k] + c * m[k + 4]);
            }
            m[11] += waist + sign * 0.35;
        }
    }
    Some(rows)
}

/// Vary the period as well as the phase, stable across camera and roster changes.
fn breath(id: u32, seconds: f32) -> u8 {
    let phase = hash3(id as i32, 0, 1) as f32;
    let period = 3.6 + hash3(id as i32, 0, 2) as f32;
    ((0.5 + 0.5 * (TAU * (phase + seconds / period)).sin()) * 255.).round() as u8
}

/// The last rows of a pack's poses, in which it stands.
#[derive(Clone, Copy, Debug)]
pub enum Idle {
    Breath([u16; 2]),
    Own(Clip),
}

impl Idle {
    /// The pack's own clip, once it is known to be whole and where the shader looks for it.
    pub fn own(clip: Clip, rows: u32) -> Option<Self> {
        let last = u32::from(clip.first) + u32::from(clip.count) == rows;
        let whole = clip.first > 0 && (3..=255).contains(&clip.count) && clip.seconds > 0.;
        (last && whole && clip.round).then_some(Self::Own(clip))
    }

    /// The two poses of a unit that only stands, and how far it is between them. No two neighbours keep time.
    pub fn at(&self, id: u32, seconds: f32) -> ([u16; 2], u8) {
        match self {
            Self::Breath(rows) => (*rows, breath(id, seconds)),
            Self::Own(clip) => clip.at(round(clip, id, seconds)),
        }
    }

    /// The same for one that stands with only a share of its weight: [`super::models::Stand::blend`].
    pub fn under(&self, id: u32, seconds: f32, weight: u8) -> [u8; 4] {
        match self {
            // On a stopped clock it stands in pose zero.
            _ if seconds <= 0. => [weight, 0, 0, 0],
            Self::Breath(_) => [weight, breath(id, seconds), 0, 1],
            Self::Own(clip) => {
                let share = round(clip, id, seconds).rem_euclid(1.);
                [weight, (share * 256.) as u8, 0, clip.count as u8]
            }
        }
    }
}

/// How often a unit has been through its clip.
fn round(clip: &Clip, id: u32, seconds: f32) -> f32 {
    let pace = 0.9 + 0.2 * hash3(id as i32, 0, 2) as f32;
    hash3(id as i32, 0, 1) as f32 + seconds * pace / clip.seconds
}

/// How much of its standing a piece keeps at a share of a blow or a fall, so that it leaves it, and
/// comes back to it, without a jump. An arrow is gone a sixteenth of the way through the shot.
pub fn kept(clip: &str, share: f32) -> u8 {
    let rest = match clip {
        "strike" => 1. - relief::smooth(0., 0.06, share) + relief::smooth(0.9, 1., share),
        "hit" => 1. - relief::smooth(0., 0.1, share) + relief::smooth(0.8, 1., share),
        "fall" => 1. - relief::smooth(0., 0.15, share),
        _ => 0.,
    };
    (255. * rest).round() as u8
}

#[cfg(test)]
mod tests {
    use super::super::march::Gait;
    use super::*;
    use crate::board::{cast, pack};

    #[test]
    fn a_foot_soldiers_head_moves_about_two_map_units_per_breath() {
        let pack = pack::Pack::read(&pack::files("unit-foot")).unwrap();
        let mut b = pack.bend.unwrap();
        let head = b
            .holds
            .iter()
            .zip(&pack.corners)
            .filter(|(h, _)| h.bones[0] == 6 && h.shares[0] == 255)
            .map(|(_, c)| glam::Vec3::from(c.position))
            .max_by(|a, b| a.z.total_cmp(&b.z))
            .unwrap()
            .extend(1.);
        let [low, high] = prepare("unit-foot", &mut b).unwrap().map(|row| {
            let at = (usize::from(row) * b.bones as usize + 6) * 12;
            let axis = |i| glam::Vec4::from_slice(&b.poses[at + i..]).dot(head);
            glam::vec3(axis(0), axis(4), axis(8))
        });
        let travel = low.distance(high);
        assert!((1.8..2.2).contains(&travel), "{travel}");
    }

    #[test]
    fn standing_keeps_the_base_and_legs_of_each_rig() {
        for piece in cast::PIECES {
            let name = format!("unit-{piece}");
            let pack = pack::Pack::read(&pack::files(&name)).unwrap();
            let walks = pack.manifest.get("gait").is_some();
            let mut b = pack.bend.unwrap();
            let size = b.bones as usize * 12;
            let original = b.poses.len();
            let Some(rows) = prepare(&name, &mut b) else {
                // Whatever else has as many bones as a person says how it goes, or is named here, so that no person slips through.
                let named = ["ship", "tank", "panzer", "landship"].contains(&piece);
                let known = b.bones < 20 || b.bones == 32 || walks || named;
                assert!(known, "{piece} has {} bones", b.bones);
                assert_eq!(original, b.poses.len());
                continue;
            };
            assert_eq!(original, rows[0] as usize * size);
            for row in rows {
                let at = row as usize * size;
                let pose = &b.poses[at..at + size];
                let rest = &b.poses[..size];
                assert_ne!(pose, rest);
                for k in 0..b.bones as usize {
                    if matches!(k, 0 | 10..=12 | 16..=18) {
                        let bone = 12 * k..12 * (k + 1);
                        assert_eq!(pose[bone.clone()], rest[bone], "{piece} bone {k}");
                    }
                }
            }
        }
        assert_ne!(breath(1, 1.), breath(2, 1.));
        assert_ne!(breath(1, 1.), breath(1, 2.));
    }

    const BOW: &[[usize; 2]] = &[[9, 19], [9, 20], [9, 21], [9, 22], [9, 23], [15, 24]];

    /// The pieces with a clip of their own, with each hand that holds something and a bone of what it holds.
    const OWN: &[(&str, &[[usize; 2]])] = &[
        ("foot", &[[15, 19], [9, 20]]),
        ("archer", BOW),
        ("rifleman", &[[9, 19], [15, 19]]),
        ("legionary", &[[15, 19], [9, 20]]),
        ("spartan-hoplite", &[[15, 19], [9, 20]]),
        ("phalangite", &[[9, 19], [15, 19], [9, 20]]),
        ("pikeman", &[[9, 19], [15, 19]]),
        ("reislaufer", &[[15, 19]]),
        ("tagmatic-soldier", &[[15, 19], [9, 20]]),
        ("peltast", &[[15, 19], [9, 20]]),
        ("gaesatae", &[[15, 19], [9, 20]]),
        ("eagle-warrior", &[[15, 19], [9, 20]]),
        ("warakaq", &[[15, 19], [15, 21], [9, 20]]),
        ("composite-archer", BOW),
        ("barbarian-archer", BOW),
        ("barbarian-spearman", &[[15, 19], [9, 20]]),
        ("crossbowman", &[[15, 19], [9, 22]]),
        ("arquebusier", &[[15, 19]]),
        ("musketman", &[[9, 19], [15, 19]]),
        ("infantry", &[[9, 19], [15, 20]]),
        ("trench-infantry", &[[15, 19]]),
        ("scout", &[[15, 20], [9, 6]]),
        ("settler", &[[15, 20]]),
        ("gun", &[[17, 21]]),
    ];

    /// The animals with a clip of their own, and the walking machine, with the bones that carry their weight.
    const BEASTS: [(&str, std::ops::RangeInclusive<usize>); 8] = [
        ("elephant", 1..=13),
        ("horseman", 6..=18),
        ("cataphract", 6..=18),
        ("cavalry", 6..=18),
        ("cuirassier", 6..=18),
        ("keshig", 6..=18),
        ("rider", 5..=17),
        ("walker", 4..=15),
    ];

    /// The aircraft with bones of their own: the stone, the airframe, two in each wing, the bay doors, then this many bombs.
    const BOMBERS: [(&str, usize); 2] = [("jet-bomber", 8), ("stealth-bomber", 4)];

    fn own(piece: &str) -> Option<(pack::Pack, Clip, Idle)> {
        let pack = pack::Pack::read(&pack::files(&format!("unit-{piece}"))).unwrap();
        let clip = pack.manifest["clips"].get("idle")?;
        let clip: Clip = serde_json::from_value(clip.clone()).unwrap();
        let b = pack.bend.as_ref().unwrap();
        let rows = b.poses.len() as u32 / (b.bones * 12);
        Some((pack, clip, Idle::own(clip, rows).expect(piece)))
    }

    fn pose(b: &Bend, row: u16, bone: usize) -> &[f32] {
        let at = (usize::from(row) * b.bones as usize + bone) * 12;
        &b.poses[at..at + 12]
    }

    // A hand and its weapon may have different orientations in pose zero.
    // They keep their grip when they move together from there.
    fn movement(b: &Bend, row: u16, bone: usize) -> glam::Mat4 {
        let matrix = |r| {
            let mut m = [0.; 16];
            m[..12].copy_from_slice(pose(b, r, bone));
            m[15] = 1.;
            glam::Mat4::from_cols_array(&m).transpose()
        };
        matrix(row) * matrix(0).inverse()
    }

    /// Where a corner is in a row.
    fn place(pack: &pack::Pack, row: u16, at: usize) -> glam::Vec3 {
        let b = pack.bend.as_ref().unwrap();
        let (hold, p) = (&b.holds[at], glam::Vec3::from(pack.corners[at].position));
        (hold.bones.into_iter().zip(hold.shares))
            .map(|(bone, share)| {
                let m = pose(b, row, bone.into());
                let axis = |i| glam::Vec4::from_slice(&m[i..]).dot(p.extend(1.));
                glam::vec3(axis(0), axis(4), axis(8)) * (f32::from(share) / 255.)
            })
            .sum()
    }

    #[test]
    fn beasts_keep_their_legs_still_and_never_leap() {
        for (piece, still) in BEASTS {
            let (pack, clip, _) = own(piece).expect(piece);
            let b = pack.bend.as_ref().unwrap();
            let rows = clip.first..clip.first + clip.count;
            for row in rows.clone() {
                for bone in still.clone().chain([0]) {
                    assert_eq!(pose(b, row, bone), pose(b, 0, bone), "{piece} row {row}");
                }
            }
            let [mut farthest, mut step] = [0_f32; 2];
            for at in 0..pack.corners.len() {
                let rest = place(&pack, 0, at);
                let path: Vec<_> = rows.clone().map(|row| place(&pack, row, at)).collect();
                for (now, next) in path.iter().zip(path.iter().cycle().skip(1)) {
                    let off = now.distance(rest);
                    // Hooves and feet stand on the stone, whose top is at 2.77. The Knight's horse trails its tail to 4.8.
                    assert!(rest.z > 4.5 || off < 1e-3, "{piece}: {off}");
                    farthest = farthest.max(off);
                    step = step.max(now.distance(*next));
                }
            }
            // An ear or a tail goes a little farther than any part of a person, and the loop closes.
            assert!((1.9..3.6).contains(&farthest), "{piece}: {farthest}");
            assert!(step < 2.6, "{piece}: {step}");
        }
    }

    #[test]
    fn feet_stay_planted_and_hands_keep_their_hold_through_a_clip() {
        let listed: Vec<_> = (OWN.iter().map(|o| o.0))
            .chain(BEASTS.iter().map(|b| b.0))
            .chain(BOMBERS.iter().map(|b| b.0))
            .collect();
        assert!(listed.iter().all(|piece| own(piece).is_some()));
        // Any other has to say itself what carries it.
        for piece in cast::PIECES.iter().filter(|p| !listed.contains(p)) {
            let Some((pack, clip, _)) = own(piece) else {
                continue;
            };
            let b = pack.bend.as_ref().unwrap();
            if *piece == "ship" {
                // Only her crew move: the stone and the hull lie still, and the swell rocks both.
                for row in clip.first..clip.first + clip.count {
                    for bone in [0, 1] {
                        assert_eq!(
                            pose(b, row, bone),
                            pose(b, 0, bone),
                            "row {row} bone {bone}"
                        );
                    }
                }
                continue;
            }
            let gait: Gait = serde_json::from_value(pack.manifest["gait"].clone()).expect(piece);
            // A leg may give above the sole, the last of its bones.
            let still: Vec<usize> = (gait.feet.iter().filter_map(|f| f.bones.last().copied()))
                .chain(gait.wheels.iter().map(|w| w.bone as usize))
                .chain(gait.tracks.iter().map(|t| t.bone as usize))
                .chain([0])
                .collect();
            for row in clip.first..clip.first + clip.count {
                for &bone in &still {
                    let (now, then) = (pose(b, row, bone), pose(b, 0, bone));
                    assert_eq!(now, then, "{piece} row {row} bone {bone}");
                }
            }
        }
        for &(piece, held) in OWN {
            let (pack, clip, _) = own(piece).expect(piece);
            let b = pack.bend.as_ref().unwrap();
            let pose = |row, bone| pose(b, row, bone);
            // The Field Cannon's carriage and wheel come before its gunner.
            let feet = if piece == "gun" { [14, 20] } else { [12, 18] };
            let mut farthest = 0_f32;
            for row in clip.first..clip.first + clip.count {
                for foot in [0, feet[0], feet[1]] {
                    assert_eq!(pose(row, foot), pose(0, foot), "{piece} row {row}");
                }
                for &[hand, thing] in held {
                    assert!(
                        movement(b, row, hand).abs_diff_eq(movement(b, row, thing), 1e-4),
                        "{piece} row {row} hand {hand} bone {thing}"
                    );
                }
                for at in 0..pack.corners.len() {
                    let rest = place(&pack, 0, at);
                    let off = place(&pack, row, at).distance(rest);
                    farthest = farthest.max(off);
                    // The stone's top is at 2.77. The foot's bone never moves, and every sole now hangs on it alone, so
                    // they give next to nothing. The bound leaves room for a sole that hangs partly on the shin: 0.28
                    // is under 0.7 pixels at the closest zoom, 2.4.
                    let sole = feet.contains(&b.holds[at].bones[0].into()) && rest.z < 3.6;
                    assert!(!sole || off < 0.28, "{piece} row {row}: {off}");
                    assert!(b.holds[at].bones[0] != 0 || off < 1e-3);
                }
            }
            // Enough to see at the usual zoom, and never a bounce: most go 1.8 to 2.8 at the chosen strength. The hems of the
            // Scout's cloak and the Settler's load go farthest.
            assert!((1.8..3.4).contains(&farthest), "{piece}: {farthest}");
        }
    }

    #[test]
    fn a_bomber_rides_the_wind_and_lets_its_bombs_go_at_the_hit() {
        for (piece, bombs) in BOMBERS {
            let (pack, clip, _) = own(piece).expect(piece);
            let b = pack.bend.as_ref().unwrap();
            let rows = clip.first..clip.first + clip.count;
            let [mut farthest, mut step] = [0_f32; 2];
            for (at, corner) in pack.corners.iter().enumerate().step_by(3) {
                let path: Vec<_> = rows.clone().map(|row| place(&pack, row, at)).collect();
                for (now, next) in path.iter().zip(path.iter().cycle().skip(1)) {
                    let off = now.distance(corner.position.into());
                    assert!(corner.position[2] > 2.78 || off < 1e-3, "{piece}: {off}");
                    farthest = farthest.max(off);
                    step = step.max(now.distance(*next));
                }
            }
            // The tips of its wings go farthest, and the loop closes.
            assert!((1.2..3.).contains(&farthest), "{piece}: {farthest}");
            assert!(step < 1.1, "{piece}: {step}");
            let strike: Clip =
                serde_json::from_value(pack.manifest["clips"]["strike"].clone()).unwrap();
            let hit = pack.manifest["clips"]["strike"]["hit"].as_f64().unwrap();
            assert!((hit - 0.35).abs() < 1e-9, "{piece}: {hit}");
            let last = strike.count - 1;
            // The first bomb is on its way in the first row after the hit.
            let after = (hit * f64::from(last)).floor() as u16 + 1;
            for row in 0..strike.count {
                let share = f64::from(row) / f64::from(last);
                let loose = (8..8 + bombs)
                    .filter(|&k| pose(b, strike.first + row, k) != pose(b, strike.first + row, 1))
                    .count();
                assert!(share > hit || loose == 0, "{piece} row {row}: {loose}");
                assert!(
                    row != after || loose > 0,
                    "{piece}: nothing falls at the hit"
                );
                assert!(
                    !(0.6..0.9).contains(&share) || loose == bombs,
                    "{piece} row {row}"
                );
            }
            for bone in 0..b.bones as usize {
                for (n, m) in pose(b, strike.first + last, bone).iter().enumerate() {
                    let rest = if n % 5 == 0 { 1. } else { 0. };
                    assert!((m - rest).abs() < 1e-3, "{piece} bone {bone}");
                }
            }
        }
    }

    #[test]
    fn a_clip_meets_every_other_movement_where_it_is() {
        // As models.wgsl reads them.
        let shown = |blend: [u8; 4], end: u16| {
            let [_, at, _, count] = blend.map(u16::from);
            let step = at * count;
            f32::from(end - count + (step >> 8)) + f32::from(step & 255) / 256.
        };
        let beasts = BEASTS.iter().map(|b| b.0);
        let bombers = BOMBERS.iter().map(|b| b.0);
        for piece in (OWN.iter().map(|o| o.0)).chain(beasts).chain(bombers) {
            let (_, clip, idle) = own(piece).unwrap();
            for tick in 1..500 {
                let seconds = tick as f32 / 9.;
                let ([row, next], part) = idle.at(7, seconds);
                let alone = f32::from(row) + f32::from(part) / 255.;
                let under = shown(idle.under(7, seconds, 255), clip.first + clip.count);
                assert!((alone - under).abs() < 0.12, "{piece}: {alone} {under}");
                let after = if row + 1 == clip.first + clip.count {
                    clip.first
                } else {
                    row + 1
                };
                assert_eq!(next, after);
            }
            assert_ne!(idle.at(1, 1.), idle.at(2, 1.));
            assert_eq!(idle.under(7, 0., 200), [200, 0, 0, 0]);
        }
        assert_eq!(Idle::Breath([5, 6]).under(7, 0., 200), [200, 0, 0, 0]);
        assert_eq!(
            [0., 0.06, 0.5, 0.9, 1.].map(|k| kept("strike", k)),
            [255, 0, 0, 0, 255]
        );
        assert_eq!([0., 0.15, 1.].map(|k| kept("fall", k)), [255, 0, 0]);
    }

    #[test]
    fn a_clip_the_shader_would_not_find_is_refused() {
        let good = Clip {
            first: 10,
            count: 24,
            stride: 0.,
            round: true,
            seconds: 7.,
        };
        assert!(Idle::own(good, 34).is_some());
        assert!(Idle::own(good, 35).is_none());
        for bad in [
            Clip { count: 2, ..good },
            Clip { first: 0, ..good },
            Clip {
                round: false,
                ..good
            },
            Clip {
                seconds: 0.,
                ..good
            },
        ] {
            assert!(Idle::own(bad, u32::from(bad.first + bad.count)).is_none());
        }
    }

    /// The Field Cannon's gunner stands upright with his rammer grounded, bends for the shot, and is back at rest when the
    /// clip ends (`rests/gunner.py`).
    #[test]
    fn a_gunner_bends_to_his_gun_only_for_the_shot() {
        const STAFF: usize = 21;
        let (pack, idle, _) = own("gun").unwrap();
        let b = pack.bend.as_ref().unwrap();
        let strike: Clip =
            serde_json::from_value(pack.manifest["clips"]["strike"].clone()).unwrap();
        let fall: Clip = serde_json::from_value(pack.manifest["clips"]["fall"].clone()).unwrap();
        for bone in 0..b.bones as usize {
            for row in [strike.first, strike.first + strike.count - 1, fall.first] {
                assert_eq!(
                    pose(b, row, bone),
                    pose(b, 0, bone),
                    "bone {bone} row {row}"
                );
            }
        }
        // Sizes are shares of the figure: the stone's top, and how high something reaches or sinks.
        let stone = pack.manifest["base"]["high"].as_f64().unwrap() as f32;
        let ends = |row: u16, bones: &[usize]| {
            (0..pack.corners.len())
                .filter(|&at| {
                    let hold = &b.holds[at];
                    bones.contains(&hold.bones[0].into()) && hold.shares[0] > 240
                })
                .map(|at| place(&pack, row, at).z)
                .fold([f32::MAX, f32::MIN], |[a, z], v| [a.min(v), z.max(v)])
        };
        let near = stone * 0.05;
        for row in (idle.first..idle.first + idle.count).chain([0]) {
            for bones in [[14], [20], [STAFF]] {
                let [low, _] = ends(row, &bones);
                assert!((low - stone).abs() < near, "{bones:?} row {row}: {low}");
            }
        }
        // More than half of each boot, seen from above, stays inside the stone's edge when the piece is drawn 1.2 times as
        // large, in the rows and halfway between them.
        let edge = pack.manifest["base"]["radius"].as_f64().unwrap() as f32 / 1.2;
        let level = &pack.models["gun"].levels[0].indices;
        let boot = |bone: u8| -> Vec<[usize; 3]> {
            let (tris, _) = pack.indices[level.start as usize..level.end as usize].as_chunks::<3>();
            tris.iter()
                .map(|t| t.map(usize::from))
                .filter(|t: &[usize; 3]| t.iter().all(|&at| b.holds[at].bones[0] == bone))
                .collect()
        };
        let march: Clip = serde_json::from_value(pack.manifest["clips"]["march"].clone()).unwrap();
        let round = |c: &Clip| {
            let (first, count) = (c.first, c.count);
            (0..count).map(move |i| [first + i, first + (i + 1) % count])
        };
        let once = (strike.first..strike.first + strike.count - 1).map(|row| [row, row + 1]);
        for bone in [14, 20] {
            let boot = boot(bone);
            assert!(!boot.is_empty());
            for [a, z] in [[0, 0]]
                .into_iter()
                .chain(round(&idle))
                .chain(once.clone())
                .chain(round(&march))
            {
                for row in [a, z] {
                    let [mut on, mut all] = [0_f32; 2];
                    for t in &boot {
                        let [p, q, r] =
                            t.map(|at| place(&pack, a, at).midpoint(place(&pack, row, at)));
                        let area = (q - p).cross(r - p).z.abs();
                        all += area;
                        if ((p + q + r) / 3.).truncate().length() < edge {
                            on += area;
                        }
                    }
                    assert!(
                        on > 0.5 * all,
                        "boot {bone} rows {a} and {row}: {}",
                        on / all
                    );
                }
            }
        }
        let hit = strike.first + (f32::from(strike.count - 1) * 0.35) as u16;
        let hat = |row| ends(row, &[8])[1] - stone;
        // The board takes from this bound what is on screen.
        assert!(pack.models["gun"].high > ends(0, &[8])[1] - 0.001);
        assert!(hat(0) > 1.05 * hat(hit), "{} {}", hat(0), hat(hit));
    }
}
