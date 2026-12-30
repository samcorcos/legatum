//! What materials are worth (user, 2026-10-19: resources are a core reason for war; 2026-10-22:
//! each era is defined by its resource; 2026-12-30: they pile up and each use costs a lump).
//!
//! One list prices everything: the uses the empire would make of a raw resource in the next
//! [`HORIZON`] turns, best first, each worth the Production per turn it adds. Those uses are
//! cities ready for a key building that needs it (its yield, priced like the tile score), units
//! waiting to upgrade (the stronger unit's premium), new units, aircraft, and what the works can
//! turn into goods. The stock pays for the first ones, so more of a resource is worth the next
//! ones in line, and nothing once every use is covered.
//!
//! A deposit is worth the uses its income pays for over the horizon. A lump in a deal is worth
//! the uses it pays for now. Only public facts and the seat's own view are read: a rival's loss
//! comes from its visible units.

use crate::supply::{PLAN_TURNS, Stock};
use legatum_core::data;
use legatum_core::experiments::RuleExperiments;
use legatum_core::industry;
use legatum_core::resources::{self, Resource};
use legatum_core::stockpile::COST;
use legatum_core::view::CityView;
use legatum_core::{
    BuildingKind, Faction, Hex, PlayerId, PlayerView, SupplyKind, UnitKind, Yields,
};
use std::collections::BTreeMap;

/// Turns over which a deposit's income is counted.
const HORIZON: i32 = 30;
/// Units an empire may train per city over the horizon, and so the goods it can use.
const UNITS_PER_CITY: usize = 3;
/// What one use of a works' input is worth, in Production per turn.
const WORKS_INPUT_WORTH: i32 = 5;

/// The key buildings that use `resource` under `rules`.
fn tiers_in(rules: RuleExperiments, resource: Resource) -> impl Iterator<Item = BuildingKind> {
    resources::SUPPLY_TIERS
        .into_iter()
        .filter(move |&b| resources::building_need_with_techs(rules, false, b) == Some(resource))
}

/// A yield in Production per turn, priced like the tile score (Food 4, Production 3, Gold 2,
/// Science 3, over Production's 3).
fn production_worth(y: Yields) -> i32 {
    ((4 * y.food + 3 * y.production + 2 * y.gold + 3 * y.science) / 3).max(1)
}

/// Production per turn one building tier gives. In `industry` mode, `Factory` (and its
/// `Forge` prerequisite) carries strategic `Steel`/`Machines` value even when its Production yield
/// is stripped (Egypt).
fn building_worth(rules: RuleExperiments, faction: Faction, building: BuildingKind) -> i32 {
    let base = production_worth(rules.building_stats_for(faction, building).yields);
    if rules.industry {
        match building {
            BuildingKind::Factory => base.max(10) + 4,
            BuildingKind::Forge => base.max(6),
            // One Farm is the conservative price when the city is unknown.
            BuildingKind::FertilizerWorks => production_worth(Yields::new(
                legatum_core::economy::FOOD_PER_FERTILIZED_FARM,
                0,
                0,
                0,
            )),
            _ => base,
        }
    } else {
        base
    }
}

/// The uses waiting for a resource now, each worth Production per turn. None until it is revealed.
struct Waiting {
    /// Cities ready for a key building (one technology away counts half).
    buildings: Vec<i32>,
    /// Units whose upgrade needs it, each worth its strength premium.
    upgrades: Vec<i32>,
}

/// Food prospects survive the affordability filter: an empire with no Niter
/// sees no Works build options, precisely when it should consider a plant.
fn fertilizer_prospects(view: &PlayerView) -> impl Iterator<Item = i32> + '_ {
    view.cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter_map(|c| c.detail.as_ref())
        .filter(|d| {
            data::has_building(&d.buildings, BuildingKind::Mill)
                && !data::has_building(&d.buildings, BuildingKind::FertilizerWorks)
                && !matches!(
                    d.producing,
                    Some(legatum_core::ProductionItem::Building {
                        building: BuildingKind::FertilizerWorks
                    })
                )
        })
        .map(|d| {
            d.options
                .iter()
                .find_map(|o| o.fertilizer_food)
                .unwrap_or_else(|| {
                    d.yields
                        .worked
                        .iter()
                        .filter_map(|&h| view.tile(h))
                        .filter_map(|t| t.improvement)
                        .filter(|i| i.kind == legatum_core::ImprovementKind::Farm && !i.pillaged)
                        .count() as i32
                        * legatum_core::economy::FOOD_PER_FERTILIZED_FARM
                })
        })
        .filter(|&food| food > 0)
}

/// Two orders for the same Haber–Bosch Plant would both answer one shortage, so only one is
/// under way at a time. It is worth the Niter it makes less the Steel it stops.
pub(crate) fn plant_value(view: &PlayerView, orders: &[legatum_core::Order]) -> i32 {
    let under_way = view.cities.iter().any(|c| {
        c.owner == view.me && effective_city_producing(c, orders) == Some(industry::PLANT)
    }) || orders.iter().any(
        |o| matches!(o, legatum_core::Order::BuyItem { item, .. } if *item == industry::PLANT),
    );
    if view.industry.is_none() || under_way {
        return 0;
    }
    // Steel is made from Iron one for one.
    let gain = own_gain(view, Resource::Niter, industry::NITER_PER_PLANT)
        - own_loss(view, Resource::Iron, industry::STEEL_PER_FORGE);
    (gain * PLANT_VALUE_PER_PRODUCTION).max(0)
}

/// Build score of a Haber–Bosch Plant per Production per turn its Niter is worth.
const PLANT_VALUE_PER_PRODUCTION: i32 = 30;

/// What comes in each turn before the works take their share.
fn gross_income(view: &PlayerView, kind: SupplyKind) -> i32 {
    view.stockpiles
        .iter()
        .find(|s| s.kind == kind)
        .map_or(0, |s| {
            s.income
                .parts
                .iter()
                .map(|(_, n)| n)
                .filter(|n| **n > 0)
                .sum()
        })
}

/// What the empire can spend of `kind` over the next `turns`.
fn supply_over(view: &PlayerView, stock: &Stock, kind: SupplyKind, turns: i32) -> i32 {
    (stock.free(kind) + gross_income(view, kind) * turns).max(0)
}

/// How many runs a turn the inputs of a works can feed, from income and what has piled up.
pub(crate) fn runs_supported(view: &PlayerView, stock: &Stock, inputs: &[SupplyKind]) -> i32 {
    inputs
        .iter()
        .map(|&kind| supply_over(view, stock, kind, HORIZON) / HORIZON)
        .min()
        .unwrap_or(0)
}

fn waiting(view: &PlayerView, resource: Resource) -> Option<Waiting> {
    let kind = SupplyKind::from_resource(resource)?;
    if !view.stockpiles.iter().any(|s| s.kind == kind && s.revealed) {
        return None;
    }
    let rules = view.rule_experiments;
    let faction = view.faction_of(view.me);
    let own_cities = || {
        view.cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| c.detail.as_ref().map(|d| (c, d)))
    };
    let mut buildings = Vec::new();
    for building in tiers_in(rules, resource).filter(|building| {
        !view
            .research
            .known
            .contains(&legatum_core::TechId::FusionPower)
            || !resources::fusion_waives(*building)
    }) {
        let tech = data::building_requires(rules, building);
        let known = knows(view, tech);
        let soon = known
            || tech.is_some_and(|t| {
                view.research.queue.contains(&t)
                    || view.research.current == Some(t)
                    || view.era_of(view.me) + 1 >= legatum_core::eras::era_of_tech(t)
            });
        if !soon {
            continue;
        }
        if building == BuildingKind::FertilizerWorks {
            buildings.extend(
                fertilizer_prospects(view).map(|food| production_worth(Yields::new(food, 0, 0, 0))),
            );
            continue;
        }
        let gate = rules.building_min_population(building);
        let below = data::building_predecessor(building);
        let item = legatum_core::ProductionItem::Building { building };
        let ready = own_cities()
            .filter(|(c, d)| {
                c.population >= gate - i32::from(!known)
                    && below.is_none_or(|b| data::has_building(&d.buildings, b))
                    && !data::has_building(&d.buildings, building)
                    // A build in progress has set its share aside already.
                    && d.producing != Some(item)
            })
            .count();
        let ready = if known { ready } else { ready / 2 };
        buildings.extend(std::iter::repeat_n(
            building_worth(rules, faction, building),
            ready,
        ));
    }
    let upgrades = view
        .units
        .iter()
        .filter(|u| u.owner == view.me)
        .filter_map(|u| {
            let to = data::unit_stats(u.kind).upgrades_to?;
            (knows(view, data::unit_requires(rules, to))
                && industry::upgrade_supply_needs(rules, u.kind, to).contains(&kind))
            .then(|| (strength_premium_milli(faction, u.kind, to) / 1000).max(1))
        })
        .collect();
    Some(Waiting {
        buildings,
        upgrades,
    })
}

fn knows(view: &PlayerView, tech: Option<legatum_core::TechId>) -> bool {
    tech.is_none_or(|t| view.research.known.contains(&t))
}

/// Uses still to come over the horizon: new units, aircraft and inputs for the works.
fn prospects(view: &PlayerView, resource: Resource, kind: SupplyKind) -> Vec<i32> {
    let rules = view.rule_experiments;
    let mut other = Vec::new();
    if rules.industry {
        other.extend(std::iter::repeat_n(
            WORKS_INPUT_WORTH,
            works_uses(view, kind) as usize,
        ));
    } else {
        let recruit = UnitKind::ALL
            .into_iter()
            .filter(|&u| {
                data::unit_stats(u).military
                    && !data::is_aircraft(u)
                    && resources::unit_need(u) == Some(resource)
                    && knows(view, data::unit_requires(rules, u))
            })
            .filter_map(|to| {
                let from = UnitKind::ALL
                    .into_iter()
                    .find(|f| data::unit_stats(*f).upgrades_to == Some(to))?;
                Some((strength_premium_milli(view.faction_of(view.me), from, to) / 1000).max(1))
            })
            .max();
        if let Some(worth) = recruit {
            let cities = view.cities.iter().filter(|c| c.owner == view.me).count();
            other.extend(std::iter::repeat_n(worth, cities * UNITS_PER_CITY));
        }
        if resource == Resource::Oil && view.research.known.contains(&legatum_core::TechId::Flight)
        {
            other.extend(aircraft_prospects(view));
        }
    }
    other
}

/// Uses of a raw input the works can turn into goods over the horizon: as fast as the works that
/// stand (and those the empire could build) run, while their partner input lasts, and no more
/// than the empire has a use for.
fn works_uses(view: &PlayerView, kind: SupplyKind) -> i32 {
    use SupplyKind as S;
    let Some(ind) = &view.industry else { return 0 };
    let stock = Stock::of(view);
    let own = || {
        view.cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| c.detail.as_ref().map(|d| (c, d)))
    };
    let wanted = (own().count() * UNITS_PER_CITY) as i32;
    let has = |building| {
        own()
            .filter(|(_, d)| data::has_building(&d.buildings, building))
            .count() as i32
    };
    // Cities that could still build one.
    let sites = |building| {
        let gate = view.rule_experiments.building_min_population(building);
        own()
            .filter(|(c, d)| c.population >= gate && !data::has_building(&d.buildings, building))
            .count() as i32
    };
    let runs = |works: i32, rate: i32, good, made: i32| {
        (works * rate * HORIZON / COST).min((wanted - stock.uses(good)).max(0) / made)
    };
    let machines = || {
        let planned = has(BuildingKind::Forge) - has(BuildingKind::Factory);
        let factories = ind.factory_cities.len() as i32 + planned.max(0) / 2;
        runs(factories, industry::MACHINES_PER_FACTORY, S::Machines, 1)
    };
    let chips = || {
        if !view
            .research
            .known
            .contains(&legatum_core::TechId::Semiconductors)
        {
            return 0;
        }
        let fabs = ind.chip_fab_cities.len().max(
            ind.factory_cities
                .len()
                .min(sites(BuildingKind::ChipFab) as usize),
        );
        runs(fabs as i32, 1, S::Microchips, industry::MICROCHIPS_PER_FAB)
    };
    match kind {
        S::Iron => runs(
            has(BuildingKind::Forge),
            industry::STEEL_PER_FORGE,
            S::Steel,
            1,
        ),
        S::Niter | S::Coal => {
            let works = ind.munitions_cities.len() as i32 + sites(BuildingKind::MunitionsWorks);
            // Keep an incentive to find the first deposit, but let an empire trade the Coal it
            // can't use for the Niter it lacks.
            let partner = if kind == S::Coal { S::Niter } else { S::Coal };
            runs(works, industry::MUNITIONS_PER_WORKS, S::Munitions, 1)
                .min((supply_over(view, &stock, partner, HORIZON) / COST).max(1))
        }
        S::Oil => {
            let oil_in_chips = !view
                .research
                .known
                .contains(&legatum_core::TechId::NuclearFission);
            machines() + if oil_in_chips { chips() } else { 0 }
        }
        S::Silicon => chips(),
        _ => 0,
    }
}

/// One plane for each city that has none based there or in production.
fn aircraft_prospects(view: &PlayerView) -> Vec<i32> {
    let building = |c: &CityView| {
        c.detail.as_ref().is_some_and(|d| {
            matches!(d.producing, Some(legatum_core::ProductionItem::Unit { unit }) if data::is_aircraft(unit))
        })
    };
    let own: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let based = view.aircraft.iter().filter(|a| a.owner == view.me).count();
    let vacancies = own
        .len()
        .saturating_sub(based + own.iter().filter(|c| building(c)).count());
    let mut worth: Vec<i32> = own
        .into_iter()
        .filter(|c| !building(c))
        .map(|c| {
            [
                UnitKind::Biplane,
                UnitKind::Bomber,
                UnitKind::JetBomber,
                UnitKind::Fighter,
                UnitKind::JetFighter,
            ]
            .into_iter()
            .map(|unit| crate::air::production_value_with_policy(view, c, unit, 0, &[]) / 300)
            .max()
            .unwrap_or(0)
        })
        .filter(|worth| *worth > 0)
        .collect();
    worth.sort_unstable_by(|a, b| b.cmp(a));
    worth.truncate(vacancies);
    worth
}

/// The use that has to wait when one of the uses the stock covers soon goes elsewhere. 0 when
/// there is enough for every one of the `users`.
fn displaced(view: &PlayerView, resource: Resource, mut users: Vec<i32>) -> i32 {
    let Some(kind) = SupplyKind::from_resource(resource) else {
        return 0;
    };
    users.sort_unstable_by(|a, b| b.cmp(a));
    let covered = Stock::of(view).uses_soon(kind).max(1);
    users.get(covered as usize - 1).copied().unwrap_or(0)
}

/// Value of the best building or upgrade that waits when an aircraft takes the Oil.
pub(crate) fn aircraft_oil_opportunity(view: &PlayerView, war_percent: i32) -> i32 {
    let Some(d) = waiting(view, Resource::Oil) else {
        return 0;
    };
    let percent = if at_war(view) { war_percent } else { 100 };
    let mut users = d.buildings;
    users.extend(d.upgrades.into_iter().map(|value| value * percent / 100));
    displaced(view, Resource::Oil, users)
}

fn at_war(view: &PlayerView) -> bool {
    view.players
        .iter()
        .any(|p| p.alive && !view.same_team(view.me, p.id) && view.at_war(view.me, p.id))
}

/// Every use of one resource, best first, and what pays for them.
struct Priced {
    uses: Vec<i32>,
    /// What the empire can spend within [`HORIZON`] and within [`PLAN_TURNS`].
    horizon: i32,
    plan: i32,
}

impl Priced {
    fn of(view: &PlayerView, resource: Resource) -> Option<Self> {
        let kind = SupplyKind::from_resource(resource)?;
        let now = waiting(view, resource)?;
        let mut uses = [now.buildings, now.upgrades, prospects(view, resource, kind)].concat();
        uses.sort_unstable_by(|a, b| b.cmp(a));
        let stock = Stock::of(view);
        Some(Self {
            uses,
            horizon: supply_over(view, &stock, kind, HORIZON),
            plan: supply_over(view, &stock, kind, PLAN_TURNS),
        })
    }

    /// Production per turn, in thousandths, of the uses paid for by the units of the resource
    /// from the `from`th to the `to`th. Part of a use counts in proportion, so the value of
    /// each further unit never rises.
    fn milli(&self, from: i32, to: i32) -> i32 {
        self.uses
            .iter()
            .enumerate()
            .map(|(i, worth)| {
                let start = i as i32 * COST;
                let units = (to.min(start + COST) - from.max(start)).max(0);
                worth * units * 1000 / COST
            })
            .sum()
    }

    /// Income arrives over the whole horizon, so on average its uses count for half of it.
    fn income(&self, from: i32, to: i32) -> i32 {
        self.milli(from, to) / 2000
    }

    fn unmet(&self) -> i32 {
        (self.uses.len() as i32 - self.horizon / COST).max(0)
    }
}

/// The planner's lazy memo of [`Priced`] for the five raw resources. The view is fixed for the
/// life of a planner, so each resource's uses are too.
#[derive(Default)]
pub(crate) struct SupplyDemandCache {
    slots: std::cell::RefCell<BTreeMap<Resource, Option<Priced>>>,
}

impl SupplyDemandCache {
    fn with(&self, view: &PlayerView, resource: Resource, f: impl FnOnce(&Priced) -> i32) -> i32 {
        self.slots
            .borrow_mut()
            .entry(resource)
            .or_insert_with(|| Priced::of(view, resource))
            .as_ref()
            .map_or(0, f)
    }
}

/// Production per turn that `per_turn` more income of `resource` is worth to this seat.
pub(crate) fn own_gain(view: &PlayerView, resource: Resource, per_turn: i32) -> i32 {
    own_gain_cached(view, &SupplyDemandCache::default(), resource, per_turn)
}

pub(crate) fn own_gain_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
    per_turn: i32,
) -> i32 {
    cache.with(view, resource, |p| {
        p.income(p.horizon, p.horizon + per_turn * HORIZON)
    })
}

/// Production per turn that losing `per_turn` income of `resource` costs this seat.
fn own_loss(view: &PlayerView, resource: Resource, per_turn: i32) -> i32 {
    own_loss_cached(view, &SupplyDemandCache::default(), resource, per_turn)
}

pub(crate) fn own_loss_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
    per_turn: i32,
) -> i32 {
    cache.with(view, resource, |p| {
        p.income(p.horizon - per_turn * HORIZON, p.horizon)
    })
}

/// Production per turn, in thousandths, that a lump of `amount` adds (or, when negative, gives
/// up) once `already` more has come in (or gone) this turn. Income of the next few turns counts
/// as held, so nothing is paid for a lump the empire is about to have anyway. Read as one curve
/// that only flattens, a lump is never worth more to buy than to keep.
pub(crate) fn lump_milli_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
    already: i32,
    amount: i32,
) -> i32 {
    cache.with(view, resource, |p| {
        let now = p.plan + already;
        p.milli(now.min(now + amount), now.max(now + amount))
    })
}

/// Uses of `resource` nothing will pay for within the horizon.
pub(crate) fn unmet_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
) -> i32 {
    cache.with(view, resource, Priced::unmet)
}

/// This seat's era resource has uses its stock and income will not pay for.
pub(crate) fn short_cached(view: &PlayerView, cache: &SupplyDemandCache) -> bool {
    resources::era_resource(view.era_of(view.me))
        .is_some_and(|resource| unmet_cached(view, cache, resource) > 0)
}

/// Effective active production for `c` after applying any `SetProduction` / `SetProductionQueue`
/// orders in `orders`, distinguishing an explicit empty-queue clear (`Some(None)`) from no order.
pub(crate) fn effective_city_producing(
    c: &CityView,
    orders: &[legatum_core::Order],
) -> Option<legatum_core::ProductionItem> {
    orders
        .iter()
        .rev()
        .find_map(|o| match o {
            legatum_core::Order::SetProduction { city, item } if *city == c.id => Some(Some(*item)),
            legatum_core::Order::SetProductionQueue { city, queue } if *city == c.id => {
                Some(queue.first().copied())
            }
            _ => None,
        })
        .unwrap_or_else(|| c.detail.as_ref().and_then(|d| d.producing))
}

/// How many uses of Oil (in Industry, of the Machines Armour shares) to keep for Bombers once
/// `AirPower` is known or being researched. Bombers based, in production after `orders` or bought
/// this turn count. In Industry one working Factory city needs an open hangar, and nothing is
/// kept while no Bomber can be armed.
pub(crate) fn bomber_reserve(view: &PlayerView, orders: &[legatum_core::Order]) -> i32 {
    use legatum_core::{Order, ProductionItem, TechId};
    if !view.research.known.contains(&TechId::AirPower)
        && view.research.current != Some(TechId::AirPower)
    {
        return 0;
    }
    let own_cities = || view.cities.iter().filter(|c| c.owner == view.me);
    let bought = |wanted: fn(UnitKind) -> bool| {
        orders.iter().filter_map(move |o| match o {
            Order::BuyItem {
                city,
                item: ProductionItem::Unit { unit },
            } if wanted(*unit) => Some(*city),
            _ => None,
        })
    };
    let building = |c: &CityView, wanted: fn(UnitKind) -> bool| matches!(effective_city_producing(c, orders), Some(ProductionItem::Unit { unit }) if wanted(unit));
    let bombers = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me && data::is_bomber(a.kind))
        .count()
        + own_cities()
            .filter(|c| building(c, data::is_bomber))
            .count()
        + bought(data::is_bomber).count();
    let Some(ind) = view.industry.as_ref() else {
        return (3 - bombers as i32).max(0);
    };
    let hangar_cap = if view.research.known.contains(&TechId::StealthTechnology) {
        data::STEALTH_AIR_BASE_CAP
    } else {
        data::AIR_BASE_CAP
    };
    let open_hangar = own_cities()
        .filter(|c| ind.factory_cities.contains(&c.id))
        .any(|c| {
            let based = view
                .aircraft
                .iter()
                .filter(|a| a.owner == view.me && a.city == c.id)
                .count();
            based
                + usize::from(building(c, data::is_aircraft))
                + bought(data::is_aircraft).filter(|id| *id == c.id).count()
                < hangar_cap
        });
    if !open_hangar {
        return 0;
    }
    let stock = Stock::after(view, orders);
    let target = 1 + i32::from(stock.uses_soon(SupplyKind::Machines) >= 5);
    (target - bombers as i32)
        .max(0)
        .min(stock.uses(SupplyKind::Munitions))
}

/// Production per turn, in thousandths, the extra strength of `to` over `from` is worth: the
/// premium share of the cheaper unit's cost, spread over the 30-turn planning horizon. The
/// stronger unit is worth it where fights decide things; the same supply in a key building pays
/// `per_user_production` every turn.
fn strength_premium_milli(faction: Faction, from: UnitKind, to: UnitKind) -> i32 {
    let (a, b) = (
        data::unit_stats_for(faction, from),
        data::unit_stats_for(faction, to),
    );
    (b.strength - a.strength).max(0) * a.cost * 1000 / (a.strength.max(1) * 30)
}

/// Whether a unit (or an upgrade into it) is worth the `resource` it takes from the building that
/// would wait for it: its strength premium over the unit it replaces, counted `war_percent`
/// percent at war (strength decides wars, a building's yield does not), against that building's
/// Production per turn. Always true when no building waits.
pub(crate) fn unit_outbids_industry(
    view: &PlayerView,
    from: UnitKind,
    to: UnitKind,
    resource: Resource,
    war_percent: i32,
    keshig_priority: bool,
) -> bool {
    // A promoted Horseman is ready now; a Forge's future yield is not the army's Iron bid.
    if war_percent == 0
        || (keshig_priority
            && view.faction_of(view.me) == Faction::Mongols
            && from == UnitKind::Horseman
            && to == UnitKind::Cataphract
            && resource == Resource::Iron)
    {
        return true;
    }
    let buildings = waiting(view, resource).map_or_else(Vec::new, |d| d.buildings);
    let percent = if at_war(view) { war_percent } else { 100 };
    let premium = strength_premium_milli(view.faction_of(view.me), from, to) * percent / 100;
    premium >= displaced(view, resource, buildings) * 1000
}

/// Production per turn a rival loses with `per_turn` less income of `resource`: the units it could
/// not replace. Its standing army keeps its strength. Read from the units we see that use it.
pub(crate) fn rival_loss(
    view: &PlayerView,
    owner: PlayerId,
    resource: Resource,
    per_turn: i32,
) -> i32 {
    let faction = view.faction_of(owner);
    let uses = |kind| {
        resources::unit_uses_resource_in(view.rule_experiments, kind, resource)
            || (view.rule_experiments.industry
                && matches!(resource, Resource::Oil | Resource::Silicon)
                && industry::unit_microchips_need(kind))
    };
    let mut costs: Vec<i32> = view
        .units
        .iter()
        .filter(|u| u.owner == owner)
        .map(|u| u.kind)
        .chain(
            view.aircraft
                .iter()
                .filter(|a| a.owner == owner)
                .map(|a| a.kind),
        )
        .filter(|&kind| uses(kind))
        .map(|kind| data::unit_stats_for(faction, kind).cost)
        .collect();
    costs.sort_unstable_by(|a, b| b.cmp(a));
    let replacements = (per_turn.max(0) * HORIZON / COST) as usize;
    // A quarter: income arrives over the whole horizon, and the Production can go elsewhere.
    costs.into_iter().take(replacements).sum::<i32>() / (HORIZON * 4)
}

/// The strategic deposits the viewer knows on a city's land: tiles its owner holds that lie
/// nearer this city than any other of the owner's cities, with the supply each gives.
pub(crate) fn city_deposits(view: &PlayerView, city: &CityView) -> Vec<(Resource, i32)> {
    let others: Vec<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == city.owner && c.id != city.id)
        .map(|c| c.pos)
        .collect();
    city.pos
        .within_iter(data::CITY_WORK_RADIUS + 1)
        .filter_map(|h| view.tile(h).map(|t| (h, t)))
        .filter(|(h, t)| {
            t.owner == Some(city.owner)
                && others
                    .iter()
                    .all(|o| o.distance(*h) > city.pos.distance(*h))
        })
        .filter_map(|(_, t)| {
            let r = t.resource.filter(|r| resources::is_strategic(*r))?;
            let mined = t.improvement.is_some();
            let base = resources::deposit_supply(
                view.faction_of(city.owner),
                view.rule_experiments.faction_rules_off,
                mined,
            );
            let steam_bonus = if mined
                && view.rule_experiments.industry
                && r == Resource::Iron
                && city.owner == view.me
                && view
                    .research
                    .known
                    .contains(&legatum_core::TechId::SteamPower)
            {
                resources::mine_supply_gain_for(
                    view.rule_experiments,
                    view.faction_of(city.owner),
                    &view.research.known.iter().copied().collect(),
                    r,
                ) - resources::mine_supply_gain(
                    view.faction_of(city.owner),
                    view.rule_experiments.faction_rules_off,
                )
            } else {
                0
            };
            Some((r, base + steam_bonus))
        })
        .collect()
}

/// A capture's deposits in the economy currency: what their income is worth to us, and what
/// their owner loses.
#[cfg(test)]
pub(crate) fn capture_value(view: &PlayerView, city: &CityView) -> (i32, i32) {
    capture_value_cached(view, &SupplyDemandCache::default(), city)
}

pub(crate) fn capture_value_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    city: &CityView,
) -> (i32, i32) {
    let mut supply: BTreeMap<Resource, i32> = BTreeMap::new();
    for (r, n) in city_deposits(view, city) {
        *supply.entry(r).or_default() += n;
    }
    let off = view.rule_experiments.faction_rules_off;
    let multiplier = |faction| {
        i32::from(
            faction == Faction::Germany
                && !off.contains(legatum_core::experiments::FactionRule::GermanyDoubleSupply),
        ) + 1
    };
    let own_factor = multiplier(view.faction_of(view.me));
    let former_factor = multiplier(view.faction_of(city.owner));
    let own_steam_iron_bonus = if view.rule_experiments.industry
        && view
            .research
            .known
            .contains(&legatum_core::TechId::SteamPower)
        && city.owner != view.me
    {
        let mined_iron = city
            .pos
            .within_iter(data::CITY_WORK_RADIUS + 1)
            .filter_map(|h| view.tile(h).map(|t| (h, t)))
            .filter(|(_, t)| {
                t.owner == Some(city.owner)
                    && t.resource == Some(Resource::Iron)
                    && t.improvement.is_some()
            })
            .count() as i32;
        mined_iron * legatum_core::industry::STEAM_POWER_IRON_MINE_BONUS * own_factor
    } else {
        0
    };
    supply.into_iter().fold((0, 0), |(gain, loss), (r, n)| {
        let extra = if r == Resource::Iron {
            own_steam_iron_bonus
        } else {
            0
        };
        (
            gain + own_gain_cached(view, cache, r, n / former_factor * own_factor + extra),
            loss + rival_loss(view, city.owner, r, n),
        )
    })
}

/// What the income of the known strategic deposits in the work radius of a new city at `pos`,
/// owned ones included, is worth to us in Production per turn.
#[cfg(test)]
pub(crate) fn site_gain(view: &PlayerView, pos: Hex) -> i32 {
    site_gain_cached(view, &SupplyDemandCache::default(), pos)
}

pub(crate) fn site_gain_cached(view: &PlayerView, cache: &SupplyDemandCache, pos: Hex) -> i32 {
    let mut income: BTreeMap<Resource, i32> = BTreeMap::new();
    let per_deposit = resources::deposit_supply(
        view.faction_of(view.me),
        view.rule_experiments.faction_rules_off,
        false,
    );
    for h in pos.within_iter(data::CITY_WORK_RADIUS) {
        if let Some(r) = view
            .tile(h)
            .and_then(|t| t.resource)
            .filter(|r| resources::is_strategic(*r))
        {
            *income.entry(r).or_default() += per_deposit;
        }
    }
    income
        .into_iter()
        .map(|(r, n)| own_gain_cached(view, cache, r, n))
        .sum()
}
