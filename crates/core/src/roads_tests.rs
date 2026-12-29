use crate::events::Event;
use crate::game::spawn_unit;
use crate::hex::Hex;
use crate::orders::Order;
use crate::rules::cities::tests::{P0, P1, at, found, test_game};
use crate::rules::resolve_turn;
use crate::state::GameState;
use crate::types::*;
use crate::{Faction, roads};
use std::collections::BTreeMap;

fn mongols_world() -> (GameState, CityId, Vec<CityId>) {
    let mut s = test_game(&[(Faction::Mongols, 0), (Faction::India, 1)]);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    let hall = found(&mut s, P0, at(3, 3));
    let others = vec![
        found(&mut s, P0, at(14, 3)),
        found(&mut s, P1, at(16, 15)),
        found(&mut s, P1, at(4, 16)),
    ];
    (s, hall, others)
}

fn turn(s: &GameState) -> (GameState, Vec<Event>) {
    resolve_turn(s, &BTreeMap::new())
}

fn give_hall(s: &mut GameState, city: CityId) {
    s.cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::YamRelayStation);
    s.player_mut(P0).hall_city = Some(city);
}

#[test]
fn no_roads_without_a_hall() {
    let (s, _, _) = mongols_world();
    let (next, events) = turn(&s);
    assert!(!next.map.has_roads());
    assert!(!events.iter().any(|e| matches!(e, Event::RoadsLaid { .. })));
}

#[test]
fn a_new_hall_links_every_city_of_every_empire_once() {
    let (mut s, hall, others) = mongols_world();
    give_hall(&mut s, hall);
    let (next, events) = turn(&s);
    let laid: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::RoadsLaid {
                owner,
                city,
                linked,
                ..
            } => Some((*owner, *city, *linked)),
            _ => None,
        })
        .collect();
    assert_eq!(laid, vec![(P0, hall, 3)]);
    assert_eq!(next.map.road_hub, Some(next.cities[&hall].pos));
    for c in others.iter().chain([&hall]) {
        assert!(next.map.is_road(next.cities[c].pos), "{c:?}");
    }
    // Announced once: the next turn lays nothing and says nothing.
    let (again, events) = turn(&next);
    assert_eq!(again.map.tiles, next.map.tiles);
    assert!(!events.iter().any(|e| matches!(e, Event::RoadsLaid { .. })));
}

#[test]
fn cities_founded_later_join_and_roads_outlive_the_hall() {
    let (mut s, hall, _) = mongols_world();
    give_hall(&mut s, hall);
    let (mut s, _) = turn(&s);
    let late = found(&mut s, P1, at(18, 8));
    assert!(!s.map.is_road(s.cities[&late].pos));
    let (s, events) = turn(&s);
    assert!(s.map.is_road(s.cities[&late].pos));
    assert!(!events.iter().any(|e| matches!(e, Event::RoadsLaid { .. })));
    // Destroy the Station: every road stays, and later cities are not joined.
    let mut gone = s.clone();
    gone.cities.get_mut(&hall).unwrap().buildings.clear();
    let tiles = gone.map.tiles.clone();
    let after = found(&mut gone, P1, at(10, 17));
    let (gone, _) = turn(&gone);
    assert!(!gone.map.is_road(gone.cities[&after].pos));
    for (a, b) in tiles.iter().zip(&gone.map.tiles) {
        assert_eq!(a.road, b.road);
    }
}

/// Spearman (2 moves) at the west end of a row of Hills, bound for the east end.
fn hills_row(road: bool, from_road: bool) -> (GameState, UnitId, Hex) {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::India, 1)]);
    let (a, b) = (at(2, 5), at(5, 5));
    // A corridor: Mountains above and below.
    for c in 0..9 {
        for r in [4, 6] {
            s.map.get_mut(at(c, r)).unwrap().terrain = Terrain::Mountains;
        }
    }
    for c in 2..=6 {
        let h = at(c, 5);
        let t = s.map.get_mut(h).unwrap();
        t.terrain = Terrain::Hills;
        if road && (from_road || c > 2) {
            t.road = roads::NODE;
        }
    }
    let u = spawn_unit(&mut s, P0, UnitKind::Spearman, a);
    crate::view::tests::add_city(&mut s, P1, at(18, 18), 1);
    crate::view::tests::add_city(&mut s, P0, at(1, 18), 1);
    (s, u, b)
}

fn walk(s: &GameState, u: UnitId, to: Hex) -> Hex {
    let orders = BTreeMap::from([(P0, vec![Order::MoveUnit { unit: u, to }])]);
    let (next, _) = resolve_turn(s, &orders);
    next.units[&u].pos
}

#[test]
fn road_tiles_cost_one_and_a_unit_starting_on_a_road_has_one_more_move() {
    // Off road, Hills cost 2: a 2-move Spearman takes one step.
    let (s, u, to) = hills_row(false, false);
    assert_eq!(walk(&s, u, to), at(3, 5));
    // On road tiles it starts on, +1 move and 1 per tile: three steps arrive.
    let (s, u, to) = hills_row(true, true);
    assert_eq!(walk(&s, u, to), at(5, 5));
    // Starting off the road gets no bonus, but entering road tiles still costs 1 each.
    let (s, u, to) = hills_row(true, false);
    assert_eq!(walk(&s, u, to), at(4, 5));
}

#[test]
fn roads_do_not_open_a_foreign_border() {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::India, 1)]);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    for c in 2..=10 {
        s.map.get_mut(at(c, 5)).unwrap().road = roads::NODE;
        if c >= 6 {
            s.map.get_mut(at(c, 5)).unwrap().owner = Some(P1);
        }
    }
    s.map.roaded = true;
    let u = spawn_unit(&mut s, P0, UnitKind::Spearman, at(2, 5));
    crate::view::tests::add_city(&mut s, P1, at(18, 18), 1);
    crate::view::tests::add_city(&mut s, P0, at(1, 18), 1);
    assert!(!s.passage_allowed(P0, UnitKind::Spearman, Some(P1)));
    let end = walk(&s, u, at(10, 5));
    assert!(end.to_offset().0 <= 5, "stopped at the border, got {end:?}");
}

fn give_roadworks(s: &mut GameState, city: CityId) {
    s.cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
}

fn road_masks(s: &GameState) -> Vec<u8> {
    s.map.tiles.iter().map(|t| t.road).collect()
}

fn bypass_world() -> (GameState, CityId, Hex, Hex, Hex) {
    let mut s = test_game(&[(Faction::Athens, 0), (Faction::Rome, 1)]);
    let (from, pass, to) = (at(3, 6), at(7, 6), at(11, 6));
    let home = found(&mut s, P0, from);
    found(&mut s, P0, to);
    found(&mut s, P1, at(7, 16));
    s.map.get_mut(pass).unwrap().owner = Some(P1);
    s.player_mut(P0).techs.insert(TechId::Engineering);
    s.player_mut(P0).gold = 1000;
    (s, home, from, pass, to)
}

fn supplied(s: &GameState, from: Hex, to: Hex) -> bool {
    let net = roads::CommercialSight::default().components(s, P0, P0);
    let start = net[s.map.index(from).unwrap()];
    start.is_some() && start == net[s.map.index(to).unwrap()]
}

#[test]
fn built_and_bought_roadworks_bypass_an_enemy_cut_and_keep_the_old_road() {
    let (mut s, home, from, pass, to) = bypass_world();
    roads::connect(&mut s.map, from, &[to]);
    assert!(s.map.is_road(pass));
    assert!(!supplied(&s, from, to));
    let item = ProductionItem::Building {
        building: BuildingKind::Roadworks,
    };
    let buy = Order::BuyItem { city: home, item };
    let (bought, _) = resolve_turn(&s, &BTreeMap::from([(P0, vec![buy])]));
    let city = s.cities.get_mut(&home).unwrap();
    city.producing = Some(item);
    city.production_stored = crate::data::ROADWORKS_COST;
    let (built, _) = turn(&s);
    assert_eq!(road_masks(&built), road_masks(&bought));
    assert!(supplied(&built, from, to));
    assert!(
        road_masks(&s)
            .iter()
            .zip(road_masks(&built))
            .all(|(&old, new)| old & new == old)
    );
    assert_eq!(road_masks(&turn(&built).0), road_masks(&built));
}

#[test]
fn construction_leaves_a_safe_road_or_an_unavoidable_foreign_crossing_alone() {
    for foreign in [false, true] {
        let (mut s, home, from, _, to) = bypass_world();
        for r in 0..s.map.height {
            s.map.get_mut(at(7, r)).unwrap().owner = foreign.then_some(P1);
        }
        roads::connect(&mut s.map, from, &[to]);
        let original = road_masks(&s);
        give_roadworks(&mut s, home);
        roads::extend_from(&mut s, home, true);
        assert_eq!(original, road_masks(&s));
        assert_eq!(supplied(&s, from, to), !foreign);
    }
}

#[test]
fn standing_roadworks_do_not_rebuild_after_a_border_shift_war_or_raider() {
    let (mut s, home, from, pass, to) = bypass_world();
    s.map.get_mut(pass).unwrap().owner = None;
    give_roadworks(&mut s, home);
    roads::extend_roadworks(&mut s);
    let original = road_masks(&s);
    assert!(s.map.is_road(pass));
    s.diplomacy.as_mut().unwrap().relations[0].state = crate::diplomacy::RelationState::Peace;
    s.map.get_mut(pass).unwrap().owner = Some(P1);
    roads::extend_roadworks(&mut s);
    assert!(supplied(&s, from, to));
    assert_eq!(original, road_masks(&s));
    s.diplomacy.as_mut().unwrap().relations[0].state = crate::diplomacy::RelationState::War;
    roads::extend_roadworks(&mut s);
    assert!(!supplied(&s, from, to));
    assert_eq!(original, road_masks(&s));
    s.map.get_mut(pass).unwrap().owner = None;
    spawn_unit(&mut s, P1, UnitKind::Spearman, pass);
    roads::extend_roadworks(&mut s);
    assert!(!supplied(&s, from, to));
    assert_eq!(original, road_masks(&s));
}

#[test]
fn first_link_prefers_team_land_but_can_fall_back_to_foreign_land() {
    let (mut s, home, _, pass, to) = bypass_world();
    give_roadworks(&mut s, home);
    s.diplomacy.as_mut().unwrap().relations[0].state = crate::diplomacy::RelationState::Alliance;
    let mut ally = s.clone();
    roads::extend_roadworks(&mut ally);
    assert!(ally.map.is_road(to));
    assert!(!ally.map.is_road(pass));
    let mut teammate = s.clone();
    teammate.player_mut(P1).team = s.team_of(P0);
    roads::extend_roadworks(&mut teammate);
    assert!(teammate.map.is_road(pass));
    for r in 0..s.map.height {
        s.map.get_mut(at(7, r)).unwrap().owner = Some(P1);
    }
    roads::extend_roadworks(&mut s);
    assert!(s.map.is_road(pass) && s.map.is_road(to));
}

#[test]
fn roadworks_link_every_city_within_eight_hexes_of_any_empire_and_only_those() {
    let mut s = test_game(&[(Faction::Sparta, 0), (Faction::India, 1)]);
    let home = found(&mut s, P0, at(3, 3));
    let centre = s.cities[&home].pos;
    // A city exactly eight hexes away is in range; one nine away is not.
    let at_distance = |d: i32, skip: &[Hex]| {
        (0..20)
            .flat_map(|r| (0..20).map(move |c| at(c, r)))
            .find(|h| h.distance(centre) == d && skip.iter().all(|k| k.distance(*h) >= 4))
            .unwrap()
    };
    let near_at = at_distance(5, &[]);
    let edge_at = at_distance(8, &[near_at]);
    let far_at = at_distance(9, &[near_at, edge_at]);
    let near = found(&mut s, P1, near_at);
    let edge = found(&mut s, P0, edge_at);
    let far = found(&mut s, P1, far_at);
    give_roadworks(&mut s, home);
    let (s, _) = turn(&s);
    assert!(s.map.is_road(s.cities[&home].pos));
    assert!(s.map.is_road(s.cities[&near].pos));
    assert!(s.map.is_road(s.cities[&edge].pos));
    assert!(!s.map.is_road(s.cities[&far].pos), "out of range");
    // The Station's one-time announcement is not made for a player's roads.
    assert!(s.map.road_hub.is_none());
    // A city founded later within range joins the next turn; a far one never does.
    let mut s = s;
    let taken = [near_at, edge_at, far_at, centre];
    let late_at = (0..20)
        .flat_map(|r| (0..20).map(move |c| at(c, r)))
        .find(|h| h.distance(centre) == 6 && taken.iter().all(|k| k.distance(*h) >= 4))
        .unwrap();
    let late_far_at = (0..20)
        .flat_map(|r| (0..20).map(move |c| at(c, r)))
        .find(|h| {
            h.distance(centre) == 11 && taken.iter().chain([&late_at]).all(|k| k.distance(*h) >= 4)
        })
        .unwrap();
    let late = found(&mut s, P1, late_at);
    let late_far = found(&mut s, P1, late_far_at);
    let (s, events) = turn(&s);
    assert!(s.map.is_road(s.cities[&late].pos));
    assert!(!s.map.is_road(s.cities[&late_far].pos));
    assert!(!events.iter().any(|e| matches!(e, Event::RoadsLaid { .. })));
}

#[test]
fn roadworks_yield_one_gold_flat_whatever_the_connections() {
    let mut s = test_game(&[(Faction::Sparta, 0), (Faction::India, 1)]);
    let home = found(&mut s, P0, at(3, 3));
    let base = crate::economy::city_yields(&s, &s.cities[&home]).total.gold;
    give_roadworks(&mut s, home);
    let alone = crate::economy::city_yields(&s, &s.cities[&home]).total.gold;
    for (c, r) in [(9, 3), (3, 10), (11, 9)] {
        found(&mut s, P1, at(c, r));
    }
    let linked = crate::economy::city_yields(&s, &s.cities[&home]).total.gold;
    assert_eq!((alone - base, linked - base), (1, 1));
}

#[test]
fn hall_roads_and_roadworks_share_one_road_network() {
    let (mut s, hall, others) = mongols_world();
    // A Roadworks city far from the Station's roads joins its own neighbours first; the Station then
    // joins everything, the Roadworks cluster included.
    give_roadworks(&mut s, others[1]);
    let (mut s, _) = turn(&s);
    assert!(!s.map.has_roads() || s.map.road_hub.is_none());
    give_hall(&mut s, hall);
    let (s, events) = turn(&s);
    assert!(events.iter().any(|e| matches!(e, Event::RoadsLaid { .. })));
    let net = roads::network_steps_for_tests(&s.map, s.cities[&hall].pos);
    for c in s.cities.values() {
        assert!(
            net[s.map.index(c.pos).unwrap()] >= 0,
            "{:?} is on the Station's network",
            c.id
        );
    }
}

#[test]
fn alpine_roads_are_private_shortcuts_and_capture_requires_a_usable_detour() {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::Athens, 1)]);
    let home = found(&mut s, P0, at(3, 8));
    let far = at(9, 8);
    let other = found(&mut s, P0, far);
    give_roadworks(&mut s, home);
    for r in 0..s.map.height {
        s.map.get_mut(at(6, r)).unwrap().terrain = Terrain::Mountains;
    }
    let from = s.cities[&home].pos;
    let end = s.map.index(far).unwrap();
    roads::extend_roadworks(&mut s);
    assert!(s.map.is_road(far));
    let peak = at(6, 8);
    assert_eq!(s.tile_move_cost_for(P0, peak), Some(1));
    assert_eq!(s.tile_move_cost_for(P1, peak), None);
    assert_eq!(roads::network_steps_for_tests(&s.map, from)[end], -1);
    // A Factory corridor must be usable by its operator, both in the forecast and at resolution.
    let mut visible = crate::bitset::BitSet::new(s.map.len());
    for i in 0..s.map.len() {
        visible.set(i);
    }
    let mut industry = s.clone();
    for faction in [Faction::Switzerland, Faction::Athens] {
        industry.player_mut(P0).faction = faction;
        let link = roads::connected_unblocked(&industry, P0, from, far);
        assert_eq!(
            roads::connected_unblocked_visible(&industry, P0, from, far, &visible),
            link
        );
        if faction == Faction::Switzerland {
            assert!(matches!(link, roads::RoadLinkStatus::Connected { .. }));
        } else {
            assert_eq!(link, roads::RoadLinkStatus::Disconnected);
        }
    }
    // A Station cannot treat the Swiss crossing as an ordinary connection.
    let mut station = s.clone();
    give_hall(&mut station, home);
    roads::extend(&mut station, &mut Vec::new());
    assert_eq!(station.map.road_hub, Some(from));
    assert_eq!(roads::network_steps_for_tests(&station.map, from)[end], -1);
    station.map.get_mut(at(6, 4)).unwrap().terrain = Terrain::Grassland;
    roads::extend(&mut station, &mut Vec::new());
    assert!(roads::network_steps_for_tests(&station.map, from)[end] > 0);
    s.cities.get_mut(&other).unwrap().owner = P1;
    s.map.get_mut(at(6, 4)).unwrap().terrain = Terrain::Grassland;
    roads::extend_roadworks(&mut s);
    assert!(s.map.is_road(at(6, 4)));
    assert!(roads::network_steps_for_tests(&s.map, from)[end] > 0);
}

#[test]
fn alpine_roadworks_do_not_cross_for_a_teammate_or_when_disabled() {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::Athens, 0)]);
    let home = found(&mut s, P0, at(3, 8));
    let far = found(&mut s, P1, at(9, 8));
    give_roadworks(&mut s, home);
    for r in 0..s.map.height {
        s.map.get_mut(at(6, r)).unwrap().terrain = Terrain::Mountains;
    }
    roads::extend_roadworks(&mut s);
    assert!(!s.map.is_road(at(9, 8)));
    s.cities.get_mut(&far).unwrap().owner = P0;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::SwissAlpinePasses);
    roads::extend_roadworks(&mut s);
    assert!(!s.map.is_road(at(9, 8)));
    assert_eq!(s.tile_move_cost_for(P0, at(6, 8)), None);
}
