use super::placement::{self, CLEAR_RADIUS, IRON_MAX_DISTANCE, IRON_MIN_DISTANCE, nearest_start};
use super::*;
use crate::game::spawn_unit;
use crate::industry::SupplyKind;
use crate::mapgen;
use crate::orders::Order;
use crate::rules::cities::tests::test_game;
use crate::rules::test_support::stock;
use crate::state::GameSetup;
use crate::stockpile::{StockpileView, held, start_blocker};
use crate::view::player_view;
use crate::{resolve_turn, validate_orders};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const PIKEMAN: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Pikeman,
};
const SPEARMAN: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Spearman,
};
const WALLS: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Walls,
};

fn at(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

fn orders(p: PlayerId, os: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(p, os)])
}

/// P0 (Byzantium, no yield bonuses) with a city at (5,5) that owns an Iron tile, knows
/// Ballistics (and so Fabrication), and has gold for upkeep.
fn iron_game() -> (GameState, CityId, Hex) {
    let mut s = test_game(&[(Faction::Byzantium, 0), (Faction::Byzantium, 1)]);
    let id = crate::rules::test_support::city(&mut s, 0, at(5, 5), 3);
    // A rival city keeps the game going (an empty empire is eliminated on the first turn).
    crate::rules::test_support::city(&mut s, 1, at(16, 2), 1);
    let iron = at(6, 5);
    s.map.get_mut(iron).unwrap().resource = Some(Resource::Iron);
    let p = s.player_mut(P0);
    p.techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Masonry,
        TechId::Feudalism,
    ]);
    p.gold = 1000;
    (s, id, iron)
}

/// `iron_game` for Switzerland: Byzantium's levy cap of 2 would stop a third Pikeman.
fn swiss_iron_game() -> (GameState, CityId, Hex) {
    let (mut s, id, iron) = iron_game();
    s.player_mut(P0).faction = Faction::Switzerland;
    (s, id, iron)
}

fn iron_view(s: &GameState) -> StockpileView {
    player_view(s, P0)
        .stockpiles
        .iter()
        .find(|x| x.kind == SupplyKind::Iron)
        .unwrap()
        .clone()
}

fn iron(s: &GameState) -> i32 {
    held(s.player(P0), SupplyKind::Iron)
}

fn give(s: &mut GameState, city: CityId, building: BuildingKind) {
    crate::economy::install_building(s.cities.get_mut(&city).unwrap(), building);
}

const FORGE: BuildingKind = BuildingKind::Forge;
const FACTORY: BuildingKind = BuildingKind::Factory;

#[test]
fn income_needs_the_tech_the_border_and_a_mine() {
    let (mut s, _, iron) = iron_game();
    s.player_mut(P0).techs.clear();
    let row = iron_view(&s);
    assert!(!row.revealed, "hidden until Iron Working");
    assert_eq!(row.revealed_by, Some(TechId::IronWorking));
    assert_eq!(row.income.total, 0);

    s.player_mut(P0).techs.insert(TechId::IronWorking);
    let row = iron_view(&s);
    assert!(row.revealed);
    assert_eq!(
        row.income.parts,
        [("Iron near City 1 (needs a Mine)".to_string(), 0)]
    );
    assert_eq!((row.held, row.income.total), (0, 0));

    s.map.get_mut(iron).unwrap().improved = true;
    let mined = SUPPLY_PER_MINE;
    let row = iron_view(&s);
    assert_eq!(
        row.income.parts,
        [("Iron near City 1, with a Mine".to_string(), mined)]
    );
    assert_eq!(row.income.total, mined);
    assert_eq!(row.deposits[0].supply, mined);

    // Outside the border it pays nothing, even with the tech.
    s.map.get_mut(iron).unwrap().owner = None;
    assert_eq!(iron_view(&s).income.total, 0);
    s.map.get_mut(iron).unwrap().owner = Some(P0);
    assert_eq!(iron_view(&s).income.total, mined);
}

#[test]
fn a_pikeman_starts_only_with_ten_iron_and_says_why_not() {
    let (mut s, id, _) = swiss_iron_game();
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    stock(&mut s, P0, &[(SupplyKind::Iron, 4)]);
    let reason = start_blocker(&s, &s.cities[&id], PIKEMAN).unwrap();
    assert_eq!(
        reason,
        "Needs 10 Iron: you have 4. +1\u{a0}a\u{a0}turn, ready in 6 turns."
    );
    let v = player_view(&s, P0);
    let option = v.cities[0]
        .detail
        .as_ref()
        .unwrap()
        .options
        .iter()
        .find(|o| o.item == PIKEMAN)
        .expect("still listed, with its blocker");
    assert_eq!(option.resource_blocker.as_deref(), Some(reason.as_str()));
    assert_eq!(option.supply_need, Some(Resource::Iron));
    let errors = validate_orders(
        &s,
        P0,
        &[Order::SetProduction {
            city: id,
            item: PIKEMAN,
        }],
    );
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("Needs 10 Iron"), "{errors:?}");
    // "Ready in 6 turns" is true.
    for turn in 1..=6 {
        s = resolve_turn(&s, &BTreeMap::new()).0;
        let ready = start_blocker(&s, &s.cities[&id], PIKEMAN).is_none();
        assert_eq!(ready, turn == 6, "turn {turn}");
    }

    // No deposit at all: say how to get one.
    stock(&mut s, P0, &[]);
    s.map.get_mut(at(6, 5)).unwrap().resource = None;
    assert_eq!(
        start_blocker(&s, &s.cities[&id], PIKEMAN).unwrap(),
        "Needs 10 Iron: you have 0. Bring an Iron deposit inside your borders and build a Mine on it."
    );
    // Not yet revealed.
    s.player_mut(P0).techs.remove(&TechId::IronWorking);
    assert_eq!(
        start_blocker(&s, &s.cities[&id], PIKEMAN).unwrap(),
        "Needs 10 Iron: you have 0. Iron Working reveals Iron on the map."
    );
}

#[test]
fn a_build_in_progress_holds_its_iron_and_gives_it_back_when_replaced() {
    let (mut s, a, _) = swiss_iron_game();
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    let b = crate::rules::test_support::city(&mut s, 0, at(12, 12), 3);
    let c = crate::rules::test_support::city(&mut s, 0, at(12, 6), 3);
    let start = |city| Order::SetProduction {
        city,
        item: PIKEMAN,
    };
    stock(&mut s, P0, &[(SupplyKind::Iron, 20)]);
    let errors = validate_orders(&s, P0, &[start(a), start(b), start(c)]);
    assert_eq!(errors.iter().map(|e| e.index).collect::<Vec<_>>(), vec![2]);
    assert!(errors[0].message.contains("you have 0 free"), "{errors:?}");
    assert!(
        errors[0].message.contains("cannot start Reisläufer"),
        "{errors:?}"
    );
    let (mut next, _) = resolve_turn(&s, &orders(P0, vec![start(a), start(b)]));
    let row = iron_view(&next);
    assert_eq!((row.held, row.set_aside, row.free()), (21, 20, 1));
    // The city's own build doesn't block itself, and replacing it frees its Iron.
    assert_eq!(start_blocker(&next, &next.cities[&a], PIKEMAN), None);
    let swap = vec![
        Order::SetProduction {
            city: a,
            item: WALLS,
        },
        start(c),
    ];
    assert!(validate_orders(&next, P0, &swap).is_empty());
    let (swapped, _) = resolve_turn(&next, &orders(P0, swap));
    assert_eq!(swapped.cities[&c].producing, Some(PIKEMAN));
    let row = iron_view(&swapped);
    assert_eq!((row.held, row.set_aside), (22, 20), "nothing is lost");
    // The finished Pikeman is paid for, once.
    next.cities.get_mut(&a).unwrap().production_stored = 10_000;
    let (done, _) = resolve_turn(&next, &BTreeMap::new());
    assert_eq!(done.units_of(P0).count(), 1);
    let row = iron_view(&done);
    assert_eq!((row.held, row.set_aside), (12, 10));
}

#[test]
fn the_forge_costs_iron_and_the_factory_coal() {
    let (mut s, id, _) = iron_game();
    let coal = at(4, 5);
    s.map.get_mut(coal).unwrap().resource = Some(Resource::Coal);
    s.player_mut(P0)
        .techs
        .extend([TechId::IronWorking, TechId::Industrialization]);
    s.cities.get_mut(&id).unwrap().population = 8;
    give(&mut s, id, BuildingKind::Workshop);
    assert_eq!(
        crate::view::player_view(&s, P0).cities[0]
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| o.item == ProductionItem::Building { building: FORGE })
            .and_then(|o| o.supply_need),
        Some(Resource::Iron)
    );
    assert_eq!(
        item_need(ProductionItem::Building { building: FACTORY }),
        Some(Resource::Coal)
    );
    assert_eq!(item_need(WALLS), None);
    assert_eq!(
        item_need(ProductionItem::Building {
            building: BuildingKind::Workshop
        }),
        None
    );
    assert_eq!(
        item_need(ProductionItem::Building {
            building: BuildingKind::Granary
        }),
        None
    );
}

#[test]
fn a_queued_pikeman_waits_for_iron_and_starts_when_there_is_enough() {
    let (mut s, id, _) = swiss_iron_game();
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    stock(&mut s, P0, &[(SupplyKind::Iron, 7)]);
    // Queuing behind other work is allowed before there is Iron for it.
    let os = orders(
        P0,
        vec![Order::SetProductionQueue {
            city: id,
            queue: vec![SPEARMAN, PIKEMAN],
        }],
    );
    assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
    let (mut next, _) = resolve_turn(&s, &os);
    assert_eq!(next.cities[&id].producing, Some(SPEARMAN));
    assert_eq!(iron(&next), 8);
    next.cities.get_mut(&id).unwrap().production_stored = 100;
    let (after, events) = resolve_turn(&next, &BTreeMap::new());
    assert_eq!(after.cities[&id].producing, None);
    assert_eq!(after.cities[&id].production_queue, vec![PIKEMAN]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::OrderFailed { reason, .. }
                if reason.contains("Needs 10 Iron") && reason.contains("kept in queue")
        )),
        "{events:?}"
    );
    // 9, then 10: the queue starts it on the turn after there are 10.
    let (waiting, _) = resolve_turn(&after, &BTreeMap::new());
    assert_eq!((iron(&waiting), waiting.cities[&id].producing), (10, None));
    let (started, _) = resolve_turn(&waiting, &BTreeMap::new());
    assert_eq!(started.cities[&id].producing, Some(PIKEMAN));
}

#[test]
fn buying_a_pikeman_pays_ten_iron_at_once() {
    let (mut s, id, _) = swiss_iron_game();
    stock(&mut s, P0, &[(SupplyKind::Iron, 9)]);
    let reason = crate::economy::buy_blocker(&s, &s.cities[&id], PIKEMAN).unwrap();
    assert!(reason.starts_with("Needs 10 Iron: you have 9."), "{reason}");
    stock(&mut s, P0, &[(SupplyKind::Iron, 15)]);
    let buy = orders(
        P0,
        vec![Order::BuyItem {
            city: id,
            item: PIKEMAN,
        }],
    );
    assert!(validate_orders(&s, P0, &buy[&P0]).is_empty());
    let (next, _) = resolve_turn(&s, &buy);
    assert_eq!(next.units_of(P0).count(), 1);
    assert_eq!(iron(&next), 15 - 10);
}

#[test]
fn upgrades_into_classical_units_take_iron_in_list_order() {
    let (mut s, id, _) = swiss_iron_game();
    // Keep the line at its Classical form; Feudalism would make one order reach Pikeman.
    s.player_mut(P0).techs.remove(&TechId::Feudalism);
    s.player_mut(P0).techs.insert(TechId::Mathematics);
    stock(&mut s, P0, &[(SupplyKind::Iron, 20)]);
    let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 4));
    let b = spawn_unit(&mut s, P0, UnitKind::Spearman, at(4, 5));
    let c = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 6));
    let v = player_view(&s, P0);
    let unit = v.units.iter().find(|u| u.id == a).unwrap();
    assert_eq!(unit.upgrade_need, Some(Resource::Iron));
    let os = vec![
        Order::UpgradeUnit { unit: a },
        Order::UpgradeUnit { unit: b },
        Order::UpgradeUnit { unit: c },
    ];
    let errors = validate_orders(&s, P0, &os);
    assert_eq!(errors.iter().map(|e| e.index).collect::<Vec<_>>(), vec![2]);
    assert!(
        errors[0].message.contains("needs 10 Iron: you have 0."),
        "{errors:?}"
    );
    // Production sees the Iron the upgrades took.
    let mixed = vec![
        Order::UpgradeUnit { unit: a },
        Order::UpgradeUnit { unit: b },
        Order::SetProduction {
            city: id,
            item: PIKEMAN,
        },
    ];
    let errors = validate_orders(&s, P0, &mixed);
    assert_eq!(errors.iter().map(|e| e.index).collect::<Vec<_>>(), vec![2]);
    let (next, _) = resolve_turn(&s, &orders(P0, os[..2].to_vec()));
    assert_eq!(next.units[&a].kind, UnitKind::Phalangite);
    assert_eq!(next.units[&b].kind, UnitKind::Phalangite);
    assert_eq!(iron(&next), 0);
    let err = crate::rules::units::check_upgrade(&next, P0, c, 1000).unwrap_err();
    assert!(
        err.starts_with("upgrading to Phalangite: needs 10 Iron: you have 0."),
        "{err}"
    );
}

#[test]
fn worked_resources_add_their_bonus_and_strategic_ones_only_once_known() {
    let (mut s, id, iron) = iron_game();
    // Everything around the Iron tile is ocean (a city works all its owned tiles in range).
    s.cities.get_mut(&id).unwrap().population = 1;
    for h in at(5, 5).within(2) {
        if h != at(5, 5) && h != iron {
            s.map.get_mut(h).unwrap().terrain = Terrain::Ocean;
        }
    }
    s.map.get_mut(iron).unwrap().terrain = Terrain::Hills;
    let y = crate::economy::city_yields(&s, &s.cities[&id]);
    assert!(y.worked.contains(&iron), "{:?}", y.worked);
    // A resource yields nothing until the tile is improved.
    assert!(y.sources.iter().all(|x| !x.label.starts_with("Resources")));
    s.map.get_mut(iron).unwrap().improved = true;
    let y = crate::economy::city_yields(&s, &s.cities[&id]);
    let part = y
        .sources
        .iter()
        .find(|x| x.label == "Resources: Iron (Deep Mine)")
        .unwrap();
    assert_eq!(part.yields, Yields::new(0, 2, 0, 0));
    s.player_mut(P0).techs.clear();
    let y = crate::economy::city_yields(&s, &s.cities[&id]);
    assert!(y.sources.iter().all(|x| !x.label.starts_with("Resources")));
    // A bonus resource works without any technology.
    s.map.get_mut(iron).unwrap().resource = Some(Resource::Copper);
    let y = crate::economy::city_yields(&s, &s.cities[&id]);
    let part = y
        .sources
        .iter()
        .find(|x| x.label == "Resources: Copper (Mine)")
        .unwrap();
    assert_eq!(part.yields, Yields::new(0, 0, 2, 0));
}

#[test]
fn views_show_strategic_resources_only_to_empires_that_know_them() {
    let (mut s, _, iron) = iron_game();
    let wheat = at(4, 5);
    s.map.get_mut(wheat).unwrap().resource = Some(Resource::Wheat);
    let far = at(15, 15);
    s.map.get_mut(far).unwrap().resource = Some(Resource::Coal);
    crate::visibility::update_explored(&mut s);
    let v0 = player_view(&s, P0);
    assert_eq!(v0.tile(iron).unwrap().resource, Some(Resource::Iron));
    assert_eq!(v0.tile(wheat).unwrap().resource, Some(Resource::Wheat));
    assert_eq!(v0.tile(far).unwrap().resource, None, "unexplored");
    // P1 has explored the same tiles but not Fabrication: Iron stays hidden, Wheat doesn't.
    for i in 0..s.map.len() {
        s.player_mut(P1).explored.set(i);
    }
    let v1 = player_view(&s, P1);
    assert!(v1.tile(iron).unwrap().explored);
    assert_eq!(v1.tile(iron).unwrap().resource, None);
    assert_eq!(v1.tile(wheat).unwrap().resource, Some(Resource::Wheat));
    assert_eq!(
        v1.tile(far).unwrap().resource,
        None,
        "Coal needs Industrialization"
    );
    s.player_mut(P1).techs.insert(TechId::IronWorking);
    s.player_mut(P1).techs.insert(TechId::Industrialization);
    let v1 = player_view(&s, P1);
    assert!(!v1.tile(far).unwrap().visible, "remembered like terrain");
    assert_eq!(v1.tile(far).unwrap().resource, Some(Resource::Coal));
    assert_eq!(v1.tile(iron).unwrap().resource, Some(Resource::Iron));
}

#[test]
fn a_new_source_is_announced_to_its_team_only() {
    let (mut s, id, _) = iron_game();
    s.player_mut(P0).techs.extend(crate::eras::era_techs(0));
    s.player_mut(P0).techs.remove(&TechId::IronWorking);
    s.player_mut(P0).researching = Some(TechId::IronWorking);
    s.player_mut(P0).research_queue = vec![TechId::IronWorking];
    s.player_mut(P0).science_stored = 1000;
    let (next, events) = resolve_turn(&s, &BTreeMap::new());
    assert!(next.player(P0).techs.contains(&TechId::IronWorking));
    let found: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::ResourcesRevealed { .. }))
        .collect();
    assert_eq!(
        found,
        vec![&Event::ResourcesRevealed {
            player: P0,
            resource: Resource::Iron,
            city: Some(id),
            sources: 1,
            supply: 0,
        }]
    );
    let before = player_view(&s, P1);
    let after = player_view(&next, P1);
    let seen = crate::event_visibility::visible_events(&events, &before, &after);
    assert!(
        !serde_json::to_string(&seen)
            .unwrap()
            .contains("ResourcesRevealed")
    );

    // A reveal with nothing inside the borders still says so.
    s.map.get_mut(at(6, 5)).unwrap().resource = None;
    let (_, events) = resolve_turn(&s, &BTreeMap::new());
    assert!(events.contains(&Event::ResourcesRevealed {
        player: P0,
        resource: Resource::Iron,
        city: None,
        sources: 0,
        supply: 0,
    }));
}

#[test]
fn resource_free_states_serialize_as_before() {
    let (mut s, _, iron) = iron_game();
    s.map.get_mut(iron).unwrap().resource = None;
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("\"resource\""));
    assert!(!json.contains("\"stock\""));
    // A state with nothing in store round-trips.
    let back: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back, s);
    assert!(back.player(P0).stock.is_empty());
}

fn setup(seed: u64) -> GameSetup {
    GameSetup::standard(seed, [Faction::Sparta, Faction::Byzantium])
}

#[test]
fn mapgen_places_fair_guarantees_and_late_resource_fields() {
    for seed in 1..=60 {
        let s = setup(seed);
        let (map, starts) = mapgen::generate(&s);
        mapgen::validate(&map, &starts).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        placement::validate_rivals(&map, &starts, &s)
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let land = map.tiles.iter().filter(|t| t.terrain.is_land()).count();
        let count = |r: Resource| map.tiles.iter().filter(|t| t.resource == Some(r)).count();
        let bonus: usize = [Resource::Wheat, Resource::Cattle, Resource::Stone]
            .into_iter()
            .map(count)
            .sum();
        let target = (land / placement::LAND_TILES_PER_BONUS).max(2 * starts.len());
        // Bonus resources never touch another deposit, and the era resources take room: the
        // fill reaches about three quarters of its target, and never less than 60% (Wheat, Cattle
        // and Stone; Copper has a separate placement pass and is not one of the start's food/production bonuses).
        assert!(
            bonus <= target && bonus * 5 + 10 >= target * 3,
            "seed {seed}: {bonus} bonus for {land} land"
        );
        assert!(count(Resource::Iron) >= starts.len(), "seed {seed}");
        assert!(count(Resource::Copper) >= starts.len(), "seed {seed}");
        for r in placement::FIELD_RESOURCES {
            assert_eq!(
                count(r),
                placement::field_target(land, starts.len(), r),
                "seed {seed}: {r:?}"
            );
        }
        for (seat, &start) in starts.iter().enumerate() {
            let iron = map
                .hexes()
                .filter(|&h| map.get(h).unwrap().resource == Some(Resource::Iron))
                .filter(|&h| nearest_start(&starts, h).unwrap().0 == seat)
                .map(|h| start.distance(h))
                .min()
                .unwrap();
            assert!(
                (IRON_MIN_DISTANCE..=IRON_MAX_DISTANCE).contains(&iron),
                "seed {seed}"
            );
        }
        // Nothing but a start's own guarantees lies within the clear radius of a start.
        for h in map.hexes() {
            let t = map.get(h).unwrap();
            let Some(r) = t.resource else { continue };
            let (_, d) = nearest_start(&starts, h).unwrap();
            if d <= CLEAR_RADIUS && r != Resource::Iron && r != Resource::Copper {
                assert!(d <= 2 && !is_strategic(r), "seed {seed}: {r:?} at {d}");
            }
        }
    }
}

#[test]
fn every_start_gets_the_same_quality_from_its_bonus_resources() {
    let mut fallbacks = 0;
    for seed in 1..=30 {
        let s = setup(seed);
        let (mut map, starts) = mapgen::generate(&s);
        let original: Vec<_> = map.tiles.iter().map(|t| t.resource).collect();
        let with: Vec<i32> = (0..starts.len())
            .map(|i| mapgen::start_quality(&map, &starts, &s, i))
            .collect();
        for t in &mut map.tiles {
            t.resource = None;
        }
        for (i, q) in with.iter().enumerate() {
            let without = mapgen::start_quality(&map, &starts, &s, i);
            // Every start gets two inner-ring Food/Production bonuses. Their quality gain
            // now depends on whether they improve the local Food/Production balance.
            assert!(
                (6..=18).contains(&(q - without)),
                "seed {seed}, seat {i}: {}",
                q - without
            );
            fallbacks += starts[i]
                .within(2)
                .into_iter()
                .filter(|h| original[map.index(*h).unwrap()] == Some(Resource::Copper))
                .count();
        }
    }
    assert!(fallbacks >= 30, "every start has its Copper 2 hexes out");
}

#[test]
fn placement_is_deterministic() {
    let s = setup(77);
    assert_eq!(mapgen::generate(&s), mapgen::generate(&s));
}

#[test]
fn each_era_uses_its_own_resource() {
    use UnitKind::*;
    // Turn-1 units and civilians are free; from the Classical era on a unit uses its era's.
    for free in [Spearman, Archer, Horseman, Scout, Settler] {
        assert_eq!(unit_need(free), None, "{free:?}");
    }
    for (kind, r) in [
        (Phalangite, Resource::Iron),
        (Cataphract, Resource::Iron),
        (Pikeman, Resource::Iron),
        (Knight, Resource::Iron),
        (Musketman, Resource::Niter),
        (Arquebusier, Resource::Niter),
        (Rifleman, Resource::Coal),
        (Infantry, Resource::Oil),
        (Tank, Resource::Oil),
        (Fighter, Resource::Oil),
        (Bomber, Resource::Oil),
        (HunterKiller, Resource::Silicon),
        (CombatDrone, Resource::Silicon),
    ] {
        assert_eq!(unit_need(kind), Some(r), "{kind:?}");
    }
    use BuildingKind::*;
    for (b, r) in [
        (Forge, Resource::Iron),
        (University, Resource::Iron),
        (Bank, Resource::Niter),
        (Factory, Resource::Coal),
        (StockExchange, Resource::Oil),
        (ResearchLab, Resource::Oil),
    ] {
        assert_eq!(building_need(b), Some(r), "{b:?}");
    }
    for free in [
        Granary,
        Market,
        Workshop,
        Library,
        Walls,
        Castle,
        StarFort,
        Mill,
        Supermarket,
        AirDefence,
        Roadworks,
    ] {
        assert_eq!(building_need(free), None, "{free:?}");
    }
    // An upgrade into another era's resource needs that one; within Iron it needs nothing new.
    assert_eq!(upgrade_need(Spearman), Some(Resource::Iron));
    assert_eq!(upgrade_need(Phalangite), None);
    assert_eq!(upgrade_need(Pikeman), Some(Resource::Niter));
    // Copper is a visible bonus tile that nothing costs.
    assert!(known_to(
        Default::default(),
        Resource::Copper,
        &KindSet::new()
    ));
    assert!(!is_strategic(Resource::Copper));
}

#[test]
fn stock_exchange_requires_oil_until_fusion_power() {
    let (mut s, c, _) = swiss_iron_game();
    let city = s.cities.get_mut(&c).unwrap();
    city.population = 8;
    city.buildings.insert(BuildingKind::Bank);
    city.buildings.insert(BuildingKind::StockExchange);
    assert_eq!(
        building_need_for(s.player(P0), BuildingKind::StockExchange),
        Some(Resource::Oil)
    );

    // Fusion Power releases Stock Exchange (and Factory / Research Lab) from Coal/Oil,
    // while keeping Bank's Niter requirement.
    s.player_mut(P0).techs.insert(TechId::FusionPower);
    assert_eq!(
        building_need_for(s.player(P0), BuildingKind::StockExchange),
        None
    );
    assert_eq!(building_need_for(s.player(P0), BuildingKind::Factory), None);
    assert_eq!(
        building_need_for(s.player(P0), BuildingKind::ResearchLab),
        None
    );
    assert_eq!(
        building_need_for(s.player(P0), BuildingKind::Bank),
        Some(Resource::Niter)
    );
}

#[test]
fn an_upgrade_pays_the_new_resource_and_returns_none_of_the_old() {
    let (mut s, _, _) = swiss_iron_game();
    let niter = at(4, 5);
    s.map.get_mut(niter).unwrap().resource = Some(Resource::Niter);
    s.player_mut(P0)
        .techs
        .extend([TechId::Education, TechId::Gunpowder]);
    let a = spawn_unit(&mut s, P0, UnitKind::Pikeman, at(5, 4));
    stock(
        &mut s,
        P0,
        &[(SupplyKind::Iron, 30), (SupplyKind::Niter, 10)],
    );
    let (s, _) = resolve_turn(&s, &orders(P0, vec![Order::UpgradeUnit { unit: a }]));
    assert_eq!(s.units[&a].kind, UnitKind::Musketman);
    // 10 Niter paid; the Iron is untouched, and none comes back.
    assert_eq!(held(s.player(P0), SupplyKind::Niter), 0);
    assert_eq!(iron(&s), 30);
}

#[test]
fn a_market_and_bank_do_not_need_copper() {
    let building = |building| item_need(ProductionItem::Building { building });
    assert_eq!(building(BuildingKind::Market), None);
    assert_eq!(building(BuildingKind::Bank), Some(Resource::Niter));
}

#[test]
fn later_resources_have_their_own_improvements() {
    use crate::improvements::{kind_for, name};
    assert_eq!(name(kind_for(Resource::Oil), true), "Oil Well");
    assert_eq!(name(kind_for(Resource::Niter), true), "Saltpetre Works");
    assert_eq!(name(kind_for(Resource::Silicon), true), "Quartz Mine");
    assert_eq!(
        serde_json::from_str::<Resource>("\"Lithium\"").unwrap(),
        Resource::Silicon
    );
    assert_eq!(
        serde_json::from_str::<ImprovementKind>("\"LithiumMine\"").unwrap(),
        ImprovementKind::QuartzMine
    );
    assert_eq!(name(kind_for(Resource::Iron), false), "Mine");
}

// ---- Siege (user decision 2026-10-22): an upgrade paid in Iron ----

/// `iron_game` with 20 Iron, Mathematics and two Spearmen in own land.
fn siege_game() -> (GameState, UnitId, UnitId) {
    let (mut s, _, _) = iron_game();
    s.player_mut(P0).techs.insert(TechId::Mathematics);
    stock(&mut s, P0, &[(SupplyKind::Iron, 20)]);
    let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 4));
    let b = spawn_unit(&mut s, P0, UnitKind::Spearman, at(4, 5));
    (s, a, b)
}

fn siege(unit: UnitId) -> Order {
    Order::UpgradeSiege { unit }
}

#[test]
fn siege_costs_zero_gold_and_ten_iron_and_the_unit_acts_next_turn() {
    let (mut s, a, _) = siege_game();
    s.player_mut(P0).gold = 0;
    let price = crate::rules::siege::price(&s, P0, UnitKind::Spearman).total;
    assert_eq!(price, 0, "Siege costs 0 Gold (Iron only)");
    assert_eq!(data::SIEGE_BASE_GOLD, 0);
    let os = orders(P0, vec![siege(a)]);
    assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
    let (next, events) = resolve_turn(&s, &os);
    let unit = &next.units[&a];
    assert!(unit.siege);
    assert_eq!(unit.moves_left, 0);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::SiegeBought { unit, owner, gold } if *unit == a && *owner == P0 && *gold == 0
    )));
    assert_eq!(iron(&next), 20 - 10);
    let (later, _) = resolve_turn(&next, &BTreeMap::new());
    assert_eq!(iron(&later), 10, "no upkeep");
    // It keeps Siege through an upgrade.
    let mut upgraded = next.clone();
    upgraded.units.get_mut(&a).unwrap().kind = UnitKind::Phalangite;
    assert!(upgraded.units[&a].siege);
}

#[test]
fn removing_siege_returns_its_iron_and_takes_the_units_turn() {
    let (mut s, a, b) = siege_game();
    s.units.get_mut(&a).unwrap().siege = true;
    stock(&mut s, P0, &[(SupplyKind::Iron, 5)]);
    let remove = Order::RemoveSiege { unit: a };
    // The Iron that comes back pays for another unit's Siege.
    assert!(!validate_orders(&s, P0, &[siege(b)]).is_empty());
    assert!(validate_orders(&s, P0, &[remove.clone(), siege(b)]).is_empty());
    let gold = s.player(P0).gold;
    let (next, events) = resolve_turn(&s, &orders(P0, vec![remove]));
    assert!(!next.units[&a].siege);
    assert_eq!(next.units[&a].moves_left, 0);
    assert_eq!(iron(&next), 5 + 10);
    assert!(
        events.iter().any(
            |e| matches!(e, Event::SiegeRemoved { unit, owner } if *unit == a && *owner == P0)
        )
    );
    // The same turn without the order pays the same Gold: removal is free.
    let kept = resolve_turn(&s, &Default::default()).0;
    assert_eq!(
        next.player(P0).gold - gold,
        kept.player(P0).gold - gold,
        "removing Siege costs no Gold"
    );
    // It can come back on a later turn, for the full price.
    let mut later = next.clone();
    stock(&mut later, P0, &[(SupplyKind::Iron, 9)]);
    assert!(!validate_orders(&later, P0, &[siege(a)]).is_empty());
    stock(&mut later, P0, &[(SupplyKind::Iron, 10)]);
    assert!(validate_orders(&later, P0, &[siege(a)]).is_empty());
}

#[test]
fn siege_is_removed_only_in_own_territory_and_only_when_equipped() {
    let (mut s, a, b) = siege_game();
    let refused = |s: &GameState, unit: UnitId| {
        validate_orders(s, P0, &[Order::RemoveSiege { unit }])
            .first()
            .map(|e| e.message.clone())
    };
    assert!(refused(&s, b).unwrap().contains("no Siege to remove"));
    s.units.get_mut(&a).unwrap().siege = true;
    assert_eq!(refused(&s, a), None);
    s.units.get_mut(&a).unwrap().pos = at(12, 8);
    assert!(refused(&s, a).unwrap().contains("own territory"));
}

#[test]
fn siege_takes_iron_in_list_order_and_refuses_the_one_that_does_not_fit() {
    let (mut s, a, b) = siege_game();
    let c = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 6));
    let errors = validate_orders(&s, P0, &[siege(a), siege(b), siege(c)]);
    assert_eq!(errors.iter().map(|e| e.index).collect::<Vec<_>>(), vec![2]);
    assert!(
        errors[0].message.contains("needs 10 Iron: you have 0."),
        "{errors:?}"
    );
    // 10 more Iron pay for the third.
    let mut rich = s.clone();
    stock(&mut rich, P0, &[(SupplyKind::Iron, 30)]);
    assert!(validate_orders(&rich, P0, &[siege(a), siege(b), siege(c)]).is_empty());
}

#[test]
fn siege_asks_for_mathematics_territory_iron_a_land_unit_and_only_once() {
    let (mut s, a, _) = siege_game();
    let refused = |s: &GameState, unit: UnitId| {
        validate_orders(s, P0, &[siege(unit)])
            .first()
            .map(|e| e.message.clone())
    };
    assert_eq!(refused(&s, a), None);
    // 0 Gold with enough Iron is allowed.
    let mut poor = s.clone();
    poor.player_mut(P0).gold = 0;
    assert_eq!(refused(&poor, a), None);
    // No Mathematics: no Siege, and the card says why.
    let mut early = s.clone();
    early.player_mut(P0).techs.remove(&TechId::Mathematics);
    assert!(refused(&early, a).unwrap().contains("Mathematics"));
    // Outside own land.
    let mut abroad = s.clone();
    abroad.units.get_mut(&a).unwrap().pos = at(12, 8);
    assert!(refused(&abroad, a).unwrap().contains("own territory"));
    // Scouts and Settlers take none; aircraft are not land units.
    let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(5, 6));
    assert!(refused(&s, scout).unwrap().contains("cannot have Siege"));
    // Once.
    s.units.get_mut(&a).unwrap().siege = true;
    assert!(refused(&s, a).unwrap().contains("already has Siege"));
}

#[test]
fn siege_is_built_in_from_the_industrial_era_never_bought_and_dropped_on_upgrade() {
    let (mut s, a, _) = siege_game();
    s.map.get_mut(at(4, 5)).unwrap().resource = Some(Resource::Coal);
    s.player_mut(P0).techs.extend([
        TechId::Industrialization,
        TechId::Gunpowder,
        TechId::Rifling,
    ]);
    // A Rifleman is refused in plain words, and its card offers nothing.
    let rifle = spawn_unit(&mut s, P0, UnitKind::Rifleman, at(5, 6));
    let reason = validate_orders(&s, P0, &[siege(rifle)])
        .first()
        .map(|e| e.message.clone())
        .unwrap();
    assert!(
        reason.contains(
            "Rifleman needs no Siege: it already does full damage to Walls up to level IV."
        ),
        "{reason}"
    );
    let view = player_view(&s, P0);
    let card = view.units.iter().find(|u| u.id == rifle).unwrap();
    assert!(card.siege_offer.is_none());
    assert!(!card.siege);
    // A Musketman that bought Siege upgrades into a Rifleman: the bought Siege goes, and
    // no Iron comes back.
    {
        let u = s.units.get_mut(&a).unwrap();
        u.kind = UnitKind::Musketman;
        u.siege = true;
    }
    stock(&mut s, P0, &[(SupplyKind::Coal, 10)]);
    let os = orders(P0, vec![Order::UpgradeUnit { unit: a }]);
    assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
    let (next, _) = resolve_turn(&s, &os);
    assert_eq!(next.units[&a].kind, UnitKind::Rifleman);
    assert!(!next.units[&a].siege, "built in now");
    assert_eq!(iron(&next), 0);
    assert_eq!(held(next.player(P0), SupplyKind::Coal), 0);
}

#[test]
fn siege_is_zero_gold_across_eras_and_unaffected_by_military_engineering() {
    let (mut s, _, _) = siege_game();
    for kind in [UnitKind::Spearman, UnitKind::Musketman, UnitKind::Infantry] {
        assert_eq!(data::siege_gold(kind), 0);
        let p = crate::rules::siege::price(&s, P0, kind);
        assert_eq!(p.total, 0);
        assert!(p.parts.is_empty());
    }
    s.player_mut(P0).techs.insert(TechId::MilitaryEngineering);
    let p = crate::rules::siege::price(&s, P0, UnitKind::Spearman);
    assert_eq!(p.total, 0);
    assert!(p.parts.is_empty());
}

#[test]
fn the_mongols_buy_siege_as_soon_as_they_know_mathematics() {
    let (mut s, a, _) = siege_game();
    s.player_mut(P0).faction = Faction::Mongols;
    assert!(s.era_of(P0) < 2);
    assert!(validate_orders(&s, P0, &[siege(a)]).is_empty());
}

#[test]
fn the_unit_card_offers_siege_at_zero_gold_and_reports_iron_shortage() {
    let (mut s, a, _) = siege_game();
    let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(5, 6));
    s.player_mut(P0).gold = 0;
    let view = player_view(&s, P0);
    let offer = view
        .units
        .iter()
        .find(|u| u.id == a)
        .unwrap()
        .siege_offer
        .clone()
        .unwrap();
    assert_eq!(offer.price.total, 0);
    assert_eq!(offer.blocker, None);
    assert!(!offer.waits_for_gold);
    assert!(
        view.units
            .iter()
            .find(|u| u.id == scout)
            .unwrap()
            .siege_offer
            .is_none()
    );
    // Without 10 Iron the card says so.
    let c = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 6));
    s.units.get_mut(&a).unwrap().siege = true;
    stock(&mut s, P0, &[(SupplyKind::Iron, 9)]);
    let blocked = player_view(&s, P0)
        .units
        .iter()
        .find(|u| u.id == c)
        .unwrap()
        .siege_offer
        .clone()
        .unwrap();
    assert!(
        blocked
            .blocker
            .as_ref()
            .unwrap()
            .contains("needs 10 Iron: you have 9.")
    );
    assert!(!blocked.waits_for_gold);
    // A rival sees the siege gear, never the offer.
    let rival = player_view(&s, P1);
    if let Some(u) = rival.units.iter().find(|u| u.id == a) {
        assert!(u.siege);
        assert!(u.siege_offer.is_none());
    }
}

#[test]
fn reservation_and_refusal_text_use_the_faction_name_of_the_item() {
    use crate::rules::cities::item_name_for;
    let wall = ProductionItem::Building {
        building: BuildingKind::Walls,
    };
    assert_eq!(item_name_for(Faction::Switzerland, PIKEMAN), "Reisläufer");
    assert_eq!(item_name_for(Faction::Athens, PIKEMAN), "Pikeman");
    assert_eq!(item_name_for(Faction::Rome, wall), "Castrum");
    assert_eq!(item_name_for(Faction::Athens, wall), "Walls");
}

#[test]
fn a_deposit_that_pays_nothing_says_why() {
    let (mut s, city, iron) = iron_game();
    let name = s.cities[&city].name.clone();
    assert!(iron_view(&s).hint.starts_with("Bring another Iron deposit"));
    let raider = spawn_unit(&mut s, P1, UnitKind::Spearman, iron);
    s.diplomacy = None;
    assert_eq!(
        iron_view(&s).hint,
        format!("Clear the enemy from the Iron deposit near {name} to use its Iron.")
    );
    s.units.remove(&raider);
    s.cities.get_mut(&city).unwrap().occupied_from = Some(P1);
    assert_eq!(iron_view(&s).income.total, 0);
    assert_eq!(
        iron_view(&s).hint,
        format!("You occupy {name}. Its Iron is yours only if you keep the city at Peace.")
    );
}

/// `iron_game` with a Mine on the Iron, which has dug all but `left` of a Medium deposit.
fn nearly_dug(left: i32) -> (GameState, CityId, Hex) {
    let (mut s, id, iron) = iron_game();
    let t = s.map.get_mut(iron).unwrap();
    t.improved = true;
    t.dug = DepositSize::Medium.holds() - left;
    (s, id, iron)
}

fn next(s: &GameState) -> (GameState, Vec<Event>) {
    resolve_turn(s, &BTreeMap::new())
}

#[test]
fn a_mine_takes_what_it_pays_out_of_the_ground() {
    let (s, _, iron) = nearly_dug(60);
    let before = self::iron(&s);
    let (s, _) = next(&s);
    assert_eq!(self::iron(&s), before + 1);
    assert_eq!(ground(s.map.get(iron).unwrap()).unwrap().left, 59);
    let d = iron_view(&s).deposits[0];
    assert_eq!((d.ground.left, d.turns_left), (59, Some(59)));

    // Germany is paid double for the same Iron.
    let mut s = s;
    s.player_mut(P0).faction = Faction::Germany;
    let before = self::iron(&s);
    let (s, _) = next(&s);
    assert_eq!(self::iron(&s), before + 2);
    assert_eq!(ground(s.map.get(iron).unwrap()).unwrap().left, 58);
}

#[test]
fn an_unimproved_deposit_keeps_what_it_holds() {
    let (s, _, iron) = iron_game();
    let (s, _) = next(&s);
    assert_eq!(s.map.get(iron).unwrap().dug, 0);
    let d = iron_view(&s).deposits[0];
    assert_eq!(
        (d.ground.left, d.turns_left),
        (DepositSize::Medium.holds(), None)
    );
}

#[test]
fn an_empty_deposit_is_gone_and_pays_no_more() {
    let (s, id, iron) = nearly_dug(1);
    let before = self::iron(&s);
    let (s, events) = next(&s);
    assert_eq!(self::iron(&s), before + 1, "the last one is paid");
    assert!(events.contains(&Event::DepositEmpty {
        player: P0,
        resource: Resource::Iron,
        city: Some(id),
        at: iron,
    }));
    let t = s.map.get(iron).unwrap();
    assert_eq!((t.resource, t.emptied), (None, Some(Resource::Iron)));
    assert!(iron_view(&s).deposits.is_empty());
    assert_eq!(
        player_view(&s, P0).tile(iron).unwrap().emptied,
        Some(Resource::Iron)
    );
    let (s, _) = next(&s);
    assert_eq!(self::iron(&s), before + 1);
}

#[test]
fn the_works_stay_only_where_the_land_could_hold_them() {
    for (terrain, resource, stays) in [
        (Terrain::Hills, Resource::Iron, true),
        (Terrain::Tundra, Resource::Iron, false),
        (Terrain::Desert, Resource::Oil, false),
    ] {
        let (mut s, _, h) = nearly_dug(1);
        s.player_mut(P0).techs.insert(TechId::Combustion);
        let t = s.map.get_mut(h).unwrap();
        (t.terrain, t.resource) = (terrain, Some(resource));
        let (s, _) = next(&s);
        assert_eq!(s.map.get(h).unwrap().improved, stays, "{terrain:?}");
    }
}

#[test]
fn the_report_warns_once_at_ten_turns() {
    let (mut s, id, iron) = nearly_dug(12);
    let mut warned = Vec::new();
    for _ in 0..5 {
        let (n, events) = next(&s);
        warned.extend(
            events
                .into_iter()
                .filter(|e| matches!(e, Event::DepositLow { .. })),
        );
        s = n;
    }
    let low = |left, turns| Event::DepositLow {
        player: P0,
        resource: Resource::Iron,
        city: Some(id),
        at: iron,
        left,
        turns,
    };
    assert_eq!(warned, [low(10, 10)]);

    // Steam Power doubles the digging: 15 left at 1 a turn becomes 7 turns, and that is news.
    let (mut s, _, _) = nearly_dug(15);
    s.setup.rule_experiments.industry = true;
    s.player_mut(P0).techs.insert(TechId::SteamPower);
    let dig_now = |s: &mut GameState| {
        let mut events = Vec::new();
        let deposits = vec![(P0, deposits(s, P0))];
        dig(s, &deposits, &mut events);
        events
    };
    assert_eq!(dig_now(&mut s), [low(13, 7)]);
    assert_eq!(dig_now(&mut s), []);

    // A deposit that was already low when its first Mine works, or when it changes hands, is news.
    let (mut s, _, _) = nearly_dug(5);
    assert_eq!(dig_now(&mut s), [low(4, 4)]);
    s.map.get_mut(iron).unwrap().low_warned = Some(PlayerId(1));
    assert_eq!(dig_now(&mut s), [low(3, 3)]);
}

#[test]
fn every_map_has_one_vast_deposit_of_each_kind_and_pockets_outside_the_fields() {
    for seed in 0..6 {
        let state = crate::game::new_game(&GameSetup::all_ai(seed));
        let of = |r, size| {
            let tiles = state.map.tiles.iter();
            tiles
                .filter(|t| t.resource == Some(r) && t.deposit_size == size)
                .count()
        };
        for r in Resource::STRATEGIC {
            assert_eq!(of(r, DepositSize::Vast), 1, "seed {seed} {r:?}");
            assert!(of(r, DepositSize::Large) > 0, "seed {seed} {r:?}");
            assert!(of(r, DepositSize::Small) > 0, "seed {seed} {r:?}");
        }
    }
}

fn industry_iron_game(left: i32, terrain: Terrain) -> (GameState, CityId, Hex) {
    let (mut s, id, iron) = nearly_dug(left);
    s.setup.rule_experiments.industry = true;
    s.player_mut(P0).techs.insert(TechId::Mining);
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    s.map.get_mut(iron).unwrap().terrain = terrain;
    (s, id, iron)
}

#[test]
fn partly_dug_deposit_gains_50_and_resets_low_warning() {
    let (mut s, id, iron) = industry_iron_game(8, Terrain::Hills);
    s.map.get_mut(iron).unwrap().low_warned = Some(P0);

    let mut events = Vec::new();
    crate::eras::learn(&mut s, P0, TechId::Metallurgy, &mut events);

    let t = s.map.get(iron).unwrap();
    assert_eq!(t.dug, DepositSize::Medium.holds() - 8 - REPLENISH_AMOUNT);
    assert_eq!(ground(t).unwrap().left, 58);
    assert_eq!(t.low_warned, None, "10-turn warning resets on replenish");
    assert!(events.contains(&Event::DepositsReplenished {
        player: P0,
        tech: TechId::Metallurgy,
        resource: Resource::Iron,
        deposits: 1,
        revived: 0,
        amount: REPLENISH_AMOUNT,
    }));

    // Later, when it drops to 10 left again, DepositLow fires anew.
    s.map.get_mut(iron).unwrap().dug = DepositSize::Medium.holds() - 11;
    let (_, events) = next(&s);
    assert!(events.contains(&Event::DepositLow {
        player: P0,
        resource: Resource::Iron,
        city: Some(id),
        at: iron,
        left: 10,
        turns: 10,
    }));
}

#[test]
fn empty_deposit_on_hills_revives_and_pays_at_once_without_duplicate_reveal() {
    let (s, id, iron) = industry_iron_game(1, Terrain::Hills);
    // Exhaust the deposit on turn 1.
    let (mut s, _) = next(&s);
    let t = s.map.get(iron).unwrap();
    assert_eq!(
        (t.resource, t.emptied, t.improved),
        (None, Some(Resource::Iron), true)
    );

    // Finish Metallurgy during resolve_turn so announce() also runs.
    for tech in TechId::ALL {
        if crate::eras::era_of_tech(tech) < crate::eras::era_of_tech(TechId::Metallurgy) {
            s.player_mut(P0).techs.insert(tech);
        }
    }
    s.player_mut(P0).researching = Some(TechId::Metallurgy);
    s.player_mut(P0).science_stored = 10_000;
    let before_iron = self::iron(&s);
    let (s, events) = next(&s);

    let t = s.map.get(iron).unwrap();
    assert_eq!(t.resource, Some(Resource::Iron));
    assert_eq!(t.emptied, None);
    assert_eq!(t.deposit_size, DepositSize::Small);
    // Paid 1 Iron at the end of the very same turn (50 revived - 1 dug = 49 left).
    assert_eq!(self::iron(&s), before_iron + 1);
    assert_eq!(ground(t).unwrap().left, DepositSize::Small.holds() - 1);
    assert!(events.contains(&Event::DepositsReplenished {
        player: P0,
        tech: TechId::Metallurgy,
        resource: Resource::Iron,
        deposits: 1,
        revived: 1,
        amount: REPLENISH_AMOUNT,
    }));
    assert!(
        !events.iter().any(|e| matches!(
            e,
            Event::ResourcesRevealed {
                player,
                resource: Resource::Iron,
                city,
                ..
            } if *player == P0 && *city == Some(id)
        )),
        "revived deposit must not emit duplicate ResourcesRevealed: {events:?}"
    );
}

#[test]
fn empty_deposit_on_forest_or_tundra_revives_and_waits_for_mine() {
    for (terrain, resource, tech) in [
        (Terrain::Tundra, Resource::Iron, TechId::Metallurgy),
        (Terrain::Forest, Resource::Coal, TechId::SteamPower),
    ] {
        let (mut s, _, h) = industry_iron_game(1, terrain);
        s.map.get_mut(h).unwrap().resource = Some(resource);
        let (mut s, _) = next(&s);
        let t = s.map.get(h).unwrap();
        assert_eq!(
            (t.resource, t.emptied, t.improved),
            (None, Some(resource), false)
        );

        let mut events = Vec::new();
        crate::eras::learn(&mut s, P0, tech, &mut events);
        let t = s.map.get(h).unwrap();
        assert_eq!(t.resource, Some(resource));
        assert_eq!(t.emptied, None);
        assert_eq!(t.deposit_size, DepositSize::Small);
        assert_eq!(t.dug, 0);
        assert!(!t.improved);

        let kind = SupplyKind::from_resource(resource).unwrap();
        let before = held(s.player(P0), kind);
        let (s, _) = next(&s);
        assert_eq!(
            held(s.player(P0), kind),
            before,
            "{terrain:?} {resource:?} must wait for a new Mine"
        );
        assert_eq!(ground(s.map.get(h).unwrap()).unwrap().left, 50);
    }
}

#[test]
fn untouched_deposit_goes_above_its_size_and_survives_save_load() {
    let (mut s, _, iron) = industry_iron_game(DepositSize::Medium.holds(), Terrain::Hills);
    s.map.get_mut(iron).unwrap().improved = false;
    assert_eq!(s.map.get(iron).unwrap().dug, 0);

    let mut events = Vec::new();
    crate::eras::learn(&mut s, P0, TechId::Metallurgy, &mut events);
    crate::eras::learn(&mut s, P0, TechId::SteamPower, &mut events);
    crate::eras::learn(&mut s, P0, TechId::Electricity, &mut events);

    let t = s.map.get(iron).unwrap();
    assert_eq!(t.dug, -3 * REPLENISH_AMOUNT);
    assert_eq!(
        ground(t).unwrap().left,
        DepositSize::Medium.holds() + 3 * REPLENISH_AMOUNT
    );

    // Save/load round-trip and validation must accept negative dug.
    let json = serde_json::to_string(&s).unwrap();
    let loaded: GameState = serde_json::from_str(&json).unwrap();
    crate::validation::check_state(&loaded).expect("negative dug from replenishment validates");
    assert_eq!(
        ground(loaded.map.get(iron).unwrap()).unwrap(),
        Ground {
            size: DepositSize::Medium,
            left: 250,
        }
    );

    // Captured untouched deposit refilled by a second owner also validates.
    let mut captured = loaded;
    captured.map.get_mut(iron).unwrap().owner = Some(P1);
    captured.player_mut(P1).techs.insert(TechId::Mining);
    crate::eras::learn(&mut captured, P1, TechId::Metallurgy, &mut Vec::new());
    assert_eq!(captured.map.get(iron).unwrap().dug, -4 * REPLENISH_AMOUNT);
    crate::validation::check_state(&captured).expect("captured refilled deposit validates");
}

#[test]
fn replenish_tech_never_applies_twice_and_skips_non_industry_and_oil() {
    let (mut s, id, iron) = industry_iron_game(DepositSize::Medium.holds(), Terrain::Hills);
    s.map.get_mut(iron).unwrap().improved = false;
    let city_pos = s.cities[&id].pos;
    let oil = s
        .map
        .hexes()
        .find(|&h| {
            let t = s.map.get(h).unwrap();
            t.owner == Some(P0) && t.resource.is_none() && h != city_pos
        })
        .expect("owned tile");
    s.player_mut(P0).techs.insert(TechId::Combustion);
    let ot = s.map.get_mut(oil).unwrap();
    ot.resource = Some(Resource::Oil);
    ot.deposit_size = DepositSize::Medium;
    ot.dug = 20;

    // Applying Electricity twice for the same empire only adds 50 once, and never touches Oil.
    let mut e1 = Vec::new();
    crate::eras::learn(&mut s, P0, TechId::Electricity, &mut e1);
    assert_eq!(s.map.get(iron).unwrap().dug, -REPLENISH_AMOUNT);
    assert_eq!(s.map.get(oil).unwrap().dug, 20, "Oil is not replenished");
    assert_eq!(
        e1.iter()
            .filter(|e| matches!(e, Event::DepositsReplenished { .. }))
            .count(),
        1
    );

    let mut e2 = Vec::new();
    crate::eras::learn(&mut s, P0, TechId::Electricity, &mut e2);
    assert_eq!(
        s.map.get(iron).unwrap().dug,
        -REPLENISH_AMOUNT,
        "same tech must never apply twice"
    );
    assert!(
        !e2.iter()
            .any(|e| matches!(e, Event::DepositsReplenished { .. }))
    );

    // Non-industry mode does not replenish.
    let (mut non_ind, _, iron2) = nearly_dug(60);
    non_ind.setup.rule_experiments.industry = false;
    let before_dug = non_ind.map.get(iron2).unwrap().dug;
    crate::eras::learn(&mut non_ind, P0, TechId::Metallurgy, &mut Vec::new());
    assert_eq!(non_ind.map.get(iron2).unwrap().dug, before_dug);
}

#[test]
fn standard_maps_average_around_18_to_19_iron_deposits_at_36_tiles_per_deposit() {
    let mut total = 0usize;
    let seeds = 20u64;
    for seed in 0..seeds {
        let mut setup = GameSetup::all_ai(seed);
        setup.width = 48;
        setup.height = 32;
        let state = crate::game::new_game(&setup);
        let iron = state
            .map
            .tiles
            .iter()
            .filter(|t| t.resource == Some(Resource::Iron))
            .count();
        assert!(
            (13..=22).contains(&iron),
            "seed {seed}: unexpected Iron count {iron}"
        );
        total += iron;
    }
    let avg = total as f64 / seeds as f64;
    assert!(
        (17.5..=20.0).contains(&avg),
        "expected ~18.8 avg Iron deposits at 36 tiles/deposit, got {avg:.2}"
    );
}
