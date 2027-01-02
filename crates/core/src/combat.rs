//! Combat math shared by resolution and forecasts, on primitive inputs so a PlayerView can use
//! it too. Civ 6-style: damage = 30 * e^(strength difference / 25), as an integer table.

use crate::data::{self, CITY_BASE_STRENGTH, CITY_HP, CITY_STRENGTH_PER_POP, UNIT_HP};
use crate::experiments::FactionRuleSet;
use crate::types::*;

/// round(30 * e^(d / 25)) for d in -50..=50.
const DAMAGE_TABLE: [i32; 101] = [
    4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10, 11, 11, 11, 12, 12,
    13, 13, 14, 15, 15, 16, 16, 17, 18, 19, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32,
    34, 35, 37, 38, 40, 41, 43, 45, 47, 48, 50, 53, 55, 57, 59, 62, 64, 67, 69, 72, 75, 78, 82, 85,
    88, 92, 96, 100, 104, 108, 112, 117, 122, 127, 132, 137, 143, 149, 155, 161, 168, 174, 181,
    189, 197, 205, 213, 222,
];

/// Combat is deterministic (rules 103): every hit deals exactly its base damage. The roll range is
/// kept as a single value, 100%, for the code that still names a roll (battle events and other crates).
/// Through rules 102 each side rolled 80-120%, a Civ 6 carry-over from the first engine commit.
pub const ROLL_MIN: i32 = 100;
pub const ROLL_MAX: i32 = 100;

/// The class bonus (user, 2026-10-10: "melee beats horse, ranged beats melee, horse beats ranged"):
/// a side in a fight against the class it beats gains this percent of its unit's base strength,
/// whether it attacks or defends, in melee or a meeting. The melee line (the spear line) beats
/// mounted; mounted beats ranged, but only in melee: a charge reaches them, while a mounted unit
/// that is the target of a shot gets no bonus (designer, 2026-11-10). Ranged has no bonus: its range, which lets it strike unanswered, is its edge over
/// the melee line. A percentage (user, 2026-10-31, replacing the flat +18), so the counter bites
/// the same in every era, as every era bonus must; rounded down like a promotion's.
pub const CLASS_BONUS_PERCENT: i32 = 40;
/// The breakdown line of the melee line's bonus against mounted (states `CLASS_BONUS_PERCENT`).
pub const MELEE_VS_MOUNTED_LABEL: &str = "Melee line against mounted (+40%)";
/// The breakdown line of the mounted bonus against ranged (states `CLASS_BONUS_PERCENT`).
pub const MOUNTED_VS_RANGED_LABEL: &str = "Mounted against ranged (+40%)";

/// The class bonus of a unit with base strength `base`: `CLASS_BONUS_PERCENT` of it, rounded down.
pub fn class_bonus_strength(base: i32) -> i32 {
    base * CLASS_BONUS_PERCENT / 100
}

/// The melee-against-mounted leg of the unit triangle ends at the Electronic Age, the era first
/// called Modern (user, 2026-10-20; revised 2027-01-01, #5321): from this era tier (the
/// Infantry's, the Tank's and the Artillery's), the melee line no longer gains +40% against
/// mounted or armour (both units must be from before it). Mounted against ranged (+40% in melee,
/// none under fire) remains active across all eras so armour continues to overrun unscreened guns.
/// The Machine Age (era tier 5, 2026-11-14) sits before the cutoff, so Trench Infantry still gets
/// +40% against Early Tanks; the Modern era (2026-11-14) is after it.
pub const TRIANGLE_END_ERA_TIER: u8 = 6;

/// Whether the pre-Electronic Age triangle cutoff still applies between these two units: both from
/// before the Electronic Age. Governs melee-against-mounted (and Chariot Archer volley); mounted
/// against ranged applies in every era (`class_bonus_applies`).
pub fn triangle_applies(own: UnitKind, other: UnitKind) -> bool {
    data::unit_era_tier(own) < TRIANGLE_END_ERA_TIER
        && data::unit_era_tier(other) < TRIANGLE_END_ERA_TIER
}

fn class_bonus_applies(
    own: UnitKind,
    other: UnitKind,
    own_class: Option<UnitClass>,
    other_class: Option<UnitClass>,
) -> bool {
    match (own_class, other_class) {
        (Some(UnitClass::Mounted), Some(UnitClass::Ranged)) => true,
        _ => triangle_applies(own, other),
    }
}

/// A horse can escape a melee attack begun from beyond adjacency by moving away. Armour (the
/// EarlyTank, the Tank, the Autonomous Armour) cannot. This identifies that case; it does not
/// prohibit the attack order or a hit on a horse that stays.
pub fn outrider_blocks(attacker: UnitKind, defender: UnitKind, start_distance: i32) -> bool {
    data::unit_class(attacker) == Some(UnitClass::Melee)
        && data::is_horse_mounted(defender)
        && start_distance > 1
}

/// Strength `own` gains against `other`, and the breakdown line that says why, from `own`'s
/// base strength without faction edges (`data::unit_stats`; the AI's estimates). A fight uses
/// `class_bonus_for`. Melee-against-mounted ends at the Electronic Age (`triangle_applies`);
/// mounted-against-ranged applies in every era (`class_bonus_applies`).
pub fn class_bonus(own: UnitKind, other: UnitKind) -> (&'static str, i32) {
    let own_class = data::unit_class(own);
    let other_class = data::unit_class(other);
    bonus_of(
        data::unit_stats(own).strength,
        class_bonus_applies(own, other, own_class, other_class),
        own_class,
        other_class,
    )
}

/// `class_bonus_for` with every faction rule on.
pub fn class_bonus_for(faction: Faction, own: UnitKind, other: UnitKind) -> (&'static str, i32) {
    class_bonus_for_rules(FactionRuleSet::EMPTY, faction, own, other)
}

/// `class_bonus` for a unit of `faction`, from its faction's base strength.
pub fn class_bonus_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    own: UnitKind,
    other: UnitKind,
) -> (&'static str, i32) {
    let own_class = data::unit_class(own);
    let other_class = data::unit_class(other);
    bonus_of(
        data::unit_stats_for_rules(off, faction, own).strength,
        class_bonus_applies(own, other, own_class, other_class),
        own_class,
        other_class,
    )
}

/// The breakdown line of the class bonus between two classes, or None when `own` does not beat
/// `other` (`class_bonus` on kinds, `fight_class_bonus` in a fight).
pub fn class_bonus_between(
    own: Option<UnitClass>,
    other: Option<UnitClass>,
) -> Option<&'static str> {
    match (own, other) {
        (Some(UnitClass::Melee), Some(UnitClass::Mounted)) => Some(MELEE_VS_MOUNTED_LABEL),
        (Some(UnitClass::Mounted), Some(UnitClass::Ranged)) => Some(MOUNTED_VS_RANGED_LABEL),
        _ => None,
    }
}

fn bonus_of(
    base: i32,
    applies: bool,
    own: Option<UnitClass>,
    other: Option<UnitClass>,
) -> (&'static str, i32) {
    match class_bonus_between(own, other) {
        Some(label) if applies => (label, class_bonus_strength(base)),
        _ => ("", 0),
    }
}

/// The class a unit fights as in one fight. A shot is a ranged attack: a mounted unit firing its
/// bow (the Mongol Keshig) fights that shot as a ranged unit, so a spear line gets no bonus
/// against arrows and a mounted target gets no bonus against them, as against an Archer's. Charging, and
/// defending, it is mounted. Every other unit fights as its own class.
pub fn fight_class(kind: UnitKind, shooting: bool) -> Option<UnitClass> {
    match data::unit_class(kind) {
        Some(UnitClass::Mounted) if shooting => Some(UnitClass::Ranged),
        class => class,
    }
}

/// The class bonus `own` gets against `other` in a fight where the attacker `shot` (a ranged
/// attack) or not: `attacker_side` says which of the two is the attacker. From `own`'s base
/// strength without faction edges (the AI's estimates); a fight uses `fight_class_bonus_for`.
/// Melee against mounted ends at `TRIANGLE_END_ERA_TIER`; mounted against ranged applies in every
/// era while charging (0 under ranged fire).
pub fn fight_class_bonus(
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) -> (&'static str, i32) {
    fight_bonus_of(
        data::unit_stats(own).strength,
        own,
        other,
        attacker_side,
        shot,
    )
}

/// `fight_class_bonus_for` with every faction rule on.
pub fn fight_class_bonus_for(
    faction: Faction,
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) -> (&'static str, i32) {
    fight_class_bonus_for_rules(
        FactionRuleSet::EMPTY,
        faction,
        own,
        other,
        attacker_side,
        shot,
    )
}

/// `fight_class_bonus` for a unit of `faction`, from its faction's base strength.
pub fn fight_class_bonus_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) -> (&'static str, i32) {
    fight_bonus_of(
        data::unit_stats_for_rules(off, faction, own).strength,
        own,
        other,
        attacker_side,
        shot,
    )
}

fn fight_bonus_of(
    base: i32,
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) -> (&'static str, i32) {
    let (own_shoots, other_shoots) = if attacker_side {
        (shot, false)
    } else {
        (false, shot)
    };
    let own_class = fight_class(own, own_shoots);
    let other_class = fight_class(other, other_shoots);
    // A mounted unit that is the target of a shot gets no bonus: its bonus is for charging
    // (designer, 2026-11-10).
    let under_fire = shot && own_class == Some(UnitClass::Mounted);
    bonus_of(
        base,
        class_bonus_applies(own, other, own_class, other_class) && !under_fire,
        own_class,
        other_class,
    )
}

/// Riders are poor at storming a city (2026-10-31, with the stronger mounted line): a pre-Modern
/// mounted unit charging a city loses this percent of its base strength, which takes it a little
/// below its era's melee line (Horseman 26 - 8 = 18 against the Spearman's 20). So it can still
/// finish a broken city, but taking cities stays the melee line's job, and the mounted premium
/// buys open-field strength and moves, not sieges. Chosen in the combat lab (2026-10-31): at 0%
/// an all-mounted army captured 65-73% of cities against the melee line's 45-59% at equal
/// Production; at 33% it is level in the open and below the melee line against Walls. Shots (the
/// Keshig's bow) and the Tank onward are unaffected.
pub const MOUNTED_CITY_PENALTY_PERCENT: i32 = 33;
/// The breakdown line of the mounted penalty against a city (states the percentage).
pub const MOUNTED_CITY_LABEL: &str = "Mounted against a city (−33%)";

/// `mounted_city_penalty` with every faction rule on.
pub fn mounted_city_penalty(faction: Faction, kind: UnitKind, shot: bool) -> i32 {
    mounted_city_penalty_rules(FactionRuleSet::EMPTY, faction, kind, shot)
}

/// The strength a unit of `faction` and `kind` loses charging a city (`MOUNTED_CITY_PENALTY_PERCENT`
/// of its base strength, rounded down), 0 for a shot or anything but a horse (armour, from the
/// EarlyTank on, pays nothing, and neither does the Indian War Elephant).
pub fn mounted_city_penalty_rules(
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    shot: bool,
) -> i32 {
    if shot || !data::is_horse_mounted(kind) || data::is_war_elephant_rules(off, faction, kind) {
        return 0;
    }
    data::unit_stats_for_rules(off, faction, kind).strength * MOUNTED_CITY_PENALTY_PERCENT / 100
}

/// Add the mounted penalty against a city to an attacker's breakdown (nothing when it has none).
pub fn add_mounted_city_penalty_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    shot: bool,
) {
    let penalty = mounted_city_penalty_rules(off, faction, kind, shot);
    if penalty != 0 {
        b.add(MOUNTED_CITY_LABEL, -penalty);
    }
}

/// Armour (Early Tank through Autonomous Armour) attacking in melee into close terrain — a city
/// (whether hitting city HP or a garrison inside a fallen city), Hills, or Forest — loses this
/// percent of its base strength, rounded down (maintainer, 2027-01-01, #5321). Applied once even
/// when a city sits on Hills or Forest; never applied when defending, in meeting engagements, or
/// to ranged attacks.
pub const ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT: i32 = 25;
/// The breakdown line of the armour close-terrain attack penalty (states the percentage).
pub const ARMOUR_CLOSE_TERRAIN_LABEL: &str = "Armour attacking a city, Hills or Forest (−25%)";

/// Whether a target tile counts as close terrain for attacking armour: a city, Hills, or Forest.
pub fn is_armour_close_terrain(terrain: Terrain, in_city: bool) -> bool {
    in_city || matches!(terrain, Terrain::Hills | Terrain::Forest)
}

/// `armour_close_terrain_penalty_rules` with every faction rule on.
pub fn armour_close_terrain_penalty(
    faction: Faction,
    kind: UnitKind,
    shot: bool,
    terrain: Terrain,
    in_city: bool,
) -> i32 {
    armour_close_terrain_penalty_rules(FactionRuleSet::EMPTY, faction, kind, shot, terrain, in_city)
}

/// Strength lost by an armour unit (`data::is_armour`) attacking in melee into a city, Hills, or
/// Forest (`ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT` of its base strength, rounded down). Zero for
/// shots, non-armour, or open ground outside a city.
pub fn armour_close_terrain_penalty_rules(
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    shot: bool,
    terrain: Terrain,
    in_city: bool,
) -> i32 {
    if shot || !data::is_armour(kind) || !is_armour_close_terrain(terrain, in_city) {
        return 0;
    }
    data::unit_stats_for_rules(off, faction, kind).strength * ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT
        / 100
}

/// Add the armour close-terrain attack penalty to an attacker's breakdown when `target_ground` is
/// `Some((terrain, in_city))` and qualifies (`None` for ranged shots and meeting engagements).
pub fn add_armour_close_terrain_penalty_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    shot: bool,
    target_ground: Option<(Terrain, bool)>,
) {
    let Some((terrain, in_city)) = target_ground else {
        return;
    };
    let penalty = armour_close_terrain_penalty_rules(off, faction, kind, shot, terrain, in_city);
    if penalty != 0 {
        b.add(ARMOUR_CLOSE_TERRAIN_LABEL, -penalty);
    }
}

/// Melee attacks launched across a river edge lose this percent of base strength, rounded down.
/// Ranged attacks shoot across rivers without penalty.
pub const RIVER_CROSSING_PENALTY_PERCENT: i32 = crate::rivers::RIVER_MELEE_PENALTY_PERCENT;
/// The breakdown line of the river-crossing melee penalty (states the percentage).
pub const RIVER_CROSSING_LABEL: &str = "Attacking across a river (−20%)";

/// Strength lost by a melee attack across a river edge (`RIVER_CROSSING_PENALTY_PERCENT` of base
/// strength, rounded down); 0 for ranged shots.
pub fn river_crossing_penalty_rules(
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    shot: bool,
) -> i32 {
    if shot {
        return 0;
    }
    data::unit_stats_for_rules(off, faction, kind).strength * RIVER_CROSSING_PENALTY_PERCENT / 100
}

/// Add the river-crossing penalty to an attacker's breakdown when attacking across a river in melee.
pub fn add_river_crossing_penalty_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    shot: bool,
    across_river: bool,
) {
    if across_river {
        let penalty = river_crossing_penalty_rules(off, faction, kind, shot);
        if penalty != 0 {
            b.add(RIVER_CROSSING_LABEL, -penalty);
        }
    }
}

/// Add `own`'s class bonus against `other` in a fight to a strength breakdown (nothing when it
/// has none): `own` is of `faction`, the attacker's side when `attacker_side`, a ranged attack
/// when `shot`.
pub fn add_fight_class_bonus_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) {
    let (label, bonus) = fight_class_bonus_for_rules(off, faction, own, other, attacker_side, shot);
    if bonus != 0 {
        b.add(label, bonus);
    }
    let (label, extra) =
        fight_reislaufer_bonus_for_rules(off, faction, own, other, attacker_side, shot);
    if extra != 0 {
        b.add(label, extra);
    }
    let (label, volley) =
        fight_chariot_volley_for_rules(off, faction, own, other, attacker_side, shot);
    if volley != 0 {
        b.add(label, volley);
    }
}

/// The breakdown lines of the Gaesatae's charge and missing shield wall.
pub const GAESATAE_ATTACK_LABEL: &str = "Gaesatae: furious charge";
pub const GAESATAE_DEFENSE_LABEL: &str = "Gaesatae: no shield wall";
/// The breakdown line of the Reisläufer's extra bonus against mounted (states the percentage).
pub const REISLAUFER_LABEL: &str = "Reisläufer pikes against mounted (+50%)";

/// Strength a Celtic Gaesatae gains attacking (0 for any other unit).
pub fn gaesatae_attack(off: FactionRuleSet, made_by: Faction, kind: UnitKind) -> i32 {
    if data::is_gaesatae_rules(off, made_by, kind) {
        data::era_scaled(data::GAESATAE_ATTACK_STRENGTH, data::unit_era_tier(kind))
    } else {
        0
    }
}

/// Strength a Celtic Gaesatae loses defending (a negative number; 0 for any other unit).
pub fn gaesatae_defense(off: FactionRuleSet, made_by: Faction, kind: UnitKind) -> i32 {
    if data::is_gaesatae_rules(off, made_by, kind) {
        data::era_scaled(data::GAESATAE_DEFENSE_STRENGTH, data::unit_era_tier(kind))
    } else {
        0
    }
}

/// The extra a Swiss Reisläufer gets against mounted, on top of the melee line's bonus
/// (`REISLAUFER_MOUNTED_PERCENT` of its base strength, rounded down): only where the melee line's
/// own bonus applies (`fight_class_bonus_for_rules`), so it ends with the triangle and never
/// helps a unit under fire.
pub fn fight_reislaufer_bonus_for_rules(
    off: FactionRuleSet,
    made_by: Faction,
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) -> (&'static str, i32) {
    if data::is_reislaufer_rules(off, made_by, own)
        && fight_class_bonus_for_rules(off, made_by, own, other, attacker_side, shot).0
            == MELEE_VS_MOUNTED_LABEL
    {
        let base = data::unit_stats_for_rules(off, made_by, own).strength;
        (
            REISLAUFER_LABEL,
            base * data::REISLAUFER_MOUNTED_PERCENT / 100,
        )
    } else {
        ("", 0)
    }
}

/// The breakdown line of the Chariot Archer's volley against the melee line (states the percentage).
pub const CHARIOT_VOLLEY_LABEL: &str = "Shooting melee units (+40%)";

/// The breakdown line of the Inca Warak'aq's ranged attack from Hills.
pub const WARAKAQ_HILLS_LABEL: &str = "Warak'aq: high ground (+20%)";

/// Bonus ranged strength for an Inca Warak'aq shooting from Hills (`data::WARAKAQ_HILLS_BONUS_PERCENT`
/// of its ranged strength, rounded down).
pub fn add_warakaq_hills_bonus_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    attacker_terrain: Terrain,
) {
    if ranged && attacker_terrain == Terrain::Hills && data::is_warakaq_rules(off, made_by, kind) {
        let base = data::unit_stats_for_rules(off, made_by, kind).ranged;
        let bonus = base * data::WARAKAQ_HILLS_BONUS_PERCENT / 100;
        if bonus != 0 {
            b.add(WARAKAQ_HILLS_LABEL, bonus);
        }
    }
}

/// The extra an Egyptian Chariot Archer's shot gets against a melee-line unit
/// (`data::CHARIOT_ARCHER_VOLLEY_PERCENT` of its own ranged strength, rounded down; Sam,
/// 2026-11-25): only for its own shot (`attacker_side && shot`), never defending, and only while
/// the class triangle applies (`triangle_applies`), as for every class bonus.
pub fn fight_chariot_volley_for_rules(
    off: FactionRuleSet,
    made_by: Faction,
    own: UnitKind,
    other: UnitKind,
    attacker_side: bool,
    shot: bool,
) -> (&'static str, i32) {
    if attacker_side
        && shot
        && data::is_chariot_archer_rules(off, made_by, own)
        && data::unit_class(other) == Some(UnitClass::Melee)
        && triangle_applies(own, other)
    {
        let ranged = data::unit_stats_for_rules(off, made_by, own).ranged;
        (
            CHARIOT_VOLLEY_LABEL,
            ranged * data::CHARIOT_ARCHER_VOLLEY_PERCENT / 100,
        )
    } else {
        ("", 0)
    }
}

/// `add_phalanx` with every faction rule on.
pub fn add_phalanx(b: &mut Breakdown, faction: Faction, kind: UnitKind, adjacent_hoplite: bool) {
    add_phalanx_rules(b, FactionRuleSet::EMPTY, faction, kind, adjacent_hoplite)
}

/// The Spartan Hoplite's phalanx line: `data::HOPLITE_PHALANX_STRENGTH` while another Hoplite of
/// its empire stands next to it (`adjacent_hoplite`, judged by the caller at the fight's stage).
/// Nothing for any other unit.
pub fn add_phalanx_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    adjacent_hoplite: bool,
) {
    if adjacent_hoplite && data::is_hoplite_rules(off, faction, kind) {
        b.add(PHALANX_LABEL, data::HOPLITE_PHALANX_STRENGTH);
    }
}

/// The breakdown line the phalanx adds.
pub const PHALANX_LABEL: &str = "Phalanx: next to another Hoplite";

/// The breakdown line of Rome's combat strength bonus against Barbarians (states the percentage).
pub const ROME_VS_BARBARIANS_LABEL: &str = "Rome against barbarians (+50%)";

/// Strength a unit of `faction` gains when fighting a Barbarian unit (`data::ROME_BARBARIAN_BONUS_PERCENT`
/// of its base strength, or ranged strength when `ranged`, rounded down). Applies both when
/// attacking and when defending; 0 for non-Roman units, against non-Barbarians, or when
/// `FactionRule::RomeBarbarianBonus` is switched off.
pub fn rome_barbarian_bonus_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    vs_barbarian: bool,
) -> i32 {
    if vs_barbarian
        && faction == Faction::Rome
        && !off.contains(crate::experiments::FactionRule::RomeBarbarianBonus)
    {
        let stats = data::unit_stats_made_by_rules(off, faction, made_by, kind);
        let base = if ranged { stats.ranged } else { stats.strength };
        base * data::ROME_BARBARIAN_BONUS_PERCENT / 100
    } else {
        0
    }
}

/// Add Rome's combat bonus against Barbarians to a strength breakdown (nothing when it does not
/// apply).
pub fn add_rome_barbarian_bonus_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    vs_barbarian: bool,
) {
    let bonus = rome_barbarian_bonus_rules(off, faction, made_by, kind, ranged, vs_barbarian);
    if bonus != 0 {
        b.add(ROME_VS_BARBARIANS_LABEL, bonus);
    }
}

/// The breakdown line of Russia's Cossack homeland defence bonus.
pub const COSSACK_HOMELAND_LABEL: &str = "Cossack: homeland defence (+20%)";

/// Whether `pos` is in `owner`'s territory or adjacent to a tile owned by `owner`.
pub fn in_or_adjacent_own_territory(
    state: &crate::state::GameState,
    owner: crate::types::PlayerId,
    pos: crate::hex::Hex,
) -> bool {
    state.map.get(pos).is_some_and(|t| t.owner == Some(owner))
        || pos
            .neighbors()
            .into_iter()
            .any(|h| state.map.get(h).is_some_and(|t| t.owner == Some(owner)))
}

/// Strength a Russian Cossack gains when fighting in or adjacent to own territory
/// (`data::COSSACK_HOMELAND_PERCENT` of its base strength, rounded down).
pub fn cossack_homeland_bonus_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    homeland: bool,
) -> i32 {
    if homeland && data::is_cossack_rules(off, made_by, kind) {
        let stats = data::unit_stats_made_by_rules(off, faction, made_by, kind);
        stats.strength * data::COSSACK_HOMELAND_PERCENT / 100
    } else {
        0
    }
}

/// Add Russia's Cossack homeland defence bonus to a strength breakdown.
pub fn add_cossack_homeland_bonus_rules(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    homeland: bool,
) {
    let bonus = cossack_homeland_bonus_rules(off, faction, made_by, kind, homeland);
    if bonus != 0 {
        b.add(COSSACK_HOMELAND_LABEL, bonus);
    }
}

/// An attacker's own lines (`Fighter::attack` adds the rest of the fight's).
/// `city` adds the city-specific modifiers.
/// `faction` is the owner's (its faction-wide rules); `made_by` the faction whose version of the
/// unit it is (always the owner's now).
#[allow(clippy::too_many_arguments)]
pub fn attack_strength_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
    ranged: bool,
    phalanx: bool,
    city: bool,
) -> Breakdown {
    let mut strength = if ranged {
        unit_ranged_strength_for_rules(off, faction, made_by, kind, hp, level)
    } else {
        unit_attack_strength_for_rules(off, faction, made_by, kind, hp, level)
    };
    add_phalanx_rules(&mut strength, off, made_by, kind, phalanx);
    if city {
        if ranged {
            strength.add("Siege against city health", data::siege_city_bonus(kind));
        }
        add_mounted_city_penalty_rules(&mut strength, off, made_by, kind, ranged);
    }
    strength
}

/// Damage a side with strength `own` deals to a side with strength `other`, before the roll.
pub fn base_damage(own: i32, other: i32) -> i32 {
    let d = (own - other).clamp(-50, 50);
    DAMAGE_TABLE[(d + 50) as usize]
}

/// Damage after a roll in `ROLL_MIN..=ROLL_MAX` percent. Always at least 1.
pub fn damage(own: i32, other: i32, roll_pct: i32) -> i32 {
    (base_damage(own, other) * roll_pct / 100).max(1)
}

/// Percent of its normal damage an attack deals to a walled city's Walls bar (user, 2026-10-18: walls
/// make a city slower and costlier to take, never impossible). `wall_tier` is the city's
/// (`data::wall_tier`); `covered` is the siege tier of Siege of the attacker,
/// 0 when none does. A covered attacker whose Siege unit reaches the city's highest tier fights as
/// if there were no Walls: full damage. A lower tier takes back only part of it, and an
/// uncovered attacker deals half. Aircraft strikes are not halved. Since rules 62 the percent applies to
/// the Walls bar only ([`city_hit`]): what breaks through hits city HP in full, and garrisons are never reduced.
pub fn wall_damage_percent(wall_tier: u8, covered: u8, air: bool) -> i32 {
    if wall_tier == 0 || air || covered >= wall_tier {
        100
    } else if covered == 0 {
        WALLS_DAMAGE_PERCENT
    } else {
        SIEGE_PARTIAL_PERCENT
    }
}

/// Percent of its normal damage an attack by `kind` deals to a city: the kind's own share
/// (`data::city_hp_damage_percent`, half for a Biplane). Walls take a further cut
/// (`wall_damage_percent`, applied by [`city_hit`]); city HP behind them takes this in full.
pub fn city_damage_percent(kind: UnitKind) -> i32 {
    data::city_hp_damage_percent(kind)
}

/// Damage to a city from an attack with `normal_damage` (`city_damage_percent`).
pub fn damage_to_city_hp(percent: i32, normal_damage: i32) -> i32 {
    normal_damage * percent / 100
}

/// The Walls bar of a city at Walls `level` (breakable Walls, 2026-11-25): 100 for level I and
/// +50 for each level above it, 0 without Walls. Hits on a walled city land on this bar first.
pub fn walls_max_hp(level: u8) -> i32 {
    if level == 0 {
        0
    } else {
        WALLS_BASE_HP + WALLS_HP_PER_LEVEL * (i32::from(level) - 1)
    }
}

/// The Walls bar of a city at `level` that has taken `damage` (`City::walls_damage`).
pub fn walls_hp(level: u8, damage: i32) -> i32 {
    (walls_max_hp(level) - damage).max(0)
}

/// The Walls bar of a city at `level`, with the Walls of Constantinople standing
/// (`constantinople`): `CONSTANTINOPLE_WALLS_HP` at that level instead of the ordinary bar. The
/// level follows Byzantium's era (`rules::cities::constantinople_walls_turn`), so the bar
/// scales with it.
pub fn walls_max_hp_with(level: u8, constantinople: bool) -> i32 {
    if constantinople && level > 0 {
        CONSTANTINOPLE_WALLS_HP[usize::from(level.min(9)) - 1]
    } else {
        walls_max_hp(level)
    }
}

/// The Walls bar of a city at era `level`, with `upgrades` stackable +10% `UpgradeWalls`
/// fortifications (rules 106, #1010), and optional `constantinople` walls.
pub fn walls_max_hp_upgraded(level: u8, upgrades: u8, constantinople: bool) -> i32 {
    let base = walls_max_hp_with(level, constantinople);
    if base == 0 || upgrades == 0 {
        base
    } else {
        base * (100 + crate::data::WALL_UPGRADE_BONUS_PERCENT * i32::from(upgrades)) / 100
    }
}

/// Remaining Walls bar with `upgrades` stackable fortifications and `damage` taken.
pub fn walls_hp_upgraded(level: u8, upgrades: u8, damage: i32, constantinople: bool) -> i32 {
    (walls_max_hp_upgraded(level, upgrades, constantinople) - damage).max(0)
}

/// The Walls of Constantinople's bar at Walls levels I to IX (rules 81, #487; raised to 10×
/// ordinary Walls in rules 119, #1108): level = Byzantium's era (Ancient I .. Future IX).
/// Ordinary Walls are 100 to 500 (`walls_max_hp`), so the Walls of Constantinople are 1,000 to
/// 5,000 HP — turning a pre-air ground siege into a protracted multi-turn war of attrition while
/// staying crackable by sustained late-game Bomber campaigns. Measured in
/// `constantinople_walls_tests.rs`.
pub const CONSTANTINOPLE_WALLS_HP: [i32; 9] =
    [1000, 1500, 2000, 2500, 3000, 3500, 4000, 4500, 5000];
/// Share of the Walls of Constantinople's full bar they recover each turn once the city has gone
/// `CONSTANTINOPLE_WALLS_QUIET_TURNS` turns without being hit.
pub const CONSTANTINOPLE_WALLS_RECOVERY_PERCENT: i32 = 10;
/// Turns without a hit on the city (`City::last_attacked_turn`) before the Walls of
/// Constantinople start to recover.
pub const CONSTANTINOPLE_WALLS_QUIET_TURNS: u32 = 5;

/// A city's whole front against an attacker whose hits take `wall_percent` off its Walls bar: the
/// full-rate damage it takes to empty both the bar and the HP (`city_hit`). The AI's planning
/// estimates use it; resolution applies `city_hit` hit by hit.
pub fn city_front(hp: i32, walls_hp: i32, wall_percent: i32) -> i32 {
    hp.max(0) + walls_hp.max(0) * 100 / wall_percent.max(1)
}

/// `damage` at full rate expressed in the city's HP: the share of its front (`city_front`) the
/// hit removes, times its HP. Unchanged without Walls. For estimates that compare against HP.
pub fn front_damage_as_hp(damage: i32, hp: i32, walls_hp: i32, wall_percent: i32) -> i32 {
    let front = city_front(hp, walls_hp, wall_percent);
    if front <= 0 {
        return 0;
    }
    (i64::from(damage.clamp(0, front)) * i64::from(hp.max(0)) / i64::from(front)) as i32
}

/// Walls bar of level I.
pub const WALLS_BASE_HP: i32 = 100;
/// Walls bar added by each Upgrade Walls.
pub const WALLS_HP_PER_LEVEL: i32 = 50;
/// Passive HP regained each turn by damaged standing regular Walls once quiet (`WALLS_QUIET_TURNS`
/// turns without a hit and no adjacent at-war military unit).
pub const WALLS_REPAIR_PER_TURN: i32 = 20;
/// Turns without a hit on the city (`City::last_attacked_turn`) before standing regular Walls
/// begin passive repair.
pub const WALLS_QUIET_TURNS: u32 = 5;

/// Where one hit on a city lands ([`city_hit`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CityHit {
    /// Taken off the Walls bar.
    pub walls: i32,
    /// Taken off the city's HP.
    pub hp: i32,
    /// The part of the hit (in city-HP damage) left after both: carries on to the garrison.
    pub past: i32,
}

/// One hit of `damage` (`damage_to_city_hp`, full rate) on a city with `walls_hp` and `hp` left.
/// The Walls bar takes it first at `wall_percent` (`wall_damage_percent`); the share of the hit
/// that breaks the bar carries on into the city's HP at full rate, and what is left past the
/// HP is `past`. Resolution (`rules::battle`), the assault forecast and the AI use this one
/// function.
pub fn city_hit(walls_hp: i32, hp: i32, damage: i32, wall_percent: i32) -> CityHit {
    let damage = damage.max(0);
    let mut rest = damage;
    let mut walls = 0;
    if walls_hp > 0 && damage > 0 {
        let pct = wall_percent.max(1);
        let full = damage * pct / 100;
        if full < walls_hp {
            return CityHit {
                walls: full,
                hp: 0,
                past: 0,
            };
        }
        walls = walls_hp;
        // The share of the hit the bar used up, rounded up so a breaking hit never gains.
        let used = (walls_hp * 100 + pct - 1) / pct;
        rest = (damage - used).max(0);
    }
    let hp_taken = rest.min(hp.max(0));
    CityHit {
        walls,
        hp: hp_taken,
        past: rest - hp_taken,
    }
}

/// Walls halve the damage of an attack the attacker has no Siege to cancel.
pub const WALLS_DAMAGE_PERCENT: i32 = 50;
/// A Siege unit whose tier is below the city's walls cancels the tiers it reaches
/// and half the halving: its attacks deal this percent (siege study 2026-10-18; at 50 a lower
/// tier barely beat having none, at 100 the tiers stopped mattering).
pub const SIEGE_PARTIAL_PERCENT: i32 = 75;

/// Per-hit carry (designer, 2026-11-11): a hit of `damage` against a layer (the city's HP, a
/// garrison, a relief unit) that had `damage - leftover` HP left kills it with `leftover` to
/// spare. Only that unused share of the hit carries on: `direct`, the damage the same attack
/// (same roll) would deal to the next layer directly, times `leftover / damage`, rounded down.
/// Used by resolution (`rules::battle::carried_damage`) and the assault forecast.
pub fn carried_share(direct: i32, leftover: i32, damage: i32) -> i32 {
    if leftover <= 0 || damage <= 0 || direct <= 0 {
        return 0;
    }
    (i64::from(direct) * i64::from(leftover.min(damage)) / i64::from(damage)) as i32
}

/// -1 strength per 10 HP lost.
fn wounded(b: &mut Breakdown, hp: i32, max_hp: i32, per: i32) {
    b.add("Wounded", -((max_hp - hp) / per));
}

/// Promotion: +`PROMOTION_STRENGTH_PERCENT`% of the unit's base strength per level, as its own
/// line right after the base strength.
fn promoted(b: &mut Breakdown, base: i32, level: u8) {
    // `add` drops a zero line, so only a real bonus needs its label formatted.
    let bonus = crate::rules::promotion::strength_bonus(base, level);
    if bonus != 0 {
        b.add(crate::rules::promotion::strength_label(level), bonus);
    }
}

/// Add combat breakdown lines for an attacker's chosen A/B veteran specializations.
#[allow(clippy::too_many_arguments)]
pub fn add_attack_perk_bonuses(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    perks: &[VeteranPerk],
    ranged: bool,
    vs_city: bool,
    target_wounded: bool,
) {
    if perks.is_empty() {
        return;
    }
    let stats = data::unit_stats_made_by_rules(off, faction, made_by, kind);
    let base = if ranged { stats.ranged } else { stats.strength };
    for (label, bonus) in
        crate::rules::promotion::attack_perk_bonuses(base, perks, ranged, vs_city, target_wounded)
    {
        b.add(label, bonus);
    }
}

/// Add combat breakdown lines for a defender's chosen A/B veteran specializations.
#[allow(clippy::too_many_arguments)]
pub fn add_defense_perk_bonuses(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    perks: &[VeteranPerk],
    terrain: Terrain,
    in_city: bool,
) {
    if perks.is_empty() {
        return;
    }
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).strength;
    for (label, bonus) in
        crate::rules::promotion::defense_perk_bonuses(base, perks, terrain, in_city)
    {
        b.add(label, bonus);
    }
}

pub fn unit_attack_strength(kind: UnitKind, hp: i32) -> Breakdown {
    unit_attack_strength_for_rules(
        FactionRuleSet::EMPTY,
        Faction::India,
        Faction::India,
        kind,
        hp,
        0,
    )
}

/// `unit_attack_strength_for` with every faction rule on.
pub fn unit_attack_strength_for(faction: Faction, kind: UnitKind, hp: i32, level: u8) -> Breakdown {
    unit_attack_strength_for_rules(FactionRuleSet::EMPTY, faction, faction, kind, hp, level)
}

/// The breakdown line of Russia's Mass Conscription combat-strength penalty.
pub fn russia_conscript_penalty_label(off: FactionRuleSet) -> String {
    format!("Mass Conscription (−{}%)", off.russia_penalty_percent())
}

/// Combat-strength penalty applied to Russian Mass Conscription land military units
/// (`FactionRuleSet::russia_penalty_percent` of `base`, rounded down, negated).
/// Applies to Melee, Ranged, and Mounted units (not Scouts or Aircraft) when
/// `FactionRule::RussiaConscription` is active.
pub fn russia_conscript_penalty(
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    base: i32,
) -> i32 {
    if faction == Faction::Russia
        && !off.contains(crate::experiments::FactionRule::RussiaConscription)
        && matches!(
            data::unit_class(kind),
            Some(UnitClass::Melee | UnitClass::Ranged | UnitClass::Mounted)
        )
    {
        -(base * off.russia_penalty_percent() / 100)
    } else {
        0
    }
}

pub fn unit_attack_strength_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
) -> Breakdown {
    let mut b = Breakdown::default();
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).strength;
    b.add(data::unit_name_rules(off, made_by, kind), base);
    promoted(&mut b, base, level);
    let charge = gaesatae_attack(off, made_by, kind);
    if charge != 0 {
        b.add(GAESATAE_ATTACK_LABEL, charge);
    }
    let conscript = russia_conscript_penalty(off, faction, kind, base);
    if conscript != 0 {
        b.add(russia_conscript_penalty_label(off), conscript);
    }
    if !data::ignores_wounds_rules(off, faction, kind) {
        wounded(&mut b, hp, UNIT_HP, 10);
    }
    b
}

pub fn unit_defense_strength(kind: UnitKind, hp: i32, terrain: Terrain, fortify: i32) -> Breakdown {
    unit_defense_strength_for_rules(
        FactionRuleSet::EMPTY,
        Faction::India,
        Faction::India,
        kind,
        hp,
        terrain,
        fortify,
        0,
    )
}

/// `unit_defense_strength_for` with every faction rule on.
pub fn unit_defense_strength_for(
    faction: Faction,
    kind: UnitKind,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
    level: u8,
) -> Breakdown {
    unit_defense_strength_for_rules(
        FactionRuleSet::EMPTY,
        faction,
        faction,
        kind,
        hp,
        terrain,
        fortify,
        level,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn unit_defense_strength_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
    level: u8,
) -> Breakdown {
    let mut b = Breakdown::default();
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).strength;
    b.add(data::unit_name_rules(off, made_by, kind), base);
    promoted(&mut b, base, level);
    let no_shield_wall = gaesatae_defense(off, made_by, kind);
    if no_shield_wall != 0 {
        b.add(GAESATAE_DEFENSE_LABEL, no_shield_wall);
    }
    let conscript = russia_conscript_penalty(off, faction, kind, base);
    if conscript != 0 {
        b.add(russia_conscript_penalty_label(off), conscript);
    }
    let terrain_defense = data::terrain_defense_rules(off, faction, terrain);
    if terrain_defense != 0 {
        b.add(format!("{terrain:?} terrain"), terrain_defense);
    }
    if terrain.is_land() {
        b.add("Fortified", fortify);
    }
    if !data::ignores_wounds_rules(off, faction, kind) {
        wounded(&mut b, hp, UNIT_HP, 10);
    }
    b
}

/// Ranged attack strength. Ranged attacks take no retaliation.
pub fn unit_ranged_strength(kind: UnitKind, hp: i32) -> Breakdown {
    unit_ranged_strength_for_rules(
        FactionRuleSet::EMPTY,
        Faction::India,
        Faction::India,
        kind,
        hp,
        0,
    )
}

/// `unit_ranged_strength_for` with every faction rule on.
pub fn unit_ranged_strength_for(faction: Faction, kind: UnitKind, hp: i32, level: u8) -> Breakdown {
    unit_ranged_strength_for_rules(FactionRuleSet::EMPTY, faction, faction, kind, hp, level)
}

pub fn unit_ranged_strength_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
) -> Breakdown {
    let mut b = Breakdown::default();
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).ranged;
    b.add(
        format!("{} (ranged)", data::unit_name_rules(off, made_by, kind)),
        base,
    );
    promoted(&mut b, base, level);
    let conscript = russia_conscript_penalty(off, faction, kind, base);
    if conscript != 0 {
        b.add(russia_conscript_penalty_label(off), conscript);
    }
    if !data::ignores_wounds_rules(off, faction, kind) {
        wounded(&mut b, hp, UNIT_HP, 10);
    }
    b
}

/// The `Wounded` line of a unit's strengths (0 for units that ignore wounds).
fn wound_penalty(off: FactionRuleSet, faction: Faction, kind: UnitKind, hp: i32) -> i32 {
    if data::ignores_wounds_rules(off, faction, kind) {
        0
    } else {
        -((UNIT_HP - hp) / 10)
    }
}

/// `unit_attack_total` with every faction rule on.
pub fn unit_attack_total(faction: Faction, kind: UnitKind, hp: i32, level: u8) -> i32 {
    unit_attack_total_rules(FactionRuleSet::EMPTY, faction, faction, kind, hp, level)
}

/// `unit_attack_strength_for(..).total`, without building the labelled lines.
pub fn unit_attack_total_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
) -> i32 {
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).strength;
    let total = base
        + crate::rules::promotion::strength_bonus(base, level)
        + gaesatae_attack(off, made_by, kind)
        + russia_conscript_penalty(off, faction, kind, base)
        + wound_penalty(off, faction, kind, hp);
    debug_assert_eq!(
        total,
        unit_attack_strength_for_rules(off, faction, made_by, kind, hp, level).total
    );
    total
}

/// `unit_defense_total` with every faction rule on.
pub fn unit_defense_total(
    faction: Faction,
    kind: UnitKind,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
    level: u8,
) -> i32 {
    unit_defense_total_rules(
        FactionRuleSet::EMPTY,
        faction,
        faction,
        kind,
        hp,
        terrain,
        fortify,
        level,
    )
}

/// `unit_defense_strength_for(..).total`, without building the labelled lines.
#[allow(clippy::too_many_arguments)]
pub fn unit_defense_total_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
    level: u8,
) -> i32 {
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).strength;
    let total = base
        + crate::rules::promotion::strength_bonus(base, level)
        + gaesatae_defense(off, made_by, kind)
        + russia_conscript_penalty(off, faction, kind, base)
        + data::terrain_defense_rules(off, faction, terrain)
        + if terrain.is_land() { fortify } else { 0 }
        + wound_penalty(off, faction, kind, hp);
    debug_assert_eq!(
        total,
        unit_defense_strength_for_rules(off, faction, made_by, kind, hp, terrain, fortify, level)
            .total
    );
    total
}

/// `unit_ranged_total` with every faction rule on.
pub fn unit_ranged_total(faction: Faction, kind: UnitKind, hp: i32, level: u8) -> i32 {
    unit_ranged_total_rules(FactionRuleSet::EMPTY, faction, faction, kind, hp, level)
}

/// `unit_ranged_strength_for(..).total`, without building the labelled lines.
pub fn unit_ranged_total_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
) -> i32 {
    let base = data::unit_stats_made_by_rules(off, faction, made_by, kind).ranged;
    let total = base
        + crate::rules::promotion::strength_bonus(base, level)
        + russia_conscript_penalty(off, faction, kind, base)
        + wound_penalty(off, faction, kind, hp);
    debug_assert_eq!(
        total,
        unit_ranged_strength_for_rules(off, faction, made_by, kind, hp, level).total
    );
    total
}

/// Meeting engagements (both sides moving into each other) use this for both sides:
/// no terrain or fortification bonuses for anyone.
pub fn unit_meeting_strength(kind: UnitKind, hp: i32) -> Breakdown {
    unit_meeting_strength_for_rules(
        FactionRuleSet::EMPTY,
        Faction::India,
        Faction::India,
        kind,
        hp,
        0,
    )
}

/// `unit_meeting_strength_for` with every faction rule on.
pub fn unit_meeting_strength_for(
    faction: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
) -> Breakdown {
    unit_meeting_strength_for_rules(FactionRuleSet::EMPTY, faction, faction, kind, hp, level)
}

pub fn unit_meeting_strength_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
) -> Breakdown {
    unit_attack_strength_for_rules(off, faction, made_by, kind, hp, level)
}

pub fn city_defense_strength(population: i32, has_walls: bool, hp: i32) -> Breakdown {
    city_defense_strength_for_rules(
        FactionRuleSet::EMPTY,
        Faction::India,
        population,
        has_walls,
        hp,
        0,
    )
}

/// `city_defense_strength_for` with every faction rule on.
pub fn city_defense_strength_for(
    faction: Faction,
    population: i32,
    has_walls: bool,
    hp: i32,
    era: u8,
) -> Breakdown {
    city_defense_strength_for_rules(
        FactionRuleSet::EMPTY,
        faction,
        population,
        has_walls,
        hp,
        era,
    )
}

pub fn city_defense_strength_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    population: i32,
    has_walls: bool,
    hp: i32,
    era: u8,
) -> Breakdown {
    city_defense_with_fort_rules(off, faction, population, has_walls, 0, hp, era)
}

/// `city_defense_with_fort` with every faction rule on.
pub fn city_defense_with_fort(
    faction: Faction,
    population: i32,
    has_walls: bool,
    fort: u8,
    hp: i32,
    era: u8,
) -> Breakdown {
    city_defense_with_fort_rules(
        FactionRuleSet::EMPTY,
        faction,
        population,
        has_walls,
        fort,
        hp,
        era,
    )
}

/// `fort` is the Walls tier above plain Walls: 0 none, then one for each Walls level above I. Each adds its
/// own strength on top of the tier below. `era` is the owner's era (0 Ancient): every line
/// except the wounds rides the era curve (`data::era_scaled`), so a city keeps pace with the
/// units of its day (user, 2026-10-18: city strength and Walls tiers follow the same curve).
pub fn city_defense_with_fort_rules(
    off: FactionRuleSet,
    faction: Faction,
    population: i32,
    has_walls: bool,
    fort: u8,
    hp: i32,
    era: u8,
) -> Breakdown {
    city_defense_covered_rules(
        off,
        faction,
        population,
        u8::from(has_walls) + fort,
        0,
        hp,
        era,
    )
}

/// `city_defense_covered` with every faction rule on.
pub fn city_defense_covered(
    faction: Faction,
    population: i32,
    wall_tier: u8,
    covered: u8,
    hp: i32,
    era: u8,
) -> Breakdown {
    city_defense_covered_rules(
        FactionRuleSet::EMPTY,
        faction,
        population,
        wall_tier,
        covered,
        hp,
        era,
    )
}

/// What a people's Walls add to their city's strength in `era`.
pub fn walls_strength(off: FactionRuleSet, faction: Faction, era: u8) -> i32 {
    let walls = data::building_stats_for_rules(off, faction, BuildingKind::Walls);
    data::era_scaled(walls.city_strength, era)
}

/// Unfinished Walls absorb hits at their physical level. They add only the
/// fraction of strength already built. Completed Walls keep full strength until breached.
#[derive(Clone, Copy)]
pub struct WallDefense {
    pub tier: u8,
    pub complete: bool,
    pub hp: i32,
    pub max: i32,
}
impl From<u8> for WallDefense {
    fn from(tier: u8) -> Self {
        Self {
            tier,
            complete: true,
            hp: 0,
            max: 0,
        }
    }
}
impl WallDefense {
    fn bonus(self, full: i32) -> i32 {
        if self.complete {
            full
        } else {
            full * self.hp / self.max.max(1)
        }
    }
}

/// A city's defence against an attacker a Siege of tier `covered` covers
/// (`wall_damage_percent`): the strength of the Walls tiers up to `covered` is left out, and
/// the higher Walls levels still count. `wall_tier` as in `data::wall_tier`.
pub fn city_defense_covered_rules(
    off: FactionRuleSet,
    faction: Faction,
    population: i32,
    walls: impl Into<WallDefense>,
    covered: u8,
    hp: i32,
    era: u8,
) -> Breakdown {
    let walls = walls.into();
    let wall_tier = walls.tier;
    let mut b = Breakdown::default();
    b.add("City", data::era_scaled(CITY_BASE_STRENGTH, era));
    b.add(
        "Population",
        data::era_scaled(CITY_STRENGTH_PER_POP * population, era),
    );
    if wall_tier >= 1 && covered < 1 {
        b.add(
            data::building_name_for(faction, BuildingKind::Walls),
            walls.bonus(walls_strength(off, faction, era)),
        );
    }
    // Upgrade levels add to the Walls bar (`walls_max_hp`), not to strength.
    wounded(&mut b, hp, CITY_HP, 20);
    b
}

/// City strike, as in Civ 6: only a walled city fires. Any Walls level counts (including Switzerland's Alpine Redoubt), and a city at 0 HP stops firing.
/// Unwalled cities rely on their garrison and HP alone. Resolution, forecasts and the AI all ask
/// this one function.
pub fn city_can_fire(walls: bool, hp: i32) -> bool {
    walls && hp > 0
}

/// Which defender an attack on a hostile city's tile damages, as in Civ 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CityTileDefender {
    /// The city's HP takes the attack (its defense strength retaliates against melee); damage
    /// beyond its remaining HP can reach the garrison after stage damage is pooled.
    City,
    /// The city is at 0 HP: its garrison defends with its own unit strength. Ranged fire hits
    /// it, and a melee attacker that destroys it captures the city.
    Garrison,
}

/// While a city has HP it is the target of every attack on its tile; a hit's unused share
/// past its HP carries into the garrison ([`carried_share`]). At 0 HP a garrison defends;
/// with no garrison the city itself is the target (a melee unit entering captures it; ranged
/// fire changes nothing). Each hit is decided from the stage's snapshot. Resolution (`rules::battle::ranged_target`,
/// `rules::movement`), forecasts (`forecast::forecast_attack_mode`) and the AI all ask this one
/// function; the app requests it through the WASM combat projection.
pub fn city_tile_defender(city_hp: i32, garrisoned: bool) -> CityTileDefender {
    if city_hp <= 0 && garrisoned {
        CityTileDefender::Garrison
    } else {
        CityTileDefender::City
    }
}

/// Identical math for resolution, fogged forecasts and AI target selection.
pub fn city_defense_for_rules(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    population: i32,
    walls: bool,
    fort: u8,
    hp: i32,
    era: u8,
) -> Breakdown {
    city_defense_vs(
        rules,
        faction,
        population,
        u8::from(walls) + fort,
        0,
        hp,
        era,
    )
}

/// `city_defense_for_rules` against an attacker a Siege of tier `covered` covers
/// (`city_defense_covered`). The one defence breakdown resolution, forecasts and the AI use.
pub fn city_defense_vs(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    population: i32,
    walls: impl Into<WallDefense>,
    covered: u8,
    hp: i32,
    era: u8,
) -> Breakdown {
    let walls = walls.into();
    let wall_tier = walls.tier;
    let mut b = city_defense_covered_rules(
        rules.faction_rules_off,
        faction,
        population,
        walls,
        covered,
        hp,
        era,
    );
    if rules.frontier_cities && wall_tier == 0 {
        b.add(
            "Experimental small unwalled city",
            -4 * (4 - population).max(0),
        );
    }
    if rules.wall_masonry && wall_tier >= 1 && covered < 1 {
        b.add("Experimental wall masonry", walls.bonus(8));
    }
    b
}

/// `city_defense_vs(..).total`, without building the labelled breakdown lines.
pub fn city_defense_vs_total(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    population: i32,
    walls: impl Into<WallDefense>,
    covered: u8,
    hp: i32,
    era: u8,
) -> i32 {
    let walls = walls.into();
    let wall_tier = walls.tier;
    let mut total = data::era_scaled(CITY_BASE_STRENGTH, era)
        + data::era_scaled(CITY_STRENGTH_PER_POP * population, era);
    if wall_tier >= 1 && covered < 1 {
        total += walls.bonus(data::era_scaled(
            data::building_stats_for_rules(rules.faction_rules_off, faction, BuildingKind::Walls)
                .city_strength,
            era,
        ));
    }
    total -= (CITY_HP - hp) / 20;
    if rules.frontier_cities && wall_tier == 0 {
        total -= 4 * (4 - population).max(0);
    }
    if rules.wall_masonry && wall_tier >= 1 && covered < 1 {
        total += walls.bonus(8);
    }
    debug_assert_eq!(
        total,
        city_defense_vs(rules, faction, population, walls, covered, hp, era).total
    );
    total
}

/// `attack_strength_rules(..).total`, without building the labelled breakdown lines.
#[allow(clippy::too_many_arguments)]
pub fn attack_strength_total_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    hp: i32,
    level: u8,
    ranged: bool,
    phalanx: bool,
    city: bool,
) -> i32 {
    let mut total = if ranged {
        unit_ranged_total_rules(off, faction, made_by, kind, hp, level)
    } else {
        unit_attack_total_rules(off, faction, made_by, kind, hp, level)
    };
    if phalanx && data::is_hoplite_rules(off, made_by, kind) {
        total += data::HOPLITE_PHALANX_STRENGTH;
    }
    if city {
        if ranged {
            total += data::siege_city_bonus(kind);
        }
        total -= mounted_city_penalty_rules(off, made_by, kind, ranged);
    }
    debug_assert_eq!(
        total,
        attack_strength_rules(
            off, faction, made_by, kind, hp, level, ranged, phalanx, city
        )
        .total
    );
    total
}

/// One unit in a fight. The turn fills it in from the true state (`rules::battle::fighter`) and
/// the forecasts from what their viewer sees (`forecast::fighter`); the lines of its strength are
/// added up only here, so the two can't drift apart (#3164).
#[derive(Clone, Copy, Debug)]
pub struct Fighter<'a> {
    pub off: FactionRuleSet,
    pub faction: Faction,
    pub made_by: Faction,
    pub kind: UnitKind,
    pub hp: i32,
    pub level: u8,
    pub promotions: &'a [VeteranPerk],
    /// Another Hoplite of its empire stands next to it (`add_phalanx_rules`).
    pub phalanx: bool,
    /// A Cossack in or next to its own territory (`add_cossack_homeland_bonus_rules`).
    pub homeland: bool,
    pub barbarian: bool,
    /// Percent off its base strength on an easier level (`handicap::Handicap::strength`).
    pub handicap: i32,
}

/// How a `Fighter` attacks.
#[derive(Clone, Copy, Debug)]
pub struct Attack<'a> {
    pub ranged: bool,
    /// The terrain it attacks from.
    pub from: Terrain,
    /// Target tile `(terrain, in_city)` for a melee attack (`None` for ranged shots, air duels,
    /// and meeting engagements). Used for the armour close-terrain penalty so garrisons in fallen
    /// cities and city supporters are covered without double-counting cities on Hills or Forest.
    pub target_ground: Option<(Terrain, bool)>,
    pub across_river: bool,
    /// The target is a city, not a unit.
    pub city: bool,
    /// The unit it attacks, when there is one.
    pub foe: Option<&'a Fighter<'a>>,
}

impl Fighter<'_> {
    /// Its strength attacking. Without `PARTS` the total is the same, but most lines are left out
    /// (`forecast::forecast_attack_mode_quiet`).
    pub fn attack<const PARTS: bool>(&self, a: Attack) -> Breakdown {
        let &Fighter {
            off,
            faction,
            made_by,
            kind,
            hp,
            level,
            phalanx,
            ..
        } = self;
        let mut b = if PARTS {
            attack_strength_rules(
                off, faction, made_by, kind, hp, level, a.ranged, phalanx, a.city,
            )
        } else {
            total_only(attack_strength_total_rules(
                off, faction, made_by, kind, hp, level, a.ranged, phalanx, a.city,
            ))
        };
        self.add_handicap::<PARTS>(&mut b, a.ranged);
        self.add_attack_perks(&mut b, a.ranged, a.city, a.foe);
        add_warakaq_hills_bonus_rules(&mut b, off, made_by, kind, a.ranged, a.from);
        self.add_homeland(&mut b);
        if let Some(foe) = a.foe {
            self.add_foe(&mut b, foe, true, a.ranged);
        }
        add_river_crossing_penalty_rules(&mut b, off, made_by, kind, a.ranged, a.across_river);
        add_armour_close_terrain_penalty_rules(
            &mut b,
            off,
            made_by,
            kind,
            a.ranged,
            a.target_ground,
        );
        b
    }

    /// Its strength defending on `terrain`. `attacker` is the unit attacking it and whether that
    /// is a shot; None for a city's own shot.
    pub fn defend<const PARTS: bool>(
        &self,
        terrain: Terrain,
        in_city: bool,
        fortify: i32,
        attacker: Option<(&Fighter, bool)>,
    ) -> Breakdown {
        let &Fighter {
            off,
            faction,
            made_by,
            kind,
            hp,
            level,
            promotions,
            ..
        } = self;
        let mut b = if PARTS {
            unit_defense_strength_for_rules(
                off, faction, made_by, kind, hp, terrain, fortify, level,
            )
        } else {
            total_only(unit_defense_total_rules(
                off, faction, made_by, kind, hp, terrain, fortify, level,
            ))
        };
        self.add_handicap::<PARTS>(&mut b, false);
        add_defense_perk_bonuses(
            &mut b, off, faction, made_by, kind, promotions, terrain, in_city,
        );
        self.add_standing(&mut b);
        if let Some((foe, shot)) = attacker {
            self.add_foe(&mut b, foe, false, shot);
        }
        b
    }

    /// Its strength when it and `foe` move into each other: no terrain or fortification.
    pub fn meet(&self, foe: &Fighter) -> Breakdown {
        let mut b = unit_meeting_strength_for_rules(
            self.off,
            self.faction,
            self.made_by,
            self.kind,
            self.hp,
            self.level,
        );
        self.add_handicap::<true>(&mut b, false);
        self.add_attack_perks(&mut b, false, false, Some(foe));
        self.add_standing(&mut b);
        self.add_foe(&mut b, foe, false, false);
        b
    }

    fn add_handicap<const PARTS: bool>(&self, b: &mut Breakdown, ranged: bool) {
        if self.handicap == 0 {
            return;
        }
        let stats = data::unit_stats_made_by_rules(self.off, self.faction, self.made_by, self.kind);
        let base = if ranged { stats.ranged } else { stats.strength };
        crate::handicap::add_strength::<PARTS>(b, self.handicap, base);
    }

    fn add_attack_perks(&self, b: &mut Breakdown, ranged: bool, city: bool, foe: Option<&Fighter>) {
        add_attack_perk_bonuses(
            b,
            self.off,
            self.faction,
            self.made_by,
            self.kind,
            self.promotions,
            ranged,
            city,
            foe.is_some_and(|f| f.hp < UNIT_HP),
        );
    }

    fn add_homeland(&self, b: &mut Breakdown) {
        add_cossack_homeland_bonus_rules(
            b,
            self.off,
            self.faction,
            self.made_by,
            self.kind,
            self.homeland,
        );
    }

    /// A defender's lines for where it stands.
    fn add_standing(&self, b: &mut Breakdown) {
        add_phalanx_rules(b, self.off, self.made_by, self.kind, self.phalanx);
        self.add_homeland(b);
    }

    /// The lines that depend on which unit it fights.
    fn add_foe(&self, b: &mut Breakdown, foe: &Fighter, attacking: bool, shot: bool) {
        add_fight_class_bonus_rules(
            b,
            self.off,
            self.made_by,
            self.kind,
            foe.kind,
            attacking,
            shot,
        );
        add_rome_barbarian_bonus_rules(
            b,
            self.off,
            self.faction,
            self.made_by,
            self.kind,
            attacking && shot,
            foe.barbarian,
        );
    }
}

fn total_only(total: i32) -> Breakdown {
    Breakdown {
        total,
        parts: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_defense_total_counts_fortified_on_land_only() {
        for terrain in Terrain::ALL {
            for fortify in [0, 1, 3] {
                let fast = unit_defense_total(
                    Faction::Aztecs,
                    UnitKind::Spearman,
                    100,
                    terrain,
                    fortify,
                    0,
                );
                let labelled = unit_defense_strength_for(
                    Faction::Aztecs,
                    UnitKind::Spearman,
                    100,
                    terrain,
                    fortify,
                    0,
                )
                .total;
                assert_eq!(fast, labelled, "{terrain:?} fortify {fortify}");
            }
        }
        let water = unit_defense_total(
            Faction::Aztecs,
            UnitKind::Spearman,
            100,
            Terrain::Coast,
            3,
            0,
        );
        let water_unfortified = unit_defense_total(
            Faction::Aztecs,
            UnitKind::Spearman,
            100,
            Terrain::Coast,
            0,
            0,
        );
        assert_eq!(water, water_unfortified);
        let land = unit_defense_total(
            Faction::Aztecs,
            UnitKind::Spearman,
            100,
            Terrain::Plains,
            3,
            0,
        );
        let land_unfortified = unit_defense_total(
            Faction::Aztecs,
            UnitKind::Spearman,
            100,
            Terrain::Plains,
            0,
            0,
        );
        assert_eq!(land, land_unfortified + 3);
    }

    #[test]
    fn outrider_applies_to_horses_but_not_vehicles_or_non_melee_attacks() {
        assert!(outrider_blocks(UnitKind::Spearman, UnitKind::Horseman, 2));
        assert!(outrider_blocks(UnitKind::Pikeman, UnitKind::Knight, 2));
        assert!(!outrider_blocks(UnitKind::Pikeman, UnitKind::Knight, 1));
        assert!(!outrider_blocks(UnitKind::Archer, UnitKind::Horseman, 2));
        assert!(!outrider_blocks(UnitKind::Horseman, UnitKind::Horseman, 2));
        assert!(!outrider_blocks(UnitKind::Infantry, UnitKind::Tank, 2));
    }

    #[test]
    fn experimental_city_levers_preserve_faction_bonuses_and_default_math() {
        use crate::experiments::RuleExperiments;
        for faction in Faction::ALL {
            for population in 1..=6 {
                for walls in [false, true] {
                    let base = city_defense_with_fort(faction, population, walls, 0, 140, 0);
                    assert_eq!(
                        city_defense_for_rules(
                            RuleExperiments::default(),
                            faction,
                            population,
                            walls,
                            0,
                            140,
                            0
                        ),
                        base
                    );
                    let rules = RuleExperiments {
                        frontier_cities: true,
                        wall_masonry: true,
                        ..Default::default()
                    };
                    let strength =
                        city_defense_for_rules(rules, faction, population, walls, 0, 140, 0);
                    let delta = if walls {
                        8
                    } else {
                        -4 * (4 - population).max(0)
                    };
                    assert_eq!(strength.total, base.total + delta);
                }
            }
        }
    }

    #[test]
    fn the_city_shields_its_garrison_until_it_falls() {
        use CityTileDefender::*;
        for hp in [1, 5, 200] {
            assert_eq!(city_tile_defender(hp, true), City);
            assert_eq!(city_tile_defender(hp, false), City);
        }
        assert_eq!(city_tile_defender(0, true), Garrison);
        assert_eq!(city_tile_defender(0, false), City);
    }

    #[test]
    fn equal_strength_deals_30() {
        assert_eq!(base_damage(20, 20), 30);
        assert_eq!(damage(20, 20, 100), 30);
    }

    #[test]
    fn stronger_deals_more_and_is_clamped() {
        assert!(base_damage(32, 20) > base_damage(20, 32));
        assert_eq!(base_damage(200, 0), 222);
        assert_eq!(base_damage(0, 200), 4);
    }

    #[test]
    fn wounds_reduce_strength() {
        assert_eq!(unit_attack_strength(UnitKind::Spearman, 100).total, 20);
        assert_eq!(unit_attack_strength(UnitKind::Spearman, 55).total, 16);
    }

    #[test]
    fn russia_mass_conscription_reduces_land_military_strength_by_ten_percent() {
        // Melee (Spearman: 20 -> 18), Mounted (Cavalry/Cossack: 48 -> 44), Ranged (Archer: 14/22 -> 13/20).
        let spear_atk = unit_attack_strength_for(Faction::Russia, UnitKind::Spearman, 100, 0);
        assert_eq!(spear_atk.total, 18);
        assert!(spear_atk.parts.iter().any(|(label, value)| *label
            == russia_conscript_penalty_label(FactionRuleSet::EMPTY)
            && *value == -2));
        assert_eq!(
            unit_defense_strength_for(
                Faction::Russia,
                UnitKind::Spearman,
                100,
                Terrain::Plains,
                0,
                0
            )
            .total,
            18
        );
        let arch_base = unit_ranged_strength_for(Faction::India, UnitKind::Archer, 100, 0).total;
        let arch_rng = unit_ranged_strength_for(Faction::Russia, UnitKind::Archer, 100, 0);
        let arch_pen = -(arch_base * data::RUSSIA_CONSCRIPT_PENALTY_PERCENT / 100);
        assert_eq!(arch_rng.total, arch_base + arch_pen);
        assert!(arch_rng.parts.iter().any(|(label, value)| *label
            == russia_conscript_penalty_label(FactionRuleSet::EMPTY)
            && *value == arch_pen));
        // Mounted (Cossack): -10% base, and +20% homeland still stacks cleanly.
        let cav_base = unit_attack_strength_for(Faction::India, UnitKind::Cavalry, 100, 0).total;
        let cav_pen = -(cav_base * data::RUSSIA_CONSCRIPT_PENALTY_PERCENT / 100);
        let mut cossack = unit_attack_strength_for(Faction::Russia, UnitKind::Cavalry, 100, 0);
        assert_eq!(cossack.total, cav_base + cav_pen);
        add_cossack_homeland_bonus_rules(
            &mut cossack,
            FactionRuleSet::EMPTY,
            Faction::Russia,
            Faction::Russia,
            UnitKind::Cavalry,
            true,
        );
        assert_eq!(
            cossack.total,
            cav_base + cav_pen + (cav_base * data::COSSACK_HOMELAND_PERCENT / 100)
        );

        // Scouts, Aircraft, and non-Russian factions are unaffected.
        assert_eq!(
            unit_attack_strength_for(Faction::Russia, UnitKind::Scout, 100, 0).total,
            unit_attack_strength_for(Faction::India, UnitKind::Scout, 100, 0).total
        );
        assert_eq!(
            unit_attack_strength_for(Faction::Russia, UnitKind::Fighter, 100, 0).total,
            unit_attack_strength_for(Faction::India, UnitKind::Fighter, 100, 0).total
        );
        assert_eq!(
            unit_attack_strength_for(Faction::India, UnitKind::Spearman, 100, 0).total,
            20
        );

        // Turning off FactionRule::RussiaConscription disables the -10% penalty.
        let mut off = FactionRuleSet::EMPTY;
        off.insert(crate::experiments::FactionRule::RussiaConscription);
        assert_eq!(
            unit_attack_strength_for_rules(
                off,
                Faction::Russia,
                Faction::Russia,
                UnitKind::Spearman,
                100,
                0
            )
            .total,
            20
        );
        assert_eq!(
            unit_ranged_strength_for_rules(
                off,
                Faction::Russia,
                Faction::Russia,
                UnitKind::Archer,
                100,
                0
            )
            .total,
            arch_base
        );
    }
}
