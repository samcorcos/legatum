//! Test-only "competent air defence" overlay for replay benchmarks (#2195).
//!
//! Not an AI and not shipped: `hill_suite --air-guard <arm>` rewrites the orders of the seats
//! that face the bomber seat, so a benchmark can ask what happens when the defenders use the
//! counter the rules already give them. It forces what a sensible human defender does once a
//! rival bases aircraft and is at War with it or has a city within strike range of one of its
//! cities:
//!
//! 1. research the shortest way to Air Power;
//! 2. upgrade every Biplane to a Fighter, and every Fighter to its newest form;
//! 3. add Fighters (Gold first, then the most productive cities) until every guard base holds
//!    its hangar's worth, keeping their materials back;
//! 4. hold every Fighter on guard (no strikes, no recon) and rebase it to the guard base nearest
//!    the bomber seat that has room.
//!
//! A guard base is one of the defender's cities within a Fighter's guard radius of one of its
//! cities the bomber seat can strike. The overlay pays the game's real prices (Gold, Production,
//! materials, hangar slots) and every order it adds passes `validate_orders`, so it cannot do anything
//! a player could not.

use legatum_core::experiments::RuleExperiments;
use legatum_core::industry::{self, Cost, SupplyKind};
use legatum_core::kind_set::KindSet;
use legatum_core::rules::units::check_upgrade;
use legatum_core::{
    CityId, GameState, Order, PlayerId, ProductionItem, TechId, UnitId, UnitKind, data, economy,
    eras, stockpile, validate_orders,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// What the overlay did in one run (summed over the defenders).
#[derive(Default, Serialize, Clone, Debug)]
pub struct Stats {
    /// Defender -> the turn the overlay switched on for it.
    pub triggered: BTreeMap<u8, u32>,
    pub research_steered: u32,
    pub upgrades: u32,
    pub buys: u32,
    pub builds_set: u32,
    pub rebases: u32,
    /// AI flight orders (strike, recon, rebase, upgrade) dropped to keep a Fighter on guard.
    pub flights_held: u32,
    /// AI orders dropped because they would take materials the missing Fighters need.
    pub materials_held: u32,
    /// Defender turns that wanted another Fighter and had no materials for it.
    pub starved_turns: u32,
    /// Overlay orders the engine refused (dropped before the turn resolved).
    pub refused: u32,
}

/// Which of the overlay's behaviours are on (`--air-guard NAME=CAP:LETTERS`), so a benchmark
/// can ask which of them does the work. All on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    /// `r`: steer research to Air Power.
    pub research: bool,
    /// `u`: upgrade Biplanes and Fighters.
    pub upgrade: bool,
    /// `b`: buy Fighters with Gold.
    pub buy: bool,
    /// `p`: set Fighter production.
    pub produce: bool,
    /// `g`: hold guards on guard (drop the AI's flight orders for them).
    pub hold: bool,
    /// `m`: move (rebase) guards to the front.
    pub rebase: bool,
    /// `o`: keep materials back for the Fighters still missing.
    pub materials: bool,
}

impl Parts {
    pub const ALL: Parts = Parts {
        research: true,
        upgrade: true,
        buy: true,
        produce: true,
        hold: true,
        rebase: true,
        materials: true,
    };

    pub fn parse(letters: &str) -> Parts {
        for c in letters.chars() {
            assert!(
                "rubpgmo".contains(c),
                "--air-guard part {c}: one of rubpgmo"
            );
        }
        let on = |c: char| letters.contains(c);
        Parts {
            research: on('r'),
            upgrade: on('u'),
            buy: on('b'),
            produce: on('p'),
            hold: on('g'),
            rebase: on('m'),
            materials: on('o'),
        }
    }
}

pub struct AirGuard {
    /// The most guard aircraft one defender keeps; 0 for no limit beyond its hangars.
    pub cap: usize,
    pub parts: Parts,
    triggered: BTreeSet<PlayerId>,
    pub stats: Stats,
}

fn is_true_fighter(kind: UnitKind) -> bool {
    data::is_fighter(kind) && kind != UnitKind::Biplane
}

/// The unknown technologies `goal` still needs: itself, its direct and indirect prerequisites,
/// and the earlier-era technologies the foundation rule demands.
fn needed(rules: RuleExperiments, known: &KindSet<TechId>, goal: TechId) -> KindSet<TechId> {
    let mut needed: KindSet<TechId> = KindSet::new();
    let mut frontier = vec![goal];
    while let Some(t) = frontier.pop() {
        if known.contains(&t) || !needed.insert(t) {
            continue;
        }
        frontier.extend(eras::prerequisites(rules, t).iter().copied());
        if let Some(foundation) = eras::foundation_era(t) {
            frontier.extend(
                eras::TECHS
                    .iter()
                    .filter(|d| d.era <= foundation)
                    .map(|d| d.id),
            );
        }
    }
    needed
}

/// The cheapest technology researchable now that `goal` still needs.
pub fn next_toward(
    rules: RuleExperiments,
    known: &KindSet<TechId>,
    goal: TechId,
) -> Option<TechId> {
    needed(rules, known, goal)
        .into_iter()
        .filter(|t| eras::researchable_with(rules, known, *t))
        .min_by_key(|t| (eras::tech_def(rules, *t).cost, *t))
}

impl AirGuard {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            parts: Parts::ALL,
            triggered: BTreeSet::new(),
            stats: Stats::default(),
        }
    }

    /// `ai`: the orders the defender's own AI chose this turn. Returns the orders to play.
    pub fn orders(
        &mut self,
        state: &GameState,
        seat: PlayerId,
        d: PlayerId,
        ai: Vec<Order>,
    ) -> Vec<Order> {
        if state.team_of(d) == state.team_of(seat) || !state.player(seat).alive {
            return ai;
        }
        let owner = |a: &legatum_core::state::Aircraft| state.cities.get(&a.city).map(|c| c.owner);
        // How far the bomber seat's aircraft reach from its cities (a Bomber's range at least:
        // any of its aircraft can become one).
        let seat_planes: Vec<UnitKind> = state
            .aircraft
            .iter()
            .filter(|a| owner(a) == Some(seat))
            .map(|a| a.kind)
            .collect();
        let reach = seat_planes
            .iter()
            .map(|k| {
                if data::has_unlimited_air_range(*k) {
                    i32::MAX / 4
                } else {
                    data::unit_stats(*k).range
                }
            })
            .max()
            .unwrap_or(0)
            .max(data::BOMBER_RANGE);
        let seat_cities: Vec<_> = state.cities_of(seat).map(|c| c.pos).collect();
        let front = |pos: legatum_core::Hex| {
            seat_cities
                .iter()
                .map(|s| s.distance(pos))
                .min()
                .unwrap_or(i32::MAX)
        };
        if !self.triggered.contains(&d) {
            let near = state.cities_of(d).any(|c| front(c.pos) <= reach);
            if seat_planes.is_empty() || !(near || state.at_war(d, seat)) {
                return ai;
            }
            self.triggered.insert(d);
            self.stats.triggered.insert(d.0, state.turn);
        }
        let player = state.player(d);
        let knows_air_power = player.techs.contains(&TechId::AirPower);
        let cap = data::air_base_cap(&player.techs);
        let mut mine: Vec<Order> = Vec::new();

        // 1. Research.
        let mut hold_research = false;
        if self.parts.research
            && let Some(pick) = next_toward(
                state.setup.rule_experiments,
                &player.techs,
                TechId::AirPower,
            )
        {
            hold_research = true;
            let on_path = player.researching.is_some_and(|r| {
                needed(
                    state.setup.rule_experiments,
                    &player.techs,
                    TechId::AirPower,
                )
                .contains(&r)
            });
            if !on_path {
                mine.push(Order::SetResearch { tech: pick });
                self.stats.research_steered += 1;
            }
        }

        // The defender's guard aircraft and where they may stand.
        let own: Vec<&legatum_core::state::Aircraft> = state
            .aircraft
            .iter()
            .filter(|a| owner(a) == Some(d))
            .collect();
        let guards: Vec<&legatum_core::state::Aircraft> = own
            .iter()
            .copied()
            .filter(|a| data::is_fighter(a.kind))
            .collect();
        let guard_ids: BTreeSet<UnitId> = guards.iter().map(|a| a.id).collect();
        let threatened: Vec<legatum_core::Hex> = state
            .cities_of(d)
            .filter(|c| front(c.pos) <= reach)
            .map(|c| c.pos)
            .collect();
        let mut bases: Vec<(i32, CityId)> = state
            .cities_of(d)
            .filter(|c| {
                threatened
                    .iter()
                    .any(|t| t.distance(c.pos) <= data::fighter_guard_radius(UnitKind::Fighter))
            })
            .map(|c| (front(c.pos), c.id))
            .collect();
        bases.sort();
        let rank: BTreeMap<CityId, usize> =
            bases.iter().enumerate().map(|(i, b)| (b.1, i)).collect();
        let others_in = |city: CityId| {
            own.iter()
                .filter(|a| a.city == city && !guard_ids.contains(&a.id))
                .count()
        };
        let slots: BTreeMap<CityId, usize> = bases
            .iter()
            .map(|b| (b.1, cap.saturating_sub(others_in(b.1))))
            .collect();
        let mut wanted: usize = slots.values().sum();
        if self.cap > 0 {
            wanted = wanted.min(self.cap);
        }
        let building_guard = |c: &legatum_core::state::City| matches!(c.producing, Some(ProductionItem::Unit { unit }) if data::is_fighter(unit));
        let in_build = state.cities_of(d).filter(|c| building_guard(c)).count();
        let mut have = guards.len() + in_build;

        // 2. Upgrades. The engine takes an aircraft to its newest researched form, which may cost
        // a material the old one did not.
        let rules = state.setup.rule_experiments;
        let mut left = Free::of(state, d);
        let upgrade_costs = |from, to| industry::upgrade_costs(rules, from, to);
        let mut gold = player.gold;
        let mut ordered: BTreeSet<UnitId> = BTreeSet::new();
        if knows_air_power && self.parts.upgrade {
            for a in guards.iter().filter(|a| a.kind == UnitKind::Biplane) {
                if let Ok((to, price)) =
                    legatum_core::rules::air::upgrade_price(state, d, a.id, Some(UnitKind::Fighter))
                    && price <= gold
                    && left.take(&upgrade_costs(a.kind, to))
                {
                    gold -= price;
                    ordered.insert(a.id);
                    mine.push(Order::UpgradeAircraft {
                        plane: a.id,
                        to: Some(UnitKind::Fighter),
                    });
                    self.stats.upgrades += 1;
                }
            }
        }

        // Fighters move on to their newest form too (a Jet Fighter downs a Bomber in one meeting).
        for a in guards
            .iter()
            .filter(|a| self.parts.upgrade && a.kind != UnitKind::Biplane)
        {
            if let Ok((to, price)) = legatum_core::rules::air::upgrade_price(state, d, a.id, None)
                && price <= gold
                && left.take(&upgrade_costs(a.kind, to))
            {
                gold -= price;
                ordered.insert(a.id);
                mine.push(Order::UpgradeAircraft {
                    plane: a.id,
                    to: None,
                });
                self.stats.upgrades += 1;
            }
        }

        // 3. More Fighters: one bought a turn, the rest built.
        let knows = |kind: UnitKind| {
            data::unit_requires(state.setup.rule_experiments, kind)
                .is_none_or(|t| player.techs.contains(&t))
        };
        let item_costs = |item| industry::item_costs(rules, player.faction, &player.techs, item);
        let unit_costs = |unit| item_costs(ProductionItem::Unit { unit });
        let new_kind = if knows(UnitKind::StealthFighter)
            && left.count(&unit_costs(UnitKind::StealthFighter)) > 0
        {
            Some(UnitKind::StealthFighter)
        } else if knows(UnitKind::JetFighter) {
            Some(UnitKind::JetFighter)
        } else if knows_air_power {
            Some(UnitKind::Fighter)
        } else if player.techs.contains(&TechId::Flight) {
            Some(UnitKind::Biplane)
        } else {
            None
        };
        // What a new Fighter costs: the materials the overlay keeps back.
        let needs = new_kind.map_or_else(Vec::new, unit_costs);
        let mut my_cities: BTreeSet<CityId> = BTreeSet::new();
        let hangar_count = |city: CityId| own.iter().filter(|a| a.city == city).count();
        if let Some(kind) = new_kind
            && have < wanted
        {
            let item = ProductionItem::Unit { unit: kind };
            if self.parts.buy
                && kind != UnitKind::Biplane
                && left.count(&needs) > 0
                && let Some(city) = bases
                    .iter()
                    .filter_map(|b| state.cities.get(&b.1))
                    .filter(|c| {
                        hangar_count(c.id) < cap && c.last_purchase_turn != Some(state.turn)
                    })
                    .find(|c| economy::buy_cost_for(state, c, item).is_some_and(|p| p <= gold))
                    .map(|c| c.id)
            {
                left.take(&needs);
                have += 1;
                mine.push(Order::BuyItem { city, item });
                self.stats.buys += 1;
            }
            // Builders: a city whose ground build already set the materials aside first (the swap
            // uses no more), then the most productive.
            let n_cities = state.cities_of(d).count();
            let max_builders = if self.parts.produce {
                n_cities.div_ceil(3).max(1)
            } else {
                0
            };
            let mut candidates: Vec<(bool, i32, CityId)> = state
                .cities_of(d)
                .filter(|c| !building_guard(c) && hangar_count(c.id) < cap)
                .filter(|c| {
                    !matches!(c.producing, Some(ProductionItem::Unit { unit }) if data::is_aircraft(unit))
                })
                .filter(|c| economy::can_produce(state, c, item))
                .map(|c| {
                    let set_aside = c.producing.map_or_else(Vec::new, item_costs);
                    (
                        !needs.iter().all(|cost| {
                            stockpile::amount_of(&set_aside, cost.kind) >= cost.amount
                        }),
                        -economy::city_totals(state, c).production,
                        c.id,
                    )
                })
                .collect();
            candidates.sort();
            let mut builders = in_build;
            let mut starved = false;
            for (needs_more, _, city) in candidates {
                if have >= wanted || builders >= max_builders {
                    break;
                }
                if needs_more && !left.take(&needs) {
                    starved = true;
                    continue;
                }
                have += 1;
                builders += 1;
                my_cities.insert(city);
                mine.push(Order::SetProduction { city, item });
                self.stats.builds_set += 1;
            }
            if starved || (left.count(&needs) <= 0 && have < wanted) {
                self.stats.starved_turns += 1;
            }
        }

        // 4. Rebase guards toward the front: the base nearest the bomber seat fills first.
        let place = |city: CityId| rank.get(&city).copied().unwrap_or(usize::MAX);
        let mut at: BTreeMap<UnitId, CityId> = guards.iter().map(|a| (a.id, a.city)).collect();
        for (_, base) in bases.iter().filter(|_| self.parts.rebase) {
            loop {
                let here = at.values().filter(|c| *c == base).count();
                if here >= slots[base] {
                    break;
                }
                // Pull the guard standing furthest back, if it stands behind this base.
                let donor = at
                    .iter()
                    .filter(|(id, c)| !ordered.contains(id) && place(**c) > place(*base))
                    .max_by_key(|(id, c)| (place(**c), std::cmp::Reverse(**id)))
                    .map(|(id, _)| *id);
                let Some(plane) = donor else { break };
                at.insert(plane, *base);
                ordered.insert(plane);
                mine.push(Order::Rebase { plane, to: *base });
                self.stats.rebases += 1;
            }
        }

        // The AI's own orders, minus what would undo the above.
        let short = wanted.saturating_sub(have) as i32;
        let mut kept: Vec<Order> = Vec::with_capacity(ai.len());
        // An AI order that takes what a Fighter needs goes through only while there is more of it
        // than the missing Fighters will use.
        let keep_back = self.parts.materials;
        let mut take_from_fighters = |costs: Vec<Cost>, stats: &mut Stats| {
            let shared: Vec<Cost> = (costs.into_iter())
                .filter(|cost| stockpile::amount_of(&needs, cost.kind) > 0)
                .collect();
            if !keep_back || shared.is_empty() {
                return false;
            }
            let spare = shared.iter().all(|cost| {
                let fighters = short * stockpile::amount_of(&needs, cost.kind);
                left.0.get(&cost.kind).copied().unwrap_or(0) - fighters >= cost.amount
            });
            if spare && left.take(&shared) {
                return false;
            }
            stats.materials_held += 1;
            true
        };
        for o in ai {
            let drop = match &o {
                Order::SetResearch { .. }
                | Order::SetResearchQueue { .. }
                | Order::SetResearchGoal { .. } => hold_research,
                Order::AirStrike { plane, .. }
                | Order::AirRecon { plane, .. }
                | Order::AirHeal { plane }
                | Order::Rebase { plane, .. }
                | Order::UpgradeAircraft { plane, .. }
                    if self.parts.hold && guard_ids.contains(plane) =>
                {
                    self.stats.flights_held += 1;
                    true
                }
                Order::DisbandUnit { unit } if guard_ids.contains(unit) => true,
                Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                    if my_cities.contains(city)
                        || state.cities.get(city).is_some_and(building_guard) =>
                {
                    true
                }
                Order::SetProduction { item, .. } | Order::BuyItem { item, .. }
                    if !is_aircraft(item) =>
                {
                    take_from_fighters(item_costs(*item), &mut self.stats)
                }
                Order::SetProductionQueue { queue, .. } => queue
                    .first()
                    .filter(|item| !is_aircraft(item))
                    .is_some_and(|item| take_from_fighters(item_costs(*item), &mut self.stats)),
                Order::UpgradeUnit { unit } => state.units.get(unit).is_some_and(|u| {
                    check_upgrade(state, d, *unit, i32::MAX).is_ok_and(|(to, _)| {
                        take_from_fighters(upgrade_costs(u.kind, to), &mut self.stats)
                    })
                }),
                _ => false,
            };
            if !drop {
                kept.push(o);
            }
        }

        // Only orders the engine accepts. Ours go first in the list; when the engine still
        // refuses one alongside the AI's own spending, the AI's Gold orders for the turn give
        // way (the Fighters come first), and whatever it refuses after that is dropped.
        let n = mine.len();
        let refused = |all: &[Order]| -> BTreeSet<usize> {
            let errors = validate_orders(state, d, all);
            if std::env::var("AIR_GUARD_TRACE").is_ok() {
                for e in errors.iter().filter(|e| e.index < n) {
                    eprintln!(
                        "AIR_GUARD T{} p{} refused {:?}: {}",
                        state.turn, d.0, all[e.index], e.message
                    );
                }
            }
            errors
                .into_iter()
                .map(|e| e.index)
                .filter(|i| *i < n)
                .collect()
        };
        mine.extend(kept);
        let mut bad = refused(&mine);
        if !bad.is_empty() {
            let mut i = 0;
            mine.retain(|o| {
                i += 1;
                i <= n
                    || !matches!(
                        o,
                        Order::BuyItem { .. }
                            | Order::BuyTile { .. }
                            | Order::BuyCity { .. }
                            | Order::HireUnit { .. }
                            | Order::UpgradeUnit { .. }
                            | Order::UpgradeSiege { .. }
                            | Order::GiveGold { .. }
                    )
            });
            bad = refused(&mine);
        }
        self.stats.refused += bad.len() as u32;
        let mut i = 0;
        mine.retain(|_| {
            i += 1;
            !bad.contains(&(i - 1))
        });
        mine
    }
}

fn is_aircraft(item: &ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if data::is_aircraft(*unit))
}

/// What the defender's stock has free this turn.
struct Free(BTreeMap<SupplyKind, i32>);

impl Free {
    fn of(state: &GameState, p: PlayerId) -> Self {
        let free = |&kind: &SupplyKind| (kind, stockpile::free(state, p, kind, None));
        Free(state.player(p).stock.keys().map(free).collect())
    }

    /// How many times it covers `costs`.
    fn count(&self, costs: &[Cost]) -> i32 {
        (costs.iter())
            .map(|c| self.0.get(&c.kind).copied().unwrap_or(0) / c.amount)
            .min()
            .unwrap_or(i32::MAX)
    }

    /// Pay `costs` once, if the stock covers them.
    fn take(&mut self, costs: &[Cost]) -> bool {
        let covered = self.count(costs) > 0;
        if covered {
            for cost in costs {
                *self.0.get_mut(&cost.kind).expect("a covered material") -= cost.amount;
            }
        }
        covered
    }
}

/// True Fighters (not Biplanes) based in cities of anyone but `seat`.
pub fn defender_fighters(state: &GameState, seat: PlayerId) -> u32 {
    state
        .aircraft
        .iter()
        .filter(|a| is_true_fighter(a.kind))
        .filter(|a| state.cities.get(&a.city).is_some_and(|c| c.owner != seat))
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_toward_walks_foundation_then_prerequisites_then_goal() {
        let mut known: KindSet<TechId> = KindSet::new();
        let mut steps = 0;
        while let Some(t) = next_toward(RuleExperiments::default(), &known, TechId::AirPower) {
            assert!(
                eras::researchable_with(Default::default(), &known, t),
                "{t:?} not researchable"
            );
            known.insert(t);
            steps += 1;
            assert!(steps < 200);
        }
        assert!(known.contains(&TechId::AirPower));
        assert!(known.contains(&TechId::Flight));
        // Nothing past Air Power's own era is taken on the way.
        let air_era = eras::era_of_tech(TechId::AirPower);
        assert!(known.iter().all(|t| eras::era_of_tech(*t) <= air_era));
        // Every earlier-era technology is: Air Power's foundation rule needs them all.
        let foundation = eras::foundation_era(TechId::AirPower).unwrap();
        assert!(
            eras::TECHS
                .iter()
                .filter(|d| d.era <= foundation)
                .all(|d| known.contains(&d.id))
        );
    }

    #[test]
    fn next_toward_is_done_once_the_goal_is_known() {
        let known: KindSet<TechId> = eras::TECHS.iter().map(|d| d.id).collect();
        assert_eq!(
            next_toward(RuleExperiments::default(), &known, TechId::AirPower),
            None
        );
    }
}
