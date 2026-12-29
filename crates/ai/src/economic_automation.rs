//! Delegated city development, separate from Hard's war and victory priorities.
//! All candidates and forecasts come from the same fogged view shown to the player.
use legatum_core::{
    CityId, Faction, IndustryProject, PlayerView, ProductionItem, ScienceConversion, TechId,
    Yields, data,
};

pub fn choose(view: &PlayerView, city: CityId) -> Option<ProductionItem> {
    let city = view
        .cities
        .iter()
        .find(|c| c.id == city && c.owner == view.me)?;
    let d = city.detail.as_ref()?;
    if d.resistance > 0
        || city.occupation_lock.is_some()
        || (view.rule_experiments.outposts()
            && d.disposition != legatum_core::CityDisposition::Annexed)
    {
        return None;
    }
    let faction = view.faction_of(view.me);
    let base = d.idle_yields.as_ref().unwrap_or(&d.yields).total;
    let surplus = base.food - data::FOOD_PER_POP * city.population;
    // Food protects existing citizens first. Growth earns value when it claims a worked tile
    // or opens another economic building; beyond the work radius, more population is no goal.
    let nile = faction == Faction::Egypt && view.rule_experiments.egypt_nile();
    let mita = faction == Faction::Inca && view.rule_experiments.inca_mita();
    let growth = d.next_claim.as_ref().is_some_and(|c| c.worked)
        || d.population_unlocks.iter().any(|u| {
            u.population > city.population && matches!(u.item, ProductionItem::Building { .. })
        });
    let food_weight = if surplus <= 0 {
        14
    } else if growth && surplus < 4 {
        7
    } else if growth {
        3
    } else if mita {
        // Inca's Mit'a army Food upkeep and Imperial Granaries (+50 net Food) make surplus Food valuable.
        4
    } else {
        0
    };
    let production_weight = if base.production < 8 { 6 } else { 3 };
    let food_weight = if nile {
        food_weight.max(production_weight)
    } else {
        food_weight
    };
    let science_weight = if TechId::ALL.iter().all(|t| view.research.known.contains(t)) {
        if view.research.science_conversion == ScienceConversion::Gold && !mita {
            4
        } else {
            0
        }
    } else {
        5
    };
    let raw_gain = |mut y: Yields| {
        if nile {
            y.food = y.food * view.rule_experiments.egypt_nile_food_percent() / 100;
            y.production = 0;
        } else if mita {
            y.production += y.production * data::INCA_MITA_PRODUCTION_PERCENT / 100;
            y.gold = 0;
        }
        y
    };
    let gold_weight = if mita { 0 } else { 8 };
    let points = |y: Yields| {
        gold_weight * y.gold
            + science_weight * y.science
            + production_weight * y.production
            + food_weight * y.food
    };
    let horizon = view
        .turn_limit
        .unwrap_or(data::DEFAULT_TURN_LIMIT)
        .saturating_sub(view.turn)
        .min(60) as i32;
    // In a score game every finished building is worth points, a Gold or Science project none.
    // Prefer the quickest building that finishes before the turn limit; payback no longer rules.
    if view.rule_experiments.score_victory
        && let Some(limit) = view.turn_limit
    {
        // This turn's own end counts: cities build before the last turn is scored.
        let left = limit.saturating_sub(view.turn) as i32 + 1;
        let quickest = d
            .options
            .iter()
            .filter(|o| {
                // An upgrade of the Walls adds no building, so it scores nothing.
                matches!(o.item, ProductionItem::Building { building } if building != legatum_core::BuildingKind::UpgradeWalls)
                    && o.turns >= 0
                    && o.turns <= left
                    && o.resource_blocker.is_none()
                    && d.producing != Some(o.item)
                    && view.rule_experiments.available_to_player(
                        faction,
                        view.era_of(view.me),
                        o.item,
                    )
            })
            .min_by_key(|o| (o.turns, -points(o.yields.total - base), o.item));
        if let Some(o) = quickest {
            return Some(o.item);
        }
    }
    let gold = d.options.iter().find(|o| {
        o.item
            == ProductionItem::Project {
                project: IndustryProject::Gold,
            }
    });
    let forgone_gold = gold.map_or(0, |o| (o.yields.total.gold - base.gold).max(0));
    let investment = d
        .options
        .iter()
        .filter_map(|o| {
            if o.turns < 0
                || o.resource_blocker.is_some()
                || d.producing == Some(o.item)
                || !view
                    .rule_experiments
                    .available_to_player(faction, view.era_of(view.me), o.item)
            {
                return None;
            }
            let mut gain = match o.item {
                ProductionItem::Building { building } => {
                    let quoted = view
                        .research
                        .unlocks
                        .iter()
                        .find(|u| u.item == o.item)
                        .and_then(|u| u.cities.iter().find(|c| c.city == city.id))
                        .filter(|u| !u.yields_after.sources.is_empty());
                    // Full player views include exact effects (distance, supply and faction rules).
                    // Sparse decision/test views use the canonical incremental building yields.
                    quoted.map_or_else(
                        || {
                            raw_gain(
                                view.rule_experiments
                                    .building_stats_for(faction, building)
                                    .yields,
                            )
                        },
                        |u| {
                            let y = u.yields_after.total;
                            Yields::new(
                                y.food - base.food,
                                y.production - base.production,
                                y.gold - base.gold,
                                y.science - base.science,
                            )
                        },
                    )
                }
                ProductionItem::Improvement { tile, .. } => {
                    if view.tile(tile).is_some_and(|t| t.blocked) {
                        return None;
                    }
                    let preview = o.improvement.as_ref()?;
                    let mut gain = if tile.distance(city.pos) <= data::CITY_WORK_RADIUS {
                        raw_gain(preview.gain)
                    } else {
                        Yields::ZERO
                    };
                    // A strategic improvement can also bring an existing idle industry back online.
                    // Use its real incremental yields rather than a military supply score.
                    if let Some(resource) = preview.resource
                        && view
                            .supply
                            .iter()
                            .any(|s| s.resource == resource && s.idle.len() == 1 && s.spare == -1)
                        && let Some(idle) = d.idle_buildings.iter().find(|b| b.resource == resource)
                    {
                        gain += raw_gain(
                            view.rule_experiments
                                .building_stats_for(faction, idle.building)
                                .yields,
                        );
                    }
                    gain
                }
                _ => return None,
            };
            if o.item
                == (ProductionItem::Building {
                    building: legatum_core::BuildingKind::Market,
                })
            {
                gain.gold += city.revenue_office_upkeep_savings.unwrap_or(0);
            }
            let benefit = points(gain);
            let turns = o.turns.max(1);
            // Production invested now forgoes the Gold project. Reject investments that cannot
            // repay that income inside the bounded planning window; banked work is in o.turns.
            let net = benefit * (horizon - turns).max(0) - 8 * forgone_gold * turns;
            (benefit > 0 && net > 0).then_some((net * 100 / (turns + 5), o.item))
        })
        .max();
    // A growth project is an investment too. Compare how much sooner it claims the next
    // worked tile than the Gold project. Egypt must choose Grow to grow at all.
    let growth_project = d
        .options
        .iter()
        .filter(|o| {
            matches!(
                o.item,
                ProductionItem::Project {
                    project: IndustryProject::Food | IndustryProject::Grow
                }
            )
        })
        .filter_map(|o| {
            let claim = d.next_claim.as_ref().filter(|c| c.worked)?;
            let food_left = (d.growth_threshold - d.food_stored).max(1);
            let rate = o.yields.total.food - data::FOOD_PER_POP * city.population;
            if rate <= 0 {
                return None;
            }
            let turns = (food_left + rate - 1) / rate;
            if turns >= horizon {
                return None;
            }
            let base_rate = gold.map_or(surplus, |g| {
                g.yields.total.food - data::FOOD_PER_POP * city.population
            });
            let without = if base_rate > 0 {
                (food_left + base_rate - 1) / base_rate
            } else {
                horizon
            };
            let saved = (without.min(horizon) - turns).max(0);
            let mut gain = raw_gain(claim.yields);
            gain.food -= data::FOOD_PER_POP;
            gain.science += (city.population + 1) / 2 - city.population / 2;
            // Growth has to repay income, not an abstract stock of unused build capacity.
            // In Nile cities the added surplus matters at the Gold project's conversion rate.
            let growth_points = if nile {
                let food = gain.food;
                gain.food = 0;
                points(gain)
                    + 8 * food
                        * view.rule_experiments.egypt_nile_build_percent()
                        * view
                            .rule_experiments
                            .project_percent(faction, IndustryProject::Gold)
                        / 10_000
            } else {
                points(gain)
            };
            let benefit = growth_points * saved - 8 * forgone_gold * turns;
            (benefit > 0).then_some((benefit * 100 / (turns + 5), o.item))
        })
        .max();
    investment
        .into_iter()
        .chain(growth_project)
        .max()
        .map(|(_, item)| item)
        .or_else(|| gold.map(|o| o.item))
        // Without a Gold project (Inca's Mit'a), run the project worth most to this city under
        // the weights above (for Mit'a that is Food). A delegated city never stalls.
        .or_else(|| {
            d.options
                .iter()
                // Core lists only legal options and reports every continuous project at turns -1.
                .filter(|o| matches!(o.item, ProductionItem::Project { .. }))
                .max_by_key(|o| {
                    let y = o.yields.total;
                    points(Yields::new(
                        y.food - base.food,
                        y.production - base.production,
                        y.gold - base.gold,
                        y.science - base.science,
                    ))
                })
                .map(|o| o.item)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::{BuildingKind, ImprovementKind, Resource, TechId, view::ImprovementPreview};

    fn view() -> PlayerView {
        let mut v = ViewBuilder::new(20, 20)
            .known_techs(&[TechId::Currency, TechId::Writing, TechId::BronzeWorking])
            .city(1, ME, off(8, 8), 4)
            .build();
        v.research.unlocks.clear();
        v.cities[0].detail.as_mut().unwrap().yields.total = Yields::new(14, 12, 3, 3);
        v
    }
    fn only(v: &mut PlayerView, buildings: &[BuildingKind]) {
        let d = v.cities[0].detail.as_mut().unwrap();
        d.options.retain(|o| matches!(o.item, ProductionItem::Building { building } if buildings.contains(&building)));
        for o in &mut d.options {
            o.turns = 5;
        }
    }
    #[test]
    fn wonder_placement_is_never_delegated_even_when_it_would_pay_back() {
        let mut v = view();
        only(&mut v, &[BuildingKind::Market]);
        let d = v.cities[0].detail.as_mut().unwrap();
        assert!(!d.options.is_empty());
        for option in &mut d.options {
            option.item = ProductionItem::Wonder {
                building: BuildingKind::GreatLibrary,
                tile: off(8, 8),
            };
            option.turns = 1;
        }
        assert_eq!(choose(&v, CityId(1)), None);
    }

    #[test]
    fn comparable_investments_favor_gold_then_science() {
        let mut v = view();
        only(
            &mut v,
            &[
                BuildingKind::Market,
                BuildingKind::Library,
                BuildingKind::Workshop,
            ],
        );
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Market
            })
        );
        v.cities[0].detail.as_mut().unwrap().options.retain(|o| {
            o.item
                != ProductionItem::Building {
                    building: BuildingKind::Market,
                }
        });
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Library
            })
        );
    }
    #[test]
    fn starving_city_feeds_itself_before_income() {
        let mut v = view();
        only(&mut v, &[BuildingKind::Granary, BuildingKind::Market]);
        v.cities[0].detail.as_mut().unwrap().yields.total.food = 7;
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Granary
            })
        );
    }
    #[test]
    fn resource_improvements_compete_on_payback_and_cannot_train_units() {
        let mut v = view();
        only(&mut v, &[BuildingKind::Market]);
        v.cities[0].detail.as_mut().unwrap().options[0].turns = 10;
        let mut improvement = v.cities[0].detail.as_ref().unwrap().options[0].clone();
        improvement.item = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: off(9, 8),
        };
        improvement.improvement = Some(ImprovementPreview {
            tile: off(9, 8),
            resource: Some(Resource::Copper),
            gain: Yields::new(0, 2, 0, 0),
            repair: false,
            upgrade: None,
        });
        improvement.turns = 1;
        let mine = improvement.item;
        v.cities[0].detail.as_mut().unwrap().yields.total.production = 4;
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .push(improvement);
        assert_eq!(choose(&v, CityId(1)), Some(mine));
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .last_mut()
            .unwrap()
            .resource_blocker = Some("unavailable".into());
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Market
            })
        );
    }
    #[test]
    fn moneyless_inca_falls_back_to_its_best_project_instead_of_stalling() {
        let mut v = ViewBuilder::new(20, 20)
            .faction(Faction::Inca)
            .known_techs(&[TechId::Writing, TechId::BronzeWorking])
            .city(1, ME, off(8, 8), 4)
            .build();
        v.research.unlocks.clear();
        let base = Yields::new(14, 12, 0, 3);
        let d = v.cities[0].detail.as_mut().unwrap();
        d.yields.total = base;
        // Every building is built: only the Science and Food projects remain (no Gold project
        // under Mit'a).
        d.options
            .retain(|o| matches!(o.item, ProductionItem::Project { project } if project != IndustryProject::Gold));
        assert_eq!(d.options.len(), 2);
        for o in &mut d.options {
            let ProductionItem::Project { project } = o.item else {
                unreachable!()
            };
            // Core reports every continuous project at turns -1 and previews it at its default
            // conversion rate on top of the city's yields, Production unchanged.
            o.turns = -1;
            let mut y = base;
            match project {
                IndustryProject::Science => {
                    y.science += base.production * i32::from(data::PROJECT_SCIENCE_PERCENT) / 100
                }
                _ => y.food += base.production * i32::from(data::PROJECT_FOOD_PERCENT) / 100,
            }
            o.yields.total = y;
        }
        // At 12 Production: Science +1, Food +3. Mit'a values surplus Food (army upkeep,
        // Imperial Granaries), so Food is worth more with or without technologies left.
        let food = ProductionItem::Project {
            project: IndustryProject::Food,
        };
        assert_eq!(choose(&v, CityId(1)), Some(food));
        v.research.known = TechId::ALL.to_vec();
        assert_eq!(choose(&v, CityId(1)), Some(food));
    }
    fn set_market_turns(v: &mut PlayerView, turns: i32) {
        for o in &mut v.cities[0].detail.as_mut().unwrap().options {
            if matches!(o.item, ProductionItem::Building { .. }) {
                o.turns = turns;
            }
        }
    }
    #[test]
    fn score_game_builds_what_finishes_in_time_instead_of_a_gold_project() {
        let mut v = view();
        v.cities[0].detail.as_mut().unwrap().options.retain(|o| {
            matches!(o.item, ProductionItem::Project { .. })
                || o.item
                    == ProductionItem::Building {
                        building: BuildingKind::Market,
                    }
        });
        v.turn = 37;
        v.turn_limit = Some(40);
        v.rule_experiments.score_victory = true;
        // Too late to repay as an investment, but it finishes in time and scores 50.
        set_market_turns(&mut v, 4);
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Market
            })
        );
        // A walls upgrade scores nothing, so it is never the pick.
        let d = v.cities[0].detail.as_mut().unwrap();
        let mut walls = d.options[0].clone();
        walls.item = ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        };
        walls.turns = 1;
        d.options.push(walls);
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Market
            })
        );
        v.cities[0].detail.as_mut().unwrap().options.pop();
        // A building that cannot finish before the limit is not picked.
        set_market_turns(&mut v, 5);
        assert!(matches!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Project { .. })
        ));
        // The standard game still prefers the Gold project at the end.
        v.rule_experiments.score_victory = false;
        set_market_turns(&mut v, 3);
        assert!(matches!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Project { .. })
        ));
    }
    #[test]
    fn end_of_game_uses_gold_project_instead_of_an_unpayable_investment() {
        let mut v = view();
        v.turn = 499;
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Project {
                project: IndustryProject::Gold
            })
        );
    }
    #[test]
    fn egypt_can_grow_to_a_profitable_claim_instead_of_running_gold_forever() {
        let mut v = view();
        v.players.iter_mut().find(|p| p.id == v.me).unwrap().faction = Faction::Egypt;
        let d = v.cities[0].detail.as_mut().unwrap();
        d.options.retain(|o| {
            o.item
                == ProductionItem::Project {
                    project: IndustryProject::Gold,
                }
        });
        d.options[0].yields.total = Yields::new(8, 0, 4, 3);
        let mut grow = d.options[0].clone();
        grow.item = ProductionItem::Project {
            project: IndustryProject::Grow,
        };
        grow.yields.total = Yields::new(12, 0, 3, 3);
        d.options.push(grow);
        d.growth_threshold = 8;
        d.food_stored = 0;
        d.next_claim = Some(legatum_core::view::ClaimPreview {
            tile: off(9, 8),
            yields: Yields::new(2, 0, 0, 0),
            worked: true,
        });
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Project {
                project: IndustryProject::Grow
            })
        );
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .next_claim
            .as_mut()
            .unwrap()
            .worked = false;
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Project {
                project: IndustryProject::Gold
            })
        );
    }
    #[test]
    fn revenue_office_uses_the_visible_treasury_savings() {
        let mut v = view();
        only(&mut v, &[BuildingKind::Market, BuildingKind::Library]);
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .iter_mut()
            .find(|o| {
                o.item
                    == ProductionItem::Building {
                        building: BuildingKind::Market,
                    }
            })
            .unwrap()
            .turns = 20;
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Library
            })
        );
        v.cities[0].revenue_office_upkeep_savings = Some(20);
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Building {
                building: BuildingKind::Market
            })
        );
    }
    #[test]
    fn blocked_repair_is_skipped_until_tile_is_cleared() {
        let mut v = view();
        let d = v.cities[0].detail.as_mut().unwrap();
        d.options.retain(|o| {
            o.item
                == ProductionItem::Project {
                    project: IndustryProject::Gold,
                }
        });
        let tile_hex = off(9, 8);
        let repair_item = ProductionItem::Improvement {
            tile: tile_hex,
            improvement: ImprovementKind::Mine,
        };
        let mut repair = d.options[0].clone();
        repair.item = repair_item;
        repair.cost = 18;
        repair.turns = 3;
        repair.improvement = Some(ImprovementPreview {
            tile: tile_hex,
            resource: Some(Resource::Iron),
            gain: Yields::new(0, 2, 0, 0),
            upgrade: None,
            repair: true,
        });
        d.options.push(repair);

        // Tile occupied/blocked by an enemy: automated economy must not waste production repairing it.
        let idx = v.index(tile_hex).expect("tile in bounds");
        v.tiles[idx].blocked = true;
        assert_eq!(
            choose(&v, CityId(1)),
            Some(ProductionItem::Project {
                project: IndustryProject::Gold
            })
        );

        // Once the enemy is cleared, automated economy chooses the repair.
        v.tiles[idx].blocked = false;
        assert_eq!(choose(&v, CityId(1)), Some(repair_item));
    }

    #[test]
    fn picks_non_resource_terrain_improvement() {
        let mut v = view();
        only(&mut v, &[BuildingKind::Market]);
        v.cities[0].detail.as_mut().unwrap().options[0].turns = 20;
        let mut lumber = v.cities[0].detail.as_ref().unwrap().options[0].clone();
        let tile = off(9, 8);
        lumber.item = ProductionItem::Improvement {
            improvement: ImprovementKind::LumberMill,
            tile,
        };
        lumber.cost = 40;
        lumber.turns = 1;
        lumber.improvement = Some(ImprovementPreview {
            tile,
            resource: None,
            gain: Yields::new(0, 1, 0, 0),
            repair: false,
            upgrade: None,
        });
        let expected = lumber.item;
        v.cities[0].detail.as_mut().unwrap().yields.total.production = 4;
        v.cities[0].detail.as_mut().unwrap().options.push(lumber);
        assert_eq!(choose(&v, CityId(1)), Some(expected));
    }
}
