//! Unit phases other than movement and combat: turn reset, unit orders (Sleep, Skip, Disband,
//! Upgrade, MoveUnit gotos, FoundCity/RangedAttack collection), ruins, found-city conflicts,
//! elimination, healing and fortification.

use super::battle;
use super::is_military;
use crate::bitset::BitSet;
use crate::data::{self, FORTIFY_MAX, FORTIFY_PER_TURN, UNIT_HP, UPGRADE_COST_PERCENT};
use crate::events::{Event, RuinBuy, RuinReward};
use crate::hex::Hex;
use crate::orders::Order;
use crate::path;
use crate::rng::{Rng, purpose};
use crate::state::GameState;
use crate::types::*;
use crate::view::PlayerView;
use std::collections::{BTreeMap, BTreeSet};

/// Gold ruins give.
pub const RUIN_GOLD: i32 = 40;
/// Stored science ruins give.
pub const RUIN_SCIENCE: i32 = 25;

const NO_SUCH_UNIT: &str = "No such unit of yours";

/// Orders collected in phase 1 for later phases.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitPlan {
    pub automation_paths: BTreeMap<UnitId, Vec<Hex>>,
    /// Phase 2, in player then submission order.
    pub ranged: Vec<(PlayerId, UnitId, Hex)>,
    /// Phase 4.5 (after ranged fire and movement combat), in player then submission order.
    pub pillage: Vec<(PlayerId, UnitId)>,
    /// Phase 5.
    pub found: Vec<(PlayerId, UnitId)>,
    /// Units on the map that leave after combat and elimination (`leave_disbanded`).
    pub disband: Vec<(PlayerId, UnitId)>,
    /// Attackers that must hold until War starts next turn. Surprise wars already started
    /// before orders were collected, so their attackers can move this turn.
    pub awaiting_war: BTreeSet<UnitId>,
}

impl UnitPlan {
    /// An attack on a unit, or a military move onto a city, of a team this order list declares
    /// War on waits for that War.
    fn note_attack(
        &mut self,
        state: &GameState,
        unit: UnitId,
        to: Hex,
        target: Option<UnitId>,
        declared: &BTreeSet<(TeamId, TeamId)>,
    ) {
        let u = &state.units[&unit];
        let waits = match target {
            Some(t) => !super::hostile(state, u.owner, state.units[&t].owner),
            None => {
                is_military(u.kind)
                    && state.cities.values().any(|c| {
                        c.pos == to
                            && !state.same_team(u.owner, c.owner)
                            && !super::hostile(state, u.owner, c.owner)
                            && declared.contains(&(state.team_of(u.owner), state.team_of(c.owner)))
                    })
            }
        };
        if waits {
            self.awaiting_war.insert(unit);
        }
    }
}

/// (declaring team, target team) for every valid DeclareWar order this turn.
pub(super) fn declared_wars(
    state: &GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
) -> BTreeSet<(TeamId, TeamId)> {
    let mut wars = BTreeSet::new();
    for (&player, os) in orders {
        if !os.iter().any(|o| matches!(o, Order::DeclareWar { .. })) {
            continue;
        }
        let errors = crate::diplomacy::validate_orders(state, player, os);
        for (i, o) in os.iter().enumerate() {
            if let Order::DeclareWar { against, .. } = o
                && !errors.iter().any(|e| e.index == i)
            {
                wars.insert((state.team_of(player), *against));
            }
        }
    }
    wars
}

/// The unit an explicit melee attack order on `to` targets: a foreign unit the player's team
/// sees there (military first) whose team is hostile, or is being declared War on this turn. A
/// foreign city on the tile makes the city the target, so no unit is pursued. Anything else is a
/// plain move and never pursues into combat.
fn explicit_attack_target(
    state: &GameState,
    player: PlayerId,
    kind: UnitKind,
    from: Hex,
    to: Hex,
    declared: &BTreeSet<(TeamId, TeamId)>,
    vision: &mut Option<crate::bitset::BitSet>,
) -> Option<UnitId> {
    let foreign = |owner: PlayerId| !state.same_team(player, owner);
    if !is_military(kind)
        || state
            .cities
            .values()
            .any(|c| c.pos == to && foreign(c.owner))
    {
        return None;
    }
    let target = state
        .units
        .values()
        .filter(|u| u.pos == to && foreign(u.owner))
        .filter(|u| {
            super::hostile(state, player, u.owner)
                || declared.contains(&(state.team_of(player), state.team_of(u.owner)))
        })
        .min_by_key(|u| (!is_military(u.kind), u.id))?;
    let team = state.team_of(player);
    if vision.is_none() && crate::visibility::quick_unit_sees(state, Some(from), team, to) {
        return Some(target.id);
    }
    let seen = vision.get_or_insert_with(|| crate::visibility::visible_tiles(state, team));
    state
        .map
        .index(to)
        .is_some_and(|i| seen.get(i))
        .then_some(target.id)
}

/// The unit a unit-action order is for (Move/Sleep/Skip/Found/Disband/RangedAttack/Upgrade).
pub fn order_unit(order: &Order) -> Option<UnitId> {
    match order {
        Order::SetAutomation { unit, .. }
        | Order::SetAutoFire { unit, .. }
        | Order::MoveUnit { unit, .. }
        | Order::MoveUnitPath { unit, .. }
        | Order::SleepUnit { unit, .. }
        | Order::SkipUnit { unit }
        | Order::FoundCity { unit }
        | Order::DisbandUnit { unit }
        | Order::RangedAttack { unit, .. }
        | Order::UpgradeUnit { unit }
        | Order::UpgradeSiege { unit }
        | Order::RemoveSiege { unit }
        | Order::Pillage { unit } => Some(*unit),
        _ => None,
    }
}

/// A plane leaves its hangar at once. A unit on the map is only marked: it stays for this turn's
/// combat and leaves in `leave_disbanded`, so disbanding never denies an enemy a kill or a capture.
fn order_disband(state: &mut GameState, id: UnitId) {
    if let Some(u) = state.units.get_mut(&id) {
        u.disbanding = true;
    } else {
        state.aircraft.retain(|a| a.id != id);
    }
}

fn disbanded(unit: UnitId, owner: PlayerId) -> Event {
    Event::UnitDisbanded {
        unit,
        owner,
        reason: "Disbanded by order".into(),
    }
}

/// After combat and elimination: units ordered to disband leave if their owner still has them.
/// One that was captured or turned barbarian this turn stays with its new owner.
pub(super) fn leave_disbanded(
    state: &mut GameState,
    disbands: &[(PlayerId, UnitId)],
    events: &mut Vec<Event>,
) {
    for &(player, id) in disbands {
        let Some(u) = state.units.get_mut(&id) else {
            continue;
        };
        if u.owner == player {
            state.units.remove(&id);
            events.push(disbanded(id, player));
        } else {
            u.disbanding = false;
        }
    }
}

/// Gold to upgrade a unit of this kind, if it has an upgrade.
pub fn upgrade_cost(kind: UnitKind) -> Option<i32> {
    upgrade_cost_for(Faction::India, kind)
}

pub fn upgrade_cost_for(faction: Faction, kind: UnitKind) -> Option<i32> {
    Some(step_cost_for(
        faction,
        kind,
        data::unit_stats(kind).upgrades_to?,
    ))
}

/// Gold for one upgrade step from `kind` to `to`.
fn step_cost_for(faction: Faction, kind: UnitKind, to: UnitKind) -> i32 {
    if faction == Faction::Inca {
        return 0;
    }
    // Never negative: a faction piece dearer than what it upgrades to (a Keshig is close to a
    // Cataphract's price) upgrades for nothing rather than for a refund.
    let diff =
        (data::unit_stats_for(faction, to).cost - data::unit_stats_for(faction, kind).cost).max(0);
    UPGRADE_COST_PERCENT * diff / 100
}

/// The same price breakdown is used by quotes, validation and resolution.
pub fn upgrade_price(
    state: &GameState,
    player: PlayerId,
    kind: UnitKind,
    assume_logistics: bool,
) -> Option<Breakdown> {
    let to = data::unit_stats(kind).upgrades_to?;
    Some(step_price(state, player, kind, to, assume_logistics))
}

/// The price breakdown of one step from `kind` to `to` (one of `data::upgrade_choices(kind)`).
fn step_price(
    state: &GameState,
    player: PlayerId,
    kind: UnitKind,
    to: UnitKind,
    assume_logistics: bool,
) -> Breakdown {
    let p = state.player(player);
    step_price_for(
        p.faction,
        state.setup.rule_experiments,
        assume_logistics
            || p.techs
                .contains(&data::upgrade_discount_tech(state.setup.rule_experiments)),
        kind,
        to,
    )
}

fn step_price_for(
    faction: Faction,
    rules: crate::experiments::RuleExperiments,
    has_logistics: bool,
    kind: UnitKind,
    to: UnitKind,
) -> Breakdown {
    if data::no_gold_rules(rules.faction_rules_off, faction) {
        let mut b = Breakdown::default();
        b.add("Mit'a: free upgrade", 0);
        return b;
    }
    let base = step_cost_for(Faction::India, kind, to);
    let modified = if faction == Faction::Inca {
        base
    } else {
        step_cost_for(faction, kind, to)
    };
    let mut b = Breakdown::default();
    b.add("Base upgrade Gold", base);
    b.add(
        crate::economy::own_cost_label(modified - base),
        modified - base,
    );
    if has_logistics {
        let tech = data::tech_name(data::upgrade_discount_tech(rules));
        b.add(format!("{tech} (50%)"), b.total / 2 - b.total);
    }
    b
}

/// The newest researched form and every paid step to reach it, by the default line. A unit's
/// upgrade may stop earlier for want of strategic supply (`supplied_upgrade_plan`).
pub fn upgrade_plan(
    state: &GameState,
    player: PlayerId,
    from: UnitKind,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    upgrade_plan_via(state, player, from, None)
}

/// `upgrade_plan` with the first step chosen (`via`, one of `data::upgrade_choices(from)`; None:
/// the default): a Biplane goes on to a Fighter or a Bomber, then on along that line.
pub fn upgrade_plan_via(
    state: &GameState,
    player: PlayerId,
    from: UnitKind,
    via: Option<UnitKind>,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    let p = state.player(player);
    upgrade_plan_for(p.faction, state.setup.rule_experiments, &p.techs, from, via)
}

/// State-free [`upgrade_plan_via`]: the newest researched form and every paid step along `via`
/// (`None` = default line) for `(faction, rules, techs)`. Shared with client-side
/// order projection.
pub fn upgrade_plan_for(
    faction: Faction,
    rules: crate::experiments::RuleExperiments,
    techs: &crate::kind_set::KindSet<TechId>,
    from: UnitKind,
    via: Option<UnitKind>,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    let first = match via {
        Some(choice) => data::upgrade_choices(from)
            .contains(&choice)
            .then_some(choice)?,
        None => data::unit_stats(from).upgrades_to?,
    };
    let mut next = Some(first);
    let mut steps = Vec::new();
    while let Some(to) = next {
        if data::unit_requires(rules, to).is_some_and(|tech| !techs.contains(&tech)) {
            break;
        }
        steps.push(to);
        next = data::unit_stats(to).upgrades_to;
    }
    let to = *steps.last()?;
    let price = steps_price_for(faction, rules, techs, from, &steps);
    Some((to, steps, price))
}

/// The summed price of the paid steps from `from` through `steps`.
fn steps_price_for(
    faction: Faction,
    rules: crate::experiments::RuleExperiments,
    techs: &crate::kind_set::KindSet<TechId>,
    from: UnitKind,
    steps: &[UnitKind],
) -> Breakdown {
    let has_logistics = techs.contains(&data::upgrade_discount_tech(rules));
    let mut kind = from;
    let mut price = Breakdown::default();
    for &to in steps {
        for (label, value) in step_price_for(faction, rules, has_logistics, kind, to).parts {
            price.add(label, value);
        }
        kind = to;
    }
    price
}

/// The upgrade this unit takes: the most advanced researched form of its line whose strategic
/// supply is spare, and every paid step to reach it. Only the final form uses supply, so a
/// Phalangite with Iron but no Niter stops at the Pikeman while the Musketman waits for Niter.
/// When no form can be supplied, this is the newest researched one (its shortage is the refusal).
/// `earlier` counts upgrades earlier in the same order list that use a resource.
pub fn supplied_upgrade_plan(
    state: &GameState,
    player: PlayerId,
    unit: &crate::state::Unit,
    earlier: impl Fn(crate::resources::Resource) -> i32,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    supplied_upgrade_plan_with_supply(state, player, unit, earlier, None)
}

/// State-free [`supplied_upgrade_plan`]: picks the most advanced researched form of `from`'s
/// upgrade line whose additional strategic supply is satisfied by `has_supply(to)`, falling
/// back to the newest researched form when no form can be supplied. Shared with client-side order
/// projection.
pub fn supplied_upgrade_plan_for(
    faction: Faction,
    rules: crate::experiments::RuleExperiments,
    techs: &crate::kind_set::KindSet<TechId>,
    from: UnitKind,
    has_supply: impl Fn(UnitKind) -> bool,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    let (newest, steps, price) = upgrade_plan_for(faction, rules, techs, from, None)?;
    for k in (1..=steps.len()).rev() {
        let to = steps[k - 1];
        if has_supply(to) {
            if k == steps.len() {
                return Some((newest, steps, price));
            }
            let price = steps_price_for(faction, rules, techs, from, &steps[..k]);
            return Some((to, steps[..k].to_vec(), price));
        }
    }
    Some((newest, steps, price))
}

pub(crate) fn supplied_upgrade_plan_with_supply(
    state: &GameState,
    player: PlayerId,
    unit: &crate::state::Unit,
    earlier: impl Fn(crate::resources::Resource) -> i32,
    supply: Option<&crate::resources::ViewSupply>,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    let p = state.player(player);
    supplied_upgrade_plan_for(
        p.faction,
        state.setup.rule_experiments,
        &p.techs,
        unit.kind,
        |to| crate::resources::upgrade_has_supply_with(state, player, unit, to, &earlier, supply),
    )
}

/// The next form up and its price. A refusal for want of supply names this one, not the newest
/// form the plan falls back to: a Cuirassier without Coal is told about the Cavalry and Coal, not
/// about the Tank and Machines.
pub(crate) fn next_upgrade_step(
    state: &GameState,
    player: PlayerId,
    from: UnitKind,
) -> Option<(UnitKind, Vec<UnitKind>, Breakdown)> {
    let next = *upgrade_plan(state, player, from)?.1.first()?;
    let p = state.player(player);
    let rules = state.setup.rule_experiments;
    let price = steps_price_for(p.faction, rules, &p.techs, from, &[next]);
    Some((next, vec![next], price))
}

/// When the upgrade stops short of the newest researched form for want of supply: that form
/// the resource it needs, and the first sentence of why it can't be supplied (the unit panel's
/// line under the upgrade, "Musketman needs Niter", and its tooltip).
pub fn upgrade_held_back(
    state: &GameState,
    player: PlayerId,
    unit: &crate::state::Unit,
) -> Option<(UnitKind, crate::resources::Resource, String)> {
    let plan = supplied_upgrade_plan_with_supply(state, player, unit, |_| 0, None);
    upgrade_held_back_with_supply(state, player, unit, plan.as_ref().map(|p| p.0), None)
}

pub(crate) fn upgrade_held_back_with_supply(
    state: &GameState,
    player: PlayerId,
    unit: &crate::state::Unit,
    planned_to: Option<UnitKind>,
    supply: Option<&crate::resources::ViewSupply>,
) -> Option<(UnitKind, crate::resources::Resource, String)> {
    let to = planned_to?;
    let (newest, _, _) = upgrade_plan(state, player, unit.kind)?;
    if to == newest {
        return None;
    }
    let rules = state.setup.rule_experiments;
    if rules.industry {
        // `UpgradeHeldBack` names a single raw `Resource`; when a manufactured good (`Steel`,
        // `Munitions`, or `Machines`) is the missing link, `upgrade_held_back_supply` carries the
        // direct `SupplyKind` instead of blaming a raw resource falsely.
        let mfg_blocked = crate::industry::unit_manufactured_need(newest).is_some()
            && crate::industry::upgrade_supply_check::<crate::economy::Blocked>(
                state,
                player,
                unit.id,
                unit.kind,
                unit.siege,
                newest,
                |_| 0,
                supply,
            )
            .is_some();
        if mfg_blocked {
            return None;
        }
    }
    let need = crate::resources::unit_upgrade_need_to_in(rules, unit, newest)?;
    let reason =
        crate::resources::upgrade_blocker_with_supply(state, player, unit, newest, 0, supply)?;
    Some((newest, need, supply_headline(&reason)))
}

/// Industry-aware `UpgradeHeldBack` that also surfaces Steel, Munitions, or Machines bottlenecks
/// via `SupplyKind` (e.g. "Early Tank needs Machines").
pub(crate) fn upgrade_held_back_view(
    state: &GameState,
    player: PlayerId,
    unit: &crate::state::Unit,
    planned_to: Option<UnitKind>,
    supply: Option<&crate::resources::ViewSupply>,
) -> Option<crate::view::UpgradeHeldBack> {
    let to = planned_to?;
    let (newest, _, _) = upgrade_plan(state, player, unit.kind)?;
    if to == newest {
        return None;
    }
    let rules = state.setup.rule_experiments;
    if !rules.industry {
        let (to, need, reason) =
            upgrade_held_back_with_supply(state, player, unit, planned_to, supply)?;
        return Some(crate::view::UpgradeHeldBack {
            to,
            need,
            supply_need: None,
            reason,
        });
    }
    let reason =
        crate::resources::upgrade_blocker_with_supply(state, player, unit, newest, 0, supply)?;
    let headline = supply_headline(&reason);
    let candidates = crate::industry::upgrade_supply_needs(rules, to, newest);
    let fallback_candidates = crate::industry::upgrade_supply_needs(rules, unit.kind, newest);
    let supply_kind = candidates
        .iter()
        .chain(fallback_candidates.iter())
        .copied()
        .find(|k| reason.contains(k.name()))
        .or_else(|| candidates.into_iter().next())
        .or_else(|| fallback_candidates.into_iter().next())
        .or_else(|| {
            crate::industry::unit_supply_kinds(rules, newest)
                .into_iter()
                .next()
        })?;
    let fallback_raw = supply_kind.as_resource().unwrap_or(match supply_kind {
        crate::industry::SupplyKind::Steel => crate::resources::Resource::Iron,
        crate::industry::SupplyKind::Munitions => crate::resources::Resource::Coal,
        crate::industry::SupplyKind::Machines => crate::resources::Resource::Oil,
        crate::industry::SupplyKind::Microchips => crate::resources::Resource::Silicon,
        _ => crate::resources::Resource::Iron,
    });
    Some(crate::view::UpgradeHeldBack {
        to: newest,
        need: fallback_raw,
        supply_need: Some(supply_kind),
        reason: headline,
    })
}

/// The first sentence of a supply refusal, for a tooltip line: "No Niter to spare." or "Needs 1
/// Niter: you have none yet." The fix is on the unit's build card.
fn supply_headline(reason: &str) -> String {
    let first = reason
        .split(". ")
        .next()
        .unwrap_or(reason)
        .trim_end_matches('.');
    let first = match first.split_once(" to spare:") {
        // Goods a deal promises and that don't arrive are the news: keep that part.
        Some((head, why)) if !why.contains("isn't arriving") => format!("{head} to spare"),
        _ => first.to_string(),
    };
    format!("{first}.")
}

pub(crate) fn lowercase_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

/// Whether `pos` is a valid location for `player` to upgrade a land unit (shared by validation and view previews).
pub(crate) fn upgrade_location_blocker(
    state: &GameState,
    player: PlayerId,
    pos: Hex,
) -> Option<String> {
    if crate::limited_wars::in_occupied_territory(state, player, pos) {
        return Some("units cannot upgrade in an occupied city".into());
    }
    if data::no_gold_rules(
        state.setup.rule_experiments.faction_rules_off,
        state.player(player).faction,
    ) {
        if !state.cities_of(player).any(|c| c.pos == pos) {
            return Some("Units upgrade only in your own cities.".into());
        }
    } else if state.map.get(pos).and_then(|t| t.owner) != Some(player) {
        return Some("units upgrade only in own territory".into());
    }
    None
}

/// Why this unit cannot upgrade now with `gold`, or (new kind, cost).
pub fn check_upgrade(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
) -> Result<(UnitKind, i32), String> {
    check_upgrade_with(state, player, unit, gold, |_| 0, None)
}

/// Like [`check_upgrade`], accounting for strategic supply already claimed by earlier upgrades
/// in the same order list (`earlier`) so validation picks the exact same fallback form and Gold
/// price as resolution.
pub(crate) fn check_upgrade_with(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
    earlier: impl Fn(crate::resources::Resource) -> i32,
    supply: Option<&crate::resources::ViewSupply>,
) -> Result<(UnitKind, i32), String> {
    let u = &state.units[&unit];
    let Some(first) = data::unit_stats(u.kind).upgrades_to else {
        return Err(format!("{} has no upgrade", data::unit_name(u.kind)));
    };
    if let Some(t) = data::unit_requires(state.setup.rule_experiments, first)
        && !state.player(player).techs.contains(&t)
    {
        return Err(format!(
            "upgrading to {} needs {}",
            data::unit_name(first),
            data::tech_name_in(state.setup.rule_experiments, t)
        ));
    }
    if let Some(reason) = upgrade_location_blocker(state, player, u.pos) {
        return Err(reason);
    }
    let (mut to, _, mut price) =
        supplied_upgrade_plan_with_supply(state, player, u, &earlier, supply)
            .expect("researched upgrade");
    if !crate::resources::upgrade_has_supply_with(state, player, u, to, &earlier, supply) {
        (to, _, price) = next_upgrade_step(state, player, u.kind).expect("researched upgrade");
    }
    let cost = price.total;
    if gold < cost {
        return Err(format!("upgrade costs {cost} Gold, you have {gold}"));
    }
    if let Some(reason) =
        crate::resources::upgrade_blocker_with_fn(state, player, u, to, &earlier, supply)
    {
        return Err(format!(
            "upgrading to {}: {}",
            data::unit_name(to),
            lowercase_first(&reason)
        ));
    }
    Ok((to, cost))
}

/// A heal order needs something to heal and somewhere to do it: a unit at full HP has nothing to
/// wait for, and one in closed foreign land heals nothing there and would never wake.
pub fn check_heal(state: &GameState, u: &crate::state::Unit) -> Result<(), String> {
    if u.hp >= UNIT_HP {
        return Err("already at full health: there is nothing to heal".into());
    }
    if resting_heal(state, u).total <= 0 {
        return Err("it does not heal here: closed foreign territory".into());
    }
    Ok(())
}

/// Occupation lock: the refusal when `order` would take a locked unit out of its city, disband it
/// to dodge the lock, or shoot / enable auto-fire while holding the city (`rules::occupation`).
/// Staying put, fortifying, and healing are never refused.
fn occupation_refusal(state: &GameState, u: &crate::state::Unit, order: &Order) -> Option<String> {
    match order {
        Order::RangedAttack { .. } | Order::SetAutoFire { enabled: true, .. } => {
            super::occupation::ranged_refusal(state, u)
        }
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } if *to != u.pos => {
            super::occupation::refusal(state, u)
        }
        Order::SetAutomation {
            automation: Some(_),
            ..
        }
        | Order::DisbandUnit { .. } => super::occupation::refusal(state, u),
        _ => None,
    }
}

fn check_auto_fire(state: &GameState, u: &crate::state::Unit, enabled: bool) -> Result<(), String> {
    if enabled
        && (state.unit_stats_of(u).ranged <= 0
            || state
                .city_at(u.pos)
                .is_none_or(|city| city.owner != u.owner))
    {
        return Err("automatic fire needs a ranged unit in one of your cities".into());
    }
    Ok(())
}

/// Separate lazy `order_check_view` slots for plain relations and projected surprise-war
/// relations so order-list permutations can never cross-contaminate checks (for example,
/// `SetAutomation` always reads `plain` while `MoveUnitPath` reads `at_war`).
#[derive(Default)]
pub(crate) struct OrderCheckViews {
    plain: Option<PlayerView>,
    at_war: Option<PlayerView>,
}

impl OrderCheckViews {
    fn plain(&mut self, state: &GameState, player: PlayerId) -> &PlayerView {
        self.plain
            .get_or_insert_with(|| crate::view::order_check_view(state, player))
    }

    fn at_war(
        &mut self,
        state: &GameState,
        player: PlayerId,
        at_war_now: &[TeamId],
    ) -> &PlayerView {
        if at_war_now.is_empty() {
            return self.plain(state, player);
        }
        if self.at_war.is_none() {
            let mut projected = self.plain(state, player).clone();
            crate::forecast::project_wars_on_view(&mut projected, at_war_now);
            self.at_war = Some(projected);
        }
        self.at_war.as_ref().expect("initialized above")
    }
}

/// Validation for one unit-action order. `acted` tracks units already ordered in this list,
/// `gold` the treasury left after earlier upgrades in the list, and `projected` the lazy
/// post-order state reflecting earlier accepted upgrades, Siege purchases, and disbands in list
/// order (matching `resolve_units`). `declared` holds the teams this list validly declares War on
/// (including delayed Alliance breaches), while `at_war_now` holds the surprise-war targets and
/// direct defensive allies that enter War immediately at the start of resolution.
#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_unit_order(
    state: &GameState,
    player: PlayerId,
    order: &Order,
    declared: &BTreeSet<TeamId>,
    at_war_now: &[TeamId],
    acted: &mut BTreeSet<UnitId>,
    gold: &mut i32,
    projected: &mut Option<GameState>,
    vision: &mut Option<BitSet>,
    views: &mut OrderCheckViews,
) -> Result<(), String> {
    let id = order_unit(order).expect("unit order");
    if matches!(order, Order::DisbandUnit { .. })
        && let Ok((aircraft, _)) = super::air::own_plane(state, player, id)
    {
        return if acted.insert(id) {
            let proj = projected.get_or_insert_with(|| state.clone());
            order_disband(proj, id);
            Ok(())
        } else {
            Err(format!(
                "Your {} already has an order this turn (one per aircraft)",
                data::unit_name_for(state.player(player).faction, aircraft.kind)
            ))
        };
    }
    let u = state
        .units
        .get(&id)
        .filter(|u| u.owner == player)
        .ok_or_else(|| NO_SUCH_UNIT.to_string())?;
    if !acted.insert(id) {
        return Err(format!(
            "Your {} already has an order this turn (one per unit)",
            data::unit_name_for(state.player(player).faction, u.kind)
        ));
    }
    // Limited wars: the soldier that freed an ally's city may stay (`occupation::make_way`).
    let guards = is_military(u.kind) && crate::limited_wars::enabled(state);
    if let Some(city) = state
        .city_at(u.pos)
        .filter(|c| state.allied(c.owner, u.owner) && !guards)
        && !matches!(order, Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } if *to != u.pos)
    {
        return Err(format!(
            "{} is in allied city {}; it must move out this turn",
            data::unit_name_for(state.made_by(u), u.kind),
            city.name
        ));
    }
    if let Some(reason) = occupation_refusal(state, u, order) {
        return Err(reason);
    }
    match order {
        Order::MoveUnitPath { to, path, .. } => {
            let path_view = views.at_war(state, player, at_war_now);
            check_declared_path(path_view, u.kind, u.pos, *to, path, |team| {
                declared.contains(&team)
            })?;
            allied_city_destination(path_view, player, *to)?;
            super::occupation::relief_blocker(state, id, *to, false).map_or(Ok(()), Err)
        }
        Order::SetAutomation {
            automation,
            path,
            stop_reason,
            ..
        } => {
            let plain = views.plain(state, player);
            check_automation(plain, id, *automation, path, *stop_reason)
        }
        Order::SetAutoFire { enabled, .. } => check_auto_fire(state, u, *enabled),
        Order::MoveUnit { to, .. } => {
            let plain_result = check_known_move(views.plain(state, player), u.kind, u.pos, *to);
            plain_result.or_else(|err| {
                if declared.is_empty() {
                    return Err(err);
                }
                // Check the route with the borders that apply when War starts: projected
                // surprise-war entrants plus any delayed declarations (e.g. Alliance breach).
                let projected = views.at_war(state, player, at_war_now);
                let mut extra_declared = None;
                let check_view = if declared.iter().all(|t| at_war_now.contains(t)) {
                    projected
                } else {
                    extra_declared.insert(with_declarations(projected, |team| {
                        declared.contains(&team)
                    }))
                };
                check_known_move(check_view, u.kind, u.pos, *to)
                    .map_err(|_| shelter_notice(check_view, *to).map_or(err, String::from))
            })?;
            allied_city_destination(views.plain(state, player), player, *to)?;
            super::occupation::relief_blocker(state, id, *to, false).map_or(Ok(()), Err)
        }
        Order::FoundCity { .. }
            if u.kind != UnitKind::Settler
                && !(state.player(player).faction == Faction::Rome
                    && data::unit_class(u.kind) == Some(UnitClass::Melee)
                    && !state
                        .setup
                        .rule_experiments
                        .rule_off(crate::experiments::FactionRule::RomeVeteranCities)) =>
        {
            Err(if state.player(player).faction == Faction::Rome {
                "Only Settlers or Roman melee veterans found cities"
            } else {
                "Only Settlers found cities"
            }
            .into())
        }
        Order::FoundCity { .. } => super::cities::check_found_city(state, id),
        Order::RangedAttack { target, .. } => {
            match battle::ranged_target(state, player, id, *target, vision) {
                Ok(_) => Ok(()),
                // Rules 141: an empty barbarian camp in reach can be shot to pieces.
                Err(_) if battle::ranged_camp(state, player, id, *target, vision).is_some() => {
                    Ok(())
                }
                Err(reason) => Err(reason),
            }
        }
        Order::SleepUnit {
            until_healed: true, ..
        } => check_heal(state, u),
        Order::DisbandUnit { .. } => {
            let proj = projected.get_or_insert_with(|| state.clone());
            order_disband(proj, id);
            Ok(())
        }
        Order::UpgradeUnit { .. } => {
            let cur = projected.as_ref().unwrap_or(state);
            let (to, cost) = check_upgrade_with(
                cur,
                player,
                id,
                *gold,
                |_| 0,
                crate::resources::ViewSupply::planning(cur, player).as_ref(),
            )?;
            *gold -= cost;
            let proj = projected.get_or_insert_with(|| state.clone());
            proj.player_mut(player).gold = *gold;
            if let Some(u) = proj.units.get_mut(&id) {
                u.kind = to;
                if data::built_in_siege(to) {
                    u.siege = false;
                }
            }
            Ok(())
        }
        Order::UpgradeSiege { .. } => {
            let cur = projected.as_ref().unwrap_or(state);
            let price = super::siege::check_with_supply(
                cur,
                player,
                id,
                *gold,
                0,
                crate::resources::ViewSupply::planning(cur, player).as_ref(),
            )?;
            *gold -= price.total;
            let proj = projected.get_or_insert_with(|| state.clone());
            proj.player_mut(player).gold = *gold;
            if let Some(u) = proj.units.get_mut(&id) {
                u.siege = true;
            }
            Ok(())
        }
        Order::RemoveSiege { .. } => {
            super::siege::check_remove(state, player, u)?;
            let proj = projected.get_or_insert_with(|| state.clone());
            if let Some(u) = proj.units.get_mut(&id) {
                u.siege = false;
            }
            Ok(())
        }
        Order::Pillage { .. } => match pillage_blocker(state, player, u) {
            Some(reason) => Err(reason),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

pub(super) fn pillage_capable(kind: UnitKind) -> bool {
    is_military(kind) && kind != UnitKind::Scout
}

/// Why `u` cannot pillage the tile it stands on, or `None` when it can.
pub fn pillage_blocker(
    state: &GameState,
    player: PlayerId,
    u: &crate::state::Unit,
) -> Option<String> {
    if !pillage_capable(u.kind) {
        return Some("only land military units (not Scouts) can pillage".into());
    }
    if let Some(reason) = super::occupation::refusal(state, u) {
        return Some(reason);
    }
    let Some(t) = state.map.get(u.pos) else {
        return Some("tile is off the map".into());
    };
    if state.cities.values().any(|c| c.pos == u.pos) {
        return Some("cannot pillage a city centre".into());
    }
    let Some(tile_owner) = t.owner else {
        return Some("tile is not owned by an empire at War with you".into());
    };
    if !super::hostile(state, player, tile_owner) {
        return Some("you must be at War with the tile's owner to pillage".into());
    }
    if player.is_barbarian() && super::barbarians::spares(state, tile_owner) {
        return Some("barbarians don't attack the Celts".into());
    }
    if !t.improved {
        return Some("there is no improvement on this tile".into());
    }
    let Some(improvement) = crate::improvements::tile_kind(state, t) else {
        return Some("there is no improvement on this tile".into());
    };
    if improvement == ImprovementKind::Aquaculture {
        return Some("aquaculture cannot be pillaged".into());
    }
    if improvement == ImprovementKind::FishingBoats {
        return Some("fishing boats cannot be pillaged".into());
    }
    if t.pillaged {
        return Some("this improvement is already pillaged".into());
    }
    None
}

/// Preview of what pillaging `u`'s current tile would yield, when legal.
pub fn pillage_preview(
    state: &GameState,
    player: PlayerId,
    u: &crate::state::Unit,
) -> Option<crate::view::PillagePreview> {
    if pillage_blocker(state, player, u).is_some() {
        return None;
    }
    let tile = state.map.get(u.pos)?;
    let improvement = crate::improvements::tile_kind(state, tile)?;
    let era = crate::eras::current_era(&state.player(player).techs);
    let (heal, gold) = raider_pillage_payout(state, player, improvement, era);
    let food = pillage_food(state, player, u.pos, improvement, era);
    Some(crate::view::PillagePreview {
        improvement,
        heal,
        gold,
        food,
    })
}

/// Heal and Gold a non-barbarian `player` gets for pillaging `improvement`: factions that
/// never use Gold get none. Shared by the preview and resolution so the two cannot drift.
fn raider_pillage_payout(
    state: &GameState,
    player: PlayerId,
    improvement: crate::types::ImprovementKind,
    era: u8,
) -> (i32, i32) {
    let (heal, gold) = crate::improvements::pillage_payout(improvement, era);
    let no_gold = data::no_gold_rules(
        state.setup.rule_experiments.faction_rules_off,
        state.player(player).faction,
    );
    (heal, if no_gold { 0 } else { gold })
}

/// A Gold improvement's pillage payout as Food for an empire with no Gold (the Inca, rules 144),
/// into its city nearest the tile. Shared by the preview and resolution.
fn pillage_food(
    state: &GameState,
    player: PlayerId,
    at: Hex,
    improvement: crate::types::ImprovementKind,
    era: u8,
) -> Option<crate::events::FoodReward> {
    let gold = crate::improvements::pillage_payout(improvement, era).1;
    super::gold_as_food_target(state, player, at, gold)
}

/// Phase 4.5 (after ranged fire and movement combat): surviving raiders pillage their tile.
pub fn resolve_pillage(
    state: &mut GameState,
    pillage: &[(PlayerId, UnitId)],
    events: &mut Vec<Event>,
) {
    for &(player, unit_id) in pillage {
        let Some(u) = state.units.get(&unit_id).filter(|u| u.owner == player) else {
            // Destroyed in ranged fire or movement combat before pillaging.
            continue;
        };
        if let Some(reason) = pillage_blocker(state, player, u) {
            events.push(Event::OrderFailed {
                player,
                reason: format!("Unit {} could not pillage: {reason}", unit_id.0),
            });
            continue;
        }
        let pos = u.pos;
        let unit_kind = u.kind;
        let tile = state.map.get(pos).expect("validated tile");
        let owner = tile.owner.expect("validated owner");
        let city = tile.city;
        let improvement =
            crate::improvements::tile_kind(state, tile).expect("validated improvement");
        // Barbarians carry plunder home at the tile owner's era: every improvement pays it.
        let barbarian = player.is_barbarian();
        let era =
            crate::eras::current_era(&state.player(if barbarian { owner } else { player }).techs);
        let (heal_amount, gold_amount) = if barbarian {
            let heal = crate::improvements::pillage_payout(improvement, era).0;
            (
                heal,
                crate::improvements::PILLAGE_GOLD_PER_ERA * (i32::from(era) + 1),
            )
        } else {
            raider_pillage_payout(state, player, improvement, era)
        };
        let healed = if heal_amount > 0 {
            let u = state.units.get_mut(&unit_id).expect("unit");
            let before = u.hp;
            u.hp = (u.hp + heal_amount).min(UNIT_HP);
            u.hp - before
        } else {
            0
        };
        let food = if barbarian {
            None
        } else {
            pillage_food(state, player, pos, improvement, era)
        };
        if let Some(f) = food {
            super::credit_food_reward(state, f);
        }
        if barbarian {
            super::barbarians::add_plunder(state, unit_id, pos, gold_amount);
        } else if gold_amount > 0 {
            let before = state.player(player).gold;
            state.player_mut(player).gold = crate::validation::credit_gold(before, gold_amount);
        }
        state.map.get_mut(pos).expect("tile").pillaged = true;
        events.push(Event::TilePillaged {
            raider: player,
            unit: unit_id,
            unit_kind,
            owner,
            city,
            at: pos,
            improvement,
            gold: gold_amount,
            healed,
            food,
        });
    }
}

fn allied_city_destination(view: &PlayerView, player: PlayerId, to: Hex) -> Result<(), String> {
    if let Some(city) = view.cities.iter().find(|city| city.pos == to)
        && !view.same_team(player, city.owner)
        && view.allied(player, city.owner)
    {
        return Err(format!(
            "Allied units can pass through {} but can't stop there.",
            city.name
        ));
    }
    Ok(())
}

fn with_declarations(view: &PlayerView, declares: impl Fn(TeamId) -> bool) -> PlayerView {
    let mut at_war = view.clone();
    for r in &mut at_war.diplomacy.relations {
        if (r.a == view.team && declares(r.b)) || (r.b == view.team && declares(r.a)) {
            r.state = crate::diplomacy::RelationState::War;
        }
    }
    at_war
}

fn check_declared_path(
    view: &PlayerView,
    kind: UnitKind,
    from: Hex,
    to: Hex,
    path: &[Hex],
    declares: impl Fn(TeamId) -> bool,
) -> Result<(), String> {
    // A confirmed peak attack needs the same hostility as a direct attack.
    // Do not change border or path validation for unrelated destinations.
    if view
        .tile(to)
        .is_some_and(|t| t.terrain == Some(Terrain::Mountains))
        && view
            .units
            .iter()
            .any(|u| u.pos == to && !u.owner.is_barbarian() && declares(view.team_of(u.owner)))
    {
        return check_known_path(&with_declarations(view, declares), kind, from, to, path);
    }
    check_known_path(view, kind, from, to, path)
}

fn check_known_path(
    view: &PlayerView,
    kind: UnitKind,
    from: Hex,
    to: Hex,
    path: &[Hex],
) -> Result<(), String> {
    if path.is_empty() || path.len() > view.tiles.len() || path.last() != Some(&to) {
        return Err("route must end at the destination".into());
    }
    let mut prev = from;
    let mut seen = BTreeSet::from([from]);
    for &h in path {
        if prev.distance(h) != 1 || !seen.insert(h) {
            return Err("route must step between neighbouring tiles without loops".into());
        }
        if view.tile_move_cost_for(view.me, h).is_none()
            && !(h == to && view.can_attack_peak(view.me, kind, to))
        {
            if h == to
                && let Some(reason) = shelter_notice(view, to)
            {
                return Err(reason.into());
            }
            return Err("route must use explored, passable terrain".into());
        }
        if !view.can_step_borders(view.me, kind, prev, h) {
            return Err("route crosses closed borders".into());
        }
        let enemy = |owner: PlayerId| view.at_war(view.me, owner);
        if view.faction_of(view.me) != Faction::Mongols
            && h != to
            && (view.units.iter().any(|u| u.pos == h && enemy(u.owner))
                || view.cities.iter().any(|c| c.pos == h && enemy(c.owner)))
        {
            return Err("route must not pass through a known enemy".into());
        }
        prev = h;
    }
    Ok(())
}

/// A lone Settler cannot be taken without entering its tile. A military escort
/// is still a valid attack target, so the preview must not refuse that fight.
pub fn shelter_notice(view: &PlayerView, to: Hex) -> Option<&'static str> {
    (view
        .tile(to)
        .is_some_and(|t| t.visible && t.terrain == Some(Terrain::Mountains))
        && !view.can_cross_mountains(view.me)
        && !view
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::SwissAlpinePasses)
        && view
            .units
            .iter()
            .any(|u| u.pos == to && u.kind == UnitKind::Settler && view.at_war(view.me, u.owner))
        && !view.units.iter().any(|u| u.pos == to && u.military))
    .then_some("The Settler is sheltered in the Mountains. Only Swiss units can capture it there.")
}

fn check_known_move(view: &PlayerView, kind: UnitKind, from: Hex, to: Hex) -> Result<(), String> {
    let tile = view.tile(to).ok_or("destination is off the map")?;
    if tile.terrain.is_none() {
        // An unknown destination is an exploration order, never a terrain probe.
        return Ok(());
    }
    if view.tile_move_cost_for(view.me, to).is_none() && !view.can_attack_peak(view.me, kind, to) {
        if let Some(reason) = shelter_notice(view, to) {
            return Err(reason.into());
        }
        return Err("destination is impassable".into());
    }
    // find_path uses Map only for coordinates/dimensions. Every movement cost comes
    // from PlayerView, with unknown intermediate tiles treated as potentially passable.
    if view.movement_path(view.me, kind, from, to).is_none() {
        return Err("destination cannot be reached with the current borders".into());
    }
    Ok(())
}

/// Routes must be adjacent, known, and affordable this turn. No hidden terrain probes.
fn check_automation(
    view: &PlayerView,
    id: UnitId,
    automation: Option<Automation>,
    path: &[Hex],
    stop_reason: Option<ExploreStopReason>,
) -> Result<(), String> {
    let u = view.units.iter().find(|u| u.id == id).ok_or(NO_SUCH_UNIT)?;
    if !data::can_auto_explore(u.kind) {
        return Err("only Scouts and military units can auto-explore".into());
    }
    if automation.is_some() && stop_reason.is_some() {
        return Err("stopping automation must clear its flag".into());
    }
    let mut from = u.pos;
    let mut moves = u.max_moves;
    let mut visited = BTreeSet::from([from]);
    for &to in path {
        let cost = view
            .tile(to)
            .filter(|t| t.explored)
            .and_then(|_| view.unit_step_cost_from(u, from, to));
        let Some(cost) = cost else {
            return Err("auto-explore route must use known passable terrain".into());
        };
        if from.distance(to) != 1
            || !visited.insert(to)
            || !super::movement::can_step(moves, u.max_moves, cost)
        {
            return Err(
                "auto-explore route must move one tile at a time without revisiting and fit this turn's moves".into(),
            );
        }
        // Adjacent routes must use the mover's same border/egress rule. Checking
        // can_enter alone would forbid legal steps out of newly closed territory.
        if !view.can_step_borders(u.owner, u.kind, from, to) {
            return Err("auto-explore route crosses closed borders".into());
        }
        moves = (moves - cost).max(0);
        from = to;
    }
    Ok(())
}

/// Fast-path verification of a `MoveUnitPath` directly against `GameState` without building
/// an `order_check_view`. Returns `true` only when every tile along `path` is guaranteed to pass
/// `check_known_path(order_check_view(state, player), ...)`; returns `false` on any edge case
/// (unexplored tile, closed border, hostile unit/city, or invalid path) so the caller falls back
/// to the full view check and preserves exact error strings and fog-of-war rules.
fn check_known_path_fast(
    state: &GameState,
    player: PlayerId,
    kind: UnitKind,
    from: Hex,
    to: Hex,
    path: &[Hex],
) -> bool {
    let n = state.map.len();
    if path.is_empty() || path.len() > n || path.last() != Some(&to) {
        return false;
    }
    let p = state.player(player);
    let check_enemies = p.faction != Faction::Mongols;
    let mut prev = from;
    for (step_idx, &h) in path.iter().enumerate() {
        if prev.distance(h) != 1 || h == from || path[..step_idx].contains(&h) {
            return false;
        }
        let Some(hi) = state.map.index(h) else {
            return false;
        };
        if !p.explored.get(hi) {
            return false;
        }
        let tile = &state.map.tiles[hi];
        if state.tile_move_cost_at_for(player, hi).is_none() {
            return false;
        }
        if !state.passage_allowed(player, kind, tile.owner) {
            return false;
        }
        if check_enemies && h != to {
            if state
                .units
                .values()
                .any(|u| u.pos == h && state.at_war(player, u.owner))
            {
                return false;
            }
            if state
                .cities
                .values()
                .any(|c| c.pos == h && state.at_war(player, c.owner))
            {
                return false;
            }
            if p.tile_memory
                .get(hi)
                .and_then(Option::as_ref)
                .and_then(|m| m.city.as_ref())
                .is_some_and(|c| state.at_war(player, c.owner))
            {
                return false;
            }
        }
        prev = h;
    }
    true
}

fn check_move(
    state: &GameState,
    owner: PlayerId,
    from: Hex,
    to: Hex,
    target: Option<UnitId>,
    terrain_regions: &mut [Option<path::TerrainRegions>; 2],
) -> Result<(), String> {
    if !state.map.contains(to) {
        return Err("destination is off the map".into());
    }
    let attack_peak = state
        .map
        .get(to)
        .is_some_and(|t| t.terrain == Terrain::Mountains)
        && target
            .and_then(|id| state.units.get(&id))
            .is_some_and(|u| is_military(u.kind));
    if state.tile_move_cost_for(owner, to).is_none() && !attack_peak {
        return Err("destination is impassable".into());
    }
    if from == to || (from.distance(to) == 1 && state.map.contains(from)) {
        return Ok(());
    }
    let can_embark = state.can_embark_coast(owner);
    // A combat-only endpoint must never connect regions on opposite sides of a ridge.
    if state.map.len() <= 256 || attack_peak || state.can_cross_ocean(owner) {
        let end = state.map.index(to).expect("on map");
        let reachable = path::find_path_by_index(&state.map, from, to, |_, bi| {
            if attack_peak && bi == end {
                Some(crate::data::mountain_cost(state.map.tiles[bi].is_road()))
            } else {
                state.tile_move_cost_at_for(owner, bi)
            }
        })
        .is_some();
        if !reachable {
            return Err("destination cannot be reached".into());
        }
        return Ok(());
    }
    let alpine = state.can_cross_mountains(owner);
    let regions = terrain_regions[usize::from(alpine)]
        .get_or_insert_with(|| path::TerrainRegions::for_movement(&state.map, alpine));
    if !regions.connected(&state.map, from, to, can_embark) {
        return Err("destination cannot be reached".into());
    }
    Ok(())
}

/// Start of resolution: full moves for everyone, nobody has acted yet.
pub fn reset_turn(state: &mut GameState) {
    let railways: Vec<bool> = state
        .players
        .iter()
        .map(|p| p.techs.contains(&TechId::Railways))
        .collect();
    let rules = state.setup.rule_experiments;
    for u in state.units.values_mut() {
        // Barbarians (a reserved owner outside `players`) use the neutral India stats.
        let faction = state
            .players
            .get(u.owner.0 as usize)
            .map_or(Faction::India, |p| p.faction);
        // A unit that starts its turn on a road gets extra moves (+2 with Railways, else +1);
        // Tactical simulations also use Ocean for blocked tiles. Only the Colonies
        // beta treats deep water as an embarked start.
        let bonus = if state.map.is_road(u.pos) {
            if railways.get(u.owner.0 as usize).copied().unwrap_or(false) {
                data::RAILWAY_MOVES
            } else {
                data::ROAD_MOVES
            }
        } else if state
            .map
            .get(u.pos)
            .is_some_and(|t| rules.embarked_on(t.terrain))
        {
            data::COAST_MOVES
        } else {
            0
        };
        u.moves_left = rules.unit_moves_made_by(faction, faction, u.kind)
            + bonus
            + super::promotion::movement_bonus(&u.promotions);
        u.acted = false;
        if u.automation.is_some() {
            u.goto = None;
        }
    }
}

/// Phase 1 for units, per player in id order, orders in submission order. Invalid orders emit
/// OrderFailed and are skipped. Ranged and found-city orders are collected for later phases.
pub fn apply_unit_orders(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> UnitPlan {
    let mut plan = UnitPlan::default();
    let declared = declared_wars(state, orders);
    let mut has_promote = false;
    let mut has_rename = false;
    for os in orders.values() {
        for order in os.iter() {
            match order {
                Order::PromoteUnit { .. } => has_promote = true,
                Order::RenameUnit { .. } => has_rename = true,
                _ => {}
            }
        }
    }
    // Free-action veteran promotions resolve first so perk bonuses (including +1 movement)
    // and +20 HP healing apply immediately before the unit's normal action this turn.
    if has_promote {
        for (&player, os) in orders {
            let mut promoted = BTreeSet::new();
            for order in os.iter() {
                let Order::PromoteUnit { unit: id, perk } = order else {
                    continue;
                };
                let fail = |reason: String| Event::OrderFailed { player, reason };
                if !promoted.insert(*id) {
                    events.push(fail(format!(
                        "Unit {} already had a promotion order this turn; extra order ignored",
                        id.0
                    )));
                    continue;
                }
                match super::promotion::check_promote(state, player, *id, *perk) {
                    Ok(()) if !state.units.contains_key(id) => {
                        // A based aircraft (`rules::air`): its perks, name and record live in the hangar.
                        let plane = state
                            .aircraft
                            .iter_mut()
                            .find(|a| a.id == *id)
                            .expect("validated aircraft");
                        plane.promotions.push(*perk);
                        let took_third = plane.promotions.len()
                            == usize::from(super::promotion::MAX_VETERAN_TIERS)
                            && plane.name.is_none();
                        let (kind, city) = (plane.kind, plane.city);
                        let pos = state.cities[&city].pos;
                        events.push(Event::UnitSpecialized {
                            unit: *id,
                            owner: player,
                            unit_kind: kind,
                            perk: *perk,
                            at: pos,
                        });
                        if took_third
                            && let Some((name, deed, place)) =
                                super::battle_record::earned_air_name(state, *id)
                        {
                            if let Some(a) = state.aircraft.iter_mut().find(|a| a.id == *id) {
                                a.name = Some(name.clone());
                            }
                            events.push(Event::UnitNamed {
                                unit: *id,
                                owner: player,
                                unit_kind: kind,
                                name,
                                deed,
                                place,
                                at: pos,
                            });
                        }
                    }
                    Ok(()) => {
                        let u = state.units.get_mut(id).expect("unit");
                        let kind = u.kind;
                        let pos = u.pos;
                        u.promotions.push(*perk);
                        let took_third = u.promotions.len()
                            == usize::from(super::promotion::MAX_VETERAN_TIERS)
                            && u.name.is_none();
                        u.moves_left += super::promotion::movement_bonus(&[*perk]);
                        events.push(Event::UnitSpecialized {
                            unit: *id,
                            owner: player,
                            unit_kind: kind,
                            perk: *perk,
                            at: pos,
                        });
                        if took_third
                            && let Some((name, deed, place)) =
                                super::battle_record::earned_name(state, *id)
                        {
                            state.units.get_mut(id).expect("unit").name = Some(name.clone());
                            events.push(Event::UnitNamed {
                                unit: *id,
                                owner: player,
                                unit_kind: kind,
                                name,
                                deed,
                                place,
                                at: pos,
                            });
                        }
                    }
                    Err(r) => events.push(fail(format!("Promotion of unit {} failed: {r}", id.0))),
                }
            }
        }
    }
    // Free-action veteran renames resolve right after promotions so a unit picking its 3rd perk
    // and receiving a custom name on the same turn keeps the player's chosen name.
    if has_rename {
        for (&player, os) in orders {
            let mut renamed = BTreeSet::new();
            for order in os.iter() {
                let Order::RenameUnit { unit: id, name } = order else {
                    continue;
                };
                let fail = |reason: String| Event::OrderFailed { player, reason };
                match super::promotion::check_rename(state, player, *id, name) {
                    Err(r) => events.push(fail(format!("Rename of unit {} failed: {r}", id.0))),
                    Ok(_) if !renamed.insert(*id) => {
                        events.push(fail(format!(
                            "Unit {} already had a rename order this turn; extra order ignored",
                            id.0
                        )));
                    }
                    Ok(clean) => {
                        if let Some(u) = state.units.get_mut(id) {
                            u.name = Some(clean);
                        } else if let Some(a) = state.aircraft.iter_mut().find(|a| a.id == *id) {
                            a.name = Some(clean);
                        }
                    }
                }
            }
        }
    }
    let mut terrain_regions = [None, None];
    for (&player, os) in orders {
        let mut acted = BTreeSet::new();
        let mut view = None;
        let mut checked_path = false;
        let mut vision = None;
        for order in os.iter() {
            let Some(id) = order_unit(order) else {
                if let Some(plane) = super::air::mission_plane(order)
                    && super::air::own_plane(state, player, plane).is_ok()
                {
                    acted.insert(plane);
                }
                continue;
            };
            let fail = |reason: String| Event::OrderFailed { player, reason };
            let unit = state.units.get(&id).filter(|u| u.owner == player);
            if unit.is_none()
                && !(matches!(order, Order::DisbandUnit { .. })
                    && super::air::own_plane(state, player, id).is_ok())
            {
                events.push(fail(NO_SUCH_UNIT.into()));
                continue;
            }
            if !acted.insert(id) {
                events.push(fail(format!(
                    "Unit {} already had an order this turn; extra order ignored",
                    id.0
                )));
                continue;
            }
            let Some(u) = unit else {
                if checked_path && view.is_none() {
                    view = Some(crate::view::order_check_view(state, player));
                }
                order_disband(state, id);
                events.push(disbanded(id, player));
                vision = None;
                continue;
            };
            if let Some(reason) = occupation_refusal(state, u, order) {
                events.push(fail(reason));
                continue;
            }
            let (pos, kind) = (u.pos, u.kind);
            // Every new unit order replaces its standing intent, even if it later fails.
            let u = state.units.get_mut(&id).expect("unit");
            let keep_auto_fire = matches!(order, Order::RangedAttack { .. })
                && u.standing_order == Some(StandingOrder::AutoFire);
            if !keep_auto_fire {
                u.standing_order = None;
            }
            u.attack_target = None;
            if !matches!(order, Order::SetAutomation { .. }) {
                state.units.get_mut(&id).expect("unit").automation = None;
            }
            match order {
                Order::SetAutoFire {
                    enabled, target, ..
                } => {
                    if let Err(reason) = check_auto_fire(state, &state.units[&id], *enabled) {
                        events.push(fail(reason));
                        continue;
                    }
                    let u = state.units.get_mut(&id).expect("unit");
                    u.goto = None;
                    u.path.clear();
                    u.path_stop_on_block = false;
                    u.needs_orders = false;
                    u.standing_order = enabled.then_some(StandingOrder::AutoFire);
                    if *enabled && let Some(target) = target {
                        plan.ranged.push((player, id, *target));
                    }
                }
                Order::MoveUnitPath {
                    to,
                    path,
                    stop_on_block,
                    ..
                } => {
                    checked_path = true;
                    let check = if view.is_none()
                        && check_known_path_fast(state, player, kind, pos, *to, path)
                    {
                        Ok(())
                    } else {
                        check_declared_path(
                            view.get_or_insert_with(|| {
                                crate::view::order_check_view(state, player)
                            }),
                            kind,
                            pos,
                            *to,
                            path,
                            |team| declared.contains(&(state.team_of(player), team)),
                        )
                    };
                    match check {
                        Ok(()) => {
                            let target = explicit_attack_target(
                                state,
                                player,
                                kind,
                                pos,
                                *to,
                                &declared,
                                &mut vision,
                            );
                            plan.note_attack(state, id, *to, target, &declared);
                            let u = state.units.get_mut(&id).expect("unit");
                            if u.goto != Some(*to) {
                                u.blocked_turns = 0;
                            }
                            u.goto = Some(*to);
                            u.path = path.clone();
                            u.path_stop_on_block = *stop_on_block;
                            u.needs_orders = false;
                            u.attack_target = target;
                        }
                        Err(reason) => events.push(fail(reason)),
                    }
                }
                Order::SetAutomation {
                    automation,
                    path,
                    stop_reason,
                    ..
                } => {
                    let view =
                        view.get_or_insert_with(|| crate::view::order_check_view(state, player));
                    if let Err(reason) = check_automation(view, id, *automation, path, *stop_reason)
                    {
                        events.push(fail(reason));
                        continue;
                    }
                    let u = state.units.get_mut(&id).expect("unit");
                    u.path.clear();
                    u.path_stop_on_block = false;
                    u.automation = *automation;
                    u.needs_orders = false;
                    u.goto = path.last().copied();
                    plan.automation_paths.insert(id, path.clone());
                    if let Some(reason) = stop_reason {
                        events.push(Event::AutomationStopped {
                            unit: id,
                            owner: player,
                            at: pos,
                            reason: *reason,
                        });
                    }
                }
                Order::MoveUnit { to, .. } => {
                    let target = explicit_attack_target(
                        state,
                        player,
                        kind,
                        pos,
                        *to,
                        &declared,
                        &mut vision,
                    );
                    match check_move(state, player, pos, *to, target, &mut terrain_regions) {
                        Ok(()) => {
                            plan.note_attack(state, id, *to, target, &declared);
                            let u = state.units.get_mut(&id).expect("unit");
                            u.attack_target = target;
                            // Re-confirming the same destination keeps counting blocked turns.
                            if u.goto != (*to != pos).then_some(*to) {
                                u.blocked_turns = 0;
                            }
                            u.goto = (*to != pos).then_some(*to);
                            u.path.clear();
                            u.path_stop_on_block = false;
                            u.needs_orders = false;
                        }
                        // The true obstruction may still be hidden. Do not reveal its terrain
                        // or connectivity in a client-facing resolution event either.
                        Err(_) => events.push(fail(format!("Move of unit {} failed", id.0))),
                    }
                }
                Order::SleepUnit { .. } | Order::SkipUnit { .. } => {
                    let heal = matches!(
                        order,
                        Order::SleepUnit {
                            until_healed: true,
                            ..
                        }
                    );
                    if heal && let Err(reason) = check_heal(state, &state.units[&id]) {
                        events.push(fail(format!("Unit {} cannot heal: {reason}", id.0)));
                        continue;
                    }
                    let u = state.units.get_mut(&id).expect("unit");
                    u.goto = None;
                    u.path.clear();
                    u.path_stop_on_block = false;
                    u.needs_orders = false;
                    u.standing_order = match order {
                        Order::SleepUnit { .. } if heal => Some(StandingOrder::Heal),
                        Order::SleepUnit { .. } => Some(StandingOrder::Sleep),
                        _ => None,
                    };
                }
                Order::FoundCity { .. } => {
                    if kind == UnitKind::Settler
                        || (state.player(player).faction == Faction::Rome
                            && data::unit_class(kind) == Some(UnitClass::Melee)
                            && !state
                                .setup
                                .rule_experiments
                                .rule_off(crate::experiments::FactionRule::RomeVeteranCities))
                    {
                        state.units.get_mut(&id).expect("unit").goto = None;
                        plan.found.push((player, id));
                    } else {
                        events.push(fail(format!("Unit {} cannot found a city", id.0)));
                    }
                }
                Order::DisbandUnit { .. } => {
                    order_disband(state, id);
                    let u = state.units.get_mut(&id).expect("unit");
                    u.goto = None;
                    u.path.clear();
                    u.path_stop_on_block = false;
                    u.needs_orders = false;
                    plan.disband.push((player, id));
                }
                Order::RangedAttack { target, .. } => {
                    let u = state.units.get_mut(&id).expect("unit");
                    u.goto = None;
                    u.path.clear();
                    u.path_stop_on_block = false;
                    u.blocked_turns = 0;
                    u.needs_orders = false;
                    plan.ranged.push((player, id, *target));
                }
                Order::UpgradeSiege { .. } => {
                    let gold = state.player(player).gold;
                    match super::siege::check(state, player, id, gold, 0) {
                        Ok(price) => {
                            state.player_mut(player).gold -= price.total;
                            let u = state.units.get_mut(&id).expect("unit");
                            u.siege = true;
                            u.moves_left = 0;
                            events.push(Event::SiegeBought {
                                unit: id,
                                owner: player,
                                gold: price.total,
                            });
                        }
                        Err(r) => events.push(fail(format!("Siege for unit {} failed: {r}", id.0))),
                    }
                }
                Order::RemoveSiege { .. } => {
                    match super::siege::check_remove(state, player, &state.units[&id]) {
                        Ok(()) => {
                            let u = state.units.get_mut(&id).expect("unit");
                            u.siege = false;
                            u.moves_left = 0;
                            events.push(Event::SiegeRemoved {
                                unit: id,
                                owner: player,
                            });
                        }
                        Err(r) => events.push(fail(format!(
                            "Removing Siege from unit {} failed: {r}",
                            id.0
                        ))),
                    }
                }
                Order::Pillage { .. } => {
                    let u_ref = &state.units[&id];
                    if let Some(reason) = pillage_blocker(state, player, u_ref) {
                        events.push(fail(format!("Unit {} could not pillage: {reason}", id.0)));
                        continue;
                    }
                    let u = state.units.get_mut(&id).expect("unit");
                    u.goto = None;
                    u.path.clear();
                    u.path_stop_on_block = false;
                    u.needs_orders = false;
                    u.fortify = 0;
                    u.acted = true;
                    u.moves_left = 0;
                    plan.pillage.push((player, id));
                }
                Order::UpgradeUnit { .. } => {
                    if checked_path && view.is_none() {
                        view = Some(crate::view::order_check_view(state, player));
                    }
                    vision = None;
                    let gold = state.player(player).gold;
                    match check_upgrade(state, player, id, gold) {
                        Ok((to, cost)) => {
                            let castrum = state.player(player).faction == Faction::Rome
                                && data::unit_class(kind) == Some(UnitClass::Melee)
                                && !state
                                    .setup
                                    .rule_experiments
                                    .rule_off(crate::experiments::FactionRule::RomeCastrum)
                                && state.city_at(pos).is_some_and(|c| {
                                    c.owner == player && c.buildings.contains(&BuildingKind::Walls)
                                });
                            state.player_mut(player).gold -= cost;
                            let u = state.units.get_mut(&id).expect("unit");
                            u.kind = to;
                            u.moves_left = 0;
                            if castrum {
                                u.hp = (u.hp + 50).min(data::UNIT_HP);
                            }

                            // An Industrial or later unit has Siege built in: the bought one
                            // (and the Iron it used) goes.
                            if data::built_in_siege(to) {
                                u.siege = false;
                            }
                            events.push(Event::UnitUpgraded {
                                unit: id,
                                owner: player,
                                to,
                                gold: cost,
                            });
                        }
                        Err(r) => {
                            events.push(fail(format!("Upgrade of unit {} failed: {r}", id.0)))
                        }
                    }
                }
                _ => {}
            }
        }
    }
    plan
}

/// The fixed reward slot (0..=23) of the ruin on `pos` in the game with `seed`: Gold below 9,
/// Science 9..=17, population 18..=19, a Scout 20..=23 (each falls back to Gold).
pub fn ruin_roll(seed: u64, pos: Hex) -> i64 {
    Rng::derive(seed, &[purpose::RUINS, pos.q as u64, pos.r as u64]).range(0, 23)
}

/// Explore the ruin under `unit`; Athens also gain 20 Science.
pub fn explore_ruin(state: &mut GameState, unit: UnitId, events: &mut Vec<Event>) {
    let (owner, pos) = {
        let u = &state.units[&unit];
        (u.owner, u.pos)
    };
    // Barbarians walk past ruins; only empires explore them.
    if owner.is_barbarian() {
        return;
    }
    match state.map.get_mut(pos) {
        Some(t) if t.ruin => t.ruin = false,
        _ => return,
    }
    // The reward is fixed per ruin at map generation: it depends only on the game seed and the
    // ruin's tile, never on the turn or on which unit steps in (rules 103). It stays hidden.
    let roll = ruin_roll(state.setup.seed, pos);
    let nearest_city = crate::limited_wars::owned_cities(state, owner)
        .filter(|c| c.population < crate::validation::MAX_POPULATION)
        .min_by_key(|c| (c.pos.distance(pos), c.id))
        .map(|c| c.id);
    let scout_spawn = if roll >= 20 {
        super::cities::spawn_neighbour_tile(state, owner, pos, UnitKind::Scout)
    } else {
        None
    };
    // Redistribute the removed map reward's three slots proportionally: Gold 9,
    // Science 9, population 2, Scout 4. Fallbacks still pay Gold.
    let reward = match (roll, nearest_city, scout_spawn) {
        (9..=17, _, _) => {
            state.player_mut(owner).science_stored =
                crate::validation::add_stored(state.player(owner).science_stored, RUIN_SCIENCE);
            RuinReward::Science {
                amount: RUIN_SCIENCE,
                research: None,
            }
        }
        (18..=19, Some(c), _) => {
            let before = crate::economy::city_totals(state, &state.cities[&c]);
            let city = state.cities.get_mut(&c).expect("city");
            city.population += 1;
            let population = city.population;
            // Population is territory: the new population claims its tile at once.
            crate::rules::cities::settle_territory(state, c, events);
            let after = crate::economy::city_totals(state, &state.cities[&c]);
            RuinReward::Population {
                city: c,
                amount: 1,
                population,
                yields: Yields::new(
                    after.food - before.food,
                    after.production - before.production,
                    after.gold - before.gold,
                    after.science - before.science,
                ),
            }
        }
        (20..=23, _, Some(at)) => {
            let scout = crate::game::spawn_unit(state, owner, UnitKind::Scout, at);
            // No extra movement rounds, chained finds, free order or rest (fortification) on its
            // birth turn.
            let u = state.units.get_mut(&scout).expect("new Scout");
            u.moves_left = 0;
            u.acted = true;
            RuinReward::FreeScout { unit: scout }
        }
        _ => {
            if data::no_gold_rules(
                state.setup.rule_experiments.faction_rules_off,
                state.player(owner).faction,
            ) {
                state.player_mut(owner).science_stored =
                    crate::validation::add_stored(state.player(owner).science_stored, RUIN_SCIENCE);
                RuinReward::Science {
                    amount: RUIN_SCIENCE,
                    research: None,
                }
            } else {
                let amount = RUIN_GOLD;
                let before = state.player(owner).gold;
                let balance = crate::validation::credit_gold(before, amount);
                let affordable = state
                    .cities_of(owner)
                    .filter(|c| c.resistance == 0)
                    .filter_map(|c| {
                        let cost = crate::economy::buy_cost(state, c)?;
                        (cost > before && cost <= balance).then_some(RuinBuy {
                            city: c.id,
                            item: c.producing?,
                            cost,
                        })
                    })
                    .min_by_key(|b| (b.cost, b.city));
                state.player_mut(owner).gold = balance;
                RuinReward::Gold {
                    amount,
                    balance,
                    affordable,
                }
            }
        }
    };
    if state.player(owner).faction == Faction::Athens
        && !state
            .setup
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::AthensRuins)
    {
        state.player_mut(owner).science_stored =
            crate::validation::add_stored(state.player(owner).science_stored, 20);
    }
    state.player_mut(owner).ruins_explored += 1;
    events.push(Event::RuinExplored {
        unit,
        owner,
        at: pos,
        reward,
    });
}

/// Phase 5, first half: founders whose found-city orders are still possible, minus every order
/// with another eligible found-city order inside either founder's spacing limit (all fail, units kept).
/// Returns the founders to pass to `cities::found_city`, in id order.
pub fn found_city_candidates(
    state: &GameState,
    found: &[(PlayerId, UnitId)],
    events: &mut Vec<Event>,
) -> Vec<UnitId> {
    let mut live: BTreeMap<UnitId, (PlayerId, Hex)> = BTreeMap::new();
    for (player, id) in found {
        match state.units.get(id) {
            Some(u)
                if u.owner == *player
                    && (u.kind == UnitKind::Settler
                        || (state.player(*player).faction == Faction::Rome
                            && data::unit_class(u.kind) == Some(UnitClass::Melee))) =>
            {
                match super::cities::check_found_city(state, *id) {
                    Ok(()) => {
                        live.insert(*id, (*player, u.pos));
                    }
                    Err(reason) => events.push(Event::OrderFailed {
                        player: *player,
                        reason: format!("Unit {} could not found a city: {reason}", id.0),
                    }),
                }
            }
            _ => events.push(Event::OrderFailed {
                player: *player,
                reason: format!("Unit {} is no longer available to found a city", id.0),
            }),
        }
    }
    let mut out = Vec::new();
    for (id, (player, pos)) in &live {
        let conflict = live.iter().any(|(o, (other_player, p))| {
            o != id
                && p.distance(*pos)
                    <= state
                        .setup
                        .rule_experiments
                        .min_city_gap(state.player(*player).faction)
                        .max(
                            state
                                .setup
                                .rule_experiments
                                .min_city_gap(state.player(*other_player).faction),
                        )
        });
        if conflict {
            events.push(Event::OrderFailed {
                player: *player,
                reason: format!(
                    "Settler {} could not found a city: another settler tried to found too close this turn",
                    id.0
                ),
            });
        } else {
            out.push(*id);
        }
    }
    out
}

/// An empire with no city left is eliminated (rules 134: Settlers no longer keep it alive, since
/// every empire starts with a city). Its military units turn rebel
/// (`barbarians::raise_rebels`); its Settlers, other civilians, Scouts and any unit that could
/// not rise are removed.
pub fn check_elimination(state: &mut GameState, events: &mut Vec<Event>) {
    for i in 0..state.players.len() {
        let p = state.players[i].id;
        if !state.players[i].alive {
            continue;
        }
        // Limited wars: an empire lives while it owns a city by law, held or not.
        let fallen = if crate::limited_wars::enabled(state) {
            !state
                .cities
                .values()
                .any(|c| crate::limited_wars::legal_owner(state, c) == p)
        } else {
            state.cities_of(p).next().is_none()
        };
        if fallen {
            crate::limited_wars::release_occupations(state, p, events);
            state.player_mut(p).alive = false;
            let rebels = super::barbarians::raise_rebels(state, p).len() as u32;
            state.units.retain(|_, u| u.owner != p);
            events.push(Event::PlayerEliminated { player: p, rebels });
        }
    }
}

/// The same breakdown drives resting resolution and the owning player's forecast.
pub fn resting_heal(state: &GameState, u: &crate::state::Unit) -> Breakdown {
    if u.owner.is_barbarian() {
        return super::barbarians::resting_heal(state, u);
    }
    if !state.unit_in_open_land(u) {
        return Breakdown {
            total: 0,
            parts: vec![("Closed foreign territory".into(), 0)],
        };
    }
    let mut result = Breakdown::default();
    let home = state
        .map
        .get(u.pos)
        .is_some_and(|t| t.owner == Some(u.owner));
    result.add(
        if home { "Home territory" } else { "Field" },
        if home {
            data::HEAL_TERRITORY
        } else {
            data::HEAL_FIELD
        },
    );
    // Field repairs away from home, and replacements that reach a unit at home.
    let rules = state.setup.rule_experiments;
    let field_heal = data::field_heal_tech(rules);
    let home_heal = data::home_heal_tech(rules);
    if !home && state.player(u.owner).techs.contains(&field_heal) {
        result.add(
            data::tech_name(field_heal),
            data::REPLACEABLE_PARTS_FIELD_HEAL,
        );
    }
    if home && state.player(u.owner).techs.contains(&home_heal) {
        result.add(
            data::tech_name(home_heal),
            data::MASS_MOBILISATION_HOME_HEAL,
        );
    }
    let perk_heal = super::promotion::rest_heal_bonus(&u.promotions);
    if perk_heal > 0 {
        result.add("Stalwart", perk_heal);
    }
    if let Some(city) = state.city_at(u.pos)
        && state.same_team(u.owner, city.owner)
        && data::has_building(&city.buildings, BuildingKind::Roadworks)
        && data::is_tambos_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(city.owner).faction,
            BuildingKind::Roadworks,
        )
    {
        result.add("Tambos", data::TAMBOS_HEAL_BONUS);
    }
    if rules.campaigns
        && result.total > 0
        && state.player(u.owner).campaigns.iter().any(|g| {
            g.recovering.contains(&u.id) && g.at.distance(u.pos) <= crate::campaigns::RADIUS
        })
    {
        result.add("Campaign recovery", 5);
    }
    result
}

fn is_sleeping(u: &crate::state::Unit) -> bool {
    matches!(
        u.standing_order,
        Some(StandingOrder::Sleep | StandingOrder::Heal)
    )
}

/// Visible military units of teams at War with the sleeper, within its maximum movement radius (team sight
/// counts; remembered fog does not). The baseline is taken after unit orders, before
/// purchases and movement, then refreshed each round. It needs no saved history: re-slept or
/// loaded units accept the contacts already in that radius.
pub type SleepThreats = BTreeMap<UnitId, BTreeSet<UnitId>>;

pub(crate) fn has_sleeping_units(state: &GameState) -> bool {
    state.units.values().any(is_sleeping)
}

pub fn sleeping_threats(state: &GameState) -> SleepThreats {
    sleeping_threats_with_sight(state, None)
}

pub(crate) fn sleeping_threats_with_sight(
    state: &GameState,
    precomputed_sight: Option<&BTreeMap<TeamId, crate::bitset::BitSet>>,
) -> SleepThreats {
    let mut sleepers_by_team: BTreeMap<TeamId, Vec<&crate::state::Unit>> = BTreeMap::new();
    for u in state.units.values() {
        if is_sleeping(u) && super::occupation::lock(state, u).is_none() {
            sleepers_by_team
                .entry(state.team_of(u.owner))
                .or_default()
                .push(u);
        }
    }
    if sleepers_by_team.is_empty() {
        return SleepThreats::new();
    }
    let missing_teams: Vec<TeamId> = sleepers_by_team
        .keys()
        .copied()
        .filter(|t| precomputed_sight.is_none_or(|m| !m.contains_key(t)))
        .collect();
    let computed = if missing_teams.is_empty() {
        BTreeMap::new()
    } else {
        crate::visibility::visible_tiles_by_team(state, &missing_teams)
    };
    let military_units: Vec<(&crate::state::Unit, Option<usize>)> = state
        .units
        .values()
        .filter(|u| is_military(u.kind))
        .map(|u| (u, state.map.index(u.pos)))
        .collect();
    let mut contacts = SleepThreats::new();
    for (team, sleepers) in sleepers_by_team {
        let seen = precomputed_sight
            .and_then(|m| m.get(&team))
            .or_else(|| computed.get(&team))
            .expect("team sight computed");
        let threats: Vec<&crate::state::Unit> = military_units
            .iter()
            .filter(|&&(u, idx)| state.team_of(u.owner) != team && idx.is_some_and(|i| seen.get(i)))
            .map(|&(u, _)| u)
            .collect();
        for u in sleepers {
            let range = state.unit_moves_of(u);
            // Only armies of a team at War are threats; Peace and allied neighbours never wake,
            // and barbarians never wake a Celtic sleeper (they never attack the Celts).
            let near = threats.iter().filter(|enemy| {
                u.pos.distance(enemy.pos) <= range && super::is_threat(state, u.owner, enemy.owner)
            });
            contacts.insert(u.id, near.map(|enemy| enemy.id).collect());
        }
    }
    contacts
}

/// A sleeper wakes once per enemy that newly comes into view within its movement radius
/// (arriving in sight, approaching from farther away, or becoming hostile). Check every
/// movement round, including enemies that pass out of sight again, and after diplomacy
/// resolves.
pub fn wake_threatened_sleepers(
    state: &mut GameState,
    previous: &mut SleepThreats,
    events: &mut Vec<Event>,
) {
    wake_threatened_sleepers_with_sight(state, previous, None, events);
}

pub(crate) fn wake_threatened_sleepers_with_sight(
    state: &mut GameState,
    previous: &mut SleepThreats,
    precomputed_sight: Option<&BTreeMap<TeamId, crate::bitset::BitSet>>,
    events: &mut Vec<Event>,
) {
    let current = sleeping_threats_with_sight(state, precomputed_sight);
    let waking: Vec<_> = current
        .iter()
        .filter(|(id, contacts)| {
            previous
                .get(id)
                .is_some_and(|old| contacts.difference(old).next().is_some())
        })
        .map(|(id, _)| *id)
        .collect();
    *previous = current;
    for id in waking {
        let u = state.units.get_mut(&id).expect("sleeping unit");
        u.standing_order = None;
        u.needs_orders = true;
        events.push(Event::UnitAwakened {
            unit: id,
            owner: u.owner,
            unit_kind: u.kind,
            at: u.pos,
        });
    }
}

/// Units that neither moved nor fought heal (more in own territory) and military units
/// earn resting defense, asleep or not. This never removes idle units from the order cycle.
pub fn heal_and_fortify(state: &mut GameState) {
    let heals: BTreeMap<_, _> = state
        .units
        .values()
        .map(|u| (u.id, resting_heal(state, u).total))
        .collect();
    let closed: BTreeSet<_> = state
        .units
        .values()
        .filter(|u| !state.unit_in_open_land(u))
        .map(|u| u.id)
        .collect();
    let on_water: BTreeSet<_> = state
        .units
        .values()
        .filter(|u| state.map.get(u.pos).is_some_and(|t| !t.terrain.is_land()))
        .map(|u| u.id)
        .collect();
    for u in state.units.values_mut() {
        if closed.contains(&u.id) {
            u.fortify = 0;
            continue;
        }
        if on_water.contains(&u.id) {
            u.fortify = 0;
        }
        if u.acted {
            continue;
        }
        let heal = heals[&u.id];
        u.hp = (u.hp + heal).min(UNIT_HP);
        if is_military(u.kind) && !on_water.contains(&u.id) {
            u.fortify = (u.fortify + FORTIFY_PER_TURN).min(FORTIFY_MAX);
        }
    }
}

/// A unit on a heal order wakes the turn its HP is full (`Event::UnitHealed`), or when it can no
/// longer heal where it stands (`Event::HealStopped`, e.g. closed foreign territory). The order
/// ends, it asks for orders again and its owner's team is told. Runs right after `heal_and_fortify`.
pub fn wake_healed(state: &mut GameState, events: &mut Vec<Event>) {
    for u in state.units.values_mut() {
        if u.standing_order == Some(StandingOrder::Heal) && u.hp >= UNIT_HP {
            u.standing_order = None;
            u.needs_orders = true;
            events.push(Event::UnitHealed {
                unit: u.id,
                owner: u.owner,
                unit_kind: u.kind,
                at: u.pos,
            });
        }
    }
    wake_unhealable(state, events);
}

/// Wakes any damaged unit on a heal order that can no longer heal where it stands
/// (`resting_heal <= 0`, such as when peace or expanding borders close foreign territory).
/// Leaves ordinary `StandingOrder::Sleep` untouched.
pub fn wake_unhealable(state: &mut GameState, events: &mut Vec<Event>) {
    let blocked: Vec<_> = state
        .units
        .values()
        .filter(|u| {
            u.standing_order == Some(StandingOrder::Heal)
                && u.hp < UNIT_HP
                && resting_heal(state, u).total <= 0
        })
        .map(|u| u.id)
        .collect();
    for id in blocked {
        let u = state.units.get_mut(&id).expect("healing unit");
        u.standing_order = None;
        u.needs_orders = true;
        events.push(Event::HealStopped {
            unit: u.id,
            owner: u.owner,
            unit_kind: u.kind,
            at: u.pos,
        });
    }
}

/// Explicit stops and blocked routes need a new decision even if the scout rested.
pub fn finish_automation(state: &mut GameState, plan: &UnitPlan) {
    for id in plan.automation_paths.keys() {
        if let Some(u) = state.units.get_mut(id)
            && u.automation.is_none()
        {
            u.needs_orders = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::data::HEAL_TERRITORY;
    use crate::view::player_view;

    #[test]
    fn resting_defense_never_creates_a_standing_order_but_sleep_persists() {
        let mut s = game(&[0, 1]);
        let idle = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let skip = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let sleep_spearman = unit(&mut s, 0, UnitKind::Spearman, hex(5, 4));
        let sleep = unit(&mut s, 0, UnitKind::Settler, hex(6, 4));
        let (s, _) = resolve_units(
            &s,
            &orders(
                0,
                vec![
                    Order::SkipUnit { unit: skip },
                    Order::SleepUnit {
                        unit: sleep_spearman,
                        until_healed: false,
                    },
                    Order::SleepUnit {
                        unit: sleep,
                        until_healed: false,
                    },
                ],
            ),
        );
        let (s, _) = resolve_units(&s, &no_orders());
        for id in [idle, skip] {
            assert_eq!(s.units[&id].standing_order, None);
            assert_eq!(s.units[&id].fortify, FORTIFY_MAX);
        }
        for id in [sleep_spearman, sleep] {
            assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Sleep));
        }
        assert_eq!(s.units[&sleep_spearman].fortify, FORTIFY_MAX);
        // Skip ends the sleep and keeps the resting defense; the unit asks for orders again.
        let (s, _) = resolve_units(
            &s,
            &orders(
                0,
                vec![
                    Order::SkipUnit {
                        unit: sleep_spearman,
                    },
                    Order::MoveUnit {
                        unit: sleep,
                        to: hex(6, 5),
                    },
                ],
            ),
        );
        assert_eq!(s.units[&sleep_spearman].standing_order, None);
        assert_eq!(s.units[&sleep_spearman].fortify, FORTIFY_MAX);
        assert!(!s.units[&sleep_spearman].needs_orders);
        assert_eq!(s.units[&sleep].standing_order, None, "any order wakes");
    }

    #[test]
    fn sleep_wakes_when_enemy_moves_into_range_once_even_after_load() {
        for kind in [UnitKind::Settler, UnitKind::Spearman] {
            let mut s = game(&[0, 1]);
            let sleeper = unit(&mut s, 0, kind, hex(4, 4));
            let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(7, 4));
            let (s, _) = resolve_units(
                &s,
                &orders(
                    0,
                    vec![Order::SleepUnit {
                        unit: sleeper,
                        until_healed: false,
                    }],
                ),
            );
            assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
            let saved = serde_json::to_string(&s).unwrap();
            let restored: GameState = serde_json::from_str(&saved).unwrap();
            let (s, events) = resolve_units(
                &restored,
                &orders(
                    1,
                    vec![Order::MoveUnit {
                        unit: enemy,
                        to: hex(6, 4),
                    }],
                ),
            );
            assert_eq!(s.units[&sleeper].standing_order, None);
            assert!(s.units[&sleeper].needs_orders);
            assert!(events.contains(&Event::UnitAwakened {
                unit: sleeper,
                owner: PlayerId(0),
                unit_kind: kind,
                at: hex(4, 4),
            }));
            let (_, events) = resolve_units(&s, &no_orders());
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::UnitAwakened { .. }))
            );
        }
    }

    #[test]
    fn re_sleep_accepts_visible_enemies_until_a_new_enemy_arrives() {
        for kind in [UnitKind::Settler, UnitKind::Spearman] {
            let mut s = game(&[0, 1]);
            let sleeper = unit(&mut s, 0, kind, hex(4, 4));
            let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(7, 4));
            let new_enemy = unit(&mut s, 1, UnitKind::Spearman, hex(4, 7));
            let mut plan = orders(
                0,
                vec![Order::SleepUnit {
                    unit: sleeper,
                    until_healed: false,
                }],
            );
            plan.insert(
                PlayerId(1),
                vec![Order::MoveUnit {
                    unit: enemy,
                    to: hex(6, 4),
                }],
            );
            let (mut s, events) = resolve_units(&s, &plan);
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, Event::UnitAwakened { .. }))
                    .count(),
                1
            );
            for turn in 0..3 {
                let plan = if turn == 0 {
                    orders(
                        0,
                        vec![Order::SleepUnit {
                            unit: sleeper,
                            until_healed: false,
                        }],
                    )
                } else {
                    no_orders()
                };
                let (next, events) = resolve_units(&s, &plan);
                assert_eq!(
                    next.units[&sleeper].standing_order,
                    Some(StandingOrder::Sleep)
                );
                assert!(!next.units[&sleeper].needs_orders);
                assert!(
                    !events
                        .iter()
                        .any(|e| matches!(e, Event::UnitAwakened { .. }))
                );
                s = serde_json::from_str(&serde_json::to_string(&next).unwrap()).unwrap();
            }
            let (s, events) = resolve_units(
                &s,
                &orders(
                    1,
                    vec![Order::MoveUnit {
                        unit: new_enemy,
                        to: hex(4, 6),
                    }],
                ),
            );
            assert_eq!(s.units[&sleeper].standing_order, None);
            assert!(s.units[&sleeper].needs_orders);
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, Event::UnitAwakened { .. }))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn a_visible_enemy_approaching_into_range_wakes_sleep_once() {
        let mut s = game(&[0, 0, 1]);
        let sleeper = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        unit(&mut s, 1, UnitKind::Scout, hex(8, 4));
        let enemy = unit(&mut s, 2, UnitKind::Spearman, hex(7, 4));
        assert!(
            player_view(&s, PlayerId(0))
                .units
                .iter()
                .any(|u| u.id == enemy)
        );
        // Asleep with the enemy in sight but out of reach: nothing to report.
        let (s, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::SleepUnit {
                    unit: sleeper,
                    until_healed: false,
                }],
            ),
        );
        assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitAwakened { .. }))
        );
        // Walking up to the sleeper wakes it, once.
        let (s, events) = resolve_units(
            &s,
            &orders(
                2,
                vec![Order::MoveUnit {
                    unit: enemy,
                    to: hex(6, 4),
                }],
            ),
        );
        assert_eq!(s.units[&enemy].pos, hex(6, 4));
        assert_eq!(s.units[&sleeper].standing_order, None);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::UnitAwakened { .. }))
                .count(),
            1
        );
        // Re-sleeping beside it holds while it stays.
        let (s, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::SleepUnit {
                    unit: sleeper,
                    until_healed: false,
                }],
            ),
        );
        let (s, more) = resolve_units(&s, &no_orders());
        assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
        assert!(
            !events
                .iter()
                .chain(&more)
                .any(|e| matches!(e, Event::UnitAwakened { .. }))
        );
    }

    #[test]
    fn sleeping_with_a_visible_enemy_waits_for_it_to_leave_and_reenter_sight() {
        let mut s = game(&[0, 1]);
        let sleeper = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        let (s, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::SleepUnit {
                    unit: sleeper,
                    until_healed: false,
                }],
            ),
        );
        assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitAwakened { .. }))
        );
        let (s, events) = resolve_units(
            &s,
            &orders(
                1,
                vec![Order::MoveUnit {
                    unit: enemy,
                    to: hex(8, 4),
                }],
            ),
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitAwakened { .. }))
        );
        let (s, events) = resolve_units(
            &s,
            &orders(
                1,
                vec![Order::MoveUnit {
                    unit: enemy,
                    to: hex(6, 4),
                }],
            ),
        );
        assert_eq!(s.units[&sleeper].standing_order, None);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::UnitAwakened { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn waking_uses_current_shared_sight_and_the_sleepers_movement_radius() {
        let mut s = game(&[0, 0, 1]);
        let sleeper = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        let enemy = unit(&mut s, 2, UnitKind::Spearman, hex(7, 4));
        s.units.get_mut(&sleeper).unwrap().standing_order = Some(StandingOrder::Sleep);
        // Scout movement is 3, but its sight is 2. Explored fog is not live sight.
        for i in 0..s.map.len() {
            s.player_mut(PlayerId(0)).explored.set(i);
        }
        let mut events = Vec::new();
        let mut previous = sleeping_threats(&s);
        wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert!(events.is_empty());
        let ally = unit(&mut s, 1, UnitKind::Spearman, hex(8, 4));
        // Shared sight now reveals the enemy exactly three hexes away.
        wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert_eq!(events.len(), 1);
        assert!(s.units[&sleeper].needs_orders);
        // A Spearman's radius is only 2 even though the same enemy remains visible.
        let u = s.units.get_mut(&sleeper).unwrap();
        u.kind = UnitKind::Spearman;
        u.standing_order = Some(StandingOrder::Sleep);
        events.clear();
        wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert!(events.is_empty());
        s.units.get_mut(&enemy).unwrap().pos = hex(6, 4);
        s.units.get_mut(&enemy).unwrap().kind = UnitKind::Settler;
        s.units.get_mut(&ally).unwrap().pos = hex(5, 4);
        wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert!(
            events.is_empty(),
            "civilian enemies and friendly armies do not wake sleepers"
        );
    }

    #[test]
    fn only_armies_of_teams_at_war_wake_sleepers() {
        let mut s = game(&[0, 1]);
        let sleeper = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let army = unit(&mut s, 1, UnitKind::Spearman, hex(8, 4));
        s.units.get_mut(&sleeper).unwrap().standing_order = Some(StandingOrder::Sleep);
        s.diplomacy.as_mut().unwrap().relations[0].state = crate::diplomacy::RelationState::Peace;
        let mut previous = sleeping_threats(&s);
        s.units.get_mut(&army).unwrap().pos = hex(5, 4);
        let mut events = Vec::new();
        wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert!(events.is_empty(), "a visible army at Peace is not a threat");
        assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
        // A declaration turns the army already in range into a new threat.
        s.diplomacy.as_mut().unwrap().relations[0].state = crate::diplomacy::RelationState::War;
        wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert_eq!(events.len(), 1);
        assert!(s.units[&sleeper].needs_orders);
    }

    #[test]
    fn passing_enemy_wakes_a_sleeper_even_if_it_ends_out_of_sight() {
        let mut s = game(&[0, 1]);
        let at = Hex::new(4, 4);
        let sleeper = unit(&mut s, 0, UnitKind::Spearman, at);
        let enemy = unit(&mut s, 1, UnitKind::Scout, Hex::new(7, 1));
        s.units.get_mut(&sleeper).unwrap().standing_order = Some(StandingOrder::Sleep);
        let path = vec![Hex::new(6, 2), Hex::new(7, 2), Hex::new(8, 2)];
        let (s, events) = resolve_units(
            &s,
            &orders(
                1,
                vec![Order::MoveUnitPath {
                    unit: enemy,
                    to: Hex::new(8, 2),
                    path,
                    stop_on_block: false,
                }],
            ),
        );
        assert_eq!(s.units[&enemy].pos, Hex::new(8, 2));
        assert!(s.units[&enemy].pos.distance(at) > 2);
        assert_eq!(s.units[&sleeper].standing_order, None);
        assert!(s.units[&sleeper].needs_orders);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::UnitAwakened { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn sparta_regiments_and_scouts_rest_heal_at_the_normal_rate() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Sparta;
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let scout = unit(&mut s, 0, UnitKind::Scout, hex(4, 5));
        for id in [spearman, scout] {
            s.units.get_mut(&id).unwrap().hp = 75;
        }
        let (s, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![
                    Order::SleepUnit {
                        unit: spearman,
                        until_healed: false,
                    },
                    Order::SleepUnit {
                        unit: scout,
                        until_healed: false,
                    },
                ],
            ),
        );
        // Both stand in the field and recover at the normal rate.
        assert_eq!(s.units[&spearman].hp, 75 + data::HEAL_FIELD);
        assert_eq!(s.units[&scout].hp, 75 + data::HEAL_FIELD);
        for id in [spearman, scout] {
            assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Sleep));
        }
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. }))
        );
    }

    #[test]
    fn sleep_heals_through_saves_and_stays_asleep_at_full_hp() {
        let mut s = game(&[0, 1]);
        let id = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&id).unwrap().hp = 75;
        goto(&mut s, id, hex(8, 4));
        let (s, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::SleepUnit {
                    unit: id,
                    until_healed: false,
                }],
            ),
        );
        assert_eq!(s.units[&id].hp, 85);
        assert_eq!(s.units[&id].pos, hex(4, 4));
        assert_eq!(s.units[&id].goto, None);
        assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Sleep));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitAwakened { .. }))
        );
        let saved = serde_json::to_string(&s).unwrap();
        let restored: GameState = serde_json::from_str(&saved).unwrap();
        assert_eq!(s, restored);
        let (s, _) = resolve_units(&restored, &no_orders());
        assert_eq!(s.units[&id].hp, 95);
        let (s, events) = resolve_units(&s, &no_orders());
        let (s, more) = resolve_units(&s, &no_orders());
        assert_eq!(s.units[&id].hp, UNIT_HP);
        assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Sleep));
        assert!(!s.units[&id].needs_orders);
        assert!(
            !events
                .iter()
                .chain(&more)
                .any(|e| matches!(e, Event::UnitAwakened { .. }))
        );
    }

    #[test]
    fn combat_delays_the_healing_of_a_sleeper() {
        let mut s = game(&[0, 1]);
        let id = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let u = s.units.get_mut(&id).unwrap();
        u.hp = 95;
        u.acted = true;
        u.standing_order = Some(StandingOrder::Sleep);
        heal_and_fortify(&mut s);
        assert_eq!(s.units[&id].hp, 95);
        assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Sleep));
    }

    fn heal_order(unit: UnitId) -> Order {
        Order::SleepUnit {
            unit,
            until_healed: true,
        }
    }

    #[test]
    fn a_heal_order_rests_then_wakes_once_at_full_hp_with_a_notice() {
        let mut s = game(&[0, 1]);
        let id = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&id).unwrap().hp = 75;
        goto(&mut s, id, hex(8, 4));
        let (s, events) = resolve_units(&s, &orders(0, vec![heal_order(id)]));
        assert!(!events.iter().any(|e| matches!(e, Event::UnitHealed { .. })));
        assert_eq!(s.units[&id].hp, 85, "rests exactly like Sleep");
        assert_eq!(s.units[&id].pos, hex(4, 4));
        assert_eq!(s.units[&id].goto, None);
        assert_eq!(s.units[&id].fortify, FORTIFY_PER_TURN);
        assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Heal));
        assert!(!s.units[&id].needs_orders);
        // The order survives a save, and the unit stays out of the order cycle while it heals.
        let restored: GameState =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, restored);
        let (s, events) = resolve_units(&restored, &no_orders());
        assert_eq!(s.units[&id].hp, 95);
        assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Heal));
        assert!(!s.units[&id].needs_orders);
        assert!(!events.iter().any(|e| matches!(e, Event::UnitHealed { .. })));
        // The turn it is full, the order ends and the unit asks for orders, once.
        let (s, events) = resolve_units(&s, &no_orders());
        assert_eq!(s.units[&id].hp, UNIT_HP);
        assert_eq!(s.units[&id].standing_order, None);
        assert!(s.units[&id].needs_orders);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::UnitHealed { .. }))
                .collect::<Vec<_>>(),
            vec![&Event::UnitHealed {
                unit: id,
                owner: PlayerId(0),
                unit_kind: UnitKind::Spearman,
                at: hex(4, 4),
            }]
        );
        assert_eq!(s.units[&id].fortify, FORTIFY_MAX);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::HealStopped { .. }))
        );
        let (_, events) = resolve_units(&s, &no_orders());
        assert!(!events.iter().any(|e| matches!(e, Event::UnitHealed { .. })));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::HealStopped { .. }))
        );
    }

    #[test]
    fn a_heal_order_wakes_when_closed_borders_stop_healing_while_sleep_and_full_hp_keep_their_rules()
     {
        let mut s = game(&[0, 1]);
        // Switzerland avoids Byzantium camping and Celts attrition.
        s.player_mut(PlayerId(0)).faction = crate::Faction::Switzerland;
        s.player_mut(PlayerId(1)).faction = crate::Faction::Switzerland;
        // Put 0 and 1 at Peace so tiles owned by 1 are closed foreign territory.
        s.diplomacy = Some(crate::diplomacy::DiplomacyState::new(
            s.players.iter().map(|p| p.team),
        ));
        for pos in [hex(4, 4), hex(5, 4), hex(6, 4)] {
            s.map.get_mut(pos).unwrap().owner = Some(PlayerId(1));
        }
        let wounded = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let full = unit(&mut s, 0, UnitKind::Spearman, hex(5, 4));
        let sleeper = unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
        s.units.get_mut(&wounded).unwrap().hp = 65;
        s.units.get_mut(&wounded).unwrap().standing_order = Some(StandingOrder::Heal);
        s.units.get_mut(&wounded).unwrap().needs_orders = false;
        s.units.get_mut(&full).unwrap().hp = UNIT_HP;
        s.units.get_mut(&full).unwrap().standing_order = Some(StandingOrder::Heal);
        s.units.get_mut(&full).unwrap().needs_orders = false;
        s.units.get_mut(&sleeper).unwrap().hp = 65;
        s.units.get_mut(&sleeper).unwrap().standing_order = Some(StandingOrder::Sleep);
        s.units.get_mut(&sleeper).unwrap().needs_orders = false;

        let (s, events) = resolve_units(&s, &no_orders());
        assert_eq!(s.units[&wounded].hp, 65);
        assert_eq!(s.units[&wounded].standing_order, None);
        assert!(s.units[&wounded].needs_orders);
        assert!(events.contains(&Event::HealStopped {
            unit: wounded,
            owner: PlayerId(0),
            unit_kind: UnitKind::Spearman,
            at: hex(4, 4),
        }));
        assert!(!events.iter().any(|e| matches!(
            e,
            Event::UnitHealed { unit, .. } if *unit == wounded
        )));

        // Already-full HP control wakes with UnitHealed, not HealStopped.
        assert_eq!(s.units[&full].standing_order, None);
        assert!(s.units[&full].needs_orders);
        assert!(events.contains(&Event::UnitHealed {
            unit: full,
            owner: PlayerId(0),
            unit_kind: UnitKind::Spearman,
            at: hex(5, 4),
        }));
        assert!(!events.iter().any(|e| matches!(
            e,
            Event::HealStopped { unit, .. } if *unit == full
        )));

        // Ordinary Sleep stays asleep.
        assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
        assert!(!s.units[&sleeper].needs_orders);
    }

    #[test]
    fn a_healing_unit_wakes_early_for_a_new_enemy_like_a_sleeper() {
        let mut s = game(&[0, 1]);
        let id = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&id).unwrap().hp = 40;
        let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(7, 4));
        let (s, _) = resolve_units(&s, &orders(0, vec![heal_order(id)]));
        assert_eq!(s.units[&id].standing_order, Some(StandingOrder::Heal));
        let (s, events) = resolve_units(
            &s,
            &orders(
                1,
                vec![Order::MoveUnit {
                    unit: enemy,
                    to: hex(6, 4),
                }],
            ),
        );
        assert_eq!(s.units[&id].standing_order, None);
        assert!(s.units[&id].needs_orders);
        assert!(s.units[&id].hp < UNIT_HP, "woken early, not healed");
        assert!(events.contains(&Event::UnitAwakened {
            unit: id,
            owner: PlayerId(0),
            unit_kind: UnitKind::Spearman,
            at: hex(4, 4),
        }));
        assert!(!events.iter().any(|e| matches!(e, Event::UnitHealed { .. })));
    }

    #[test]
    fn a_heal_order_at_full_hp_is_refused_with_a_reason() {
        let mut s = game(&[0, 1]);
        let full = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let hurt = unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
        s.units.get_mut(&hurt).unwrap().hp = UNIT_HP - 1;
        let errs =
            super::super::validate_orders(&s, PlayerId(0), &[heal_order(full), heal_order(hurt)]);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].index, 0);
        assert!(
            errs[0].message.contains("full health"),
            "{}",
            errs[0].message
        );
        // A refused order that reaches resolution changes nothing and does not stand.
        let (next, events) = resolve_units(&s, &orders(0, vec![heal_order(full)]));
        assert_eq!(next.units[&full].standing_order, None);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. }))
        );
    }

    #[test]
    fn heal_orders_leave_tapes_and_saves_unchanged() {
        // The flag is absent from plain Sleep, so recorded tapes serialize byte for byte as before.
        let sleep = Order::SleepUnit {
            unit: UnitId(7),
            until_healed: false,
        };
        assert_eq!(
            serde_json::to_string(&sleep).unwrap(),
            r#"{"type":"SleepUnit","unit":7}"#
        );
        let heal = serde_json::to_string(&heal_order(UnitId(7))).unwrap();
        assert_eq!(heal, r#"{"type":"SleepUnit","unit":7,"until_healed":true}"#);
        assert_eq!(
            serde_json::from_str::<Order>(&heal).unwrap(),
            heal_order(UnitId(7))
        );
        // An old tape's HealUnit still reads as a plain Sleep, never as the new heal.
        let old: Order = serde_json::from_str(r#"{"type":"HealUnit","unit":7}"#).unwrap();
        assert_eq!(old, sleep);
        // A unit on Sleep or Heal round-trips through the state's JSON.
        let mut s = game(&[0, 1]);
        let id = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&id).unwrap().standing_order = Some(StandingOrder::Heal);
        let restored: GameState =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(
            restored.units[&id].standing_order,
            Some(StandingOrder::Heal)
        );
    }

    #[test]
    fn a_sleeping_ranged_unit_holds_fire() {
        let mut s = game(&[0, 1]);
        let archer = unit(&mut s, 0, UnitKind::Archer, hex(4, 4));
        let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        let (s, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::SleepUnit {
                    unit: archer,
                    until_healed: false,
                }],
            ),
        );
        assert_eq!(s.units[&enemy].hp, UNIT_HP);
        assert!(!events.iter().any(|e| matches!(e, Event::Battle { .. })));
    }

    #[test]
    fn recorded_idle_order_names_still_load() {
        let parse = |name: &str| -> Order {
            serde_json::from_str(&format!(r#"{{"type":"{name}","unit":7}}"#)).unwrap()
        };
        for name in ["HoldUnit", "SleepUnit", "HealUnit"] {
            assert_eq!(
                parse(name),
                Order::SleepUnit {
                    unit: UnitId(7),
                    until_healed: false
                },
                "{name}"
            );
        }
        assert_eq!(parse("SkipUnit"), Order::SkipUnit { unit: UnitId(7) });
        for name in ["Fortify", "Sleep"] {
            let o: StandingOrder = serde_json::from_str(&format!("\"{name}\"")).unwrap();
            assert_eq!(o, StandingOrder::Sleep, "{name}");
        }
        let heal: StandingOrder = serde_json::from_str("\"Heal\"").unwrap();
        assert_eq!(heal, StandingOrder::Heal);
        assert_eq!(
            serde_json::to_string(&Order::SleepUnit {
                unit: UnitId(7),
                until_healed: false
            })
            .unwrap(),
            r#"{"type":"SleepUnit","unit":7}"#
        );
    }

    #[test]
    fn other_orders_cancel_sleep_and_new_state_is_private_and_defaulted() {
        let mut s = game(&[0, 0, 1]);
        let id = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        let legacy = serde_json::to_value(&s.units[&id]).unwrap();
        assert!(legacy.get("standing_order").is_none());
        let restored: crate::state::Unit = serde_json::from_value(legacy).unwrap();
        assert_eq!(restored.standing_order, None);
        let u = s.units.get_mut(&id).unwrap();
        u.hp = 50;
        u.standing_order = Some(StandingOrder::Sleep);
        crate::visibility::update_explored(&mut s);
        assert_eq!(
            player_view(&s, PlayerId(0)).units[0].standing_order,
            Some(StandingOrder::Sleep)
        );
        assert_eq!(player_view(&s, PlayerId(1)).units[0].standing_order, None);
        for order in [
            Order::MoveUnit {
                unit: id,
                to: hex(5, 4),
            },
            Order::MoveUnitPath {
                unit: id,
                to: hex(5, 4),
                path: vec![hex(5, 4)],
                stop_on_block: false,
            },
            Order::SkipUnit { unit: id },
            Order::FoundCity { unit: id },
            Order::DisbandUnit { unit: id },
            Order::UpgradeUnit { unit: id },
            Order::RangedAttack {
                unit: id,
                target: hex(5, 4),
            },
            auto(id, vec![]),
        ] {
            let (s, _) = resolve_units(&s, &orders(0, vec![order]));
            assert!(
                s.units
                    .get(&id)
                    .is_none_or(|u| u.standing_order != Some(StandingOrder::Sleep))
            );
        }
    }

    fn auto(unit: UnitId, path: Vec<Hex>) -> Order {
        Order::SetAutomation {
            unit,
            automation: Some(Automation::Explore),
            path,
            stop_reason: None,
        }
    }

    #[test]
    fn automation_persists_but_never_repeats_a_route_without_client_orders() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        crate::visibility::update_explored(&mut s);
        let to = hex(5, 4);
        let os = orders(0, vec![auto(u, vec![to])]);
        assert!(super::super::validate_orders(&s, PlayerId(0), &os[&PlayerId(0)]).is_empty());
        let (s, _) = resolve_units(&s, &os);
        assert_eq!(s.units[&u].automation, Some(Automation::Explore));
        assert_eq!(s.units[&u].pos, to);
        assert_eq!(s.units[&u].goto, None);
        let (s, _) = resolve_units(&s, &BTreeMap::new());
        assert_eq!(s.units[&u].pos, to);
        assert_eq!(s.units[&u].automation, Some(Automation::Explore));
    }

    #[test]
    fn every_land_military_unit_and_scout_accepts_auto_explore_but_civilians_do_not() {
        for kind in UnitKind::ALL {
            let mut s = game(&[0, 1]);
            let u = unit(&mut s, 0, kind, hex(4, 4));
            crate::visibility::update_explored(&mut s);
            let os = orders(0, vec![auto(u, vec![])]);
            let errs = super::super::validate_orders(&s, PlayerId(0), &os[&PlayerId(0)]);
            let accepts = data::unit_stats(kind).military && !data::is_aircraft(kind)
                || kind == UnitKind::Scout;
            assert_eq!(errs.is_empty(), accepts, "{kind:?}: {errs:?}");
            assert_eq!(data::can_auto_explore(kind), accepts, "{kind:?}");
        }
        let mut s = game(&[0, 1]);
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        crate::visibility::update_explored(&mut s);
        let to = hex(5, 4);
        let (s, _) = resolve_units(&s, &orders(0, vec![auto(spearman, vec![to])]));
        assert_eq!(s.units[&spearman].automation, Some(Automation::Explore));
        assert_eq!(s.units[&spearman].pos, to);
    }

    #[test]
    fn automated_rest_preserves_normal_healing_and_fortification() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        let scout = s.units.get_mut(&u).unwrap();
        scout.hp = 70;
        scout.fortify = FORTIFY_PER_TURN;
        scout.automation = Some(Automation::Explore);
        let (s, _) = resolve_units(&s, &orders(0, vec![auto(u, vec![])]));
        assert!(s.units[&u].hp > 70);
        assert_eq!(s.units[&u].fortify, FORTIFY_MAX);
        assert_eq!(s.units[&u].automation, Some(Automation::Explore));
    }

    #[test]
    fn every_other_unit_order_clears_automation() {
        let mut base = game(&[0, 1]);
        let u = unit(&mut base, 0, UnitKind::Scout, hex(4, 4));
        base.units.get_mut(&u).unwrap().automation = Some(Automation::Explore);
        for order in [
            Order::MoveUnit {
                unit: u,
                to: hex(5, 4),
            },
            Order::SleepUnit {
                unit: u,
                until_healed: false,
            },
            Order::SkipUnit { unit: u },
            Order::FoundCity { unit: u },
            Order::DisbandUnit { unit: u },
            Order::RangedAttack {
                unit: u,
                target: hex(5, 4),
            },
            Order::UpgradeUnit { unit: u },
        ] {
            let (s, _) = resolve_units(&base, &orders(0, vec![order]));
            assert!(s.units.get(&u).is_none_or(|u| u.automation.is_none()));
        }
    }

    #[test]
    fn automation_serde_default_and_owner_only_view() {
        let mut s = game(&[0, 0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        let old = serde_json::to_value(&s.units[&u]).unwrap();
        assert!(old.get("automation").is_none(), "legacy hashes stay stable");
        assert!(
            old.get("needs_orders").is_none(),
            "legacy hashes stay stable"
        );
        let restored: crate::state::Unit = serde_json::from_value(old).unwrap();
        assert_eq!(restored.automation, None);
        assert!(!restored.needs_orders);
        s.units.get_mut(&u).unwrap().automation = Some(Automation::Explore);
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), s);
        crate::visibility::update_explored(&mut s);
        assert_eq!(
            player_view(&s, PlayerId(0)).units[0].automation,
            Some(Automation::Explore)
        );
        assert_eq!(player_view(&s, PlayerId(1)).units[0].automation, None);
        s.units.get_mut(&u).unwrap().needs_orders = true;
        assert!(player_view(&s, PlayerId(0)).units[0].needs_orders);
        assert!(!player_view(&s, PlayerId(1)).units[0].needs_orders);
    }

    #[test]
    fn empty_automation_stop_preserves_fortification_and_requests_orders() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        s.units.get_mut(&u).unwrap().automation = Some(Automation::Explore);
        s.units.get_mut(&u).unwrap().fortify = FORTIFY_PER_TURN;
        goto(&mut s, u, hex(8, 4));
        let stop = Order::SetAutomation {
            unit: u,
            automation: None,
            path: vec![],
            stop_reason: Some(ExploreStopReason::Complete),
        };
        let (s, events) = resolve_units(&s, &orders(0, vec![stop]));
        assert_eq!(s.units[&u].automation, None);
        assert_eq!(s.units[&u].goto, None);
        assert_eq!(s.units[&u].pos, hex(4, 4));
        assert!(!s.units[&u].acted);
        assert_eq!(s.units[&u].fortify, FORTIFY_MAX);
        assert!(s.units[&u].needs_orders);
        assert!(player_view(&s, PlayerId(0)).units[0].needs_orders);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::AutomationStopped {
                reason: ExploreStopReason::Complete,
                ..
            }
        )));

        let saved = serde_json::to_string(&s).unwrap();
        let restored = serde_json::from_str::<GameState>(&saved).unwrap();
        assert_eq!(restored, s);
        let (s, _) = resolve_units(&restored, &no_orders());
        assert_eq!(s.units[&u].fortify, FORTIFY_MAX);
        assert!(s.units[&u].needs_orders, "stays awake until ordered again");
        let (rejected, _) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::MoveUnit {
                    unit: u,
                    to: hex(-1, -1),
                }],
            ),
        );
        assert!(
            rejected.units[&u].needs_orders,
            "a rejected order is not a decision"
        );
        for order in [
            Order::SleepUnit {
                unit: u,
                until_healed: false,
            },
            Order::MoveUnit {
                unit: u,
                to: hex(5, 4),
            },
            auto(u, vec![]),
        ] {
            let (next, _) = resolve_units(&s, &orders(0, vec![order]));
            assert!(!next.units[&u].needs_orders);
        }
    }

    #[test]
    fn blocked_automated_route_stays_automated_without_a_persistent_goto() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        unit(&mut s, 0, UnitKind::Spearman, hex(5, 4));
        crate::visibility::update_explored(&mut s);
        let (s, events) = resolve_units(&s, &orders(0, vec![auto(u, vec![hex(5, 4)])]));
        assert_eq!(s.units[&u].automation, Some(Automation::Explore));
        assert_eq!(s.units[&u].goto, None);
        assert!(!s.units[&u].needs_orders);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::AutomationStopped { .. }))
        );
    }

    #[test]
    fn automation_routes_are_validated_from_knowledge_and_cannot_teleport() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
        crate::visibility::update_explored(&mut s);
        for path in [
            vec![hex(7, 4)],
            vec![hex(5, 4), hex(4, 4)],
            vec![hex(5, 4), hex(6, 4), hex(7, 4), hex(8, 4)],
        ] {
            assert!(!super::super::validate_orders(&s, PlayerId(0), &[auto(u, path)]).is_empty());
        }
        assert!(!super::super::validate_orders(&s, PlayerId(1), &[auto(u, vec![])]).is_empty());
    }

    #[test]
    fn automatic_city_fire_is_a_saved_order_and_never_moves_or_spends_gold() {
        let mut s = game(&[0, 1]);
        for relation in &mut s.diplomacy.as_mut().unwrap().relations {
            relation.state = crate::diplomacy::RelationState::War;
        }
        let pos = hex(4, 4);
        city(&mut s, 0, pos, 2);
        let bow = unit(&mut s, 0, UnitKind::Archer, pos);
        let target = hex(5, 4);
        unit(&mut s, 1, UnitKind::Spearman, target);
        s.player_mut(PlayerId(0)).gold = 100;
        let order = Order::SetAutoFire {
            unit: bow,
            enabled: true,
            target: Some(target),
        };
        assert!(crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&order)).is_empty());
        let (next, events) = resolve_units(&s, &orders(0, vec![order]));
        assert_eq!(next.units[&bow].pos, pos);
        assert_eq!(next.player(PlayerId(0)).gold, 100);
        assert_eq!(
            next.units[&bow].standing_order,
            Some(StandingOrder::AutoFire)
        );
        assert!(!next.units[&bow].needs_orders);
        assert!(events.iter().any(|e| matches!(e, Event::Battle { attacker, ranged: true, .. } if attacker.unit() == Some(bow))));
        let (held, _) = resolve_units(&next, &no_orders());
        assert_eq!(
            held.units[&bow].standing_order,
            Some(StandingOrder::AutoFire)
        );
        assert!(!held.units[&bow].needs_orders);
    }

    #[test]
    fn upgrade_order_swaps_kind_charges_gold_and_pins_unit() {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(4, 4), 2);
        let u = unit(&mut s, 0, UnitKind::Phalangite, hex(4, 5));
        s.units.get_mut(&u).unwrap().hp = 70;
        goto(&mut s, u, hex(9, 5));
        s.player_mut(PlayerId(0)).techs.insert(TechId::Feudalism);
        s.player_mut(PlayerId(0)).gold = 120;
        // Phalangite→Pikeman also uses 1 Iron supply: an Iron deposit inside the border.
        s.player_mut(PlayerId(0))
            .techs
            .extend([TechId::BronzeWorking, TechId::IronWorking]);
        s.map.get_mut(hex(4, 4).neighbors()[0]).unwrap().resource = Some(crate::Resource::Iron);
        let (next, events) = resolve_units(&s, &orders(0, vec![Order::UpgradeUnit { unit: u }]));
        let up = &next.units[&u];
        assert_eq!(up.kind, UnitKind::Pikeman);
        assert_eq!(up.pos, hex(4, 5), "acts next turn: no movement");
        assert_eq!(next.player(PlayerId(0)).gold, 120 - 84);
        assert_eq!(
            up.hp,
            70 + HEAL_TERRITORY,
            "keeps health (then heals: it did not act)"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitUpgraded {
                gold: 84,
                to: UnitKind::Pikeman,
                ..
            }
        )));
        assert_eq!(upgrade_cost(UnitKind::Phalangite), Some(84));
        assert_eq!(upgrade_cost(UnitKind::Spearman), Some(60));
        assert_eq!(upgrade_cost(UnitKind::Scout), None);
    }

    #[test]
    fn one_upgrade_reaches_newest_researched_form_for_sum_of_step_costs() {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(4, 4), 2);
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
        s.player_mut(PlayerId(0)).techs.extend([
            TechId::Mathematics,
            TechId::Feudalism,
            TechId::IronWorking,
        ]);
        s.player_mut(PlayerId(0)).gold = 200;
        s.map.get_mut(hex(4, 4).neighbors()[0]).unwrap().resource = Some(crate::Resource::Iron);
        let (to, steps, price) = upgrade_plan(&s, PlayerId(0), UnitKind::Spearman).unwrap();
        assert_eq!(to, UnitKind::Pikeman);
        assert_eq!(steps, [UnitKind::Phalangite, UnitKind::Pikeman]);
        assert_eq!(price.total, 60 + 84);
        assert_eq!(
            check_upgrade(&s, PlayerId(0), u, 200),
            Ok((to, price.total))
        );
        let (next, events) = resolve_units(&s, &orders(0, vec![Order::UpgradeUnit { unit: u }]));
        assert_eq!(next.units[&u].kind, UnitKind::Pikeman);
        assert_eq!(next.player(PlayerId(0)).gold, 200 - 144);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::UnitUpgraded {
                to: UnitKind::Pikeman,
                gold: 144,
                ..
            }
        )));
    }

    #[test]
    fn upgrade_stops_at_the_most_advanced_form_its_supply_allows() {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(4, 4), 2);
        let a = unit(&mut s, 0, UnitKind::Phalangite, hex(4, 5));
        let b = unit(&mut s, 0, UnitKind::Phalangite, hex(4, 3));
        let c = unit(&mut s, 0, UnitKind::Phalangite, hex(5, 4));
        s.player_mut(PlayerId(0)).techs.extend([
            TechId::Mathematics,
            TechId::Feudalism,
            TechId::IronWorking,
            TechId::Gunpowder,
        ]);
        s.player_mut(PlayerId(0)).gold = 1000;
        s.map.get_mut(hex(4, 4).neighbors()[0]).unwrap().resource = Some(crate::Resource::Iron);
        let ua = s.units[&a].clone();
        // No Niter: the Phalangite stops at the Pikeman, which uses the Iron it already has.
        let (to, steps, price) = supplied_upgrade_plan(&s, PlayerId(0), &ua, |_| 0).unwrap();
        assert_eq!((to, steps), (UnitKind::Pikeman, vec![UnitKind::Pikeman]));
        assert_eq!(price.total, 84);
        assert_eq!(
            check_upgrade(&s, PlayerId(0), a, 1000),
            Ok((UnitKind::Pikeman, 84))
        );
        let (held, need, reason) = upgrade_held_back(&s, PlayerId(0), &ua).unwrap();
        assert_eq!((held, need), (UnitKind::Musketman, crate::Resource::Niter));
        assert_eq!(reason, "Needs 1 Niter: you have none yet.");
        let view = crate::view::player_view(&s, PlayerId(0));
        let uv = view.units.iter().find(|u| u.id == a).unwrap();
        assert_eq!(uv.upgrade_to, Some(UnitKind::Pikeman));
        assert_eq!(uv.upgrade_need, None);
        assert_eq!(uv.upgrade_supply_blocker, None);
        assert_eq!(uv.upgrade_cost, Some(84));
        assert_eq!(
            uv.upgrade_held_back.as_ref().map(|h| h.to),
            Some(UnitKind::Musketman)
        );

        // One deposit supplies two Niter: the first two upgrades in the list take it, the third
        // stops at the Pikeman.
        s.map.get_mut(hex(4, 4).neighbors()[1]).unwrap().resource = Some(crate::Resource::Niter);
        let ua = s.units[&a].clone();
        assert_eq!(
            supplied_upgrade_plan(&s, PlayerId(0), &ua, |_| 0).map(|p| p.0),
            Some(UnitKind::Musketman)
        );
        assert!(upgrade_held_back(&s, PlayerId(0), &ua).is_none());
        let list: Vec<Order> = [a, b, c]
            .into_iter()
            .map(|unit| Order::UpgradeUnit { unit })
            .collect();
        assert!(super::super::validate_orders(&s, PlayerId(0), &list).is_empty());
        let (next, _) = resolve_units(&s, &orders(0, list));
        assert_eq!(next.units[&a].kind, UnitKind::Musketman);
        assert_eq!(next.units[&b].kind, UnitKind::Musketman);
        assert_eq!(next.units[&c].kind, UnitKind::Pikeman);
    }

    #[test]
    fn supply_headline_keeps_the_first_sentence() {
        assert_eq!(
            supply_headline("No Niter to spare: all 2 of your Niter are in use. Bring another."),
            "No Niter to spare."
        );
        assert_eq!(
            supply_headline("Needs 1 Niter: you have none yet. Claim a deposit."),
            "Needs 1 Niter: you have none yet."
        );
    }

    #[test]
    fn upgrade_without_gold_fails_at_resolution() {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(4, 4), 2);
        let u = unit(&mut s, 0, UnitKind::Phalangite, hex(4, 5));
        s.player_mut(PlayerId(0)).techs.insert(TechId::Feudalism);
        let (next, events) = resolve_units(&s, &orders(0, vec![Order::UpgradeUnit { unit: u }]));
        assert_eq!(next.units[&u].kind, UnitKind::Phalangite);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. }))
        );
    }

    #[test]
    fn sleep_disband_and_duplicate_orders() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let b = unit(&mut s, 0, UnitKind::Scout, hex(5, 5));
        let foreign = unit(&mut s, 1, UnitKind::Scout, hex(9, 9));
        goto(&mut s, a, hex(8, 2));
        let os = orders(
            0,
            vec![
                Order::SleepUnit {
                    unit: a,
                    until_healed: false,
                },
                Order::MoveUnit {
                    unit: a,
                    to: hex(8, 2),
                },
                Order::DisbandUnit { unit: b },
                Order::DisbandUnit { unit: foreign },
            ],
        );
        let (next, events) = resolve_units(&s, &os);
        assert_eq!(next.units[&a].pos, hex(2, 2));
        assert_eq!(next.units[&a].goto, None);
        assert!(!next.units.contains_key(&b));
        assert!(next.units.contains_key(&foreign));
        let failed = events
            .iter()
            .filter(|e| matches!(e, Event::OrderFailed { .. }))
            .count();
        assert_eq!(failed, 2, "duplicate order and foreign unit");
    }

    fn ruin_game(faction: Faction) -> (GameState, UnitId) {
        let mut s = game(&[0, 1]);
        s.players[0].faction = faction;
        city(&mut s, 0, hex(1, 1), 2);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(5, 5));
        s.map.get_mut(hex(6, 5)).unwrap().ruin = true;
        goto(&mut s, u, hex(6, 5));
        (s, u)
    }

    fn wealth(s: &GameState) -> (i32, i32, i32) {
        let p = s.player(PlayerId(0));
        let pop = s.cities_of(PlayerId(0)).map(|c| c.population).sum();
        (p.gold, p.science_stored, pop)
    }

    #[test]
    fn ruins_reward_first_entrant_and_the_byzantium_gets_the_ordinary_reward() {
        for turn in 1..12 {
            let (mut s, _) = ruin_game(Faction::Switzerland);
            s.turn = turn;
            let (mut r, _) = ruin_game(Faction::Byzantium);
            r.turn = turn;
            let before = wealth(&s);
            let (ns, es) = resolve_units(&s, &no_orders());
            let (nr, _) = resolve_units(&r, &no_orders());
            assert!(!ns.map.get(hex(6, 5)).unwrap().ruin, "ruin cleared");
            assert_eq!(ns.player(PlayerId(0)).ruins_explored, 1);
            assert!(es.iter().any(|e| matches!(e, Event::RuinExplored { .. })));
            let gain = |w: (i32, i32, i32)| (w.0 - before.0, w.1 - before.1, w.2 - before.2);
            let (g, sc, pop) = gain(wealth(&ns));
            assert_eq!(gain(wealth(&nr)), (g, sc, pop));
            assert!(
                [
                    (RUIN_GOLD, 0, 0),
                    (0, RUIN_SCIENCE, 0),
                    (0, 0, 1),
                    (0, 0, 0)
                ]
                .contains(&(g, sc, pop)),
                "{g} {sc} {pop}"
            );
        }
    }

    #[test]
    fn athens_ruins_off_adds_no_extra_science() {
        let science = |off: bool| {
            let (mut s, _) = ruin_game(Faction::Athens);
            if off {
                s.setup
                    .rule_experiments
                    .faction_rules_off
                    .insert(crate::experiments::FactionRule::AthensRuins);
            }
            let (next, _) = resolve_units(&s, &no_orders());
            next.player(PlayerId(0)).science_stored
        };
        assert_eq!(science(false) - science(true), 20);
    }

    #[test]
    fn invalid_founding_attempt_does_not_block_a_legal_settlement() {
        let mut s = game(&[0, 1]);
        let existing = city(&mut s, 0, Hex::new(4, 4), 1);
        let city_index = s.map.index(Hex::new(4, 4)).unwrap();
        s.players[1].explored.set(city_index);
        city(&mut s, 1, Hex::new(0, 9), 1);
        let invalid = unit(&mut s, 1, UnitKind::Settler, Hex::new(7, 4));
        let legal = unit(&mut s, 0, UnitKind::Settler, Hex::new(8, 4));
        let mut submitted = orders(0, vec![Order::FoundCity { unit: legal }]);
        let (mut alone, _) = crate::rules::resolve_turn(&s, &submitted);
        assert!(alone.city_at(Hex::new(8, 4)).is_some());

        submitted.insert(PlayerId(1), vec![Order::FoundCity { unit: invalid }]);
        let (together, events) = crate::rules::resolve_turn(&s, &submitted);
        // The only extra state is the rejected player's memory of its own failed site.
        alone
            .player_mut(PlayerId(1))
            .failed_city_sites
            .insert(Hex::new(7, 4));
        assert_eq!(
            together.hash(),
            alone.hash(),
            "an illegal attempt cannot cancel a legal one"
        );
        assert!(together.units.contains_key(&invalid));
        assert!(!together.units.contains_key(&legal));
        let failures: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::OrderFailed { player, reason } => Some((*player, reason)),
                _ => None,
            })
            .collect();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].0, PlayerId(1));
        assert!(failures[0].1.contains("Too close to"));
        assert!(failures[0].1.contains(&s.cities[&existing].name));
        assert!(
            failures[0]
                .1
                .ends_with("(3 tiles away): cities must be at least 4 tiles apart"),
            "{}",
            failures[0].1
        );
        // One hex is singular.
        let mut s = game(&[0]);
        city(&mut s, 0, Hex::new(4, 4), 1);
        let city_index = s.map.index(Hex::new(4, 4)).unwrap();
        s.players[0].explored.set(city_index);
        let near = unit(&mut s, 0, UnitKind::Settler, Hex::new(5, 4));
        let reason = crate::rules::cities::check_found_city(&s, near).unwrap_err();
        assert!(
            reason.ends_with("(1 tile away): cities must be at least 4 tiles apart"),
            "{reason}"
        );
    }

    #[test]
    fn found_city_conflicts_within_three_hexes_all_fail() {
        let mut s = game(&[0, 1, 2]);
        let a = unit(&mut s, 0, UnitKind::Settler, hex(2, 2));
        let b = unit(&mut s, 1, UnitKind::Settler, hex(4, 3));
        let c = unit(&mut s, 2, UnitKind::Settler, hex(10, 8));
        let d = unit(&mut s, 2, UnitKind::Spearman, hex(10, 2));
        let mut events = Vec::new();
        let found = [
            (PlayerId(0), a),
            (PlayerId(1), b),
            (PlayerId(2), c),
            (PlayerId(2), d),
        ];
        let ok = found_city_candidates(&s, &found, &mut events);
        assert_eq!(ok, vec![c]);
        assert_eq!(events.len(), 3, "a and b conflict, d is no settler");
        // Settlers are not consumed.
        assert!(s.units.contains_key(&a) && s.units.contains_key(&b));
    }

    #[test]
    fn found_order_stops_the_settler() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Settler, hex(2, 2));
        goto(&mut s, a, hex(8, 2));
        let (next, _) = resolve_units(&s, &orders(0, vec![Order::FoundCity { unit: a }]));
        assert_eq!(next.units[&a].pos, hex(2, 2));
    }

    #[test]
    fn elimination_removes_empires_without_cities_even_with_settlers() {
        let mut s = game(&[0, 1, 2]);
        city(&mut s, 0, hex(2, 2), 1);
        let settler = unit(&mut s, 1, UnitKind::Settler, hex(6, 6));
        let doomed = unit(&mut s, 2, UnitKind::Spearman, hex(9, 9));
        let mut events = Vec::new();
        check_elimination(&mut s, &mut events);
        assert!(s.player(PlayerId(0)).alive);
        assert!(!s.player(PlayerId(1)).alive && !s.player(PlayerId(2)).alive);
        // Barbarians off: nothing turns rebel, every unit goes.
        assert!(!s.units.contains_key(&settler) && !s.units.contains_key(&doomed));
        assert_eq!(
            events,
            vec![
                Event::PlayerEliminated {
                    player: PlayerId(1),
                    rebels: 0
                },
                Event::PlayerEliminated {
                    player: PlayerId(2),
                    rebels: 0
                }
            ]
        );
    }

    #[test]
    fn a_defeated_empires_army_turns_rebel_against_its_lost_city() {
        let mut s = game(&[0, 1]);
        s.barbarians = Some(super::super::barbarians::BarbarianState::default());
        let taken = city(&mut s, 0, hex(2, 2), 1);
        s.cities.get_mut(&taken).unwrap().occupied_from = Some(PlayerId(1));
        let veteran = unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
        {
            let u = s.units.get_mut(&veteran).unwrap();
            u.hp = 70;
            u.xp = 40;
            u.goto = Some(hex(2, 3));
            u.standing_order = Some(StandingOrder::Sleep);
        }
        let archer = unit(&mut s, 1, UnitKind::Archer, hex(8, 8));
        let scout = unit(&mut s, 1, UnitKind::Scout, hex(9, 9));
        let settler = unit(&mut s, 1, UnitKind::Settler, hex(5, 5));
        let mut events = Vec::new();
        check_elimination(&mut s, &mut events);
        assert!(!s.player(PlayerId(1)).alive);
        assert_eq!(
            events,
            vec![Event::PlayerEliminated {
                player: PlayerId(1),
                rebels: 2
            }]
        );
        let v = &s.units[&veteran];
        assert!(v.owner.is_barbarian());
        assert_eq!((v.hp, v.xp, v.pos), (70, 40, hex(5, 5)));
        assert_eq!((v.goto, v.standing_order), (None, None));
        assert!(s.units[&archer].owner.is_barbarian());
        assert!(!s.units.contains_key(&scout) && !s.units.contains_key(&settler));
        let b = s.barbarians.as_ref().unwrap();
        assert_eq!(b.uprisings.get(&veteran), Some(&taken));
        assert_eq!(b.uprisings.get(&archer), Some(&taken));
    }

    #[test]
    fn a_hurt_rebel_or_one_facing_bare_walls_gives_up_its_uprising() {
        let mut s = game(&[0, 1]);
        s.barbarians = Some(super::super::barbarians::BarbarianState::default());
        let taken = city(&mut s, 0, hex(2, 2), 1);
        s.cities.get_mut(&taken).unwrap().occupied_from = Some(PlayerId(1));
        let fresh = unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
        let hurt = unit(&mut s, 1, UnitKind::Spearman, hex(6, 6));
        s.units.get_mut(&hurt).unwrap().hp = 30;
        check_elimination(&mut s, &mut Vec::new());
        super::super::barbarians::plan_turn(&mut s, &mut Vec::new());
        let b = s.barbarians.as_ref().unwrap();
        assert_eq!(b.uprisings.get(&fresh), Some(&taken));
        assert!(!b.uprisings.contains_key(&hurt));
        // Walls that can fire and no improvement to pillage: the siege is over.
        s.cities
            .get_mut(&taken)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        super::super::barbarians::plan_turn(&mut s, &mut Vec::new());
        assert!(s.barbarians.as_ref().unwrap().uprisings.is_empty());
    }

    #[test]
    fn campaign_recovery_requires_positive_local_rest_and_caps_at_full_health() {
        let mut s = game(&[0, 1]);
        s.setup.rule_experiments.campaigns = true;
        let at = hex(2, 2);
        let target = city(&mut s, 0, at, 1);
        let home = unit(&mut s, 0, UnitKind::Spearman, hex(2, 3));
        let far = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
        let full = unit(&mut s, 0, UnitKind::Spearman, hex(3, 2));
        for id in [home, far, full] {
            s.units.get_mut(&id).unwrap().hp = if id == full { 95 } else { 50 };
        }
        let me = s.units[&home].owner;
        let members = vec![home, far, full];
        s.player_mut(me).campaigns.push(crate::campaigns::Campaign {
            city: target,
            name: String::new(),
            at,
            owner: me,
            members: members.clone(),
            recovering: members,
            lost: 0,
            quiet: 0,
            stalled: 0,
            distance: 0,
            resistance: 0,
            sighted: true,
            stopped: None,
        });
        heal_and_fortify(&mut s);
        assert_eq!(s.units[&home].hp, 75);
        assert_eq!(s.units[&far].hp, 60);
        assert_eq!(s.units[&full].hp, 100);
        s.player_mut(me).campaigns.clear();
        assert_eq!(resting_heal(&s, &s.units[&home]).total, 20);
    }

    #[test]
    fn healing_depends_on_territory_and_activity() {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(2, 2), 1);
        let home = unit(&mut s, 0, UnitKind::Spearman, hex(2, 3));
        let field = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
        let full = unit(&mut s, 0, UnitKind::Scout, hex(6, 6));
        let mover = unit(&mut s, 0, UnitKind::Scout, hex(9, 2));
        for u in [home, field, mover] {
            s.units.get_mut(&u).unwrap().hp = 50;
        }
        s.units.get_mut(&full).unwrap().hp = 95;
        goto(&mut s, mover, hex(9, 5));
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!(next.units[&home].hp, 70);
        assert_eq!(next.units[&field].hp, 60);
        assert_eq!(next.units[&full].hp, 100);
        assert_eq!(next.units[&mover].hp, 50);
    }

    #[test]
    fn fortify_accrues_caps_and_clears_on_move() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let civ = unit(&mut s, 0, UnitKind::Settler, hex(5, 5));
        let (s1, _) = resolve_units(&s, &no_orders());
        assert_eq!(s1.units[&u].fortify, 3);
        let (s2, _) = resolve_units(&s1, &no_orders());
        assert_eq!(s2.units[&u].fortify, 6);
        let (s3, _) = resolve_units(&s2, &no_orders());
        assert_eq!(s3.units[&u].fortify, 6);
        assert_eq!(s3.units[&civ].fortify, 0, "civilians do not fortify");
        let (s4, _) = resolve_units(
            &s3,
            &orders(
                0,
                vec![Order::MoveUnit {
                    unit: u,
                    to: hex(3, 2),
                }],
            ),
        );
        assert_eq!(s4.units[&u].fortify, 0);
    }

    #[test]
    fn ranged_attack_clears_saved_goto_and_path() {
        let mut s = game(&[0, 1]);
        let enemy_city_pos = hex(4, 2);
        city(&mut s, 1, enemy_city_pos, 1);
        let archer_pos = hex(2, 2);
        let archer = unit(&mut s, 0, UnitKind::Archer, archer_pos);
        {
            let u = s.units.get_mut(&archer).unwrap();
            u.goto = Some(enemy_city_pos);
            u.path = vec![hex(3, 2), enemy_city_pos];
            u.path_stop_on_block = true;
            u.blocked_turns = 2;
        }
        let (s1, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::RangedAttack {
                    unit: archer,
                    target: enemy_city_pos,
                }],
            ),
        );
        assert!(
            events.iter().any(|e| matches!(e, Event::Battle { .. })),
            "archer should fire at the enemy city"
        );
        let u1 = &s1.units[&archer];
        assert_eq!(u1.pos, archer_pos);
        assert_eq!(u1.goto, None);
        assert!(u1.path.is_empty());
        assert!(!u1.path_stop_on_block);
        assert_eq!(u1.blocked_turns, 0);
        // Next turn with no orders: archer stays put instead of walking toward the city.
        let (s2, _) = resolve_units(&s1, &no_orders());
        assert_eq!(s2.units[&archer].pos, archer_pos);
    }

    #[test]
    fn move_unit_path_allows_direct_river_crossing_even_when_detour_ties_cost() {
        let mut s = game(&[0, 1]);
        let from = hex(2, 2);
        let to = hex(3, 2);
        let _u = unit(&mut s, 0, UnitKind::Infantry, from);
        // Put an unbridged river on the direct edge from -> to (cost 2) so a 2-step
        // open-ground detour around the river has equal cost (2).
        s.map.set_river_edge(from, from.direction_to(to).unwrap());
        let view = crate::view::player_view(&s, PlayerId(0));
        assert!(view.can_step_borders(PlayerId(0), UnitKind::Infantry, from, to));
        assert!(
            check_known_path(&view, UnitKind::Infantry, from, to, &[to]).is_ok(),
            "direct open-border river crossing must not be rejected as closed borders"
        );
        // Closed foreign territory across the river is still rejected when at peace.
        if let Some(d) = s.diplomacy.as_mut() {
            for r in &mut d.relations {
                r.state = crate::diplomacy::RelationState::Peace;
            }
        }
        if let Some(t) = s.map.get_mut(to) {
            t.owner = Some(PlayerId(1));
        }
        let closed_view = crate::view::player_view(&s, PlayerId(0));
        assert!(!closed_view.can_step_borders(PlayerId(0), UnitKind::Infantry, from, to));
        assert!(check_known_path(&closed_view, UnitKind::Infantry, from, to, &[to]).is_err());
    }

    #[test]
    fn auto_explore_rejects_turn_limited_unbridged_river_crossing() {
        let mut s = game(&[0, 1]);
        let start = hex(2, 2);
        let mid = hex(3, 2);
        let end = hex(4, 2);
        let u = unit(&mut s, 0, UnitKind::Infantry, start);
        // Infantry has 2 moves: start -> mid (1) -> end (1 + 1 unbridged river = 2) exceeds
        // the 1 move left after entering mid, so auto-explore must reject the 2-step route.
        s.map.set_river_edge(mid, mid.direction_to(end).unwrap());
        let view = crate::view::player_view(&s, PlayerId(0));
        assert!(
            check_automation(&view, u, Some(Automation::Explore), &[mid, end], None,).is_err(),
            "auto-explore must reject a turn-limited route that runs out of moves at an unbridged river"
        );
        // Bridging both sides removes the extra move, making the 2-step route legal this turn.
        s.map.get_mut(mid).unwrap().road = 1;
        s.map.get_mut(end).unwrap().road = 1;
        let bridged_view = crate::view::player_view(&s, PlayerId(0));
        assert!(
            check_automation(
                &bridged_view,
                u,
                Some(Automation::Explore),
                &[mid, end],
                None,
            )
            .is_ok(),
            "bridged river removes the extra move so the 2-step auto-explore route fits in 2 moves"
        );
    }
}

#[cfg(test)]
#[path = "ruins_tests.rs"]
mod ruins_tests;

#[cfg(test)]
mod alpine_order_tests {
    use super::*;
    use crate::rules::test_support::*;

    #[test]
    fn peak_attack_uses_hills_cost_for_each_unit_and_shore_transition() {
        for (faction, kind, expected) in [
            (Faction::Athens, UnitKind::Spearman, 2),
            (Faction::Egypt, UnitKind::Archer, 4),
            (Faction::Inca, UnitKind::Spearman, 1),
        ] {
            let mut s = war_game(7, 12, 10, &[(faction, 0), (Faction::Switzerland, 1)]);
            let foot = hex(4, 4);
            let peak = foot.neighbor(0);
            let id = unit(&mut s, 0, kind, foot);
            set_terrain(&mut s, peak, Terrain::Mountains);
            for (terrain, cost) in [(Terrain::Plains, expected), (Terrain::Coast, 1)] {
                set_terrain(&mut s, foot, terrain);
                let view = crate::player_view(&s, PlayerId(0));
                let u = view.units.iter().find(|u| u.id == id).unwrap();
                assert_eq!(
                    s.mountain_attack_cost(&s.units[&id], foot, peak),
                    Some(cost)
                );
                assert_eq!(view.mountain_attack_cost(u, foot, peak), Some(cost));
                assert_eq!(view.unit_step_cost_from(u, foot, peak), None);
            }
        }
    }

    #[test]
    fn confirmed_peak_attack_accepts_a_declaration_and_stays_in_the_valley() {
        let mut s = war_game(
            7,
            12,
            10,
            &[(Faction::Athens, 0), (Faction::Switzerland, 1)],
        );
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = crate::diplomacy::RelationState::Peace;
        }
        city(&mut s, 0, hex(1, 1), 1);
        city(&mut s, 1, hex(10, 8), 1);
        let foot = hex(4, 4);
        let peak = foot.neighbor(0);
        set_terrain(&mut s, peak, Terrain::Mountains);
        let attacker = unit(&mut s, 0, UnitKind::Spearman, foot);
        unit(&mut s, 1, UnitKind::Settler, peak);
        crate::visibility::update_explored(&mut s);
        let errors = crate::validate_orders(
            &s,
            PlayerId(0),
            &[
                Order::DeclareWar {
                    against: TeamId(1),
                    breach: false,
                },
                Order::MoveUnit {
                    unit: attacker,
                    to: peak,
                },
            ],
        );
        assert!(
            errors.iter().any(|e| e.message.contains("sheltered")),
            "{errors:?}"
        );
        unit(&mut s, 1, UnitKind::Archer, peak);
        crate::visibility::update_explored(&mut s);
        let path = Order::MoveUnitPath {
            unit: attacker,
            to: peak,
            path: vec![peak],
            stop_on_block: false,
        };
        assert!(!crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&path)).is_empty());
        let os = orders(
            0,
            vec![
                Order::DeclareWar {
                    against: TeamId(1),
                    breach: false,
                },
                path,
            ],
        );
        let errors = crate::validate_orders(&s, PlayerId(0), &os[&PlayerId(0)]);
        assert!(errors.is_empty(), "{errors:?}");
        let (next, events) = crate::rules::resolve_turn(&s, &os);
        assert!(
            events
                .iter()
                .any(|e| matches!(e,Event::Battle{at,..} if *at==peak)),
            "{events:?}"
        );
        assert_eq!(next.units[&attacker].pos, foot);
    }

    #[test]
    fn ridge_connectivity_is_separate_for_each_movement_rule() {
        let mut s = war_game(
            7,
            20,
            20,
            &[(Faction::Switzerland, 0), (Faction::Athens, 1)],
        );
        for r in 0..20 {
            set_terrain(&mut s, hex(8, r), Terrain::Mountains);
        }
        let mut cache = [None, None];
        for id in [0, 1, 0, 1] {
            let result = check_move(&s, PlayerId(id), hex(6, 7), hex(10, 7), None, &mut cache);
            assert_eq!(result.is_ok(), id == 0);
        }
    }

    #[test]
    fn a_sheltered_settler_can_neither_found_nor_be_taken_from_the_valley() {
        let mut s = war_game(
            7,
            12,
            10,
            &[(Faction::Switzerland, 0), (Faction::Athens, 1)],
        );
        let peak = hex(6, 4);
        set_terrain(&mut s, peak, Terrain::Mountains);
        let settler = unit(&mut s, 0, UnitKind::Settler, peak);
        let from = peak.neighbor(0);
        unit(&mut s, 1, UnitKind::Spearman, from);
        assert!(crate::rules::cities::check_found_city(&s, settler).is_err());
        let view = crate::player_view(&s, PlayerId(1));
        assert!(
            check_known_move(&view, UnitKind::Spearman, from, peak)
                .unwrap_err()
                .contains("sheltered")
        );
        unit(&mut s, 0, UnitKind::Archer, peak);
        let view = crate::player_view(&s, PlayerId(1));
        assert!(check_known_move(&view, UnitKind::Spearman, from, peak).is_ok());
        assert!(check_known_path(&view, UnitKind::Spearman, from, peak, &[peak]).is_ok());
        let far = peak.neighbor(3);
        assert!(check_known_path(&view, UnitKind::Spearman, from, far, &[peak, far]).is_err());
    }
}
