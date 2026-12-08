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
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, Order, ProductionItem, UnitKind, army, data,
};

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

/// Own-view threat snapshot for Byzantium's capital under gene `byz_capital_existential`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ByzCapitalThreat {
    /// Whether a visible or remembered rival force approaches Constantinople.
    pub threatened: bool,
    /// Earliest estimated turns until an approaching rival unit can strike (0 if adjacent).
    pub earliest_arrival: i32,
    /// Effective approaching enemy combat strength (Siege, era gap, and proximity weighted).
    pub threat_strength: i32,
    /// Effective local defending combat strength within 2 hexes of Constantinople.
    pub local_defense: i32,
    /// Required effective defending strength (wall-health and empire-rider adjusted).
    pub required_defense: i32,
    /// Positive when `local_defense < required_defense`.
    pub defense_shortfall: i32,
    /// Whole-empire existential valuation in production-score units.
    pub stake_value: i32,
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
        if self.war_at_home() || self.byz_capital_under_existential_threat().is_some() {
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

    /// Own-view threat assessment for Byzantium's capital under gene `byz_capital_existential`.
    /// Reads only `PlayerView` (visible units, public era/strength, walls HP) and legitimately
    /// remembered threats (`ctx.remembered_threats`). Never reads hidden enemy state.
    pub(crate) fn byz_capital_threat(&self, city: &CityView) -> ByzCapitalThreat {
        let riders = self.byz_capital_riders(city);
        if self.decisions.byz_capital_existential == 0 || riders <= 0 {
            return ByzCapitalThreat::default();
        }
        let v = self.view();
        let own_era = v
            .players
            .iter()
            .find(|p| p.id == v.me)
            .map_or(1, |p| p.era.max(1));
        let mut threat_strength = 0i32;
        let mut earliest_arrival = i32::MAX;

        for u in &v.units {
            if !u.military
                || u.kind == UnitKind::Scout
                || u.owner.is_barbarian()
                || v.same_team(v.me, u.owner)
            {
                continue;
            }
            let at_war = v.at_war(v.me, u.owner);
            if !at_war && !crate::opportunity::legal_declaration(v, v.team_of(u.owner)) {
                continue;
            }
            if !self.ctx.reachable(u.pos, city.pos) {
                continue;
            }
            let enemy_era = v
                .players
                .iter()
                .find(|p| p.id == u.owner)
                .map_or(1, |p| p.era.max(1));
            let era_gap = enemy_era.saturating_sub(own_era).min(3) as i32;
            let dist = u.pos.distance(city.pos);
            let moves = u.max_moves.max(1);
            let arrival = if dist <= 1 {
                0
            } else {
                (dist - 1 + moves - 1) / moves
            };
            let in_approach = if at_war {
                dist <= 10 || arrival <= 4
            } else if u.siege || era_gap > 0 {
                dist <= 8 || arrival <= 3
            } else {
                dist <= crate::capitals::CAPITAL_REACH
            };
            if !in_approach {
                continue;
            }
            let base =
                army::combat_value(u.strength, u.ranged, u.hp, u.level, u.unsupplied.is_some());
            let siege_mult = if u.siege { 150 } else { 100 };
            let era_mult = 100 + 25 * era_gap;
            let prox_mult = if arrival <= 2 {
                100
            } else if arrival == 3 {
                85
            } else {
                70
            };
            let weighted = (i64::from(base)
                * i64::from(siege_mult)
                * i64::from(era_mult)
                * i64::from(prox_mult)
                / 1_000_000)
                .max(1) as i32;
            threat_strength = threat_strength.saturating_add(weighted);
            earliest_arrival = earliest_arrival.min(arrival);
        }

        for o in &self.ctx.remembered_threats {
            if o.owner.is_barbarian()
                || v.same_team(v.me, o.owner)
                || o.kind == UnitKind::Scout
                || v.units.iter().any(|u| u.id == o.unit)
            {
                continue;
            }
            let at_war = v.at_war(v.me, o.owner);
            if !at_war && !crate::opportunity::legal_declaration(v, v.team_of(o.owner)) {
                continue;
            }
            let dist = o.pos.distance(city.pos);
            let limit = if at_war { 9 } else { 7 };
            if dist > limit {
                continue;
            }
            let enemy_era = v
                .players
                .iter()
                .find(|p| p.id == o.owner)
                .map_or(1, |p| p.era.max(1));
            let era_gap = enemy_era.saturating_sub(own_era).min(3) as i32;
            let moves = data::unit_stats(o.kind).moves.max(1);
            let arrival = if dist <= 1 {
                0
            } else {
                (dist - 1 + moves - 1) / moves
            };
            let base = army::fresh_value(v.faction_of(o.owner), o.kind);
            let age = v.turn.saturating_sub(o.seen_turn);
            let age_mult = if age <= 2 { 80 } else { 60 };
            let era_mult = 100 + 25 * era_gap;
            let weighted = (i64::from(base) * i64::from(age_mult) * i64::from(era_mult) / 10_000)
                .max(1) as i32;
            threat_strength = threat_strength.saturating_add(weighted);
            earliest_arrival = earliest_arrival.min(arrival);
        }

        if threat_strength == 0 {
            return ByzCapitalThreat::default();
        }

        let local_defense: i32 = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                legatum_core::rules::is_military(u.kind)
                    && u.kind != UnitKind::Scout
                    && u.pos.distance(city.pos) <= 2
            })
            .map(|u| {
                let cv =
                    army::combat_value(u.strength, u.ranged, u.hp, u.level, u.unsupplied.is_some());
                if u.pos.distance(city.pos) <= 1 {
                    cv
                } else {
                    cv * 75 / 100
                }
            })
            .sum();

        let wall_mult = if !city.walls {
            125
        } else if city.walls_max_hp > 0 && city.walls_hp * 2 < city.walls_max_hp {
            115
        } else {
            100
        };
        let margin_mult = (120 + 10 * riders).min(160);
        let threat_req =
            (i64::from(threat_strength) * i64::from(wall_mult) * i64::from(margin_mult) / 10_000)
                as i32;
        let ref_unit = self.byz_capital_reference_unit_value(city);
        let floor_req = self.byz_capital_wanted_guards(city) * ref_unit;
        let required_defense = threat_req.max(floor_req);
        let defense_shortfall = (required_defense - local_defense).max(0);
        let stake_value = self.byz_capital_existential_stake(city);

        ByzCapitalThreat {
            threatened: true,
            earliest_arrival: if earliest_arrival == i32::MAX {
                0
            } else {
                earliest_arrival
            },
            threat_strength,
            local_defense,
            required_defense,
            defense_shortfall,
            stake_value,
        }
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

    /// Whole-empire existential valuation of Constantinople: scales with the keep value of
    /// every dependent city at stake plus the capital's unique goal.
    pub(crate) fn byz_capital_existential_stake(&self, city: &CityView) -> i32 {
        if self.byz_capital_riders(city) <= 0 {
            return 0;
        }
        let dependent_keep: i32 = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| c.id != city.id)
            .map(|c| crate::production::city_keep_value(c))
            .sum();
        let goal_stake = if self.goal_pending() { 600 } else { 0 };
        (1600 + dependent_keep * 5 * self.decisions.byz_capital_guard / 100 + goal_stake)
            .min(12_000)
    }

    /// Returns Constantinople's id and threat snapshot when `byz_capital_existential` is enabled
    /// and the capital is both threatened and under-defended.
    pub(crate) fn byz_capital_under_existential_threat(
        &self,
    ) -> Option<(CityId, ByzCapitalThreat)> {
        if self.decisions.byz_capital_existential == 0 || self.faction != Faction::Byzantium {
            return None;
        }
        let capital = self.ctx.own_cities.iter().copied().find(|c| c.is_capital)?;
        let threat = self.byz_capital_threat(capital);
        (threat.threatened && threat.defense_shortfall > 0).then_some((capital.id, threat))
    }

    /// Whether `u` is an upgradeable defender near Constantinople while Constantinople is
    /// existentially threatened and under-defended, OR (Hard Byzantium) when an at-War enemy is
    /// within 6 hexes of Constantinople and `u` stands within 2 hexes.
    pub(crate) fn byz_capital_defender_upgrade(&self, u: &UnitView) -> bool {
        if u.upgrade_cost.is_none() {
            return false;
        }
        if let Some((cap_id, _)) = self.byz_capital_under_existential_threat() {
            return self
                .ctx
                .own_cities
                .iter()
                .find(|c| c.id == cap_id)
                .is_some_and(|cap| u.pos.distance(cap.pos) <= 3);
        }
        if self.faction == Faction::Byzantium && self.difficulty == legatum_core::AiDifficulty::Hard
        {
            let Some(cap) = self
                .ctx
                .own_cities
                .iter()
                .copied()
                .find(|c| self.byz_capital_riders(c) > 0)
            else {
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

    /// Production value of training a reinforcing combat unit in a nearby non-capital Byzantine
    /// city while Constantinople is existentially threatened and under-defended.
    pub(crate) fn byz_capital_reinforce_value(&self, city: &CityView) -> i32 {
        if self.decisions.byz_capital_existential == 0 || city.is_capital {
            return 0;
        }
        let Some((cap_id, threat)) = self.byz_capital_under_existential_threat() else {
            return 0;
        };
        let Some(capital) = self.ctx.own_cities.iter().find(|c| c.id == cap_id) else {
            return 0;
        };
        if city.pos.distance(capital.pos) <= 8 && self.ctx.reachable(city.pos, capital.pos) {
            (threat.stake_value * 3 / 4).max(2400)
        } else {
            0
        }
    }

    /// Emergency Gold purchase for Constantinople (Walls/UpgradeWalls, AirDefence, or strongest
    /// combat unit) when `byz_capital_existential` is enabled and Constantinople remains
    /// under-defended after local defender upgrades, OR for Hard Byzantium when an at-War enemy
    /// is within 7 hexes of Constantinople and fewer than 3 friendly combat units stand within 2
    /// hexes.
    pub(crate) fn buy_byz_capital_defense(&mut self) {
        let (cap_id, local_defense_zero) =
            if let Some((id, threat)) = self.byz_capital_under_existential_threat() {
                (id, threat.local_defense == 0)
            } else if self.faction == Faction::Byzantium
                && self.difficulty == legatum_core::AiDifficulty::Hard
            {
                let Some(capital) = self
                    .ctx
                    .own_cities
                    .iter()
                    .copied()
                    .find(|c| self.byz_capital_riders(c) > 0)
                else {
                    return;
                };
                let v = self.view();
                let walls_damaged =
                    capital.walls_max_hp > 0 && capital.walls_hp * 4 < capital.walls_max_hp * 3;
                let war_close = walls_damaged
                    || v.units.iter().any(|u| {
                        u.military
                            && u.kind != UnitKind::Scout
                            && !u.owner.is_barbarian()
                            && v.at_war(v.me, u.owner)
                            && u.pos.distance(capital.pos) <= 7
                            && self.ctx.reachable(u.pos, capital.pos)
                    });
                if !war_close {
                    return;
                }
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
                if local_units >= 3 && !walls_damaged {
                    return;
                }
                (capital.id, local_units == 0)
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
        // Keep only immediate upkeep solvency; existential defense bypasses routine reserves.
        let keep =
            (self.marginal_military_upkeep() - self.view().economy.gold_per_turn.total).max(0);
        let budget = (self.gold_left - keep).max(0);
        if budget <= 0 {
            return;
        }
        let walls_urgent = !capital.walls
            || (capital.walls_max_hp > 0 && capital.walls_hp * 2 < capital.walls_max_hp);
        let best_unit = d
            .options
            .iter()
            .filter(|o| o.buy_blocker.is_none() && o.buy_cost.is_some_and(|c| c <= budget))
            .filter_map(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                if !legatum_core::rules::is_military(unit) || unit == UnitKind::Scout {
                    return None;
                }
                let cost = o.buy_cost?;
                let power = army::fresh_value(self.faction, unit);
                Some((power, std::cmp::Reverse(cost), o.item, cost))
            })
            .max_by_key(|(power, rev_cost, _, _)| (*power, *rev_cost));
        let best_walls = walls_urgent
            .then(|| {
                d.options
                    .iter()
                    .filter(|o| o.buy_blocker.is_none() && o.buy_cost.is_some_and(|c| c <= budget))
                    .filter(|o| {
                        matches!(
                            o.item,
                            ProductionItem::Building { building }
                                if data::building_family(building) == BuildingKind::Walls
                                    || building == BuildingKind::UpgradeWalls
                        )
                    })
                    .filter_map(|o| Some((o.buy_cost?, o.item)))
                    .min_by_key(|(cost, _)| *cost)
            })
            .flatten();
        let flight_era = legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
        let v_air = self.view();
        let war_air_threat = self.faction == Faction::Byzantium
            && self.difficulty == legatum_core::AiDifficulty::Hard
            && v_air.players.iter().any(|p| {
                p.alive
                    && !p.id.is_barbarian()
                    && v_air.at_war(v_air.me, p.id)
                    && v_air.era_of(p.id) >= flight_era
            });
        let best_air_def = war_air_threat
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
                .or_else(|| best_walls.map(|(cost, item)| (item, cost)))
        } else if walls_urgent && best_walls.is_some() {
            best_walls.map(|(cost, item)| (item, cost))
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

    /// Our capital carries other cities and a rival unit can reach it.
    pub(crate) fn byz_capital_pressed(&self, city: &CityView) -> bool {
        if self.decisions.byz_capital_existential > 0 {
            return self.byz_capital_threat(city).threatened;
        }
        self.byz_capital_riders(city) > 0 && self.rival_unit_in_reach(city.pos)
    }

    /// The capital's wanted guards (in it or next to it): one, plus one per three other cities
    /// at gene 100.
    pub(crate) fn byz_capital_wanted_guards(&self, city: &CityView) -> i32 {
        1 + self.byz_capital_riders(city) * self.decisions.byz_capital_guard / 300
    }

    /// Production value of one more guard trained in the pressed capital while it has fewer than
    /// it wants (or, under `byz_capital_existential`, while effective local defense falls short
    /// of the approaching threat); 0 otherwise.
    pub(crate) fn byz_capital_garrison_value(&self, city: &CityView) -> i32 {
        if self.decisions.byz_capital_existential > 0 {
            let threat = self.byz_capital_threat(city);
            if !threat.threatened || threat.defense_shortfall <= 0 {
                return 0;
            }
            return threat.stake_value;
        }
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
        if self.decisions.byz_capital_existential > 0 {
            let threat = self.byz_capital_threat(city);
            if !threat.threatened {
                return 0;
            }
            let urgent = threat.defense_shortfall > 0
                || !city.walls
                || (city.walls_max_hp > 0 && city.walls_hp * 2 < city.walls_max_hp);
            return if urgent {
                threat.stake_value
            } else {
                threat.stake_value * 3 / 4
            };
        }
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
