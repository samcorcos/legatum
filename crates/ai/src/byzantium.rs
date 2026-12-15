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

    /// Hard Byzantium (#1087): proactively fortify Constantinople (early Walls, UpgradeWalls/
    /// StarFort, and AirDefence once any living non-ally rival reaches the Flight era).
    pub(crate) fn byz_capital_fortress_bonus(&self, c: &CityView, b: BuildingKind) -> i32 {
        let v = self.view();
        if self.difficulty != legatum_core::AiDifficulty::Hard
            || self.faction != Faction::Byzantium
            || !c.is_capital
            || c.walls_breached
        {
            return 0;
        }
        let flight = legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
        match b {
            BuildingKind::AirDefence
                if v.players.iter().any(|p| {
                    p.alive
                        && p.id != v.me
                        && !p.id.is_barbarian()
                        && p.team != v.team
                        && v.era_of(p.id) >= flight
                }) =>
            {
                1800
            }
            BuildingKind::Walls if !c.walls && v.turn >= 15 => 600,
            BuildingKind::UpgradeWalls | BuildingKind::StarFort => 500,
            _ => 0,
        }
    }

    pub(crate) fn byz_holding_victory(&self) -> bool {
        let v = self.view();
        self.faction == Faction::Byzantium
            && self.difficulty == legatum_core::AiDifficulty::Hard
            && v.standings
                .iter()
                .any(|s| s.team == v.team && s.victory_hold.is_some())
    }

    /// Hard Byzantium: Constantinople carries other cities (`ByzantiumCollapse`) and is actively
    /// threatened by an at-War rival within 7 hexes or has Walls below 75% HP.
    pub(crate) fn byz_capital_under_war_siege(&self) -> bool {
        if self.faction != Faction::Byzantium || self.difficulty != legatum_core::AiDifficulty::Hard
        {
            return false;
        }
        let Some(capital) = self.ctx.own_cities.iter().copied().find(|c| c.is_capital) else {
            return false;
        };
        if self.byz_capital_riders(capital) <= 0 {
            return false;
        }
        if capital.walls_max_hp > 0 && capital.walls_hp * 4 < capital.walls_max_hp * 3 {
            return true;
        }
        let v = self.view();
        v.units.iter().any(|u| {
            u.military
                && u.kind != UnitKind::Scout
                && !u.owner.is_barbarian()
                && v.at_war(v.me, u.owner)
                && u.pos.distance(capital.pos) <= 7
                && self.ctx.reachable(u.pos, capital.pos)
        })
    }

    /// Byzantium: buy the best city, or bank toward it (see the module doc).
    pub(crate) fn plan_city_purchase(&mut self) {
        if !self.byzantium_buys() {
            return;
        }
        let v = self.view();
        if self.war_at_home() || self.byz_holding_victory() || self.byz_capital_under_war_siege() {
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

    /// Whether `u` is an upgradeable defender near Constantinople: Hard Byzantium, an at-War
    /// enemy within 6 hexes of Constantinople and `u` within 2 hexes of it.
    pub(crate) fn byz_capital_defender_upgrade(&self, u: &UnitView) -> bool {
        if u.upgrade_cost.is_none() {
            return false;
        }
        if self.faction == Faction::Byzantium && self.difficulty == legatum_core::AiDifficulty::Hard
        {
            let Some(cap) = self.ctx.own_cities.iter().copied().find(|c| c.is_capital) else {
                return false;
            };
            if u.pos.distance(cap.pos) > 2 {
                return false;
            }
            let v = self.view();
            return v.units.iter().any(|e| {
                e.military
                    && e.kind != UnitKind::Scout
                    && !e.owner.is_barbarian()
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(cap.pos) <= 6
                    && self.ctx.reachable(e.pos, cap.pos)
            });
        }
        false
    }

    /// Emergency Gold purchase for Constantinople (Walls/UpgradeWalls, AirDefence, or era-current
    /// defender) when an at-War enemy is within 7 hexes or Walls HP < 75% (middle of three tiers:
    /// <80% vetoes new wars in `win_plan`, <75% repairs here, <=60% seeks peace in `diplomacy`).
    pub(crate) fn buy_byz_capital_defense(&mut self) {
        let (cap_id, local_defense_zero, need_unit, need_air_def) = if self.faction
            == Faction::Byzantium
            && self.difficulty == legatum_core::AiDifficulty::Hard
        {
            let Some(capital) = self.ctx.own_cities.iter().copied().find(|c| c.is_capital) else {
                return;
            };
            let v = self.view();
            let holding = self.byz_holding_victory();
            let flight_era = legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
            let war_air_in_range = v.cities.iter().any(|ec| {
                let era = v.era_of(ec.owner);
                !ec.owner.is_barbarian()
                    && (v.at_war(v.me, ec.owner) || (holding && v.team_of(ec.owner) != v.team))
                    && era >= flight_era
                    && ec.pos.distance(capital.pos)
                        <= if era >= legatum_core::eras::LAST_ERA {
                            data::unit_stats(UnitKind::StealthBomber).range
                        } else if era
                            >= legatum_core::eras::era_of_tech(legatum_core::TechId::JetEngines)
                        {
                            data::JET_BOMBER_RANGE
                        } else if era
                            >= legatum_core::eras::era_of_tech(legatum_core::TechId::AirPower)
                        {
                            data::BOMBER_RANGE
                        } else {
                            data::BIPLANE_STRIKE_RANGE
                        }
            });
            // Tiered Walls HP: <80% vetoes new wars (win_plan), <75% repairs (here), <=60% seeks peace (diplomacy).
            let walls_damaged =
                capital.walls_max_hp > 0 && capital.walls_hp * 4 < capital.walls_max_hp * 3;
            let land_threat = v.units.iter().any(|u| {
                u.military
                    && u.kind != UnitKind::Scout
                    && ((!u.owner.is_barbarian()
                        && v.at_war(v.me, u.owner)
                        && u.pos.distance(capital.pos) <= 7)
                        || (u.owner.is_barbarian() && u.pos.distance(capital.pos) <= 4))
                    && self.ctx.reachable(u.pos, capital.pos)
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
            let need_unit = walls_damaged || ((land_threat || holding) && local_units < 5);
            if !need_unit && !war_air_in_range {
                return;
            }
            (
                capital.id,
                local_units == 0 && need_unit,
                need_unit,
                war_air_in_range,
            )
        } else {
            return;
        };
        let Some(capital) = self.ctx.own_cities.iter().copied().find(|c| c.id == cap_id) else {
            return;
        };
        if self.orders.iter().any(|o| {
            matches!(
                o,
                Order::BuyItem { city, .. } | Order::BuyTile { city, .. } if *city == capital.id
            )
        }) {
            return;
        }
        let Some(d) = capital.detail.as_ref() else {
            return;
        };
        // Keep only immediate upkeep solvency; capital defense bypasses routine reserves.
        let keep =
            (self.marginal_military_upkeep() - self.view().economy.gold_per_turn.total).max(0);
        let budget = (self.gold_left - keep).max(0);
        if budget <= 0 {
            return;
        }
        let walls_urgent = !capital.walls
            || (capital.walls_max_hp > 0 && capital.walls_hp * 4 < capital.walls_max_hp * 3);
        let my_era = self.view().era_of(self.ctx.me);
        let best_unit = need_unit
            .then(|| {
                d.options
                    .iter()
                    .filter(|o| o.buy_blocker.is_none() && o.buy_cost.is_some_and(|c| c <= budget))
                    .filter_map(|o| {
                        let ProductionItem::Unit { unit } = o.item else {
                            return None;
                        };
                        if !legatum_core::rules::is_military(unit)
                            || unit == UnitKind::Scout
                            || data::unit_era_tier(unit) + 1 < my_era
                        {
                            return None;
                        }
                        let cost = o.buy_cost?;
                        Some((
                            army::fresh_value(self.faction, unit),
                            std::cmp::Reverse(cost),
                            o.item,
                            cost,
                        ))
                    })
                    .max_by_key(|(power, rev_cost, _, _)| (*power, *rev_cost))
            })
            .flatten();
        let best_walls = walls_urgent.then(|| {
            d.options
                .iter()
                .filter(|o| o.buy_blocker.is_none() && o.buy_cost.is_some_and(|c| c <= budget))
                .filter(|o| matches!(o.item, ProductionItem::Building { building } if data::building_family(building) == BuildingKind::Walls || building == BuildingKind::UpgradeWalls))
                .filter_map(|o| Some((o.buy_cost?, o.item)))
                .min_by_key(|(cost, _)| *cost)
        }).flatten();
        let best_air_def = need_air_def
            .then(|| {
                d.options
                    .iter()
                    .find(|o| {
                        o.item
                            == ProductionItem::Building {
                                building: BuildingKind::AirDefence,
                            }
                            && o.buy_blocker.is_none()
                            && o.buy_cost.is_some_and(|c| c <= budget)
                    })
                    .and_then(|o| Some((o.buy_cost?, o.item)))
            })
            .flatten();

        let pick = if local_defense_zero {
            best_unit
                .map(|(_, _, item, cost)| (item, cost))
                .or_else(|| best_walls.map(|(c, i)| (i, c)))
        } else if walls_urgent && best_walls.is_some() {
            best_walls.map(|(c, i)| (i, c))
        } else if let Some((cost, item)) = best_air_def {
            Some((item, cost))
        } else {
            best_unit.map(|(_, _, item, cost)| (item, cost))
        };
        if let Some((item, cost)) = pick {
            self.orders.push(Order::BuyItem {
                city: capital.id,
                item,
            });
            self.gold_left -= cost;
        }
    }

    /// Our capital carries other cities and a rival unit can reach it (or Hard Byzantium is
    /// holding for victory, when every rival converges on Constantinople).
    pub(crate) fn byz_capital_pressed(&self, city: &CityView) -> bool {
        self.byz_capital_riders(city) > 0
            && (self.rival_unit_in_reach(city.pos) || self.byz_holding_victory())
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
        let mut out: Vec<_> = v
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
        out.resize(out.len().max(total), None);
        out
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
