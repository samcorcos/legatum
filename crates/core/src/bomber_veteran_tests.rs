//! Bomber and Jet Fighter strikes against melee-line units of the aircraft's own era, at full health in the open
//! (maintainer, 2026-12-20). Combat has no roll, so these are the exact numbers a player sees.

use crate::combat::{base_damage, unit_defense_strength_for, unit_ranged_strength_for};
use crate::data::{self, UNIT_HP};
use crate::types::{Faction, Terrain, UnitKind};

const PAIRS: [(UnitKind, UnitKind); 3] = [
    (UnitKind::Bomber, UnitKind::Infantry),
    (UnitKind::JetBomber, UnitKind::MechanisedInfantry),
    (UnitKind::StealthBomber, UnitKind::HunterKiller),
];

fn strike(bomber: UnitKind, level: u8, target: UnitKind, target_level: u8) -> i32 {
    let own = unit_ranged_strength_for(Faction::India, bomber, UNIT_HP, level).total;
    let other = unit_defense_strength_for(
        Faction::India,
        target,
        UNIT_HP,
        Terrain::Plains,
        0,
        target_level,
    )
    .total;
    base_damage(own, other)
}

#[test]
fn bomber_and_its_target_share_an_era() {
    for (bomber, target) in PAIRS {
        assert_eq!(data::unit_era_tier(bomber), data::unit_era_tier(target));
    }
}

#[test]
fn a_level_three_bomber_does_not_destroy_level_one_infantry_and_a_level_four_does() {
    for (bomber, target) in PAIRS {
        assert!(strike(bomber, 3, target, 1) < UNIT_HP, "{bomber:?} level 3");
        assert!(
            strike(bomber, 4, target, 1) >= UNIT_HP,
            "{bomber:?} level 4"
        );
    }
}

#[test]
fn one_new_bomber_never_destroys_new_infantry_and_two_bombers_take_most_of_it() {
    for (bomber, target) in PAIRS {
        let one = strike(bomber, 0, target, 0);
        assert!(one < UNIT_HP, "{bomber:?}");
        assert!(2 * one >= 85, "{bomber:?}: two strikes deal {}", 2 * one);
    }
    // Two new Bombers still destroy new Infantry of the Electronic Age in one turn.
    assert_eq!(strike(UnitKind::Bomber, 0, UnitKind::Infantry, 0), 50);
}

#[test]
fn the_exact_strikes() {
    // (new on new, new on level 1, level 3 on level 1, level 4 on level 1)
    let row = |b, t| {
        [
            strike(b, 0, t, 0),
            strike(b, 0, t, 1),
            strike(b, 3, t, 1),
            strike(b, 4, t, 1),
        ]
    };
    assert_eq!(row(UnitKind::Bomber, UnitKind::Infantry), [50, 40, 92, 127]);
    assert_eq!(
        row(UnitKind::JetBomber, UnitKind::MechanisedInfantry),
        [45, 34, 88, 122]
    );
    assert_eq!(
        row(UnitKind::StealthBomber, UnitKind::HunterKiller),
        [43, 31, 96, 143]
    );
}

#[test]
fn a_strike_on_city_health_is_as_strong_as_before() {
    let total = |kind| data::unit_stats(kind).ranged + data::siege_city_bonus(kind);
    assert_eq!(total(UnitKind::Bomber), 101);
    assert_eq!(total(UnitKind::JetBomber), 121);
    assert_eq!(total(UnitKind::StealthBomber), 129);
}

#[test]
fn a_fighter_guards_as_far_as_it_strikes() {
    for (kind, radius) in [
        (UnitKind::Biplane, 3),
        (UnitKind::Fighter, 5),
        (UnitKind::JetFighter, 6),
        (UnitKind::StealthFighter, 7),
    ] {
        assert_eq!(data::fighter_guard_radius(kind), radius);
        assert_eq!(
            data::fighter_guard_radius(kind),
            data::unit_stats(kind).range
        );
    }
}

#[test]
fn a_jet_fighter_strikes_ground_units_softer_than_a_jet_bomber_and_duels_as_before() {
    let row =
        |f, t| [(0, 0), (0, 1), (3, 1), (4, 1)].map(|(level, target)| strike(f, level, t, target));
    let (jet, target) = (UnitKind::JetFighter, UnitKind::MechanisedInfantry);
    assert_eq!(row(jet, target), [34, 26, 62, 85]);
    for level in 0..=5 {
        assert!(strike(jet, level, target, 1) < strike(UnitKind::JetBomber, level, target, 1));
    }
    // An interception is a duel at full strength, so only the strike is weaker.
    let stats = data::unit_stats(jet);
    assert_eq!((stats.strength, stats.ranged), (84, 75));
    // Upgrading a Fighter still makes its strikes stronger.
    assert!(stats.ranged > data::unit_stats(UnitKind::Fighter).ranged);
}
