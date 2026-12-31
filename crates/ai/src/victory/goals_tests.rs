use super::*;
use crate::Knobs;
use crate::fixture::{ME, ViewBuilder};
use legatum_core::{Faction, Hex, PlayerView};

fn planner(v: &PlayerView) -> Planner<'_> {
    Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 7)
}

#[test]
fn factions_without_a_gated_goal_item_ask_for_no_extra_research() {
    // The audit: these goals wait on nothing the research planner could still deliver.
    for faction in [
        Faction::Switzerland,
        Faction::Athens,
        Faction::Byzantium,
        Faction::Celts,
        Faction::Germany,
        Faction::Sparta,
        Faction::Mongols,
    ] {
        let mut v = ViewBuilder::new(24, 18)
            .faction(faction)
            .city(1, ME, Hex::new(4, 4), 4)
            .build();
        v.players[0].faction_goal_done = false;
        assert!(planner(&v).goal_techs().is_empty(), "{faction:?}");
    }
}
#[test]
fn india_commits_a_safe_city_to_the_diwan_after_all_offices() {
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::{AiDifficulty, BuildingKind, Faction, Order, ProductionItem, UnitKind};

    let mut view = ViewBuilder::new(24, 16)
        .faction(Faction::India)
        .city(1, ME, off(4, 4), 3)
        .city(2, ME, off(9, 4), 3)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(9, 4))
        .build();
    crate::fixture::begin_great_deed(&mut view);
    view.turn = 120;
    view.players[0].faction_goal_done = false;
    let diwan = ProductionItem::Building {
        building: BuildingKind::ImperialDiwan,
    };
    for city in &mut view.cities {
        let detail = city.detail.as_mut().unwrap();
        detail.buildings.push(BuildingKind::Market);
        let mut option = detail.options[0].clone();
        option.item = diwan;
        option.cost = 300;
        option.turns = 15;
        option.buy_cost = None;
        detail.options.push(option);
    }
    let mut planner =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    planner.difficulty = AiDifficulty::Normal;
    planner.decisions.india_diwan_commit = 1;
    planner.decisions.india_diwan_defer_turn = 120;
    planner.plan_faction_goal();
    assert!(planner.orders.iter().any(|order| matches!(order,
        Order::SetProduction { item, .. } if *item == diwan)));

    // Before turn 120, `india_diwan_defer_turn = 120` defers commitment while ablating `0` restores legacy turn 55.
    view.turn = 100;
    let mut deferred =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    deferred.difficulty = AiDifficulty::Normal;
    deferred.decisions.india_diwan_commit = 1;
    deferred.decisions.india_diwan_defer_turn = 120;
    deferred.plan_faction_goal();
    assert!(!deferred.orders.iter().any(|order| matches!(order,
        Order::SetProduction { item, .. } if *item == diwan)));
    let mut legacy =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    legacy.difficulty = AiDifficulty::Normal;
    legacy.decisions.india_diwan_commit = 1;
    legacy.decisions.india_diwan_defer_turn = 0;
    legacy.plan_faction_goal();
    assert!(legacy.orders.iter().any(|order| matches!(order,
        Order::SetProduction { item, .. } if *item == diwan)));
}

#[test]
fn normal_india_routes_final_missing_offices_through_faction_goal() {
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::{
        AiDifficulty, BuildingKind, Faction, Order, ProductionItem, TechId, UnitKind,
    };

    let mut view = ViewBuilder::new(24, 16)
        .faction(Faction::India)
        .city(1, ME, off(4, 4), 3)
        .city(2, ME, off(8, 4), 3)
        .city(3, ME, off(12, 4), 3)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(8, 4))
        .unit(3, ME, UnitKind::Spearman, off(12, 4))
        .unit(4, ME, UnitKind::Spearman, off(4, 5))
        .build();
    crate::fixture::begin_great_deed(&mut view);
    view.turn = 120;
    view.players[0].faction_goal_done = false;
    view.research.known.push(TechId::Currency);
    view.economy.gold = 500;
    view.economy.gold_per_turn.total = 20;
    let office = ProductionItem::Building {
        building: BuildingKind::Market,
    };
    view.cities[0]
        .detail
        .as_mut()
        .unwrap()
        .buildings
        .push(BuildingKind::Market);
    view.cities[1]
        .detail
        .as_mut()
        .unwrap()
        .buildings
        .push(BuildingKind::Market);
    let detail = view.cities[2].detail.as_mut().unwrap();
    let mut option = detail.options[0].clone();
    option.item = office;
    option.cost = 60;
    option.turns = 10;
    option.buy_cost = Some(120);
    option.buy_block = None;
    detail.options.push(option);

    let mut easy =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    easy.difficulty = AiDifficulty::Easy;
    easy.decisions.india_diwan_commit = 1;
    easy.plan_faction_goal();
    assert!(
        easy.orders.is_empty(),
        "Easy India must not route missing Revenue Offices through plan_faction_goal"
    );

    let mut normal =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    normal.difficulty = AiDifficulty::Normal;
    normal.decisions.india_diwan_commit = 1;
    normal.plan_faction_goal();
    assert!(
        normal.orders.iter().any(|order| matches!(
            order,
            Order::BuyItem { city, item } | Order::SetProduction { city, item }
                if *city == view.cities[2].id && *item == office
        )),
        "Normal India should buy or build the final missing Revenue Office: {:?}",
        normal.orders
    );
}
