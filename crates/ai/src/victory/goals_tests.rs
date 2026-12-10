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
    view.turn = 100;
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
    planner.difficulty = AiDifficulty::Hard;
    planner.decisions.india_diwan_commit = 1;
    planner.plan_faction_goal();
    assert!(planner.orders.iter().any(|order| matches!(order,
        Order::SetProduction { item, .. } if *item == diwan)));
}

#[test]
fn hard_india_routes_final_missing_offices_through_faction_goal() {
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
    view.turn = 60;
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

    let mut normal =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    normal.difficulty = AiDifficulty::Normal;
    normal.decisions.india_diwan_commit = 1;
    normal.plan_faction_goal();
    assert!(
        normal.orders.is_empty(),
        "Normal India must not route missing Revenue Offices through plan_faction_goal"
    );

    let mut hard =
        crate::scripted::Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
    hard.difficulty = AiDifficulty::Hard;
    hard.decisions.india_diwan_commit = 1;
    hard.plan_faction_goal();
    assert!(
        hard.orders.iter().any(|order| matches!(
            order,
            Order::BuyItem { city, item } | Order::SetProduction { city, item }
                if *city == view.cities[2].id && *item == office
        )),
        "Hard India should buy or build the final missing Revenue Office: {:?}",
        hard.orders
    );
}

#[test]
fn hard_germany_routes_missing_ruhr_foundries_through_faction_goal() {
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::resources::{Resource, SupplyView};
    use legatum_core::{
        AiDifficulty, BuildingKind, Faction, Order, ProductionItem, TechId, UnitKind,
    };

    let mut view = ViewBuilder::new(24, 16)
        .faction(Faction::Germany)
        .city(1, ME, off(4, 4), 4)
        .city(2, ME, off(8, 4), 4)
        .city(3, ME, off(12, 4), 4)
        .city(4, ME, off(16, 4), 4)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(8, 4))
        .unit(3, ME, UnitKind::Spearman, off(12, 4))
        .unit(4, ME, UnitKind::Spearman, off(16, 4))
        .unit(5, ME, UnitKind::Spearman, off(4, 5))
        .build();
    view.turn = 100;
    view.players[0].faction_goal_done = false;
    view.research.known.push(TechId::IronWorking);
    view.economy.gold = 900;
    view.economy.gold_per_turn.total = 30;
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    for city in &mut view.cities[..3] {
        city.detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Forge);
    }
    let detail = view.cities[3].detail.as_mut().unwrap();
    detail.buildings.push(BuildingKind::Workshop);
    let mut option = detail.options[0].clone();
    option.item = forge;
    option.cost = 320;
    option.turns = 12;
    option.buy_cost = Some(400);
    option.buy_block = None;
    detail.options.push(option);

    // Without spare Iron, Hard Germany does not emit a foundry step.
    let mut no_iron = Planner::new(
        &view,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    no_iron.difficulty = AiDifficulty::Hard;
    no_iron.plan_faction_goal();
    assert!(no_iron.orders.is_empty(), "must skip when spare Iron is 0");

    view.supply.push(SupplyView {
        resource: Resource::Iron,
        revealed_by: None,
        revealed: true,
        supplied: Default::default(),
        deposits: vec![],
        used: Default::default(),
        idle: vec![],
        held: vec![],
        spare: 3,
    });
    let mut normal = Planner::new(
        &view,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    normal.difficulty = AiDifficulty::Normal;
    normal.plan_faction_goal();
    assert!(normal.orders.is_empty(), "Normal Germany stays untouched");

    let mut hard = Planner::new(
        &view,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    hard.difficulty = AiDifficulty::Hard;
    hard.plan_faction_goal();
    assert!(
        hard.orders.iter().any(|o| matches!(
            o,
            Order::BuyItem { city, item } | Order::SetProduction { city, item }
                if *city == view.cities[3].id && *item == forge
        )),
        "Hard Germany should buy/build the final Ruhr Foundry: {:?}",
        hard.orders
    );
}
