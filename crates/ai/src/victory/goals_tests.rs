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
        AiDifficulty as D, BuildingKind as B, Faction, Order, ProductionItem, TechId, UnitKind,
    };

    let mut b = ViewBuilder::new(24, 16).faction(Faction::Germany);
    for i in 1..=4 {
        let p = off(i as i32 * 4, 4);
        b = b.city(i, ME, p, 4).unit(i, ME, UnitKind::Spearman, p);
    }
    let mut v = b.unit(5, ME, UnitKind::Spearman, off(4, 5)).build();
    (v.turn, v.players[0].faction_goal_done) = (100, false);
    (v.economy.gold, v.economy.gold_per_turn.total) = (900, 30);
    v.research.known.push(TechId::IronWorking);
    let forge = ProductionItem::Building { building: B::Forge };
    for c in &mut v.cities[..3] {
        c.detail.as_mut().unwrap().buildings.push(B::Forge);
    }
    let d = v.cities[3].detail.as_mut().unwrap();
    d.buildings.push(B::Workshop);
    let mut opt = d.options[0].clone();
    (opt.item, opt.cost, opt.turns, opt.buy_cost, opt.buy_block) =
        (forge, 320, 12, Some(400), None);
    d.options.push(opt);

    let run = |v: &legatum_core::view::PlayerView, diff: D| {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Germany), Faction::Germany, 7);
        p.difficulty = diff;
        p.plan_faction_goal();
        p.orders
    };
    assert!(run(&v, D::Hard).is_empty());
    v.supply.push(SupplyView {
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
    assert!(run(&v, D::Normal).is_empty());
    let orders = run(&v, D::Hard);
    assert!(orders.iter().any(|o| matches!(
        o, Order::BuyItem { city, item } | Order::SetProduction { city, item }
            if *city == v.cities[3].id && *item == forge
    )));
}

#[test]
fn hard_germany_foundry_steps_budgets_spare_iron_and_keeps_reserved_forge() {
    use crate::fixture::off;
    use legatum_core::TechId;
    use legatum_core::resources::{Resource, SupplyView};
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    let mut v = ViewBuilder::new(26, 20)
        .faction(Faction::Germany)
        .known_techs(&[TechId::IronWorking, TechId::Masonry, TechId::Writing])
        .city(1, ME, off(4, 4), 4)
        .city(2, ME, off(10, 4), 4)
        .city(3, ME, off(16, 4), 4)
        .city(4, ME, off(4, 10), 4)
        .build();
    (v.turn, v.players[0].faction_goal_done) = (100, false);
    v.cities[0]
        .detail
        .as_mut()
        .unwrap()
        .buildings
        .push(BuildingKind::Forge);
    for c in &mut v.cities[1..] {
        let d = c.detail.as_mut().unwrap();
        d.buildings.push(BuildingKind::Workshop);
    }
    v.cities[1].detail.as_mut().unwrap().producing = Some(forge);
    v.supply.push(SupplyView {
        resource: Resource::Iron,
        revealed_by: None,
        revealed: true,
        supplied: Default::default(),
        deposits: vec![],
        used: Default::default(),
        idle: vec![],
        held: vec![],
        spare: 1,
    });
    let mut p = Planner::new(
        &v,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p.difficulty = legatum_core::AiDifficulty::Hard;
    let mut steps = Vec::new();
    p.foundry_steps(&mut steps);
    assert_eq!(
        steps,
        vec![(v.cities[1].id, forge), (v.cities[2].id, forge)]
    );
}
