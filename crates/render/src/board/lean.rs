//! How a piece gives under a blow or its own gun, and leans into a turn. The page says which way and how far (`unitPoses.ts`).
//! models.wgsl does the rest for every pack alike (`leant`): no clip, no pose and no draw call.
use super::models::Stand;
use glam::{Vec3, vec3};
use legatum_core::types::UnitKind;

/// How it leans, in the third byte of its tint. Any more than these tips whole, with its stone, as a boat does.
pub const STANDS: u8 = 1;
pub const ROLLS: u8 = 2;
pub const FLIES: u8 = 3;
/// How high the rod holds an aircraft: `flight::plane`.
pub const ROD: f32 = 20.;

/// Vehicles, and guns on their carriages. `MACHINES` in `unitPoses.ts`, without the one that walks and those that fly.
pub fn drives(kind: UnitKind) -> bool {
    use UnitKind::*;
    matches!(
        kind,
        FieldCannon
            | Howitzer
            | Artillery
            | RocketArtillery
            | EarlyTank
            | Tank
            | MainBattleTank
            | MechanisedInfantry
            | AutonomousArmour
    )
}

fn packed(tip: f32) -> i16 {
    (tip.clamp(-1., 1.) * f32::from(i16::MAX)).round() as i16
}

/// `lean` is how far it goes east and south for each unit of its height. The ground then rises the other way.
pub fn give(stand: &mut Stand, lean: [f32; 2], way: u8) {
    stand.tip = lean.map(|v| packed(-v));
    stand.tint[2] = way;
}

/// A boat rolls under a blow as it rides, a third as far as a man bends.
pub fn heel(stand: &mut Stand, lean: [f32; 2]) {
    stand.tint[2] = 128;
    for (tip, v) in stand.tip.iter_mut().zip(lean) {
        *tip = tip.saturating_add(packed(-v / 3.));
    }
}

/// How far a place on an aircraft goes, counted from the end of its rod.
pub fn flown(v: Vec3, stand: &Stand) -> Vec3 {
    let [a, b] = stand.tip.map(|t| f32::from(t) / f32::from(i16::MAX));
    vec3(-a * v.z, -b * v.z, a * v.x + b * v.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_leans_east_rises_in_the_west() {
        let mut s = Stand::new([0.; 3], 0., true);
        give(&mut s, [0.2, 0.], FLIES);
        let top = flown(vec3(0., 0., 5.), &s);
        assert!((top.x - 1.).abs() < 1e-3 && top.z == 0.);
        assert!(flown(vec3(-10., 0., 0.), &s).z > 1.9);
        heel(&mut s, [0.; 2]);
        assert_eq!(s.tint[2], 128);
    }
}
