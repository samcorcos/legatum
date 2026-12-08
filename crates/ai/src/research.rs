//! Research under tech-tree prerequisites and the rolling two-era foundation.
//!
//! An empire may research any unknown technology whose direct prerequisites and E - 2 era
//! foundation are known, and enters the next era the turn it finishes the last technology of its
//! current era. Each turn the AI ranks every currently researchable technology (best first),
//! fills `Order::SetResearchQueue`, and re-evaluates as threats and rivals change so no turn is
//! wasted between technologies.
//!
//! The order, from most to least decisive:
//! 1. **Threat tier.** When the empire is threatened, has an aggressive rival within reach of
//!    a city (at war, or massing units) or a neighbour an era ahead of it, the era's unit and defence technologies (Walls' Masonry,
//!    Mathematics' Siege, Feudalism's Pikeman, Machinery, Gunpowder, Military
//!    Engineering and the later unit lineage) come first, whatever the strategy.
//! 2. **Value per Science.** A technology's value (knobs, faction priorities, the strategy
//!    bundle's weight, the goal and Great Work it unlocks, a war or peace plan's lean) divided
//!    by its price *now*. The price already carries the diffusion discount (-10% per empire
//!    that knows it), so cheaper technologies finish sooner.
//! 3. **Hysteresis.** The current technology stays first unless another beats its score by
//!    a quarter, so the queue does not churn.

use crate::scripted::Planner;
use legatum_core::data;
use legatum_core::{
    AiDifficulty, BuildingKind, Order, PlayerId, ProductionItem, ScienceConversion, TechId,
    UnitClass, UnitKind,
};

/// Value every technology has for opening the next era, so no technology is worth nothing.
pub(crate) const ERA_STEP_VALUE: i32 = 25;
/// Added to Irrigation, Bronze Working and Writing while the empire is young (fewer than six
/// technologies, no strategy): food, production and a Library come first.
const FOUNDATION_VALUE: i32 = 175;
/// Gene `swiss_playbook`: Masonry as a foundation of a Swiss empire whose cities' garrison is the
/// Alpine Redoubt, inside the military research weight (the designer queued it first in 8.9.24;
/// first outright, outside the weight, cost the AI Swiss 2.5 points of win share, 2026-11-05).
const SWISS_MASONRY_VALUE: i32 = 100;
/// The technologies that give units or defence, the ones a threatened empire wants first.
pub(crate) fn is_military_tech(tech: TechId) -> bool {
    use TechId::*;
    matches!(
        tech,
        Masonry
            | Mathematics
            | Feudalism
            | Machinery
            | Chivalry
            | Gunpowder
            | Metallurgy
            | MilitaryEngineering
            | Rifling
            | MilitaryScience
            | Cannonry
            | ReplaceableParts
            | Combustion
            | Steel
            | Flight
            | Robotics
            | StealthTechnology
    )
}

/// Whether the technology reveals a strategic resource (Iron Working, Gunpowder, Industrialization,
/// Combustion, Autonomous Systems).
fn reveals_resource(tech: TechId) -> bool {
    legatum_core::resources::Resource::STRATEGIC
        .into_iter()
        .any(|r| legatum_core::resources::stats(r).revealed_by == Some(tech))
}

/// The technologies that grow the economy or science, wanted first while at peace.
fn is_growth_tech(tech: TechId) -> bool {
    use TechId::*;
    matches!(
        tech,
        Irrigation
            | Currency
            | Writing
            | Philosophy
            | Education
            | CropRotation
            | Banking
            | PrintingPress
            | Industrialization
            | Electricity
            | FusionPower
            | RecursiveAi
    )
}

/// What this turn's research choice reads from the view, computed once for the whole era.
struct Signals {
    threatened: bool,
    /// Threatened, at war, bordered by an aggressive rival or behind a neighbour's era.
    urgent: bool,
    arms_race: bool,
    war_plan: bool,
    peace_plan: bool,
    stalled_growth: i32,
    slow_production: i32,
    broke: bool,
    slow_science: bool,
}

impl Planner<'_> {
    pub fn plan_research(&mut self) {
        if self.threat_research() {
            return;
        }
        let r = &self.view().research;
        if r.available.is_empty() {
            if r.known.len() == r.catalog.len() {
                self.plan_science_conversion();
            }
            return;
        }
        // An opening's own research pick stands, and an opening keeps its technology until
        // it is done (the opening policies pick one at a time).
        if self.opening.is_some()
            && (r.current.is_some()
                || self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::SetResearch { .. })))
        {
            return;
        }
        if r.current.is_none() && self.prepare_border_defense() {
            return;
        }
        let order = self.research_order();
        if order.is_empty() || order == self.view().research.queue {
            return;
        }
        self.orders.push(Order::SetResearchQueue { techs: order });
    }

    fn plan_science_conversion(&mut self) {
        let v = self.view();
        let science = v.economy.science_per_turn.total;
        let local: i32 = v
            .economy
            .science_per_turn
            .parts
            .iter()
            .filter(|(name, _)| v.cities.iter().any(|c| c.owner == v.me && c.name == *name))
            .map(|(_, amount)| amount / 2)
            .sum();
        let production = local * (100 + self.knobs.military.max(0) / 2) / 100;
        let food = local
            * (if self.research_signals().stalled_growth > 0 {
                130
            } else {
                70
            })
            / 100;
        let gold = (science / 2)
            * (if v.economy.gold_per_turn.total <= 0 {
                150
            } else {
                85
            })
            / 100;
        let choice = if production >= food && production >= gold {
            ScienceConversion::Production
        } else if food >= gold {
            ScienceConversion::Food
        } else {
            ScienceConversion::Gold
        };
        if choice != v.research.science_conversion {
            self.orders.push(Order::SetScienceConversion { to: choice });
        }
    }

    /// The full ordered plan for the current era: every researchable technology that can
    /// finish before an explicit turn limit, best first. Never holds an invalid pick: the
    /// candidates are exactly `research.available` (unknown, current era), without repeats.
    pub(crate) fn research_order(&self) -> Vec<TechId> {
        let r = &self.view().research;
        let signals = self.research_signals();
        struct Row {
            tech: TechId,
            military_first: bool,
            cost: i32,
            score: i32,
        }
        let mut rows: Vec<Row> = r
            .available
            .iter()
            .filter(|o| o.turns.is_none_or(|turns| turns <= self.turns_remaining()))
            .map(|o| {
                let military = is_military_tech(o.tech)
                    || matches!(o.tech, TechId::IronWorking | TechId::Horsemanship)
                        && self.mongol_iron_push();
                let mut value = self.tech_value_with(o.tech, &signals);
                if signals.war_plan && military {
                    value += self.decisions.war_lean;
                }
                if signals.peace_plan && is_growth_tech(o.tech) {
                    value += self.decisions.peace_lean;
                }
                let cost = o.cost.total.max(1);
                let score = value.max(1) * 2000 / cost + self.stable_jitter(o.tech);
                Row {
                    tech: o.tech,
                    military_first: signals.urgent
                        && (military
                            || self.decisions.reveal_tech_first == 1 && reveals_resource(o.tech)),
                    cost: o.cost.total,
                    score,
                }
            })
            .collect();
        // Military first (when urgent), then by score;
        // equal scores keep the cheaper, then the earlier technology.
        rows.sort_by_key(|row| {
            (
                std::cmp::Reverse(row.military_first),
                std::cmp::Reverse(row.score),
                row.cost,
                row.tech,
            )
        });
        let mut order: Vec<TechId> = rows.iter().map(|row| row.tech).collect();
        // Rush: income before the expensive upgrades, in its fixed opening sequence.
        if self.strategy == Some(crate::Strategy::Rush) && !signals.urgent {
            let sequence = crate::Strategy::Rush.opening_sequence(r.era);
            let mut head: Vec<TechId> = sequence
                .iter()
                .copied()
                .filter(|t| order.contains(t))
                .collect();
            let rest: Vec<TechId> = order
                .iter()
                .copied()
                .filter(|t| !head.contains(t))
                .collect();
            head.extend(rest);
            order = head;
        }
        // Hysteresis: keep the current technology first unless the leader clearly beats it.
        if let Some(current) = r.current
            && let Some(at) = order.iter().position(|t| *t == current)
            && at > 0
        {
            let score_of = |tech: TechId| rows.iter().find(|row| row.tech == tech);
            if let (Some(cur), Some(top)) = (score_of(current), score_of(order[0]))
                && cur.military_first == top.military_first
                && top.score * 100 < cur.score * self.decisions.research_hysteresis
            {
                order.remove(at);
                order.insert(0, current);
            }
        }
        if self.difficulty == AiDifficulty::Hard
            && self.decisions.counter_tech > 0
            && let Some(counter) = self.counter_tech_choice()
            && let Some(at) = order.iter().position(|tech| *tech == counter)
        {
            order.remove(at);
            order.insert(0, counter);
        }
        order
    }

    /// If no currently researchable technology unlocks a useful counter, pick the cheapest
    /// remaining legal technology to advance toward the next era sooner.
    fn counter_tech_choice(&self) -> Option<TechId> {
        let v = self.view();
        let runaway = self.runaway_read().map(|r| r.team);
        let best_ours = v
            .units
            .iter()
            .filter(|u| u.owner == v.me && u.military)
            .map(|u| data::unit_era_tier(u.kind))
            .max()
            .unwrap_or(0);
        let enemy = v
            .units
            .iter()
            .filter(|u| {
                u.military
                    && u.owner != PlayerId::BARBARIAN
                    && !v.same_team(v.me, u.owner)
                    && data::unit_era_tier(u.kind) >= v.research.era
                    && (((v.at_war(v.me, u.owner) || runaway == Some(v.team_of(u.owner)))
                        && data::unit_era_tier(u.kind) > best_ours)
                        || self.ctx.own_cities.iter().any(|c| {
                            u.pos.distance(c.pos) <= 6
                                && !v.units.iter().any(|defender| {
                                    defender.owner == v.me
                                        && defender.military
                                        && defender.pos.distance(c.pos) <= 2
                                        && matches!(
                                            data::unit_class(defender.kind),
                                            Some(UnitClass::Melee | UnitClass::Ranged)
                                        )
                                        && data::unit_era_tier(defender.kind)
                                            >= data::unit_era_tier(u.kind)
                                })
                        }))
            })
            .max_by_key(|u| {
                (
                    data::unit_era_tier(u.kind),
                    u.strength,
                    std::cmp::Reverse(u.id),
                )
            })?;
        let wanted = match data::unit_class(enemy.kind)? {
            UnitClass::Mounted => UnitClass::Melee,
            UnitClass::Ranged => UnitClass::Mounted,
            UnitClass::Melee => UnitClass::Ranged,
            UnitClass::Air => UnitClass::Air,
        };
        let candidates = &v.research.available;
        let unlocks = |tech: TechId, class: UnitClass, minimum_tier: u8| {
            UnitKind::ALL.iter().any(|kind| {
                data::unit_stats(*kind).requires == Some(tech)
                    && data::unit_class(*kind) == Some(class)
                    && data::unit_era_tier(*kind) >= minimum_tier
                    && data::available_to_faction(
                        self.faction,
                        ProductionItem::Unit { unit: *kind },
                    )
            })
        };
        candidates
            .iter()
            .filter(|option| unlocks(option.tech, wanted, data::unit_era_tier(enemy.kind)))
            .min_by_key(|option| (option.cost.total, option.tech))
            .or_else(|| {
                candidates
                    .iter()
                    .filter(|option| {
                        unlocks(
                            option.tech,
                            UnitClass::Melee,
                            data::unit_era_tier(enemy.kind),
                        ) || unlocks(
                            option.tech,
                            UnitClass::Ranged,
                            data::unit_era_tier(enemy.kind),
                        )
                    })
                    .min_by_key(|option| (option.cost.total, option.tech))
            })
            .or_else(|| {
                candidates
                    .iter()
                    .min_by_key(|option| (option.cost.total, option.tech))
            })
            .map(|option| option.tech)
    }

    /// The tech's own value, scaled by the committed strategy's research weight.
    pub fn tech_value(&self, tech: TechId) -> i32 {
        self.tech_value_with(tech, &self.research_signals())
    }

    fn mongol_iron_push(&self) -> bool {
        self.mongol_horde() && !self.view().research.known.contains(&TechId::IronWorking)
    }

    fn tech_value_with(&self, tech: TechId, s: &Signals) -> i32 {
        self.tech_base_value(tech, s) * self.strategy.map_or(100, |st| st.research_weight(tech))
            / 100
            * (100 + self.era_entry_bonus(tech))
            / 100
    }

    /// Fixed per technology and seat, so a re-evaluation never flips equal technologies.
    fn stable_jitter(&self, tech: TechId) -> i32 {
        // Preserve pre-108 jitter keys for the 49 existing technologies after inserting Sailing
        // before Currency so paired research comparisons stay unconfounded by discriminant shift.
        let key = if tech == TechId::Sailing {
            49
        } else if (tech as u64) > (TechId::Sailing as u64) {
            tech as u64 - 1
        } else {
            tech as u64
        };
        let mut r = legatum_core::rng::Rng::derive(
            self.seed,
            &[
                legatum_core::rng::purpose::AI,
                self.ctx.me.0 as u64,
                crate::scripted::tag::RESEARCH,
                key,
            ],
        );
        r.range(0, 40) as i32
    }

    fn research_signals(&self) -> Signals {
        let v = self.view();
        let threatened = self.ctx.threat.iter().any(|t| *t > 0);
        let cities = self.ctx.own_cities.len() as i32;
        let border_exposed = self
            .ctx
            .own_cities
            .iter()
            .any(|c| !c.walls && self.assessed_border_threat(c.pos));
        // At war with (or bordered by) a rival that can reach us; a distant declared war
        // is the plan's lean, not an emergency.
        let rival_at_the_door = self
            .ctx
            .own_cities
            .iter()
            .any(|c| self.aggressive_neighbour(c));
        // A rival an era ahead within reach has better units than we can build: a threat.
        let mine = if self.decisions.era_transition_scoring == 0 {
            v.research.era
        } else {
            v.players
                .iter()
                .find(|p| p.id == v.me)
                .map_or(v.research.era + 1, |p| p.era)
        };
        let behind_neighbour = v.players.iter().any(|p| {
            p.alive
                && !v.same_team(v.me, p.id)
                && p.era > mine
                && crate::diplomacy::nearest_known(v, p.team).is_some_and(|d| d <= 12)
        });
        let arms_race =
            threatened || (self.conquest_pressure() > 0 && self.has_reachable_enemy_city());
        let plan = self
            .campaigns
            .plan
            .active
            .as_ref()
            .map(|p| p.kind.war_target().is_some());
        let stalled_growth = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail
                    .as_ref()
                    .is_some_and(|d| d.yields.total.food <= 2 * c.population)
            })
            .count() as i32;
        let slow_production = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail
                    .as_ref()
                    .is_some_and(|d| d.yields.total.production < 4)
            })
            .count() as i32;
        let urgent = threatened || border_exposed || rival_at_the_door || behind_neighbour;
        Signals {
            threatened,
            urgent,
            arms_race,
            war_plan: plan == Some(true),
            peace_plan: plan == Some(false) && !urgent,
            stalled_growth,
            slow_production,
            broke: v.economy.gold_per_turn.total <= 0,
            slow_science: cities > 0 && v.economy.science_per_turn.total <= cities * 2,
        }
    }

    fn tech_base_value(&self, tech: TechId, s: &Signals) -> i32 {
        let weight = match tech {
            TechId::Engineering
            | TechId::Feudalism
            | TechId::Machinery
            | TechId::Mathematics
            | TechId::Masonry => self.decisions.research_military_percent,
            TechId::Education | TechId::PrintingPress | TechId::Writing | TechId::Philosophy => {
                self.decisions.research_science_percent
            }
            TechId::CropRotation
            | TechId::IronWorking
            | TechId::Industrialization
            | TechId::Banking
            | TechId::Irrigation
            | TechId::BronzeWorking
            | TechId::Guilds
            | TechId::Currency => self.decisions.research_economy_percent,
            _ => 100,
        };
        // Every technology opens the way to the next era, so none is worth nothing.
        self.tech_benefit_value(tech, s) * weight / 100 + ERA_STEP_VALUE
    }

    /// Gene `reveal_tech_bonus`: the technology that reveals a strategic resource is worth more,
    /// until the empire knows it, because every deposit decision waits on it.
    fn reveal_tech_value(&self, tech: TechId) -> i32 {
        if reveals_resource(tech) {
            self.decisions.reveal_tech_bonus
        } else {
            0
        }
    }

    /// What the technology itself does for this empire, from the knobs and the situation.
    /// Nothing when it gives this faction no effect and no item it can use.
    fn tech_benefit_value(&self, tech: TechId, s: &Signals) -> i32 {
        if !data::tech_has_player_benefit(
            self.view().rule_experiments,
            self.faction,
            self.view().era_of(self.view().me),
            tech,
        ) {
            return 0;
        }
        let k = self.knobs;
        let Signals {
            threatened,
            arms_race,
            stalled_growth,
            slow_production,
            broke,
            slow_science,
            ..
        } = *s;
        let d = &self.decisions;
        let faction_priority = match tech {
            TechId::BronzeWorking => {
                d.bronze_bias
                    + if self.mongol_iron_push() {
                        260
                    } else if self.faction == legatum_core::Faction::Rome
                        && self.hard_defense()
                        && !self.view().research.known.contains(&TechId::IronWorking)
                    {
                        200
                    } else {
                        0
                    }
            }
            TechId::IronWorking
                if self.faction == legatum_core::Faction::Rome && self.hard_defense() =>
            {
                200
            }
            TechId::Mathematics
                if self.faction == legatum_core::Faction::Rome
                    && self.hard_defense()
                    && self.view().research.known.contains(&TechId::IronWorking)
                    && self.has_reachable_enemy_city() =>
            {
                100
            }
            TechId::Engineering
                if self.faction == legatum_core::Faction::Rome
                    && self.hard_defense()
                    && self.view().research.known.contains(&TechId::Mathematics)
                    && self.has_reachable_enemy_city() =>
            {
                100
            }
            TechId::Irrigation => d.irrigation_bias,
            TechId::Currency => {
                if self.mongol_iron_push() {
                    0
                } else {
                    d.currency_bias
                }
            }
            TechId::Banking => d.banking_bias,
            TechId::Feudalism => d.feudalism_bias,
            TechId::Chivalry => d.chivalry_bias,
            TechId::Writing | TechId::CodeOfLaws | TechId::Philosophy => d.scribe_bias,
            TechId::Education | TechId::PrintingPress | TechId::Electronics
                if (self.mongol_horde() && !self.mongol_iron_push())
                    || (self.faction == legatum_core::Faction::Rome
                        && self.hard_defense()
                        && self.view().research.known.contains(&TechId::IronWorking)) =>
            {
                120
            }
            TechId::Education | TechId::PrintingPress | TechId::Electronics | TechId::Flight
                if self.faction == legatum_core::Faction::Byzantium
                    && self.difficulty == legatum_core::AiDifficulty::Hard
                    && self.view().research.known.contains(&TechId::IronWorking) =>
            {
                100
            }
            _ => 0,
        };
        let work_priority = if self.view().turn >= self.decisions.work_plan_turn as u32
            && self
                .work_plan
                .as_ref()
                .is_some_and(|p| p.research.contains(&tech) && p.turns <= self.turns_remaining())
        {
            350
        } else {
            0
        };
        // The opening foundation (food, production, a Library) before the rest of the Ancient
        // era, for an empire that follows no committed strategy.
        let foundation = if self.strategy.is_none()
            && self.view().research.known.len() < 6
            && matches!(
                tech,
                TechId::Irrigation | TechId::BronzeWorking | TechId::Writing
            ) {
            FOUNDATION_VALUE
        } else {
            0
        };
        let great_work = self.missing_great_work() > 0;
        let trailing_sci = self.trailing_science_pressure();
        faction_priority
            + foundation
            + self.goal_tech_priority(tech)
            + work_priority
            + self.reveal_tech_value(tech)
            + self.leader_counter_tech_bonus(tech)
            + match tech {
                TechId::Irrigation => {
                    40 + k.economy / 2 + k.expansion / 4 + 60 * stalled_growth.min(3)
                }
                TechId::BronzeWorking => {
                    40 + k.economy / 2 + k.military / 4 + 60 * slow_production.min(3)
                }
                TechId::Masonry => {
                    if self.mongol_horde() {
                        // Mongols can never build Walls; Masonry only offers non-Walls value.
                        30 + k.economy / 3
                    } else {
                        // Walls make a city fire back, the counter to a neighbour's rush.
                        let wary = self
                            .ctx
                            .own_cities
                            .iter()
                            .any(|c| self.aggressive_neighbour(c));
                        30 + k.military / 2
                            + k.economy / 3
                            + if threatened { 100 } else { 0 }
                            + if wary { 80 } else { 0 }
                            // Gene `swiss_playbook`: every founded city's garrison is a Redoubt.
                            + if self.redoubt_garrison() {
                                SWISS_MASONRY_VALUE
                            } else {
                                0
                            }
                    }
                }
                TechId::Sailing => self.sailing_value(),
                TechId::Currency => {
                    30 + k.economy * 3 / 4
                        + self.decisions.currency_tech_bonus
                        + if broke { 160 } else { 0 }
                }
                TechId::Writing => {
                    30 + k.science * 3 / 4 + if slow_science { 100 } else { 0 } + trailing_sci * 120
                }
                TechId::Mathematics => {
                    if self.has_reachable_enemy_city() {
                        100 + k.aggression * 2 + k.military
                    } else {
                        20
                    }
                }
                TechId::Engineering => {
                    60 + k.military
                        + if arms_race { 80 } else { 0 }
                        + if self.faction == legatum_core::Faction::Byzantium
                            && self.difficulty == legatum_core::AiDifficulty::Hard
                        {
                            40
                        } else {
                            0
                        }
                }
                TechId::IronWorking => {
                    // This technology is also the first chance to see Iron. Price that
                    // information when our cities and army are ready to use Iron supply.
                    let iron_users = self
                        .view()
                        .cities
                        .iter()
                        .filter(|city| city.owner == self.view().me && city.population >= 4)
                        .count() as i32
                        + self
                            .view()
                            .units
                            .iter()
                            .filter(|unit| {
                                unit.owner == self.view().me
                                    && unit.upgrade_need
                                        == Some(legatum_core::resources::Resource::Iron)
                            })
                            .count() as i32;
                    100 + k.economy
                        + k.military / 2
                        + self.decisions.industry_tech_bonus
                        + 50 * iron_users.min(4)
                        + if self.mongol_iron_push() { 250 } else { 0 }
                        + if self.faction == legatum_core::Faction::Rome {
                            200
                        } else {
                            0
                        }
                }
                TechId::CodeOfLaws => {
                    40 + k.expansion + k.economy / 4 + k.science / 4 + self.decisions.law_tech_bonus
                }
                TechId::Philosophy => {
                    // The Great Library is worth 2 VP.
                    20 + k.science / 2
                        + self.ctx.own_cities.len() as i32 * 12
                        + if great_work { 40 + k.science / 2 } else { 0 }
                }
                TechId::Feudalism => {
                    20 + k.military / 2
                        + k.aggression / 2
                        + if threatened { 100 } else { 0 }
                        + if arms_race { 100 } else { 0 }
                }
                // The Cataphract (the Mongols' Keshig) and +1 Production per Pasture.
                TechId::Horsemanship => {
                    20 + k.military / 2
                        + k.economy / 6
                        + if arms_race { 90 } else { 0 }
                        + if self.mongol_iron_push() { 250 } else { 0 }
                }
                // Crossbowman, Siege to Walls II and Lumber Mills.
                TechId::Machinery => {
                    100 + k.military + k.economy / 4 + if arms_race { 120 } else { 0 }
                }
                // The Grand Canal and +1 Production per Workshop family.
                TechId::Guilds => {
                    60 + k.economy / 2
                        + self.ctx.own_cities.len() as i32 * 8
                        + if great_work { 35 } else { 0 }
                }
                TechId::Chivalry => {
                    20 + k.military / 2 + if arms_race || threatened { 90 } else { 0 }
                }
                TechId::Education => 80 + k.science * 2 + trailing_sci * 160,
                TechId::PrintingPress => 80 + k.science * 2 + k.economy / 2 + trailing_sci * 80,
                TechId::CropRotation => {
                    70 + k.economy + 60 * stalled_growth.min(3) + self.decisions.crop_tech_bonus
                }
                TechId::Gunpowder => 60 + k.military + if arms_race { 120 } else { 0 },
                TechId::MilitaryEngineering => {
                    20 + k.military / 2 + if threatened { 120 } else { 0 }
                }
                TechId::Banking => {
                    // Commerce has its own paid Great Work finish (the Grand Bazaar).
                    80 + k.economy
                        + if broke { 120 } else { 0 }
                        + if great_work { 40 + k.economy / 2 } else { 0 }
                }
                TechId::Industrialization => {
                    100 + k.economy + k.military / 2 + self.decisions.industry_tech_bonus
                }
                // The Suez Canal and +1 Production from Mines on a resource.
                TechId::SteamPower => {
                    35 + k.economy / 2
                        + self.ctx.own_cities.len() as i32 * 6
                        + if great_work { 35 } else { 0 }
                }
                TechId::Railways => 35 + k.aggression / 2 + k.economy / 4,
                TechId::MilitaryScience => {
                    45 + k.military
                        + k.aggression / 2
                        + self
                            .view()
                            .units
                            .iter()
                            .filter(|u| {
                                u.owner == self.view().me
                                    && u.military
                                    && legatum_core::data::unit_class(u.kind)
                                        != Some(legatum_core::UnitClass::Air)
                            })
                            .count() as i32
                            * 8
                }
                // The Highland Park Ford Plant and Factories +2 Production.
                TechId::AssemblyLine => {
                    45 + k.economy
                        + self.ctx.own_cities.len() as i32 * 8
                        + if great_work { 35 } else { 0 }
                }
                TechId::Combustion => 45 + k.military / 2 + k.economy / 2,
                // The Stock Exchange, the Gold line's third building.
                // The Stock Exchange and +1 Science per University family.
                TechId::Electricity => 80 + k.economy + k.science / 2 + if broke { 120 } else { 0 },
                // The Research Lab.
                TechId::Electronics => 100 + k.economy + k.science + trailing_sci * 140,
                // The Supermarket, the Food line's third building.
                TechId::GreenRevolution => 70 + k.economy + 60 * stalled_growth.min(3),
                TechId::FusionPower => 100 + k.economy + self.ctx.own_cities.len() as i32 * 12,
                TechId::StealthTechnology => {
                    40 + k.military
                        + self
                            .view()
                            .aircraft
                            .iter()
                            .filter(|a| a.owner == self.view().me)
                            .count() as i32
                            * 55
                        + if arms_race { 100 } else { 0 }
                }
                TechId::RecursiveAi => {
                    80 + k.economy
                        + self.view().tiles.iter().filter(|t| !t.explored).count() as i32 / 15
                        + self
                            .ctx
                            .own_cities
                            .iter()
                            .filter_map(|c| c.detail.as_ref())
                            .map(|d| d.yields.total.production / 5)
                            .sum::<i32>()
                }
                // Unit lineages that arrive with the units update: wanted for the army.
                TechId::Metallurgy
                | TechId::ReplaceableParts
                | TechId::Rifling
                | TechId::Cannonry
                | TechId::Steel
                | TechId::Flight
                | TechId::MassMobilisation
                | TechId::Rocketry
                | TechId::ArmouredWarfare
                | TechId::AirPower
                | TechId::MechanisedWarfare
                | TechId::CompositeArmour
                | TechId::GuidedMissiles
                | TechId::JetEngines => 20 + k.military / 2 + if arms_race { 60 } else { 0 },
                TechId::AutonomousSystems | TechId::Robotics => 20 + k.military / 4 + k.economy / 4,
            }
    }

    /// Value of `TechId::Sailing` (Coast embarkation): high when explored Coast bridges our
    /// landmass to another explored landmass, moderate when Coast touches unexplored fog, and
    /// low when completely landlocked so inland empires naturally leave it for last.
    fn sailing_value(&self) -> i32 {
        let v = self.view();
        let k = self.knobs;
        let w = v.width as usize;
        let hex_at = |i: usize| legatum_core::Hex::from_offset((i % w) as i32, (i / w) as i32);
        let mut own_regions = std::collections::BTreeSet::new();
        for city in &self.ctx.own_cities {
            if let Some(i) = v.index(city.pos)
                && let Some(r) = self.ctx.land_region[i]
            {
                own_regions.insert(r);
            }
        }
        if own_regions.is_empty() {
            for u in &v.units {
                if u.owner == v.me
                    && let Some(i) = v.index(u.pos)
                    && let Some(r) = self.ctx.land_region[i]
                {
                    own_regions.insert(r);
                }
            }
        }
        if own_regions.is_empty() {
            return 5;
        }
        let can_cross_coast = |owner: Option<legatum_core::PlayerId>| {
            v.passage_allowed(v.me, legatum_core::UnitKind::Spearman, owner)
        };
        let mut seen = vec![false; v.tiles.len()];
        let mut queue = std::collections::VecDeque::new();
        let mut city_near_coast = false;
        for (i, t) in v.tiles.iter().enumerate() {
            if t.terrain != Some(legatum_core::Terrain::Coast) || !can_cross_coast(t.owner) {
                continue;
            }
            let h = hex_at(i);
            let touches_own = h.neighbors().into_iter().any(|nb| {
                v.index(nb)
                    .and_then(|ni| self.ctx.land_region[ni])
                    .is_some_and(|r| own_regions.contains(&r))
            });
            if touches_own {
                seen[i] = true;
                queue.push_back(i);
                if !city_near_coast && self.ctx.own_cities.iter().any(|c| c.pos.distance(h) <= 2) {
                    city_near_coast = true;
                }
            }
        }
        if queue.is_empty() {
            return 5;
        }
        let mut reaches_other_land = false;
        let mut touches_fog = false;
        while let Some(ci) = queue.pop_front() {
            for nb in hex_at(ci).neighbors() {
                let Some(ni) = v.index(nb) else {
                    continue;
                };
                let nt = &v.tiles[ni];
                if !nt.explored {
                    touches_fog = true;
                    continue;
                }
                if nt.terrain == Some(legatum_core::Terrain::Coast) {
                    if !seen[ni] && can_cross_coast(nt.owner) {
                        seen[ni] = true;
                        queue.push_back(ni);
                    }
                } else if let Some(r) = self.ctx.land_region[ni]
                    && !own_regions.contains(&r)
                {
                    reaches_other_land = true;
                }
            }
        }
        if reaches_other_land {
            140 + k.expansion / 2 + k.military / 3
        } else if city_near_coast && touches_fog {
            115 + k.expansion / 2
        } else if city_near_coast {
            95 + k.expansion / 3
        } else if touches_fog {
            35 + k.expansion / 3
        } else {
            10 + k.expansion / 5
        }
    }

    /// How far behind the public leader this empire is in era, VP, or science pace (0..=3).
    /// Strict Pillar 6: reads only public `PlayerView::players` standings and own science income.
    pub(crate) fn trailing_science_pressure(&self) -> i32 {
        if self.difficulty != AiDifficulty::Hard || self.decisions.trailing_science_focus == 0 {
            return 0;
        }
        let v = self.view();
        let my_era = i32::from(v.era_of(v.me));
        let my_vp = v.players.iter().find(|p| p.id == v.me).map_or(0, |p| p.vp);
        let my_sci = v.economy.science_per_turn.total;
        let mut leader_era = my_era;
        let mut leader_vp = my_vp;
        let mut leader_sci = my_sci;
        for p in &v.players {
            if !p.alive || p.id.is_barbarian() || v.same_team(v.me, p.id) {
                continue;
            }
            leader_era = leader_era.max(i32::from(v.era_of(p.id)));
            leader_vp = leader_vp.max(p.vp);
            leader_sci = leader_sci.max(p.science);
        }
        let era_gap = (leader_era - my_era).max(0);
        let vp_gap = leader_vp.saturating_sub(my_vp) as i32;
        let sci_behind = leader_sci >= 12 && my_sci * 4 < leader_sci * 3;
        let late_sci_behind = v.turn >= 55 && leader_sci >= 16 && my_sci * 3 < leader_sci * 2;
        if era_gap == 0 && !(vp_gap >= 2 && sci_behind) && !late_sci_behind {
            return 0;
        }
        let mut level = era_gap.min(2);
        if vp_gap >= 2 && sci_behind {
            level += 1;
        }
        if late_sci_behind {
            level += 1;
        }
        level.clamp(1, 3)
    }

    /// Soft, bounded research bonus for current-era technologies that unlock counters to the
    /// unit classes a leading rival is visibly fielding (strict Pillar 6: inspects only
    /// `PlayerView::units`, `air_sightings`, `air_contacts`, and public `PlayerView::players`).
    pub(crate) fn leader_counter_tech_bonus(&self, tech: TechId) -> i32 {
        if self.difficulty != AiDifficulty::Hard || self.decisions.leader_counter_research == 0 {
            return 0;
        }
        let v = self.view();
        let my_era = v.era_of(v.me);
        let max_rival_vp = v
            .players
            .iter()
            .filter(|p| p.alive && !p.id.is_barbarian() && !v.same_team(v.me, p.id))
            .map(|p| p.vp)
            .max()
            .unwrap_or(0);
        let runaway_team = self.runaway_read().map(|r| r.team);
        let is_leader = |owner: PlayerId| -> bool {
            if owner.is_barbarian() || v.same_team(v.me, owner) {
                return false;
            }
            let Some(p) = v.players.iter().find(|p| p.id == owner && p.alive) else {
                return false;
            };
            (max_rival_vp > 0 && p.vp >= max_rival_vp.saturating_sub(1))
                || v.era_of(owner) > my_era
                || runaway_team == Some(p.team)
        };

        let mut want_melee = 0i32;
        let mut want_mounted = 0i32;
        let mut want_ranged = 0i32;
        let mut want_air = 0i32;

        for u in &v.units {
            if !u.military || !is_leader(u.owner) {
                continue;
            }
            let Some(class) = data::unit_class(u.kind) else {
                continue;
            };
            let tier_weight = if data::unit_era_tier(u.kind) >= v.research.era {
                2
            } else {
                1
            };
            let proximity_bonus = if v.at_war(v.me, u.owner)
                || self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|c| u.pos.distance(c.pos) <= 8)
            {
                1
            } else {
                0
            };
            let weight = tier_weight + proximity_bonus;
            match class {
                UnitClass::Mounted => want_melee += weight,
                UnitClass::Ranged => want_mounted += weight,
                UnitClass::Melee => want_ranged += weight,
                UnitClass::Air => want_air += weight,
            }
        }
        for sighting in &v.air_sightings {
            if is_leader(sighting.owner) {
                want_air += 2;
            }
        }
        for contact in &v.air_contacts {
            if is_leader(contact.owner) && v.turn.saturating_sub(contact.turn) <= 20 {
                want_air += 1;
            }
        }
        if want_melee == 0 && want_mounted == 0 && want_ranged == 0 && want_air == 0 {
            return 0;
        }

        let mut demand = 0i32;
        for kind in UnitKind::ALL {
            if data::unit_stats(kind).requires != Some(tech) {
                continue;
            }
            if !data::available_to_faction(self.faction, ProductionItem::Unit { unit: kind }) {
                continue;
            }
            let class_demand = match data::unit_class(kind) {
                Some(UnitClass::Melee) => want_melee,
                Some(UnitClass::Mounted) => want_mounted,
                Some(UnitClass::Ranged) => want_ranged,
                Some(UnitClass::Air) => want_air,
                None => 0,
            };
            demand = demand.max(class_demand);
        }
        if want_air > 0 && data::building_stats(BuildingKind::AirDefence).requires == Some(tech) {
            demand = demand.max(want_air);
        }
        (demand * 60).min(240)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
    use crate::{Brain, Knobs, ScriptedBrain};
    use legatum_core::eras;
    use legatum_core::{AiDifficulty, Faction, PlayerView, UnitKind};

    fn planner(view: &PlayerView) -> Planner<'_> {
        let mut p = Planner::new(
            view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.decisions.era_transition_scoring = 1;
        p
    }

    fn queue_of(p: &Planner<'_>) -> Vec<TechId> {
        p.orders
            .iter()
            .find_map(|o| match o {
                Order::SetResearchQueue { techs } => Some(techs.clone()),
                _ => None,
            })
            .expect("a research queue was ordered")
    }

    fn view_in_era(era: u8) -> PlayerView {
        let known: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) < era)
            .collect();
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&known)
            .city(1, ME, off(5, 5), 3)
            .build();
        view.turn_limit = None;
        view
    }

    #[test]
    fn counter_tech_prioritizes_a_city_defender_against_newer_melee() {
        let view = ViewBuilder {
            view: view_in_era(4),
        }
        .unit(20, ME, UnitKind::Pikeman, off(5, 5))
        .unit(21, ENEMY, UnitKind::Rifleman, off(7, 5))
        .build();
        let mut candidate = planner(&view);
        candidate.difficulty = AiDifficulty::Hard;
        candidate.decisions.counter_tech = 1;
        assert_eq!(candidate.counter_tech_choice(), Some(TechId::Cannonry));
        assert_eq!(candidate.research_order()[0], TechId::Cannonry);
        let mut baseline = planner(&view);
        baseline.decisions.counter_tech = 0;
        assert_eq!(baseline.research_order(), planner(&view).research_order());
    }

    #[test]
    fn counter_tech_uses_diffusion_price_and_requires_a_known_threat() {
        let mut view = ViewBuilder {
            view: view_in_era(4),
        }
        .unit(21, ENEMY, UnitKind::Biplane, off(7, 5))
        .build();
        // No aircraft unlocks in Industrial, so the best interim land defender wins.
        for option in &mut view.research.available {
            option.cost.total = if option.tech == TechId::Cannonry {
                178
            } else {
                250
            };
        }
        let mut candidate = planner(&view);
        candidate.difficulty = AiDifficulty::Hard;
        candidate.decisions.counter_tech = 1;
        assert_eq!(candidate.counter_tech_choice(), Some(TechId::Cannonry));
        let mut quiet = ViewBuilder {
            view: view_in_era(4),
        }
        .unit(21, ENEMY, UnitKind::Biplane, off(18, 18))
        .build();
        quiet.diplomacy.legacy = false;
        let mut candidate = planner(&quiet);
        candidate.decisions.counter_tech = 1;
        assert_eq!(candidate.counter_tech_choice(), None);
    }

    #[test]
    fn counter_tech_skips_a_counter_the_faction_cannot_train() {
        let view = ViewBuilder {
            view: view_in_era(4),
        }
        .unit(20, ME, UnitKind::Pikeman, off(5, 5))
        .unit(21, ENEMY, UnitKind::FieldCannon, off(7, 5))
        .build();
        let mut candidate = Planner::new(
            &view,
            Knobs::for_faction(Faction::Aztecs),
            Faction::Aztecs,
            7,
        );
        candidate.difficulty = AiDifficulty::Hard;
        candidate.decisions.counter_tech = 1;
        assert_eq!(candidate.counter_tech_choice(), Some(TechId::Rifling));
    }

    #[test]
    fn counter_tech_uses_the_city_garrison_even_with_a_modern_unit_elsewhere() {
        let view = ViewBuilder {
            view: view_in_era(4),
        }
        .unit(20, ME, UnitKind::Pikeman, off(5, 5))
        .unit(21, ME, UnitKind::FieldCannon, off(18, 18))
        .unit(22, ENEMY, UnitKind::Rifleman, off(7, 5))
        .build();
        let mut candidate = planner(&view);
        candidate.difficulty = AiDifficulty::Hard;
        candidate.decisions.counter_tech = 1;
        assert_eq!(candidate.counter_tech_choice(), Some(TechId::Cannonry));
    }

    #[test]
    fn counter_tech_ignores_barbarians() {
        let view = ViewBuilder {
            view: view_in_era(3),
        }
        .unit(21, PlayerId::BARBARIAN, UnitKind::Musketman, off(7, 5))
        .build();
        let mut candidate = planner(&view);
        candidate.difficulty = AiDifficulty::Hard;
        candidate.decisions.counter_tech = 1;
        assert_eq!(candidate.counter_tech_choice(), None);
    }

    #[test]
    fn every_era_queues_all_of_its_technologies_once_and_only_those() {
        for era in 0..eras::ERA_COUNT as u8 {
            let view = view_in_era(era);
            let mut p = planner(&view);
            p.plan_research();
            let queue = queue_of(&p);
            let mut expected: Vec<TechId> =
                view.research.available.iter().map(|o| o.tech).collect();
            let mut sorted = queue.clone();
            sorted.sort();
            expected.sort();
            assert_eq!(sorted, expected, "era {era}");
            assert_valid(&view, &p.orders);
        }
    }

    #[test]
    fn ai_research_respects_prerequisites_and_rolling_two_era_foundation() {
        // Writing + Irrigation + Philosophy + Mathematics known, Ancient incomplete:
        // Education (Medieval) must NOT be queued because Ancient foundation is incomplete;
        // BronzeWorking/Masonry/Currency (Ancient) are available, and Engineering is locked behind Masonry.
        let view = ViewBuilder::new(24, 16)
            .known_techs(&[
                TechId::Writing,
                TechId::Irrigation,
                TechId::Philosophy,
                TechId::Mathematics,
            ])
            .city(1, ME, off(5, 5), 3)
            .build();
        let mut p = planner(&view);
        p.plan_research();
        let queue = queue_of(&p);
        assert!(!queue.contains(&TechId::Education));
        assert!(!queue.contains(&TechId::Engineering));
        assert!(queue.contains(&TechId::BronzeWorking));
        assert!(queue.contains(&TechId::Masonry));
        assert!(queue.contains(&TechId::Currency));
        assert_valid(&view, &p.orders);
    }

    #[test]
    fn a_threatened_empire_researches_defence_and_units_first() {
        // Medieval: Feudalism and Machinery before the economy technologies.
        let mut view = view_in_era(2);
        view = ViewBuilder { view }
            .city(2, ENEMY, off(9, 5), 3)
            .unit(20, ENEMY, UnitKind::Spearman, off(7, 5))
            .unit(21, ENEMY, UnitKind::Spearman, off(7, 6))
            .build();
        view.turn_limit = None;
        let mut p = planner(&view);
        p.plan_research();
        let queue = queue_of(&p);
        let military: Vec<_> = queue.iter().filter(|t| is_military_tech(**t)).collect();
        assert!(!military.is_empty());
        for (i, t) in queue.iter().enumerate() {
            if is_military_tech(*t) {
                assert!(i < military.len(), "{queue:?}: {t:?} is not in the front");
            }
        }
    }

    #[test]
    fn a_peaceful_isolated_empire_does_not_front_load_the_military() {
        let view = view_in_era(2);
        let mut p = planner(&view);
        p.plan_research();
        let queue = queue_of(&p);
        assert!(
            !(is_military_tech(queue[0]) && is_military_tech(queue[1])),
            "{queue:?}"
        );
    }

    #[test]
    fn iron_working_is_more_valuable_when_an_upgrade_needs_iron() {
        let mut view = ViewBuilder {
            view: view_in_era(1),
        }
        .unit(20, ME, UnitKind::Spearman, off(6, 5))
        .build();
        let without = planner(&view).tech_value(TechId::IronWorking);
        view.units
            .iter_mut()
            .find(|unit| unit.id == legatum_core::UnitId(20))
            .unwrap()
            .upgrade_need = Some(legatum_core::resources::Resource::Iron);
        let with = planner(&view).tech_value(TechId::IronWorking);
        assert!(with > without, "{without} vs {with}");
    }

    #[test]
    fn a_neighbour_an_era_ahead_is_a_threat() {
        let view = view_in_era(1);
        let mut v = ViewBuilder { view }.city(2, ENEMY, off(12, 5), 4).build();
        v.turn_limit = None;
        let quiet = {
            let mut p = planner(&v);
            p.plan_research();
            queue_of(&p)
        };
        let mut ahead = ViewBuilder { view: v }.era_of(2, 2).build();
        ahead.turn_limit = None;
        let mut p = planner(&ahead);
        p.plan_research();
        let queue = queue_of(&p);
        // A threatened empire's first tier is the unit and defence technologies plus the one
        // that reveals the era's resource (gene `reveal_tech_first`): units need the deposits.
        let first_tier = |t: &TechId| is_military_tech(*t) || reveals_resource(*t);
        let military_first = queue.iter().take_while(|t| first_tier(t)).count();
        let quiet_first = quiet.iter().take_while(|t| first_tier(t)).count();
        assert!(military_first >= quiet_first, "{quiet:?} vs {queue:?}");
        assert!(first_tier(&queue[0]), "{queue:?}");
    }

    #[test]
    fn the_current_technology_keeps_its_place_without_a_clear_better_choice() {
        let view = view_in_era(0);
        let mut p = planner(&view);
        p.plan_research();
        let order = queue_of(&p);
        let mut running = view;
        running.research.current = Some(order[1]);
        running.research.queue = order.clone();
        let mut p = planner(&running);
        p.plan_research();
        // Either unchanged (no order) or still led by the running technology.
        if !p.orders.is_empty() {
            assert_eq!(queue_of(&p)[0], order[1]);
        }
    }

    #[test]
    fn research_with_nothing_fitting_the_deadline_orders_nothing() {
        let mut view = view_in_era(0);
        view.turn_limit = Some(view.turn);
        let mut p = planner(&view);
        p.plan_research();
        assert!(p.orders.is_empty());
    }

    #[test]
    fn an_unchanged_queue_is_not_reordered_every_turn() {
        let view = view_in_era(1);
        let mut p = planner(&view);
        p.plan_research();
        let order = queue_of(&p);
        let mut queued = view;
        queued.research.current = Some(order[0]);
        queued.research.queue = order;
        let mut p = planner(&queued);
        p.plan_research();
        assert!(p.orders.is_empty(), "{:?}", p.orders);
    }

    #[test]
    fn equal_public_era_does_not_trigger_an_arms_emergency() {
        for era in 0..legatum_core::eras::LAST_ERA {
            let mut v = ViewBuilder {
                view: view_in_era(era),
            }
            .city(2, ENEMY, off(12, 5), 4)
            .era_of(0, era + 1)
            .era_of(2, era + 1)
            .build();
            v.diplomacy.legacy = false;
            assert!(!planner(&v).research_signals().urgent, "equal era {era}");
            v.players[2].era += 1;
            assert!(planner(&v).research_signals().urgent, "ahead era {era}");
        }
    }

    #[test]
    fn a_brain_never_orders_an_invalid_research_queue() {
        for era in 0..eras::ERA_COUNT as u8 {
            let view = view_in_era(era);
            for faction in Faction::ALL {
                let mut brain = ScriptedBrain::new(faction, 7, ME);
                let orders = brain.orders(&view);
                assert_valid(&view, &orders);
            }
        }
    }

    #[test]
    fn trailing_science_pressure_boosts_science_techs_when_behind_leader() {
        let mut view = view_in_era(2); // Medieval: Education unlocks University
        view.turn = 90;
        view.economy.science_per_turn.total = 10;
        view.players[0].era = 3; // 1-based Medieval (0-based 2)
        view.players[0].vp = 2;
        view.players[2].era = 4; // Leader is an era ahead (Renaissance)
        view.players[2].vp = 8;
        view.players[2].science = 35;

        let mut p_on = planner(&view);
        p_on.difficulty = AiDifficulty::Hard;
        p_on.decisions.trailing_science_focus = 1;
        assert!(p_on.trailing_science_pressure() >= 2);

        let mut p_off = planner(&view);
        p_off.difficulty = AiDifficulty::Hard;
        assert_eq!(p_off.decisions.trailing_science_focus, 0);
        assert_eq!(p_off.trailing_science_pressure(), 0);

        assert!(
            p_on.tech_value(TechId::Education) > p_off.tech_value(TechId::Education),
            "trailing Hard AI should value Education more to catch up in science"
        );
    }

    #[test]
    fn leader_counter_research_steers_toward_counter_to_visible_leader_units() {
        // Medieval era: Feudalism unlocks Pikeman (Melee, counters Mounted),
        // Chivalry unlocks Knight (Mounted, counters Ranged),
        // Machinery unlocks Crossbowman (Ranged, counters Melee).
        let mut base = view_in_era(2);
        base.turn = 90;
        base.players[0].vp = 2;
        base.players[2].vp = 8; // ENEMY is the public VP leader

        // Visible leader Knights (Mounted) -> boosts Feudalism (Pikeman / Melee counter)
        let with_knights = ViewBuilder { view: base.clone() }
            .unit(30, ENEMY, UnitKind::Knight, off(9, 5))
            .unit(31, ENEMY, UnitKind::Knight, off(9, 6))
            .build();
        let mut p_default = planner(&with_knights);
        p_default.difficulty = AiDifficulty::Hard;
        assert_eq!(p_default.decisions.leader_counter_research, 0);
        assert_eq!(
            p_default.leader_counter_tech_bonus(TechId::Feudalism),
            0,
            "default leader_counter_research=0 must be a no-op"
        );

        let mut p_knights = planner(&with_knights);
        p_knights.difficulty = AiDifficulty::Hard;
        p_knights.decisions.leader_counter_research = 1;
        assert!(
            p_knights.leader_counter_tech_bonus(TechId::Feudalism) > 0,
            "visible leader Mounted units should boost Melee counter tech (Feudalism)"
        );
        assert_eq!(
            p_knights.leader_counter_tech_bonus(TechId::Chivalry),
            0,
            "visible leader Mounted units should not boost Mounted tech"
        );

        // Visible leader Crossbowmen (Ranged) -> boosts Chivalry (Knight / Mounted counter)
        let with_ranged = ViewBuilder { view: base.clone() }
            .unit(32, ENEMY, UnitKind::Crossbowman, off(9, 5))
            .unit(33, ENEMY, UnitKind::Crossbowman, off(9, 6))
            .build();
        let mut p_ranged = planner(&with_ranged);
        p_ranged.difficulty = AiDifficulty::Hard;
        p_ranged.decisions.leader_counter_research = 1;
        assert!(
            p_ranged.leader_counter_tech_bonus(TechId::Chivalry) > 0,
            "visible leader Ranged units should boost Mounted counter tech (Chivalry)"
        );
        assert_eq!(p_ranged.leader_counter_tech_bonus(TechId::Feudalism), 0);

        // Modern era: visible leader air sighting -> boosts AirDefence tech (GuidedMissiles)
        let mut modern = view_in_era(6);
        modern.turn = 160;
        modern.players[0].vp = 4;
        modern.players[2].vp = 10;
        modern.air_sightings.push(legatum_core::view::AirSighting {
            owner: ENEMY,
            kind: UnitKind::Bomber,
            city: legatum_core::CityId(99),
        });
        let mut p_air = planner(&modern);
        p_air.difficulty = AiDifficulty::Hard;
        p_air.decisions.leader_counter_research = 1;
        assert!(
            p_air.leader_counter_tech_bonus(TechId::GuidedMissiles) > 0,
            "visible leader air sightings should boost GuidedMissiles (Air Defence)"
        );
    }

    #[test]
    fn leader_counter_research_does_not_react_to_unseen_leader_units() {
        // Strict Pillar 6: ENEMY leads in public VP and era, but has NO visible units or air sightings
        // in PlayerView. The counter-research bonus must remain 0 for every available tech.
        let mut view = view_in_era(2);
        view.turn = 95;
        view.players[0].vp = 2;
        view.players[2].vp = 10;
        view.players[2].era = 5;
        view.players[2].army = 500;
        assert!(
            view.units.iter().all(|u| u.owner != ENEMY),
            "fixture must contain no visible enemy units"
        );
        let mut p = planner(&view);
        p.difficulty = AiDifficulty::Hard;
        p.decisions.leader_counter_research = 1;
        for opt in &view.research.available {
            assert_eq!(
                p.leader_counter_tech_bonus(opt.tech),
                0,
                "unseen leader units must not trigger counter bonus on {:?}",
                opt.tech
            );
        }
    }

    #[test]
    fn sailing_value_prioritizes_coast_bridge_over_landlocked() {
        // Landlocked city on pure Grassland -> minimal Sailing value.
        let inland = ViewBuilder::new(12, 8).city(1, ME, off(3, 3), 3).build();
        let p_inland = planner(&inland);
        let inland_val = p_inland.sailing_value();

        // Coastal city separated by a Coast channel (col 5) from another landmass (cols 6..11).
        let mut b = ViewBuilder::new(12, 8).city(1, ME, off(4, 3), 3);
        for r in 0..8 {
            b = b.terrain(off(5, r), legatum_core::Terrain::Coast);
        }
        let coastal = b.build();
        let p_coastal = planner(&coastal);
        let coastal_val = p_coastal.sailing_value();

        assert!(
            coastal_val >= inland_val + 100,
            "Coast bridging to another landmass ({coastal_val}) must value Sailing far above landlocked ({inland_val})"
        );

        // Same Coast channel owned by a Peace rival with closed borders must NOT count as an open bridge.
        let mut closed = coastal.clone();
        closed.diplomacy.legacy = false;
        for r in 0..8 {
            let idx = closed.index(off(5, r)).unwrap();
            closed.tiles[idx].owner = Some(ENEMY);
        }
        let p_closed = planner(&closed);
        let closed_val = p_closed.sailing_value();
        assert_eq!(
            closed_val, inland_val,
            "closed rival Coast channel ({closed_val}) must not get open-bridge Sailing priority"
        );

        // Coastal city bordering open Coast (without a second landmass) still gets coastal
        // priority over landlocked, while staying below an open cross-water bridge.
        let mut bay = ViewBuilder::new(12, 8).city(1, ME, off(4, 3), 3);
        for c in 5..12 {
            for r in 0..8 {
                bay = bay.terrain(off(c, r), legatum_core::Terrain::Coast);
            }
        }
        let bay_view = bay.build();
        let bay_val = planner(&bay_view).sailing_value();
        assert!(
            bay_val > inland_val + 50 && bay_val < coastal_val,
            "coastal city bordering open Coast ({bay_val}) must rank between landlocked ({inland_val}) and bridge ({coastal_val})"
        );
    }
}
