//! What a unit's card says about it: its class rule, its battle record, what Siege does for it, and what its upgrade
//! gains and costs. Mirrors `app/src/unitNotes.ts` (`classRule`, `siegeNote`), `app/src/battleRecord.ts::recordLine`
//! and `app/src/ui/UnitImprovements.tsx` (`upgradeGain`, `upgradeStepBreakdown`). Parity:
//! `app/src/client.wasm.test.ts`.

use crate::pickers::unit_name;
use legatum_core::combat::{
    CLASS_BONUS_PERCENT, MOUNTED_CITY_PENALTY_PERCENT, TRIANGLE_END_ERA_TIER,
};
use legatum_core::data;
use legatum_core::kind_set::KindSet;
use legatum_core::rules::promotion::strength_bonus;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{UnitClass, UnitKind};
use serde::Serialize;

/// A unit's class and what it does in the triangle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClassRule {
    pub name: &'static str,
    pub rule: String,
}

/// What a unit's card says that needs only the view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitFacts {
    /// None for a unit with no class (Scouts, civilians).
    pub class_rule: Option<ClassRule>,
    /// "4 battles · 2 enemies destroyed"; None for a unit that has not fought.
    pub record: Option<String>,
    /// What Siege does for it; None for a unit without Siege.
    pub siege: Option<String>,
    /// What its upgrade gains; None when it has none.
    pub gain: Option<String>,
    /// What its upgrade costs, step by step.
    pub steps: Vec<CostStep>,
}

/// One part of an upgrade's cost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CostStep {
    pub label: String,
    pub amount: i32,
}

fn part(label: impl Into<String>, amount: i32) -> CostStep {
    CostStep {
        label: label.into(),
        amount,
    }
}

fn plural(n: i32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn unit_facts(view: &PlayerView, unit: &UnitView) -> UnitFacts {
    UnitFacts {
        class_rule: class_rule(unit.kind),
        record: record_line(unit),
        siege: (unit.siege || data::built_in_siege(unit.kind)).then(|| siege_note(view, unit)),
        gain: unit.upgrade_to.map(|to| upgrade_gain(view, unit, to)),
        steps: upgrade_steps(view, unit),
    }
}

fn class_name(class: UnitClass) -> &'static str {
    match class {
        UnitClass::Melee => "Melee line",
        UnitClass::Ranged => "Ranged",
        UnitClass::Mounted => "Mounted",
        UnitClass::Air => "Air",
    }
}

/// TS `classRule`.
fn class_rule(kind: UnitKind) -> Option<ClassRule> {
    let class = data::unit_class(kind)?;
    let rule = if data::unit_era_tier(kind) >= TRIANGLE_END_ERA_TIER {
        "No class bonuses for or against it.".into()
    } else {
        match class {
            UnitClass::Melee => format!(
                "Beats mounted: +{CLASS_BONUS_PERCENT}% strength against mounted units, attacking or defending."
            ),
            UnitClass::Ranged => {
                "Beats the melee line: strikes from range, and the target can't hit back.".into()
            }
            UnitClass::Mounted => format!(
                "Beats ranged: +{CLASS_BONUS_PERCENT}% strength charging ranged units. Horses have −{MOUNTED_CITY_PENALTY_PERCENT}% strength charging a city."
            ),
            UnitClass::Air => "Based in a city; strikes from the air.".into(),
        }
    };
    Some(ClassRule {
        name: class_name(class),
        rule,
    })
}

/// TS `recordLine`.
fn record_line(unit: &UnitView) -> Option<String> {
    let r = unit
        .record
        .as_ref()
        .filter(|r| r.battles > 0 || r.cities > 0)?;
    let counts = [
        (r.battles, "battle", "battles", ""),
        (r.kills, "enemy", "enemies", " destroyed"),
        (r.cities, "city", "cities", " taken"),
    ];
    let said: Vec<String> = counts
        .iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, one, many, did)| format!("{}{did}", plural(i32::from(*n), one, many)))
        .collect();
    Some(said.join(" · "))
}

/// TS `siegeNote`.
fn siege_note(view: &PlayerView, unit: &UnitView) -> String {
    if data::built_in_siege(unit.kind) {
        return format!(
            "Siege built in: full damage to Walls up to level {}.",
            data::wall_level_label(data::unit_era_tier(unit.kind))
        );
    }
    let tier = if unit.owner == view.me {
        data::siege_tier(&view.research.known.iter().copied().collect::<KindSet<_>>())
    } else {
        0
    };
    format!(
        "Siege: full damage to Walls up to level {}.",
        data::wall_level_label(tier.max(1))
    )
}

/// TS `upgradeGain`: what `unit` gains as a `to`, its level counted ("+10 Strength · +12 ranged").
fn upgrade_gain(view: &PlayerView, unit: &UnitView, to: UnitKind) -> String {
    let next = data::unit_stats_for_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(unit.owner),
        to,
    );
    let total = |n: i32| n + strength_bonus(n, unit.level);
    let mut gain = format!("{:+} Strength", total(next.strength) - total(unit.strength));
    if next.ranged > 0 {
        gain += &format!(" · {:+} ranged", total(next.ranged) - total(unit.ranged));
    } else if unit.ranged > 0 {
        gain += " · Loses its bow";
    }
    gain
}

/// TS `upgradeStepBreakdown`: the upgrade's price, one part per form on the way ("Spearman → Phalangite 80"), each
/// step's faction and technology parts folded in. Empty when the upgrade is free or has no price yet.
fn upgrade_steps(view: &PlayerView, unit: &UnitView) -> Vec<CostStep> {
    let (Some(price), Some(to)) = (&unit.upgrade_breakdown, unit.upgrade_to) else {
        return Vec::new();
    };
    if price.total <= 0 {
        return Vec::new();
    }
    const BASE: &str = "Base upgrade Gold";
    let mut groups: Vec<i32> = Vec::new();
    for (i, (label, n)) in price.parts.iter().enumerate() {
        match groups.last_mut() {
            Some(last) if i > 0 && label != BASE => *last += n,
            _ => groups.push(*n),
        }
    }
    let name = |kind| unit_name(view, unit.owner, kind);
    let steps = &unit.upgrade_steps;
    if groups.len() != steps.len() || price.parts.first().is_none_or(|p| p.0 != BASE) {
        return vec![part(
            format!("{} → {}", name(unit.kind), name(to)),
            price.total,
        )];
    }
    let from = std::iter::once(&unit.kind).chain(steps);
    from.zip(steps)
        .zip(groups)
        .map(|((from, to), n)| part(format!("{} → {}", name(*from), name(*to)), n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::{Faction, GameSetup, Hex, PlayerId, Terrain};

    /// A Spearman of the viewer's, as its view shows it.
    fn spearman() -> (PlayerView, UnitView) {
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let at = Hex::from_offset(4, 4);
        let id = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, at);
        let view = legatum_core::view::player_view(&state, PlayerId(0));
        let unit = view.units.iter().find(|u| u.id == id).unwrap().clone();
        (view, unit)
    }

    #[test]
    fn an_upgrade_price_folds_each_step() {
        let (view, mut u) = spearman();
        u.upgrade_to = Some(UnitKind::Pikeman);
        u.upgrade_steps = vec![UnitKind::Phalangite, UnitKind::Pikeman];
        let mut price = legatum_core::Breakdown::default();
        price.add("Base upgrade Gold", 80);
        price.add("Faction", -10);
        price.add("Base upgrade Gold", 100);
        u.upgrade_breakdown = Some(price.into());
        let name = |kind| unit_name(&view, u.owner, kind);
        let (a, b, c) = (
            name(UnitKind::Spearman),
            name(UnitKind::Phalangite),
            name(UnitKind::Pikeman),
        );
        assert_eq!(
            upgrade_steps(&view, &u),
            [
                part(format!("{a} → {b}"), 70),
                part(format!("{b} → {c}"), 100)
            ]
        );
    }
}
