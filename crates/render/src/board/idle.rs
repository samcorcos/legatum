//! Two small departures from pose zero, made once when a unit pack arrives. The ordinary
//! skinning pass interpolates them for both the model and its shadow.
use super::pack::Bend;
use crate::noise::hash3;
use std::f32::consts::TAU;

/// The upper body tips about the waist. Keep the pelvis, legs and stone exactly as authored.
/// Mounted packs have the rider after the horse. Guns (including the crew), vehicles,
/// aircraft and the rigid chariot and elephant have no such rig.
pub fn prepare(name: &str, bend: &mut Bend) -> Option<[u16; 2]> {
    if !name.starts_with("unit-") || name == "unit-gun" {
        return None;
    }
    let (waist, mounted) = match bend.bones {
        20..=25 => (22., false),
        32 => (28., true),
        _ => return None,
    };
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
            let moving = if name == "unit-rider" {
                matches!(bone, 18..=21 | 23..=24 | 26 | 31)
            } else if mounted {
                matches!(bone, 19..=22 | 25..=27 | 30)
            } else {
                matches!(bone, 2..=9 | 13..=15 | 19..)
            };
            if !moving {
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
pub fn breath(id: u32, seconds: f32) -> u8 {
    let phase = hash3(id as i32, 0, 1) as f32;
    let period = 3.6 + hash3(id as i32, 0, 2) as f32;
    ((0.5 + 0.5 * (TAU * (phase + seconds / period)).sin()) * 255.).round() as u8
}

#[cfg(test)]
mod tests {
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
            let mut b = pack::Pack::read(&pack::files(&name)).unwrap().bend.unwrap();
            let size = b.bones as usize * 12;
            let original = b.poses.len();
            let Some(rows) = prepare(&name, &mut b) else {
                assert!(b.bones < 20 || piece == "gun");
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
                    let planted = match piece {
                        "rider" => k <= 17 || matches!(k, 22 | 25 | 27..=30),
                        _ if b.bones == 32 => k <= 18 || matches!(k, 23 | 24 | 28 | 29),
                        _ => matches!(k, 0 | 10..=12 | 16..=18),
                    };
                    if planted {
                        let bone = 12 * k..12 * (k + 1);
                        assert_eq!(pose[bone.clone()], rest[bone], "{piece} bone {k}");
                    }
                }
            }
        }
        assert_ne!(breath(1, 1.), breath(2, 1.));
        assert_ne!(breath(1, 1.), breath(1, 2.));
    }
}
