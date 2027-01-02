//! What materials are worth (user, 2026-10-19: resources are a core reason for war; 2026-10-22:
//! each era is defined by its resource; 2026-12-30: they pile up and each use costs a lump;
//! 2026-12-31: the lump depends on the use, and works turn materials into goods every turn).
//!
//! One list prices everything: the uses the empire would make of a material in the next
//! [`HORIZON`] turns, best first, each worth the Production per turn it adds. Those uses are
//! cities ready for a building that needs it (its yield, priced like the tile score, or the goods
//! it makes), units waiting to upgrade (the stronger unit's premium), new units and aircraft, and
//! the goods the works would make of it, at what those goods are wanted for. Each
//! use takes its own amount, and those worth most for each unit of the material come first. The stock pays for the first ones, so more of a resource is worth the next
//! ones in line, and nothing once every use is covered.
//!
//! A deposit is worth the uses its income pays for over the horizon. A lump in a deal is worth
//! the uses it pays for now. Only public facts and the seat's own view are read: a rival's loss
//! comes from its visible units.

use crate::supply::{PLAN_TURNS, Stock};
use legatum_core::data;
use legatum_core::experiments::RuleExperiments;
use legatum_core::industry::{self, Cost};
use legatum_core::resources::{self, Resource};
use legatum_core::stockpile::amount_of;
use legatum_core::view::CityView;
use legatum_core::{
    BuildingKind, Faction, Hex, PlayerId, PlayerView, SupplyKind, UnitKind, Yields,
};
use std::collections::BTreeMap;

/// Turns over which a deposit's income is counted.
pub(crate) const HORIZON: i32 = 30;
/// Units an empire may train per city over the horizon, and so the goods it can use.
const UNITS_PER_CITY: usize = 3;

/// Cities one more Munitions Works or Chip Fab arms, after the first.
const CITIES_PER_WORKS: usize = 4;
/// What a Munitions Works or Chip Fab is worth in Production per turn: the goods it makes over the
/// horizon, less what it uses for them.
const WORKS_WORTH: i32 = 20;

/// One thing the empire would spend a material on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Use {
    /// Production per turn it adds.
    worth: i32,
    /// How much of the material it takes.
    amount: i32,
}

impl Use {
    /// `item`'s share for `kind`, when it costs `costs` and is worth `worth` in all.
    fn share(costs: &[Cost], kind: SupplyKind, worth: i32) -> Option<Self> {
        let amount = amount_of(costs, kind);
        (amount > 0).then(|| Self {
            worth: (worth / costs.len() as i32).max(1),
            amount,
        })
    }
}

/// Most worth for each unit first.
fn best_first(uses: &mut [Use]) {
    uses.sort_by_key(|u| {
        std::cmp::Reverse((i64::from(u.worth) * 1000 / i64::from(u.amount), u.worth))
    });
}

/// A yield in Production per turn, priced like the tile score (Food 4, Production 3, Gold 2,
/// Science 3, over Production's 3).
pub(crate) fn production_worth(y: Yields) -> i32 {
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
            BuildingKind::MunitionsWorks | BuildingKind::ChipFab => WORKS_WORTH,
            _ => base,
        }
    } else {
        base
    }
}

/// The uses waiting for a resource now, each worth Production per turn. None until it is revealed.
struct Waiting {
    /// Cities ready for a key building (one technology away counts half).
    buildings: Vec<Use>,
    /// Units whose upgrade needs it, each worth its strength premium.
    upgrades: Vec<Use>,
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
    let (plant, forge) = (
        industry::recipe(SupplyKind::Niter),
        industry::recipe(SupplyKind::Steel),
    );
    let cache = SupplyDemandCache::default();
    let used = plant.uses.iter();
    let used: i32 = used
        .map(|cost| kind_loss_cached(view, &cache, cost.kind, cost.amount))
        .sum();
    // The Forge under it no longer uses its Iron and Coal.
    let freed = forge.uses.iter().filter_map(|cost| {
        Some(own_gain_cached(
            view,
            &cache,
            cost.kind.as_resource()?,
            cost.amount,
        ))
    });
    let steel = kind_loss_cached(view, &cache, SupplyKind::Steel, forge.makes) - freed.sum::<i32>();
    let gain = own_gain_cached(view, &cache, Resource::Niter, plant.makes) - used - steel.max(0);
    (gain * PLANT_VALUE_PER_PRODUCTION).max(0)
}

/// Build score of a Haber–Bosch Plant per Production per turn its Niter is worth.
const PLANT_VALUE_PER_PRODUCTION: i32 = 30;

/// What the empire can spend of `kind` over the next `turns`, before its works take any: they are
/// one use of it among others ([`works_uses`]).
fn supply_over(view: &PlayerView, stock: &Stock, kind: SupplyKind, turns: i32) -> i32 {
    let Some(row) = view.stockpiles.iter().find(|s| s.kind == kind) else {
        return stock.free(kind).max(0);
    };
    // The outlook knows what ends, and when. What the works will have used comes back on top of it.
    let turn = turns as usize - 1;
    let comes = row.coming[turn] + row.used.get(turn).copied().unwrap_or(0);
    (stock.free(kind) + comes).max(0)
}

/// What the works would use of `kind` over the horizon: the goods the empire still has a use for
/// once those in stock are spent, as far as the works that stand can make them. The first works of
/// a kind counts as soon as its technology is known. Each good's worth is shared by its materials.
fn works_uses(goods: &[(SupplyKind, i32, Vec<Use>)], kind: SupplyKind) -> Vec<Use> {
    let mut out = Vec::new();
    for (good, can_make, uses) in goods {
        let recipe = industry::recipe(*good);
        let per = amount_of(recipe.uses, kind);
        if per == 0 {
            continue;
        }
        let whole: i32 = recipe.uses.iter().map(|cost| cost.amount).sum();
        let mut can_make = *can_make;
        for u in uses {
            let made = u.amount.min(can_make);
            can_make -= made;
            if made == 0 {
                break;
            }
            out.push(Use {
                worth: (u.worth * made / u.amount * per / whole).max(1),
                amount: (made * per + recipe.makes - 1) / recipe.makes,
            });
        }
    }
    out
}

/// Whether this seat is Aztecs under `AztecsNoHorses` (so mounted Steel units cannot be built).
fn aztec_no_horses(view: &PlayerView) -> bool {
    view.faction_of(view.me) == Faction::Aztecs
        && !view
            .rule_experiments
            .faction_rules_off
            .contains(legatum_core::experiments::FactionRule::AztecsNoHorses)
}

/// Follow `kind`'s known upgrade chain to its newest unlocked successor, if any.
fn latest_known_upgrade(view: &PlayerView, kind: UnitKind) -> Option<UnitKind> {
    let rules = view.rule_experiments;
    let mut cur = kind;
    let mut best = None;
    while let Some(next) = data::unit_stats(cur).upgrades_to {
        if !knows(view, data::unit_requires(rules, next)) {
            break;
        }
        best = Some(next);
        cur = next;
    }
    best
}

/// How much of `kind` (`Munitions` or `Niter`) to reserve for `era_lag >= 2` combat units
/// awaiting Munitions upgrades, plus `MunitionsWorks` inputs when Munitions stock is short.
pub(crate) fn era_lag_munitions_reserve(view: &PlayerView, kind: SupplyKind) -> i32 {
    if !view.rule_experiments.industry {
        return 0;
    }
    let era = view.era_of(view.me);
    let munitions_needed: i32 = view
        .units
        .iter()
        .filter(|u| {
            u.owner == view.me
                && u.military
                && u.kind != UnitKind::Scout
                && era.saturating_sub(data::unit_era_tier(u.kind)) >= 2
        })
        .filter_map(|u| {
            let to = latest_known_upgrade(view, u.kind)?;
            let amt = amount_of(
                &industry::upgrade_costs(view.rule_experiments, u.kind, to),
                SupplyKind::Munitions,
            );
            (amt > 0).then_some(amt)
        })
        .sum();
    if munitions_needed == 0 {
        return 0;
    }
    match kind {
        SupplyKind::Munitions => munitions_needed,
        SupplyKind::Niter => {
            let short = (munitions_needed - Stock::of(view).free(SupplyKind::Munitions)).max(0);
            let recipe = industry::recipe(SupplyKind::Munitions);
            let niter_per_batch = amount_of(recipe.uses, SupplyKind::Niter);
            let for_making = (short * niter_per_batch + recipe.makes - 1) / recipe.makes;
            let works_missing = view
                .industry
                .as_ref()
                .is_some_and(|ind| ind.munitions_cities.is_empty());
            let for_works = if works_missing {
                let techs = view.research.known.iter().copied().collect();
                amount_of(
                    &industry::item_costs(
                        view.rule_experiments,
                        view.faction_of(view.me),
                        &techs,
                        legatum_core::ProductionItem::Building {
                            building: BuildingKind::MunitionsWorks,
                        },
                    ),
                    SupplyKind::Niter,
                )
            } else {
                0
            };
            for_making + for_works
        }
        _ => 0,
    }
}

/// Whether the empire has combat units lagging at least two eras behind that need `Munitions`
/// along their known upgrade chain to modernize (Industry mode).
pub(crate) fn has_era_lag_munitions_upgrades(view: &PlayerView) -> bool {
    era_lag_munitions_reserve(view, SupplyKind::Munitions) > 0
}

/// Whether Steel is already abundant (`> 80`) or stranded for `AztecsNoHorses` with no Factory
/// once they hold enough Steel (`>= 50`) for their first Factory.
fn steel_saturated(view: &PlayerView) -> bool {
    if !view.rule_experiments.industry {
        return false;
    }
    let steel_free = Stock::of(view).free(SupplyKind::Steel);
    let factories = view
        .industry
        .as_ref()
        .map_or(0, |ind| ind.factory_cities.len());
    steel_free > 80 || (aztec_no_horses(view) && factories == 0 && steel_free >= 50)
}

/// How much of `good` the empire's works can make over the horizon with the materials.
fn works_capacity(view: &PlayerView, good: SupplyKind) -> i32 {
    let Some(ind) = &view.industry else {
        return 0;
    };
    if good == SupplyKind::Steel && steel_saturated(view) {
        return 0;
    }
    let standing = match good {
        SupplyKind::Steel => ind.forge_cities.len(),
        SupplyKind::Munitions => ind.munitions_cities.len(),
        SupplyKind::Machines => ind.factory_cities.len(),
        _ => ind.chip_fab_cities.len(),
    } as i32;
    let works = legatum_core::stockpile::works_that_make(good);
    let known = knows(view, data::building_requires(view.rule_experiments, works));
    standing.max(i32::from(known)) * industry::recipe(good).makes * HORIZON
}

/// The strategic resource on a tile, unless too little is left to count as income.
fn lasting_deposit(t: &legatum_core::view::TileView) -> Option<Resource> {
    let (r, ground) = t.deposit()?;
    (2 * ground.left >= HORIZON).then_some(r)
}

fn waiting(view: &PlayerView, kind: SupplyKind) -> Option<Waiting> {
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
    let techs = view.research.known.iter().copied().collect();
    for building in BuildingKind::ALL {
        let item = legatum_core::ProductionItem::Building { building };
        let costs = industry::item_costs(rules, faction, &techs, item);
        let share = |worth| Use::share(&costs, kind, worth);
        if share(1).is_none() {
            continue;
        }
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
                fertilizer_prospects(view)
                    .filter_map(|food| share(production_worth(Yields::new(food, 0, 0, 0)))),
            );
            continue;
        }
        let gate = rules.building_min_population(building);
        let below = data::building_predecessor(building);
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
        // A few works arm a whole empire, where every city wants its own Forge — unless Steel is
        // already abundant (>80) or stranded for AztecsNoHorses without a Factory.
        let ready = match building {
            BuildingKind::MunitionsWorks | BuildingKind::ChipFab => {
                let (standing, cities) = view.industry.as_ref().map_or((0, 0), |ind| {
                    let standing = if building == BuildingKind::ChipFab {
                        ind.chip_fab_cities.len()
                    } else {
                        ind.munitions_cities.len()
                    };
                    (standing, own_cities().count())
                });
                ready.min((1 + cities / CITIES_PER_WORKS).saturating_sub(standing))
            }
            BuildingKind::Forge if rules.industry => {
                let standing_forges = view
                    .industry
                    .as_ref()
                    .map_or(0, |ind| ind.forge_cities.len());
                let factories = view
                    .industry
                    .as_ref()
                    .map_or(0, |ind| ind.factory_cities.len());
                let steel_free = Stock::of(view).free(SupplyKind::Steel);
                let germany_ruhr_pending = faction == Faction::Germany
                    && view.players.iter().any(|p| {
                        p.id == view.me
                            && !p.faction_goal_done
                            && p.rule() == legatum_core::goals::GoalRule::Factories
                    });
                if germany_ruhr_pending {
                    ready
                } else if standing_forges >= 1
                    && (steel_free > 80 || (aztec_no_horses(view) && factories == 0))
                {
                    // Still allow Forges needed as the missing prerequisite for the empire's
                    // first two Factories once Industrialization is known or near.
                    let ind_tech = legatum_core::TechId::Industrialization;
                    let industrial_near = knows(view, Some(ind_tech))
                        || view.research.current == Some(ind_tech)
                        || view.research.queue.contains(&ind_tech)
                        || view.era_of(view.me) + 1 >= legatum_core::eras::era_of_tech(ind_tech);
                    let factory_pop = rules.building_min_population(BuildingKind::Factory);
                    let capable_forges_without_factory = own_cities()
                        .filter(|(c, d)| {
                            c.population >= factory_pop - 1
                                && data::has_building(&d.buildings, BuildingKind::Forge)
                                && !data::has_building(&d.buildings, BuildingKind::Factory)
                        })
                        .count();
                    let ready_factory_hosts = own_cities()
                        .filter(|(c, d)| {
                            c.population >= factory_pop - 1
                                && below.is_none_or(|b| data::has_building(&d.buildings, b))
                                && !data::has_building(&d.buildings, BuildingKind::Forge)
                                && d.producing != Some(item)
                        })
                        .count();
                    let needed = if industrial_near
                        && factories < 2
                        && (factories >= 1 || capable_forges_without_factory == 0)
                    {
                        (2 - factories).saturating_sub(capable_forges_without_factory)
                    } else {
                        0
                    };
                    ready.min(ready_factory_hosts).min(needed)
                } else {
                    ready
                }
            }
            _ => ready,
        };
        buildings.extend(
            std::iter::repeat_n(share(building_worth(rules, faction, building)), ready).flatten(),
        );
    }
    let upgrades = view
        .units
        .iter()
        .filter(|u| u.owner == view.me)
        .filter_map(|u| {
            let to = if rules.industry {
                latest_known_upgrade(view, u.kind)?
            } else {
                data::unit_stats(u.kind).upgrades_to?
            };
            let costs = industry::upgrade_costs(rules, u.kind, to);
            knows(view, data::unit_requires(rules, to))
                .then(|| Use::share(&costs, kind, unit_worth(faction, u.kind, to)))
                .flatten()
        })
        .collect();
    Some(Waiting {
        buildings,
        upgrades,
    })
}

/// A unit's strength premium as Production per turn.
fn unit_worth(faction: Faction, from: UnitKind, to: UnitKind) -> i32 {
    strength_premium_milli(faction, from, to) / 1000
}

fn knows(view: &PlayerView, tech: Option<legatum_core::TechId>) -> bool {
    tech.is_none_or(|t| view.research.known.contains(&t))
}

/// Uses still to come over the horizon: new units and aircraft.
fn prospects(view: &PlayerView, kind: SupplyKind) -> Vec<Use> {
    let rules = view.rule_experiments;
    let no_horses = aztec_no_horses(view);
    let recruit = UnitKind::ALL
        .into_iter()
        .filter(|&u| {
            data::unit_stats(u).military
                && !data::is_aircraft(u)
                && !(no_horses && data::is_horse_mounted(u))
                && knows(view, data::unit_requires(rules, u))
                && can_arm(view, u)
        })
        .filter_map(|to| {
            let costs = industry::unit_costs(rules, to);
            let from = UnitKind::ALL
                .into_iter()
                .filter(|_| amount_of(&costs, kind) > 0)
                .find(|f| data::unit_stats(*f).upgrades_to == Some(to))?;
            let worth = unit_worth(view.faction_of(view.me), from, to);
            Use::share(&costs, kind, worth)
        })
        .max_by_key(|u| u.worth);
    let mut units = Vec::new();
    if let Some(recruit) = recruit {
        let cities = view.cities.iter().filter(|c| c.owner == view.me).count();
        units.resize(cities * UNITS_PER_CITY, recruit);
    }
    if view.research.known.contains(&legatum_core::TechId::Flight) {
        units.extend(aircraft_prospects(view, kind));
    }
    units
}

/// The Fighters missing from the guard while enemy aircraft are known, each worth its whole
/// Production: nothing else stops a Bomber.
fn guard_uses(view: &PlayerView, kind: SupplyKind, guards: i32) -> Vec<Use> {
    let newest = [
        UnitKind::StealthFighter,
        UnitKind::JetFighter,
        UnitKind::Fighter,
        UnitKind::Biplane,
    ]
    .into_iter()
    .find(|&u| knows(view, data::unit_requires(view.rule_experiments, u)));
    let Some(guard) = newest.filter(|&u| can_arm(view, u)) else {
        return Vec::new();
    };
    let costs = industry::unit_costs(view.rule_experiments, guard);
    let worth = data::unit_stats_for(view.faction_of(view.me), guard).cost / HORIZON;
    Use::share(&costs, kind, worth).map_or_else(Vec::new, |u| vec![u; guards.max(0) as usize])
}

/// Whether a city could build `unit` once it had the materials: Machines need a Factory beside.
fn can_arm(view: &PlayerView, unit: UnitKind) -> bool {
    !industry::unit_machines_need(unit)
        || view
            .industry
            .as_ref()
            .is_none_or(|ind| !ind.factory_cities.is_empty())
}

/// One plane that needs `kind` for each city that has none based there or in production.
fn aircraft_prospects(view: &PlayerView, kind: SupplyKind) -> Vec<Use> {
    let planes: Vec<(UnitKind, Vec<Cost>)> = [
        UnitKind::Biplane,
        UnitKind::Bomber,
        UnitKind::JetBomber,
        UnitKind::Fighter,
        UnitKind::JetFighter,
    ]
    .into_iter()
    .filter_map(|unit| {
        let costs = industry::unit_costs(view.rule_experiments, unit);
        (amount_of(&costs, kind) > 0 && can_arm(view, unit)).then_some((unit, costs))
    })
    .collect();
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
    let mut uses: Vec<Use> = own
        .into_iter()
        .filter(|c| !building(c))
        .filter_map(|c| {
            planes
                .iter()
                .filter_map(|(unit, costs)| {
                    let worth =
                        crate::air::production_value_with_policy(view, c, *unit, 0, &[]) / 300;
                    let pays = worth >= costs.len() as i32;
                    pays.then(|| Use::share(costs, kind, worth)).flatten()
                })
                .max_by_key(|u| u.worth)
        })
        .collect();
    best_first(&mut uses);
    uses.truncate(vacancies);
    uses
}

/// What the use is worth that has to wait when one of the uses the stock covers soon goes
/// elsewhere. 0 when there is enough for every one of the `users` and one more.
fn displaced(view: &PlayerView, resource: Resource, mut users: Vec<Use>) -> i32 {
    let Some(kind) = SupplyKind::from_resource(resource) else {
        return 0;
    };
    best_first(&mut users);
    let mut left = Stock::of(view).free_soon(kind);
    let mut last = None;
    for user in users {
        left -= user.amount;
        if left < 0 {
            return last.unwrap_or(user).worth;
        }
        last = Some(user);
    }
    last.filter(|user| left < user.amount)
        .map_or(0, |user| user.worth)
}

/// Value of the best building or upgrade that waits when an aircraft takes the Oil.
pub(crate) fn aircraft_oil_opportunity(view: &PlayerView, war_percent: i32) -> i32 {
    let Some(d) = waiting(view, SupplyKind::Oil) else {
        return 0;
    };
    let percent = if at_war(view) { war_percent } else { 100 };
    let mut users = d.buildings;
    users.extend(d.upgrades.into_iter().map(|u| Use {
        worth: u.worth * percent / 100,
        ..u
    }));
    displaced(view, Resource::Oil, users)
}

fn at_war(view: &PlayerView) -> bool {
    view.players
        .iter()
        .any(|p| p.alive && !view.same_team(view.me, p.id) && view.at_war(view.me, p.id))
}

/// Every use of one material, best first, and what pays for them.
struct Priced {
    uses: Vec<Use>,
    /// The uses as a trade prices them: a unit's strength counts more at war. Income is priced
    /// over the whole horizon, which this war may not last.
    lumps: Vec<Use>,
    /// What the empire can spend within [`HORIZON`] and within [`PLAN_TURNS`].
    horizon: i32,
    plan: i32,
}

impl Priced {
    /// `goods`: what of each good made from `kind` is still wanted, best first, and what the works
    /// can make of it.
    fn of(
        view: &PlayerView,
        kind: SupplyKind,
        arms: ArmsDemand,
        goods: &[(SupplyKind, i32, Vec<Use>)],
    ) -> Option<Self> {
        let now = waiting(view, kind)?;
        let works = works_uses(goods, kind);
        let units = [
            now.upgrades,
            prospects(view, kind),
            guard_uses(view, kind, arms.guards),
        ]
        .concat();
        let uses = |percent: i32| {
            let armed = units.iter().map(|u| Use {
                worth: u.worth * percent / 100,
                ..*u
            });
            let mut uses: Vec<Use> = (now.buildings.iter().copied())
                .chain(armed)
                .chain(works.iter().copied())
                .collect();
            best_first(&mut uses);
            uses
        };
        let stock = Stock::of(view);
        Some(Self {
            lumps: uses(if at_war(view) {
                arms.war_percent.max(100)
            } else {
                100
            }),
            uses: uses(100),
            horizon: supply_over(view, &stock, kind, HORIZON),
            plan: supply_over(view, &stock, kind, PLAN_TURNS),
        })
    }

    /// Production per turn, in thousandths, of the uses paid for by the units of the resource
    /// from the `from`th to the `to`th. Part of a use counts in proportion, so the value of
    /// each further unit never rises.
    fn milli(uses: &[Use], from: i32, to: i32) -> i32 {
        let mut start = 0;
        let mut milli = 0;
        for u in uses {
            let end = start + u.amount;
            let units = (to.min(end) - from.max(start)).max(0);
            milli += i64::from(u.worth) * i64::from(units) * 1000 / i64::from(u.amount);
            start = end;
        }
        milli.min(i64::from(i32::MAX)) as i32
    }

    /// Income arrives over the whole horizon, so on average its uses count for half of it.
    fn income(&self, from: i32, to: i32) -> i32 {
        Self::milli(&self.uses, from, to) / 2000
    }

    /// The uses `held` does not pay for.
    fn unpaid(&self, held: i32) -> Vec<Use> {
        let mut left = held.max(0);
        let uses = self.uses.iter().filter(|u| {
            let paid = u.amount <= left;
            left -= if paid { u.amount } else { left };
            !paid
        });
        uses.copied().collect()
    }

    fn unmet(&self) -> i32 {
        let mut end = 0;
        let covered = self.uses.iter().take_while(|u| {
            end += u.amount;
            end <= self.horizon
        });
        (self.uses.len() - covered.count()) as i32
    }

    /// What the next use the plan does not cover still lacks after `already` more; when it covers
    /// them all, 1.
    fn next_lacks(&self, already: i32) -> i32 {
        let have = self.plan + already;
        let mut end = 0;
        let ends = self.lumps.iter().map(|u| {
            end += u.amount;
            end
        });
        ends.into_iter()
            .find(|&end| end > have)
            .map_or(1, |end| end - have)
    }
}

/// The planner's lazy memo of [`Priced`] for each material. The view is fixed for the
/// life of a planner, so each material's uses are too.
#[derive(Default)]
pub(crate) struct SupplyDemandCache {
    pub(crate) arms: ArmsDemand,
    slots: std::cell::RefCell<BTreeMap<SupplyKind, Option<Priced>>>,
}

/// What the planner knows of the army's needs that the view doesn't say.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ArmsDemand {
    /// `supply_war_percent`.
    pub(crate) war_percent: i32,
    /// `Planner::guard_fighters_missing`.
    pub(crate) guards: i32,
}

impl SupplyDemandCache {
    pub(crate) fn new(arms: ArmsDemand) -> Self {
        Self {
            arms,
            ..Self::default()
        }
    }

    fn with(&self, view: &PlayerView, resource: Resource, f: impl FnOnce(&Priced) -> i32) -> i32 {
        SupplyKind::from_resource(resource).map_or(0, |kind| self.kind(view, kind, f))
    }

    fn kind(&self, view: &PlayerView, kind: SupplyKind, f: impl FnOnce(&Priced) -> i32) -> i32 {
        self.price(view, kind);
        self.slots.borrow()[&kind].as_ref().map_or(0, f)
    }

    /// Price `kind`, after the goods made from it.
    fn price(&self, view: &PlayerView, kind: SupplyKind) {
        if self.slots.borrow().contains_key(&kind) {
            return;
        }
        let goods: Vec<_> = [
            SupplyKind::Steel,
            SupplyKind::Munitions,
            SupplyKind::Machines,
            SupplyKind::Microchips,
        ]
        .into_iter()
        .filter(|&good| amount_of(industry::recipe(good).uses, kind) > 0)
        .filter_map(|good| match works_capacity(view, good) {
            0 => None,
            can_make => {
                self.price(view, good);
                let slots = self.slots.borrow();
                let held = Stock::of(view).free(good);
                Some((good, can_make, slots[&good].as_ref()?.unpaid(held)))
            }
        })
        .collect();
        let priced = Priced::of(view, kind, self.arms, &goods);
        self.slots.borrow_mut().insert(kind, priced);
    }
}

/// Production per turn that `per_turn` more income of `resource` is worth to this seat.
pub(crate) fn own_gain(view: &PlayerView, resource: Resource, per_turn: i32) -> i32 {
    own_gain_cached(view, &SupplyDemandCache::default(), resource, per_turn)
}

/// Production per turn that a one-time `amount` of `resource` added to the empire's deposits is
/// worth over [`HORIZON`] (not a recurring income each turn).
pub(crate) fn own_lump_gain(view: &PlayerView, resource: Resource, amount: i32) -> i32 {
    if amount <= 0 {
        return 0;
    }
    let cache = SupplyDemandCache::default();
    cache.with(view, resource, |p| p.income(p.horizon, p.horizon + amount))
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

/// Production per turn that losing `per_turn` income of `kind` costs this seat.
fn kind_loss_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    kind: SupplyKind,
    per_turn: i32,
) -> i32 {
    cache.kind(view, kind, |p| {
        p.income(p.horizon - per_turn * HORIZON, p.horizon)
    })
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
    kind: SupplyKind,
    already: i32,
    amount: i32,
) -> i32 {
    cache.kind(view, kind, |p| {
        let now = p.plan + already;
        Priced::milli(&p.lumps, now.min(now + amount), now.max(now + amount))
    })
}

/// How much more of `kind` the next use lacks that the stock and the income of the next few turns
/// don't pay for, once `already` more has come in.
pub(crate) fn next_use_lacks(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    kind: SupplyKind,
    already: i32,
) -> i32 {
    cache.kind(view, kind, |p| p.next_lacks(already)).max(1)
}

/// Uses of `resource` nothing will pay for within the horizon.
pub(crate) fn unmet_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    resource: Resource,
) -> i32 {
    cache.with(view, resource, Priced::unmet)
}

/// Uses of `kind` (raw or manufactured) nothing will pay for within the horizon.
pub(crate) fn unmet_kind_cached(
    view: &PlayerView,
    cache: &SupplyDemandCache,
    kind: SupplyKind,
) -> i32 {
    cache.kind(view, kind, Priced::unmet)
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
    // Machines are what is being kept: the rest of a Bomber's cost must be there.
    let armed = legatum_core::industry::unit_costs(view.rule_experiments, UnitKind::Bomber)
        .into_iter()
        .filter(|c| c.kind != SupplyKind::Machines)
        .map(|c| stock.times(c))
        .min()
        .unwrap_or(0);
    (target - bombers as i32).max(0).min(armed)
}

/// Production per turn, in thousandths, the extra strength of `to` over `from` is worth: the
/// premium share of the cheaper unit's cost, spread over the 30-turn planning horizon. The
/// stronger unit is worth it where fights decide things; the same materials in a key building pay
/// their Production every turn.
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
) -> bool {
    if war_percent == 0 {
        return true;
    }
    let waiting = SupplyKind::from_resource(resource).and_then(|kind| waiting(view, kind));
    let buildings = waiting.map_or_else(Vec::new, |d| d.buildings);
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
    let amount = |kind| {
        let costs = industry::unit_costs(view.rule_experiments, kind);
        SupplyKind::from_resource(resource).map_or(0, |r| amount_of(&costs, r))
    };
    let mut costs: Vec<(i32, i32)> = view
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
        .map(|kind| (data::unit_stats_for(faction, kind).cost, amount(kind)))
        .filter(|&(_, amount)| amount > 0)
        .collect();
    costs.sort_unstable_by(|a, b| b.cmp(a));
    let mut left = per_turn.max(0) * HORIZON;
    let replacements = costs.into_iter().take_while(|&(_, amount)| {
        left -= amount;
        left >= 0
    });
    // A quarter: income arrives over the whole horizon, and the Production can go elsewhere.
    replacements.map(|(cost, _)| cost).sum::<i32>() / (HORIZON * 4)
}

/// What a full deposit of `resource` pays this seat a turn once improved.
fn my_supply(view: &PlayerView, resource: Resource) -> i32 {
    resources::mine_supply_gain_for(
        view.rule_experiments,
        view.faction_of(view.me),
        &view.research.known.iter().copied().collect(),
        resource,
    )
}

/// The strategic deposits `city` works or could work: those in its land that are nearer to it than
/// to its owner's other cities.
pub(crate) fn city_deposits(view: &PlayerView, city: &CityView) -> Vec<Resource> {
    let others: Vec<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == city.owner && c.id != city.id)
        .map(|c| c.pos)
        .collect();
    city.pos
        .within_iter(legatum_core::capital_supply::reach_in_view(view, city) + 1)
        .filter_map(|h| view.tile(h).map(|t| (h, t)))
        .filter(|(h, t)| {
            t.owner == Some(city.owner)
                && others
                    .iter()
                    .all(|o| o.distance(*h) > city.pos.distance(*h))
        })
        .filter_map(|(_, t)| lasting_deposit(t))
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
    let mut deposits: BTreeMap<Resource, i32> = BTreeMap::new();
    for r in city_deposits(view, city) {
        *deposits.entry(r).or_default() += 1;
    }
    // What a rival's technologies add to its mines is not known.
    let theirs = resources::mine_supply_gain(
        view.faction_of(city.owner),
        view.rule_experiments.faction_rules_off,
    );
    deposits.into_iter().fold((0, 0), |(gain, loss), (r, n)| {
        (
            gain + own_gain_cached(view, cache, r, n * my_supply(view, r)),
            loss + rival_loss(view, city.owner, r, n * theirs),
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
    for h in pos.within_iter(data::CITY_WORK_RADIUS) {
        if let Some(r) = view.tile(h).and_then(lasting_deposit) {
            *income.entry(r).or_default() += my_supply(view, r);
        }
    }
    income
        .into_iter()
        .map(|(r, n)| own_gain_cached(view, cache, r, n))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, stockpile};
    use crate::market::LOT;
    use legatum_core::{TechId, UnitKind};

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

    /// What `lump` more of `resource` is worth now, in thousandths.
    fn lump(v: &PlayerView, resource: Resource, already: i32, amount: i32) -> i32 {
        lump_milli_cached(
            v,
            &SupplyDemandCache::default(),
            SupplyKind::from_resource(resource).unwrap(),
            already,
            amount,
        )
    }

    fn unmet(v: &PlayerView, resource: Resource) -> i32 {
        unmet_cached(v, &SupplyDemandCache::default(), resource)
    }

    #[test]
    fn a_settlement_gains_the_deposits_in_its_work_radius() {
        let mut v = ready_view(1);
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 0, 0)].into();
        let site = Hex::new(14, 10);
        let owned = Hex::new(15, 10);
        let i = v.index(owned).unwrap();
        v.tiles[i].owner = Some(ME);
        v.tiles[i].resource = Some(Resource::Iron);
        assert!(site_gain(&v, site) > 0);
    }

    #[test]
    fn a_deposit_that_is_nearly_empty_is_counted_for_what_it_still_pays() {
        // Steam Power, 3 Iron left: 2 this turn and 1 the next. Germany is paid double.
        for (faction, pays) in [(1, 3), (2, 6)] {
            let mut row = stockpile(SupplyKind::Iron, 1, 2 * faction);
            row.coming = (1..=30).map(|t| pays.min(2 * faction * t)).collect();
            row.deposits = vec![resources::DepositView {
                hex: Hex::new(0, 0),
                city: None,
                mined: true,
                pillaged: false,
                blocked: false,
                unguarded_outpost: false,
                supply: 2 * faction,
                to_come: pays,
                ground: resources::Ground {
                    size: Default::default(),
                    left: 3,
                },
                turns_left: Some(2),
            }];
            let first = 2 * faction;
            row.coming = (0..row.coming.len())
                .map(|t| if t == 0 { first } else { pays })
                .collect();
            let mut v = ready_view(1);
            v.stockpiles = vec![row].into();
            let stock = Stock::of(&v);
            assert_eq!(supply_over(&v, &stock, SupplyKind::Iron, 30), 1 + pays);
            assert_eq!(stock.free_soon(SupplyKind::Iron), 1 + pays);
            let iron = |amount| {
                [Cost {
                    kind: SupplyKind::Iron,
                    amount,
                }]
            };
            assert_eq!(stock.turns_until(&iron(1 + pays)), Some(2));
            assert_eq!(stock.turns_until(&iron(2 + pays)), None);
        }
    }

    #[test]
    fn iron_is_worth_the_best_uses_the_stock_leaves_unpaid() {
        let mut v = ready_view(3);
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 0, 0)].into();
        let forge = building_worth(v.rule_experiments, v.faction_of(ME), BuildingKind::Forge);
        // One a turn for 30 turns pays for three Forges, half of the time on average.
        assert_eq!(own_gain(&v, Resource::Iron, 1), 3 * forge / 2);
        assert_eq!(lump(&v, Resource::Iron, 0, LOT), forge * 1000);
        let unpaid = unmet(&v, Resource::Iron);
        assert!(unpaid >= 3);
        // A pile pays for uses exactly as income does, whatever the income is.
        v.stockpiles[0].held = 20;
        assert_eq!(unmet(&v, Resource::Iron), unpaid - 2);
        assert_eq!(lump(&v, Resource::Iron, 0, LOT), forge * 1000);
        assert!(lump(&v, Resource::Iron, LOT, LOT) < forge * 1000);
        v.stockpiles[0].held = unpaid * LOT;
        assert_eq!(own_gain(&v, Resource::Iron, 3), 0);
        assert_eq!(lump(&v, Resource::Iron, 0, LOT), 0);
    }

    #[test]
    fn a_pikeman_waits_for_a_forge_unless_a_war_makes_its_strength_pay() {
        let mut v = ready_view(2);
        // No war: the fixture's default is the legacy all-war rule.
        v.diplomacy.legacy = false;
        let outbids = |v: &PlayerView, pct| {
            unit_outbids_industry(
                v,
                UnitKind::Phalangite,
                UnitKind::Pikeman,
                Resource::Iron,
                pct,
            )
        };
        // Iron for two and two cities ready for a Forge: every use is wanted.
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 20, 0)].into();
        assert!(!outbids(&v, 800));
        // Iron for more than the cities want: no Forge waits.
        v.stockpiles[0].held = 40;
        assert!(outbids(&v, 800));
        // At war the unit's strength counts several times over.
        v.stockpiles[0].held = 20;
        v.diplomacy.legacy = true;
        assert!(outbids(&v, 2000));
        assert!(!outbids(&v, 100));
    }

    #[test]
    fn a_hidden_resource_is_worth_nothing() {
        let mut v = ready_view(2);
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 0, 0)].into();
        v.stockpiles[0].revealed = false;
        assert_eq!(own_gain(&v, Resource::Iron, 2), 0);
    }

    #[test]
    fn oil_prices_a_useful_bomber_even_without_a_ready_lab() {
        let mut v = ViewBuilder::new(24, 16)
            .city_with_detail(1, ME, Hex::new(5, 8), 5)
            .city(2, ENEMY, Hex::new(12, 8), 5)
            .build();
        v.research.known.push(TechId::Flight);
        v.stockpiles = vec![stockpile(SupplyKind::Oil, 0, 0)].into();
        assert_eq!(unmet(&v, Resource::Oil), 1);
        assert!(own_gain(&v, Resource::Oil, 1) > 0);
        // A second Oil source has no further air use in this one-city empire.
        assert_eq!(
            own_gain(&v, Resource::Oil, 2),
            own_gain(&v, Resource::Oil, 1)
        );
    }

    /// One city ready for a Research Lab.
    fn lab_view() -> PlayerView {
        let mut v = ready_view(1);
        v.cities[0].population = 8;
        v.cities[0].detail.as_mut().unwrap().buildings = vec![BuildingKind::University];
        v.research.known.push(TechId::Electronics);
        v
    }

    #[test]
    fn an_aircraft_prices_the_lab_it_would_displace() {
        let mut v = lab_view();
        v.stockpiles = vec![stockpile(SupplyKind::Oil, 10, 0)].into();
        assert_eq!(
            aircraft_oil_opportunity(&v, 800),
            building_worth(
                v.rule_experiments,
                v.faction_of(ME),
                BuildingKind::ResearchLab,
            )
        );
        v.stockpiles[0].held = 20;
        assert_eq!(aircraft_oil_opportunity(&v, 800), 0);
    }

    #[test]
    fn a_pile_absorbs_a_lost_deposit() {
        let mut v = lab_view();
        v.stockpiles = vec![stockpile(SupplyKind::Oil, 200, 2)].into();
        assert_eq!(
            kind_loss_cached(&v, &SupplyDemandCache::default(), SupplyKind::Oil, 2),
            0
        );
        v.stockpiles[0].held = 0;
        assert!(kind_loss_cached(&v, &SupplyDemandCache::default(), SupplyKind::Oil, 2) > 0);
    }

    #[test]
    fn a_city_holding_iron_is_a_prize_worth_its_income() {
        let mut v = ready_view(4);
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 0, 0)].into();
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
        assert_eq!(city_deposits(&v, &enemy), vec![Resource::Iron]);
        let (gain, _) = capture_value(&v, &enemy);
        assert!(gain > 0);
        assert_eq!(gain, own_gain(&v, Resource::Iron, 1));
        v.players.iter_mut().find(|p| p.id == ME).unwrap().faction = Faction::Germany;
        let (german_gain, _) = capture_value(&v, &enemy);
        assert_eq!(german_gain, own_gain(&v, Resource::Iron, 2));
    }

    #[test]
    fn supply_demand_cache_matches_uncached_queries() {
        let mut v = ready_view(3);
        v.stockpiles = vec![
            stockpile(SupplyKind::Iron, 10, 1),
            stockpile(SupplyKind::Coal, 0, 0),
            stockpile(SupplyKind::Oil, 0, 1),
        ]
        .into();
        v.research.known.push(TechId::Flight);
        let site = Hex::new(14, 10);
        let i = v.index(Hex::new(15, 10)).unwrap();
        v.tiles[i].resource = Some(Resource::Iron);
        let cache = SupplyDemandCache::default();
        // The second pass reads the warm cache.
        for _ in 0..2 {
            for r in Resource::STRATEGIC {
                assert_eq!(unmet_cached(&v, &cache, r), unmet(&v, r));
                for n in 0..=4 {
                    assert_eq!(own_gain_cached(&v, &cache, r, n), own_gain(&v, r, n));
                }
            }
            assert_eq!(site_gain_cached(&v, &cache, site), site_gain(&v, site));
        }
    }

    #[test]
    fn industry_plant_needs_unserved_farms() {
        use legatum_core::{CityId, Order};
        let mut v = ready_view(2);
        v.rule_experiments.industry = true;
        v.research.known.push(TechId::Industrialization);
        v.industry = Some(legatum_core::industry::IndustryView {
            factory_cities: vec![CityId(1), CityId(2)],
            ..Default::default()
        });
        v.stockpiles = vec![
            stockpile(SupplyKind::Niter, 0, 0),
            stockpile(SupplyKind::Oil, 0, 1),
        ]
        .into();
        let farms = [Hex::new(4, 5), Hex::new(2, 5), Hex::new(3, 6)];
        for farm in farms {
            let idx = v.index(farm).unwrap();
            v.tiles[idx].improvement = Some(legatum_core::view::TileImprovement {
                kind: legatum_core::ImprovementKind::Farm,
                upgraded: false,
                railways: false,
                pillaged: false,
                fertilizer_food: 0,
            });
        }
        assert_eq!(plant_value(&v, &[]), 0);
        let city = v.cities[0].detail.as_mut().unwrap();
        city.buildings.push(BuildingKind::Mill);
        city.yields.worked = farms.to_vec();
        // Blocked Works are missing from the affordable view.
        assert!(plant_value(&v, &[]) > 0);
        assert!(own_gain(&v, Resource::Niter, 1) > 0);
        let plant = Order::SetProduction {
            city: CityId(1),
            item: industry::PLANT,
        };
        assert_eq!(plant_value(&v, std::slice::from_ref(&plant)), 0);
        v.stockpiles[0] = stockpile(SupplyKind::Niter, 0, 1);
        assert_eq!(plant_value(&v, &[]), 0);
    }

    #[test]
    fn industry_values_coal_for_factories_and_oil_for_engines() {
        let mut v = ready_view(3);
        v.rule_experiments.industry = true;
        v.research.known.extend([
            TechId::Machinery,
            TechId::Gunpowder,
            TechId::Industrialization,
            TechId::Combustion,
            TechId::Automobile,
        ]);
        v.industry = Some(legatum_core::industry::IndustryView {
            factory_cities: vec![legatum_core::CityId(1), legatum_core::CityId(2)],
            ..Default::default()
        });
        for c in &mut v.cities {
            c.population = 6;
            c.detail
                .as_mut()
                .unwrap()
                .buildings
                .push(BuildingKind::Forge);
        }
        v.stockpiles = vec![
            stockpile(SupplyKind::Coal, 0, 0),
            stockpile(SupplyKind::Oil, 0, 1),
        ]
        .into();
        assert_eq!(aircraft_oil_opportunity(&v, 800), 0);
        assert!(own_gain(&v, Resource::Oil, 2) > 0);
        assert!(own_gain(&v, Resource::Coal, 2) > 0);
    }

    #[test]
    fn an_empire_wants_niter_for_as_many_works_as_arm_it() {
        let mut v = ready_view(5);
        v.rule_experiments.industry = true;
        v.industry = Some(Default::default());
        v.research
            .known
            .extend([TechId::Machinery, TechId::Gunpowder]);
        let mut needs = |niter| {
            v.stockpiles = vec![stockpile(SupplyKind::Niter, niter, 0)].into();
            unmet(&v, Resource::Niter)
        };
        // Five cities want two works, at 50 each.
        assert_eq!([0, 60, 100].map(&mut needs), [2, 1, 0]);
    }

    #[test]
    fn works_that_stand_need_no_more_inputs() {
        let mut v = ready_view(1);
        v.rule_experiments.industry = true;
        v.research
            .known
            .extend([TechId::Machinery, TechId::Gunpowder]);
        v.industry = Some(Default::default());
        v.stockpiles = vec![stockpile(SupplyKind::Niter, 0, 0)].into();
        assert!(own_gain(&v, Resource::Niter, 1) > 0);
        v.industry = Some(legatum_core::industry::IndustryView {
            munitions_cities: vec![legatum_core::CityId(1)],
            ..Default::default()
        });
        assert_eq!(own_gain(&v, Resource::Niter, 1), 0);
    }

    /// Works run without materials, so an enemy's units lose only what they cost themselves.
    #[test]
    fn industry_counts_only_the_oil_an_enemys_units_burn() {
        let mut v = ViewBuilder::new(12, 12)
            .unit(1, ENEMY, UnitKind::Infantry, Hex::new(3, 5))
            .unit(2, ENEMY, UnitKind::Tank, Hex::new(4, 5))
            .build();
        v.rule_experiments.industry = true;
        assert!(rival_loss(&v, ENEMY, Resource::Oil, 1) > 0);
        for r in [Resource::Coal, Resource::Niter, Resource::Iron] {
            assert_eq!(rival_loss(&v, ENEMY, r, 1), 0);
        }
    }

    #[test]
    fn industry_empty_queue_clear_restores_the_bomber_reserve() {
        let mut v = ready_view(2);
        v.rule_experiments.industry = true;
        v.research
            .known
            .extend([TechId::Combustion, TechId::Flight, TechId::AirPower]);
        v.cities[0].detail.as_mut().unwrap().producing = Some(legatum_core::ProductionItem::Unit {
            unit: UnitKind::Bomber,
        });
        v.industry = Some(legatum_core::industry::IndustryView {
            munitions_cities: vec![legatum_core::CityId(1)],
            factory_cities: vec![legatum_core::CityId(1), legatum_core::CityId(2)],
            ..Default::default()
        });
        let with_bomber = |kind, held| legatum_core::stockpile::StockpileView {
            set_aside: if kind == SupplyKind::Oil { 10 } else { 30 },
            ..stockpile(kind, held, 0)
        };
        v.stockpiles = vec![
            with_bomber(SupplyKind::Munitions, 30),
            with_bomber(SupplyKind::Machines, 60),
            with_bomber(SupplyKind::Oil, 20),
        ]
        .into();

        // The Bomber in city 1 is the one the empire wants.
        assert_eq!(bomber_reserve(&v, &[]), 0);

        // Clearing city 1's queue gives its materials back, and the empire wants a Bomber again.
        let clear = vec![legatum_core::Order::SetProductionQueue {
            city: legatum_core::CityId(1),
            queue: Vec::new(),
        }];
        assert_eq!(Stock::after(&v, &clear).uses(SupplyKind::Machines), 2);
        assert_eq!(bomber_reserve(&v, &clear), 1);
        // Nothing is kept for a Bomber that can't be armed.
        v.cities[0].detail.as_mut().unwrap().producing = None;
        v.stockpiles[0] = stockpile(SupplyKind::Munitions, 0, 0);
        assert_eq!(bomber_reserve(&v, &[]), 0);
    }

    #[test]
    fn industry_stops_valuing_iron_for_forges_when_steel_is_abundant_or_stranded_for_aztecs() {
        let mut v = ready_view(3);
        v.rule_experiments.industry = true;
        v.players.iter_mut().find(|p| p.id == ME).unwrap().faction = Faction::Aztecs;
        v.research.known.extend([
            TechId::IronWorking,
            TechId::Chivalry,
            TechId::Gunpowder,
            TechId::Industrialization,
        ]);
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Forge);
        v.industry = Some(legatum_core::industry::IndustryView {
            forge_cities: vec![legatum_core::CityId(1)],
            munitions_cities: vec![legatum_core::CityId(1)],
            ..Default::default()
        });
        v.stockpiles = vec![
            stockpile(SupplyKind::Iron, 0, 0),
            stockpile(SupplyKind::Coal, 40, 2),
            stockpile(SupplyKind::Steel, 120, 3),
            stockpile(SupplyKind::Munitions, 200, 3),
        ]
        .into();
        // With >80 Steel and AztecsNoHorses + 0 Factories (and City 1 already a Forge-capable
        // host for Factory #1), Iron should not be valued for redundant Forges or Forge-Steel.
        v.cities[0].population = 6;
        assert_eq!(
            lump_milli_cached(&v, &SupplyDemandCache::default(), SupplyKind::Iron, 0, LOT),
            0
        );
        // Once City 1 completes Factory #1, City 2 (pop 6) still needs a Forge to unlock
        // Factory #2, so Iron demand resumes for that prerequisite Forge.
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Factory);
        v.cities[1].population = 6;
        v.industry.as_mut().unwrap().factory_cities = vec![legatum_core::CityId(1)];
        assert!(
            lump_milli_cached(&v, &SupplyDemandCache::default(), SupplyKind::Iron, 0, LOT) > 0,
            "2nd Factory prerequisite Forge must keep Iron demand alive even above 80 Steel"
        );
        // Germany with pending Ruhr Foundries also keeps Iron demand for Forges above 80 Steel.
        let mut ger = ready_view(3);
        ger.rule_experiments.industry = true;
        ger.players.iter_mut().find(|p| p.id == ME).unwrap().faction = Faction::Germany;
        ger.players
            .iter_mut()
            .find(|p| p.id == ME)
            .unwrap()
            .faction_goal_done = false;
        ger.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Forge);
        ger.industry = Some(legatum_core::industry::IndustryView {
            forge_cities: vec![legatum_core::CityId(1)],
            munitions_cities: vec![legatum_core::CityId(1)],
            ..Default::default()
        });
        ger.stockpiles = vec![
            stockpile(SupplyKind::Iron, 0, 0),
            stockpile(SupplyKind::Coal, 40, 2),
            stockpile(SupplyKind::Steel, 120, 3),
            stockpile(SupplyKind::Munitions, 200, 3),
        ]
        .into();
        assert!(
            lump_milli_cached(
                &ger,
                &SupplyDemandCache::default(),
                SupplyKind::Iron,
                0,
                LOT
            ) > 0,
            "Germany with pending Ruhr Foundries must keep Iron demand for Forges above 80 Steel"
        );
    }
}
