//! Strategic supply: every brain sees only production it has supply for, and its final order
//! list never starts more supply users than the view has spare. This is a rules requirement,
//! not tuning: a start, purchase or upgrade without spare supply is an invalid order.

use legatum_core::view::{CityView, UnitView};
use legatum_core::{
    Faction, Order, PlayerView, ProductionItem, Resource, Terrain, combat, data, industry,
    resources,
};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Supply an item needs for this view's owner (matching core `resources::item_need_in`).
pub(crate) fn item_need_for_view(view: &PlayerView, item: ProductionItem) -> Option<Resource> {
    let rules = view.rule_experiments;
    match item {
        ProductionItem::Building { building } => resources::building_need_with_techs(
            rules,
            view.research
                .known
                .contains(&legatum_core::TechId::FusionPower),
            building,
        ),
        ProductionItem::Unit { unit } => resources::unit_need_in(rules, unit),
        _ => None,
    }
}

/// The view with production options that have no supply (blocked by core) removed from own
/// cities, so no brain chooses a Pikeman it has no Iron for, and with no price on what a
/// province's governor builds. Borrowed unchanged when neither applies.
pub(crate) fn affordable(view: &PlayerView) -> Cow<'_, PlayerView> {
    let unsupplied = |o: &legatum_core::view::ProductionOption| o.resource_blocker.is_some();
    let details = || view.cities.iter().filter_map(|c| c.detail.as_ref());
    if !details().any(|d| d.province.is_some() || d.options.iter().any(unsupplied)) {
        return Cow::Borrowed(view);
    }
    let mut owned = view.clone();
    for i in 0..owned.cities.len() {
        if let Some(d) = owned.cities[i].detail.as_mut() {
            d.options.retain(|o| !unsupplied(o));
            for o in &mut d.options {
                if crate::provinces::governor_decides(view, &view.cities[i], o.item) {
                    o.buy_cost = None;
                }
            }
        }
    }
    Cow::Owned(owned)
}

fn city(view: &PlayerView, id: legatum_core::CityId) -> Option<&CityView> {
    view.cities
        .iter()
        .find(|c| c.id == id && c.owner == view.me)
}

/// What a unit's lack of supply (`UNSUPPLIED_STRENGTH_PERCENT`) and its owner's easier AI level
/// (`handicap`) take from its base strength (its ranged strength when `shooting`). The view shows
/// both for any visible unit, so this reads public facts only.
fn strength_loss(faction: Faction, u: &UnitView, shooting: bool) -> i32 {
    let stats = data::unit_stats_for(faction, u.kind);
    base_loss(
        u,
        if shooting {
            stats.ranged
        } else {
            stats.strength
        },
    )
}

fn base_loss(u: &UnitView, base: i32) -> i32 {
    let unsupplied = if u.unsupplied.is_some() || u.unsupplied_steel {
        resources::unsupplied_penalty(base)
    } else {
        0
    };
    unsupplied - legatum_core::handicap::strength_change(u.handicap, base)
}

/// `combat::unit_attack_total` less the penalty core applies to an unsupplied unit's attack.
pub(crate) fn attack_total(faction: Faction, u: &UnitView, hp: i32) -> i32 {
    combat::unit_attack_total(faction, u.kind, hp, u.level) - strength_loss(faction, u, false)
}

/// `combat::unit_ranged_total` less the unsupplied penalty on its ranged strength.
pub(crate) fn ranged_total(faction: Faction, u: &UnitView, hp: i32) -> i32 {
    combat::unit_ranged_total(faction, u.kind, hp, u.level) - strength_loss(faction, u, true)
}

/// `combat::unit_defense_total` less the unsupplied penalty (a defender is weakened too).
pub(crate) fn defense_total(
    faction: Faction,
    u: &UnitView,
    hp: i32,
    terrain: Terrain,
    fortify: i32,
) -> i32 {
    combat::unit_defense_total(faction, u.kind, hp, terrain, fortify, u.level)
        - strength_loss(faction, u, false)
}

/// A unit's base strength (the larger of melee and ranged), after the unsupplied penalty and
/// scaled by health: the tactical weight of a visible unit.
pub(crate) fn power(u: &UnitView) -> i32 {
    (u.strength - base_loss(u, u.strength))
        .max(u.ranged - base_loss(u, u.ranged))
        .max(0)
        * u.hp.clamp(0, data::UNIT_HP)
        / data::UNIT_HP
}

/// Spare supply per resource, as the view shows it.
pub(crate) fn spare(view: &PlayerView) -> BTreeMap<Resource, i32> {
    view.supply.iter().map(|s| (s.resource, s.spare)).collect()
}

/// Signed changes to spare inputs as a city or upgrade replaces its current hold.
/// Charge a Fab once when opening a batch, and release it only after the last user.
#[derive(Clone, Copy)]
struct MachineBudget {
    steel: i32,
    factories: i32,
    fabs: i32,
    chips: i32,
    covered_chips: i32,
    nuclear: bool,
}

impl MachineBudget {
    fn spare(&self, raw: &BTreeMap<Resource, i32>) -> i32 {
        self.steel
            .min(self.factories)
            .min(raw.get(&Resource::Oil).copied().unwrap_or(0))
    }

    fn fab_inputs(
        &self,
        raw: &BTreeMap<Resource, i32>,
        machines: i32,
        steel: i32,
    ) -> industry::FabInputs {
        let committed = industry::chip_batches(self.chips);
        industry::FabInputs {
            covered_chips: self.covered_chips,
            fabs: self.fabs,
            silicon: raw.get(&Resource::Silicon).copied().unwrap_or(0) + committed,
            factories: self.factories + committed - machines,
            steel: self.steel + committed - steel - machines,
            oil: raw.get(&Resource::Oil).copied().unwrap_or(0)
                + committed * industry::oil_per_batch(self.nuclear)
                - machines,
            nuclear: self.nuclear,
        }
    }

    fn change(
        &self,
        raw: &BTreeMap<Resource, i32>,
        chips: i32,
        machines: i32,
        steel: i32,
    ) -> Option<Self> {
        let held = self.chips + chips;
        let batches = industry::chip_batches(held) - industry::chip_batches(self.chips);
        let oil = machines + batches * industry::oil_per_batch(self.nuclear);
        let next = Self {
            steel: self.steel.saturating_sub(steel + machines + batches),
            factories: self.factories.saturating_sub(machines + batches),
            chips: held,
            covered_chips: self.covered_chips.min(held),
            ..*self
        };
        // Even filling the second slot needs the first slot's batch to be supplied.
        if chips > 0 {
            if self.fabs == 0 {
                return None;
            }
            let inputs = self.fab_inputs(raw, machines, steel);
            if held > inputs.capacity() {
                return None;
            }
        } else if (oil > 0 && raw.get(&Resource::Oil).copied().unwrap_or(0) < oil)
            || (machines + batches > 0 && next.factories < 0)
            || (steel + machines + batches > 0 && next.steel < 0)
        {
            return None;
        }
        Some(next)
    }

    fn apply(&mut self, next: Self, raw: &mut BTreeMap<Resource, i32>) {
        let released = industry::chip_batches(self.chips) - industry::chip_batches(next.chips);
        if released != 0 {
            *raw.entry(Resource::Silicon).or_default() += released;
        }
        let oil = next.factories - self.factories + released * i32::from(!self.nuclear);
        if oil != 0 {
            *raw.entry(Resource::Oil).or_default() += oil;
        }
        *self = next;
    }
}

/// Aircraft resolve after city spending. Keep Works capacity separate from the raw inputs.
pub(crate) struct AirBudget {
    raw: BTreeMap<Resource, i32>,
    works: i32,
    machines: MachineBudget,
}

impl AirBudget {
    pub(crate) fn after(view: &PlayerView, orders: &[Order]) -> Self {
        budget(view, orders).1
    }

    pub(crate) fn can_add_chip(&self) -> bool {
        self.machines.change(&self.raw, 1, 0, 0).is_some()
    }

    pub(crate) fn spare_munitions(&self) -> i32 {
        self.works
            .min(self.raw.get(&Resource::Coal).copied().unwrap_or(0))
            .min(self.raw.get(&Resource::Niter).copied().unwrap_or(0))
            .max(0)
    }

    pub(crate) fn reserve(
        &mut self,
        view: &PlayerView,
        plane: &legatum_core::view::AircraftView,
        to: legatum_core::UnitKind,
    ) -> bool {
        let rules = view.rule_experiments;
        let from = plane.kind;
        // A shortage only blocks a material that the new aircraft keeps.
        if rules.industry
            && (industry::unit_manufactured_needs(to).any(|good| {
                plane.unsupplied_manufactured == Some(good) || plane.also_unsupplied == Some(good)
            }) || (industry::unit_machines_need(to)
                && (view
                    .industry
                    .as_ref()
                    .is_none_or(|iv| iv.machines_supply < 1)
                    || plane.unsupplied == Some(Resource::Oil)
                    || plane.unsupplied_steel)))
        {
            return false;
        }
        let need = resources::unit_upgrade_need_for(rules, from, to);
        let adds_munitions = rules.industry
            && legatum_core::industry::unit_munitions_need(to)
            && !legatum_core::industry::unit_munitions_need(from);
        if (adds_munitions && self.spare_munitions() == 0)
            || need.is_some_and(|r| self.raw.get(&r).copied().unwrap_or(0) <= 0)
        {
            return false;
        }
        if rules.industry {
            let chips = i32::from(industry::unit_microchips_need(to))
                - i32::from(industry::unit_microchips_need(from));
            let machines = i32::from(industry::unit_machines_need(to))
                - i32::from(industry::unit_machines_need(from));
            let Some(next) = self.machines.change(&self.raw, chips, machines, 0) else {
                return false;
            };
            self.machines.apply(next, &mut self.raw);
        }
        if adds_munitions {
            self.works -= 1;
            for r in [Resource::Niter, Resource::Coal] {
                *self.raw.entry(r).or_default() -= 1;
            }
        }
        if let Some(r) = need {
            *self.raw.entry(r).or_default() -= 1;
        }
        true
    }
}

/// Gold above its quote that `u`'s upgrade may cost once earlier upgrades have `freed` supply: core
/// then takes it on to the newest form that supply allows, every step paid for.
fn longer_upgrade_cost(view: &PlayerView, u: &UnitView, freed: &[Resource]) -> i32 {
    let (Some(quoted_to), Some(quote), false) = (u.upgrade_to, u.upgrade_cost, freed.is_empty())
    else {
        return 0;
    };
    let rules = view.rule_experiments;
    let techs = view.research.known.iter().copied().collect();
    let faction = view.faction_of(view.me);
    let longer = legatum_core::rules::units::supplied_upgrade_plan_for(
        faction,
        rules,
        &techs,
        u.kind,
        |to| {
            to == quoted_to
                || resources::unit_need_in(rules, to).is_some_and(|r| freed.contains(&r))
        },
    );
    longer.map_or(0, |(_, _, price)| (price.total - quote).max(0))
}

/// Drop orders that together would start more supply users than are spare, in resolution
/// order: unit and Siege upgrades first, then city orders in list order, then aircraft upgrades
/// by aircraft id. Keeping a city's current build is free; replacing it gives back the supply it
/// held.
pub(crate) fn within_budget(view: &PlayerView, orders: Vec<Order>) -> Vec<Order> {
    if view.supply.is_empty() {
        return orders;
    }
    let (keep, _, _) = budget(view, &orders);
    orders
        .into_iter()
        .zip(keep)
        .filter_map(|(o, k)| k.then_some(o))
        .collect()
}

/// Spare supply per resource once `orders` (trimmed by [`within_budget`]) have taken theirs.
pub(crate) fn spare_after(view: &PlayerView, orders: &[Order]) -> BTreeMap<Resource, i32> {
    budget(view, orders).1.raw
}

/// Spare per-resource supply and spare `Machines` once `orders` (trimmed by [`within_budget`])
/// have taken theirs. Uses the same single accounting path as [`within_budget`].
pub(crate) fn spare_after_with_machines(
    view: &PlayerView,
    orders: &[Order],
) -> (BTreeMap<Resource, i32>, i32) {
    let (_, spare, machines) = budget(view, orders);
    (spare.raw, machines)
}

/// Team slot used by an ordinary diplomatic order for first-order-per-pair precedence.
/// Call IDs are distinct from treaty proposals and never consume the ally's team slot.
fn diplomatic_other_team(
    view: &PlayerView,
    my_team: legatum_core::TeamId,
    order: &Order,
) -> Option<legatum_core::TeamId> {
    match order {
        Order::DeclareWar { against, .. } => Some(*against),
        Order::BreakTreaty { with, .. } => Some(*with),
        Order::ProposeTreaty { to, .. } | Order::ProposeSettlement { to, .. } => Some(*to),
        Order::RespondToProposal { proposal, .. } | Order::WithdrawProposal { proposal } => {
            let p = view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)?;
            Some(if my_team == p.from { p.to } else { p.from })
        }
        _ => None,
    }
}

/// Teams that `orders` will put us at immediate (surprise) War with before upgrades, purchases,
/// and production resolve — using core's typed `view.diplomacy.actions` preview (which already
/// enforces legality, peace guarantees, alliance conflicts, `effective_turn`, and
/// defensive ally `new_wars`) and `chosen_orders` first-order-per-pair precedence.
fn immediate_war_teams(view: &PlayerView, orders: &[Order]) -> Vec<legatum_core::TeamId> {
    let Some(my_team) = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map(|p| p.team)
    else {
        return Vec::new();
    };
    let mut seen_targets = Vec::new();
    let mut war_teams = Vec::new();
    for order in orders {
        let Some(other) = diplomatic_other_team(view, my_team, order) else {
            continue;
        };
        if seen_targets.contains(&other) {
            continue;
        }
        seen_targets.push(other);
        let Order::DeclareWar { .. } = order else {
            continue;
        };
        let Some(action) = view.diplomacy.actions.iter().find(|a| {
            a.order == *order && a.blocked_reason.is_none() && a.effective_turn == view.turn
        }) else {
            continue;
        };
        if !war_teams.contains(&other) {
            war_teams.push(other);
        }
        for nw in &action.new_wars {
            let foe = if nw.team == my_team {
                Some(nw.enemy)
            } else if nw.enemy == my_team {
                Some(nw.team)
            } else {
                None
            };
            if let Some(foe) = foe
                && !war_teams.contains(&foe)
            {
                war_teams.push(foe);
            }
        }
    }
    war_teams
}

/// Which orders fit the spare supply, and what is left after them (see [`within_budget`]).
fn budget(view: &PlayerView, orders: &[Order]) -> (Vec<bool>, AirBudget, i32) {
    let mut spare = spare(view);
    // Surprise War declarations resolve before upgrades, purchases, and production, cancelling
    // active strategic resource leases (both imports and exports) with the target and any
    // defensive ally drawn in at once. Lost imports always reduce spare; freed export capacity is
    // capped by what surviving outgoing nominal leases reallocate from our own deposit supply.
    let war_teams = immediate_war_teams(view, orders);
    if !war_teams.is_empty() {
        let my_team = view
            .players
            .iter()
            .find(|p| p.id == view.me)
            .map(|p| p.team);
        let is_war_player = |pid: legatum_core::PlayerId| {
            view.players
                .iter()
                .any(|p| p.id == pid && war_teams.contains(&p.team))
        };
        for s in &view.supply {
            let res = s.resource;
            let mut imported_before = 0;
            let mut exported_before = 0;
            let mut lost_import = 0;
            for &(counterparty, r, delta) in &view.diplomacy.effective_resource_transfers {
                if r != res {
                    continue;
                }
                if delta > 0 {
                    imported_before += delta;
                    if is_war_player(counterparty) {
                        lost_import += delta;
                    }
                } else if delta < 0 {
                    exported_before += -delta;
                }
            }
            let newly_blocked_deposit_supply: i32 = s
                .deposits
                .iter()
                .filter(|d| {
                    !d.blocked
                        && d.supply > 0
                        && !view.cities.iter().any(|c| c.pos == d.hex)
                        && view
                            .units
                            .iter()
                            .any(|u| u.pos == d.hex && u.military && is_war_player(u.owner))
                })
                .map(|d| d.supply)
                .sum();
            let freed_export = if exported_before > 0 {
                let deposit_supply_before =
                    (s.supplied.total - imported_before + exported_before).max(0);
                let deposit_supply_after =
                    (deposit_supply_before - newly_blocked_deposit_supply).max(0);
                let surviving_nominal_exports: i32 = view
                    .diplomacy
                    .resource_deals
                    .iter()
                    .filter(|d| {
                        d.from == view.me
                            && d.resource == res
                            && d.turns_left > 0
                            && d.amount > 0
                            && view.players.iter().any(|p| {
                                p.id == d.to
                                    && p.alive
                                    && !war_teams.contains(&p.team)
                                    && my_team.is_none_or(|mt| !view.teams_at_war(mt, p.team))
                            })
                    })
                    .map(|d| d.amount)
                    .sum();
                let exported_after = deposit_supply_after.min(surviving_nominal_exports);
                (exported_before - exported_after).max(0)
            } else {
                0
            };
            let net_change = freed_export - lost_import - newly_blocked_deposit_supply;
            if net_change != 0 {
                *spare.entry(res).or_default() += net_change;
            }
        }
    }
    let mut keep = vec![true; orders.len()];
    let industry = view.rule_experiments.industry;
    let mut machines = MachineBudget {
        steel: view
            .industry
            .as_ref()
            .map_or(i32::MAX, |ind| ind.steel_spare()),
        factories: view.industry.as_ref().map_or(i32::MAX, |ind| {
            ind.factory_cities.len() as i32 * industry::MACHINES_PER_FACTORY
                - ind.machines_used
                - ind.machines_reserved
        }),
        covered_chips: view
            .industry
            .as_ref()
            .map_or(0, industry::IndustryView::covered_chips),
        chips: view
            .industry
            .as_ref()
            .map_or(0, |ind| ind.microchips_used + ind.microchips_reserved),
        fabs: view
            .industry
            .as_ref()
            .map_or(0, |ind| ind.chip_fab_cities.len() as i32),
        nuclear: view
            .industry
            .as_ref()
            .is_some_and(|ind| ind.nuclear_fission),
    };
    if let Some(ind) = &view.industry {
        spare.entry(Resource::Oil).or_insert(ind.machines_spare());
    }
    let mut munitions_works_spare = view.industry.as_ref().map_or(i32::MAX, |ind| {
        ind.munitions_cities.len() as i32 * legatum_core::industry::MUNITIONS_PER_WORKS
            - ind.munitions_used
            - ind.munitions_reserved
    });
    // Munitions use both inputs on demand. Check them together before spending either.
    let adjust_inputs = |spare: &mut BTreeMap<Resource, i32>, delta: i32| {
        if delta == 0 {
            return true;
        }
        let inputs = [Resource::Niter, Resource::Coal];
        if delta < 0
            && inputs
                .iter()
                .any(|r| spare.get(r).copied().unwrap_or(0) < -delta)
        {
            return false;
        }
        for r in inputs {
            *spare.entry(r).or_default() += delta;
        }
        true
    };
    let take = |spare: &mut BTreeMap<Resource, i32>, need: Option<Resource>| {
        let Some(r) = need else { return true };
        let left = spare.entry(r).or_default();
        if *left < 1 {
            return false;
        }
        *left -= 1;
        true
    };
    // What earlier upgrades here hand back, and the Gold left once every order is paid.
    let mut freed: Vec<Resource> = Vec::new();
    let mut gold_spare = None;
    for (i, order) in orders.iter().enumerate() {
        let Order::UpgradeUnit { unit } = order else {
            continue;
        };
        let Some(u) = view.units.iter().find(|u| u.id == *unit) else {
            continue;
        };
        let extra = longer_upgrade_cost(view, u, &freed);
        if extra > 0 {
            let left = gold_spare.get_or_insert_with(|| {
                view.economy.gold - crate::air::planned_gold_spent(view, orders)
            });
            if extra > *left {
                keep[i] = false;
                continue;
            }
            *left -= extra;
        }
        let need = u.upgrade_need;
        if industry && let Some(to) = u.upgrade_to {
            let from_steel = legatum_core::industry::unit_steel_need(u.kind);
            let from_mun = legatum_core::industry::unit_munitions_need(u.kind);
            let from_mach = legatum_core::industry::unit_machines_need(u.kind);
            let to_steel = legatum_core::industry::unit_steel_need(to);
            let to_mun = legatum_core::industry::unit_munitions_need(to);
            let to_mach = legatum_core::industry::unit_machines_need(to);
            let siege_rel = i32::from(
                u.siege
                    && legatum_core::data::SIEGE_USES_IRON
                    && legatum_core::data::built_in_siege(to),
            );
            let steel_cost = i32::from(to_steel) - i32::from(from_steel) - siege_rel;
            let mun_cost = i32::from(to_mun) - i32::from(from_mun);
            let mach_cost = i32::from(to_mach) - i32::from(from_mach);
            let raw_ok = need.is_none_or(|r| spare.get(&r).copied().unwrap_or(0) >= 1);
            let chips = i32::from(industry::unit_microchips_need(to))
                - i32::from(industry::unit_microchips_need(u.kind));
            let Some(next) = machines.change(&spare, chips, mach_cost, steel_cost) else {
                keep[i] = false;
                continue;
            };
            if (mun_cost > 0 && munitions_works_spare < mun_cost)
                || !raw_ok
                || !adjust_inputs(&mut spare, -mun_cost)
            {
                keep[i] = false;
            } else {
                machines.apply(next, &mut spare);
                munitions_works_spare -= mun_cost;
                let _ = take(&mut spare, need);
            }
        } else {
            keep[i] = take(&mut spare, need);
        }
        if keep[i]
            && let Some(held) = resources::unit_need_in(view.rule_experiments, u.kind)
            && u.upgrade_to
                .is_some_and(|to| resources::unit_need_in(view.rule_experiments, to) != Some(held))
        {
            freed.push(held);
        }
    }
    // Core reserves supply for unit upgrades before Siege purchases, regardless of their
    // position in the order list. The Siege pass must spend from the same remaining budget.
    for (i, order) in orders.iter().enumerate() {
        if matches!(order, Order::UpgradeSiege { .. }) {
            if industry && legatum_core::data::SIEGE_USES_IRON {
                if machines.steel < 1 {
                    keep[i] = false;
                } else {
                    machines.steel -= 1;
                }
            } else {
                keep[i] = take(&mut spare, resources::siege_need());
            }
        } else if let Order::RemoveSiege { unit } = order
            && view
                .units
                .iter()
                .any(|u| u.id == *unit && u.owner == view.me && u.siege)
        {
            if industry && legatum_core::data::SIEGE_USES_IRON {
                machines.steel += 1;
            } else if let Some(r) = resources::siege_need() {
                *spare.entry(r).or_default() += 1;
            }
        }
    }
    // Which build each city holds supply for, as earlier orders change it.
    let mut producing: BTreeMap<legatum_core::CityId, Option<ProductionItem>> = BTreeMap::new();
    for (i, order) in orders.iter().enumerate() {
        let (id, item, buy) = match order {
            Order::SetProduction { city, item } => (*city, Some(*item), false),
            Order::SetProductionQueue { city, queue } => (*city, queue.first().copied(), false),
            Order::BuyItem { city, item } => (*city, Some(*item), true),
            _ => continue,
        };
        let Some(current) = city(view, id)
            .and_then(|c| c.detail.as_ref())
            .map(|d| *producing.entry(id).or_insert(d.producing))
        else {
            continue;
        };
        // Buying the unit a city is training does not end that build: the city trains another,
        // which keeps its hold, so the bought unit needs supply of its own.
        if current == item
            && !(buy
                && item.is_some_and(|it| {
                    matches!(it, ProductionItem::Unit { .. }) || industry::is_processor(it)
                }))
        {
            continue;
        }
        let item_machines =
            industry && item.is_some_and(legatum_core::industry::item_machines_need);
        let item_munitions =
            industry && item.is_some_and(legatum_core::industry::item_munitions_need);
        let plant = Some(ProductionItem::Building {
            building: legatum_core::BuildingKind::HaberBoschPlant,
        });
        let steel_for = |it: Option<ProductionItem>| {
            if industry && it == plant {
                legatum_core::industry::STEEL_PER_FORGE
            } else {
                i32::from(industry && it.is_some_and(industry::item_steel_need))
            }
        };
        // Buying a different item leaves the current production reservation intact.
        let released = if buy { None } else { current };
        let freed = released.and_then(|it| item_need_for_view(view, it));
        let freed_machines =
            industry && released.is_some_and(legatum_core::industry::item_machines_need);
        let freed_munitions =
            industry && released.is_some_and(legatum_core::industry::item_munitions_need);
        let steel_delta = steel_for(released) - steel_for(item);
        let machine_delta = i32::from(freed_machines) - i32::from(item_machines);
        let munitions_delta = i32::from(freed_munitions) - i32::from(item_munitions);
        let chips = i32::from(industry && item.is_some_and(industry::item_microchips_need))
            - i32::from(industry && released.is_some_and(industry::item_microchips_need));
        let Some(next) = machines.change(&spare, chips, -machine_delta, -steel_delta) else {
            keep[i] = false;
            continue;
        };
        if munitions_delta < 0 && munitions_works_spare < -munitions_delta {
            keep[i] = false;
            continue;
        }
        // A city switching from Fertilizer Works can reuse its Niter, and vice versa.
        if let Some(r) = freed {
            *spare.entry(r).or_default() += 1;
        }
        let inputs_ok = adjust_inputs(&mut spare, munitions_delta);
        let pending = || {
            view.cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.id != id
                        && producing
                            .get(&c.id)
                            .copied()
                            .unwrap_or_else(|| c.detail.as_ref().and_then(|d| d.producing))
                            == item
                })
                .count() as i32
        };
        let processor_ok = !industry
            || match item {
                Some(ProductionItem::Building {
                    building: legatum_core::BuildingKind::MunitionsWorks,
                }) => industry::works_blocker(
                    spare.get(&Resource::Niter).copied().unwrap_or(0),
                    spare.get(&Resource::Coal).copied().unwrap_or(0),
                    munitions_works_spare
                        + munitions_delta
                        + pending() * industry::MUNITIONS_PER_WORKS,
                )
                .is_none(),
                Some(ProductionItem::Building {
                    building: legatum_core::BuildingKind::ChipFab,
                }) => machines
                    .fab_inputs(&spare, -machine_delta, -steel_delta)
                    .new_fab_blocker(pending())
                    .is_none(),
                _ => true,
            };
        keep[i] = inputs_ok
            && processor_ok
            && take(&mut spare, item.and_then(|it| item_need_for_view(view, it)));
        if keep[i] {
            if !buy {
                producing.insert(id, item);
            }
            machines.apply(next, &mut spare);
            if buy && industry {
                if current == item && item.is_some_and(industry::is_processor) {
                    producing.insert(id, None);
                }
                match item {
                    Some(ProductionItem::Building {
                        building: legatum_core::BuildingKind::MunitionsWorks,
                    }) => munitions_works_spare += industry::MUNITIONS_PER_WORKS,
                    Some(ProductionItem::Building {
                        building: legatum_core::BuildingKind::ChipFab,
                    }) => machines.fabs += 1,
                    _ => {}
                }
            }
            munitions_works_spare = munitions_works_spare.saturating_add(munitions_delta);
        } else {
            if let Some(r) = freed {
                *spare.entry(r).or_default() -= 1;
            }
            if inputs_ok && munitions_delta != 0 {
                for r in [Resource::Niter, Resource::Coal] {
                    *spare.entry(r).or_default() -= munitions_delta;
                }
            }
        }
    }
    // Aircraft upgrade in the ranged phase, after city orders, in aircraft id order.
    let mut upgrades: Vec<_> = orders
        .iter()
        .enumerate()
        .filter_map(|(i, o)| match o {
            Order::UpgradeAircraft { plane, to } => Some((*plane, *to, i)),
            _ => None,
        })
        .collect();
    upgrades.sort();
    let mut air = AirBudget {
        raw: spare,
        works: munitions_works_spare,
        machines,
    };
    for (plane, via, i) in upgrades {
        if let Some(a) = view.aircraft.iter().find(|a| a.id == plane)
            && let Some(opt) = a
                .upgrade_options
                .iter()
                .find(|o| via.is_none_or(|v| o.via == v))
        {
            keep[i] = air.reserve(view, a, opt.to);
        }
    }
    let remaining = if industry {
        air.machines.spare(&air.raw)
    } else {
        i32::MAX
    };
    (keep, air, remaining)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::view::SiegeOffer;
    use legatum_core::{Breakdown, BuildingKind, UnitId, UnitKind};

    #[test]
    fn siege_and_city_orders_share_iron_after_a_build_in_progress_holds_its_one() {
        let mut view = ViewBuilder::new(20, 20)
            .city(1, ME, off(4, 4), 3)
            .city(2, ME, off(8, 4), 3)
            .unit(1, ME, UnitKind::Spearman, off(4, 4))
            .build();
        view.supply.push(resources::SupplyView {
            resource: Resource::Iron,
            revealed_by: None,
            revealed: true,
            supplied: Breakdown {
                total: 6,
                parts: vec![],
            },
            deposits: vec![],
            used: Breakdown {
                total: 4,
                parts: vec![],
            },
            idle: vec![],
            undelivered: Vec::new(),
            held: vec!["University in Bellinzona".into()],
            spare: 1,
        });
        view.units
            .iter_mut()
            .find(|u| u.id == UnitId(1))
            .unwrap()
            .siege_offer = Some(
            SiegeOffer {
                price: Breakdown {
                    total: 160,
                    parts: vec![],
                },
                blocker: None,
                waits_for_gold: false,
            }
            .into(),
        );
        let siege = Order::UpgradeSiege { unit: UnitId(1) };
        let university = Order::SetProduction {
            city: legatum_core::CityId(2),
            item: ProductionItem::Building {
                building: BuildingKind::University,
            },
        };
        assert_eq!(
            within_budget(&view, vec![siege.clone(), university]),
            vec![siege.clone()]
        );
        view.supply[0].spare = 0;
        assert!(within_budget(&view, vec![siege]).is_empty());
    }

    #[test]
    fn siege_purchase_cannot_spend_iron_reserved_by_a_unit_upgrade() {
        let mut view = ViewBuilder::new(12, 12)
            .unit(1, ME, UnitKind::Spearman, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(6, 5))
            .build();
        view.units[0].upgrade_need = Some(Resource::Iron);
        view.supply.push(resources::SupplyView {
            resource: Resource::Iron,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: Vec::new(),
            used: Default::default(),
            idle: Vec::new(),
            undelivered: Vec::new(),
            held: Vec::new(),
            spare: 1,
        });
        let orders = vec![
            Order::UpgradeSiege {
                unit: legatum_core::UnitId(2),
            },
            Order::UpgradeUnit {
                unit: legatum_core::UnitId(1),
            },
        ];
        assert_eq!(
            within_budget(&view, orders),
            vec![Order::UpgradeUnit {
                unit: legatum_core::UnitId(1)
            }]
        );
    }

    /// A Musketman's upgrade hands back its Niter, which takes the Phalangite's past Pikeman to
    /// Musketman at a higher price than its quote. It waits a turn unless the Gold covers that.
    #[test]
    fn an_upgrade_freeing_supply_raises_the_price_of_the_next() {
        let mut view = ViewBuilder::new(12, 12)
            .unit(1, ME, UnitKind::Musketman, off(5, 5))
            .unit(2, ME, UnitKind::Phalangite, off(6, 5))
            .build();
        view.research.known = legatum_core::TechId::ALL.to_vec();
        view.units[0].upgrade_to = Some(UnitKind::Rifleman);
        view.units[0].upgrade_cost = Some(100);
        view.units[1].upgrade_to = Some(UnitKind::Pikeman);
        view.units[1].upgrade_cost = Some(60);
        view.supply.push(resources::SupplyView {
            resource: Resource::Niter,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: Vec::new(),
            used: Default::default(),
            idle: Vec::new(),
            undelivered: Vec::new(),
            held: Vec::new(),
            spare: 0,
        });
        let up = |id| Order::UpgradeUnit { unit: UnitId(id) };
        view.economy.gold = 160;
        assert_eq!(within_budget(&view, vec![up(1), up(2)]), vec![up(1)]);
        assert_eq!(within_budget(&view, vec![up(2), up(1)]), vec![up(2), up(1)]);
        view.economy.gold = 1000;
        assert_eq!(within_budget(&view, vec![up(1), up(2)]), vec![up(1), up(2)]);
    }

    /// Aircraft upgrade after city orders, in aircraft id order, each taking one spare of the
    /// form it becomes.
    #[test]
    fn aircraft_upgrades_share_the_spare_in_aircraft_id_order() {
        let mut view = ViewBuilder::new(12, 12)
            .city(1, ME, off(5, 5), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Biplane, 1)
            .build();
        for plane in &mut view.aircraft {
            plane.upgrade_options = vec![legatum_core::view::AircraftUpgradeOption {
                via: UnitKind::Fighter,
                to: UnitKind::StealthFighter,
                cost: 100,
            }];
        }
        view.supply.push(resources::SupplyView {
            resource: Resource::Silicon,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: Vec::new(),
            used: Default::default(),
            idle: Vec::new(),
            undelivered: Vec::new(),
            held: Vec::new(),
            spare: 1,
        });
        let upgrade = |id| Order::UpgradeAircraft {
            plane: UnitId(id),
            to: None,
        };
        assert_eq!(
            within_budget(&view, vec![upgrade(31), upgrade(30)]),
            vec![upgrade(30)]
        );
        assert_eq!(spare_after(&view, &[upgrade(30)])[&Resource::Silicon], 0);

        view.rule_experiments.industry = true;
        view.industry = Some(legatum_core::industry::IndustryView {
            munitions_cities: vec![legatum_core::CityId(1)],
            munitions_used: 1,
            factory_cities: vec![legatum_core::CityId(1), legatum_core::CityId(2)],
            chip_fab_cities: vec![legatum_core::CityId(1)],
            steel_supply: 2,
            machines_used: 2,
            ..Default::default()
        });
        for a in &mut view.aircraft {
            a.upgrade_options[0].via = UnitKind::Bomber;
            a.upgrade_options[0].to = UnitKind::StealthBomber;
        }
        for r in [Resource::Coal, Resource::Niter] {
            let mut row = view.supply[0].clone();
            row.resource = r;
            row.spare = 2;
            view.supply.push(row);
        }
        let mut oil = view.supply[0].clone();
        oil.resource = Resource::Oil;
        oil.spare = 1;
        view.supply.push(oil);
        view.supply[0].spare = 2;
        assert_eq!(
            within_budget(&view, vec![upgrade(31), upgrade(30)]),
            vec![upgrade(30)]
        );
        let left = spare_after(&view, &[upgrade(30), upgrade(31)]);
        for r in [Resource::Coal, Resource::Niter, Resource::Silicon] {
            assert_eq!(left[&r], 1);
        }
        // Both Biplanes can share one Fab. The first reuses its Machine, the
        // second frees another. With no spare Oil this requires Nuclear Fission.
        view.industry.as_mut().unwrap().munitions_used = 0;
        view.supply[3].spare = 0;
        assert!(within_budget(&view, vec![upgrade(30)]).is_empty());
        view.industry.as_mut().unwrap().nuclear_fission = true;
        let upgrades = vec![upgrade(31), upgrade(30)];
        assert_eq!(within_budget(&view, upgrades.clone()), upgrades);
        let (left, machines) = spare_after_with_machines(&view, &upgrades);
        assert_eq!(left[&Resource::Silicon], 1);
        assert_eq!(left[&Resource::Oil], 1);
        assert_eq!(machines, 1);
        view.supply[1].spare = 0;
        assert!(within_budget(&view, vec![upgrade(30)]).is_empty());
        assert_eq!(spare_after(&view, &[upgrade(30)])[&Resource::Silicon], 2);
    }

    #[test]
    fn a_running_fab_can_fill_its_second_slot_despite_a_younger_idle_tank() {
        let raw = BTreeMap::from([(Resource::Oil, -1), (Resource::Silicon, 0)]);
        let mut budget = MachineBudget {
            steel: -1,
            factories: -1,
            fabs: 1,
            chips: 1,
            covered_chips: 1,
            nuclear: false,
        };
        let full = budget.change(&raw, 1, 0, 0).unwrap();
        assert!(full.change(&raw, 1, 0, 0).is_none());
        budget.covered_chips = 0;
        assert!(budget.change(&raw, 1, 0, 0).is_none());
    }

    #[test]
    fn one_batch_covers_two_city_orders_and_replacing_both_releases_it() {
        use legatum_core::CityId;
        let mut view = ViewBuilder::new(12, 12)
            .city(1, ME, off(3, 5), 8)
            .city(2, ME, off(8, 5), 8)
            .build();
        view.rule_experiments.industry = true;
        view.industry = Some(industry::IndustryView {
            factory_cities: vec![CityId(1)],
            chip_fab_cities: vec![CityId(2)],
            steel_supply: 1,
            ..Default::default()
        });
        for (resource, spare) in [(Resource::Oil, 2), (Resource::Silicon, 1)] {
            view.supply.push(resources::SupplyView {
                resource,
                revealed_by: None,
                revealed: true,
                supplied: Default::default(),
                deposits: vec![],
                used: Default::default(),
                idle: vec![],
                undelivered: vec![],
                held: vec![],
                spare,
            });
        }
        let drone = ProductionItem::Unit {
            unit: UnitKind::CombatDrone,
        };
        let start = |city| Order::SetProduction {
            city: CityId(city),
            item: drone,
        };
        let clear = |city| Order::SetProductionQueue {
            city: CityId(city),
            queue: vec![],
        };
        let buy = Order::BuyItem {
            city: CityId(1),
            item: drone,
        };
        let both = vec![start(1), start(2)];
        assert_eq!(within_budget(&view, vec![start(1), start(2), buy]), both);
        let (left, machines) = spare_after_with_machines(&view, &[start(1), start(2), clear(2)]);
        assert_eq!(
            (left[&Resource::Oil], left[&Resource::Silicon], machines),
            (0, 0, 0)
        );
        let (left, machines) =
            spare_after_with_machines(&view, &[start(1), start(2), clear(2), clear(1)]);
        assert_eq!(
            (left[&Resource::Oil], left[&Resource::Silicon], machines),
            (2, 1, 1)
        );
    }

    #[test]
    fn an_unsupplied_unit_is_weighed_a_quarter_weaker() {
        let mut v = ViewBuilder::new(20, 20)
            .unit(1, ENEMY, UnitKind::Pikeman, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(6, 5))
            .build();
        let faction = v.faction_of(ENEMY);
        let supplied = v.units.iter().find(|u| u.id.0 == 1).unwrap().clone();
        let base = data::unit_stats_for(faction, UnitKind::Pikeman).strength;
        let mut short = supplied.clone();
        short.unsupplied = Some(Resource::Iron);
        assert_eq!(
            attack_total(faction, &supplied, 100) - attack_total(faction, &short, 100),
            resources::unsupplied_penalty(base)
        );
        assert_eq!(
            defense_total(faction, &supplied, 100, Terrain::Plains, 0)
                - defense_total(faction, &short, 100, Terrain::Plains, 0),
            resources::unsupplied_penalty(base)
        );
        assert!(power(&short) < power(&supplied));
        assert_eq!(
            power(&short),
            power(&supplied) - resources::unsupplied_penalty(base)
        );
        // A unit that needs nothing is never docked.
        let spearman = v.units.iter_mut().find(|u| u.id.0 == 2).unwrap();
        let before = power(spearman);
        spearman.unsupplied = None;
        assert_eq!(power(spearman), before);
    }

    #[test]
    fn post_fusion_stock_exchange_needs_no_oil_in_filter_or_budget() {
        let stock_exchange = ProductionItem::Building {
            building: BuildingKind::StockExchange,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let market = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&[
                legatum_core::TechId::Electricity,
                legatum_core::TechId::Combustion,
                legatum_core::TechId::FusionPower,
            ])
            .city(1, ME, off(4, 4), 8)
            .city(2, ME, off(8, 4), 8)
            .build();
        view.supply.push(resources::SupplyView {
            resource: Resource::Oil,
            revealed_by: Some(legatum_core::TechId::Combustion),
            revealed: true,
            supplied: Breakdown {
                total: 2,
                parts: vec![],
            },
            deposits: vec![],
            used: Breakdown {
                total: 2,
                parts: vec![],
            },
            idle: vec![],
            undelivered: Vec::new(),
            held: vec![],
            spare: 0,
        });
        // Add a post-Fusion Stock Exchange option (core sets supply_need = None) at 0 spare Oil.
        let mut opt = view.cities[0].detail.as_ref().unwrap().options[0].clone();
        opt.item = stock_exchange;
        opt.supply_need = None;
        opt.resource_blocker = None;
        view.cities[0].detail.as_mut().unwrap().options.push(opt);
        assert!(
            affordable(&view).cities[0]
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .any(|o| o.item == stock_exchange),
            "post-Fusion Stock Exchange must not be filtered out for want of Oil"
        );

        // At 0 spare Oil, post-Fusion Stock Exchange production and buy both pass.
        let set_se = Order::SetProduction {
            city: legatum_core::CityId(1),
            item: stock_exchange,
        };
        let buy_se = Order::BuyItem {
            city: legatum_core::CityId(2),
            item: stock_exchange,
        };
        assert_eq!(
            within_budget(&view, vec![set_se.clone(), buy_se.clone()]),
            vec![set_se.clone(), buy_se]
        );

        // Replacing an in-progress post-Fusion Stock Exchange must not credit spare Oil.
        view.cities[0].detail.as_mut().unwrap().producing = Some(stock_exchange);
        let switch_to_market = Order::SetProduction {
            city: legatum_core::CityId(1),
            item: market,
        };
        let train_tank = Order::SetProduction {
            city: legatum_core::CityId(2),
            item: early_tank,
        };
        assert_eq!(
            within_budget(&view, vec![switch_to_market.clone(), train_tank.clone()]),
            vec![switch_to_market]
        );

        // With 1 spare Oil, a post-Fusion Stock Exchange plus a subsequent Oil user both pass.
        view.cities[0].detail.as_mut().unwrap().producing = None;
        view.supply[0].spare = 1;
        assert_eq!(
            within_budget(&view, vec![set_se.clone(), train_tank.clone()]),
            vec![set_se, train_tank]
        );
    }

    #[test]
    fn surprise_war_deducts_effective_lease_delivery_and_matches_core_timing() {
        use legatum_core::diplomacy::{ActiveResourceDeal, RelationState, SecurityTreaty};
        use legatum_core::game::new_game;
        use legatum_core::rules::resolve_turn;
        use legatum_core::state::GameSetup;
        use legatum_core::view::player_view;
        use legatum_core::{Event, PlayerId, TeamId, TechId, UnitKind};

        let make_state = |p0_iron: usize, p1_iron: usize, p2_iron: usize| {
            // P0 can still supply P2 without crossing P1's territory during war.
            let mut setup = GameSetup::all_ai(14);
            setup.deals = true;
            setup.players.truncate(3);
            setup.players[0].faction = Faction::Athens;
            setup.players[1].faction = Faction::Egypt;
            setup.players[2].faction = Faction::India;
            let mut state = new_game(&setup);
            for p in &mut state.players {
                p.gold = 2000;
                p.techs.insert(TechId::BronzeWorking);
                p.techs.insert(TechId::IronWorking);
                p.techs.insert(TechId::Mathematics);
            }
            crate::fixture::connect_markets(&mut state);
            // Clear natural Iron deposits so supply counts are deterministic.
            for tile in &mut state.map.tiles {
                if tile.resource == Some(Resource::Iron) {
                    tile.resource = None;
                }
            }
            let place_iron =
                |state: &mut legatum_core::GameState, owner: PlayerId, count: usize| {
                    let mut placed = 0;
                    for tile in &mut state.map.tiles {
                        if placed >= count {
                            break;
                        }
                        if tile.owner == Some(owner)
                            && tile.terrain.is_land()
                            && tile.resource.is_none()
                        {
                            tile.resource = Some(Resource::Iron);
                            placed += 1;
                        }
                    }
                    assert_eq!(placed, count, "could not place {count} Iron for {owner:?}");
                };
            place_iron(&mut state, PlayerId(0), p0_iron);
            place_iron(&mut state, PlayerId(1), p1_iron);
            place_iron(&mut state, PlayerId(2), p2_iron);

            // Ensure P0 has a Spearman on its capital ready to upgrade into an Iron-needing unit.
            let cap_pos = state
                .cities
                .values()
                .find(|c| c.owner == PlayerId(0))
                .unwrap()
                .pos;
            let uid = state
                .units
                .values()
                .find(|u| u.owner == PlayerId(0) && u.kind == UnitKind::Spearman)
                .unwrap()
                .id;
            state
                .units
                .retain(|id, u| *id == uid || !(u.owner == PlayerId(0) && u.pos == cap_pos));
            state.units.get_mut(&uid).unwrap().pos = cap_pos;
            if let Some(d) = state.diplomacy.as_mut() {
                d.contacts = None;
            }
            (state, uid)
        };

        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let p2 = PlayerId(2);

        // Case 1: Partially supplied lease — 1 domestic Iron deposit (2 supply) + a 5-Iron
        // contractual lease from P1 whose sole deposit supplies only 2 Iron (effective delivery 2,
        // total spare 4). Subtracting contractual 5 would underflow to -1 and drop a legal upgrade.
        let (mut state, uid) = make_state(1, 1, 0);
        state
            .diplomacy
            .as_mut()
            .unwrap()
            .resource_deals
            .push(ActiveResourceDeal {
                from: p1,
                to: p0,
                resource: Resource::Iron,
                amount: 5, // contractual 5, but P1 only has 1 deposit (2 supply) -> delivers 2
                turns_left: 30,
            });
        let view = player_view(&state, p0);
        let iron = view
            .supply
            .iter()
            .find(|s| s.resource == Resource::Iron)
            .unwrap();
        assert_eq!(iron.spare, 4, "2 domestic + 2 effective leased = 4 spare");
        let war_p1 = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let upgrade = Order::UpgradeUnit { unit: uid };
        // Surprise war deducts only the 2 effectively delivered Iron, leaving 2 domestic Iron.
        assert_eq!(
            spare_after(&view, std::slice::from_ref(&war_p1))[&Resource::Iron],
            2
        );
        assert_eq!(
            within_budget(&view, vec![war_p1.clone(), upgrade.clone()]),
            vec![war_p1.clone(), upgrade.clone()]
        );
        let (_, events) = resolve_turn(
            &state,
            &BTreeMap::from([(p0, vec![war_p1.clone(), upgrade.clone()])]),
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "domestic Iron must still fund upgrade after surprise war: {events:?}"
        );

        // Case 2: Interrupted lease delivering 0 (P1 has no Iron deposits) — surprise war deducts 0.
        for tile in &mut state.map.tiles {
            if tile.owner == Some(p1) && tile.resource == Some(Resource::Iron) {
                tile.resource = None;
            }
        }
        let view_zero = player_view(&state, p0);
        assert_eq!(
            spare_after(&view_zero, std::slice::from_ref(&war_p1))[&Resource::Iron],
            2
        );
        assert_eq!(
            within_budget(&view_zero, vec![war_p1.clone(), upgrade.clone()]),
            vec![war_p1, upgrade]
        );

        // Case 3: Alliance breach (boundary war) — 0 domestic Iron + 1 leased from Allied P1.
        // Because war on an ally takes effect at the turn boundary, the lease still funds this
        // turn's upgrade in both core and within_budget.
        let (mut ally_state, ally_uid) = make_state(0, 1, 0);
        {
            let d = ally_state.diplomacy.as_mut().unwrap();
            let rel = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(1)))
                .unwrap();
            rel.state = RelationState::Alliance;
            rel.security = Some(SecurityTreaty {
                id: 1,
                started_turn: 1,
                protected_until: 1,
                coalition_target: None,
            });
            d.resource_deals.push(ActiveResourceDeal {
                from: p1,
                to: p0,
                resource: Resource::Iron,
                amount: 1,
                turns_left: 30,
            });
        }
        let ally_view = player_view(&ally_state, p0);
        let breach_p1 = Order::DeclareWar {
            against: TeamId(1),
            breach: true,
        };
        let ally_upgrade = Order::UpgradeUnit { unit: ally_uid };
        assert_eq!(
            within_budget(&ally_view, vec![breach_p1.clone(), ally_upgrade.clone()]),
            vec![breach_p1.clone(), ally_upgrade.clone()]
        );
        let (_, ally_events) = resolve_turn(
            &ally_state,
            &BTreeMap::from([(p0, vec![breach_p1, ally_upgrade])]),
        );
        assert!(
            !ally_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "alliance breach resolves at turn boundary so current-turn upgrade succeeds: {ally_events:?}"
        );

        // Case 4: Eligible defensive ally drawn into surprise war — P0 leases 1 Iron from P2,
        // P2 is allied with P1, and P0 declares surprise war on P1. Core brings P2 into War at
        // once and cancels P2's Iron lease before upgrades; within_budget drops the doomed upgrade.
        let (mut def_state, def_uid) = make_state(0, 0, 1);
        {
            let d = def_state.diplomacy.as_mut().unwrap();
            let rel = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(1), TeamId(2)))
                .unwrap();
            rel.state = RelationState::Alliance;
            rel.security = Some(SecurityTreaty {
                id: 1,
                started_turn: 1,
                protected_until: 1,
                coalition_target: None,
            });
            d.resource_deals.push(ActiveResourceDeal {
                from: p2,
                to: p0,
                resource: Resource::Iron,
                amount: 1,
                turns_left: 30,
            });
        }
        let def_view = player_view(&def_state, p0);
        let war_on_p1 = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let def_upgrade = Order::UpgradeUnit { unit: def_uid };
        assert_eq!(
            spare_after(&def_view, std::slice::from_ref(&war_on_p1))[&Resource::Iron],
            0
        );
        assert_eq!(
            within_budget(&def_view, vec![war_on_p1.clone(), def_upgrade.clone()]),
            vec![war_on_p1.clone()]
        );
        // Confirm against core that submitting both indeed fails the upgrade.
        let (after_def, def_events) = resolve_turn(
            &def_state,
            &BTreeMap::from([(p0, vec![war_on_p1, def_upgrade])]),
        );
        assert!(after_def.at_war(p0, p2));
        assert!(
            def_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "core must reject upgrade when defensive ally's lease is cancelled by surprise war"
        );

        // Case 5: Duplicate factions on different teams — Egypt A (P1) supplies 1 Iron while we
        // declare surprise war on Egypt B (P2). Typed PlayerId identity keeps Egypt A's lease.
        let (mut dup_state, dup_uid) = make_state(0, 1, 0);
        dup_state.players[1].faction = Faction::Egypt;
        dup_state.players[2].faction = Faction::Egypt;
        dup_state
            .diplomacy
            .as_mut()
            .unwrap()
            .resource_deals
            .push(ActiveResourceDeal {
                from: p1,
                to: p0,
                resource: Resource::Iron,
                amount: 1,
                turns_left: 30,
            });
        let dup_view = player_view(&dup_state, p0);
        let war_on_p2 = Order::DeclareWar {
            against: TeamId(2),
            breach: false,
        };
        let dup_upgrade = Order::UpgradeUnit { unit: dup_uid };
        assert_eq!(
            spare_after(&dup_view, std::slice::from_ref(&war_on_p2))[&Resource::Iron],
            1
        );
        assert_eq!(
            within_budget(&dup_view, vec![war_on_p2.clone(), dup_upgrade.clone()]),
            vec![war_on_p2.clone(), dup_upgrade.clone()]
        );
        let (_, dup_events) = resolve_turn(
            &dup_state,
            &BTreeMap::from([(p0, vec![war_on_p2, dup_upgrade])]),
        );
        assert!(
            !dup_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "war on duplicate-faction Egypt B must not cancel Egypt A's Iron lease: {dup_events:?}"
        );

        // Case 6: Blocked declaration (guaranteed peace) & superseded declaration (an earlier
        // diplomatic order to the same team wins `chosen_orders`) — neither cancels the lease.
        let (mut blocked_state, blocked_uid) = make_state(0, 1, 0);
        {
            let d = blocked_state.diplomacy.as_mut().unwrap();
            let rel = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(1)))
                .unwrap();
            rel.guarantee_until = blocked_state.turn + 5;
            d.resource_deals.push(ActiveResourceDeal {
                from: p1,
                to: p0,
                resource: Resource::Iron,
                amount: 1,
                turns_left: 30,
            });
        }
        let blocked_view = player_view(&blocked_state, p0);
        let blocked_war = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let blocked_upgrade = Order::UpgradeUnit { unit: blocked_uid };
        assert_eq!(
            spare_after(&blocked_view, std::slice::from_ref(&blocked_war))[&Resource::Iron],
            1
        );
        assert_eq!(
            within_budget(
                &blocked_view,
                vec![blocked_war.clone(), blocked_upgrade.clone()]
            ),
            vec![blocked_war, blocked_upgrade.clone()]
        );

        // Superseded DeclareWar: ProposeTreaty(OpenBorders) to Team 1 appears first, so core's
        // `chosen_orders` picks ProposeTreaty and skips DeclareWar; the lease stays active.
        blocked_state
            .diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)))
            .unwrap()
            .guarantee_until = 0;
        let super_view = player_view(&blocked_state, p0);
        let first_order = Order::ProposeTreaty {
            to: TeamId(1),
            kind: legatum_core::diplomacy::TreatyKind::OpenBorders,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let second_war = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        assert_eq!(
            spare_after(&super_view, &[first_order.clone(), second_war.clone()])[&Resource::Iron],
            1
        );
        assert!(
            within_budget(
                &super_view,
                vec![first_order, second_war, blocked_upgrade.clone()]
            )
            .contains(&blocked_upgrade)
        );

        // Case 7: Bidirectional leases (export + import with the same surprise-war target) —
        // P0 has 1 domestic Iron deposit (2 supply), exports 2 Iron to P1, and imports 1 Iron
        // from P1 (spare = 2 - 2 + 1 = 1 before war). Surprise war cancels both leases, restoring
        // the 2 exported Iron while dropping the 1 imported Iron (spare = 2 after war), so the
        // legal upgrade passes in both `within_budget` and `resolve_turn`.
        let (mut bi_state, bi_uid) = make_state(1, 1, 0);
        {
            let d = bi_state.diplomacy.as_mut().unwrap();
            d.resource_deals.push(ActiveResourceDeal {
                from: p0,
                to: p1,
                resource: Resource::Iron,
                amount: 2,
                turns_left: 30,
            });
            d.resource_deals.push(ActiveResourceDeal {
                from: p1,
                to: p0,
                resource: Resource::Iron,
                amount: 1,
                turns_left: 30,
            });
        }
        let bi_view = player_view(&bi_state, p0);
        let bi_iron = bi_view
            .supply
            .iter()
            .find(|s| s.resource == Resource::Iron)
            .unwrap();
        assert_eq!(bi_iron.spare, 1, "2 domestic - 2 exported + 1 imported = 1");
        let bi_war = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let bi_upgrade = Order::UpgradeUnit { unit: bi_uid };
        assert_eq!(
            spare_after(&bi_view, std::slice::from_ref(&bi_war))[&Resource::Iron],
            2
        );
        assert_eq!(
            within_budget(&bi_view, vec![bi_war.clone(), bi_upgrade.clone()]),
            vec![bi_war.clone(), bi_upgrade.clone()]
        );
        let (_, bi_events) =
            resolve_turn(&bi_state, &BTreeMap::from([(p0, vec![bi_war, bi_upgrade])]));
        assert!(
            !bi_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "cancelling both export and import must leave domestic Iron available for upgrade: {bi_events:?}"
        );

        // Case 8: Surviving export reallocation — P0 has 1 domestic Iron deposit (2 supply) and
        // two nominal 2-Iron exports: first to war target P1 (delivering 2), second to peaceful P2
        // (delivering 0). Surprise war cancels P1's lease, and core immediately reallocates all 2
        // Iron to surviving contract P2, so actual spare stays 0 and the upgrade must be dropped.
        let (mut realloc_state, realloc_uid) = make_state(1, 0, 0);
        {
            let d = realloc_state.diplomacy.as_mut().unwrap();
            d.resource_deals.push(ActiveResourceDeal {
                from: p0,
                to: p1,
                resource: Resource::Iron,
                amount: 2,
                turns_left: 30,
            });
            d.resource_deals.push(ActiveResourceDeal {
                from: p0,
                to: p2,
                resource: Resource::Iron,
                amount: 2,
                turns_left: 30,
            });
        }
        let realloc_view = player_view(&realloc_state, p0);
        let realloc_iron = realloc_view
            .supply
            .iter()
            .find(|s| s.resource == Resource::Iron)
            .unwrap();
        assert_eq!(realloc_iron.spare, 0, "2 domestic - 2 exported to P1 = 0");
        let realloc_war = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let realloc_upgrade = Order::UpgradeUnit { unit: realloc_uid };
        assert_eq!(
            spare_after(&realloc_view, std::slice::from_ref(&realloc_war))[&Resource::Iron],
            0
        );
        assert_eq!(
            within_budget(
                &realloc_view,
                vec![realloc_war.clone(), realloc_upgrade.clone()]
            ),
            vec![realloc_war.clone()]
        );
        let (_, realloc_events) = resolve_turn(
            &realloc_state,
            &BTreeMap::from([(p0, vec![realloc_war, realloc_upgrade])]),
        );
        assert!(
            realloc_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "core must reallocate freed Iron to surviving P2 contract and reject upgrade"
        );

        // Case 9: Open Borders military unit occupying our non-city Iron deposit while we export
        // that deposit's Iron to that partner — surprise war makes the occupier hostile (blocking
        // the deposit) and cancels the export, so spare stays 0 and the upgrade must be dropped.
        let (mut occ_state, occ_uid) = make_state(0, 0, 0);
        let p0_cap = occ_state
            .cities
            .values()
            .find(|c| c.owner == p0)
            .unwrap()
            .pos;
        let non_city_iron_hex = occ_state
            .map
            .hexes()
            .find(|&h| {
                h != p0_cap
                    && occ_state.map.get(h).is_some_and(|t| {
                        t.owner == Some(p0) && t.terrain.is_land() && t.resource.is_none()
                    })
            })
            .expect("P0 has a non-city land tile");
        occ_state.map.get_mut(non_city_iron_hex).unwrap().resource = Some(Resource::Iron);
        // Move P1's starting military unit onto that non-city Iron deposit under Open Borders.
        let p1_unit_id = occ_state
            .units
            .values()
            .find(|u| u.owner == p1 && u.kind == UnitKind::Spearman)
            .unwrap()
            .id;
        occ_state.units.get_mut(&p1_unit_id).unwrap().pos = non_city_iron_hex;
        {
            let d = occ_state.diplomacy.as_mut().unwrap();
            d.open_borders.insert((TeamId(0), TeamId(1)));
            d.resource_deals.push(ActiveResourceDeal {
                from: p0,
                to: p1,
                resource: Resource::Iron,
                amount: 2,
                turns_left: 30,
            });
        }
        let occ_view = player_view(&occ_state, p0);
        let occ_iron = occ_view
            .supply
            .iter()
            .find(|s| s.resource == Resource::Iron)
            .unwrap();
        assert_eq!(occ_iron.spare, 0, "2 domestic - 2 exported to P1 = 0");
        let occ_war = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let occ_upgrade = Order::UpgradeUnit { unit: occ_uid };
        assert_eq!(
            spare_after(&occ_view, std::slice::from_ref(&occ_war))[&Resource::Iron],
            0
        );
        assert_eq!(
            within_budget(&occ_view, vec![occ_war.clone(), occ_upgrade.clone()]),
            vec![occ_war.clone()]
        );
        let (_, occ_events) = resolve_turn(
            &occ_state,
            &BTreeMap::from([(p0, vec![occ_war, occ_upgrade])]),
        );
        assert!(
            occ_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == p0)),
            "core must block occupied non-city Iron deposit on surprise war and reject upgrade"
        );
    }

    #[test]
    fn industry_budget_prevents_steel_munitions_overspend_and_uses_steel_for_siege() {
        use legatum_core::CityId;
        let mut view = ViewBuilder::new(12, 12)
            .city(1, ME, off(3, 3), 5)
            .city(2, ME, off(8, 3), 5)
            .city(3, ME, off(3, 8), 5)
            .unit(1, ME, UnitKind::Phalangite, off(3, 4))
            .build();
        view.rule_experiments.industry = true;
        view.industry = Some(legatum_core::industry::IndustryView {
            steel_supply: 1,
            forge_cities: vec![CityId(1)],
            munitions_cities: vec![CityId(1)],
            munitions_supply: 2,
            niter_for_munitions: 3,
            coal_available: 3,
            ..Default::default()
        });
        view.supply = vec![
            resources::SupplyView {
                resource: Resource::Iron,
                revealed_by: None,
                revealed: true,
                supplied: Default::default(),
                deposits: Vec::new(),
                used: Default::default(),
                idle: Vec::new(),
                undelivered: Vec::new(),
                held: Vec::new(),
                spare: 0,
            },
            resources::SupplyView {
                resource: Resource::Niter,
                revealed_by: None,
                revealed: true,
                supplied: Default::default(),
                deposits: Vec::new(),
                used: Default::default(),
                idle: Vec::new(),
                undelivered: Vec::new(),
                held: Vec::new(),
                spare: 3,
            },
            resources::SupplyView {
                resource: Resource::Coal,
                revealed_by: None,
                revealed: true,
                supplied: Default::default(),
                deposits: Vec::new(),
                used: Default::default(),
                idle: Vec::new(),
                undelivered: Vec::new(),
                held: Vec::new(),
                spare: 3,
            },
        ]
        .into();

        // The first Works already covers two pairs. Buying another uses the last
        // possible expansion, even though no soldier has drawn Munitions yet.
        let buy = |city| Order::BuyItem {
            city: CityId(city),
            item: ProductionItem::Building {
                building: legatum_core::BuildingKind::MunitionsWorks,
            },
        };
        assert_eq!(within_budget(&view, vec![buy(2), buy(3)]), vec![buy(2)]);

        // 1. Two cities ordering Knights on 1 Steel: only the first stays in budget.
        let knights = vec![
            Order::SetProduction {
                city: CityId(1),
                item: ProductionItem::Unit {
                    unit: UnitKind::Knight,
                },
            },
            Order::SetProduction {
                city: CityId(2),
                item: ProductionItem::Unit {
                    unit: UnitKind::Knight,
                },
            },
        ];
        assert_eq!(within_budget(&view, knights.clone()).len(), 1);

        // A single Works can arm two of these units, even with inputs for all three.
        let guns = [
            UnitKind::Musketman,
            UnitKind::FieldCannon,
            UnitKind::Rifleman,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, unit)| Order::SetProduction {
            city: CityId(i as u32 + 1),
            item: ProductionItem::Unit { unit },
        })
        .collect::<Vec<_>>();
        assert_eq!(within_budget(&view, guns.clone()), guns[..2]);
        for r in [Resource::Niter, Resource::Coal] {
            let sv = view.supply.iter_mut().find(|s| s.resource == r).unwrap();
            sv.spare = 1;
            assert_eq!(within_budget(&view, guns.clone()), guns[..1]);
            view.supply
                .iter_mut()
                .find(|s| s.resource == r)
                .unwrap()
                .spare = 3;
        }

        // 3. Industry Siege uses Steel (not raw Iron): succeeds with 0 raw Iron and 1 spare Steel,
        // and blocks a competing Knight build in the same turn.
        let siege_and_knight = vec![
            Order::UpgradeSiege { unit: UnitId(1) },
            Order::SetProduction {
                city: CityId(1),
                item: ProductionItem::Unit {
                    unit: UnitKind::Knight,
                },
            },
        ];
        assert_eq!(
            within_budget(&view, siege_and_knight),
            vec![Order::UpgradeSiege { unit: UnitId(1) }]
        );
    }
}
