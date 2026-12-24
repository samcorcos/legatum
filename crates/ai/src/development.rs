//! Macro commitments derived only from the owner's fogged view. Schedules complement the
//! shared settlement scorer without changing the frozen Proxy policy.

use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{AiDifficulty, BuildingKind, CityFocus, Hex, data, economy};

impl Planner<'_> {
    /// Estimate an initial military build from the known founding ring. Production
    /// focus can select very different workers from the balanced settlement score.
    pub(crate) fn rush_capital_production(&self, pos: Hex, travel: i32) -> i32 {
        let yields = |h| {
            let tile = self.view().tile(h)?;
            Some(
                data::terrain_yields(self.faction, tile.terrain?)
                    + legatum_core::resources::tile_bonus(tile.resource, |tech| {
                        self.view().research.known.contains(&tech)
                    }),
            )
        };
        let center = data::CITY_CENTER_YIELDS + yields(pos).unwrap_or(legatum_core::Yields::ZERO);
        let mut workers: Vec<_> = pos
            .neighbors()
            .into_iter()
            .filter(|h| {
                self.view()
                    .tile(*h)
                    .is_some_and(|t| t.explored && t.owner.is_none_or(|o| o == self.ctx.me))
            })
            .filter_map(|h| yields(h).map(|y| (h, y)))
            .collect();
        workers.sort_by_key(|(h, y)| {
            (
                std::cmp::Reverse(economy::tile_score(*y, CityFocus::Production)),
                *h,
            )
        });
        let mut population = 1;
        let mut food = 0;
        let mut production = 0;
        for _ in travel..40 {
            let y = workers
                .iter()
                .take(population as usize)
                .fold(center, |total, (_, y)| total + *y);
            production += y.production.max(data::CITY_MIN_PRODUCTION);
            food += y.food - data::FOOD_PER_POP * population;
            let growth = data::growth_threshold(population);
            if food >= growth {
                food -= growth;
                population += 1;
            } else if food < 0 {
                population = (population - 1).max(1);
                food = 0;
            }
        }
        production
    }

    /// Hard adds a short-term productivity preference to the shared suitability score.
    /// Only the initial ring can support the first citizens; a rich eventual radius-two
    /// territory does not repay a colony that starts on three production indefinitely.
    pub(crate) fn settlement_productivity(&self, pos: Hex) -> i32 {
        if self.difficulty != AiDifficulty::Hard {
            return 100;
        }
        let Some(center) = self.view().tile(pos).and_then(|t| t.terrain) else {
            return 100;
        };
        let mut workers: Vec<_> = pos
            .neighbors()
            .into_iter()
            .filter_map(|h| self.view().tile(h).map(|t| (h, t)))
            .filter(|(_, t)| t.explored && t.owner.is_none_or(|owner| owner == self.ctx.me))
            .filter_map(|(h, t)| {
                t.terrain
                    .map(|terrain| (h, data::terrain_yields(self.faction, terrain)))
            })
            .collect();
        if self.faction == legatum_core::Faction::Egypt && self.view().rule_experiments.egypt_nile()
        {
            // Egypt on the Nile converts all Production to 0 and builds 1:1 with surplus Food
            // (boosted by `egypt_nile_food_percent`). Score ring-one Food instead of phantom
            // terrain Production so Settlers favour lush Food sites over barren Hills/Forest.
            let pct = self.view().rule_experiments.egypt_nile_food_percent();
            workers
                .sort_by_key(|(h, y)| (std::cmp::Reverse(y.food), std::cmp::Reverse(y.gold), *h));
            let yields = workers.iter().take(2).fold(
                data::CITY_CENTER_YIELDS + data::terrain_yields(self.faction, center),
                |sum, (_, y)| sum + *y,
            );
            let nile_food = yields.food * pct / 100;
            let ring_food: i32 = if self.decisions.site_terrain_weight > 0 {
                workers.iter().map(|(_, y)| y.food).sum::<i32>() * pct / 100
            } else {
                0
            };
            let early_surplus = (nile_food - 2 * data::FOOD_PER_POP).max(0);
            return 100
                + (early_surplus - data::CITY_MIN_PRODUCTION).max(0) * 20
                + ring_food * self.decisions.site_terrain_weight / 2;
        }
        if self.faction == legatum_core::Faction::Inca && self.view().rule_experiments.inca_mita() {
            // Inca uses no Gold and gains +25% Production, while needing Food for army upkeep and
            // Imperial Granaries (+50 net Food). Score ring-one Food + boosted Production, 0 Gold.
            workers.sort_by_key(|(h, y)| {
                (
                    std::cmp::Reverse(y.food * 4 + y.production * 5),
                    std::cmp::Reverse(y.food),
                    *h,
                )
            });
            let yields = workers.iter().take(2).fold(
                data::CITY_CENTER_YIELDS + data::terrain_yields(self.faction, center),
                |sum, (_, y)| sum + *y,
            );
            let prod =
                yields.production + yields.production * data::INCA_MITA_PRODUCTION_PERCENT / 100;
            let ring_val: i32 = if self.decisions.site_terrain_weight > 0 {
                workers
                    .iter()
                    .map(|(_, y)| y.food + y.production * 125 / 100)
                    .sum::<i32>()
            } else {
                0
            };
            return 100
                + (prod - data::CITY_MIN_PRODUCTION).max(0) * 20
                + ring_val * self.decisions.site_terrain_weight / 2;
        }
        workers.sort_by_key(|(h, y)| {
            (
                std::cmp::Reverse(economy::tile_score(*y, CityFocus::Balanced)),
                *h,
            )
        });
        let yields = workers.iter().take(2).fold(
            data::CITY_CENTER_YIELDS + data::terrain_yields(self.faction, center),
            |sum, (_, y)| sum + *y,
        );
        // Gene `site_terrain_weight`: every owned ring-one tile is worked, so the whole known
        // ring's terrain Production is the new city's early Production, not just its best two.
        let ring_production: i32 = if self.decisions.site_terrain_weight > 0 {
            workers.iter().map(|(_, y)| y.production).sum()
        } else {
            0
        };
        100 + (yields.production - data::CITY_MIN_PRODUCTION).max(0) * 20
            + (yields.food - 4).clamp(-2, 4) * 5
            + ring_production * self.decisions.site_terrain_weight
    }

    /// Value-based network and corruption pricing for Hard India settlement sites, shared by
    /// Settler production scoring (`production.rs`) and Settler destination selection
    /// (`civilians.rs`). Core's `settlement.rs` prices the new city's own local-network bonus
    /// and linear corruption once; Hard India also prices the mutual `+5%` Food/Production
    /// boost granted to each existing Indian city within `INDIA_NETWORK_RADIUS` (5 hexes) and
    /// applies an extra `(100 - loss) / 100` corruption discount beyond `INDIA_CAPITAL_RADIUS`.
    pub(crate) fn india_site_value(&self, pos: Hex, raw_score: i32) -> i32 {
        if self.faction != legatum_core::Faction::India || self.difficulty != AiDifficulty::Hard {
            return raw_score;
        }
        let mut score = raw_score;
        if !self
            .view()
            .rule_experiments
            .rule_off(legatum_core::experiments::FactionRule::IndiaNetwork)
        {
            let linked = self
                .ctx
                .own_cities
                .iter()
                .filter(|c| c.pos.distance(pos) <= data::INDIA_NETWORK_RADIUS)
                .count() as i32;
            if linked > 0 {
                score = score * (100 + linked * data::INDIA_NETWORK_PERCENT_PER_CITY * 2) / 100;
            }
        }
        if !self
            .view()
            .rule_experiments
            .rule_off(legatum_core::experiments::FactionRule::IndiaCorruption)
            && let Some(cap) = self.ctx.own_cities.iter().find(|c| c.is_capital)
        {
            let beyond = (cap.pos.distance(pos) - data::INDIA_CAPITAL_RADIUS).max(0);
            if beyond > 0 {
                let loss = data::india_distance_loss_percent(beyond);
                score = score * (100 - loss) / 100;
            }
        }
        score
    }

    /// Do not consume every small income payment finishing buildings while a frontier
    /// garrison waits forever for its already researched upgrade. Budget one quoted
    /// upgrade only when it is affordable soon; emergency purchases still go first.
    pub(crate) fn frontline_upgrade_reserve(&self) -> i32 {
        self.ctx
            .own_units
            .iter()
            .filter(|u| u.hp >= 60)
            .filter_map(|u| {
                self.ctx
                    .own_cities
                    .iter()
                    .find(|c| c.pos == u.pos && self.exposed_city(c))?;
                let next = data::unit_stats(u.kind).upgrades_to?;
                let tech = data::unit_stats(next).requires?;
                if !self.view().research.known.contains(&tech) {
                    return None;
                }
                let cost = u.upgrade_breakdown.as_ref()?.total;
                (cost > 0
                    && self.gold_left + self.view().economy.gold_per_turn.total.max(0) * 12 >= cost)
                    .then_some(cost)
            })
            .min()
            .unwrap_or(0)
            .max(self.modernization_reserve())
    }

    /// A known approach matters; a rival on the other side of an unscouted sea does not.
    pub(crate) fn exposed_city(&self, c: &CityView) -> bool {
        let near = |h: Hex, radius| c.pos.distance(h) <= radius && self.ctx.reachable(c.pos, h);
        self.ctx.enemy_cities.iter().any(|e| near(e.pos, 8))
            || self
                .ctx
                .threat_units
                .iter()
                .any(|e| e.military && near(e.pos, 5))
    }

    /// Walls are the counter to a rush: only a walled city fires (`legatum_core::city_fires`).
    /// A rival with a city within eight reachable hexes is aggressive when it is at war with
    /// us, has declared any war, or has two or more military units within six hexes of this
    /// city while no Alliance binds it. Public relations and visible units only.
    pub(crate) fn aggressive_neighbour(&self, c: &CityView) -> bool {
        use legatum_core::diplomacy::RelationState;
        // A conqueror on the war path (threat.rs) within reach is the strongest reason to wall.
        if self.threat_exposure(c) > 0 || self.watched_exposure(c) {
            return true;
        }
        let v = self.view();
        let near = |h: Hex, radius| c.pos.distance(h) <= radius && self.ctx.reachable(c.pos, h);
        let mut rivals: Vec<_> = v
            .cities
            .iter()
            .filter(|e| !e.owner.is_barbarian() && !v.same_team(v.me, e.owner) && near(e.pos, 8))
            .map(|e| v.team_of(e.owner))
            .collect();
        rivals.sort();
        rivals.dedup();
        rivals.into_iter().any(|team| {
            let bound = v
                .diplomacy
                .relations
                .iter()
                .any(|r| r.between(v.team, team) && r.state == RelationState::Alliance);
            let declared = v
                .diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::War && r.declarers.contains(&team));
            let massed = v
                .units
                .iter()
                .filter(|u| u.military && v.team_of(u.owner) == team && near(u.pos, 6))
                .count()
                >= 2;
            let allied_exposure = bound
                && self.decisions.ally_defense_percent > 0
                && massed
                && crate::diplomacy::strength(v, team) * self.decisions.ally_defense_percent
                    >= crate::diplomacy::strength(v, v.team).max(1) * 150;
            v.teams_at_war(v.team, team) || allied_exposure || !bound && (declared || massed)
        })
    }

    /// These are deadlines to start investment, not guaranteed completions. Hard anticipates
    /// the next bottleneck earlier; Normal waits longer with identical costs and information.
    pub(crate) fn infrastructure_bonus(&self, ci: usize, c: &CityView, b: BuildingKind) -> i32 {
        let d = c.detail.as_ref().expect("own city");
        let has = |b| data::has_building(&d.buildings, b);
        let delay = if self.difficulty == AiDifficulty::Hard {
            0
        } else {
            24
        };
        let due = |turn| self.view().turn >= (turn + delay) as u32;
        let threatened = self.ctx.threat[ci] > self.local_defense(c);
        if b == BuildingKind::Walls && self.exposed_city(c) && due(36) {
            return if threatened {
                1800
            } else if self.decisions.ally_defense_percent > 0 && self.aggressive_neighbour(c) {
                600
            } else {
                250
            };
        }
        // Walls are what make a city fire: build them before a neighbour's rush lands.
        if b == BuildingKind::Walls && self.aggressive_neighbour(c) {
            return if threatened { 1800 } else { 600 };
        }
        if threatened {
            return 0;
        }
        match b {
            BuildingKind::Granary if due(30) && d.yields.total.food <= 2 * c.population + 2 => 1100,
            BuildingKind::Workshop if due(40) => 1000,
            BuildingKind::Library if due(64) && has(BuildingKind::Workshop) => {
                let first_lab = self.difficulty == AiDifficulty::Hard
                    && !self.ctx.own_cities.iter().any(|city| {
                        city.detail.as_ref().is_some_and(|d| {
                            data::has_building(&d.buildings, BuildingKind::Library)
                                || d.producing
                                    == Some(legatum_core::ProductionItem::Building {
                                        building: BuildingKind::Library,
                                    })
                        })
                    })
                    && !self.orders.iter().any(|o| {
                        matches!(
                            o,
                            legatum_core::Order::SetProduction {
                                item: legatum_core::ProductionItem::Building {
                                    building: BuildingKind::Library
                                },
                                ..
                            } | legatum_core::Order::BuyItem {
                                item: legatum_core::ProductionItem::Building {
                                    building: BuildingKind::Library
                                },
                                ..
                            }
                        )
                    });
                if first_lab || self.ctx.own_cities.len() >= 3 {
                    1400
                } else {
                    600
                }
            }
            BuildingKind::Library
                if due(110)
                    && !d.options.iter().any(|o| {
                        o.item
                            == (legatum_core::ProductionItem::Building {
                                building: BuildingKind::Workshop,
                            })
                    }) =>
            {
                1100
            }
            BuildingKind::Market
                if due(70)
                    && self.view().economy.gold_per_turn.total
                        < 4 * self.ctx.own_cities.len() as i32 =>
            {
                900
            }
            BuildingKind::Granary if due(70) => 800,
            BuildingKind::University if due(130) => 800,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::{Brain, ScriptedBrain};
    use legatum_core::{BuildingKind, Faction, Order, ProductionItem, TechId, UnitKind};

    #[test]
    fn stronger_allied_army_near_city_keeps_walls_valuable() {
        use crate::scripted::Planner;
        use legatum_core::diplomacy::{Relation, RelationState, SecurityTreaty};
        let mut v = ViewBuilder::new(24, 16)
            .known_techs(&[TechId::Masonry])
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(10, 6), 4)
            .unit(20, ENEMY, UnitKind::Spearman, off(8, 6))
            .unit(21, ENEMY, UnitKind::Spearman, off(8, 7))
            .build();
        v.turn = 40;
        v.diplomacy.legacy = false;
        crate::fixture::set_armies(&mut v, &[(ME, 100), (ENEMY, 200)]);
        let rival = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: rival,
            state: RelationState::Alliance,
            effective_turn: 20,
            guarantee_until: 0,
            version: 1,
            security: Some(SecurityTreaty {
                id: 1,
                started_turn: 20,
                protected_until: 30,
                coalition_target: None,
            }),
            war_id: None,
            declarers: Vec::new(),
        });
        let value = |gene| {
            let mut p = Planner::new(
                &v,
                crate::Knobs::for_faction(Faction::India),
                Faction::India,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Hard;
            p.decisions.ally_defense_percent = gene;
            p.infrastructure_bonus(0, &v.cities[0], BuildingKind::Walls)
        };
        assert!(value(0) < 600, "baseline {}", value(0));
        assert!(value(100) >= 600, "priced {}", value(100));
    }

    #[test]
    fn settling_continues_past_the_personality_target_while_land_and_time_remain() {
        // Germany's knobs once capped it at four cities (3 + expansion / 20) with open
        // land all around. Land, time and price now decide; timid Easy keeps its target.
        let mut b = ViewBuilder::new(40, 24).faction(Faction::Germany);
        for (i, (col, row)) in [(4, 4), (4, 10), (10, 4), (10, 10), (16, 4)]
            .into_iter()
            .enumerate()
        {
            let id = i as u32 + 1;
            b = b.city(id, ME, off(col, row), 3).unit(
                10 + id,
                ME,
                UnitKind::Spearman,
                off(col, row),
            );
        }
        let mut v = b.unit(30, ME, UnitKind::Spearman, off(5, 5)).build();
        v.turn = 160;
        // A Germany with a Foundry in every city (at least 4) has no further city obligation from its goal.
        v.economy.gold = 5000;
        for resource in [
            legatum_core::resources::Resource::Iron,
            legatum_core::resources::Resource::Coal,
        ] {
            v.supply.push(legatum_core::resources::SupplyView {
                resource,
                revealed_by: None,
                revealed: true,
                supplied: Default::default(),
                deposits: vec![],
                used: Default::default(),
                idle: vec![],
                held: vec![],
                spare: 4,
            });
        }
        for c in &mut v.cities {
            let buildings = &mut c.detail.as_mut().unwrap().buildings;
            buildings.push(BuildingKind::Workshop);
            buildings.push(BuildingKind::Forge);
        }
        let gates = |v: &legatum_core::PlayerView, difficulty| {
            ScriptedBrain::with_difficulty(Faction::Germany, 7, ME, difficulty)
                .production_diagnosis(v)
                .1
                .into_iter()
                .find_map(|t| t.settler)
                .expect("an idle city weighed a Settler")
        };
        let normal = gates(&v, legatum_core::AiDifficulty::Normal);
        assert!(normal.want && normal.value > 0, "{normal:?}");
        let hard = gates(&v, legatum_core::AiDifficulty::Hard);
        assert!(hard.want && hard.value > 0, "{hard:?}");
        let easy = gates(&v, legatum_core::AiDifficulty::Easy);
        assert!(!easy.want && easy.value == 0, "{easy:?}");
        // Under a turn limit, a colony that cannot be founded and repay itself in time is
        // worth nothing; uncapped games have no deadline.
        v.turn_limit = Some(v.turn + 10);
        let late = gates(&v, legatum_core::AiDifficulty::Hard);
        assert!(late.value == 0 && hard.value > 0, "{late:?} vs {hard:?}");
    }

    #[test]
    fn a_small_city_develops_then_exports_a_citizen_and_counts_the_pipeline() {
        let mut v = ViewBuilder::new(28, 18)
            .faction(Faction::India)
            .known_techs(&[TechId::Irrigation, TechId::BronzeWorking, TechId::Writing])
            .city(1, ME, off(5, 8), 2)
            .unit(1, ME, UnitKind::Spearman, off(5, 8))
            .unit(2, ME, UnitKind::Spearman, off(5, 9))
            .unit(3, ME, UnitKind::Archer, off(4, 8))
            .gold(0)
            .build();
        v.turn = 65;
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        for o in &mut v.cities[0].detail.as_mut().unwrap().options {
            if o.item == settler {
                o.cost += 20;
            }
        }
        let choose = |v: &legatum_core::PlayerView| {
            ScriptedBrain::new(Faction::India, 7, ME)
                .orders(v)
                .into_iter()
                .find_map(|o| match o {
                    Order::SetProduction { item, .. } => Some(item),
                    _ => None,
                })
        };
        assert_eq!(
            choose(&v),
            Some(ProductionItem::Building {
                building: BuildingKind::Granary
            })
        );
        v.cities[0].population = 3;
        v.cities[0].detail.as_mut().unwrap().buildings.extend([
            BuildingKind::Granary,
            BuildingKind::Workshop,
            BuildingKind::Library,
        ]);
        assert_eq!(choose(&v), Some(settler));
        v.units.extend(
            ViewBuilder::new(28, 18)
                .unit(10, ME, UnitKind::Settler, off(9, 8))
                .build()
                .units,
        );
        assert_ne!(
            choose(&v),
            Some(settler),
            "finish the colony already on its way"
        );
    }

    /// Gene `site_terrain_weight`: the whole known ring-one terrain Production counts, so a
    /// ring of Hills and Forest outranks a Grassland ring with the same best two tiles; unknown
    /// and foreign tiles count for nothing; 0 leaves the multiplier as it was.
    #[test]
    fn ring_one_terrain_production_weighs_a_site_only_with_the_gene() {
        use crate::scripted::Planner;
        use legatum_core::{Hex, Terrain};
        let rich = Hex::new(6, 8);
        let plain = Hex::new(16, 8);
        let mut v = ViewBuilder::new(24, 16).city(1, ME, off(1, 1), 3).build();
        let set = |v: &mut legatum_core::PlayerView, h: Hex, t: Terrain| {
            let i = v.index(h).unwrap();
            v.tiles[i].terrain = Some(t);
            v.tiles[i].explored = true;
            v.tiles[i].owner = None;
        };
        for (center, ring) in [(rich, Terrain::Hills), (plain, Terrain::Grassland)] {
            set(&mut v, center, Terrain::Plains);
            for (k, h) in center.neighbors().into_iter().enumerate() {
                // Both rings share their best two tiles: two Forests.
                set(&mut v, h, if k < 2 { Terrain::Forest } else { ring });
            }
        }
        let score = |v: &legatum_core::PlayerView, h: Hex, weight: i32| {
            let mut p = Planner::new(
                v,
                crate::Knobs::for_faction(Faction::India),
                Faction::India,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Hard;
            p.decisions.site_terrain_weight = weight;
            p.settlement_productivity(h)
        };
        assert_eq!(
            score(&v, rich, 0),
            score(&v, plain, 0),
            "off: only the best two tiles count"
        );
        // Rich ring: 2 Forests + 4 Hills = 12 Production; plain ring: 2 Forests = 4.
        assert_eq!(score(&v, rich, 10) - score(&v, rich, 0), 120);
        assert_eq!(score(&v, plain, 10) - score(&v, plain, 0), 40);
        // A Hills tile in fog or under a foreign border is not counted.
        let hidden = rich.neighbors()[2];
        let i = v.index(hidden).unwrap();
        v.tiles[i].explored = false;
        let foreign = rich.neighbors()[3];
        let j = v.index(foreign).unwrap();
        v.tiles[j].owner = Some(ENEMY);
        assert_eq!(score(&v, rich, 10) - score(&v, rich, 0), 80);
    }

    /// Under the Nile (+50% Food, 0 Production), Hard Egypt scores ring-one Food instead of
    /// phantom terrain Production, so a Grassland ring outranks a Hills ring.
    #[test]
    fn egypt_nile_settlement_productivity_prefers_food_over_hills() {
        use crate::scripted::Planner;
        use legatum_core::{Hex, Terrain};
        let hills = Hex::new(6, 8);
        let grass = Hex::new(16, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Egypt)
            .city(1, ME, off(1, 1), 3)
            .build();
        let set = |v: &mut legatum_core::PlayerView, h: Hex, t: Terrain| {
            let i = v.index(h).unwrap();
            v.tiles[i].terrain = Some(t);
            v.tiles[i].explored = true;
            v.tiles[i].owner = None;
        };
        for (center, ring) in [(hills, Terrain::Hills), (grass, Terrain::Grassland)] {
            set(&mut v, center, Terrain::Plains);
            for h in center.neighbors() {
                set(&mut v, h, ring);
            }
        }
        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Egypt),
            Faction::Egypt,
            1,
        );
        p.difficulty = legatum_core::AiDifficulty::Hard;
        p.decisions.site_terrain_weight = 20;
        let grass_score = p.settlement_productivity(grass);
        let hills_score = p.settlement_productivity(hills);
        assert!(
            grass_score > hills_score,
            "Egypt should prefer Grassland ({grass_score}) over Hills ({hills_score})"
        );
    }

    #[test]
    fn india_site_value_discounts_corruption_smoothly_without_hard_radius_wall() {
        use crate::scripted::Planner;
        let cap = off(4, 4);
        let near = off(8, 4); // distance 4 (within INDIA_CAPITAL_RADIUS)
        let far = off(13, 4); // distance 9 (5 beyond radius 4 => 50% corruption)
        let v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, cap, 4)
            .build();

        let mut normal = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        normal.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(normal.india_site_value(far, 100), 100);

        let mut hard = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        hard.difficulty = legatum_core::AiDifficulty::Hard;
        // Distance 4 is within both INDIA_CAPITAL_RADIUS (0% corruption) and INDIA_NETWORK_RADIUS
        // (1 linked existing city => +10% mutual network bonus).
        assert_eq!(hard.india_site_value(near, 100), 110);
        // Smooth corruption discount (50% at dist 9): mediocre sites fall below the floor,
        // while an exceptional site (120 -> 60) still clears settler_min_site_score (40).
        assert_eq!(hard.india_site_value(far, 120), 60);
        assert_eq!(hard.india_site_value(far, 50), 25);

        let mut no_corrupt = v.clone();
        no_corrupt
            .rule_experiments
            .faction_rules_off
            .insert(legatum_core::experiments::FactionRule::IndiaCorruption);
        let mut hard_no_corrupt = Planner::new(
            &no_corrupt,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        hard_no_corrupt.difficulty = legatum_core::AiDifficulty::Hard;
        assert_eq!(hard_no_corrupt.india_site_value(far, 100), 100);
    }
}
