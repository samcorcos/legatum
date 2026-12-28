use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
use crate::{Brain, Knobs, ScriptedBrain};
use legatum_core::AiDifficulty;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, UnitKind};

const FOUNDRY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Forge,
};
const WALLS: ProductionItem = ProductionItem::Building {
    building: BuildingKind::WallsOfConstantinople,
};

fn planner(v: &PlayerView) -> Planner<'_> {
    Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 7)
}

fn brain(v: &PlayerView) -> Vec<Order> {
    let out = ScriptedBrain::with_difficulty(v.faction_of(ME), 7, ME, AiDifficulty::Hard).orders(v);
    assert_valid(v, &out);
    out
}

/// A Germany with `n` cities, every one but the last holding a Foundry.
fn germany(n: u32, last_has_factory: bool) -> PlayerView {
    let mut b = ViewBuilder::new(40, 24)
        .faction(Faction::Germany)
        .known_techs(&[legatum_core::TechId::IronWorking]);
    for i in 0..n {
        b = b.city(
            i + 1,
            ME,
            off(4 + 6 * (i as i32 % 4), 4 + 6 * (i as i32 / 4)),
            4,
        );
        b = b.unit(
            i + 1,
            ME,
            UnitKind::Spearman,
            off(4 + 6 * (i as i32 % 4), 4 + 6 * (i as i32 / 4)),
        );
    }
    let mut v = b.build();
    v.turn = 200;
    v.players[0].faction_goal_done = false;
    v.economy.gold = 5000;
    for resource in [
        legatum_core::resources::Resource::Iron,
        legatum_core::resources::Resource::Iron,
    ] {
        v.supply.push(legatum_core::resources::SupplyView {
            resource,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: vec![],
            used: Default::default(),
            idle: vec![],
            undelivered: Vec::new(),
            held: vec![],
            spare: 4,
        });
    }
    let last = n as usize - 1;
    for (i, c) in v.cities.iter_mut().enumerate() {
        let d = c.detail.as_mut().unwrap();
        d.buildings = vec![BuildingKind::Granary, BuildingKind::Workshop];
        for o in &mut d.options {
            if o.item == FOUNDRY {
                o.turns = 25;
            }
        }
        if i != last || last_has_factory {
            d.buildings.push(BuildingKind::Forge);
            d.options.retain(|o| o.item != FOUNDRY);
        }
    }
    v.players[0].cities = n;
    v
}

#[test]
fn factories_gain_goal_value_before_the_fifth_city() {
    let v = germany(3, false);
    let p = planner(&v);
    assert!(p.forge_open());
    assert_eq!(p.factory_goal_value(&v.cities[2], 40), 1500);
}

#[test]
fn the_last_missing_factory_is_worth_the_whole_goal_and_gets_started() {
    let v = germany(5, false);
    let p = planner(&v);
    assert!(p.forge_open());
    assert_eq!(p.factories_missing(), 1);
    assert!(p.factory_goal_value(&v.cities[4], 40) >= 1500 * 2);
    assert!(p.factory_completes_goal(&v.cities[4], BuildingKind::Forge));
    // Only that city can use it.
    assert_eq!(p.factory_goal_value(&v.cities[0], 40), 0);
    // Several missing: each receives a share, even if Iron Working arrives early.
    let mut many = germany(5, false);
    for c in &mut many.cities {
        let d = c.detail.as_mut().unwrap();
        d.buildings = vec![BuildingKind::Granary, BuildingKind::Workshop];
        for o in &mut d.options {
            if o.item == FOUNDRY {
                o.turns = 25;
            }
        }
    }
    many.turn = 10;
    let early = planner(&many);
    assert!(early.forge_open());
    assert_eq!(early.factory_goal_value(&many.cities[0], 40), 600);
    many.turn = 240;
    let late = planner(&many);
    assert!(late.forge_open());
    assert_eq!(late.factories_missing(), 5);
    assert!(late.factory_goal_value(&many.cities[0], 40) < p.factory_goal_value(&v.cities[4], 40));
    assert!(late.factory_goal_value(&many.cities[0], 40) >= 600);
    // The brain starts a Foundry in the city that lacks one.
    let orders = brain(&v);
    assert!(
        orders.contains(&Order::SetProduction {
            city: CityId(5),
            item: FOUNDRY
        }) || orders.contains(&Order::BuyItem {
            city: CityId(5),
            item: FOUNDRY
        }),
        "{orders:?}"
    );
}

#[test]
fn a_nearly_complete_forge_values_the_fourth_city_and_each_step() {
    let mut v = germany(3, true);
    v.economy.gold = 40;
    let poor = planner(&v);
    assert_eq!(poor.factory_goal_expansion_cost(), -3000);
    v.economy.gold = 5000;
    assert_eq!(planner(&v).factory_goal_expansion_cost(), -3000);
    // The value does not require spare Gold or supply before founding.
    v.supply
        .iter_mut()
        .find(|s| s.resource == legatum_core::resources::Resource::Iron)
        .unwrap()
        .spare = 0;
    assert_eq!(planner(&v).factory_goal_expansion_cost(), -3000);
    let last = v.cities.len() - 1;
    v.cities[last].detail.as_mut().unwrap().buildings = vec![BuildingKind::Granary];
    v.players[0].faction_goal_done = false;
    let p = planner(&v);
    assert_eq!(p.factory_goal_expansion_cost(), -2250);
    assert!(p.factory_goal_stage_value(&v.cities[last], BuildingKind::Workshop, 10) > 0);
    assert!(p.factory_goal_stage_value(&v.cities[last], BuildingKind::Forge, 10) > 0);

    assert!(p.factory_goal_supply_value(legatum_core::resources::Resource::Iron) > 0);
    // Earlier expansion gets a smaller benefit, proportional to held Foundries.
    let mut young = germany(2, false);
    young.economy.gold = 0;
    assert_eq!(planner(&young).factory_goal_expansion_cost(), -1500);
    let mut other = germany(3, true);
    other.players[0].faction = Faction::India;
    other.economy.gold = 0;
    assert_eq!(planner(&other).factory_goal_expansion_cost(), 0);
}

#[test]
fn a_sixth_city_without_a_foundry_still_needs_a_foundry_for_the_goal() {
    let v = germany(6, false);
    let p = planner(&v);
    assert_eq!(p.factory_goal_expansion_cost(), 0);
    // Five of six cities have a Ruhr Foundry: the sixth city completes the every-city goal.
    assert_eq!(p.factory_goal_value(&v.cities[5], 40), 3000);
    assert_eq!(
        p.factory_goal_stage_value(&v.cities[5], BuildingKind::Forge, 40),
        3000
    );
    assert!(p.factory_completes_goal(&v.cities[5], BuildingKind::Forge));

    // When all six cities have a Ruhr Foundry, no more Foundries are needed.
    let mut all = v.clone();
    all.cities[5]
        .detail
        .as_mut()
        .unwrap()
        .buildings
        .push(BuildingKind::Forge);
    let p = planner(&all);
    assert_eq!(p.factory_goal_value(&all.cities[5], 40), 0);
    assert_eq!(
        p.factory_goal_supply_value(legatum_core::resources::Resource::Iron),
        0
    );
    assert!(!p.factory_completes_goal(&all.cities[5], BuildingKind::Forge));
}

#[test]
fn capturing_a_city_of_a_held_forge_with_four_cities_is_worth_the_goal() {
    let mut v = ViewBuilder::new(40, 24)
        .city(1, ME, off(4, 4), 3)
        .city(2, ENEMY, off(14, 4), 4)
        .city(3, ENEMY, off(20, 4), 4)
        .city(4, ENEMY, off(26, 4), 4)
        .city(5, ENEMY, off(32, 4), 4)
        .build();
    let enemy = v.players.iter_mut().find(|p| p.id == ENEMY).unwrap();
    enemy.faction = Faction::Germany;
    enemy.cities = 4;
    enemy.vp_sources = vec![(VpSource::FactionGoal { of: ENEMY }, 2)];
    let p = planner(&v);
    assert!(p.forge_denial_value(&v.cities[1]) > 0);
    assert!(p.hoard_denial_value(&v.cities[1]) > 0);
    // A fifth city keeps a discounted denial value.
    let mut spare = v.clone();
    spare
        .players
        .iter_mut()
        .find(|p| p.id == ENEMY)
        .unwrap()
        .cities = 5;
    let spare_value = planner(&spare).forge_denial_value(&spare.cities[1]);
    assert!(spare_value > 0 && spare_value < p.forge_denial_value(&v.cities[1]));
    // Not holding it: no denial.
    let mut idle = v.clone();
    idle.players
        .iter_mut()
        .find(|p| p.id == ENEMY)
        .unwrap()
        .vp_sources
        .clear();
    assert_eq!(planner(&idle).forge_denial_value(&idle.cities[1]), 0);
}

// ---------- the Walls of Constantinople ----------

/// A Byzantium with three garrisoned cities whose capital (city 1) may build the Walls.
fn byzantium() -> PlayerView {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 4)
        .city(2, ME, off(10, 4), 4)
        .city(3, ME, off(4, 10), 4)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(10, 4))
        .unit(3, ME, UnitKind::Spearman, off(4, 10))
        .build();
    v.turn = 60;
    v.players[0].faction_goal_done = false;
    let d = v.cities[0].detail.as_mut().unwrap();
    let mut option = d.options[0].clone();
    option.item = WALLS;
    option.cost = legatum_core::data::CONSTANTINOPLE_WALLS_COST;
    option.turns = 12;
    d.options.retain(|o| {
        o.item
            == ProductionItem::Building {
                building: BuildingKind::Granary,
            }
    });
    d.options.push(option);
    v
}

#[test]
fn the_byzantium_builds_the_walls_of_constantinople_in_its_capital() {
    let v = byzantium();
    let orders = brain(&v);
    assert!(
        orders.iter().any(|o| matches!(o,
            Order::SetProduction { city, item } if *city == CityId(1) && *item == WALLS)),
        "the goal's walls outrank a Granary in the capital: {orders:?}"
    );
    // Another people values them at nothing (core never offers them one).
    let mut other = v.clone();
    other.players[0].faction = Faction::India;
    assert_eq!(
        planner(&other).constantinople_walls_value(&other.cities[0], 12),
        0
    );
}

#[test]
fn a_switched_off_goal_is_never_planned_around() {
    let mut v = germany(5, false);
    assert!(planner(&v).goal_pending());
    v.rule_experiments
        .faction_rules_off
        .insert(legatum_core::experiments::FactionRule::GermanyGoal);
    let p = planner(&v);
    assert!(!p.goal_pending());
    assert!(!p.forge_open());
    assert_eq!(p.factory_goal_value(&v.cities[4], 40), 0);
    assert_eq!(p.factory_goal_expansion_cost(), 0);
    assert_eq!(
        p.factory_goal_stage_value(&v.cities[4], BuildingKind::Forge, 10),
        0
    );
    assert_eq!(
        p.factory_goal_supply_value(legatum_core::resources::Resource::Iron),
        0
    );
    assert!(!p.factory_completes_goal(&v.cities[4], BuildingKind::Forge));
    assert_valid(&v, &brain(&v));
}
