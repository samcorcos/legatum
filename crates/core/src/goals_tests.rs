use super::*;
use crate::economy;
use crate::events::Event;
use crate::rules::cities::tests::{P0, P1, P2, at, found, test_game};
use crate::scoring;

fn factory() -> ProductionItem {
    ProductionItem::Building {
        building: BuildingKind::Forge,
    }
}

fn walls_item() -> ProductionItem {
    ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    }
}

fn run(state: &mut GameState) -> Vec<Event> {
    let mut ev = Vec::new();
    scoring::update(state, &mut ev);
    ev
}

/// The viewer's own meter: `(value, target)`.
fn pv(state: &GameState) -> (i32, i32) {
    let v = view(state, P0).expect("a meter");
    (v.value, v.target)
}

fn give_factory(state: &mut GameState, city: CityId) {
    state
        .cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::Forge);
}

/// Four Germany cities, each with a Ruhr Foundry, as P0.
fn forge(state: &mut GameState) -> Vec<CityId> {
    let ids: Vec<CityId> = (0..4)
        .map(|i| found(state, P0, at(2 + 4 * (i % 4), 2 + 8 * (i / 4))))
        .collect();
    for id in &ids {
        give_factory(state, *id);
    }
    ids
}

fn goal_vp(state: &GameState, p: PlayerId) -> Vec<PlayerId> {
    scoring::vp(state, p)
        .into_iter()
        .filter_map(|(src, _)| match src {
            VpSource::FactionGoal { of } => Some(of),
            _ => None,
        })
        .collect()
}

// ---------- Germany's Ruhr Foundries goal ----------

#[test]
fn the_ruhr_foundry_is_germanys_forge_replacement() {
    for f in Faction::ALL {
        // The Nile: Egypt has no Production, so the Workshop line, Factory included, is not its.
        assert_eq!(
            data::available_to_faction(f, factory()),
            f != Faction::Egypt,
            "{f:?}"
        );
    }
    assert_eq!(
        data::building_stats_for(Faction::Germany, BuildingKind::Forge)
            .yields
            .production,
        6
    );
    assert_eq!(
        data::building_stats_for(Faction::India, BuildingKind::Forge)
            .yields
            .production,
        3
    );
}

#[test]
fn germany_goal_requires_every_city_with_at_least_four_cities() {
    let mut s = test_game(&[(Faction::Germany, 0), (Faction::India, 1)]);
    // Three cities, all with Ruhr Foundries, is below the 4-city minimum.
    let mut ids: Vec<CityId> = (0..3)
        .map(|i| found(&mut s, P0, at(2 + 4 * i, 2)))
        .collect();
    for id in &ids {
        give_factory(&mut s, *id);
    }
    run(&mut s);
    assert!(!s.player(P0).faction_goal_done);
    assert_eq!(pv(&s), (3, 4));

    // A fourth city with a Ruhr Foundry completes the live goal.
    let fourth = found(&mut s, P0, at(14, 2));
    ids.push(fourth);
    give_factory(&mut s, fourth);
    let ev = run(&mut s);
    assert!(s.player(P0).faction_goal_done);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalCompleted {
            player: P0,
            faction: Faction::Germany,
            vp: 2,
            again: false
        }
    )));
    assert_eq!(goal_vp(&s, P0), vec![P0]);
    assert_eq!(pv(&s), (4, 4));

    // A fifth city without a Foundry breaks the live goal until it builds one.
    let fifth = found(&mut s, P0, at(6, 10));
    assert_eq!(pv(&s), (4, 5));
    let ev = run(&mut s);
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::FactionGoalLost { player: P0, .. }))
    );
    assert!(!s.player(P0).faction_goal_done);
    assert!(goal_vp(&s, P0).is_empty());

    // Building a Ruhr Foundry in the fifth city restores the goal.
    give_factory(&mut s, fifth);
    let ev = run(&mut s);
    assert!(s.player(P0).faction_goal_done);
    assert_eq!(pv(&s), (5, 5));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalCompleted {
            player: P0,
            again: true,
            ..
        }
    )));

    // Dropping below 4 cities breaks the goal even when every remaining city has a Foundry.
    s.cities.remove(&ids[1]);
    s.cities.remove(&fifth);
    let ev = run(&mut s);
    assert!(!s.player(P0).faction_goal_done);
    assert_eq!(pv(&s), (3, 4));
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::FactionGoalLost { player: P0, .. }))
    );
    assert!(goal_vp(&s, P0).is_empty());
}

#[test]
fn a_captured_factory_counts_only_for_a_germany() {
    let mut s = test_game(&[
        (Faction::Germany, 0),
        (Faction::Germany, 1),
        (Faction::India, 2),
    ]);
    let ids = forge(&mut s);
    run(&mut s);
    assert!(s.player(P0).faction_goal_done);
    // A rival Germany takes one: it keeps the Foundry, and the victim drops below 4 cities.
    s.cities.get_mut(&ids[0]).unwrap().owner = P1;
    for i in 0..3 {
        let c = found(&mut s, P1, at(2 + 4 * i, 17));
        give_factory(&mut s, c);
    }
    run(&mut s);
    assert!(!s.player(P0).faction_goal_done);
    assert!(
        s.player(P1).faction_goal_done,
        "the captured Ruhr Foundry counts"
    );
    // In India's hands it does nothing: they have no Germany goal to satisfy.
    s.cities.get_mut(&ids[1]).unwrap().owner = P2;
    assert!(!reached(&s, P2));
}

// ---------- the Walls of Constantinople ----------

#[test]
fn only_byzantium_builds_the_walls_only_in_its_first_capital_and_never_buys_them() {
    for f in Faction::ALL {
        assert_eq!(
            data::available_to_faction(f, walls_item()),
            f == Faction::Byzantium,
            "{f:?}"
        );
    }
    // The Heir is retired: no people trains him.
    let heir = ProductionItem::Unit {
        unit: UnitKind::HeirToTheThrone,
    };
    assert!(
        Faction::ALL
            .iter()
            .all(|f| !data::available_to_faction(*f, heir))
    );
    let mut s = test_game(&[(Faction::Byzantium, 0), (Faction::India, 1)]);
    let capital = found(&mut s, P0, at(3, 3));
    let other = found(&mut s, P0, at(10, 10));
    s.player_mut(P0).techs.insert(TechId::Engineering);
    s.player_mut(P0).gold = 100_000;
    assert!(s.cities[&capital].original_capital);
    assert!(economy::can_produce(&s, &s.cities[&capital], walls_item()));
    let why = economy::production_blocker(&s, &s.cities[&other], walls_item(), true).unwrap();
    assert_eq!(why, economy::CONSTANTINOPLE_ONLY);
    assert_eq!(
        economy::buy_block(&s, &s.cities[&capital], walls_item()),
        Some(economy::BuyBlock::NotBuyable)
    );
    // A moved capital is not Constantinople.
    s.cities.get_mut(&capital).unwrap().is_capital = false;
    s.cities.get_mut(&other).unwrap().is_capital = true;
    assert!(!economy::can_produce(&s, &s.cities[&other], walls_item()));
    // Nor is a rival's original capital Byzantium took.
    let rival = found(&mut s, P1, at(16, 3));
    s.cities.get_mut(&rival).unwrap().owner = P0;
    assert!(!economy::can_produce(&s, &s.cities[&rival], walls_item()));
}

#[test]
fn the_walls_score_while_they_stand_and_a_capture_destroys_them_for_good() {
    let mut s = test_game(&[(Faction::Byzantium, 0), (Faction::India, 1)]);
    let capital = found(&mut s, P0, at(3, 3));
    found(&mut s, P1, at(12, 12));
    s.player_mut(P0).techs.insert(TechId::Engineering);
    assert_eq!(pv(&s), (0, 1));
    s.cities.get_mut(&capital).unwrap().producing = Some(walls_item());
    let mut ev = Vec::new();
    crate::rules::cities::produce(&mut s, capital, 10_000, &mut ev);
    let c = &s.cities[&capital];
    assert!(c.has_constantinople_walls());
    // They raise the city's Walls at once, at the era's level and full strength.
    assert_eq!(c.wall_tier(), 1);
    assert_eq!(c.walls_hp(), crate::combat::CONSTANTINOPLE_WALLS_HP[0]);
    let ev = run(&mut s);
    assert_eq!(goal_vp(&s, P0), vec![P0]);
    assert_eq!(pv(&s), (1, 1));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalCompleted {
            player: P0,
            faction: Faction::Byzantium,
            vp: 2,
            ..
        }
    )));
    // India takes the city: the Walls are destroyed and nobody scores them.
    s.cities.get_mut(&capital).unwrap().hp = 0;
    crate::rules::battle::capture_city(&mut s, capital, P1, &mut Vec::new());
    let c = &s.cities[&capital];
    assert!(!c.has_constantinople_walls());
    assert_eq!((c.wall_tier(), c.walls_hp()), (0, 0));
    let ev = run(&mut s);
    assert!(goal_vp(&s, P0).is_empty());
    assert!(goal_vp(&s, P1).is_empty());
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalLost {
            player: P0,
            faction: Faction::Byzantium,
            ..
        }
    )));
    // Retaken, the city has no Walls of Constantinople until Byzantium builds them again.
    s.cities.get_mut(&capital).unwrap().owner = P0;
    run(&mut s);
    assert!(goal_vp(&s, P0).is_empty());
    assert!(economy::can_produce(&s, &s.cities[&capital], walls_item()));
}

// ---------- the Yam Relay Station ----------

fn hall() -> ProductionItem {
    ProductionItem::Building {
        building: BuildingKind::YamRelayStation,
    }
}

fn hall_at(state: &GameState, city: CityId) -> ProductionItem {
    ProductionItem::Wonder {
        building: BuildingKind::YamRelayStation,
        tile: state.cities[&city].pos.neighbors()[0],
    }
}

fn transfer_hall_city(state: &mut GameState, city: CityId, owner: PlayerId) {
    state.cities.get_mut(&city).unwrap().owner = owner;
    for tile in &mut state.map.tiles {
        if tile.city == Some(city) {
            tile.owner = Some(owner);
        }
    }
}

/// Build P0's Station in `city` the way production completes it.
fn raise_hall(state: &mut GameState, city: CityId) {
    let item = hall_at(state, city);
    state.cities.get_mut(&city).unwrap().producing = Some(item);
    let mut ev = Vec::new();
    crate::rules::cities::produce(state, city, 10_000, &mut ev);
}

#[test]
fn only_mongols_sees_or_builds_the_hall_and_it_is_pricey() {
    for f in Faction::ALL {
        assert_eq!(
            data::available_to_faction(f, hall()),
            f == Faction::Mongols,
            "{f:?}"
        );
    }
    assert!(
        data::building_stats_for(Faction::Mongols, BuildingKind::YamRelayStation).cost
            > data::building_stats(BuildingKind::Forge).cost
    );
    // No faction discount or surcharge touches the price.
    assert_eq!(
        data::building_stats_for(Faction::Byzantium, BuildingKind::YamRelayStation).cost,
        data::building_stats(BuildingKind::YamRelayStation).cost
    );
}

#[test]
fn one_hall_per_mongols_empire_rebuilt_only_if_it_no_longer_exists() {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    let a = found(&mut s, P0, at(3, 3));
    let b = found(&mut s, P0, at(10, 10));
    found(&mut s, P1, at(12, 3));
    assert!(economy::can_produce(&s, &s.cities[&a], hall_at(&s, a)));
    // Another city already building one blocks the second.
    let a_hall = hall_at(&s, a);
    s.cities.get_mut(&a).unwrap().producing = Some(a_hall);
    assert!(!economy::can_produce(&s, &s.cities[&b], hall_at(&s, b)));
    raise_hall(&mut s, a);
    assert_eq!(s.player(P0).hall_city, Some(a));
    assert!(data::has_building(
        &s.cities[&a].buildings,
        BuildingKind::YamRelayStation
    ));
    assert!(!economy::can_produce(&s, &s.cities[&b], hall_at(&s, b)));
    // A rival captures the Station's city: it stays standing there, so retake it.
    transfer_hall_city(&mut s, a, P1);
    let why = economy::production_blocker(&s, &s.cities[&b], hall_at(&s, b), true).unwrap();
    assert!(why.contains("retake"), "{why}");
    // Razed (a Celts capture removes the city): the Station is gone and Mongols may rebuild.
    s.cities.remove(&a);
    for tile in &mut s.map.tiles {
        if tile.city == Some(a) {
            tile.city = None;
            tile.owner = None;
            tile.landmark = None;
        }
    }
    assert!(hall_city(&s, P0).is_none());
    assert!(economy::can_produce(&s, &s.cities[&b], hall_at(&s, b)));
    raise_hall(&mut s, b);
    assert_eq!(hall_city(&s, P0).map(|c| c.id), Some(b));
}

#[test]
fn a_station_on_unclaimed_land_names_its_tile_from_a_city() {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    let a = found(&mut s, P0, at(3, 3));
    let b = found(&mut s, P0, at(8, 3));
    found(&mut s, P1, at(12, 12));
    raise_hall(&mut s, a);
    let site = hall_at(&s, a);
    // The city is razed but the Station's tile keeps its landmark, owned by nobody.
    s.cities.remove(&a);
    for tile in &mut s.map.tiles {
        if tile.city == Some(a) {
            tile.city = None;
            tile.owner = None;
        }
    }
    let why = economy::production_blocker(&s, &s.cities[&b], hall_at(&s, b), true).unwrap();
    let ProductionItem::Wonder { tile, .. } = site else {
        unreachable!()
    };
    let tiles = s.cities[&b].pos.distance(tile);
    // The refusal says where to reclaim, as the map's words do, never as coordinates (#2131).
    assert!(
        why.starts_with("The Yam Relay Station stands on unclaimed land ")
            && why.contains(&format!("{tiles} tiles "))
            && why.ends_with(&format!(" of {}: reclaim that tile", s.cities[&b].name)),
        "{why}"
    );
    assert!(!why.contains(','), "{why}");
    // The goal's own line doesn't call it unbuilt (#2428).
    let goal = view(&s, P0).unwrap();
    assert_eq!((goal.value, goal.target), (0, 1));
    assert_eq!(
        goal.label,
        "The Yam Relay Station stands on unclaimed land: grow a city's borders over it"
    );
}

/// P0's Station, built in a city that is then razed around it: its tile stands, owned by nobody.
fn unclaimed_station(s: &mut GameState) -> crate::Hex {
    let a = found(s, P0, at(3, 3));
    raise_hall(s, a);
    let ProductionItem::Wonder { tile, .. } = hall_at(s, a) else {
        unreachable!()
    };
    s.cities.remove(&a);
    for t in &mut s.map.tiles {
        if t.city == Some(a) {
            t.city = None;
            t.owner = None;
        }
    }
    assert!(courier_halls(s).is_empty());
    tile
}

/// `city` holds P0's Station on `tile`, and every reader of the goal agrees.
fn assert_station_joined(s: &GameState, city: CityId, tile: crate::Hex) {
    let c = &s.cities[&city];
    assert_eq!(s.map.get(tile).unwrap().city, Some(city));
    assert_eq!(hall_holder(s, P0), Some(c.owner));
    assert_eq!(hall_city(s, P0).map(|c| c.id), Some(city));
    let label = view(s, P0).unwrap().label;
    assert!(label.ends_with(&format!("in {}", c.name)), "{label}");
    let halls = courier_halls(s);
    assert_eq!(halls.len(), 1);
    assert_eq!(
        (halls[0].holder, halls[0].city, halls[0].tile),
        (c.owner, city, Some(tile))
    );
}

#[test]
fn a_city_founded_beside_an_unclaimed_station_holds_it() {
    for founder in [P0, P1] {
        let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
        let tile = unclaimed_station(&mut s);
        let city = found(&mut s, founder, tile.neighbors()[0]);
        assert_station_joined(&s, city, tile);
    }
}

#[test]
fn a_city_founded_on_an_unclaimed_station_holds_it() {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    let tile = unclaimed_station(&mut s);
    let city = found(&mut s, P1, tile);
    assert_station_joined(&s, city, tile);
}

#[test]
fn a_code_of_laws_claim_on_an_unclaimed_station_holds_it() {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    let tile = unclaimed_station(&mut s);
    let pos = at(6, 3);
    assert_eq!(pos.distance(tile), 2);
    // The Station's tile is the only one left to claim in ring two.
    for h in pos.within(2) {
        if h.distance(pos) == 2 && h != tile {
            s.map.get_mut(h).unwrap().owner = Some(P0);
        }
    }
    s.player_mut(P1).techs.insert(TechId::CodeOfLaws);
    let city = found(&mut s, P1, pos);
    assert_station_joined(&s, city, tile);
}

#[test]
fn the_hall_scores_for_the_owner_of_its_city_and_moves_with_it() {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    let a = found(&mut s, P0, at(3, 3));
    found(&mut s, P1, at(12, 12));
    assert_eq!(pv(&s), (0, 1));
    let ev = run(&mut s);
    assert!(goal_vp(&s, P0).is_empty() && ev.is_empty());
    raise_hall(&mut s, a);
    let ev = run(&mut s);
    assert_eq!(goal_vp(&s, P0), vec![P0]);
    assert_eq!(scoring::vp_total(&s, P0), 2);
    assert_eq!(pv(&s), (1, 1));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalCompleted {
            player: P0,
            faction: Faction::Mongols,
            vp: 2,
            again: false
        }
    )));
    // A rival takes the city: both the points and the open road go with it.
    transfer_hall_city(&mut s, a, P1);
    let ev = run(&mut s);
    assert!(goal_vp(&s, P0).is_empty());
    assert_eq!(goal_vp(&s, P1), vec![P0]);
    assert!(!s.player(P0).faction_goal_done);
    assert_eq!(pv(&s), (0, 1));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalLost {
            player: P0,
            faction: Faction::Mongols,
            ..
        }
    )));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::FactionGoalCompleted {
            player: P1,
            faction: Faction::Mongols,
            again: true,
            ..
        }
    )));
    assert!(holds_open_road(&s, P1) && !holds_open_road(&s, P0));
    // Retaken.
    transfer_hall_city(&mut s, a, P0);
    run(&mut s);
    assert_eq!(goal_vp(&s, P0), vec![P0]);
    assert!(goal_vp(&s, P1).is_empty());
    // Razed: nobody scores until Mongols builds another.
    s.cities.remove(&a);
    for tile in &mut s.map.tiles {
        if tile.city == Some(a) {
            tile.city = None;
            tile.owner = None;
            tile.landmark = None;
        }
    }
    run(&mut s);
    assert!(goal_vp(&s, P0).is_empty() && goal_vp(&s, P1).is_empty());
    assert!(!holds_open_road(&s, P0));
}

#[test]
fn the_hall_opens_its_holders_land_to_every_unit_at_peace() {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    let a = found(&mut s, P0, at(3, 3));
    found(&mut s, P1, at(12, 12));
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    for kind in UnitKind::ALL {
        let military = data::unit_stats(kind).military;
        // Before the Station, every unit is closed out of foreign land.
        assert!(
            !s.passage_allowed(P1, kind, Some(P0)),
            "{kind:?} {military}"
        );
    }
    raise_hall(&mut s, a);
    for kind in UnitKind::ALL {
        assert!(s.passage_allowed(P1, kind, Some(P0)), "{kind:?}");
        assert!(!s.passage_allowed(P0, kind, Some(P1)), "{kind:?}");
    }
    // The view agrees with the factory, and lists the Station publicly.
    let v = crate::view::player_view(&s, P1);
    assert_eq!(v.courier_halls.len(), 1);
    assert_eq!(
        (v.courier_halls[0].holder, v.courier_halls[0].city),
        (P0, a)
    );
    for kind in UnitKind::ALL {
        assert_eq!(
            v.passage_allowed(P1, kind, Some(P0)),
            s.passage_allowed(P1, kind, Some(P0))
        );
    }
    // Captured: the road moves to the captor's land, and the old holder's closes.
    transfer_hall_city(&mut s, a, P1);
    assert!(s.passage_allowed(P0, UnitKind::Spearman, Some(P1)));
    assert!(!s.passage_allowed(P1, UnitKind::Spearman, Some(P0)));
}
