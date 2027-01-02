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
//!    by its price *now*. The price already carries the diffusion discount (20% per
//!    empire that knows it and is joined by an open trade road, up to 50%), so cheaper technologies finish sooner.
//! 3. **Hysteresis.** The current technology stays first unless another beats its score by
//!    a quarter, so the queue does not churn.

use crate::scripted::Planner;
use legatum_core::data;
use legatum_core::{Faction, Order, ScienceConversion, TechId};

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
            | PikeAndShot
            | Metallurgy
            | MilitaryEngineering
            | Rifling
            | MilitaryScience
            | Cannonry
            | ReplaceableParts
            | Combustion
            | Automobile
            | Steel
            | Flight
            | Robotics
            | StealthTechnology
    )
}

/// What the technology for the troops a mission waits for is worth on top.
const MISSION_UNIT_TECH: i32 = 200;

/// Follow the active rules, including the earlier Coal reveal in Industry.
fn reveals_resource(rules: legatum_core::experiments::RuleExperiments, tech: TechId) -> bool {
    legatum_core::resources::Resource::STRATEGIC
        .into_iter()
        .any(|r| legatum_core::resources::revealed_by(rules, r) == Some(tech))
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
            | ScientificMethod
            | Industrialization
            | Electricity
            | Refrigeration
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
        if let Some(priority) = self.allocation.research_priority {
            let r = &self.view().research;
            if r.available.iter().any(|o| o.tech == priority) {
                let mut order = self.research_order();
                order.retain(|t| *t != priority);
                order.insert(0, priority);
                if order != r.queue || r.current != Some(priority) {
                    self.orders.push(Order::SetResearchQueue { techs: order });
                }
                return;
            }
        }
        if self.threat_research() {
            return;
        }
        let r = &self.view().research;
        if r.available.is_empty() {
            if r.known.len() == r.catalog.len() {
                let (choice, converted) = self.planned_conversion();
                if self.repeat_pays(converted) {
                    self.orders.push(Order::SetResearch {
                        tech: TechId::RecursiveAi,
                    });
                }
                if choice != r.science_conversion {
                    self.orders.push(Order::SetScienceConversion { to: choice });
                }
            }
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

    /// Whether to research Recursive AI again (`legatum_core::recursive_ai`): safe and at Peace,
    /// chips for a weapon are left over, and the added Production makes up for the `converted`
    /// yield a turn it goes without before the game's expected end.
    fn repeat_pays(&self, converted: i32) -> bool {
        let v = self.view();
        let Some(again) = &v.research.again else {
            return false;
        };
        let Some(turns) = again.turns else {
            return false;
        };
        if again.under_way || again.blocker.is_some() || again.gain <= 0 || self.at_war() {
            return false;
        }
        let signals = self.research_signals();
        if signals.urgent || signals.arms_race || signals.war_plan {
            return false;
        }
        let chips = self.stock_left().times(legatum_core::recursive_ai::COST);
        let forgone = turns * converted;
        let payback = turns + (forgone + again.gain - 1) / again.gain;
        let expected = legatum_core::data::EXPECTED_GAME_TURNS as i32 - v.turn as i32;
        chips >= 2 && payback <= expected.min(self.turns_remaining())
    }

    /// What half the Science should become, and how much of it that is a turn.
    fn planned_conversion(&self) -> (ScienceConversion, i32) {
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
            * (if self.research_signals().stalled_growth > 0
                || (self.no_gold()
                    && (self.goal_pending()
                        || self.inca_net_food()
                            < legatum_core::goals::INCA_GRANARIES_NET_FOOD + 10))
            {
                130
            } else {
                70
            })
            / 100;
        let gold = if self.no_gold() {
            0
        } else {
            (science / 2)
                * (if v.economy.gold_per_turn.total <= 0 {
                    150
                } else {
                    85
                })
                / 100
        };
        if production >= food && production >= gold {
            (ScienceConversion::Production, local)
        } else if food >= gold {
            (ScienceConversion::Food, local)
        } else {
            (ScienceConversion::Gold, science / 2)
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
                let mongol_no_walls = self.mongol_horde()
                    && self.rule_on(legatum_core::experiments::FactionRule::MongolsNoWalls);
                let military = (is_military_tech(o.tech)
                    && !(mongol_no_walls && o.tech == TechId::Masonry))
                    || matches!(
                        o.tech,
                        TechId::BronzeWorking
                            | TechId::Mining
                            | TechId::IronWorking
                            | TechId::Horsemanship
                    ) && self.mongol_iron_push();
                let air_bonus = self.air_tech_bonus(o.tech, o.cost.total);
                let mut value = self.tech_value_with(o.tech, &signals) + air_bonus;
                // A coast crossing can make Sailing the best opening. Start its prerequisite.
                if o.tech == TechId::Irrigation && !r.known.contains(&TechId::Sailing) {
                    value = value.max(self.tech_value_with(TechId::Sailing, &signals));
                }
                if self.mission_wants_unit_tech(o.tech) {
                    value += MISSION_UNIT_TECH;
                }
                if signals.war_plan && military {
                    value += self.decisions.war_lean;
                }
                if signals.peace_plan && is_growth_tech(o.tech) {
                    value += self.decisions.peace_lean;
                }
                let cost = o.cost.total.max(1);
                let score = value.max(1) * 2000 / cost + self.stable_jitter(o.tech);
                let air_urgent = air_bonus > 0
                    && matches!(
                        o.tech,
                        TechId::AirPower | TechId::JetEngines | TechId::GuidedMissiles
                    );
                Row {
                    tech: o.tech,
                    military_first: signals.urgent
                        && (military
                            || air_urgent
                            || reveals_resource(self.view().rule_experiments, o.tech)),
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
        order
    }

    /// `air_tech` & `air_offense` (bit 1): Air Power, Jet Engines and Guided Missiles while the
    /// air war is live (post-Flight at war, or doubled when a rival has shown aircraft). When
    /// `air_offense & 1 != 0`, also proactively prioritises Flight, Air Power (plus any remaining
    /// Era 4 foundation technologies blocking Air Power once Flight is known), Jet Engines and
    /// Stealth Technology once Oil (or Silicon for Stealth) is held. Post-Flight air bonuses scale
    /// with technology cost above Flight's base cost (520) so Era 6–8 costs do not dilute them
    /// below cheaper Era 4/5 mop-up technologies.
    fn air_tech_bonus(&self, tech: TechId, cost: i32) -> i32 {
        const FLIGHT_BASE_COST: i32 = 520;
        let bonus = self.decisions.air_tech;
        if bonus == 0 || self.difficulty != legatum_core::AiDifficulty::Normal {
            return 0;
        }
        let scale = |val: i32| val * cost.max(FLIGHT_BASE_COST) / FLIGHT_BASE_COST;
        let v = self.view();
        let has_flight = v.research.known.contains(&TechId::Flight);
        let proactive = (self.decisions.air_offense & 1) != 0;
        if proactive {
            let has = |kind| {
                v.stockpiles.iter().any(|s| {
                    s.kind == kind
                        && (s.free() >= legatum_core::industry::SMALL_COST
                            || !s.deposits.is_empty())
                })
            };
            let has_oil = has(legatum_core::SupplyKind::Oil);
            let has_silicon = has(legatum_core::SupplyKind::Silicon);
            // Combustion reveals Oil so it is boosted unconditionally; downstream air techs require
            // saved or deposited Oil (or Silicon for Stealth). Scale AirPower / JetEngines /
            // StealthTechnology with their higher Era 6–8 tech costs so they aren't buried by
            // cheaper skipped Era 4/5 techs under `value * 2000 / cost`.
            let proactive_bonus = match tech {
                TechId::Combustion => bonus * 2,
                TechId::Flight if has_oil => bonus * 2,
                TechId::AirPower if has_oil => {
                    scale(if has_flight { bonus * 3 } else { bonus * 2 })
                }
                TechId::JetEngines if has_oil && (!v.rule_experiments.industry || has_silicon) => {
                    scale(bonus * 2)
                }
                // Industry: Semiconductors stands before Jet Engines.
                TechId::Semiconductors if has_oil && has_flight => scale(bonus * 2),
                TechId::StealthTechnology if has_silicon => scale(bonus * 2),
                // Once Flight + Oil are held, clear remaining Era 4 foundation techs blocking
                // AirPower ahead of optional Era 5 detours.
                _ if has_oil
                    && has_flight
                    && !v.research.known.contains(&TechId::AirPower)
                    && legatum_core::eras::foundation_era(TechId::AirPower)
                        .is_some_and(|era| legatum_core::eras::era_of_tech(tech) <= era) =>
                {
                    bonus * 2
                }
                _ => 0,
            };
            if proactive_bonus > 0 {
                return proactive_bonus;
            }
        }
        if !matches!(
            tech,
            TechId::AirPower | TechId::JetEngines | TechId::GuidedMissiles
        ) {
            return 0;
        }
        let rival = |p: legatum_core::PlayerId| {
            !p.is_barbarian() && !v.same_team(v.me, p) && !v.allied(v.me, p)
        };
        let evidence = v.air_sightings.iter().any(|a| rival(a.owner))
            || v.air_contacts.iter().any(|a| rival(a.owner));
        let at_war = v
            .players
            .iter()
            .any(|p| p.alive && rival(p.id) && v.at_war(v.me, p.id));
        if evidence {
            scale(2 * bonus).max(4 * bonus)
        } else if at_war && has_flight {
            scale(bonus)
        } else {
            0
        }
    }

    /// The tech's own value, scaled by the committed strategy's research weight.
    pub fn tech_value(&self, tech: TechId) -> i32 {
        self.tech_value_with(tech, &self.research_signals())
    }

    /// What the works already on deposits would gain from `tech` ([`resources::faster_digging`]).
    fn faster_digging_value(&self, tech: TechId) -> i32 {
        use legatum_core::resources;
        let v = self.view();
        if !v.rule_experiments.industry {
            return 0;
        }
        let double = self.faction == Faction::Germany
            && self.rule_on(legatum_core::experiments::FactionRule::GermanyDoubleSupply);
        let gain: i32 = (v.stockpiles.iter())
            .filter_map(|s| Some((s, s.kind.as_resource()?)))
            .filter(|(_, r)| resources::faster_digging(*r).contains(&tech))
            .map(|(s, r)| {
                let working = s.deposits.iter().filter(|d| d.supply > 0).count() as i32;
                crate::supply_value::own_gain(v, r, working * if double { 2 } else { 1 })
            })
            .sum();
        gain.min(140)
    }

    /// One-time value of the reserves `tech` adds to owned deposits — including empty ones
    /// ([`resources::replenish_resources`]). Valued as a one-time amount rather than per-turn
    /// income: ore dug within the horizon counts in full, reserves beyond it at a quarter.
    fn replenish_deposits_value(&self, tech: TechId) -> i32 {
        use legatum_core::resources;
        let v = self.view();
        if !v.rule_experiments.industry {
            return 0;
        }
        let affected = resources::replenish_resources(tech);
        if affected.is_empty() {
            return 0;
        }
        let double = self.faction == Faction::Germany
            && self.rule_on(legatum_core::experiments::FactionRule::GermanyDoubleSupply);
        let mult = if double { 2 } else { 1 };
        let mut after_techs: legatum_core::kind_set::KindSet<TechId> =
            v.research.known.iter().copied().collect();
        after_techs.insert(tech);
        let gain: i32 = affected
            .iter()
            .map(|&r| {
                let rate = resources::dig_rate(v.rule_experiments, &after_techs, r, true);
                let horizon_cap = rate * crate::supply_value::REPLENISH_HORIZON;
                let effective: i32 = v
                    .tiles
                    .iter()
                    .filter(|t| t.owner == Some(v.me))
                    .filter_map(|t| {
                        if t.resource == Some(r) {
                            Some(t.ground.map_or(0, |g| g.left))
                        } else if t.resource.is_none() && t.emptied == Some(r) {
                            Some(0)
                        } else {
                            None
                        }
                    })
                    .map(|left| {
                        let near = (left + resources::REPLENISH_AMOUNT).min(horizon_cap)
                            - left.min(horizon_cap);
                        let far = resources::REPLENISH_AMOUNT - near;
                        (near + far / 4) * mult
                    })
                    .sum();
                crate::supply_value::own_lump_gain(v, r, effective)
            })
            .sum();
        gain.min(140)
    }

    fn mongol_iron_push(&self) -> bool {
        let known = &self.view().research.known;
        self.mongol_horde()
            && (!known.contains(&TechId::IronWorking) || !known.contains(&TechId::Horsemanship))
    }

    fn tech_value_with(&self, tech: TechId, s: &Signals) -> i32 {
        let expedition = if self.view().rule_experiments.colonies
            && matches!(tech, TechId::Sailing | legatum_core::colonies::OCEAN_TECH)
        {
            40
        } else {
            0
        };
        (self.tech_base_value(tech, s) + expedition)
            * self.strategy.map_or(100, |st| st.research_weight(tech))
            / 100
            * (100 + self.era_entry_bonus(tech))
            / 100
    }

    /// A technology of a later era than our public one enters that era, which can begin the next
    /// Age.
    fn era_entry_bonus(&self, tech: TechId) -> i32 {
        let v = self.view();
        let mine = v.players.iter().find(|p| p.id == v.me).map_or(1, |p| p.era);
        if legatum_core::data::era_index(tech) > mine {
            self.decisions.era_entry_percent
        } else {
            0
        }
    }

    /// Fixed per technology and seat, so a re-evaluation never flips equal technologies.
    fn stable_jitter(&self, tech: TechId) -> i32 {
        // Keep existing jitter keys when inserting technologies into earlier eras: these take the
        // next free key, in the order they were added, and the rest count without them.
        const INSERTED: [TechId; 8] = [
            TechId::Sailing,
            TechId::Refrigeration,
            TechId::PikeAndShot,
            TechId::ScientificMethod,
            TechId::Automobile,
            TechId::Penicillin,
            TechId::Semiconductors,
            TechId::Mining,
        ];
        let key = match INSERTED.iter().position(|t| *t == tech) {
            Some(i) => 49 + i as u64,
            None => tech as u64 - INSERTED.iter().filter(|t| **t < tech).count() as u64,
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
        let mine = v.research.era;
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
            broke: !self.no_gold() && v.economy.gold_per_turn.total <= 0,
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
            | TechId::Mining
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
        if reveals_resource(self.view().rule_experiments, tech) {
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
            TechId::Masonry
                if matches!(self.faction, Faction::Rome | Faction::Germany)
                    && self.normal_defense()
                    && self.ctx.own_cities.len() == 1
                    && self.view().turn <= 25
                    && self.ctx.capital().is_some_and(|cap| {
                        let v = self.view();
                        !cap.walls
                            && (self
                                .ctx
                                .threat_units
                                .iter()
                                .chain(self.ctx.peace_armies.iter())
                                .any(|e| {
                                    e.military
                                        && !e.owner.is_barbarian()
                                        && !v.same_team(v.me, e.owner)
                                        && !v.allied(v.me, e.owner)
                                        && v.faction_of(e.owner) == Faction::Sparta
                                        && e.pos.distance(cap.pos) <= 8
                                })
                                || v.cities.iter().any(|ec| {
                                    !ec.owner.is_barbarian()
                                        && !v.same_team(v.me, ec.owner)
                                        && !v.allied(v.me, ec.owner)
                                        && v.faction_of(ec.owner) == Faction::Sparta
                                        && ec.pos.distance(cap.pos) <= 10
                                }))
                    }) =>
            {
                300
            }
            // Iron Working needs both.
            TechId::BronzeWorking | TechId::Mining => {
                (if tech == TechId::BronzeWorking {
                    d.bronze_bias
                } else {
                    0
                }) + if self.mongol_iron_push() {
                    260
                } else if self.faction == Faction::Rome
                    && self.normal_defense()
                    && !self.view().research.known.contains(&TechId::IronWorking)
                {
                    450
                } else {
                    0
                }
            }
            TechId::IronWorking if self.faction == Faction::Rome && self.normal_defense() => 450,
            TechId::IronWorking if self.faction == Faction::Germany && self.normal_defense() => 200,
            TechId::Mathematics
                if self.faction == Faction::Rome
                    && self.normal_defense()
                    && self.view().research.known.contains(&TechId::IronWorking)
                    && self.has_reachable_enemy_city() =>
            {
                if d.rome_siege_prereq_push > 0 {
                    350
                } else {
                    180
                }
            }
            TechId::Engineering
                if self.faction == Faction::Rome
                    && self.normal_defense()
                    && self.view().research.known.contains(&TechId::Mathematics)
                    && self.has_reachable_enemy_city() =>
            {
                if d.rome_siege_prereq_push > 0 {
                    250
                } else {
                    120
                }
            }
            TechId::Machinery
                if self.faction == Faction::Rome
                    && self.normal_defense()
                    && self.view().research.known.contains(&TechId::Engineering)
                    && self.has_reachable_enemy_city() =>
            {
                if d.rome_siege_prereq_push > 0 {
                    300
                } else {
                    150
                }
            }
            TechId::Writing
                if self.faction == Faction::Rome
                    && self.normal_defense()
                    && d.rome_siege_prereq_push > 0
                    && self.view().research.known.contains(&TechId::IronWorking)
                    && !self.view().research.known.contains(&TechId::Mathematics)
                    && self.has_reachable_enemy_city() =>
            {
                350
            }
            TechId::Masonry
                if self.faction == Faction::Rome
                    && self.normal_defense()
                    && d.rome_siege_prereq_push > 0
                    && self.view().research.known.contains(&TechId::Mathematics)
                    && !self.view().research.known.contains(&TechId::Engineering)
                    && self.has_reachable_enemy_city() =>
            {
                200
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
            TechId::Education | TechId::PrintingPress | TechId::Electronics | TechId::Flight
                if self.difficulty == legatum_core::AiDifficulty::Normal
                    && (!self.mongol_horde() || !self.mongol_iron_push()) =>
            {
                120
            }
            TechId::MilitaryScience
                if self.faction == Faction::Russia
                    && self.normal_defense()
                    && self.view().research.known.contains(&TechId::Feudalism) =>
            {
                120
            }
            _ => 0,
        };
        let work_priority = if self
            .work_plan()
            .is_some_and(|p| p.research.contains(&tech) && p.turns <= self.turns_remaining())
        {
            350
        } else {
            0
        };
        // The opening foundation (food, production, a Library) before the rest of the Ancient
        // era, for an empire that follows no committed strategy.
        let foundation = if self.strategy.is_none()
            && self
                .view()
                .research
                .known
                .iter()
                .filter(|t| legatum_core::eras::in_tree(self.view().rule_experiments, **t))
                .count()
                < 6
            && matches!(
                tech,
                TechId::Irrigation | TechId::BronzeWorking | TechId::Writing
            ) {
            FOUNDATION_VALUE
        } else {
            0
        };
        faction_priority
            + foundation
            + self.goal_tech_priority(tech)
            + work_priority
            + self.reveal_tech_value(tech)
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
                TechId::Writing => 30 + k.science * 3 / 4 + if slow_science { 100 } else { 0 },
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
                        + if self.faction == Faction::Byzantium
                            && self.difficulty == legatum_core::AiDifficulty::Normal
                        {
                            40
                        } else {
                            0
                        }
                }
                TechId::Mining | TechId::IronWorking => {
                    // The first chance to see Iron, and the way to use it. Price that when our
                    // cities and army are ready to use Iron.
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
                        + if self.faction == Faction::Rome {
                            200
                        } else {
                            0
                        }
                }
                TechId::CodeOfLaws => {
                    40 + k.expansion + k.economy / 4 + k.science / 4 + self.decisions.law_tech_bonus
                }
                TechId::Philosophy => {
                    // The Great Library is a wonder a mission can ask for.
                    20 + k.science / 2 + self.ctx.own_cities.len() as i32 * 12
                }
                TechId::Feudalism => {
                    20 + k.military / 2
                        + k.aggression / 2
                        + if threatened { 100 } else { 0 }
                        + if arms_race { 100 } else { 0 }
                }
                // The Cataphract and +1 Production per Pasture.
                TechId::Horsemanship => {
                    20 + k.military / 2
                        + k.economy / 6
                        + if arms_race { 90 } else { 0 }
                        + if self.mongol_iron_push() { 350 } else { 0 }
                }
                // Crossbowman, Siege to Walls II and Lumber Mills.
                TechId::Machinery => {
                    100 + k.military + k.economy / 4 + if arms_race { 120 } else { 0 }
                }
                // The Grand Canal and +1 Production per Workshop family.
                TechId::Guilds => 60 + k.economy / 2 + self.ctx.own_cities.len() as i32 * 8,
                TechId::Chivalry => {
                    20 + k.military / 2 + if arms_race || threatened { 90 } else { 0 }
                }
                TechId::Education => 80 + k.science * 2,
                TechId::PrintingPress => 80 + k.science * 2 + k.economy / 2,
                TechId::ScientificMethod => 60 + k.science * 2,
                TechId::CropRotation => {
                    70 + k.economy + 60 * stalled_growth.min(3) + self.decisions.crop_tech_bonus
                }
                // Industry opens Munitions Works with Gunpowder and its users with Pike and Shot.
                TechId::Gunpowder | TechId::PikeAndShot => {
                    60 + k.military + if arms_race { 120 } else { 0 }
                }
                TechId::MilitaryEngineering => {
                    20 + k.military / 2 + if threatened { 120 } else { 0 }
                }
                TechId::Banking => {
                    // Commerce has its own paid Great Work finish (the Grand Bazaar).
                    80 + k.economy + if broke { 120 } else { 0 }
                }
                TechId::Industrialization => {
                    100 + k.economy + k.military / 2 + self.decisions.industry_tech_bonus
                }
                // The Suez Canal, +1 Production from Mines on a resource, faster digging and replenishment.
                TechId::SteamPower => {
                    35 + k.economy / 2
                        + self.ctx.own_cities.len() as i32 * 6
                        + self.faster_digging_value(tech)
                        + self.replenish_deposits_value(tech)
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
                TechId::AssemblyLine => 45 + k.economy + self.ctx.own_cities.len() as i32 * 8,
                TechId::Combustion => 45 + k.military / 2 + k.economy / 2,
                // The Stock Exchange, the Gold line's third building.
                // The Stock Exchange, +1 Science per University family, faster digging and replenishment.
                TechId::Electricity => {
                    80 + k.economy
                        + k.science / 2
                        + if broke { 120 } else { 0 }
                        + self.faster_digging_value(tech)
                        + self.replenish_deposits_value(tech)
                }
                // The Research Lab.
                TechId::Electronics => 100 + k.economy + k.science,
                TechId::Refrigeration => 35 + k.economy / 2 + 20 * stalled_growth.min(3),
                // The Supermarket, the Food line's third building.
                TechId::GreenRevolution => 70 + k.economy + 60 * stalled_growth.min(3),
                TechId::Semiconductors => 40 + k.economy / 2 + k.science / 2,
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
                TechId::Metallurgy => {
                    20 + k.military / 2
                        + if arms_race { 60 } else { 0 }
                        + self.replenish_deposits_value(tech)
                }
                // Unit lineages that arrive with the units update: wanted for the army.
                TechId::ReplaceableParts
                | TechId::Rifling
                | TechId::Cannonry
                | TechId::Automobile
                | TechId::Steel
                | TechId::Flight
                | TechId::Penicillin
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
                && let Some(r) = self.ctx.land_region_of(i)
            {
                own_regions.insert(r);
            }
        }
        if own_regions.is_empty() {
            for u in &v.units {
                if u.owner == v.me
                    && let Some(i) = v.index(u.pos)
                    && let Some(r) = self.ctx.land_region_of(i)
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
                    .and_then(|ni| self.ctx.land_region_of(ni))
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
                } else if let Some(r) = self.ctx.land_region_of(ni)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
    use crate::{Brain, Knobs, ScriptedBrain};
    use legatum_core::eras;
    use legatum_core::{Faction, PlayerView, UnitKind};

    fn planner(view: &PlayerView) -> Planner<'_> {
        Planner::new(
            view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        )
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
    fn industry_reveals_iron_with_mining_and_coal_with_iron_working() {
        let mut rules = legatum_core::experiments::RuleExperiments::default();
        for industry in [false, true] {
            rules.industry = industry;
            assert_eq!(reveals_resource(rules, TechId::Mining), industry);
            assert!(reveals_resource(rules, TechId::IronWorking));
            assert!(!reveals_resource(rules, TechId::Machinery));
            assert!(reveals_resource(rules, TechId::Gunpowder));
            assert_eq!(
                reveals_resource(rules, TechId::Industrialization),
                !industry
            );
        }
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
        // that reveals the era's resource: units need the deposits.
        let first_tier =
            |t: &TechId| is_military_tech(*t) || reveals_resource(p.view().rule_experiments, *t);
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

    /// Every technology known at Peace, with `chips` Microchips and a step worth `gain` Production.
    fn finished_view(chips: i32, gain: i32) -> PlayerView {
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&TechId::ALL)
            .city(1, ME, off(5, 5), 3)
            .build();
        view.turn = 200;
        view.turn_limit = None;
        view.diplomacy.legacy = false;
        view.rule_experiments.industry = true;
        view.economy.science_per_turn.total = 300;
        view.stockpiles = vec![crate::fixture::stockpile(
            legatum_core::SupplyKind::Microchips,
            chips,
            0,
        )]
        .into();
        view.research.again = Some(legatum_core::recursive_ai::AgainView {
            percent: 10,
            cost: 1510,
            microchips: 30,
            under_way: false,
            blocker: None,
            gain,
            turns: Some(6),
        });
        view
    }

    fn repeats(view: &PlayerView) -> bool {
        let mut p = planner(view);
        p.plan_research();
        p.orders.contains(&Order::SetResearch {
            tech: TechId::RecursiveAi,
        })
    }

    #[test]
    fn recursive_ai_is_repeated_only_when_it_pays_and_chips_for_a_weapon_are_left() {
        // Six turns without 150 converted Science, repaid at 30 Production a turn: 36 turns.
        assert!(repeats(&finished_view(60, 30)));
        assert!(!repeats(&finished_view(59, 30)));
        assert!(!repeats(&finished_view(60, 9)));
        assert!(!repeats(&finished_view(60, 0)));
        // The older fixtures' empires are all at War.
        let mut war = finished_view(60, 30);
        war.diplomacy.legacy = true;
        assert!(!repeats(&war));
        let mut late = finished_view(60, 30);
        late.turn = 265;
        assert!(!repeats(&late));
        let mut ending = finished_view(60, 30);
        ending.turn_limit = Some(220);
        assert!(!repeats(&ending));
        let mut under_way = finished_view(60, 30);
        under_way.research.again.as_mut().unwrap().under_way = true;
        assert!(!repeats(&under_way));
        let mut blocked = finished_view(60, 30);
        blocked.research.again.as_mut().unwrap().blocker = Some("Needs 30 Microchips".into());
        assert!(!repeats(&blocked));
        let mut older = finished_view(60, 30);
        older.research.again = None;
        assert!(!repeats(&older));
    }

    /// Food and Production come from each city's own Science, halved and rounded down city by city.
    #[test]
    fn a_repeat_counts_the_science_each_city_really_converts() {
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&TechId::ALL)
            .city(1, ME, off(5, 5), 3)
            .city(2, ME, off(5, 9), 3)
            .city(3, ME, off(5, 13), 3)
            .build();
        let finished = finished_view(60, 1);
        view.diplomacy.legacy = false;
        view.rule_experiments = finished.rule_experiments;
        view.stockpiles = finished.stockpiles.clone();
        view.research.again = finished.research.again.clone();
        view.turn_limit = None;
        view.economy.gold_per_turn.total = 50;
        view.economy.science_per_turn.total = 9;
        view.economy.science_per_turn.parts =
            view.cities.iter().map(|c| (c.name.clone(), 3)).collect();
        // Three cities turn 3 Science into 1 each: 3 a turn, not half of 9. Six turns without it
        // are repaid 18 turns after the step is done.
        assert_eq!(
            planner(&view).planned_conversion(),
            (ScienceConversion::Production, 3)
        );
        view.turn = legatum_core::data::EXPECTED_GAME_TURNS - 24;
        assert!(repeats(&view));
        view.turn += 1;
        assert!(!repeats(&view));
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
    fn sailing_value_prioritizes_coast_bridge_over_landlocked() {
        // Landlocked city on pure Grassland -> minimal Sailing value.
        let inland = ViewBuilder::new(12, 8).city(1, ME, off(3, 3), 3).build();
        let p_inland = planner(&inland);
        let inland_val = p_inland.sailing_value();

        // Coastal city separated by a Coast channel (col 5) from another landmass (cols 6..11).
        let coast = || {
            let mut b = ViewBuilder::new(12, 8).city(1, ME, off(4, 3), 3);
            for r in 0..8 {
                b = b.terrain(off(5, r), legatum_core::Terrain::Coast);
            }
            b
        };
        let irrigated = coast().known_techs(&[TechId::Irrigation]).build();
        let coastal = coast().build();
        let p_coastal = planner(&coastal);
        let coastal_val = p_coastal.sailing_value();
        // When the crossing outweighs the usual economic and science openings,
        // the planner should go straight through Irrigation to Sailing.
        let first = |view: &PlayerView| {
            let mut p = planner(view);
            p.decisions.research_economy_percent = 40;
            p.decisions.research_science_percent = 40;
            p.decisions.bronze_bias = 100;
            p.research_order()[0]
        };
        assert_eq!(first(&coastal), TechId::Irrigation);
        assert_eq!(first(&irrigated), TechId::Sailing);
        assert_ne!(first(&inland), TechId::Irrigation);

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

    #[test]
    fn normal_mongols_skips_masonry_under_threat_and_pushes_horsemanship_after_iron_working() {
        use legatum_core::AiDifficulty::{Easy, Normal};
        let mk = |f: Faction, known: &[TechId], diff| {
            let mut v = ViewBuilder::new(24, 16)
                .faction(f)
                .known_techs(known)
                .city(1, ME, off(4, 6), 3)
                .unit(9, ENEMY, UnitKind::Spearman, off(7, 6))
                .build();
            v.diplomacy.legacy = true;
            let mut p = Planner::new(&v, Knobs::for_faction(f), f, 1);
            p.difficulty = diff;
            p.decisions = crate::AiParams::default().decisions_for(f, diff);
            (p.research_order()[0], p.mongol_iron_push())
        };
        let bw_iw = [TechId::BronzeWorking, TechId::IronWorking];
        assert_eq!(
            mk(Faction::Mongols, &[], Normal),
            (TechId::BronzeWorking, true)
        );
        assert_eq!(mk(Faction::Athens, &[], Normal).0, TechId::Masonry);
        assert_eq!(
            mk(Faction::Mongols, &bw_iw, Normal),
            (TechId::Horsemanship, true)
        );
        assert!(!mk(Faction::Mongols, &bw_iw, Easy).1);
    }

    fn normal_oil_view(known: &[TechId], with_oil: bool, threatened: bool) -> PlayerView {
        let mut b = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .known_techs(known)
            .city(1, ME, off(5, 5), 6)
            .city(2, ME, off(10, 5), 5);
        if threatened {
            b = b
                .city(3, ENEMY, off(18, 5), 5)
                .unit(20, ENEMY, UnitKind::Infantry, off(7, 5))
                .unit(21, ENEMY, UnitKind::Infantry, off(7, 6));
        }
        let mut v = b.build();
        v.turn_limit = None;
        if with_oil {
            v.stockpiles.push(crate::fixture::stockpile(
                legatum_core::SupplyKind::Oil,
                20,
                2,
            ));
        }
        v
    }

    #[test]
    fn normal_ai_with_flight_and_oil_ranks_air_power_ahead_of_era5_mopup() {
        use legatum_core::AiDifficulty::Normal;
        // All Era 0..=4 techs known + Combustion + Flight; Era 5 mop-up techs (ReplaceableParts,
        // Steel, Electricity) and Era 6 AirPower are all available simultaneously.
        let mut known: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) <= 4)
            .collect();
        known.push(TechId::Combustion);
        known.push(TechId::Flight);

        for threatened in [false, true] {
            let v = normal_oil_view(&known, true, threatened);
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 7);
            p.difficulty = Normal;
            p.decisions = crate::AiParams::default().decisions_for(Faction::India, Normal);
            let order = p.research_order();
            assert_eq!(
                order.first().copied(),
                Some(TechId::AirPower),
                "Normal AI with Flight + Oil (threatened={threatened}) should rank AirPower first ahead of Era 5 mop-up: {order:?}"
            );
        }

        // Without Oil (and not at air war), Normal AI does not force AirPower to the front.
        let no_oil = normal_oil_view(&known, false, false);
        let mut p_no_oil = Planner::new(
            &no_oil,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );
        p_no_oil.difficulty = Normal;
        p_no_oil.decisions = crate::AiParams::default().decisions_for(Faction::India, Normal);
        p_no_oil.decisions.air_tech = 0;
        assert_ne!(
            p_no_oil.research_order().first().copied(),
            Some(TechId::AirPower),
            "without Oil, proactive AirPower bonus must stay inactive"
        );
    }

    #[test]
    fn normal_ai_with_flight_and_oil_clears_era4_foundations_before_era5_detours() {
        use legatum_core::AiDifficulty::Normal;
        // Era 0..=3 complete, Era 4 missing SteamPower + Railways, plus Combustion + Flight known.
        // AirPower is blocked by the Era 4 foundation while Era 5 Steel/Electricity are available.
        let mut known: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| {
                eras::era_of_tech(*t) <= 4 && !matches!(t, TechId::SteamPower | TechId::Railways)
            })
            .collect();
        known.push(TechId::Combustion);
        known.push(TechId::Flight);

        let v = normal_oil_view(&known, true, false);
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 7);
        p.difficulty = Normal;
        p.decisions = crate::AiParams::default().decisions_for(Faction::India, Normal);
        let order = p.research_order();
        assert_eq!(
            order.first().copied(),
            Some(TechId::SteamPower),
            "Normal AI with Flight + Oil should clear Era 4 foundation (SteamPower) before Era 5 detours: {order:?}"
        );
    }

    #[test]
    fn normal_inca_receives_education_science_line_bonus_while_easy_unchanged() {
        use legatum_core::AiDifficulty::{Easy, Normal};

        let known: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) <= 1)
            .collect();
        let v = ViewBuilder::new(20, 14)
            .faction(Faction::Inca)
            .known_techs(&known)
            .city(1, ME, off(5, 5), 4)
            .build();

        let mut normal = Planner::new(&v, Knobs::for_faction(Faction::Inca), Faction::Inca, 7);
        normal.difficulty = Normal;

        let mut easy = Planner::new(&v, Knobs::for_faction(Faction::Inca), Faction::Inca, 7);
        easy.difficulty = Easy;

        let signals = normal.research_signals();
        for tech in [
            TechId::Education,
            TechId::PrintingPress,
            TechId::Electronics,
        ] {
            assert_eq!(
                normal.tech_base_value(tech, &signals) - easy.tech_base_value(tech, &signals),
                120,
                "Normal Inca should add +120 science-line priority to {tech:?} over Easy"
            );
        }
    }

    #[test]
    fn normal_athens_receives_education_to_flight_bonus_while_easy_unchanged() {
        use legatum_core::AiDifficulty::{Easy, Normal};

        let known: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) <= 3)
            .collect();
        let v = ViewBuilder::new(20, 14)
            .faction(Faction::Athens)
            .known_techs(&known)
            .city(1, ME, off(5, 5), 4)
            .build();

        let mut normal = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        normal.difficulty = Normal;
        normal.decisions = crate::DecisionParams::default();

        let mut easy = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        easy.difficulty = Easy;
        easy.decisions = normal.decisions;

        let signals = normal.research_signals();
        for tech in [
            TechId::Education,
            TechId::PrintingPress,
            TechId::Electronics,
            TechId::Flight,
        ] {
            assert_eq!(
                normal.tech_base_value(tech, &signals) - easy.tech_base_value(tech, &signals),
                120,
                "Normal Athens should add +120 science/air-line priority to {tech:?} over Easy"
            );
        }
    }

    #[test]
    fn replenish_deposits_adds_value_for_owned_and_emptied_deposits_in_industry() {
        let known: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) <= 2)
            .collect();
        let make = |industry: bool, emptied_iron: bool, emptied_coal: bool| {
            let mut v = ViewBuilder::new(16, 12)
                .faction(Faction::India)
                .known_techs(&known)
                .city(1, ME, off(5, 5), 6)
                .build();
            v.rule_experiments.industry = industry;
            if industry {
                v.industry = Some(legatum_core::industry::IndustryView {
                    forge_cities: vec![legatum_core::CityId(1)],
                    ..Default::default()
                });
            }
            for kind in [
                legatum_core::SupplyKind::Iron,
                legatum_core::SupplyKind::Coal,
                legatum_core::SupplyKind::Steel,
            ] {
                v.stockpiles.push(crate::fixture::stockpile(kind, 0, 0));
            }
            if emptied_iron {
                let i = v.index(off(6, 5)).unwrap();
                v.tiles[i].owner = Some(ME);
                v.tiles[i].emptied = Some(legatum_core::resources::Resource::Iron);
            }
            if emptied_coal {
                let i = v.index(off(5, 6)).unwrap();
                v.tiles[i].owner = Some(ME);
                v.tiles[i].emptied = Some(legatum_core::resources::Resource::Coal);
            }
            v
        };

        let none = make(true, false, false);
        let iron = make(true, true, false);
        let coal = make(true, false, true);
        let non_ind = make(false, true, true);

        let p_none = Planner::new(&none, Knobs::for_faction(Faction::India), Faction::India, 7);
        let p_iron = Planner::new(&iron, Knobs::for_faction(Faction::India), Faction::India, 7);
        let p_coal = Planner::new(&coal, Knobs::for_faction(Faction::India), Faction::India, 7);
        let p_non = Planner::new(
            &non_ind,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );

        assert_eq!(p_none.replenish_deposits_value(TechId::Metallurgy), 0);
        assert!(
            p_iron.replenish_deposits_value(TechId::Metallurgy) > 0,
            "emptied Iron deposit must raise Metallurgy value"
        );
        assert!(
            p_iron.tech_value(TechId::Metallurgy) > p_none.tech_value(TechId::Metallurgy),
            "Metallurgy tech_value should rise with an emptied Iron deposit"
        );
        assert!(
            p_coal.replenish_deposits_value(TechId::SteamPower) > 0,
            "emptied Coal deposit must raise Steam Power value"
        );
        assert!(
            p_coal.replenish_deposits_value(TechId::Electricity) > 0,
            "emptied Coal deposit must raise Electricity value"
        );
        assert_eq!(
            p_coal.replenish_deposits_value(TechId::Metallurgy),
            0,
            "Metallurgy does not replenish Coal"
        );
        assert_eq!(
            p_non.replenish_deposits_value(TechId::Metallurgy),
            0,
            "non-Industry mode gets no replenishment value"
        );
        assert_eq!(
            p_non.replenish_deposits_value(TechId::SteamPower),
            0,
            "non-Industry mode gets no replenishment value"
        );
    }
}
