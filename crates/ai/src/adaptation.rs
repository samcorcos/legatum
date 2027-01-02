//! View-derived strategic adjustments for the scripted planner.
use crate::opponents::StrategySwitch;
use crate::scripted::{Planner, ScriptedBrain};
use legatum_core::kind_set::KindSet;
use legatum_core::view::CityView;
use legatum_core::{Faction, Hex, PlayerView, UnitKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Adaptation {
    #[default]
    Balanced,
    Expand,
    DefendedExpand,
}

impl Adaptation {
    fn name(self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::Expand => "expand",
            Self::DefendedExpand => "defended_expansion",
        }
    }
}

pub(crate) fn early(v: &PlayerView) -> bool {
    v.turn < 120
}

/// Minimum turns to hold `DefendedExpand` (and suppress transient patrol re-entry after
/// leaving it) so border patrols on the 5-turn assessment cadence do not thrash
/// `balanced <-> defended_expansion`.
const DEFENDED_DWELL_TURNS: u32 = 15;

impl ScriptedBrain {
    pub(crate) fn assess_opponents(&mut self, v: &PlayerView) {
        self.opponents.update(v);
        let threat = self.opponents.threatening_neighbor();
        let known_targets = self.opponents.rivals.values().any(|r| !r.cities.is_empty());
        let no_targets = known_targets && !self.opponents.has_viable_target(early(v));
        let spear_strength = legatum_core::data::unit_stats(UnitKind::Spearman).strength;
        let dwell_elapsed = v.turn.saturating_sub(self.adaptation_turn) >= DEFENDED_DWELL_TURNS;
        let (next, rival, reason) = if no_targets
            && (self.knobs.aggression >= 60 || self.strategy == Some(crate::Strategy::Rush))
        {
            // Walls and garrisons still respond locally to danger while the offensive
            // production budget pivots; a threatening Celts must not keep a rush alive.
            (
                Adaptation::Expand,
                self.opponents.rivals.keys().next().copied(),
                "no_viable_targets",
            )
        } else if let Some(r) = threat {
            // Suppress transient patrol blips right after leaving DefendedExpand, while still
            // reacting immediately to rush-capable neighbors, declared wars, or massed forces.
            let strong_threat =
                r.rush_capable || r.declared_wars > 0 || r.border_strength >= 2 * spear_strength;
            if self.adaptation == Adaptation::Balanced
                && self.adaptation_turn > 0
                && !dwell_elapsed
                && !strong_threat
            {
                (
                    Adaptation::Balanced,
                    None,
                    "targets_or_border_conditions_changed",
                )
            } else {
                (
                    Adaptation::DefendedExpand,
                    Some(r.id),
                    "aggressive_neighbor",
                )
            }
        } else if self.adaptation == Adaptation::DefendedExpand && !dwell_elapsed {
            // Minimum dwell window before returning to Balanced so transient border patrols on
            // the 5-turn assessment cadence do not thrash `balanced <-> defended_expansion`.
            (Adaptation::DefendedExpand, None, "aggressive_neighbor")
        } else {
            (
                Adaptation::Balanced,
                None,
                "targets_or_border_conditions_changed",
            )
        };
        if next != self.adaptation {
            self.strategy_switches.push(StrategySwitch {
                turn: v.turn,
                player: v.me,
                rival,
                from: self.adaptation.name().into(),
                to: next.name().into(),
                reason: reason.into(),
            });
            self.adaptation = next;
            self.adaptation_turn = v.turn;
        }
    }

    pub(crate) fn adapted_knobs(&self) -> crate::Knobs {
        let mut k = self.knobs;
        match self.adaptation {
            Adaptation::Balanced => {}
            Adaptation::Expand => {
                k.expansion = k.expansion.max(70);
                k.aggression = k.aggression.min(25);
                k.economy = k.economy.max(60);
            }
            Adaptation::DefendedExpand => {
                k.military = k.military.max(65);
            }
        }
        k
    }
}

impl Planner<'_> {
    /// Restrict anticipatory spending to exposed cities, preserving interior expansion.
    /// Walls and a ranged garrison answer observed aggression (an army massing or a war
    /// declared). Normal also reads the faction (user, 2026-10-06, Civ 6's "Babylon next door
    /// means walls and archers now"): a rush-capable neighbour by its public rules (more
    /// moves, cheaper strength, or infantry that ignore wounds) counts before it attacks.
    pub(crate) fn assessed_border_threat(&self, pos: Hex) -> bool {
        let prior = self.normal_defense();
        if self.rush_walls_threat(pos) {
            return true;
        }
        self.opponents.is_some_and(|model| {
            model.rivals.values().any(|r| {
                (r.observed_aggression() || prior && r.aggressive_neighbor())
                    && (r.cities.iter().any(|c| c.pos.distance(pos) <= 10)
                        || self
                            .view()
                            .units
                            .iter()
                            .any(|u| u.owner == r.id && u.military && u.pos.distance(pos) <= 6))
            })
        })
    }

    /// Normal, before any contact: a likely rusher among the empires we have not met
    /// (`rush_prior_percent`), or a rush-capable rival (public faction rules) we have met and
    /// haven't yet placed beyond striking range, makes the capital a border city, so
    /// the Walls tech, a shooter and Walls come before the second Settler (playtest proxy:
    /// a Mongols conqueror declared on turns 12-35 and Normal's first Walls came on 34-59).
    /// Once its cities are known, only our cities within 12 of them stay on the list.
    pub(crate) fn rush_walls_threat(&self, pos: Hex) -> bool {
        if !self.normal_defense() {
            return false;
        }
        let v = self.view();
        // Research item 2: read the rush from public numbers before the border is crossed; and
        // at any time a rival army `army_ratio_walls` percent of ours (playtest 8.4: walls
        // and a shooter when a rival's public army is twice ours).
        let early = v.turn < self.decisions.rush_read_turn as u32;
        let pct = match (
            early,
            self.decisions.army_growth_trigger,
            self.decisions.army_ratio_walls,
        ) {
            (true, a, b) if a > 0 && b > 0 => a.min(b),
            (true, a, _) if a > 0 => a,
            (_, _, b) => b,
        };
        if pct > 0 {
            let army = |p: legatum_core::PlayerId| v.army_of(p);
            let ours = army(v.me);
            if v.players.iter().any(|p| {
                p.alive
                    && !v.same_team(v.me, p.id)
                    && army(p.id) * 100 > ours.max(1) * pct
                    && v.cities.iter().any(|c| {
                        c.owner == p.id && c.pos.distance(pos) <= self.decisions.rival_radius
                    })
            }) {
                return true;
            }
        }
        let capital = self.ctx.capital().is_some_and(|cap| cap.pos == pos);
        // Gene `rush_prior_turn`: through the rush window the capital is guarded in a lobby of
        // any size (AI Sparta took 9% of seats out before turn 50, 98% of them with no Walls;
        // issue 844 review). A small lobby, where every rival is a neighbour, always is.
        let guarded =
            capital && (v.players.len() <= 4 || v.turn < self.decisions.rush_prior_turn as u32);
        // An empire we have not met may be a rusher. We don't know its people, only how likely that is.
        if guarded && crate::opponents::unmet_rusher_percent(v) >= self.decisions.rush_prior_percent
        {
            return true;
        }
        v.players.iter().any(|p| {
            p.alive
                && !p.unmet
                && !v.same_team(v.me, p.id)
                && crate::opponents::rush_capable(p.faction)
                && {
                    let mut known = v.cities.iter().filter(|c| c.owner == p.id).peekable();
                    // Met but unplaced: only the capital is guarded.
                    if known.peek().is_none() {
                        guarded
                    } else {
                        known.any(|c| c.pos.distance(pos) <= self.decisions.rival_radius)
                    }
                }
        })
    }

    pub(crate) fn prepare_border_defense(&mut self) -> bool {
        if self.faction == Faction::Mongols
            || self.view().research.current.is_some()
            || !self
                .ctx
                .own_cities
                .iter()
                .any(|c| !c.walls && self.assessed_border_threat(c.pos))
        {
            return false;
        }
        // Follow the actual unlock prerequisite graph; do not assume Walls are turn-one legal.
        let walls = legatum_core::data::building_stats(legatum_core::BuildingKind::Walls);
        let Some(tech) = walls.requires else {
            return false;
        };
        if self.view().research.known.contains(&tech) {
            return false;
        }
        let mut needed = KindSet::new();
        crate::investment::prerequisites(
            self.view().rule_experiments,
            tech,
            &self.view().research.known,
            &mut needed,
        );
        needed.insert(tech);
        if let Some(opt) = self
            .view()
            .research
            .available
            .iter()
            .find(|o| needed.contains(&o.tech))
        {
            self.orders
                .push(legatum_core::Order::SetResearch { tech: opt.tech });
            return true;
        }
        false
    }

    /// Strategic caution is a preference, not a ban on finishing a won siege.
    pub(crate) fn assessed_campaign_allowed(&self, city: &CityView) -> bool {
        if self
            .opponents
            .and_then(|m| m.rivals.get(&city.owner))
            .is_none()
        {
            return true;
        }
        if city.visible && city.hp <= city.max_hp / 3 {
            return true;
        }
        if early(self.view())
            && city.walls
            && !self.walls_are_a_price()
            && self.campaign_forecast(city, None).is_none()
        {
            return false;
        }
        true
    }

    pub(crate) fn assessed_target_value(&self, city: &CityView) -> i32 {
        let Some(r) = self.opponents.and_then(|m| m.rivals.get(&city.owner)) else {
            return 0;
        };
        let Some(c) = r.cities.iter().find(|c| c.id == city.id) else {
            return 0;
        };
        let soft = i32::from(
            city.visible
                && !city.walls
                && c.garrison_strength.is_some_and(|s| {
                    s <= legatum_core::data::unit_stats(UnitKind::Spearman).strength
                }),
        );
        50 * soft
            + 15 * c.india_links as i32
            + 40 * i32::from(self.recently_captured_by_threat(city))
            - 30 * i32::from(city.walls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
    use crate::{Brain, ScriptedBrain};
    use legatum_core::{AiDifficulty, BuildingKind, Faction, Order, ProductionItem, TechId};

    fn neighbor(faction: Faction, techs: &[TechId]) -> PlayerView {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Athens)
            .known_techs(techs)
            .city(1, ME, off(5, 6), 3)
            .city(2, ENEMY, off(11, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 6))
            .build();
        v.players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .faction = faction;
        v.economy.gold = 0;
        v
    }

    #[test]
    fn easy_ai_walls_against_observed_aggression_not_a_faction_prior() {
        // On Easy, a rush-capable neighbour at peace earns DefendedExpand, not Masonry/Walls.
        let mut brain = ScriptedBrain::new(Faction::Athens, 17, ME);
        let v = neighbor(Faction::Mongols, &[]);
        let orders = brain.orders(&v);
        assert_valid(&v, &orders);
        assert!(!orders.contains(&Order::SetResearch {
            tech: TechId::Masonry
        }));
        assert!(
            brain
                .strategy_switches()
                .iter()
                .any(|s| s.reason == "aggressive_neighbor" && s.rival == Some(ENEMY))
        );
        // Its army massing at our border is observed aggression: Walls' tech, a garrisoned
        // shooter, then Walls.
        let mut brain = ScriptedBrain::new(Faction::Athens, 17, ME);
        let massing = |techs: &[TechId], shooter: bool| {
            let mut b = ViewBuilder {
                view: neighbor(Faction::Mongols, techs),
            }
            .unit(10, ENEMY, UnitKind::Spearman, off(8, 6))
            .unit(11, ENEMY, UnitKind::Spearman, off(8, 7));
            if shooter {
                b = b.unit(12, ME, UnitKind::Archer, off(5, 6));
            }
            b.build()
        };
        let v = massing(&[], false);
        let orders = brain.orders(&v);
        assert_valid(&v, &orders);
        assert!(orders.contains(&Order::SetResearch {
            tech: TechId::Masonry
        }));
        let mut fortified = massing(&[TechId::Masonry], true);
        fortified.turn += 5;
        let orders = brain.orders(&fortified);
        assert_valid(&fortified, &orders);
        assert!(orders.iter().any(|o| matches!(
            o,
            Order::SetProduction {
                item: ProductionItem::Building {
                    building: BuildingKind::Walls
                },
                ..
            }
        )));
        let mut calm = ScriptedBrain::new(Faction::Athens, 17, ME);
        let quiet = neighbor(Faction::Athens, &[TechId::Masonry]);
        assert!(!calm.orders(&quiet).iter().any(|o| matches!(
            o,
            Order::SetProduction {
                item: ProductionItem::Building {
                    building: BuildingKind::Walls
                },
                ..
            }
        )));
    }

    #[test]
    fn scripted_normal_adapts_and_soft_targets_remain_eligible() {
        let mut v = neighbor(Faction::Athens, &[]);
        v.cities[1].walls = true;
        let mut brain =
            ScriptedBrain::with_strategy(Faction::Mongols, 17, ME, crate::Strategy::Rush);
        brain.difficulty = AiDifficulty::Normal;
        brain.orders(&v);
        assert_eq!(brain.adaptation, Adaptation::Expand);
        v.turn += 5;
        v.cities[1].walls = false;
        brain.orders(&v);
        assert_eq!(brain.adaptation, Adaptation::Balanced);
        assert_eq!(brain.strategy_switches().len(), 2);
    }

    #[test]
    fn adaptation_dwell_hysteresis_stops_defended_expansion_thrashing() {
        // Patrol appears and disappears every 5 turns near India's border: dwell hysteresis
        // must prevent rapid balanced <-> defended_expansion oscillation.
        let quiet = neighbor(Faction::Athens, &[]);
        let patrol = ViewBuilder {
            view: quiet.clone(),
        }
        .unit(10, ENEMY, UnitKind::Spearman, off(8, 6))
        .build();
        let mut brain =
            ScriptedBrain::with_difficulty(Faction::India, 17, ME, AiDifficulty::Normal);
        let mut v0 = quiet.clone();
        v0.turn = 10;
        brain.orders(&v0);
        assert_eq!(brain.adaptation, Adaptation::Balanced);

        // Turn 15: patrol arrives -> border_strength_change triggers DefendedExpand.
        let mut v1 = patrol.clone();
        v1.turn = 15;
        brain.orders(&v1);
        assert_eq!(brain.adaptation, Adaptation::DefendedExpand);

        // Turn 20: patrol steps away (only 5 turns elapsed < 15 dwell) -> stays DefendedExpand.
        let mut v2 = quiet.clone();
        v2.turn = 20;
        brain.orders(&v2);
        assert_eq!(
            brain.adaptation,
            Adaptation::DefendedExpand,
            "must dwell in DefendedExpand for at least {DEFENDED_DWELL_TURNS} turns"
        );

        // Turn 25: patrol returns -> still DefendedExpand, still only 1 switch total.
        let mut v3 = patrol.clone();
        v3.turn = 25;
        brain.orders(&v3);
        assert_eq!(brain.adaptation, Adaptation::DefendedExpand);
        assert_eq!(brain.strategy_switches().len(), 1);

        // Turn 30: patrol gone and 15 turns elapsed since turn 15 -> exits to Balanced.
        let mut v4 = quiet.clone();
        v4.turn = 30;
        brain.orders(&v4);
        assert_eq!(brain.adaptation, Adaptation::Balanced);
        assert_eq!(brain.strategy_switches().len(), 2);

        // Turn 35: single weak patrol blip within 15 turns of leaving DefendedExpand does not
        // immediately re-trigger oscillation.
        let mut v5 = patrol.clone();
        v5.turn = 35;
        brain.orders(&v5);
        assert_eq!(
            brain.adaptation,
            Adaptation::Balanced,
            "transient patrol blip within dwell cooldown should not re-flip to DefendedExpand"
        );
        assert_eq!(brain.strategy_switches().len(), 2);
    }

    #[test]
    fn stationary_neighbor_garrison_does_not_pin_defended_expansion_past_dwell() {
        // A single stationary neighbor Spearman sitting within 5 hexes of our border triggers
        // DefendedExpand on arrival (border_strength_change), holds for the 15-turn dwell, and
        // must then return to Balanced once the dwell expires with no further buildup.
        let quiet = neighbor(Faction::Athens, &[]);
        let stationary = ViewBuilder {
            view: quiet.clone(),
        }
        .unit(10, ENEMY, UnitKind::Spearman, off(8, 6))
        .build();
        let mut brain =
            ScriptedBrain::with_difficulty(Faction::India, 17, ME, AiDifficulty::Normal);

        let mut v0 = quiet;
        v0.turn = 10;
        brain.orders(&v0);
        assert_eq!(brain.adaptation, Adaptation::Balanced);

        let mut v1 = stationary.clone();
        v1.turn = 15;
        brain.orders(&v1);
        assert_eq!(brain.adaptation, Adaptation::DefendedExpand);

        // Turn 20 and 25: within 15-turn dwell -> stays DefendedExpand.
        for turn in [20, 25] {
            let mut vt = stationary.clone();
            vt.turn = turn;
            brain.orders(&vt);
            assert_eq!(brain.adaptation, Adaptation::DefendedExpand);
        }

        // Turn 30: 15 turns elapsed, single stationary Spearman (border_strength_change == 0,
        // border_strength < 2 * Spearman) -> must exit DefendedExpand back to Balanced.
        let mut v_exit = stationary;
        v_exit.turn = 30;
        brain.orders(&v_exit);
        assert_eq!(
            brain.adaptation,
            Adaptation::Balanced,
            "single stationary garrison must not pin DefendedExpand after dwell elapses"
        );
    }
}
