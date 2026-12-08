//! Byzantium's **Buy a city** and **the fall of Constantinople** (core `buy_city.rs`, rules 85),
//! played from both sides. AI only: every read is the planner's own `PlayerView` (the public
//! prices in `city_buys`, the public capitals in `byzantine_capitals`, public treasuries and
//! armies), never the game state (pillar 6).
//!
//! **Buyer** (`plan_city_purchase`, gene `buy_city_value`). Each city Byzantium may buy is worth
//! what founding an equal city would cost: a Settler's Gold price (twice that when no good site is
//! left to found), `POP_GOLD` per population beyond the first for the growth turns, the full Gold
//! price of its buildings (the price charges 20%), `LAND_GOLD` for its land and output from the
//! first turn, and `GOAL_GOLD` for a goal's held VP in it. The gene weights that worth against the
//! city's price. Of the cities within reach (affordable now, or net income pays the rest within
//! gene `buy_city_bank_turns`), the best positive gain is bought now if affordable, else the
//! treasury is held for it (`city_buy_savings`, part of `gold_reserve`). No purchase while an
//! enemy at War stands near our cities.
//!
//! **Capital** (gene `byz_capital_guard`). Its capture takes every other city, so the capital's
//! wanted garrison and its garrison and Walls value grow with the cities that ride on it
//! (`byz_capital_garrison_value`, `byz_capital_walls_value`). In the original capital the Walls
//! of Constantinople (`goal_forge_heir.rs::constantinople_walls_value`) are the goal and the
//! capital's Walls at once; they buy time, and the garrison still has to answer the siege.
//!
//! **Border defence** (`byz_border_guard`). In peace a city whose land touches a Byzantium's wants
//! a defender to raise its price.
//!
//! **Rivals' targets** (gene `byz_capital_target`). A Byzantine capital is worth
//! every other known Byzantine city as a conquest, campaign or strike target
//! (`byz_collapse_value`, `byz_collapse_cities`).
use crate::scripted::Planner;
use legatum_core::buy_city::CityBuyView;
use legatum_core::experiments::FactionRule;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{BuildingKind, Faction, Hex, Order, ProductionItem, UnitKind, army, data};

/// Gold per population beyond the first: the growth turns a founded city would still need.
const POP_GOLD: i32 = 120;
/// Gold for a city's land and its output from the first turn.
const LAND_GOLD: i32 = 100;
/// Gold for a goal's held VP in the city (it follows the holder).
const GOAL_GOLD: i32 = 600;
/// Gain bonus per hex between the city and its owner's capital (capped at 10 hexes).
const FAR_GOLD_PER_HEX: i32 = 5;

/// One appraised buyable city.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Appraisal {
    pub city: legatum_core::CityId,
    pub price: i32,
    /// Gold-equivalent worth, weighted by the gene.
    pub value: i32,
    /// Net gain in Gold (`value - price + far`).
    pub gain: i32,
    /// The order is legal now.
    pub ready: bool,
    /// Only the treasury blocks it.
    pub short_of_gold: bool,
}

impl Planner<'_> {
    fn byzantium_buys(&self) -> bool {
        self.faction == Faction::Byzantium
            && self.decisions.buy_city_value > 0
            && self.rule_on(FactionRule::ByzantiumBuyCity)
    }

    /// A Settler's Gold price for us: what founding a city costs.
    fn settler_gold(&self) -> i32 {
        let v = self.view();
        let cost = v.rule_experiments.base_production_cost(
            self.faction,
            ProductionItem::Unit {
                unit: UnitKind::Settler,
            },
        );
        cost * data::BUY_COST_PERCENT / 100
    }

    /// Gold-equivalent worth of a buyable city (see the module doc).
    pub(crate) fn city_buy_worth(&self, buy: &CityBuyView, city: &CityView) -> i32 {
        let founding = self.settler_gold() * if self.count_good_sites(1) == 0 { 2 } else { 1 };
        let goal = if buy.holds_goal { GOAL_GOLD } else { 0 };
        founding + POP_GOLD * (city.population - 1).max(0) + buy.buildings_gold + LAND_GOLD + goal
    }

    /// Every city we could buy, appraised at its current price.
    pub(crate) fn city_buy_appraisals(&self) -> Vec<Appraisal> {
        let v = self.view();
        let gene = self.decisions.buy_city_value;
        let mut out = Vec::new();
        for b in v.city_buys.iter().filter(|b| b.buyer == v.me) {
            let ready = b.blocker.is_none();
            let short_of_gold = b.short_of_gold > 0;
            if !ready && !short_of_gold {
                continue;
            }
            let Some(city) = v.cities.iter().find(|c| c.id == b.city) else {
                continue;
            };
            let value = self.city_buy_worth(b, city) * gene / 100;
            let price = b.price.max(1);
            let far = v
                .cities
                .iter()
                .find(|c| c.owner == city.owner && c.is_capital)
                .map_or(0, |cap| {
                    cap.pos.distance(city.pos).min(10) * FAR_GOLD_PER_HEX
                });
            let gain = value - price + far;
            out.push(Appraisal {
                city: b.city,
                price,
                value,
                gain,
                ready,
                short_of_gold,
            });
        }
        out
    }

    /// An enemy at War stands within three hexes of one of our cities: the Gold defends first.
    fn war_at_home(&self) -> bool {
        let v = self.view();
        self.ctx.threat_units.iter().any(|u| {
            u.military
                && !u.owner.is_barbarian()
                && v.at_war(v.me, u.owner)
                && self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|c| c.pos.distance(u.pos) <= 3)
        })
    }

    /// Byzantium: buy the best city, or bank toward it (see the module doc).
    pub(crate) fn plan_city_purchase(&mut self) {
        if !self.byzantium_buys() {
            return;
        }
        let v = self.view();
        if self.war_at_home() {
            return;
        }
        let good: Vec<Appraisal> = self
            .city_buy_appraisals()
            .into_iter()
            .filter(|a| a.gain > 0)
            .collect();
        let key = |a: &&Appraisal| {
            (
                a.gain,
                std::cmp::Reverse(a.city),
                std::cmp::Reverse(a.price),
            )
        };
        let gold = self.gold_left;
        let income = v.economy.gold_per_turn.total;
        let affordable = |a: &Appraisal| a.ready && a.price <= gold;
        // Within reach: affordable now, or income pays the rest within `buy_city_bank_turns`.
        let reach = |a: &&Appraisal| {
            let need = a.price - gold.max(0);
            affordable(a)
                || (income > 0
                    && (need + income - 1) / income <= self.decisions.buy_city_bank_turns)
        };
        let best = if self.difficulty == legatum_core::AiDifficulty::Hard {
            // Hard Byzantium: always buy an affordable profitable city immediately rather than
            // holding Gold for a slightly higher-gain unaffordable city several turns away.
            good.iter()
                .filter(|a| affordable(a))
                .max_by_key(key)
                .or_else(|| good.iter().filter(reach).max_by_key(key))
                .copied()
        } else {
            good.iter().filter(reach).max_by_key(key).copied()
        };
        let Some(best) = best else {
            return;
        };
        if affordable(&best) {
            self.orders.push(Order::BuyCity { city: best.city });
            self.gold_left -= best.price;
        } else {
            // Hard Byzantium: never freeze treasury in `city_buy_savings` while at war with any
            // empire so Gold stays available for army modernization upgrades and defenders.
            let at_war_any = self.difficulty == legatum_core::AiDifficulty::Hard
                && v.players
                    .iter()
                    .any(|p| p.alive && !p.id.is_barbarian() && v.at_war(v.me, p.id));
            if !at_war_any {
                self.city_buy_savings = best.price;
            }
        }
    }

    // ---------- The capital (the fall of Constantinople) ----------

    /// Cities that would fall with `city`, ours: our current capital while the collapse is on and
    /// the gene is on. 0 otherwise.
    pub(crate) fn byz_capital_riders(&self, city: &CityView) -> i32 {
        let v = self.view();
        if self.faction != Faction::Byzantium
            || self.decisions.byz_capital_guard == 0
            || !self.rule_on(FactionRule::ByzantiumCollapse)
            || city.owner != v.me
            || !city.is_capital
        {
            return 0;
        }
        self.ctx.own_cities.len() as i32 - 1
    }

    /// Fresh combat value of the strongest non-Scout combat unit the capital can train,
    /// used as the quality baseline so obsolete units are not counted as modern guards.
    pub(crate) fn byz_capital_reference_unit_value(&self, city: &CityView) -> i32 {
        city.detail
            .as_ref()
            .into_iter()
            .flat_map(|d| d.options.iter())
            .filter(|o| o.resource_blocker.is_none())
            .filter_map(|o| match o.item {
                ProductionItem::Unit { unit }
                    if legatum_core::rules::is_military(unit) && unit != UnitKind::Scout =>
                {
                    Some(army::fresh_value(self.faction, unit))
                }
                _ => None,
            })
            .max()
            .unwrap_or_else(|| army::fresh_value(self.faction, UnitKind::Spearman))
    }

    pub(crate) fn hard_byz_capital(&self) -> Option<&CityView> {
        (self.faction == Faction::Byzantium && self.difficulty == legatum_core::AiDifficulty::Hard)
            .then(|| {
                self.ctx
                    .own_cities
                    .iter()
                    .copied()
                    .find(|c| self.byz_capital_riders(c) > 0)
            })
            .flatten()
    }

    pub(crate) fn byz_walls_damaged(city: &CityView) -> bool {
        city.walls_max_hp > 0 && city.walls_hp * 4 < city.walls_max_hp * 3
    }

    pub(crate) fn war_enemies_near(
        &self,
        pos: Hex,
        dist: i32,
        team: Option<legatum_core::TeamId>,
    ) -> usize {
        let v = self.view();
        v.units
            .iter()
            .filter(|u| {
                u.military
                    && u.kind != UnitKind::Scout
                    && !u.owner.is_barbarian()
                    && v.at_war(v.me, u.owner)
                    && team.is_none_or(|t| v.team_of(u.owner) == t)
                    && u.pos.distance(pos) <= dist
                    && self.ctx.reachable(u.pos, pos)
            })
            .count()
    }

    /// Whether `u` is an upgradeable defender near Constantinople: Hard Byzantium, an at-War
    /// enemy within 6 hexes of Constantinople and `u` within 2 hexes of it.
    pub(crate) fn byz_capital_defender_upgrade(&self, u: &UnitView) -> bool {
        let Some(cap) = u.upgrade_cost.and_then(|_| self.hard_byz_capital()) else {
            return false;
        };
        u.pos.distance(cap.pos) <= 2 && self.war_enemies_near(cap.pos, 6, None) > 0
    }

    /// Whether `other` is actively threatening Hard Byzantium's Constantinople while other cities
    /// ride on it (2+ close enemy units within 6 hexes, or walls damaged <75% with an enemy unit
    /// within 8 hexes or Flight-era air capability).
    pub(crate) fn byz_capital_threatened_by(&self, other: legatum_core::TeamId) -> bool {
        let v = self.view();
        let Some(cap) = v
            .teams_at_war(v.team, other)
            .then(|| self.hard_byz_capital())
            .flatten()
        else {
            return false;
        };
        let walls_damaged = Self::byz_walls_damaged(cap);
        let close = self.war_enemies_near(cap.pos, if walls_damaged { 8 } else { 6 }, Some(other));
        close >= 2
            || (walls_damaged
                && (close >= 1 || {
                    let flight = legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
                    v.players
                        .iter()
                        .any(|p| p.alive && v.team_of(p.id) == other && v.era_of(p.id) >= flight)
                }))
    }

    /// Emergency Gold purchase for Constantinople (Walls/UpgradeWalls, AirDefence, or strongest
    /// combat unit) for Hard Byzantium when an at-War enemy approaches, Walls are damaged, or
    /// an at-War Flight-era rival threatens Constantinople from the air.
    pub(crate) fn buy_byz_capital_defense(&mut self) {
        let Some(capital) = self.hard_byz_capital() else {
            return;
        };
        if self.orders.iter().any(|o| {
            matches!(o, Order::BuyItem { city, .. } | Order::BuyTile { city, .. } if *city == capital.id)
        }) {
            return;
        }
        let Some(d) = capital.detail.as_ref() else {
            return;
        };
        let v = self.view();
        let walls_damaged = Self::byz_walls_damaged(capital);
        let enemies_close = self.war_enemies_near(capital.pos, 7, None);
        let war_close = walls_damaged || enemies_close > 0;
        let flight_era = legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
        let war_air_threat = v.players.iter().any(|p| {
            p.alive && !p.id.is_barbarian() && v.at_war(v.me, p.id) && v.era_of(p.id) >= flight_era
        });
        let local_units = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                legatum_core::rules::is_military(u.kind)
                    && u.kind != UnitKind::Scout
                    && u.pos.distance(capital.pos) <= 2
            })
            .count();
        let want_local = (enemies_close + 1).clamp(3, 5);
        let need_ground = war_close && (local_units < want_local || walls_damaged);
        if !need_ground && !war_air_threat {
            return;
        }
        let keep = (self.marginal_military_upkeep() - v.economy.gold_per_turn.total).max(0);
        let budget = (self.gold_left - keep).max(0);
        if budget <= 0 {
            return;
        }
        let affordable = |o: &legatum_core::view::ProductionOption| {
            o.buy_blocker
                .is_none()
                .then(|| o.buy_cost.filter(|&c| c <= budget))
                .flatten()
        };
        let best_air_def = war_air_threat
            .then(|| {
                d.options.iter().find_map(|o| {
                    (o.item
                        == ProductionItem::Building {
                            building: BuildingKind::AirDefence,
                        })
                    .then(|| affordable(o).map(|cost| (o.item, cost)))
                    .flatten()
                })
            })
            .flatten();
        let pick = if !need_ground {
            best_air_def
        } else {
            let walls_urgent = !capital.walls
                || (capital.walls_max_hp > 0 && capital.walls_hp * 2 < capital.walls_max_hp);
            let best_unit = d
                .options
                .iter()
                .filter_map(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        return None;
                    };
                    if !legatum_core::rules::is_military(unit) || unit == UnitKind::Scout {
                        return None;
                    }
                    let cost = affordable(o)?;
                    Some((
                        army::fresh_value(self.faction, unit),
                        std::cmp::Reverse(cost),
                        o.item,
                        cost,
                    ))
                })
                .max_by_key(|(power, rev_cost, _, _)| (*power, *rev_cost))
                .map(|(_, _, item, cost)| (item, cost));
            let best_walls = walls_urgent
                .then(|| {
                    d.options
                        .iter()
                        .filter(|o| {
                            matches!(
                                o.item,
                                ProductionItem::Building { building }
                                    if data::building_family(building) == BuildingKind::Walls
                                        || building == BuildingKind::UpgradeWalls
                            )
                        })
                        .filter_map(|o| Some((affordable(o)?, o.item)))
                        .min_by_key(|(cost, _)| *cost)
                        .map(|(cost, item)| (item, cost))
                })
                .flatten();
            if local_units == 0 {
                best_unit.or(best_walls).or(best_air_def)
            } else if walls_urgent && best_walls.is_some() {
                best_walls
            } else {
                best_air_def.or(best_unit)
            }
        };
        if let Some((item, cost)) = pick {
            self.orders.push(Order::BuyItem {
                city: capital.id,
                item,
            });
            self.gold_left -= cost;
        }
    }

    /// Our capital carries other cities and a rival unit can reach it.
    pub(crate) fn byz_capital_pressed(&self, city: &CityView) -> bool {
        self.byz_capital_riders(city) > 0 && self.rival_unit_in_reach(city.pos)
    }

    /// The capital's wanted guards (in it or next to it): one, plus one per three other cities
    /// at gene 100.
    pub(crate) fn byz_capital_wanted_guards(&self, city: &CityView) -> i32 {
        1 + self.byz_capital_riders(city) * self.decisions.byz_capital_guard / 300
    }

    /// Production value of one more guard trained in the pressed capital while it has fewer than
    /// it wants; 0 otherwise.
    pub(crate) fn byz_capital_garrison_value(&self, city: &CityView) -> i32 {
        if !self.byz_capital_pressed(city) {
            return 0;
        }
        let guards = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                legatum_core::rules::is_military(u.kind)
                    && u.kind != UnitKind::Scout
                    && u.pos.distance(city.pos) <= 1
            })
            .count() as i32;
        if guards >= self.byz_capital_wanted_guards(city) {
            return 0;
        }
        self.byz_capital_stake_value(city)
    }

    /// Production value of Walls (or their upgrade) in the pressed capital; 0 otherwise.
    pub(crate) fn byz_capital_walls_value(&self, city: &CityView) -> i32 {
        if !self.byz_capital_pressed(city) {
            return 0;
        }
        self.byz_capital_stake_value(city)
    }

    fn byz_capital_stake_value(&self, city: &CityView) -> i32 {
        let riders = self.byz_capital_riders(city);
        (1200 + 400 * riders * self.decisions.byz_capital_guard / 100).min(8000)
    }

    // ---------- Border defence ----------

    /// Our armed units in the city at `pos` or next to it.
    fn own_guards(&self, pos: Hex) -> i32 {
        let v = self.view();
        v.units
            .iter()
            .filter(|u| {
                legatum_core::rules::is_military(u.kind)
                    && v.same_team(u.owner, v.me)
                    && u.pos.distance(pos) <= 1
            })
            .count() as i32
    }

    /// Gene `byz_border_guard`: Production value of a defender in an own city whose land touches
    /// a Byzantium's, while no armed unit of ours stands in or next to it; 0 otherwise.
    pub(crate) fn byz_border_guard_value(&self, city: &CityView) -> i32 {
        let v = self.view();
        if self.decisions.byz_border_guard == 0 || self.faction == Faction::Byzantium {
            return 0;
        }
        let touched = v.city_buys.iter().any(|b| {
            b.city == city.id && b.buyer != v.me && !v.at_war(v.me, b.buyer) && city.owner == v.me
        });
        if !touched || self.own_guards(city.pos) > 0 {
            return 0;
        }
        2200 * self.decisions.byz_border_guard / 100
    }

    // ---------- Rivals' targets ----------

    /// The other Byzantine cities that fall with `city`: it is a Byzantium's current capital,
    /// the collapse rule is on and the gene is on. Known cities count as
    /// themselves; the owner's public city count fills in the rest.
    pub(crate) fn byz_collapse_cities(&self, city: &CityView) -> Vec<Option<&CityView>> {
        let v = self.view();
        if self.decisions.byz_capital_target == 0
            || !self.rule_on(FactionRule::ByzantiumCollapse)
            || city.owner.is_barbarian()
            || v.same_team(v.me, city.owner)
            || !v
                .byzantine_capitals
                .iter()
                .any(|b| b.player == city.owner && b.capital == Some(city.id))
        {
            return Vec::new();
        }
        let known: Vec<_> = v
            .cities
            .iter()
            .filter(|c| c.owner == city.owner && c.id != city.id)
            .map(Some)
            .collect();
        let total = v
            .players
            .iter()
            .find(|p| p.id == city.owner)
            .map_or(0, |p| p.cities as usize)
            .saturating_sub(1);
        let unknown = total.saturating_sub(known.len());
        known
            .into_iter()
            .chain(std::iter::repeat_n(None, unknown))
            .collect()
    }

    /// Gene `byz_capital_target`: the keep value of every other city that falls with this
    /// Byzantine capital (an unknown one at a new city's), weighted by the gene.
    pub(crate) fn byz_collapse_value(&self, city: &CityView) -> i32 {
        let total: i32 = self
            .byz_collapse_cities(city)
            .into_iter()
            .map(|c| {
                c.map_or_else(
                    || crate::production::new_city_keep_value(1),
                    crate::production::city_keep_value,
                )
            })
            .sum();
        total * self.decisions.byz_capital_target / 100
    }
}

#[cfg(test)]
#[path = "byzantium_tests.rs"]
mod tests;
