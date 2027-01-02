//! How a piece gives under a blow or its own gun, and leans into a turn. The page says which way and how far (`unitPoses.ts`).
//! models.wgsl does the rest for every pack alike (`leant`): no clip, no pose and no draw call.
use super::models::Stand;
use glam::{Vec3, vec3};
use legatum_core::types::UnitKind;

/// How it leans, in the last two bits of the third byte of its tint. From 128 up it tips whole, as a boat does. The bits between
/// say how burnt a machine is ([`char`]). A rider leans as a man on foot does, and differs only in how his depth flattens as he
/// fades (`sunk_back` in `models.wgsl`).
pub const RIDES: u8 = 0;
/// Rider fade that caps depth quickly so the fallen horse does not darken the ground beside it (left falls, Cataphract, Keshig, Cuirassier).
/// No rider burns, so the bits between 2 and 7 are free for rider fade modes.
pub const RIDES_LEFT: u8 = 4;
/// Tighter depth cap for the Knight, whose taller caparisoned horse needs a lower cap on non-NE facings.
pub const RIDES_LOW: u8 = 8;
pub const STANDS: u8 = 1;
pub const ROLLS: u8 = 2;
pub const FLIES: u8 = 3;
/// A boat, or siege gear as it fades: it tips whole, and its shade and its shadow go before it does, as those of the fallen do. An aircraft keeps 128.
pub const WHOLE: u8 = 129;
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

/// Whatever explodes when it is lost: `MACHINES` in `unitPoses.ts`.
pub fn explodes(kind: UnitKind) -> bool {
    drives(kind) || matches!(kind, UnitKind::CombatDrone | UnitKind::HunterKiller)
}

/// A machine blackens in the first 0.28 s of its fall of 0.7 s, and stays so (`ridden` in models.wgsl).
pub fn char(stand: &mut Stand, fallen: f32) {
    let burnt = super::relief::smooth(0.05, 0.4, fallen);
    stand.tint[2] = (stand.tint[2] & 3) | ((burnt * 31.).round() as u8) << 2;
}

/// A boat rolls under a blow as it rides, a third as far as a man bends.
pub fn heel(stand: &mut Stand, lean: [f32; 2]) {
    stand.tint[2] = WHOLE;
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
        assert_eq!(s.tint[2], WHOLE);
    }

    #[test]
    fn whoever_was_given_no_way_to_lean_is_no_rider() {
        // Neither the shader nor the sun's picture asks from 128 up.
        assert!(Stand::new([0.; 3], 0., true).tint[2] > 127);
        for way in [RIDES, RIDES_LEFT, RIDES_LOW] {
            assert_eq!(way & 3, RIDES);
            assert!(way < 128);
        }
    }

    #[test]
    fn a_machine_blackens_early_and_leans_as_before() {
        for way in [RIDES, STANDS, ROLLS, FLIES] {
            let mut s = Stand::new([0.; 3], 0., true);
            let burnt = [0., 0.2, 0.4, 1.].map(|fallen| {
                give(&mut s, [0.1, 0.], way);
                char(&mut s, fallen);
                assert_eq!(s.tint[2] & 3, way);
                s.tint[2] >> 2
            });
            assert!(burnt[0] == 0 && (1..31).contains(&burnt[1]), "{burnt:?}");
            // Below 128, or it would tip like a boat.
            assert_eq!(burnt[2..], [31, 31]);
        }
    }
}
