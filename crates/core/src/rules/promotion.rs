//! Experience and promotions: Civ 6's experience model without promotion choices.
//!
//! A military unit that fights and survives earns XP. Aircraft do too: a plane acting this turn
//! stands in as a temporary map unit (`rules::air`) carrying its `Aircraft::xp`. The Ballistics XP
//! bonus only applies to ground units. Promotion is automatic and instant when
//! its cumulative XP reaches a threshold, and each level adds
//! [`data::PROMOTION_STRENGTH_PERCENT`]% of the unit's base strength (melee and ranged) as its
//! own breakdown line. There are no skills to choose.
//!
//! XP per fight (Civ 6, scored per fight, so a unit attacked twice in one stage earns twice):
//! - **Unit vs unit:** enemy base strength / own base strength, doubled if the enemy died, plus
//!   [`data::XP_MELEE_BONUS`] for melee and meeting fights or [`data::XP_RANGED_BONUS`] for a
//!   ranged shot, plus [`data::XP_INITIATOR_BONUS`] for the side that started it (both sides of
//!   a meeting engagement). Rounded half up, at most [`data::XP_UNIT_FIGHT_CAP`]. A side's base
//!   strength is its stat for its role in the fight (ranged strength for the shooter, melee
//!   strength otherwise), without promotions, terrain, fortification or wounds.
//! - **Attacking a city:** [`data::XP_CITY_ATTACK`]; the attack that drops it to 0 HP earns
//!   [`data::XP_CITY_DEFEATED`] instead (every attacker in that stage); a city already at 0 HP
//!   gives nothing. Cities do not attack, so no unit earns XP for defending against one.
//! - Civilians never fight, so they neither give nor earn XP.
//!
//! Levels: level N needs `data::PROMOTION_XP[N - 1]` XP (Civ 6's 15/45/90/150/225), up to [`MAX_LEVEL`] for other factions and level 6 for Sparta. XP is kept through upgrades (the unit changes kind in
//! place, as in Civ 6). Only civilians can be captured and they never carry XP, so captures
//! need no rule. Civ 6's 50 HP heal on promotion is left out: a promotion's effect stays one
//! visible number.

use super::battle::{Fight, FightKind, Target};
use crate::data;
use crate::events::Event;
use crate::experiments::{FactionRule, FactionRuleSet};
use crate::state::GameState;
use crate::types::*;
use std::collections::BTreeMap;

pub const MAX_LEVEL: u8 = data::PROMOTION_XP.len() as u8;
pub const SPARTA_MAX_LEVEL: u8 = MAX_LEVEL + 1;
const IRON_GUARD_XP: i32 = 318;

/// Ground combat units unlock one binary A/B specialization at each of the first 3 levels.
pub const MAX_VETERAN_TIERS: u8 = 3;
/// Instant health restored automatically per level gained in `grant_xp` (capped at `UNIT_HP`).
pub const PROMOTION_HEAL_HP: i32 = 20;

/// All 18 veteran specializations, in class/tier order (exported to the UI via `rules.generated.json`).
pub const ALL_PERKS: [VeteranPerk; 18] = [
    VeteranPerk::Bulwark,
    VeteranPerk::Shock,
    VeteranPerk::HoldTheLine,
    VeteranPerk::Breacher,
    VeteranPerk::Stalwart,
    VeteranPerk::Vanguard,
    VeteranPerk::Volley,
    VeteranPerk::Siegecraft,
    VeteranPerk::Overwatch,
    VeteranPerk::Deadeye,
    VeteranPerk::FieldBattery,
    VeteranPerk::Bombardment,
    VeteranPerk::Charge,
    VeteranPerk::Raider,
    VeteranPerk::HeavyArmour,
    VeteranPerk::Breakthrough,
    VeteranPerk::Pursuit,
    VeteranPerk::Outflank,
];

/// Binary A/B specialization choices for a ground combat class at tier 1..=3.
pub fn tier_choices(class: UnitClass, tier: u8) -> Option<[VeteranPerk; 2]> {
    use UnitClass::*;
    use VeteranPerk::*;
    match (class, tier) {
        (Melee, 1) => Some([Bulwark, Shock]),
        (Melee, 2) => Some([HoldTheLine, Breacher]),
        (Melee, 3) => Some([Stalwart, Vanguard]),
        (Ranged, 1) => Some([Volley, Siegecraft]),
        (Ranged, 2) => Some([Overwatch, Deadeye]),
        (Ranged, 3) => Some([FieldBattery, Bombardment]),
        (Mounted, 1) => Some([Charge, Raider]),
        (Mounted, 2) => Some([HeavyArmour, Breakthrough]),
        (Mounted, 3) => Some([Pursuit, Outflank]),
        _ => None,
    }
}

/// Short display name of a veteran specialization.
pub fn perk_name(perk: VeteranPerk) -> &'static str {
    use VeteranPerk::*;
    match perk {
        Bulwark => "Bulwark",
        Shock => "Shock",
        HoldTheLine => "Hold the Line",
        Breacher => "Breacher",
        Stalwart => "Stalwart",
        Vanguard => "Vanguard",
        Volley => "Volley",
        Siegecraft => "Siegecraft",
        Overwatch => "Overwatch",
        Deadeye => "Deadeye",
        FieldBattery => "Field Battery",
        Bombardment => "Bombardment",
        Charge => "Charge",
        Raider => "Raider",
        HeavyArmour => "Heavy Armour",
        Breakthrough => "Breakthrough",
        Pursuit => "Pursuit",
        Outflank => "Outflank",
    }
}

/// One-line plain-language effect of a veteran specialization.
pub fn perk_summary(perk: VeteranPerk) -> &'static str {
    use VeteranPerk::*;
    match perk {
        Bulwark => "+15% defence",
        Shock => "+15% attack vs units",
        HoldTheLine => "+15% defence in Hills, Forest, or cities",
        Breacher => "+20% attack vs cities",
        Stalwart => "+10 rest healing per turn",
        Vanguard => "+1 movement",
        Volley => "+15% ranged attack vs units",
        Siegecraft => "+20% ranged attack vs cities",
        Overwatch => "+15% defence",
        Deadeye => "+15% ranged attack vs wounded units",
        FieldBattery => "+1 movement",
        Bombardment => "+15% ranged attack",
        Charge => "+15% attack vs units",
        Raider => "+1 movement",
        HeavyArmour => "+15% defence",
        Breakthrough => "+20% attack vs cities",
        Pursuit => "+15% attack vs wounded units",
        Outflank => "+15% attack",
    }
}

/// The next binary A/B promotion pair ready for a unit, or None if not eligible.
pub fn next_choices_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    kind: UnitKind,
    xp: u32,
    chosen: &[VeteranPerk],
) -> Option<[VeteranPerk; 2]> {
    let class = data::unit_class(kind)?;
    if class == UnitClass::Air {
        return None;
    }
    let eligible_tiers = level_for_rules(off, faction, xp).min(MAX_VETERAN_TIERS);
    let next_tier = (chosen.len() as u8) + 1;
    if next_tier > eligible_tiers {
        return None;
    }
    tier_choices(class, next_tier)
}

/// Validate `Order::PromoteUnit { unit, perk }`.
pub fn check_promote(
    state: &GameState,
    player: PlayerId,
    id: UnitId,
    perk: VeteranPerk,
) -> Result<(), String> {
    let u = state
        .units
        .get(&id)
        .ok_or_else(|| format!("Unknown unit {}", id.0))?;
    if u.owner != player {
        return Err("Not your unit".into());
    }
    let Some(class) = data::unit_class(u.kind) else {
        return Err(format!(
            "{} cannot take veteran promotions",
            data::unit_name(u.kind)
        ));
    };
    if class == UnitClass::Air {
        return Err("Aircraft do not take ground veteran promotions".into());
    }
    let off = state.setup.rule_experiments.faction_rules_off;
    let faction = state.player(player).faction;
    let Some(choices) = next_choices_for_rules(off, faction, u.kind, u.xp, &u.promotions) else {
        return Err("No veteran promotion ready".into());
    };
    if !choices.contains(&perk) {
        return Err(format!(
            "{} is not an available promotion (choose {} or {})",
            perk_name(perk),
            perk_name(choices[0]),
            perk_name(choices[1])
        ));
    }
    Ok(())
}

/// Maximum number of Unicode scalar values allowed in a veteran unit's name.
pub const MAX_UNIT_NAME_CHARS: usize = 32;

fn is_hidden_format_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{AD}'
                | '\u{61C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{206F}'
                | '\u{FEFF}'
        )
}

/// Validate and normalize a player-supplied veteran unit name.
///
/// Rejects control and invisible formatting/bidi characters, empty/whitespace-only strings,
/// and names exceeding [`MAX_UNIT_NAME_CHARS`] Unicode scalar values; trims outer whitespace
/// and collapses internal runs.
pub fn sanitize_unit_name(raw: &str) -> Result<String, String> {
    if raw.chars().any(is_hidden_format_char) {
        return Err("Unit name cannot contain control or invisible formatting characters".into());
    }
    let cleaned = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err("Unit name cannot be empty".into());
    }
    if cleaned.chars().count() > MAX_UNIT_NAME_CHARS {
        return Err(format!(
            "Unit name must be at most {MAX_UNIT_NAME_CHARS} characters"
        ));
    }
    Ok(cleaned)
}

fn ordinal(n: u32) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Deterministic, faction-flavored military title assigned when a ground combat unit chooses its
/// 3rd veteran specialization. Consumes zero RNG and uses the unit's id so every veteran in a
/// game gets a distinct ordinal.
pub fn default_veteran_name(faction: Faction, kind: UnitKind, id: UnitId) -> String {
    let titles = veteran_titles(faction, data::unit_class(kind));
    let ord = ordinal(id.0.saturating_add(1));
    let title = titles[(id.0 as usize) % titles.len()];
    format!("{ord} {title}")
}

/// The three regimental titles a faction's veterans of one class draw from (exported to the UI via
/// `rules.generated.json` `promotion.veteranTitles`, so the promotion picker can show the default name).
pub fn veteran_titles(faction: Faction, class: Option<UnitClass>) -> [&'static str; 3] {
    use Faction::*;
    use UnitClass::*;
    match (faction, class) {
        (Rome, Some(Melee)) => ["Legio", "Praetorian Guard", "Cohort"],
        (Rome, Some(Ranged)) => ["Sagittarii", "Ballista Battery", "Velites"],
        (Rome, Some(Mounted)) => ["Equites", "Ala Cavalry", "Cataphractarii"],
        (Sparta, Some(Melee)) => ["Mora", "Hippeis Guard", "Iron Phalanx"],
        (Sparta, Some(Ranged)) => ["Skiritai", "Helot Skirmishers", "Peltast Band"],
        (Sparta, Some(Mounted)) => ["Laconian Horse", "Hipparchy", "Outriders"],
        (Athens, Some(Melee)) => ["Hoplite Taxis", "Athenian Phalanx", "Piraeus Guard"],
        (Athens, Some(Ranged)) => ["Toxotai", "Acropolis Archers", "Siege Battery"],
        (Athens, Some(Mounted)) => ["Hippeis", "Attic Cavalry", "Prodromoi"],
        (Byzantium, Some(Melee)) => ["Varangian Guard", "Tagma", "Thematic Guard"],
        (Byzantium, Some(Ranged)) => ["Toxotai", "Greek Fire Corps", "Siphon Battery"],
        (Byzantium, Some(Mounted)) => ["Kataphraktoi", "Scholae", "Excubitors"],
        (Egypt, Some(Melee)) => ["Medjay", "Pharaoh's Guard", "Khopesh Division"],
        (Egypt, Some(Ranged)) => ["Nubian Archers", "Nile Bowmen", "Sun Battery"],
        (Egypt, Some(Mounted)) => ["Chariot Corps", "Desert Lancers", "Horus Riders"],
        (Aztecs, Some(Melee)) => ["Jaguar Warriors", "Eagle Warriors", "Cuachicqueh"],
        (Aztecs, Some(Ranged)) => ["Atlatl Corps", "Obsidian Slingers", "Teocalli Battery"],
        (Aztecs, Some(Mounted)) => ["Tlacochcalcatl", "Coyote Runners", "Sun Riders"],
        (Celts, Some(Melee)) => ["Fianna", "Gallowglass", "Highland Clan"],
        (Celts, Some(Ranged)) => ["Slingers", "Forest Bowmen", "Crag Battery"],
        (Celts, Some(Mounted)) => ["Essedarii", "Border Reivers", "Celtic Horse"],
        (Germany, Some(Melee)) => ["Landsknechts", "Grenadiers", "Iron Division"],
        (Germany, Some(Ranged)) => ["Jaegers", "Krupp Battery", "Fusiliers"],
        (Germany, Some(Mounted)) => ["Panzer Division", "Uhlan Lancers", "Cuirassiers"],
        (Mongols, Some(Melee)) => ["Kheshig", "Tumen Guard", "Noyan Foot"],
        (Mongols, Some(Ranged)) => ["Steppe Bowmen", "Mangonel Corps", "Ordu Archers"],
        (Mongols, Some(Mounted)) => ["Horde", "Keshig Riders", "Golden Tumen"],
        (India, Some(Melee)) => ["Rajput Guard", "Kshatriya Corps", "Deccan Foot"],
        (India, Some(Ranged)) => ["Dhanurdhara", "Bamboo Bowmen", "Mysore Battery"],
        (India, Some(Mounted)) => ["Mahout Corps", "Maratha Horse", "Sawar Lancers"],
        (Switzerland, Some(Melee)) => ["Swiss Guard", "Alpine Pike", "Halberdiers"],
        (Switzerland, Some(Ranged)) => ["Crossbow Guild", "Marksmen", "Redoubt Battery"],
        (Switzerland, Some(Mounted)) => ["Dragoon Corps", "Alpine Lancers", "Swiss Horse"],
        (Russia, Some(Melee)) => ["Streltsy", "Preobrazhensky", "Guards Division"],
        (Russia, Some(Ranged)) => ["Siberian Rifles", "Katyusha Battery", "Jaeger Corps"],
        (Russia, Some(Mounted)) => ["Don Cossacks", "Hussar Regiment", "Guard Lancers"],
        (_, _) => ["Veteran Corps", "Guard Regiment", "Vanguard"],
    }
}

/// Validate `Order::RenameUnit { unit, name }` and return the sanitized name.
pub fn check_rename(
    state: &GameState,
    player: PlayerId,
    id: UnitId,
    raw_name: &str,
) -> Result<String, String> {
    let u = state
        .units
        .get(&id)
        .ok_or_else(|| format!("Unknown unit {}", id.0))?;
    if u.owner != player {
        return Err("Not your unit".into());
    }
    let Some(class) = data::unit_class(u.kind) else {
        return Err(format!(
            "{} cannot receive a veteran name",
            data::unit_name(u.kind)
        ));
    };
    if class == UnitClass::Air {
        return Err("Aircraft do not take ground veteran names".into());
    }
    let off = state.setup.rule_experiments.faction_rules_off;
    let faction = state.player(player).faction;
    if level_for_rules(off, faction, u.xp) < MAX_VETERAN_TIERS {
        return Err(format!(
            "Unit must reach promotion level {MAX_VETERAN_TIERS} to be named"
        ));
    }
    sanitize_unit_name(raw_name)
}

/// Extra movement points granted by chosen veteran specializations.
pub fn movement_bonus(perks: &[VeteranPerk]) -> i32 {
    perks
        .iter()
        .filter(|p| {
            matches!(
                p,
                VeteranPerk::Vanguard | VeteranPerk::FieldBattery | VeteranPerk::Raider
            )
        })
        .count() as i32
}

/// Extra rest healing HP per turn granted by chosen veteran specializations.
pub fn rest_heal_bonus(perks: &[VeteranPerk]) -> i32 {
    if perks.contains(&VeteranPerk::Stalwart) {
        10
    } else {
        0
    }
}

fn perk_pct(base: i32, pct: i32) -> i32 {
    base * pct / 100
}

/// Combat breakdown lines added by an attacker's chosen veteran specializations.
pub fn attack_perk_bonuses(
    base: i32,
    perks: &[VeteranPerk],
    ranged: bool,
    vs_city: bool,
    target_wounded: bool,
) -> Vec<(String, i32)> {
    use VeteranPerk::*;
    let mut out = Vec::new();
    for &perk in perks {
        let pct = match perk {
            Shock if !ranged && !vs_city => 15,
            Breacher if !ranged && vs_city => 20,
            Volley if ranged && !vs_city => 15,
            Siegecraft if ranged && vs_city => 20,
            Deadeye if ranged && !vs_city && target_wounded => 15,
            Bombardment if ranged => 15,
            Charge if !ranged && !vs_city => 15,
            Breakthrough if !ranged && vs_city => 20,
            Pursuit if !ranged && !vs_city && target_wounded => 15,
            Outflank if !ranged => 15,
            _ => 0,
        };
        if pct != 0 {
            let bonus = perk_pct(base, pct);
            if bonus != 0 {
                out.push((format!("{} (+{pct}%)", perk_name(perk)), bonus));
            }
        }
    }
    out
}

/// Combat breakdown lines added by a defender's chosen veteran specializations.
pub fn defense_perk_bonuses(
    base: i32,
    perks: &[VeteranPerk],
    terrain: Terrain,
    in_city: bool,
) -> Vec<(String, i32)> {
    use VeteranPerk::*;
    let mut out = Vec::new();
    let rough_or_city = in_city || matches!(terrain, Terrain::Hills | Terrain::Forest);
    for &perk in perks {
        let pct = match perk {
            Bulwark | Overwatch | HeavyArmour => 15,
            HoldTheLine if rough_or_city => 15,
            _ => 0,
        };
        if pct != 0 {
            let bonus = perk_pct(base, pct);
            if bonus != 0 {
                out.push((format!("{} (+{pct}%)", perk_name(perk)), bonus));
            }
        }
    }
    out
}

/// Cumulative XP to reach `level` (1..=MAX_LEVEL).
pub fn threshold(level: u8) -> Option<u32> {
    let i = usize::from(level).checked_sub(1)?;
    data::PROMOTION_XP.get(i).map(|&xp| xp.max(1) as u32)
}

pub fn threshold_for(faction: Faction, level: u8) -> Option<u32> {
    threshold_for_rules(FactionRuleSet::EMPTY, faction, level)
}

/// Whether `faction` climbs the Spartan ladder: one level higher, XP +50% (`sparta_veterans`).
pub fn spartan_ladder(off: FactionRuleSet, faction: Faction) -> bool {
    faction == Faction::Sparta && !off.contains(FactionRule::SpartaVeterans)
}

/// `threshold_for` with the faction rules in `off` switched off (ablation).
pub fn threshold_for_rules(off: FactionRuleSet, faction: Faction, level: u8) -> Option<u32> {
    if spartan_ladder(off, faction) && level == SPARTA_MAX_LEVEL {
        Some(IRON_GUARD_XP as u32)
    } else {
        threshold(level)
    }
}

pub fn level_for(faction: Faction, xp: u32) -> u8 {
    level_for_rules(FactionRuleSet::EMPTY, faction, xp)
}

/// `level_for` with the faction rules in `off` switched off (ablation).
pub fn level_for_rules(off: FactionRuleSet, faction: Faction, xp: u32) -> u8 {
    (1..=if spartan_ladder(off, faction) {
        SPARTA_MAX_LEVEL
    } else {
        MAX_LEVEL
    })
        .take_while(|&l| threshold_for_rules(off, faction, l).is_some_and(|t| xp >= t))
        .last()
        .unwrap_or(0)
}

/// XP at which this faction's unit reaches its next level, with the faction rules in `off` switched
/// off (ablation); None at the top level.
pub fn next_level_xp_for_rules(off: FactionRuleSet, faction: Faction, xp: u32) -> Option<u32> {
    threshold_for_rules(off, faction, level_for_rules(off, faction, xp) + 1)
}

/// Promotion level (0..=MAX_LEVEL) for this much XP.
pub fn level(xp: u32) -> u8 {
    (1..=MAX_LEVEL)
        .take_while(|&l| threshold(l).is_some_and(|t| xp >= t))
        .last()
        .unwrap_or(0)
}

/// Cumulative XP for the next level, or None at the maximum level.
pub fn next_level_xp(xp: u32) -> Option<u32> {
    threshold(level(xp) + 1)
}

/// Strength a promotion adds to a base strength: `base * (100 + 10 * level) / 100 - base`,
/// rounded down like the rest of the combat math.
pub fn strength_bonus(base: i32, level: u8) -> i32 {
    let percent = data::PROMOTION_STRENGTH_PERCENT * i32::from(level.min(SPARTA_MAX_LEVEL));
    base * (100 + percent) / 100 - base
}

pub fn strength_label(level: u8) -> String {
    format!(
        "Level {level}: +{}%",
        data::PROMOTION_STRENGTH_PERCENT * i32::from(level.min(SPARTA_MAX_LEVEL))
    )
}

/// XP from one unit-vs-unit fight for the side with base strength `own`.
pub fn unit_fight_xp(own: i32, enemy: i32, enemy_died: bool, ranged: bool, initiator: bool) -> u32 {
    unit_fight_xp_with(own, enemy, enemy_died, ranged, initiator, 0)
}

/// `unit_fight_xp` plus `extra` XP: Ballistics gives a land unit `data::BALLISTICS_XP_BONUS` for
/// each shot it fires at a unit.
pub fn unit_fight_xp_with(
    own: i32,
    enemy: i32,
    enemy_died: bool,
    ranged: bool,
    initiator: bool,
    extra: i32,
) -> u32 {
    if own <= 0 || enemy <= 0 {
        return 0;
    }
    // Tenths of an XP, so the Civ 6 ratio rounds half up exactly once.
    let mut tenths = i64::from(enemy) * 10 * if enemy_died { 2 } else { 1 } / i64::from(own);
    tenths += 10
        * i64::from(if ranged {
            data::XP_RANGED_BONUS
        } else {
            data::XP_MELEE_BONUS
        });
    if initiator {
        tenths += 10 * i64::from(data::XP_INITIATOR_BONUS);
    }
    tenths += 10 * i64::from(extra);
    ((tenths + 5) / 10).min(i64::from(data::XP_UNIT_FIGHT_CAP)) as u32
}

/// XP for attacking a city from `hp_before` to `hp_after`.
pub fn city_attack_xp(hp_before: i32, hp_after: i32) -> u32 {
    if hp_before <= 0 {
        0
    } else if hp_after <= 0 {
        data::XP_CITY_DEFEATED as u32
    } else {
        data::XP_CITY_ATTACK as u32
    }
}

/// The XP a new armed unit or aircraft of `owner` starts with: the first level for the Spartan
/// ladder, nothing otherwise.
pub fn starting_xp(state: &GameState, owner: PlayerId, kind: UnitKind) -> u32 {
    if spartan_ladder(
        state.setup.rule_experiments.faction_rules_off,
        state.player(owner).faction,
    ) && data::unit_stats(kind).military
    {
        threshold(1).unwrap()
    } else {
        0
    }
}

/// A unit's base strength for its role in a fight.
fn base(state: &GameState, id: UnitId, shooter: bool) -> i32 {
    let u = &state.units[&id];
    if !data::unit_stats(u.kind).military {
        return 0;
    }
    let stats = state.unit_stats_of(u);
    if shooter {
        stats.ranged
    } else {
        stats.strength
    }
}

/// Every XP award from one stage of fights, planned against the state before its damage (the
/// same snapshot the fights were planned on). Deaths use the stage's summed damage, like
/// [`super::battle::apply_fights`]. Awards to units that die are dropped when granted.
pub(crate) fn combat_xp(
    state: &GameState,
    fights: &[Fight],
    extra_damage: &[(UnitId, i32)],
) -> Vec<(UnitId, u32)> {
    let mut unit_damage: BTreeMap<UnitId, i32> = BTreeMap::new();
    for (unit, damage) in extra_damage {
        *unit_damage.entry(*unit).or_default() += damage;
    }
    let mut city_damage: BTreeMap<CityId, i32> = BTreeMap::new();
    for f in fights {
        *unit_damage.entry(f.attacker).or_default() += f.damage_to_attacker;
        match f.target {
            Target::Unit(u) => *unit_damage.entry(u).or_default() += f.damage_to_defender,
            Target::City(c) => *city_damage.entry(c).or_default() += f.damage_to_defender,
        }
    }
    let dies = |id: UnitId| state.units[&id].hp - unit_damage.get(&id).copied().unwrap_or(0) <= 0;
    // (unit, XP, whether the opponent was a barbarian)
    let mut raw = Vec::new();
    for f in fights {
        match f.target {
            Target::Unit(d) => {
                let ranged = f.kind == FightKind::Ranged;
                let meeting = f.kind == FightKind::Meeting;
                let a_base = base(state, f.attacker, ranged);
                let d_base = base(state, d, false);
                let barbarian = |id: UnitId| state.units[&id].owner.is_barbarian();
                // Ballistics: ground shooters use gunnery tables to learn faster.
                let gunnery = ranged && {
                    let attacker = &state.units[&f.attacker];
                    !data::is_aircraft(attacker.kind)
                        && !attacker.owner.is_barbarian()
                        && state
                            .player(attacker.owner)
                            .techs
                            .contains(&TechId::Cannonry)
                };
                raw.push((
                    f.attacker,
                    unit_fight_xp_with(
                        a_base,
                        d_base,
                        dies(d),
                        ranged,
                        true,
                        if gunnery {
                            data::BALLISTICS_XP_BONUS
                        } else {
                            0
                        },
                    ),
                    barbarian(d),
                ));
                raw.push((
                    d,
                    unit_fight_xp(d_base, a_base, dies(f.attacker), ranged, meeting),
                    barbarian(f.attacker),
                ));
            }
            Target::City(c) => {
                let hp = state.cities[&c].hp;
                let after = hp - city_damage[&c];
                raw.push((f.attacker, city_attack_xp(hp, after), false));
            }
        }
    }
    // Barbarians never promote, and fighting them can earn a unit its first promotion only
    // (Civ 6 EXPERIENCE_MAX_BARB_LEVEL; see rules::barbarians::cap_barbarian_xp). Awards are
    // capped in fight order against the unit's running XP within the stage.
    let first = threshold(super::barbarians::BARBARIAN_XP_MAX_LEVEL).unwrap_or(u32::MAX);
    let mut running: BTreeMap<UnitId, u32> = BTreeMap::new();
    let mut awards = Vec::new();
    for (id, xp, vs_barbarian) in raw {
        if state.units[&id].owner.is_barbarian() {
            continue;
        }
        let so_far = running.entry(id).or_insert(state.units[&id].xp);
        let xp = if vs_barbarian {
            super::barbarians::cap_barbarian_xp(*so_far, xp, first)
        } else {
            xp
        };
        let xp = if spartan_ladder(
            state.setup.rule_experiments.faction_rules_off,
            state.player(state.units[&id].owner).faction,
        ) {
            (xp * 3).div_ceil(2)
        } else {
            xp
        };
        *so_far = so_far.saturating_add(xp);
        if xp > 0 {
            awards.push((id, xp));
        }
    }
    awards
}

/// Add XP to surviving units, heal `+PROMOTION_HEAL_HP` per level gained (capped at `UNIT_HP`),
/// and announce each promotion.
pub(crate) fn grant_xp(state: &mut GameState, awards: &[(UnitId, u32)], events: &mut Vec<Event>) {
    let mut totals: BTreeMap<UnitId, u32> = BTreeMap::new();
    for (id, xp) in awards {
        *totals.entry(*id).or_default() += xp;
    }
    for (id, xp) in totals {
        let Some(u) = state.units.get_mut(&id) else {
            continue;
        };
        let faction = state.players[u.owner.0 as usize].faction;
        let off = state.setup.rule_experiments.faction_rules_off;
        let before = level_for_rules(off, faction, u.xp);
        u.xp = u.xp.saturating_add(xp);
        let after = level_for_rules(off, faction, u.xp);
        if after > before {
            let levels_gained = after - before;
            let before_hp = u.hp;
            u.hp = (u.hp + PROMOTION_HEAL_HP * i32::from(levels_gained)).min(data::UNIT_HP);
            let healed = u.hp - before_hp;
            let fight = &mut state.players[u.owner.0 as usize].fight;
            fight.promotions = fight.promotions.saturating_add(u16::from(levels_gained));
            events.push(Event::UnitPromoted {
                unit: u.id,
                owner: u.owner,
                unit_kind: u.kind,
                level: after,
                healed,
                at: u.pos,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::combat;
    use crate::orders::Order;

    #[test]
    fn thresholds_match_civ_at_standard() {
        let t = (1..=MAX_LEVEL)
            .map(|l| threshold(l).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(t, vec![16, 46, 90, 150, 226]);
        assert_eq!(threshold(0), None);
        assert_eq!(threshold(MAX_LEVEL + 1), None);
    }

    #[test]
    fn level_is_reached_exactly_at_each_threshold_and_capped() {
        assert_eq!(level(0), 0);
        assert_eq!(level(15), 0);
        assert_eq!(level(16), 1);
        assert_eq!(level(45), 1);
        assert_eq!(level(46), 2);
        assert_eq!(level(226), 5);
        assert_eq!(level(10_000), MAX_LEVEL);
        assert_eq!(next_level_xp(17), Some(46));
        assert_eq!(next_level_xp(500), None);
    }

    #[test]
    fn strength_multiplier_is_ten_percent_of_base_per_level_rounded_down() {
        assert_eq!(strength_bonus(20, 0), 0);
        assert_eq!(strength_bonus(20, 1), 2);
        assert_eq!(strength_bonus(20, 3), 6);
        assert_eq!(strength_bonus(15, 1), 1); // 16.5 -> 16
        assert_eq!(strength_bonus(5, 1), 0);
        assert_eq!(strength_bonus(5, 2), 1);
        assert_eq!(
            strength_bonus(20, MAX_LEVEL + 3),
            12,
            "capped at Spartan Veteran level"
        );
        for level in 0..=MAX_LEVEL {
            for base in [5, 8, 15, 20, 26, 44] {
                assert_eq!(
                    base + strength_bonus(base, level),
                    base * (100 + 10 * i32::from(level)) / 100
                );
            }
        }
    }

    #[test]
    fn promotion_is_its_own_breakdown_line_in_every_strength() {
        let f = Faction::India;
        let a = combat::unit_attack_strength_for(f, UnitKind::Spearman, 100, 2);
        assert_eq!(a.parts[1], ("Level 2: +20%".into(), 4));
        assert_eq!(a.total, 24);
        let d =
            combat::unit_defense_strength_for(f, UnitKind::Spearman, 100, Terrain::Plains, 3, 1);
        assert_eq!(d.parts[1], ("Level 1: +10%".into(), 2));
        let r = combat::unit_ranged_strength_for(f, UnitKind::Archer, 100, 3);
        assert_eq!(r.parts[1], ("Level 3: +30%".into(), 4));
        let m = combat::unit_meeting_strength_for(f, UnitKind::Spearman, 100, 0);
        assert!(m.parts.iter().all(|(l, _)| !l.starts_with("Promotion")));
    }

    #[test]
    fn xp_per_fight_type_follows_civ6() {
        // Civ 6's example: a Warrior (20) attacks a Spearman (25).
        assert_eq!(unit_fight_xp(20, 25, true, false, true), 6); // 2.5 + 2 + 1 = 5.5
        assert_eq!(unit_fight_xp(25, 20, true, false, false), 4); // 1.6 + 2 = 3.6
        // Equal melee, nobody dies: attacker 1 + 2 + 1, defender 1 + 2.
        assert_eq!(unit_fight_xp(20, 20, false, false, true), 4);
        assert_eq!(unit_fight_xp(20, 20, false, false, false), 3);
        // Ranged gives less: +1 instead of +2.
        assert_eq!(unit_fight_xp(15, 20, false, true, true), 3); // 1.33 + 1 + 1
        assert_eq!(unit_fight_xp(20, 15, false, true, false), 2); // 0.75 + 1
        // More against stronger units, capped at 8.
        assert!(
            unit_fight_xp(20, 32, false, false, true) > unit_fight_xp(20, 20, false, false, true)
        );
        assert_eq!(unit_fight_xp(5, 44, true, false, true), 8);
        // Civilians neither earn nor give XP.
        assert_eq!(unit_fight_xp(0, 20, false, false, true), 0);
        assert_eq!(unit_fight_xp(20, 0, false, false, true), 0);
        // Cities.
        assert_eq!(city_attack_xp(200, 150), 3);
        assert_eq!(city_attack_xp(20, 0), 10);
        assert_eq!(city_attack_xp(0, 0), 0);
    }

    fn xp_of(s: &crate::state::GameState, id: UnitId) -> u32 {
        s.units[&id].xp
    }

    #[test]
    fn melee_fight_gives_both_survivors_xp_and_ranged_gives_less() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(4, 3));
        let os = orders(
            0,
            vec![Order::MoveUnit {
                unit: a,
                to: hex(4, 3),
            }],
        );
        let (next, _) = resolve_units(&s, &os);
        assert_eq!(xp_of(&next, a), 4, "1 + 2 melee + 1 attacking");
        assert_eq!(xp_of(&next, d), 3, "1 + 2 melee");

        let mut s = game(&[0, 1]);
        let r = unit(&mut s, 0, UnitKind::Archer, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(5, 3));
        let os = orders(
            0,
            vec![Order::RangedAttack {
                unit: r,
                target: hex(5, 3),
            }],
        );
        let (next, _) = resolve_units(&s, &os);
        assert_eq!(xp_of(&next, r), 3, "20/15 + 1 ranged + 1 attacking");
        assert_eq!(xp_of(&next, d), 2, "15/20 + 1 ranged");
    }

    #[test]
    fn ballistics_boosts_ground_shot_experience_but_not_air_strike_experience() {
        for (kind, bonus) in [
            (UnitKind::Archer, data::BALLISTICS_XP_BONUS as u32),
            (UnitKind::Bomber, 0),
        ] {
            let mut s = game(&[0, 1]);
            // Air strikes use a temporary map unit of the aircraft's kind for the ranged fight.
            let attacker = unit(&mut s, 0, kind, hex(3, 3));
            let defender = unit(&mut s, 1, UnitKind::Spearman, hex(5, 3));
            let fight = super::super::battle::plan_fight(
                &s,
                1,
                attacker,
                Target::Unit(defender),
                FightKind::Ranged,
            );
            let xp = |state: &GameState| {
                combat_xp(state, std::slice::from_ref(&fight), &[])
                    .into_iter()
                    .find(|&(id, _)| id == attacker)
                    .expect("ranged attacker earns experience")
                    .1
            };
            let before = xp(&s);
            s.player_mut(PlayerId(0)).techs.insert(TechId::Cannonry);
            assert_eq!(xp(&s), before + bonus, "{kind:?}");
        }
    }

    #[test]
    fn attacking_a_city_gives_xp_and_the_defeating_blow_more() {
        let mut s = game(&[0, 1]);
        let r = unit(&mut s, 0, UnitKind::Archer, hex(3, 3));
        let c = city(&mut s, 1, hex(5, 3), 2);
        let shoot = orders(
            0,
            vec![Order::RangedAttack {
                unit: r,
                target: hex(5, 3),
            }],
        );
        let (next, _) = resolve_units(&s, &shoot);
        assert_eq!(xp_of(&next, r), 3);
        s.cities.get_mut(&c).unwrap().hp = 5;
        let (next, _) = resolve_units(&s, &shoot);
        assert_eq!(next.cities[&c].hp, 0);
        assert_eq!(xp_of(&next, r), 10);
        s.cities.get_mut(&c).unwrap().hp = 0;
        let (next, _) = resolve_units(&s, &shoot);
        assert_eq!(xp_of(&next, r), 0, "a defeated city gives nothing");
    }

    #[test]
    fn reaching_a_threshold_promotes_at_once_and_reports_it() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(4, 3));
        s.units.get_mut(&a).unwrap().xp = 12;
        let os = orders(
            0,
            vec![Order::MoveUnit {
                unit: a,
                to: hex(4, 3),
            }],
        );
        let (next, events) = resolve_units(&s, &os);
        assert_eq!(xp_of(&next, a), 16);
        assert_eq!(level(16), 1);
        let promoted: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::UnitPromoted { unit, level, .. } => Some((*unit, *level)),
                _ => None,
            })
            .collect();
        assert_eq!(
            promoted,
            vec![(a, 1)],
            "the defender (3 experience) stays at level 0"
        );
        assert_eq!(xp_of(&next, d), 3);
        // The next fight uses the new level.
        let b = crate::rules::battle::plan_fight(
            &next,
            1,
            a,
            crate::rules::battle::Target::Unit(d),
            FightKind::Melee,
        );
        assert!(
            b.attacker_strength
                .parts
                .iter()
                .any(|(l, v)| l == "Level 1: +10%" && *v == 2)
        );
    }

    #[test]
    fn dead_units_earn_nothing_and_killers_earn_double() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(4, 3));
        s.units.get_mut(&d).unwrap().hp = 1;
        let os = orders(
            0,
            vec![Order::MoveUnit {
                unit: a,
                to: hex(4, 3),
            }],
        );
        let (next, _) = resolve_units(&s, &os);
        assert!(!next.units.contains_key(&d));
        assert_eq!(xp_of(&next, a), 5, "2 (doubled) + 2 melee + 1 attacking");
    }

    #[test]
    fn upgrade_keeps_xp_and_level() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Phalangite, hex(3, 3));
        s.units.get_mut(&a).unwrap().xp = 46;
        s.player_mut(PlayerId(0)).gold = 500;
        s.player_mut(PlayerId(0)).techs.insert(TechId::Feudalism);
        // Phalangite→Pikeman also uses 1 Iron supply: an Iron deposit inside the border.
        s.player_mut(PlayerId(0))
            .techs
            .extend([TechId::BronzeWorking, TechId::IronWorking]);
        for h in hex(3, 3).within(1) {
            if let Some(t) = s.map.get_mut(h) {
                t.owner = Some(PlayerId(0));
            }
        }
        s.map.get_mut(hex(3, 4)).unwrap().resource = Some(crate::Resource::Iron);
        let os = orders(0, vec![Order::UpgradeUnit { unit: a }]);
        let (next, events) = resolve_units(&s, &os);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitUpgraded { .. })),
            "{events:?}"
        );
        let u = &next.units[&a];
        assert_eq!(u.kind, UnitKind::Pikeman);
        assert_eq!(u.xp, 46);
        assert_eq!(level(u.xp), 2);
    }

    #[test]
    fn xp_is_omitted_from_saves_at_zero() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let json = serde_json::to_string(&s.units[&a]).unwrap();
        assert!(!json.contains("\"xp\""));
        s.units.get_mut(&a).unwrap().xp = 12;
        let json = serde_json::to_string(&s.units[&a]).unwrap();
        assert!(json.contains("\"xp\":12"));
        let back: crate::state::Unit = serde_json::from_str(&json).unwrap();
        assert_eq!(back.xp, 12);
    }

    #[test]
    fn grant_xp_heals_on_level_up_capped_at_full_hp() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        s.units.get_mut(&a).unwrap().hp = 89;
        let mut events = Vec::new();
        grant_xp(&mut s, &[(a, threshold(1).unwrap())], &mut events);
        // 89 + 20 -> capped at 100 before the next turn starts.
        assert_eq!(s.units[&a].hp, 100);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitPromoted {
                unit,
                level: 1,
                healed: 11,
                ..
            } if *unit == a
        )));

        // Gaining XP without crossing a level threshold does not heal.
        s.units.get_mut(&a).unwrap().hp = 60;
        events.clear();
        grant_xp(&mut s, &[(a, 5)], &mut events);
        assert_eq!(s.units[&a].hp, 60);
        assert!(events.is_empty());

        // Crossing level 2 heals +20 (60 -> 80).
        let to_l2 = threshold(2).unwrap() - s.units[&a].xp;
        grant_xp(&mut s, &[(a, to_l2)], &mut events);
        assert_eq!(s.units[&a].hp, 80);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitPromoted {
                unit,
                level: 2,
                healed: 20,
                ..
            } if *unit == a
        )));

        // Uniform level-up scope: crossing level 4 (above veteran tier 3) also heals +20 HP.
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&a).unwrap().hp = 55;
        events.clear();
        let to_l4 = threshold(4).unwrap() - s.units[&a].xp;
        grant_xp(&mut s, &[(a, to_l4)], &mut events);
        assert_eq!(s.units[&a].hp, 75);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitPromoted {
                unit,
                level: 4,
                healed: 20,
                ..
            } if *unit == a
        )));

        // Aircraft ghosts share `grant_xp` and heal +20 HP on level-up as well.
        let plane = unit(&mut s, 0, UnitKind::Fighter, hex(4, 3));
        s.units.get_mut(&plane).unwrap().hp = 65;
        events.clear();
        grant_xp(&mut s, &[(plane, threshold(1).unwrap())], &mut events);
        assert_eq!(s.units[&plane].hp, 85);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitPromoted {
                unit,
                level: 1,
                healed: 20,
                ..
            } if *unit == plane
        )));
    }

    #[test]
    fn promote_unit_validates_and_persists_across_upgrade() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Phalangite, hex(3, 3));
        // Before reaching level 1, no promotion is ready.
        assert!(check_promote(&s, PlayerId(0), a, VeteranPerk::Bulwark).is_err());

        // Reach level 1 and take damage.
        s.units.get_mut(&a).unwrap().xp = threshold(1).unwrap();
        s.units.get_mut(&a).unwrap().hp = 70;
        // Wrong class or wrong tier perk is refused.
        assert!(check_promote(&s, PlayerId(0), a, VeteranPerk::Volley).is_err());
        assert!(check_promote(&s, PlayerId(0), a, VeteranPerk::Breacher).is_err());
        // Valid Tier 1 choice succeeds.
        assert!(check_promote(&s, PlayerId(0), a, VeteranPerk::Shock).is_ok());

        let os = orders(
            0,
            vec![Order::PromoteUnit {
                unit: a,
                perk: VeteranPerk::Shock,
            }],
        );
        let (mut next, events) = resolve_units(&s, &os);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitSpecialized {
                unit,
                perk: VeteranPerk::Shock,
                ..
            } if *unit == a
        )));
        assert_eq!(next.units[&a].promotions, vec![VeteranPerk::Shock]);
        // Picking a specialization does not heal (healing already happened on level-up);
        // only +10 resting field heal applies since promotion is a free action (70 -> 80).
        assert_eq!(next.units[&a].hp, 80);
        // No second tier ready yet until level 2.
        assert!(check_promote(&next, PlayerId(0), a, VeteranPerk::Breacher).is_err());

        // Upgrade carries over chosen veteran perks.
        next.player_mut(PlayerId(0)).gold = 500;
        next.player_mut(PlayerId(0)).techs.extend([
            TechId::BronzeWorking,
            TechId::IronWorking,
            TechId::Feudalism,
        ]);
        for h in hex(3, 3).within(1) {
            if let Some(t) = next.map.get_mut(h) {
                t.owner = Some(PlayerId(0));
            }
        }
        next.map.get_mut(hex(3, 4)).unwrap().resource = Some(crate::Resource::Iron);
        let (upgraded, _) = resolve_units(&next, &orders(0, vec![Order::UpgradeUnit { unit: a }]));
        assert_eq!(upgraded.units[&a].kind, UnitKind::Pikeman);
        assert_eq!(upgraded.units[&a].promotions, vec![VeteranPerk::Shock]);
    }

    #[test]
    fn veteran_perks_apply_in_combat_forecast_movement_and_healing() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(3, 4));
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&a).unwrap().promotions = vec![
            VeteranPerk::Shock,
            VeteranPerk::Breacher,
            VeteranPerk::Vanguard,
        ];
        s.units.get_mut(&d).unwrap().xp = threshold(1).unwrap();
        s.units.get_mut(&d).unwrap().promotions = vec![VeteranPerk::Bulwark];

        // Vanguard adds +1 movement to unit_moves_of and UnitView::max_moves.
        assert_eq!(s.unit_moves_of(&s.units[&a]), 3);
        let view = crate::view::player_view(&s, PlayerId(0));
        let av = view.units.iter().find(|u| u.id == a).unwrap();
        assert_eq!(av.max_moves, 3);
        assert_eq!(av.promotions, s.units[&a].promotions);
        assert_eq!(av.promotion_choices, None);

        // Forecast and battle resolution both include Shock (+15%) and Bulwark (+15%).
        let f = crate::forecast::forecast_attack_mode(
            &view,
            a,
            hex(3, 4),
            crate::forecast::AttackMode::Melee,
        )
        .expect("forecast");
        assert!(
            f.attacker_strength
                .parts
                .iter()
                .any(|(l, v)| l == "Shock (+15%)" && *v == 3),
            "{:?}",
            f.attacker_strength.parts
        );
        assert!(
            f.defender_strength
                .parts
                .iter()
                .any(|(l, v)| l == "Bulwark (+15%)" && *v == 3),
            "{:?}",
            f.defender_strength.parts
        );

        let fight = super::super::battle::plan_fight(&s, 0, a, Target::Unit(d), FightKind::Melee);
        assert_eq!(fight.attacker_strength.total, f.attacker_strength.total);
        assert_eq!(fight.defender_strength.total, f.defender_strength.total);

        // Stalwart adds +10 rest healing in open land.
        s.units.get_mut(&a).unwrap().promotions = vec![VeteranPerk::Stalwart];
        let heal = super::super::units::resting_heal(&s, &s.units[&a]);
        assert!(heal.parts.iter().any(|(l, v)| l == "Stalwart" && *v == 10));
    }

    #[test]
    fn promote_unit_is_free_action_and_stacks_with_move_and_vanguard() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 3));
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&a).unwrap().hp = 75;
        s.units.get_mut(&a).unwrap().promotions =
            vec![VeteranPerk::Bulwark, VeteranPerk::HoldTheLine];

        // Promote to Vanguard (+1 move) AND move 3 tiles in the same turn.
        let dest = hex(5, 3);
        let os_vec = vec![
            Order::PromoteUnit {
                unit: a,
                perk: VeteranPerk::Vanguard,
            },
            Order::MoveUnit { unit: a, to: dest },
        ];
        assert!(
            crate::rules::validate_orders(&s, PlayerId(0), &os_vec).is_empty(),
            "PromoteUnit + MoveUnit must both validate on the same turn"
        );
        let (next, events) = resolve_units(&s, &orders(0, os_vec));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitSpecialized {
                unit,
                perk: VeteranPerk::Vanguard,
                ..
            } if *unit == a
        )));
        assert_eq!(next.units[&a].hp, 75);
        assert_eq!(
            next.units[&a].pos, dest,
            "Vanguard +1 move applies immediately"
        );

        // Duplicate PromoteUnit for the same unit in one turn is refused.
        let mut s2 = game(&[0, 1]);
        let b = unit(&mut s2, 0, UnitKind::Spearman, hex(2, 3));
        s2.units.get_mut(&b).unwrap().xp = threshold(2).unwrap();
        s2.units.get_mut(&b).unwrap().fortify = 2;
        s2.units.get_mut(&b).unwrap().standing_order = Some(StandingOrder::Sleep);
        let dup = vec![
            Order::PromoteUnit {
                unit: b,
                perk: VeteranPerk::Bulwark,
            },
            Order::PromoteUnit {
                unit: b,
                perk: VeteranPerk::Shock,
            },
        ];
        let errs = crate::rules::validate_orders(&s2, PlayerId(0), &dup);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].index, 1);

        // Promoting alone does not clear fortify (2 + 3 resting fortify = 5) or standing orders.
        let (after_p, _) = resolve_units(&s2, &orders(0, vec![dup[0].clone()]));
        assert_eq!(after_p.units[&b].promotions, vec![VeteranPerk::Bulwark]);
        assert_eq!(after_p.units[&b].fortify, 5);
        assert_eq!(after_p.units[&b].standing_order, Some(StandingOrder::Sleep));
    }

    #[test]
    fn promote_and_heal_validation_matches_resolution() {
        // Because promotion healing already applied on level-up before the turn started,
        // a still-wounded 90-HP veteran queuing PromoteUnit + Heal is valid at both validation
        // and resolution (never fails with "already at full health").
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        s.units.get_mut(&a).unwrap().xp = threshold(1).unwrap();
        s.units.get_mut(&a).unwrap().hp = 90;
        let os_vec = vec![
            Order::PromoteUnit {
                unit: a,
                perk: VeteranPerk::Bulwark,
            },
            Order::SleepUnit {
                unit: a,
                until_healed: true,
            },
        ];
        assert!(
            crate::rules::validate_orders(&s, PlayerId(0), &os_vec).is_empty(),
            "PromoteUnit + Heal must validate for a wounded unit"
        );
        let (next, events) = resolve_units(&s, &orders(0, os_vec));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. })),
            "unexpected OrderFailed: {events:?}"
        );
        assert_eq!(next.units[&a].promotions, vec![VeteranPerk::Bulwark]);
        assert_eq!(next.units[&a].hp, 100);
    }

    #[test]
    fn projected_promotion_forecast_matches_same_turn_attack_resolution() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(4, 3));
        s.units.get_mut(&a).unwrap().xp = threshold(1).unwrap();
        s.units.get_mut(&a).unwrap().hp = 70;

        let mut view = crate::view::player_view(&s, PlayerId(0));
        crate::forecast::project_promotions_on_view(
            &mut view,
            &[crate::forecast::PendingPromotion {
                unit: a,
                perk: VeteranPerk::Shock,
            }],
        );
        let single = crate::forecast::forecast_attack_mode(
            &view,
            a,
            hex(4, 3),
            crate::forecast::AttackMode::Melee,
        )
        .expect("single forecast");
        assert_eq!(single.attacker_hp, 70);
        assert!(
            single
                .attacker_strength
                .parts
                .iter()
                .any(|(l, _)| l == "Shock (+15%)")
        );

        let combined = crate::forecast::forecast_combined_attack(
            &view,
            hex(4, 3),
            &[crate::forecast::CombinedAttackInput {
                unit: a,
                kind: crate::forecast::CombinedAttackKind::Melee,
                path: Vec::new(),
            }],
        )
        .expect("combined forecast");
        assert_eq!(
            combined.attacks[0].damage_to_defender,
            single.expected_damage_to_defender
        );

        // Actual turn resolution with PromoteUnit + MoveUnit matches forecast damage exactly.
        let (next, _) = resolve_units(
            &s,
            &orders(
                0,
                vec![
                    Order::PromoteUnit {
                        unit: a,
                        perk: VeteranPerk::Shock,
                    },
                    Order::MoveUnit {
                        unit: a,
                        to: hex(4, 3),
                    },
                ],
            ),
        );
        assert_eq!(100 - next.units[&d].hp, single.expected_damage_to_defender);
        assert_eq!(70 - next.units[&a].hp, single.expected_damage_to_attacker);
    }

    #[test]
    fn projected_movement_perk_lets_two_move_unit_join_three_step_combined_charge() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 3));
        let archer = unit(&mut s, 0, UnitKind::Archer, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Spearman, hex(5, 3));
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&a).unwrap().promotions =
            vec![VeteranPerk::Bulwark, VeteranPerk::HoldTheLine];

        // Without projecting Vanguard, the 2-move Spearman cannot reach hex(5, 3) (3 tiles away) this turn.
        let mut view = crate::view::player_view(&s, PlayerId(0));
        assert_eq!(view.units.iter().find(|u| u.id == a).unwrap().moves_left, 2);

        // Projecting Vanguard bumps both max_moves and moves_left to 3 so the combined charge includes it.
        crate::forecast::project_promotions_on_view(
            &mut view,
            &[crate::forecast::PendingPromotion {
                unit: a,
                perk: VeteranPerk::Vanguard,
            }],
        );
        let projected_a = view.units.iter().find(|u| u.id == a).unwrap();
        assert_eq!(projected_a.max_moves, 3);
        assert_eq!(projected_a.moves_left, 3);

        let combined = crate::forecast::forecast_combined_attack(
            &view,
            hex(5, 3),
            &[
                crate::forecast::CombinedAttackInput {
                    unit: archer,
                    kind: crate::forecast::CombinedAttackKind::Ranged,
                    path: Vec::new(),
                },
                crate::forecast::CombinedAttackInput {
                    unit: a,
                    kind: crate::forecast::CombinedAttackKind::Melee,
                    path: Vec::new(),
                },
            ],
        )
        .expect("combined forecast");
        assert_eq!(combined.attacks.len(), 2);
        let total_forecast_dmg: i32 = combined.attacks.iter().map(|w| w.damage_to_defender).sum();

        // Actual turn resolution with PromoteUnit(Vanguard) + MoveUnit + RangedAttack matches exactly.
        let (next, _) = resolve_units(
            &s,
            &orders(
                0,
                vec![
                    Order::PromoteUnit {
                        unit: a,
                        perk: VeteranPerk::Vanguard,
                    },
                    Order::RangedAttack {
                        unit: archer,
                        target: hex(5, 3),
                    },
                    Order::MoveUnit {
                        unit: a,
                        to: hex(5, 3),
                    },
                ],
            ),
        );
        let actual_dmg = next.units.get(&d).map_or(100, |u| 100 - u.hp);
        assert_eq!(actual_dmg, total_forecast_dmg.min(100));
    }

    #[test]
    fn default_veteran_names_are_deterministic_and_valid_for_all_factions() {
        let kinds = [UnitKind::Spearman, UnitKind::Archer, UnitKind::Horseman];
        for faction in Faction::ALL {
            for kind in kinds {
                let first = default_veteran_name(faction, kind, UnitId(0));
                let second = default_veteran_name(faction, kind, UnitId(1));
                let repeat = default_veteran_name(faction, kind, UnitId(0));
                assert_eq!(first, repeat, "default name must be deterministic");
                assert_ne!(
                    first, second,
                    "distinct unit ids must produce distinct names"
                );
                assert_eq!(
                    sanitize_unit_name(&first).unwrap(),
                    first,
                    "generated name {first:?} must pass sanitization"
                );
                assert!(first.starts_with("1st "));
                assert!(second.starts_with("2nd "));
            }
        }
        assert!(
            default_veteran_name(Faction::Rome, UnitKind::Spearman, UnitId(10))
                .starts_with("11th ")
        );
        assert!(
            default_veteran_name(Faction::Rome, UnitKind::Spearman, UnitId(11))
                .starts_with("12th ")
        );
        assert!(
            default_veteran_name(Faction::Rome, UnitKind::Spearman, UnitId(12))
                .starts_with("13th ")
        );
        assert!(
            default_veteran_name(Faction::Rome, UnitKind::Spearman, UnitId(20))
                .starts_with("21st ")
        );
    }

    #[test]
    fn tier_3_promotion_assigns_default_name_and_survives_upgrade_and_serde() {
        let mut s = game(&[0, 1]);
        s.players[0].faction = Faction::Rome;
        s.players[0].gold = 500;
        s.players[0].techs.extend([
            TechId::BronzeWorking,
            TechId::Mathematics,
            TechId::IronWorking,
            TechId::Feudalism,
        ]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        // Own territory + Iron supply so UpgradeUnit is valid.
        for h in hex(4, 4).within(1) {
            if let Some(t) = s.map.get_mut(h) {
                t.owner = Some(PlayerId(0));
            }
        }
        s.map.get_mut(hex(4, 5)).unwrap().resource = Some(crate::Resource::Iron);
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();

        // Tier 1 & Tier 2 do not assign a name.
        let (s1, _) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::PromoteUnit {
                    unit: a,
                    perk: VeteranPerk::Bulwark,
                }],
            ),
        );
        assert_eq!(s1.units[&a].name, None);
        let (s2, _) = resolve_units(
            &s1,
            &orders(
                0,
                vec![Order::PromoteUnit {
                    unit: a,
                    perk: VeteranPerk::HoldTheLine,
                }],
            ),
        );
        assert_eq!(s2.units[&a].name, None);

        // Tier 3 assigns the deterministic default name.
        let (s3, _) = resolve_units(
            &s2,
            &orders(
                0,
                vec![Order::PromoteUnit {
                    unit: a,
                    perk: VeteranPerk::Stalwart,
                }],
            ),
        );
        let expected = default_veteran_name(Faction::Rome, UnitKind::Spearman, a);
        assert_eq!(s3.units[&a].name.as_deref(), Some(expected.as_str()));

        // Custom rename persists across UpgradeUnit and JSON round-trip.
        let (s4, _) = resolve_units(
            &s3,
            &orders(
                0,
                vec![Order::RenameUnit {
                    unit: a,
                    name: "  Iron   Cohort  ".into(),
                }],
            ),
        );
        assert_eq!(s4.units[&a].name.as_deref(), Some("Iron Cohort"));

        let (upgraded, events) =
            resolve_units(&s4, &orders(0, vec![Order::UpgradeUnit { unit: a }]));
        assert_ne!(upgraded.units[&a].kind, UnitKind::Spearman, "{events:?}");
        assert_eq!(upgraded.units[&a].name.as_deref(), Some("Iron Cohort"));

        let json = serde_json::to_string(&upgraded).unwrap();
        let reloaded: GameState = serde_json::from_str(&json).unwrap();
        assert_eq!(reloaded.units[&a].name.as_deref(), Some("Iron Cohort"));
    }

    #[test]
    fn rename_unit_validation_and_free_action_ordering() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let settler = unit(&mut s, 0, UnitKind::Settler, hex(5, 4));

        // Level 0, 1, 2 are refused.
        for xp in [0, threshold(1).unwrap(), threshold(2).unwrap()] {
            s.units.get_mut(&a).unwrap().xp = xp;
            assert!(check_rename(&s, PlayerId(0), a, "Valid Name").is_err());
        }

        // Level 3 unlocks renaming; Settler and foreign owner stay refused.
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        assert!(check_rename(&s, PlayerId(1), a, "Stolen").is_err());
        assert!(check_rename(&s, PlayerId(0), settler, "Settler Squad").is_err());

        // Sanitization rules.
        assert!(check_rename(&s, PlayerId(0), a, "   ").is_err());
        assert!(check_rename(&s, PlayerId(0), a, "Bad\nName").is_err());
        assert!(check_rename(&s, PlayerId(0), a, "Bad\tName").is_err());
        assert!(check_rename(&s, PlayerId(0), a, &"A".repeat(MAX_UNIT_NAME_CHARS + 1)).is_err());
        assert_eq!(
            check_rename(&s, PlayerId(0), a, &"A".repeat(MAX_UNIT_NAME_CHARS)).unwrap(),
            "A".repeat(MAX_UNIT_NAME_CHARS)
        );
        assert_eq!(
            check_rename(&s, PlayerId(0), a, "  The   Old   Guard ").unwrap(),
            "The Old Guard"
        );

        // Duplicate RenameUnit in one turn is refused by validate_orders.
        let dup_errors = crate::validate_orders(
            &s,
            PlayerId(0),
            &[
                Order::RenameUnit {
                    unit: a,
                    name: "First".into(),
                },
                Order::RenameUnit {
                    unit: a,
                    name: "Second".into(),
                },
            ],
        );
        assert_eq!(dup_errors.len(), 1);
        assert_eq!(dup_errors[0].index, 1);

        // PromoteUnit (tier 3) + RenameUnit + MoveUnit all validate and resolve together;
        // the custom name wins over the default tier-3 name.
        s.units.get_mut(&a).unwrap().promotions =
            vec![VeteranPerk::Bulwark, VeteranPerk::HoldTheLine];
        let combo = vec![
            Order::PromoteUnit {
                unit: a,
                perk: VeteranPerk::Stalwart,
            },
            Order::RenameUnit {
                unit: a,
                name: "Red Lions".into(),
            },
            Order::MoveUnit {
                unit: a,
                to: hex(5, 5),
            },
        ];
        assert!(crate::validate_orders(&s, PlayerId(0), &combo).is_empty());
        let (next, _) = resolve_units(&s, &orders(0, combo));
        assert_eq!(next.units[&a].name.as_deref(), Some("Red Lions"));
        assert_eq!(next.units[&a].pos, hex(5, 5));
    }

    #[test]
    fn veteran_name_respects_fog_of_war_and_reports_on_unit_destroyed() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(10, 10));
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&a).unwrap().name = Some("1st Legio".into());
        s.units.get_mut(&b).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&b).unwrap().name = Some("Hidden Guard".into());

        // Hidden enemy unit is not in P0's view, so its name is never leaked.
        let view_p0 = crate::view::player_view(&s, PlayerId(0));
        assert_eq!(
            view_p0
                .units
                .iter()
                .find(|u| u.id == a)
                .and_then(|u| u.name.as_deref()),
            Some("1st Legio")
        );
        assert!(view_p0.units.iter().all(|u| u.id != b));

        // Once b moves into sight, its veteran name becomes visible.
        s.units.get_mut(&b).unwrap().pos = hex(3, 2);
        let view_p0_seen = crate::view::player_view(&s, PlayerId(0));
        assert_eq!(
            view_p0_seen
                .units
                .iter()
                .find(|u| u.id == b)
                .and_then(|u| u.name.as_deref()),
            Some("Hidden Guard")
        );

        // Destroying a named veteran records unit_name on Event::UnitDestroyed.
        let mut events = Vec::new();
        crate::rules::battle::destroy_unit(&mut s, a, &mut events);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitDestroyed {
                unit,
                unit_name: Some(name),
                ..
            } if *unit == a && name == "1st Legio"
        )));
    }

    #[test]
    fn sanitize_unit_name_rejects_invisible_and_bidi_formatting_and_counts_scalars() {
        // Zero-width space, BOM, soft hyphen, and bidi override/isolate marks are rejected.
        assert!(sanitize_unit_name("\u{200B}").is_err());
        assert!(sanitize_unit_name("\u{FEFF}").is_err());
        assert!(sanitize_unit_name("Iron\u{AD}Guard").is_err());
        assert!(sanitize_unit_name("Guard\u{202E}txt").is_err());
        assert!(sanitize_unit_name("\u{2066}Legio\u{2069}").is_err());
        assert!(sanitize_unit_name("1st\u{061C}Legio").is_err());

        // Supplementary characters (non-BMP, 2 UTF-16 code units each) are counted by Unicode scalar value.
        let max_astral = "🛡".repeat(MAX_UNIT_NAME_CHARS);
        assert_eq!(sanitize_unit_name(&max_astral), Ok(max_astral));
        let over_astral = "🛡".repeat(MAX_UNIT_NAME_CHARS + 1);
        assert!(sanitize_unit_name(&over_astral).is_err());
    }

    #[test]
    fn invalid_first_rename_followed_by_valid_rename_matches_in_validation_and_resolution() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&a).unwrap().xp = threshold(3).unwrap();
        s.units.get_mut(&a).unwrap().promotions = vec![
            VeteranPerk::Bulwark,
            VeteranPerk::HoldTheLine,
            VeteranPerk::Stalwart,
        ];
        s.units.get_mut(&a).unwrap().name = Some("1st Legio".into());

        let batch = vec![
            Order::RenameUnit {
                unit: a,
                name: "   ".into(),
            },
            Order::RenameUnit {
                unit: a,
                name: "Iron Wolves".into(),
            },
        ];

        // Validation rejects only order 0 (invalid name) and accepts order 1.
        let errs = crate::validate_orders(&s, PlayerId(0), &batch);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].index, 0);

        // Resolution agrees: emits 1 OrderFailed for order 0 and applies order 1's valid name.
        let (next, events) = resolve_units(&s, &orders(0, batch));
        let failed: Vec<_> = events
            .iter()
            .filter(|e| matches!(e, Event::OrderFailed { .. }))
            .collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(next.units[&a].name.as_deref(), Some("Iron Wolves"));
    }
}
