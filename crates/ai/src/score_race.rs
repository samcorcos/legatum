//! Hard in a score game (Blitz, `RuleExperiments::score_victory`): the last turns are played for
//! the score. Every building standing at the turn limit is points; a unit, an improvement or a
//! Gold or Science project finished by then is worth none.
use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{AiDifficulty, BuildingKind, Order, ProductionItem};

/// A finished `item` adds a building to the score. An upgrade of the Walls adds none.
fn scores(item: ProductionItem) -> bool {
    match item {
        ProductionItem::Building { building } => building != BuildingKind::UpgradeWalls,
        ProductionItem::Wonder { .. } => true,
        _ => false,
    }
}

impl Planner<'_> {
    /// Gene `score_finish`: within that many turns of the end of a score game, a city whose build
    /// will not score in time starts the quickest building that will. A city with an enemy at War
    /// within three tiles keeps what defence chose for it.
    pub(crate) fn finish_for_score(&mut self) {
        let v = self.view();
        let left = self.turns_remaining();
        if self.difficulty != AiDifficulty::Hard
            || !v.rule_experiments.score_victory
            || left > self.decisions.score_finish
        {
            return;
        }
        let switches: Vec<_> = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| !self.enemy_within_three(c) && !self.defend_controls_production(c.id))
            .filter_map(|c| {
                let under_way = c.detail.as_ref()?.producing;
                Some((c.id, under_way, self.scoring_build(c, left)?))
            })
            .collect();
        for (city, under_way, item) in switches {
            self.orders.retain(|o| {
                !matches!(o, Order::SetProduction { city: c, .. }
                    | Order::SetProductionQueue { city: c, .. } if *c == city)
            });
            // Dropping the switch away from it is enough for a build already under way.
            if under_way != Some(item) {
                self.orders.push(Order::SetProduction { city, item });
            }
        }
    }

    fn enemy_within_three(&self, c: &CityView) -> bool {
        let v = self.view();
        v.units
            .iter()
            .any(|u| u.military && v.at_war(v.me, u.owner) && u.pos.distance(c.pos) <= 3)
    }

    /// The quickest building this city can still finish, when what it is set to build will not
    /// score in time.
    fn scoring_build(&self, c: &CityView, left: i32) -> Option<ProductionItem> {
        let d = c.detail.as_ref().filter(|d| d.resistance <= 0)?;
        let bought = self.orders.iter().find_map(|o| match o {
            Order::BuyItem { city, item } if *city == c.id => Some(*item),
            _ => None,
        });
        let planned = self
            .orders
            .iter()
            .rev()
            .find_map(|o| match o {
                Order::SetProduction { city, item } if *city == c.id => Some(*item),
                _ => None,
            })
            .or(d.producing.filter(|item| bought != Some(*item)));
        let in_time = d.options.iter().filter(|o| {
            scores(o.item)
                && bought != Some(o.item)
                && (0..=left).contains(&o.turns)
                && o.resource_blocker.is_none()
        });
        if in_time.clone().any(|o| planned == Some(o.item)) {
            return None;
        }
        in_time
            .min_by_key(|o| (o.turns, o.cost, o.item))
            .map(|o| o.item)
    }
}

#[cfg(test)]
mod tests {
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::{AiDifficulty, BuildingKind, Order, PlayerView, ProductionItem, UnitKind};

    const MARKET: ProductionItem = ProductionItem::Building {
        building: BuildingKind::Market,
    };
    const SPEARMAN: ProductionItem = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };

    /// Turn 37 of 40 (four turn ends left): the city trains a Spearman and could build a Market.
    fn view(market_turns: i32) -> PlayerView {
        let mut v = ViewBuilder::new(14, 14)
            .city_with_detail(1, ME, off(6, 6), 3)
            .producing(1, SPEARMAN, 100)
            .build();
        v.turn = 37;
        v.turn_limit = Some(40);
        v.rule_experiments.score_victory = true;
        let d = v.cities[0].detail.as_mut().unwrap();
        let mut market = d.options[0].clone();
        market.item = MARKET;
        market.turns = market_turns;
        market.resource_blocker = None;
        d.options
            .retain(|o| matches!(o.item, ProductionItem::Unit { .. }));
        d.options.push(market);
        v
    }

    fn finish(v: &PlayerView, difficulty: AiDifficulty, window: i32) -> Vec<Order> {
        let mut p = crate::fixture::planner(v, 1);
        p.difficulty = difficulty;
        p.decisions.score_finish = window;
        p.orders.clear();
        p.finish_for_score();
        p.orders
    }

    fn market() -> Vec<Order> {
        vec![Order::SetProduction {
            city: legatum_core::CityId(1),
            item: MARKET,
        }]
    }

    #[test]
    fn hard_swaps_a_unit_for_a_building_that_finishes_before_the_limit() {
        assert_eq!(finish(&view(4), AiDifficulty::Hard, 15), market());
        assert!(
            finish(&view(5), AiDifficulty::Hard, 15).is_empty(),
            "too late"
        );
        assert!(finish(&view(4), AiDifficulty::Hard, 3).is_empty(), "window");
        assert!(
            finish(&view(4), AiDifficulty::Hard, 0).is_empty(),
            "gene off"
        );
        assert!(finish(&view(4), AiDifficulty::Normal, 15).is_empty());
        let mut standard = view(4);
        standard.rule_experiments.score_victory = false;
        assert!(finish(&standard, AiDifficulty::Hard, 15).is_empty());
    }

    #[test]
    fn a_scoring_build_in_time_and_a_city_with_an_enemy_near_are_left_alone() {
        let mut building = view(4);
        building.cities[0].detail.as_mut().unwrap().producing = Some(MARKET);
        assert!(finish(&building, AiDifficulty::Hard, 15).is_empty());

        let mut attacked = ViewBuilder::new(14, 14)
            .city_with_detail(1, ME, off(6, 6), 3)
            .producing(1, SPEARMAN, 100)
            .unit(20, ENEMY, UnitKind::Spearman, off(8, 6))
            .build();
        let safe = view(4);
        attacked.turn = safe.turn;
        attacked.turn_limit = safe.turn_limit;
        attacked.rule_experiments = safe.rule_experiments;
        attacked.cities[0].detail = safe.cities[0].detail.clone();
        assert!(finish(&attacked, AiDifficulty::Hard, 15).is_empty());
    }

    #[test]
    fn a_switch_away_from_a_scoring_build_is_dropped() {
        let mut v = view(4);
        v.cities[0].detail.as_mut().unwrap().producing = Some(MARKET);
        let mut p = crate::fixture::planner(&v, 1);
        p.difficulty = AiDifficulty::Hard;
        p.decisions.score_finish = 15;
        p.orders = vec![Order::SetProduction {
            city: legatum_core::CityId(1),
            item: SPEARMAN,
        }];
        p.finish_for_score();
        assert!(p.orders.is_empty());
    }
}
