//! What strategic supply is worth (user, 2026-10-19: resources are a core reason for war;
//! 2026-10-22: each era is defined by its resource).
//!
//! A deposit is worth what its supply would put to work or keep working, in Production per turn
//! (the public economy metric the win-chance model already counts, so a deposit lands in the
//! same currency as everything else a plan weighs). The users that wait on a resource are: idle
//! users first, then cities ready for the era's key building that needs it (Forge,
//! University, Bank, Factory, Stock Exchange, Research Lab: its yield, priced like the tile score), units
//! whose upgrade into the era's army needs it (the stronger unit's premium, spread over the
//! planning horizon), and aircraft whose strength or construction needs Oil. Spare supply goes
//! to the most valuable users, so more supply is worth the next ones in line. Only public facts
//! and the seat's own view: a deposit counts once its
//! revealing technology is known (the view hides the rest), and a rival's loss is read from its
//! public city sizes, era, visible units and aircraft, never its buildings.

use legatum_core::data;
use legatum_core::experiments::RuleExperiments;
use legatum_core::resources::{self, Resource};
use legatum_core::view::CityView;
use legatum_core::{BuildingKind, Faction, Hex, PlayerId, PlayerView, UnitKind, Yields};
use std::collections::BTreeMap;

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

/// Production per turn one supplied building tier gives. In `industry` mode, `Factory` (and its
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

/// Production per turn one supplied building user of `resource` gives (its best key building;
/// 0 when no building uses it).
pub(crate) fn per_user_production(
    rules: RuleExperiments,
    faction: Faction,
    resource: Resource,
) -> i32 {
    tiers_in(rules, resource)
        .map(|b| building_worth(rules, faction, b))
        .max()
        .unwrap_or(0)
}

/// The users waiting on `resource`'s supply, worth in Production per turn each, most valuable
/// first, and the supply spare. Building users are idle users and cities ready for a key
/// building (a city a technology away counts half); unit users are own units whose upgrade
/// needs it. None until the deposits are revealed.
struct Demand {
    /// Idle users and building-ready cities, each worth a building's Production.
    buildings: Vec<i32>,
    /// Units whose upgrade needs it, each worth its strength premium.
    units: Vec<i32>,
    /// Idle aircraft and prospective demand for aircraft, Machines and Munitions.
    aircraft: Vec<i32>,
    spare: i32,
}

impl Demand {
    fn wanted(&self) -> i32 {
        (self.buildings.len() + self.units.len() + self.aircraft.len()) as i32
    }

    /// What `extra` more supply puts to work: the next users in line after the spare.
    fn gain(&self, extra: i32) -> i32 {
        let mut all: Vec<i32> = self
            .buildings
            .iter()
            .chain(&self.units)
            .chain(&self.aircraft)
            .copied()
            .collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.into_iter()
            .skip(self.spare.max(0) as usize)
            .take(extra.max(0) as usize)
            .sum()
    }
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

/// An irreversible specialization should meet real demand. Do not convert
/// several Factories in parallel before the first one's supply comes online.
pub(crate) fn plant_value(view: &PlayerView, orders: &[legatum_core::Order]) -> i32 {
    let Some(ind) = &view.industry else { return 0 };
    let Some(niter) = view.supply.iter().find(|s| s.resource == Resource::Niter) else {
        return 0;
    };
    let plant = legatum_core::ProductionItem::Building {
        building: BuildingKind::HaberBoschPlant,
    };
    if !niter.revealed
        || view
            .cities
            .iter()
            .any(|c| c.owner == view.me && effective_city_producing(c, orders) == Some(plant))
        || orders
            .iter()
            .any(|o| matches!(o, legatum_core::Order::BuyItem{item,..} if *item==plant))
    {
        return 0;
    }
    let mut fields: Vec<_> = fertilizer_prospects(view).collect();
    fields.sort_unstable_by(|a, b| b.cmp(a));
    let short = (-niter.spare).clamp(0, legatum_core::industry::NITER_PER_PLANT);
    let food: i32 = fields
        .into_iter()
        .skip(niter.spare.max(0) as usize)
        .take((legatum_core::industry::NITER_PER_PLANT - short) as usize)
        .sum();
    // Prefer spare industrial capacity over displacing the next tank or plane.
    let loses_machine = ind.steel_supply <= ind.machines_supply;
    (short * 400 + food * 80 - i32::from(loses_machine) * 250).max(0)
}

fn demand(view: &PlayerView, resource: Resource) -> Option<Demand> {
    demand_with(view, resource, true)
}

/// `demand`, with the aircraft that would be built for Oil priced only when `prospects` is true
/// (the costliest part: every own city's best aircraft).
fn demand_with(view: &PlayerView, resource: Resource, prospects: bool) -> Option<Demand> {
    let supply = view.supply.iter().find(|s| s.resource == resource)?;
    if !supply.revealed {
        return None;
    }
    let faction = view.faction_of(view.me);
    let idle_aircraft: Vec<_> = if resource == Resource::Oil {
        view.aircraft
            .iter()
            .filter(|a| a.owner == view.me && a.unsupplied == Some(resource))
            .collect()
    } else {
        Vec::new()
    };
    let mut buildings = vec![
        per_user_production(view.rule_experiments, faction, resource).max(1);
        supply.idle.len().saturating_sub(idle_aircraft.len())
    ];
    for building in tiers_in(view.rule_experiments, resource).filter(|building| {
        !view
            .research
            .known
            .contains(&legatum_core::TechId::FusionPower)
            || !resources::fusion_waives(*building)
    }) {
        let tech = data::building_requires(view.rule_experiments, building);
        let known = tech.is_none_or(|t| view.research.known.contains(&t));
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
        let gate = view.rule_experiments.building_min_population(building);
        let below = data::building_predecessor(building);
        let ready = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| c.detail.as_ref().map(|d| (c, d)))
            .filter(|(c, d)| {
                c.population >= gate - i32::from(!known)
                    && below
                        .is_none_or(|b| d.buildings.iter().any(|x| data::building_satisfies(*x, b)))
                    && !d
                        .buildings
                        .iter()
                        .any(|x| data::building_satisfies(*x, building))
            })
            .count();
        let ready = if known { ready } else { ready / 2 };
        buildings.extend(std::iter::repeat_n(
            building_worth(view.rule_experiments, faction, building),
            ready,
        ));
    }
    let units = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && u.upgrade_need == Some(resource))
        .filter_map(|u| {
            let to = data::unit_stats(u.kind).upgrades_to?;
            let tech = data::unit_requires(view.rule_experiments, to);
            tech.is_none_or(|t| view.research.known.contains(&t))
                .then(|| (strength_premium_milli(faction, u.kind, to) / 1000).max(1))
        })
        .collect();
    let mut aircraft: Vec<i32> = idle_aircraft
        .iter()
        .map(|a| {
            (data::unit_stats_for(faction, a.kind).cost * resources::UNSUPPLIED_STRENGTH_PERCENT
                / 100
                / 30)
                .max(1)
        })
        .collect();
    if prospects && view.rule_experiments.industry && resource == Resource::Oil {
        // In `industry` mode, every working Factory turns 1 Steel + 1 Oil into 1 Machines supply
        // (unlocking Tanks and Aircraft), so Oil is valuable as soon as Combustion is known even
        // before Flight.
        let factories = view
            .industry
            .as_ref()
            .map_or(0, |ind| ind.factory_cities.len());
        let planned = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| c.detail.as_ref())
            .filter(|d| {
                d.buildings
                    .iter()
                    .any(|b| data::building_satisfies(*b, BuildingKind::Forge))
                    && !d
                        .buildings
                        .iter()
                        .any(|b| data::building_satisfies(*b, BuildingKind::Factory))
            })
            .count();
        let machines_slots = (factories + planned / 2).max(2);
        aircraft.extend(std::iter::repeat_n(14, machines_slots));
    }
    if prospects
        && view.rule_experiments.industry
        && matches!(resource, Resource::Silicon | Resource::Oil)
        && view
            .research
            .known
            .contains(&legatum_core::TechId::Semiconductors)
        && let Some(ind) = &view.industry
        && (resource == Resource::Silicon || !ind.nuclear_fission)
    {
        // Machine Oil is valued above. A Fab needs one Silicon and (before
        // Nuclear Fission) a second Oil for each batch, even with one user.
        let min_pop = view
            .rule_experiments
            .building_min_population(BuildingKind::ChipFab);
        let sites = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me && c.population >= min_pop)
            .count();
        let batches =
            legatum_core::industry::chip_batches(ind.microchips_used + ind.microchips_reserved);
        let target = sites
            .max(ind.chip_fab_cities.len())
            .min(ind.factory_cities.len().max(1)) as i32;
        let unfilled = (target - batches).max(0);
        let short = (-supply.spare).clamp(0, batches);
        aircraft.extend(std::iter::repeat_n(14, (unfilled + short) as usize));
    }
    if prospects
        && view.rule_experiments.industry
        && matches!(resource, Resource::Niter | Resource::Coal)
    {
        // Both deposits arm the same units. Count unfilled capacity at current and
        // prospective Works, even after the first few cities have built theirs.
        let min_pop = view
            .rule_experiments
            .building_min_population(BuildingKind::MunitionsWorks);
        let prospective = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me && c.population >= min_pop)
            .filter_map(|c| c.detail.as_ref())
            .filter(|d| !d.buildings.contains(&BuildingKind::MunitionsWorks))
            .count();
        let (works, committed, idle) = view.industry.as_ref().map_or((0, 0, 0), |ind| {
            (
                ind.munitions_cities.len(),
                ind.munitions_used + ind.munitions_reserved,
                ind.munitions_idle,
            )
        });
        let capacity = (works + prospective) as i32 * legatum_core::industry::MUNITIONS_PER_WORKS;
        // A Works needs a pair. Keep an incentive to find the first deposit,
        // but let an empire trade surplus Coal for missing Niter (and vice versa).
        let partner = if resource == Resource::Coal {
            Resource::Niter
        } else {
            Resource::Coal
        };
        let matching = view
            .supply
            .iter()
            .find(|s| s.resource == partner && s.revealed)
            .map_or(0, |s| s.spare)
            .max(1);
        // Raw spare already charges both inputs to every soldier, even if the Works is idle.
        // Price the missing input for those soldiers separately. Idle raw users (e.g. a
        // Fertilizer Works) have already been counted above.
        let missing = (-supply.spare - supply.idle.len() as i32).clamp(0, idle);
        let restore = missing.min((capacity - (committed - idle)).max(0));
        let slots = (capacity - committed).clamp(0, matching);
        aircraft.extend(std::iter::repeat_n(12, (restore + slots) as usize));
    }
    if prospects
        && resource == Resource::Oil
        && view.research.known.contains(&legatum_core::TechId::Flight)
    {
        let own_cities: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
        let based = view.aircraft.iter().filter(|a| a.owner == view.me).count();
        let building = own_cities
            .iter()
            .filter(|c| c.detail.as_ref().is_some_and(|d| {
                matches!(d.producing, Some(legatum_core::ProductionItem::Unit { unit }) if data::is_aircraft(unit))
            }))
            .count();
        let vacancies = own_cities.len().saturating_sub(based + building);
        let mut prospects: Vec<i32> = own_cities
            .into_iter()
            .filter(|c| c.detail.as_ref().is_some_and(|d| {
                !matches!(d.producing, Some(legatum_core::ProductionItem::Unit { unit }) if data::is_aircraft(unit))
            }))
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
        prospects.sort_unstable_by(|a, b| b.cmp(a));
        aircraft.extend(prospects.into_iter().take(vacancies));
    }
    Some(Demand {
        buildings,
        units,
        aircraft,
        spare: supply.spare.max(0),
    })
}

/// Value of the best non-air use displaced when an aircraft takes one of the spare Oil slots.
/// A second spare slot only has a price when at least two other users are waiting.
pub(crate) fn aircraft_oil_opportunity(view: &PlayerView, war_percent: i32) -> i32 {
    // Only the buildings and units are weighed here, never the aircraft.
    let Some(d) = demand_with(view, Resource::Oil, false) else {
        return 0;
    };
    if d.spare <= 0 {
        return 0;
    }
    let at_war = view
        .players
        .iter()
        .any(|p| p.alive && !view.same_team(view.me, p.id) && view.at_war(view.me, p.id));
    let mut alternatives = d.buildings;
    alternatives.extend(
        d.units
            .into_iter()
            .map(|value| value * if at_war { war_percent } else { 100 } / 100),
    );
    alternatives.sort_unstable_by(|a, b| b.cmp(a));
    alternatives.get(d.spare as usize - 1).copied().unwrap_or(0)
}

/// Cached sorted demand for one strategic resource on a fixed `PlayerView`.
struct CachedDemand {
    sorted_all: Vec<i32>,
    spare: i32,
    wanted: i32,
}

impl CachedDemand {
    fn from_demand(d: Demand) -> Self {
        let wanted = d.wanted();
        let spare = d.spare;
        let mut sorted_all: Vec<i32> = d
            .buildings
            .into_iter()
            .chain(d.units)
            .chain(d.aircraft)
            .collect();
        sorted_all.sort_unstable_by(|a, b| b.cmp(a));
        Self {
            sorted_all,
            spare,
            wanted,
        }
    }

    fn gain(&self, extra: i32) -> i32 {
        self.sorted_all
            .iter()
            .skip(self.spare.max(0) as usize)
            .take(extra.max(0) as usize)
            .sum()
    }
}

#[inline]
fn strategic_slot(resource: Resource) -> Option<usize> {
    match resource {
        Resource::Iron => Some(0),
        Resource::Niter => Some(1),
        Resource::Coal => Some(2),
        Resource::Oil => Some(3),
        Resource::Silicon => Some(4),
        _ => None,
    }
}

/// Per-`Planner` lazy memo for `demand(view, resource)` across the 5 strategic resources.
/// `PlayerView` is fixed for the life of a `Planner`, so each resource's demand is invariant.
#[derive(Default)]
pub(crate) struct SupplyDemandCache {
    slots: std::cell::RefCell<[Option<Option<CachedDemand>>; 5]>,
}

impl SupplyDemandCache {
    fn with_demand<R>(
        &self,
        view: &PlayerView,
        resource: Resource,
        f: impl FnOnce(Option<&CachedDemand>) -> R,
    ) -> R {
        let Some(idx) = strategic_slot(resource) else {
            let computed = demand(view, resource).map(CachedDemand::from_demand);
            return f(computed.as_ref());
        };
        let mut slots = self.slots.borrow_mut();
        if slots[idx].is_none() {
            slots[idx] = Some(demand(view, resource).map(CachedDemand::from_demand));
        }
        f(slots[idx].as_ref().and_then(|o| o.as_ref()))
    }
}

/// Users of `resource` this seat would put to work with more supply: idle ones, cities ready for
/// its key building and units waiting to upgrade, minus supply already spare.
#[cfg(test)]
pub(crate) fn unmet(view: &PlayerView, resource: Resource) -> i32 {
    demand(view, resource).map_or(0, |d| (d.wanted() - d.spare).max(0))
}

pub(crate) fn unmet_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
) -> i32 {
    cache.with_demand(view, resource, |d| {
        d.map_or(0, |d| (d.wanted - d.spare).max(0))
    })
}

/// This seat is short where it counts: some user is idle, or its era's resource has users
/// waiting with nothing spare.
pub(crate) fn short_cached(view: &PlayerView, cache: &SupplyDemandCache) -> bool {
    view.supply.iter().any(|s| !s.idle.is_empty())
        || resources::era_resource(view.era_of(view.me))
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

/// In `industry` mode, how many units of `resource` to keep free for foundational industrial
/// buildings (`Forge` on Iron, `Factory` on Coal) before ordinary ground units or upgrades take
/// the last spare supply. Returns `0` outside `industry` mode.
#[cfg(test)]
pub(crate) fn industry_building_reserve(view: &PlayerView, resource: Resource) -> i32 {
    industry_building_reserve_after(view, &[], resource)
}

/// Like [`industry_building_reserve`], accounting for `Forge`/`Factory` starts, clears, and
/// purchases already committed in `orders` so an already-ordered building is not reserved twice.
pub(crate) fn industry_building_reserve_after(
    view: &PlayerView,
    orders: &[legatum_core::Order],
    resource: Resource,
) -> i32 {
    if !view.rule_experiments.industry {
        return 0;
    }
    const TARGET_CORE: i32 = 3;
    let city_bought = |cid: legatum_core::CityId, b: BuildingKind| {
        orders.iter().any(|o| {
            matches!(
                o,
                legatum_core::Order::BuyItem {
                    city,
                    item: legatum_core::ProductionItem::Building { building }
                } if *city == cid && *building == b
            )
        })
    };
    match resource {
        Resource::Coal => {
            // In Industry (Beta) (#3691), Factories consume 0 Coal (Coal feeds Munitions Works
            // on demand), so no Coal building reserve is needed.
            0
        }
        Resource::Iron => {
            if view.era_of(view.me) < 1
                && !view
                    .research
                    .known
                    .contains(&legatum_core::TechId::IronWorking)
            {
                return 0;
            }
            let mut have_or_building = 0i32;
            let mut ready_ws_cities = 0i32;
            let forge_pop = view
                .rule_experiments
                .building_min_population(BuildingKind::Forge);
            for c in view.cities.iter().filter(|c| c.owner == view.me) {
                let Some(d) = c.detail.as_ref() else { continue };
                let producing = effective_city_producing(c, orders);
                let has_forge = d
                    .buildings
                    .iter()
                    .any(|b| data::building_satisfies(*b, BuildingKind::Forge));
                let building_forge = producing
                    == Some(legatum_core::ProductionItem::Building {
                        building: BuildingKind::Forge,
                    })
                    || city_bought(c.id, BuildingKind::Forge);
                if has_forge || building_forge {
                    have_or_building += 1;
                    continue;
                }
                let has_ws = d
                    .buildings
                    .iter()
                    .any(|b| data::building_satisfies(*b, BuildingKind::Workshop));
                let building_ws = producing
                    == Some(legatum_core::ProductionItem::Building {
                        building: BuildingKind::Workshop,
                    })
                    || city_bought(c.id, BuildingKind::Workshop);
                if (has_ws || building_ws) && c.population >= forge_pop {
                    ready_ws_cities += 1;
                }
            }
            let need = (TARGET_CORE - have_or_building).max(0);
            ready_ws_cities.min(need)
        }
        _ => 0,
    }
}

/// In `industry` mode, how many additional `Machines` slots to reserve for Bombers once
/// `AirPower` is known or being researched. Counts based Bombers, cities whose effective
/// production after `orders` is a Bomber (respecting explicit empty-queue clears), and Bombers
/// bought this turn so queued Bombers never reserve a second slot, and requires at least one
/// working Factory city with open hangar space.
pub(crate) fn industry_bomber_machines_reserve(
    view: &PlayerView,
    orders: &[legatum_core::Order],
) -> i32 {
    if !view.rule_experiments.industry {
        return 0;
    }
    let air_ready = view
        .research
        .known
        .contains(&legatum_core::TechId::AirPower)
        || view.research.current == Some(legatum_core::TechId::AirPower);
    if !air_ready {
        return 0;
    }
    let Some(ind) = view.industry.as_ref() else {
        return 0;
    };
    let hangar_cap = if view
        .research
        .known
        .contains(&legatum_core::TechId::StealthTechnology)
    {
        data::STEALTH_AIR_BASE_CAP
    } else {
        data::AIR_BASE_CAP
    };
    let has_factory_hangar = ind.factory_cities.iter().any(|&cid| {
        view.cities.iter().find(|c| c.id == cid).is_some_and(|c| {
            let based = view
                .aircraft
                .iter()
                .filter(|a| a.owner == view.me && a.city == c.id)
                .count();
            let building_air = effective_city_producing(c, orders).is_some_and(|item| {
                matches!(item, legatum_core::ProductionItem::Unit { unit } if data::is_aircraft(unit))
            });
            let bought_air = orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        legatum_core::Order::BuyItem {
                            city,
                            item: legatum_core::ProductionItem::Unit { unit }
                        } if *city == c.id && data::is_aircraft(*unit)
                    )
                })
                .count();
            based + usize::from(building_air) + bought_air < hangar_cap
        })
    });
    if !has_factory_hangar {
        return 0;
    }
    let is_bomber_item = |item: legatum_core::ProductionItem| matches!(item, legatum_core::ProductionItem::Unit { unit } if data::is_bomber(unit));
    let based = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me && data::is_bomber(a.kind))
        .count();
    let building = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter(|c| effective_city_producing(c, orders).is_some_and(is_bomber_item))
        .count();
    let bought = orders
        .iter()
        .filter(|o| matches!(o, legatum_core::Order::BuyItem { item, .. } if is_bomber_item(*item)))
        .count();
    let own_bombers = (based + building + bought) as i32;
    let target = if ind.machines_supply >= 5 { 2 } else { 1 };
    if own_bombers >= target {
        return 0;
    }
    // Leave Machines for tanks when no bomber can be armed.
    (target - own_bombers).min(crate::supply::AirBudget::after(view, orders).spare_munitions())
}

/// Every spare unit of `resource` is already wanted by an idle user or a city ready for its key
/// building: any other use (a unit) takes a building's place.
pub(crate) fn contested(view: &PlayerView, resource: Resource) -> bool {
    // Only buildings and spare supply enter `contested`; never price prospective aircraft here.
    demand_with(view, resource, false).is_some_and(|d| {
        let wanted = d.buildings.len() as i32;
        wanted > 0 && wanted >= d.spare
    })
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

/// A unit (or an upgrade into it) that uses `resource` is worth the supply it takes from the
/// buildings waiting for it: its strength premium over the unit it replaces, counted
/// `war_percent` percent at war (strength decides wars, a building's yield does not), against
/// the Production per turn the supply would put to work. Always true when nothing waits.
pub(crate) fn unit_outbids_industry(
    view: &PlayerView,
    from: UnitKind,
    to: UnitKind,
    resource: Resource,
    war_percent: i32,
    keshig_priority: bool,
) -> bool {
    // A promoted Horseman is ready now; a Forge's future yield is not the army's Iron bid.
    if keshig_priority
        && view.faction_of(view.me) == legatum_core::Faction::Mongols
        && from == UnitKind::Horseman
        && to == UnitKind::Cataphract
        && resource == Resource::Iron
    {
        return true;
    }
    if war_percent == 0 || !contested(view, resource) {
        return true;
    }
    let faction = view.faction_of(view.me);
    let at_war = view
        .players
        .iter()
        .any(|p| p.alive && !view.same_team(view.me, p.id) && view.at_war(view.me, p.id));
    let premium =
        strength_premium_milli(faction, from, to) * if at_war { war_percent } else { 100 } / 100;
    premium >= per_user_production(view.rule_experiments, faction, resource) * 1000
}

/// Production per turn `extra` more supply of `resource` would put to work for this seat.
pub(crate) fn own_gain(view: &PlayerView, resource: Resource, extra: i32) -> i32 {
    demand(view, resource).map_or(0, |d| d.gain(extra))
}

pub(crate) fn own_gain_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
    extra: i32,
) -> i32 {
    cache.with_demand(view, resource, |d| d.map_or(0, |d| d.gain(extra)))
}

/// Production-equivalent value exposed if a deposit is lost. Spare supply protects current
/// users, though the lost capacity can still have value for the waiting users in `own_gain`.
#[cfg(test)]
pub(crate) fn own_loss(view: &PlayerView, resource: Resource, lost: i32) -> i32 {
    own_loss_cached(view, &SupplyDemandCache::default(), resource, lost)
}

pub(crate) fn own_loss_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
    lost: i32,
) -> i32 {
    let Some(supply) = view
        .supply
        .iter()
        .find(|s| s.resource == resource && s.revealed)
    else {
        return 0;
    };
    let exposed = (lost - supply.spare.max(0)).max(0);
    let current = exposed
        * per_user_production(view.rule_experiments, view.faction_of(view.me), resource).max(1);
    // Losing Niter can shut down an entire farming city's bonus. Estimate the
    // highest exposed yields without pretending to know exact shortage order.
    let farm_loss = if exposed > 0 && resource == Resource::Niter && view.rule_experiments.industry
    {
        let mut values: Vec<_> = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| c.detail.as_ref())
            .filter(|d| data::has_building(&d.buildings, BuildingKind::FertilizerWorks))
            .map(|d| {
                d.yields
                    .worked
                    .iter()
                    .filter_map(|&h| view.tile(h)?.improvement)
                    .map(|i| i.fertilizer_food)
                    .sum::<i32>()
            })
            .filter(|&food| food > 0)
            .map(|food| production_worth(Yields::new(food, 0, 0, 0)))
            .collect();
        values.sort_unstable_by(|a, b| b.cmp(a));
        values.into_iter().take(exposed as usize).sum()
    } else {
        0
    };
    current
        .max(farm_loss)
        .max(own_gain_cached(view, cache, resource, lost))
}

/// Production per turn a rival loses with `lost` supply of `resource`: its public cities big
/// enough for a key building once its era has the technology, and its visible units that use it,
/// capped by what it loses.
pub(crate) fn rival_loss(view: &PlayerView, owner: PlayerId, resource: Resource, lost: i32) -> i32 {
    let faction = view.faction_of(owner);
    let era = view.era_of(owner);
    let mut users: Vec<i32> = Vec::new();
    for building in tiers_in(view.rule_experiments, resource) {
        let tech_era = data::building_stats(building).requires.map_or(
            legatum_core::eras::FIRST_ERA,
            legatum_core::eras::era_of_tech,
        );
        if era < tech_era {
            continue;
        }
        let gate = view.rule_experiments.building_min_population(building);
        let n = view
            .cities
            .iter()
            .filter(|c| c.owner == owner && c.population >= gate)
            .count();
        users.extend(std::iter::repeat_n(
            building_worth(view.rule_experiments, faction, building),
            n,
        ));
    }
    // Include the inputs of manufactured goods when estimating what a captured field denies.
    let uses = |kind| resources::unit_uses_resource_in(view.rule_experiments, kind, resource);
    let mut batch = Vec::new();
    let troops = view
        .units
        .iter()
        .filter(|u| u.owner == owner)
        .map(|u| (u.kind, false));
    let aircraft = view
        .aircraft
        .iter()
        .filter(|a| a.owner == owner)
        .map(|a| (a.kind, true));
    for (kind, plane) in troops.chain(aircraft) {
        let value = (data::unit_stats_for(faction, kind).cost
            * resources::UNSUPPLIED_STRENGTH_PERCENT
            / 100
            / 30)
            .max(1);
        let uses_direct = if plane && !view.rule_experiments.industry {
            resource == Resource::Oil
        } else {
            uses(kind)
        };
        if view.rule_experiments.industry
            && matches!(resource, Resource::Oil | Resource::Silicon)
            && legatum_core::industry::unit_microchips_need(kind)
        {
            batch.push(value);
        } else if uses_direct {
            users.push(value);
        }
    }
    // A lost Fab input can idle both visible users of a batch.
    users.extend(
        batch
            .chunks(legatum_core::industry::MICROCHIPS_PER_FAB as usize)
            .map(|pair| pair.iter().sum::<i32>()),
    );
    users.sort_unstable_by(|a, b| b.cmp(a));
    // Half: a rival with deposits elsewhere may have supply to spare.
    users.into_iter().take(lost.max(0) as usize).sum::<i32>() / 2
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

/// A capture's supply in the economy currency: what the city's deposits would put to work for
/// us, and what their owner loses.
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

/// Supply a new city at `pos` would claim from the known strategic deposits in its work
/// radius, owned ones included, as Production per turn put to work for us.
#[cfg(test)]
pub(crate) fn site_gain(view: &PlayerView, pos: Hex) -> i32 {
    site_gain_cached(view, &SupplyDemandCache::default(), pos)
}

pub(crate) fn site_gain_cached(view: &PlayerView, cache: &SupplyDemandCache, pos: Hex) -> i32 {
    let mut amounts = [0_i32; 5];
    let mut any = false;
    let per_deposit = resources::deposit_supply(
        view.faction_of(view.me),
        view.rule_experiments.faction_rules_off,
        false,
    );
    for h in pos.within_iter(data::CITY_WORK_RADIUS) {
        let Some(t) = view.tile(h) else { continue };
        if let Some(idx) = t.resource.and_then(strategic_slot) {
            amounts[idx] += per_deposit;
            any = true;
        }
    }
    if !any {
        return 0;
    }
    let mut total = 0;
    for (idx, n) in amounts.into_iter().enumerate() {
        if n > 0 {
            total += own_gain_cached(view, cache, Resource::STRATEGIC[idx], n);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder};
    use legatum_core::resources::SupplyView;
    use legatum_core::types::Breakdown;
    use legatum_core::{Hex, TechId, UnitKind};

    fn supply(resource: Resource, supplied: i32, used: i32) -> SupplyView {
        let mut s = Breakdown::default();
        s.add("deposit", supplied);
        let mut u = Breakdown::default();
        u.add("users", used);
        SupplyView {
            resource,
            revealed_by: None,
            revealed: true,
            supplied: s,
            deposits: Vec::new(),
            used: u,
            idle: Vec::new(),
            undelivered: Vec::new(),
            held: Vec::new(),
            spare: supplied - used,
        }
    }

    fn ready_view(cities: u32) -> PlayerView {
        let mut b = ViewBuilder::new(30, 20);
        for i in 0..cities {
            b = b.city_with_detail(i + 1, ME, Hex::new(3 + 6 * i as i32, 5), 5);
        }
        let mut v = b.build();
        for c in &mut v.cities {
            c.detail.as_mut().unwrap().buildings = vec![BuildingKind::Workshop];
        }
        v.research.known.push(TechId::IronWorking);
        v.research.known.push(TechId::BronzeWorking);
        v
    }

    #[test]
    fn a_settlement_gains_the_deposits_in_its_work_radius() {
        let mut v = ready_view(1);
        v.supply = vec![supply(Resource::Iron, 0, 0)].into();
        let site = Hex::new(14, 10);
        let owned = Hex::new(15, 10);
        let i = v.index(owned).unwrap();
        v.tiles[i].owner = Some(ME);
        v.tiles[i].resource = Some(Resource::Iron);
        assert!(site_gain(&v, site) > 0);
    }

    #[test]
    fn iron_is_worth_the_forges_it_would_put_to_work() {
        let mut v = ready_view(3);
        v.supply = vec![supply(Resource::Iron, 0, 0), supply(Resource::Coal, 0, 0)].into();
        let forge = building_worth(v.rule_experiments, v.faction_of(ME), BuildingKind::Forge);
        assert_eq!(unmet(&v, Resource::Iron), 3);
        assert_eq!(own_gain(&v, Resource::Iron, 2), 2 * forge);
        // Spare supply already covers one city.
        v.supply[0] = supply(Resource::Iron, 2, 1);
        assert_eq!(unmet(&v, Resource::Iron), 2);
        // Enough supply for every ready city: a new deposit is worth nothing more.
        v.supply[0] = supply(Resource::Iron, 6, 0);
        assert_eq!(own_gain(&v, Resource::Iron, 3), 0);
        // An idle user counts first.
        v.supply[0] = supply(Resource::Iron, 2, 3);
        v.supply[0].idle = vec!["Forge in C1".into()];
        v.supply[0].spare = -1;
        assert_eq!(unmet(&v, Resource::Iron), 4);
    }

    #[test]
    fn a_pikeman_waits_for_a_forge_unless_a_war_makes_its_strength_pay() {
        let mut v = ready_view(2);
        let faction = v.faction_of(ME);
        // No war: the fixture's default is the legacy all-war rule.
        v.diplomacy.legacy = false;
        v.supply = vec![supply(Resource::Iron, 2, 0), supply(Resource::Coal, 0, 0)].into();
        let outbids = |v: &PlayerView, pct| {
            unit_outbids_industry(
                v,
                UnitKind::Phalangite,
                UnitKind::Pikeman,
                Resource::Iron,
                pct,
                false,
            )
        };
        // Two spare Iron and two Forge-ready cities: every spare Iron is wanted.
        assert!(contested(&v, Resource::Iron));
        assert!(
            strength_premium_milli(faction, UnitKind::Phalangite, UnitKind::Pikeman)
                < per_user_production(v.rule_experiments, faction, Resource::Iron) * 1000
        );
        assert!(!outbids(&v, 800));
        // Spare Iron beyond what the cities want: nothing is displaced.
        v.supply[0] = supply(Resource::Iron, 4, 0);
        assert!(!contested(&v, Resource::Iron));
        assert!(outbids(&v, 800));
        // At war the unit's strength counts several times over.
        v.supply[0] = supply(Resource::Iron, 2, 0);
        v.diplomacy.legacy = true;
        assert!(outbids(&v, 2000));
        assert!(!outbids(&v, 100));
    }

    #[test]
    fn a_hidden_resource_is_worth_nothing() {
        let mut v = ready_view(2);
        v.supply = vec![supply(Resource::Iron, 0, 0)].into();
        v.supply[0].revealed = false;
        assert_eq!(own_gain(&v, Resource::Iron, 2), 0);
    }

    #[test]
    fn oil_supply_prices_a_useful_bomber_even_without_a_ready_lab() {
        let mut v = ViewBuilder::new(24, 16)
            .city_with_detail(1, ME, Hex::new(5, 8), 5)
            .city(2, ENEMY, Hex::new(12, 8), 5)
            .build();
        v.research.known.push(TechId::Flight);
        v.supply = vec![supply(Resource::Oil, 0, 0)].into();
        assert_eq!(unmet(&v, Resource::Oil), 1);
        assert!(own_gain(&v, Resource::Oil, 1) > 0);
        // A second Oil source has no further air use in this one-city empire.
        assert_eq!(
            own_gain(&v, Resource::Oil, 2),
            own_gain(&v, Resource::Oil, 1)
        );
    }

    #[test]
    fn an_aircraft_prices_the_lab_it_would_displace() {
        let mut v = ready_view(1);
        v.cities[0].population = 8;
        v.cities[0].detail.as_mut().unwrap().buildings = vec![BuildingKind::University];
        v.research.known.push(TechId::Electronics);
        v.supply = vec![supply(Resource::Oil, 1, 0)].into();
        assert_eq!(
            aircraft_oil_opportunity(&v, 800),
            building_worth(
                v.rule_experiments,
                v.faction_of(ME),
                BuildingKind::ResearchLab,
            )
        );
        v.supply[0] = supply(Resource::Oil, 2, 0);
        assert_eq!(aircraft_oil_opportunity(&v, 800), 0);
    }

    #[test]
    fn spare_oil_absorbs_a_lost_deposit_before_users_are_exposed() {
        let mut v = ready_view(1);
        v.supply = vec![supply(Resource::Oil, 3, 0)].into();
        assert_eq!(own_loss(&v, Resource::Oil, 2), 0);
        v.supply[0] = supply(Resource::Oil, 1, 1);
        assert!(own_loss(&v, Resource::Oil, 2) > 0);
    }

    #[test]
    fn a_city_holding_iron_is_a_prize_and_its_owner_loses_by_its_size() {
        let mut v = ready_view(4);
        v.supply = vec![supply(Resource::Iron, 0, 0), supply(Resource::Coal, 0, 0)].into();
        let enemy = ViewBuilder::new(30, 20)
            .city(9, ENEMY, Hex::new(20, 12), 6)
            .build()
            .cities
            .remove(0);
        v.cities.push(enemy.clone());
        let deposit = Hex::new(21, 12);
        let i = v.index(deposit).unwrap();
        v.tiles[i].owner = Some(ENEMY);
        v.tiles[i].resource = Some(Resource::Iron);
        assert_eq!(city_deposits(&v, &enemy), vec![(Resource::Iron, 2)]);
        let (gain, _) = capture_value(&v, &enemy);
        assert_eq!(
            gain,
            2 * building_worth(v.rule_experiments, v.faction_of(ME), BuildingKind::Forge,)
        );
        v.players.iter_mut().find(|p| p.id == ME).unwrap().faction = Faction::Germany;
        let (german_gain, _) = capture_value(&v, &enemy);
        assert_eq!(
            german_gain,
            4 * building_worth(v.rule_experiments, Faction::Germany, BuildingKind::Forge)
        );
    }

    #[test]
    fn supply_demand_cache_matches_uncached_queries() {
        let mut v = ready_view(3);
        v.supply = vec![
            supply(Resource::Iron, 2, 1),
            supply(Resource::Coal, 0, 0),
            supply(Resource::Oil, 1, 0),
        ]
        .into();
        v.research.known.push(TechId::Flight);
        let site = Hex::new(14, 10);
        let i = v.index(Hex::new(15, 10)).unwrap();
        v.tiles[i].resource = Some(Resource::Iron);
        let cache = SupplyDemandCache::default();
        for r in Resource::STRATEGIC {
            assert_eq!(unmet_cached(&v, &cache, r), unmet(&v, r));
            for n in 0..=4 {
                assert_eq!(own_gain_cached(&v, &cache, r, n), own_gain(&v, r, n));
                assert_eq!(own_loss_cached(&v, &cache, r, n), own_loss(&v, r, n));
            }
        }
        assert_eq!(site_gain_cached(&v, &cache, site), site_gain(&v, site));
        // Second pass exercises the warm cache slots.
        assert_eq!(site_gain_cached(&v, &cache, site), site_gain(&v, site));
    }

    #[test]
    fn industry_plant_needs_unserved_farms_and_reserves_steel_once() {
        use legatum_core::{CityId, Order, ProductionItem};
        let mut v = ready_view(2);
        v.rule_experiments.industry = true;
        v.research.known.push(TechId::Industrialization);
        v.industry = Some(legatum_core::industry::IndustryView {
            steel_supply: 2,
            steel_used: 0,
            machines_supply: 1,
            machines_used: 0,
            machines_reserved: 0,
            factory_cities: vec![CityId(1), CityId(2)],
            active_corridors: vec![],
            ..Default::default()
        });
        v.supply = vec![supply(Resource::Niter, 0, 0), supply(Resource::Oil, 1, 0)].into();
        let farm = Hex::new(4, 5);
        let idx = v.index(farm).unwrap();
        v.tiles[idx].improvement = Some(legatum_core::view::TileImprovement {
            kind: legatum_core::ImprovementKind::Farm,
            upgraded: false,
            railways: false,
            pillaged: false,
            fertilizer_food: 0,
        });
        assert_eq!(plant_value(&v, &[]), 0);
        let city = v.cities[0].detail.as_mut().unwrap();
        city.buildings.push(BuildingKind::Mill);
        city.yields.worked = vec![farm];
        // Blocked Works are missing from the affordable view.
        assert!(plant_value(&v, &[]) > 0);
        assert!(own_gain(&v, Resource::Niter, 1) > 0);
        let plant = Order::SetProduction {
            city: CityId(1),
            item: ProductionItem::Building {
                building: BuildingKind::HaberBoschPlant,
            },
        };
        let orders = std::slice::from_ref(&plant);
        assert_eq!(plant_value(&v, orders), 0);
        // With one Oil and two Steel, the first conversion costs no Machines.
        assert_eq!(crate::supply::spare_after_with_machines(&v, orders).1, 1);
        v.supply[0] = supply(Resource::Niter, 1, 0);
        assert_eq!(plant_value(&v, &[]), 0);
        v.industry.as_mut().unwrap().steel_supply = 1;
        assert_eq!(crate::supply::spare_after_with_machines(&v, orders).1, 0);
        let tank = Order::SetProduction {
            city: CityId(2),
            item: ProductionItem::Unit {
                unit: UnitKind::Tank,
            },
        };
        assert_eq!(
            crate::supply::within_budget(&v, vec![plant.clone(), tank.clone()]),
            vec![plant.clone()]
        );
        assert_eq!(
            crate::supply::within_budget(&v, vec![tank.clone(), plant]),
            vec![tank]
        );
    }

    #[test]
    fn industry_aircraft_oil_opportunity_ignores_machines_slots_and_still_values_oil_and_coal() {
        let mut v = ready_view(3);
        v.rule_experiments.industry = true;
        v.research.known.push(TechId::Industrialization);
        v.research.known.push(TechId::Combustion);
        v.industry = Some(legatum_core::industry::IndustryView {
            steel_supply: 2,
            steel_used: 0,
            machines_supply: 1,
            machines_used: 0,
            machines_reserved: 0,
            factory_cities: vec![legatum_core::CityId(1), legatum_core::CityId(2)],
            active_corridors: Vec::new(),
            ..Default::default()
        });
        v.supply = vec![supply(Resource::Coal, 0, 0), supply(Resource::Oil, 1, 0)].into();
        // No building uses Oil in industry mode, so aircraft production must not pay a bogus
        // building opportunity cost or mark Oil contested.
        assert_eq!(aircraft_oil_opportunity(&v, 800), 0);
        assert!(!contested(&v, Resource::Oil));
        // Prospective demand values Oil for Machines and Coal for Munitions before Flight.
        assert!(own_gain(&v, Resource::Oil, 2) > 0);
        assert!(own_gain(&v, Resource::Coal, 2) > 0);
    }

    #[test]
    fn industry_can_trade_surplus_for_the_missing_works_input() {
        let mut v = ready_view(5);
        v.rule_experiments.industry = true;
        v.research
            .known
            .extend([TechId::Machinery, TechId::Gunpowder]);
        let mut needs = |coal, niter| {
            v.supply = vec![
                supply(Resource::Coal, coal, 0),
                supply(Resource::Niter, niter, 0),
            ]
            .into();
            (unmet(&v, Resource::Coal), unmet(&v, Resource::Niter))
        };
        assert_eq!(needs(0, 0), (1, 1));
        assert_eq!(needs(6, 0), (0, 6));
        assert_eq!(needs(0, 6), (6, 0));
        assert_eq!(needs(6, 3), (0, 3));
    }

    #[test]
    fn industry_full_works_seeks_only_inputs_missing_from_its_army() {
        let mut v = ready_view(1);
        v.rule_experiments.industry = true;
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::MunitionsWorks);
        // Two Musketmen still count against both raw supplies when idle. They only
        // appear in the manufactured idle count, never in the raw idle lists.
        for (coal, niter) in [(0, 2), (2, 0), (0, 0), (1, 2), (2, 2), (6, 0)] {
            v.industry = Some(legatum_core::industry::IndustryView {
                munitions_cities: vec![legatum_core::CityId(1)],
                munitions_used: 2,
                munitions_idle: 2 - coal.min(niter),
                ..Default::default()
            });
            v.supply = vec![
                supply(Resource::Coal, coal, 2),
                supply(Resource::Niter, niter, 2),
            ]
            .into();
            for (resource, amount) in [(Resource::Coal, coal), (Resource::Niter, niter)] {
                assert_eq!(unmet(&v, resource), (2 - amount).max(0));
                assert_eq!(own_gain(&v, resource, 1) > 0, amount < 2);
            }
        }
    }

    #[test]
    fn industry_values_both_inputs_for_an_existing_works() {
        let mut v = ready_view(1);
        v.rule_experiments.industry = true;
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::MunitionsWorks);
        v.industry = Some(legatum_core::industry::IndustryView {
            munitions_cities: vec![legatum_core::CityId(1)],
            munitions_used: 1,
            ..Default::default()
        });
        v.supply = vec![supply(Resource::Coal, 1, 1), supply(Resource::Niter, 1, 1)].into();
        for r in [Resource::Coal, Resource::Niter] {
            assert_eq!(unmet(&v, r), 1);
            assert!(own_gain(&v, r, 1) > 0);
        }
        v.industry.as_mut().unwrap().munitions_reserved = 1;
        for r in [Resource::Coal, Resource::Niter] {
            assert_eq!(unmet(&v, r), 0);
        }
    }

    #[test]
    fn industry_building_reserve_protects_forges_and_factories_only_in_industry_mode() {
        let mut v = ready_view(3);
        for c in &mut v.cities {
            c.population = 6;
        }
        v.research.known.push(TechId::Industrialization);
        v.players.iter_mut().find(|p| p.id == ME).unwrap().era = 4;
        // Standard mode: reserve is always 0.
        assert_eq!(industry_building_reserve(&v, Resource::Iron), 0);
        assert_eq!(industry_building_reserve(&v, Resource::Coal), 0);

        v.rule_experiments.industry = true;
        // Three pop-6 Workshop cities: reserve Iron for Forges (Coal reserve is 0 since Factories
        // do not consume Coal in Industry #3691).
        assert_eq!(industry_building_reserve(&v, Resource::Iron), 3);
        assert_eq!(industry_building_reserve(&v, Resource::Coal), 0);

        // Once 3 cities hold Forges, Iron reserve drops to 0.
        for c in &mut v.cities {
            c.detail.as_mut().unwrap().buildings =
                vec![BuildingKind::Workshop, BuildingKind::Forge];
        }
        assert_eq!(industry_building_reserve(&v, Resource::Iron), 0);
        assert_eq!(industry_building_reserve(&v, Resource::Coal), 0);
    }

    #[test]
    fn industry_values_enemy_munitions_inputs_for_visible_gunpowder_units() {
        let mut v = ViewBuilder::new(12, 12)
            .unit(1, ENEMY, UnitKind::Infantry, Hex::new(3, 5))
            .build();
        v.rule_experiments.industry = true;
        for r in [Resource::Coal, Resource::Niter] {
            assert!(rival_loss(&v, ENEMY, r, 1) > 0);
        }
        assert_eq!(rival_loss(&v, ENEMY, Resource::Oil, 1), 0);
    }

    #[test]
    fn industry_values_a_shared_fab_for_rockets_and_drones() {
        let mut v = ViewBuilder::new(12, 12)
            .unit(1, ENEMY, UnitKind::RocketArtillery, Hex::new(3, 5))
            .unit(2, ENEMY, UnitKind::CombatDrone, Hex::new(4, 5))
            .build();
        v.rule_experiments.industry = true;
        for r in [Resource::Oil, Resource::Silicon] {
            let pair = rival_loss(&v, ENEMY, r, 1);
            assert!(pair > 0);
            assert_eq!(pair, rival_loss(&v, ENEMY, r, 2));
        }
        assert!(rival_loss(&v, ENEMY, Resource::Niter, 1) > 0);
    }

    #[test]
    fn industry_empty_queue_clear_restores_bomber_machines_reserve() {
        let mut v = ready_view(2);
        v.rule_experiments.industry = true;
        v.research
            .known
            .extend([TechId::Combustion, TechId::Flight, TechId::AirPower]);
        v.cities[0].detail.as_mut().unwrap().producing = Some(legatum_core::ProductionItem::Unit {
            unit: UnitKind::Bomber,
        });
        v.industry = Some(legatum_core::industry::IndustryView {
            steel_supply: 2,
            steel_used: 0,
            machines_supply: 2,
            machines_used: 0,
            machines_reserved: 1,
            munitions_cities: vec![legatum_core::CityId(1)],
            munitions_reserved: 1,
            factory_cities: vec![legatum_core::CityId(1), legatum_core::CityId(2)],
            active_corridors: Vec::new(),
            ..Default::default()
        });
        v.supply = vec![
            supply(Resource::Oil, 2, 1),
            supply(Resource::Niter, 1, 1),
            supply(Resource::Coal, 1, 1),
        ]
        .into();

        // With the Bomber still queued in city 1, the 1-Bomber target is already satisfied.
        assert_eq!(industry_bomber_machines_reserve(&v, &[]), 0);

        // Explicitly clearing city 1's queue restores both spare Machines in `supply::budget` and
        // must restore the 1-Bomber reserve instead of falling back to `d.producing`.
        let clear = vec![legatum_core::Order::SetProductionQueue {
            city: legatum_core::CityId(1),
            queue: Vec::new(),
        }];
        assert_eq!(crate::supply::spare_after_with_machines(&v, &clear).1, 2);
        assert_eq!(industry_bomber_machines_reserve(&v, &clear), 1);
        v.supply[2].spare = -1;
        assert_eq!(industry_bomber_machines_reserve(&v, &clear), 0);
    }
}
