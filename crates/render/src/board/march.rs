//! The stone travels with the piece. A foot bearing weight stays on that stone.
use super::{models::Clip, pack::Bend, relief};
use std::f32::consts::TAU;

/// Foot soldiers take one step per hex. A horse needs the full cycle to
/// bring its hind legs through. Both blend over the outer quarter-step.
pub fn step(share: f32, steps: f32, bones: u32) -> (f32, u8) {
    let steps = if bones == 32 { 2. * steps } else { steps };
    let edge = steps * share.min(1. - share);
    let rest = 1. - relief::smooth(0., 0.25, edge);
    (0.0625 + 0.5 * steps * share, (255. * rest).round() as u8)
}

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
    let (rest, walk) = bend.poses.split_at_mut(usize::from(clip.first) * width);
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
            for (m, &base) in pose[at..at + 36].iter_mut().zip(&rest[at..]) {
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

    // A point on the sole, measured in the same coordinates and with the
    // same two pose rows and standing weight as the vertex shader.
    fn hoof_travel(pack: &pack::Pack, clip: &Clip, foot: usize) -> f32 {
        let b = pack.bend.as_ref().unwrap();
        let (hold, corner) = b
            .holds
            .iter()
            .zip(&pack.corners)
            .filter(|(h, _)| h.bones[0] as usize == foot && h.shares[0] > 200)
            .min_by(|(_, a), (_, b)| a.position[2].total_cmp(&b.position[2]))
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
                let (phase, rest) = step(tick as f32 / 60., 1., b.bones);
                let ([a, z], part) = clip.at(phase);
                let moving = at(a).lerp(at(z), f32::from(part) / 255.);
                moving.distance(at(0)) * (1. - f32::from(rest) / 255.)
            })
            .fold(0., f32::max)
    }

    #[test]
    fn a_supporting_foot_stays_on_the_stone_and_wheels_keep_their_shape() {
        for piece in cast::PIECES {
            let name = format!("unit-{piece}");
            let mut pack = pack::Pack::read(&pack::files(&name)).unwrap();
            let Some(march) = pack.manifest["clips"].get("march") else {
                continue;
            };
            let clip: Clip = serde_json::from_value(march.clone()).unwrap();
            let b = pack.bend.as_mut().unwrap();
            let width = b.bones as usize * 12;
            let old = b.poses.clone();
            prepare(&name, b, &clip);
            let feet: &[usize] = match piece {
                "gun" => &[14, 20],
                "rider" => &[7, 10, 13, 16],
                "walker" => &[6, 9, 12, 15],
                _ if b.bones == 32 => &[8, 11, 14, 17],
                _ if b.bones >= 20 => &[12, 18],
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
                    if b.poses[k..k + 12] == b.poses[at + k..at + k + 12] {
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
                    .filter(|&&k| hoof_travel(&pack, &clip, k) > 1.)
                    .count();
                assert!(moving >= 2, "{name} moved only {moving} hooves in one hex");
            }
        }
    }
}
