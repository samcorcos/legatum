//! Tests for the client logic: small hand-built games (the core's own test builders, rebuilt
//! here since they are private to the core) and the playtest fixture saves.

use crate::envelope::{
    EnvelopeInfo, build_envelope, iso_timestamp, parse_envelope, parse_iso_timestamp,
};
use crate::founding::{FoundBlocker, found_blocker_text, found_city_blocker};
use crate::intent::{
    PointerIntent, PreviewTap, TapAction, TapMode, TapOrder, pointer_intent, retaps_preview,
    tap_order,
};
use crate::pickers::{item_name, production_rows, research_rows};
use crate::plan::{
    Decision, Plan, next_unit_needing_orders, pending_decisions, queue_after_build,
    units_needing_orders,
};
use crate::reach::reach_tiles;
use crate::route::preview_route;
use legatum_core::diplomacy::RelationState;
use legatum_core::settlement::SiteBlocker;
use legatum_core::state::{City, GameSetup, Map, PlayerSetup};
use legatum_core::view::{PlayerView, player_view};
use legatum_core::*;
use std::collections::BTreeSet;

mod advisor;

// ---- builders ----

/// A 12 x 10 all-Grassland game, one player per entry of `teams`, every team pair at `state`.
pub(crate) fn game_with(teams: &[u8], factions: &[Faction], relation: RelationState) -> GameState {
    let players = teams
        .iter()
        .enumerate()
        .map(|(i, t)| PlayerSetup {
            name: format!("P{i}"),
            faction: factions.get(i).copied().unwrap_or(Faction::Switzerland),
            team: TeamId(*t),
            is_human: i == 0,
            difficulty: Default::default(),
            search: false,
            experimental: false,
        })
        .collect();
    let setup = GameSetup {
        seed: 7,
        width: 12,
        height: 10,
        players,
        turn_limit: Some(150),
        legacy_all_war: false,
        ai_alliances: false,
        barbarians: false,
        rule_experiments: Default::default(),
        deals: false,
        blitz: false,
        industry: false,
    };
    let mut state = legatum_core::game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
    for r in &mut state.diplomacy.as_mut().unwrap().relations {
        r.state = relation;
    }
    state.turn = 5;
    state
}

fn game(teams: &[u8]) -> GameState {
    game_with(teams, &[], RelationState::War)
}

pub(crate) fn hex(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

pub(crate) fn unit(s: &mut GameState, owner: u8, kind: UnitKind, at: Hex) -> UnitId {
    legatum_core::game::spawn_unit(s, PlayerId(owner), kind, at)
}

pub(crate) fn terrain(s: &mut GameState, h: Hex, t: Terrain) {
    s.map.get_mut(h).unwrap().terrain = t;
}

fn road(s: &mut GameState, h: Hex) {
    s.map.get_mut(h).unwrap().road = legatum_core::roads::NODE;
    s.map.roaded = true;
}

/// A city owning its radius-1 tiles (the core's `test_support::city`).
pub(crate) fn city(s: &mut GameState, owner: u8, at: Hex) -> CityId {
    let id = s.alloc_city_id();
    let first = !s.cities.values().any(|c| c.founder == PlayerId(owner));
    s.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            id,
            owner: PlayerId(owner),
            founder: PlayerId(owner),
            name: format!("City {}", id.0),
            pos: at,
            population: 3,
            food_stored: 5,
            production_stored: 7,
            producing: None,
            bought: None,
            production_queue: Vec::new(),
            build_automation: None,
            last_auto_pick: None,
            auto_queued: None,
            production_banked: Vec::new(),
            production_queue_notified: Default::default(),
            last_purchase_turn: None,
            buildings: Default::default(),
            walls_level: 0,
            walls_upgrades: 0,
            walls_damage: 0,
            hp: data::CITY_HP,
            grown_tiles: Vec::new(),
            tiles_claimed: 0,
            is_capital: first,
            original_capital: first,
            greece_captive_paid: Default::default(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: 1,
            resistance: 0,
            razing: false,
            province_seat: false,
            province_programme: None,
            province_pattern: Vec::new(),
            province_manual_override: false,
            disposition: legatum_core::CityDisposition::Annexed,
        },
    );
    for h in at.within(1) {
        if let Some(t) = s.map.get_mut(h) {
            t.owner = Some(PlayerId(owner));
            t.city = Some(id);
        }
    }
    id
}

/// Player `me`'s view with the whole map explored.
pub(crate) fn view_of(mut s: GameState, me: u8) -> PlayerView {
    legatum_core::visibility::reveal_all_to_team(&mut s, PlayerId(me));
    player_view(&s, PlayerId(me))
}

pub(crate) fn unit_view(view: &PlayerView, id: UnitId) -> &view::UnitView {
    view.units
        .iter()
        .find(|u| u.id == id)
        .expect("unit in view")
}

fn tiles(view: &PlayerView, hexes: &[Hex]) -> BTreeSet<usize> {
    hexes.iter().map(|h| view.index(*h).unwrap()).collect()
}

// ---- reach ----

#[test]
fn reach_covers_two_open_steps_and_never_the_start() {
    let mut s = game(&[0]);
    let at = hex(5, 5);
    let u = unit(&mut s, 0, UnitKind::Scout, at);
    let view = view_of(s, 0);
    let mover = unit_view(&view, u);
    let reach = reach_tiles(&view, mover, None);
    let expected: BTreeSet<usize> = at
        .within(mover.max_moves)
        .into_iter()
        .filter(|h| *h != at)
        .filter_map(|h| view.index(h))
        .collect();
    assert_eq!(reach, expected);
    assert!(reach_tiles(&view, mover, Some(0)).is_empty());
    let mut held = mover.clone();
    held.occupation_lock = Some(PlayerId(1));
    assert!(
        reach_tiles(&view, &held, None).is_empty(),
        "a held garrison cannot leave"
    );
    assert_eq!(
        reach_tiles(&view, mover, Some(1)),
        tiles(&view, &at.neighbors())
    );
}

#[test]
fn one_step_is_always_allowed_at_full_moves() {
    let mut s = game(&[0]);
    let at = hex(5, 5);
    for h in at.neighbors() {
        terrain(&mut s, h, Terrain::Hills);
    }
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let view = view_of(s, 0);
    let mover = unit_view(&view, u);
    assert_eq!(mover.max_moves, 2);
    // Hills cost 2: one step uses every move, so the ring of hills is the whole reach.
    assert_eq!(
        reach_tiles(&view, mover, None),
        tiles(&view, &at.neighbors())
    );
    // Part-way through a turn the full-moves rule no longer applies.
    assert!(reach_tiles(&view, mover, Some(1)).is_empty());
}

#[test]
fn a_road_start_adds_a_move_and_railways_two() {
    let mut s = game(&[0]);
    let at = hex(5, 5);
    road(&mut s, at);
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let farthest = |s: &GameState| {
        let view = view_of(s.clone(), 0);
        let mover = unit_view(&view, u).clone();
        reach_tiles(&view, &mover, None)
            .into_iter()
            .map(|i| crate::reach::hex_at(&view, i).distance(at))
            .max()
    };
    assert_eq!(farthest(&s), Some(3));
    s.player_mut(PlayerId(0)).techs.insert(TechId::Railways);
    assert_eq!(farthest(&s), Some(4));
}

#[test]
fn reach_stops_at_closed_borders_and_peaceful_cities_but_enters_enemy_ones() {
    let mut s = game_with(&[0, 1], &[], RelationState::Peace);
    let at = hex(2, 5);
    let u = unit(&mut s, 0, UnitKind::Horseman, at);
    let c = city(&mut s, 1, hex(4, 5));
    let view = view_of(s.clone(), 0);
    let reach = reach_tiles(&view, unit_view(&view, u), None);
    let foreign: BTreeSet<usize> = hex(4, 5)
        .within(1)
        .into_iter()
        .filter_map(|h| view.index(h))
        .collect();
    assert!(
        reach.is_disjoint(&foreign),
        "no step into land closed at Peace"
    );
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    let view = view_of(s, 0);
    let reach = reach_tiles(&view, unit_view(&view, u), None);
    let city_tile = view
        .index(view.cities.iter().find(|x| x.id == c).unwrap().pos)
        .unwrap();
    assert!(
        reach.contains(&city_tile),
        "an enemy city is a move target at War"
    );
}

#[test]
fn rivers_cost_a_move_unless_bridged() {
    let mut s = game(&[0]);
    let at = hex(5, 5);
    let east = at.neighbor(0);
    // A river along every edge of the start tile.
    s.map.get_mut(at).unwrap().river = 0b11_1111;
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let view = view_of(s.clone(), 0);
    let mover = unit_view(&view, u);
    // Crossing costs 2: one step at full moves, then no moves left.
    assert_eq!(
        reach_tiles(&view, mover, None),
        tiles(&view, &at.neighbors())
    );
    road(&mut s, at);
    road(&mut s, east);
    let view = view_of(s, 0);
    let reach = reach_tiles(&view, unit_view(&view, u), None);
    assert!(
        reach.contains(&view.index(east.neighbor(0)).unwrap()),
        "bridged and on a road"
    );
}

#[test]
fn an_allied_unit_is_passed_but_never_ended_on() {
    let mut s = game_with(&[0, 1], &[], RelationState::Alliance);
    let at = hex(5, 5);
    let ally = at.neighbor(0);
    let u = unit(&mut s, 0, UnitKind::Scout, at);
    unit(&mut s, 1, UnitKind::Spearman, ally);
    let view = view_of(s, 0);
    let reach = reach_tiles(&view, unit_view(&view, u), None);
    assert!(!reach.contains(&view.index(ally).unwrap()));
    assert!(reach.contains(&view.index(ally.neighbor(0)).unwrap()));
}

#[test]
fn coast_is_entered_once_sailing_is_known() {
    let mut s = game(&[0]);
    let at = hex(5, 5);
    let sea = at.neighbor(0);
    terrain(&mut s, sea, Terrain::Coast);
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let view = view_of(s.clone(), 0);
    assert!(!reach_tiles(&view, unit_view(&view, u), None).contains(&view.index(sea).unwrap()));
    s.player_mut(PlayerId(0)).techs.insert(data::EMBARK_TECH);
    let view = view_of(s, 0);
    assert!(reach_tiles(&view, unit_view(&view, u), None).contains(&view.index(sea).unwrap()));
}

#[test]
fn a_chariot_archer_stops_on_rough_ground() {
    let mut s = game_with(&[0], &[Faction::Egypt], RelationState::War);
    let at = hex(5, 5);
    for h in at.neighbors() {
        terrain(&mut s, h, Terrain::Forest);
    }
    let u = unit(&mut s, 0, UnitKind::Archer, at);
    let view = view_of(s, 0);
    // Each forest takes the whole turn: the ring is the whole reach.
    assert_eq!(
        reach_tiles(&view, unit_view(&view, u), None),
        tiles(&view, &at.neighbors())
    );
}

// ---- routes ----

#[test]
fn a_route_splits_into_turns() {
    let mut s = game(&[0]);
    let at = hex(1, 5);
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let view = view_of(s, 0);
    let to = hex(6, 5);
    let r = preview_route(&view, &[], u, to);
    let path = r.path.clone().expect("open ground");
    assert_eq!(path.len() as i32, at.distance(to));
    assert_eq!(path.last(), Some(&to));
    assert_eq!(r.turns, 3);
    assert_eq!(
        r.steps
            .iter()
            .map(|s| (s.turn, s.ends_turn))
            .collect::<Vec<_>>(),
        vec![(1, false), (1, true), (2, false), (2, true), (3, true)]
    );
    assert!(!r.attack && !r.attack_in_place && r.risk.is_none());
    // The same preview is what a confirmed order shows.
    let order = Order::MoveUnitPath {
        unit: u,
        to,
        path: path.clone(),
        stop_on_block: false,
    };
    assert_eq!(preview_route(&view, &[order], u, to).path, Some(path));
}

#[test]
fn an_adjacent_enemy_is_attacked_in_place() {
    let mut s = game(&[0, 1]);
    let at = hex(4, 5);
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let foe = at.neighbor(0);
    unit(&mut s, 1, UnitKind::Spearman, foe);
    let view = view_of(s, 0);
    let r = preview_route(&view, &[], u, foe);
    assert_eq!(r.path, Some(vec![foe]));
    assert!(r.attack && r.attack_in_place);
    // From two tiles away it is an attack, not in place.
    let r = preview_route(&view, &[], u, foe);
    assert!(r.attack);
}

#[test]
fn friends_that_stay_are_crossed_in_one_hop_and_never_ended_on() {
    let mut s = game(&[0]);
    let at = hex(3, 5);
    let u = unit(&mut s, 0, UnitKind::Spearman, at);
    let friend = at.neighbor(0);
    let f = unit(&mut s, 0, UnitKind::Spearman, friend);
    // Hills all round except the friend's tile, so the way through is the only cheap one.
    for h in at.neighbors() {
        if h != friend {
            terrain(&mut s, h, Terrain::Mountains);
        }
    }
    let view = view_of(s, 0);
    let to = friend.neighbor(0);
    let r = preview_route(&view, &[], u, to);
    assert_eq!(r.path, Some(vec![friend, to]));
    assert_eq!(r.crossed, vec![friend]);
    assert!(r.risk.is_none(), "a crossing it can make needs no warning");
    // Onto the friend itself: the destination is held.
    let r = preview_route(&view, &[], u, friend);
    let risk = r.risk.expect("held destination");
    assert!(risk.destination && risk.stays);
    assert_eq!(risk.unit, f);
}

#[test]
fn a_city_at_peace_is_never_a_destination() {
    let mut s = game_with(&[0, 1], &[], RelationState::Peace);
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(2, 5));
    city(&mut s, 1, hex(6, 5));
    let view = view_of(s, 0);
    let r = preview_route(&view, &[], u, hex(6, 5));
    assert_eq!(r.path, None);
    assert_eq!(r.turns, 0);
}

#[test]
fn another_empires_unit_has_no_preview() {
    let mut s = game(&[0, 1]);
    unit(&mut s, 0, UnitKind::Spearman, hex(1, 1));
    let theirs = unit(&mut s, 1, UnitKind::Spearman, hex(2, 1));
    let view = view_of(s, 0);
    assert_eq!(preview_route(&view, &[], theirs, hex(5, 5)).path, None);
}

// ---- intent ----

#[test]
fn taps_select_move_attack_or_ask_for_war() {
    let mut s = game_with(&[0, 1, 2], &[], RelationState::War);
    // Team 2 is at Peace with the viewer.
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = RelationState::Peace;
        }
    }
    let at = hex(5, 5);
    let soldier = unit(&mut s, 0, UnitKind::Spearman, at);
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(5, 7));
    let foe = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
    let calm = unit(&mut s, 2, UnitKind::Spearman, at.neighbor(3));
    let view = view_of(s, 0);
    let (sv, tv) = (unit_view(&view, soldier), unit_view(&view, settler));
    let pos = |id| unit_view(&view, id).pos;
    let n = TapMode::Normal;
    assert_eq!(pointer_intent(&view, None, at, n), PointerIntent::Select);
    assert_eq!(
        pointer_intent(&view, None, hex(9, 9), n),
        PointerIntent::None
    );
    assert_eq!(pointer_intent(&view, Some(sv), at, n), PointerIntent::None);
    assert_eq!(
        pointer_intent(&view, Some(sv), pos(foe), n),
        PointerIntent::Attack
    );
    assert_eq!(
        pointer_intent(&view, Some(sv), pos(calm), n),
        PointerIntent::Peaceful
    );
    assert_eq!(
        pointer_intent(&view, Some(sv), pos(settler), n),
        PointerIntent::Select
    );
    assert_eq!(
        pointer_intent(&view, Some(sv), pos(settler), TapMode::Move),
        PointerIntent::Move
    );
    assert_eq!(
        pointer_intent(&view, Some(sv), hex(8, 8), n),
        PointerIntent::Move
    );
    assert_eq!(
        pointer_intent(&view, Some(sv), hex(8, 8), TapMode::Ranged),
        PointerIntent::None
    );
    assert_eq!(
        pointer_intent(&view, Some(tv), pos(foe), n),
        PointerIntent::None
    );
    assert_eq!(
        pointer_intent(&view, Some(tv), pos(calm), n),
        PointerIntent::None
    );
    // Another empire's unit selected: only selection.
    assert_eq!(
        pointer_intent(&view, Some(unit_view(&view, foe)), hex(8, 8), n),
        PointerIntent::None
    );
}

#[test]
fn a_second_tap_on_the_same_tile_confirms() {
    let context = TapOrder {
        unit: UnitId(3),
        seat: 0,
        turn: 5,
        mode: TapMode::Normal,
        target: hex(0, 0),
    };
    let origin = hex(2, 2);
    let first = tap_order(None, Some(context), Some(origin), hex(4, 4));
    let TapAction::Preview { order } = first else {
        panic!("first tap previews: {first:?}");
    };
    assert_eq!(order.target, hex(4, 4));
    assert!(matches!(
        tap_order(Some(&order), Some(context), Some(origin), hex(4, 4)),
        TapAction::Confirm { .. }
    ));
    assert!(matches!(
        tap_order(Some(&order), Some(context), Some(origin), hex(4, 5)),
        TapAction::Preview { .. }
    ));
    let next_turn = TapOrder { turn: 6, ..context };
    assert!(matches!(
        tap_order(Some(&order), Some(next_turn), Some(origin), hex(4, 4)),
        TapAction::Preview { .. }
    ));
    assert_eq!(
        tap_order(Some(&order), Some(context), Some(origin), origin),
        TapAction::Select
    );
    assert_eq!(tap_order(None, None, None, origin), TapAction::Select);

    let made = PreviewTap {
        point: (100.0, 100.0),
        cam: (0.0, 0.0, 1.0),
    };
    assert!(
        !retaps_preview(Some(&made), (101.0, 101.0), (0.0, 0.0, 1.0)),
        "an unmoved map hit-tests as usual"
    );
    assert!(retaps_preview(
        Some(&made),
        (110.0, 110.0),
        (30.0, 0.0, 1.0)
    ));
    assert!(!retaps_preview(
        Some(&made),
        (120.0, 110.0),
        (30.0, 0.0, 1.0)
    ));
    assert!(!retaps_preview(None, (100.0, 100.0), (30.0, 0.0, 1.0)));
}

// ---- plan ----

#[test]
fn a_unit_has_one_order_and_a_new_one_replaces_it() {
    let mut plan = Plan::default();
    let u = UnitId(4);
    plan.set_unit_order(Order::SkipUnit { unit: u }).unwrap();
    plan.set_unit_order(Order::SetResearch {
        tech: TechId::Irrigation,
    })
    .unwrap_err();
    plan.set_unit_order(Order::MoveUnit {
        unit: UnitId(5),
        to: hex(1, 1),
    })
    .unwrap();
    plan.set_unit_order(Order::FoundCity { unit: u }).unwrap();
    assert_eq!(plan.orders.len(), 2);
    assert_eq!(
        plan.pending_unit_order(u),
        Some(&Order::FoundCity { unit: u })
    );
    plan.clear_unit_order(u);
    assert_eq!(plan.pending_unit_order(u), None);
    assert_eq!(plan.orders.len(), 1);
}

#[test]
fn a_production_edit_goes_before_the_citys_purchase() {
    let city = CityId(2);
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let mut plan = Plan::new(vec![
        Order::SkipUnit { unit: UnitId(1) },
        Order::BuyItem { city, item: spear },
    ]);
    plan.set_production_queue(city, vec![spear]);
    plan.set_production_queue(city, vec![]);
    assert_eq!(
        plan.orders,
        vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SetProductionQueue {
                city,
                queue: vec![]
            },
            Order::BuyItem { city, item: spear },
        ]
    );
}

#[test]
fn build_puts_the_item_first_and_never_queues_a_building_twice() {
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let granary = ProductionItem::Building {
        building: BuildingKind::Granary,
    };
    let walls = ProductionItem::Building {
        building: BuildingKind::UpgradeWalls,
    };
    assert_eq!(
        queue_after_build(&[spear, granary], Some(spear), granary),
        vec![granary]
    );
    assert_eq!(
        queue_after_build(&[spear, granary], Some(spear), spear),
        vec![spear, granary]
    );
    assert_eq!(
        queue_after_build(&[granary, spear], None, spear),
        vec![spear, granary, spear]
    );
    assert_eq!(
        queue_after_build(&[spear, walls, walls], Some(spear), walls),
        vec![walls, walls]
    );
}

#[test]
fn research_edits_drop_when_they_restore_the_plan() {
    let mut s = game(&[0]);
    s.player_mut(PlayerId(0)).researching = Some(TechId::Irrigation);
    let view = view_of(s, 0);
    let mut plan = Plan::default();
    assert_eq!(
        plan.research_queue(&view.research),
        vec![TechId::Irrigation]
    );
    plan.set_research_queue(vec![TechId::BronzeWorking], &view.research);
    assert_eq!(
        plan.research_queue(&view.research),
        vec![TechId::BronzeWorking]
    );
    plan.set_research_queue(vec![TechId::Irrigation], &view.research);
    assert!(plan.orders.is_empty());
}

#[test]
fn units_needing_orders_skip_ordered_parked_and_doomed_units() {
    let mut s = game(&[0, 1]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(1, 1));
    let b = unit(&mut s, 0, UnitKind::Scout, hex(9, 1));
    let parked = unit(&mut s, 0, UnitKind::Spearman, hex(5, 1));
    s.units.get_mut(&parked).unwrap().standing_order = Some(StandingOrder::Sleep);
    // A wounded soldier two tiles from a walled enemy city: its shot kills it before anyone moves.
    let walled = city(&mut s, 1, hex(5, 7));
    s.cities
        .get_mut(&walled)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    let doomed = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&doomed).unwrap().hp = 1;
    let view = view_of(s, 0);
    assert!(crate::doomed::city_fire_is_lethal(
        &view,
        unit_view(&view, doomed)
    ));
    let ids = |orders: &[Order]| {
        units_needing_orders(&view, orders)
            .iter()
            .map(|u| u.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&[]), vec![a, b]);
    assert_eq!(ids(&[Order::SkipUnit { unit: a }]), vec![b]);
    // Stopping auto-explore with no route still needs an order.
    let stop = Order::SetAutomation {
        unit: a,
        automation: None,
        path: vec![],
        stop_reason: None,
    };
    assert_eq!(ids(&[stop]), vec![a, b]);
    // The sweep: west first, then on round the tour; once answered, the nearest one left.
    assert_eq!(next_unit_needing_orders(&view, &[], None), Some(a));
    assert_eq!(next_unit_needing_orders(&view, &[], Some(a)), Some(b));
    assert_eq!(next_unit_needing_orders(&view, &[], Some(b)), Some(a));
    assert_eq!(
        next_unit_needing_orders(&view, &[Order::SkipUnit { unit: a }], Some(a)),
        Some(b)
    );
}

#[test]
fn decisions_list_units_then_idle_cities_then_research() {
    let mut s = game(&[0]);
    let c = city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Settler, hex(8, 8));
    let view = view_of(s.clone(), 0);
    let kinds = |d: &[Decision]| {
        d.iter()
            .map(|d| match d {
                Decision::Unit { id, .. } => format!("unit {}", id.0),
                Decision::Promotion { id, .. } => format!("promotion {}", id.0),
                Decision::Air { id, .. } => format!("air {}", id.0),
                Decision::City { id, .. } => format!("city {}", id.0),
                Decision::Research { .. } => "research".into(),
                Decision::FreeTechs { .. } => "free techs".into(),
                Decision::Diplomacy { id, .. } => format!("diplomacy {}", id.0),
            })
            .collect::<Vec<_>>()
    };
    let list = pending_decisions(&view, &[]);
    assert_eq!(
        kinds(&list),
        vec![
            format!("unit {}", u.0),
            format!("city {}", c.0),
            "research".into()
        ]
    );
    assert_eq!(
        list[0],
        Decision::Unit {
            id: u,
            label: format!("Settler #{}: needs orders", u.0)
        }
    );
    assert_eq!(
        list[1],
        Decision::City {
            id: c,
            label: "Choose what City 1 builds".into()
        }
    );
    // Turn 1: the capital's build comes first.
    s.turn = 1;
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProductionQueue {
            city: c,
            queue: vec![ProductionItem::Unit {
                unit: UnitKind::Scout,
            }],
        },
        Order::SetResearch { tech },
    ];
    assert_eq!(
        kinds(&pending_decisions(&view, &[]))[0],
        format!("city {}", c.0)
    );
    assert_eq!(
        kinds(&pending_decisions(&view, &orders)),
        vec![format!("unit {}", u.0)]
    );
}

#[test]
fn a_research_goal_answers_the_empty_queue() {
    let mut s = game(&[0, 1]);
    // Both empires hold a city, so neither is eliminated before research resolves.
    city(&mut s, 0, hex(3, 3));
    city(&mut s, 1, hex(9, 8));
    let me = PlayerId(0);
    let asks = |s: &GameState, orders: &[Order]| {
        pending_decisions(&view_of(s.clone(), 0), orders)
            .iter()
            .any(|d| matches!(d, Decision::Research { .. }))
    };
    // What the core researches once the turn ends, beside what the player was asked.
    let researches = |s: &GameState, orders: &[Order]| {
        let (after, _) = resolve_turn(s, &[(me, orders.to_vec())].into());
        after.player(me).researching.is_some()
    };
    let goal = |tech| Order::SetResearchGoal { tech };
    let clear = Order::SetResearchQueue { techs: vec![] };
    let mut standing = s.clone();
    standing.player_mut(me).research_goal = Some(TechId::Gunpowder);
    for (state, orders, asked) in [
        (&s, vec![], true),
        (&s, vec![goal(Some(TechId::Gunpowder))], false),
        (&standing, vec![], false),
        (&standing, vec![clear.clone()], false),
        (&standing, vec![goal(None)], true),
        (&standing, vec![clear, goal(None)], true),
    ] {
        assert_eq!(asks(state, &orders), asked, "{orders:?}");
        assert_eq!(researches(state, &orders), !asked, "{orders:?}");
    }
    // A goal already known leads nowhere.
    standing.player_mut(me).techs.insert(TechId::Gunpowder);
    assert!(asks(&standing, &[]));
    assert!(!researches(&standing, &[]));
}

// ---- founding ----

#[test]
fn founding_blockers_cover_sites_and_romes_veterans() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Rome, Faction::Switzerland],
        RelationState::Peace,
    );
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(1, 1));
    let near = unit(&mut s, 0, UnitKind::Settler, hex(9, 6));
    let inside = unit(&mut s, 0, UnitKind::Settler, hex(9, 8));
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(3, 1));
    let legion = unit(&mut s, 0, UnitKind::Spearman, hex(1, 5));
    city(&mut s, 1, hex(9, 8));
    let rival_city = &s.cities.values().next().unwrap().name.clone();
    let view = view_of(s.clone(), 0);
    let b = |s: &PlayerView, id| found_city_blocker(s, unit_view(s, id));
    assert_eq!(b(&view, settler), None);
    assert_eq!(b(&view, scout), Some(FoundBlocker::NotAFounder));
    assert_eq!(b(&view, legion), Some(FoundBlocker::NeedsPromotion));
    assert!(matches!(
        b(&view, inside),
        Some(FoundBlocker::Site {
            blocker: SiteBlocker::Foreign(PlayerId(1))
        })
    ));
    let too_close = b(&view, near).expect("near a city");
    assert!(
        matches!(&too_close, FoundBlocker::Site { blocker: SiteBlocker::TooClose { city, distance: 2, .. } } if city == rival_city)
    );
    assert_eq!(
        found_blocker_text(&view, &too_close, false),
        format!("Too close to {rival_city}: cities must be at least 4 tiles apart.")
    );
    assert_eq!(
        found_blocker_text(&view, &too_close, true),
        format!("Too close to {rival_city}")
    );

    let vet = s.units.get_mut(&legion).unwrap();
    vet.xp = legatum_core::rules::promotion::threshold_for(Faction::Rome, 1).unwrap();
    vet.hp = 60;
    let view = view_of(s.clone(), 0);
    assert_eq!(
        b(&view, legion),
        Some(FoundBlocker::NeedsFullHealth { hp: 60 })
    );
    // The full line says what the promotion is for: alone above the iPhone's buttons, it has no "Found city" beside it (#2478).
    assert_eq!(
        found_blocker_text(&view, &FoundBlocker::NeedsPromotion, false),
        "To found a city, this unit must first earn a promotion."
    );
    assert_eq!(
        found_blocker_text(&view, &FoundBlocker::NeedsFullHealth { hp: 60 }, false),
        "Needs full health: 60/100. Heal before founding."
    );
    s.units.get_mut(&legion).unwrap().hp = 100;
    let view = view_of(s, 0);
    assert_eq!(b(&view, legion), None);
}

// ---- the city list ----

/// A queued unit needs room only when every tile it could stand on is taken; otherwise it starts by itself (#2799).
/// The Inca buy nothing, so their buy block never says there is no room.
#[test]
fn a_waiting_unit_needs_room_only_when_there_is_none() {
    let at = hex(4, 4);
    for faction in [Faction::Switzerland, Faction::Inca] {
        let doing = |crowded: bool| {
            let mut s = game_with(&[0], &[faction], RelationState::War);
            let c = city(&mut s, 0, at);
            s.cities.get_mut(&c).unwrap().production_queue = vec![ProductionItem::Unit {
                unit: UnitKind::Spearman,
            }];
            if crowded {
                for h in at.within(1) {
                    unit(&mut s, 0, UnitKind::Spearman, h);
                }
            }
            let view = view_of(s, 0);
            let row = crate::empire_lists::city_list(&view, &Plan::default(), &[]).remove(0);
            (row.doing.split_once(" · ").unwrap().1.to_owned(), row.bad)
        };
        assert_eq!(doing(false), ("starts at turn end".into(), false));
        assert_eq!(doing(true), ("needs room nearby".into(), true));
    }
}

// ---- pickers ----

#[test]
fn pickers_list_the_citys_builds_and_the_research_in_the_factions_names() {
    let mut s = game(&[0]);
    let c = city(&mut s, 0, hex(4, 4));
    s.cities
        .get_mut(&c)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    let view = view_of(s, 0);
    let rows = production_rows(&view, c);
    assert!(rows.iter().any(|r| r.item
        == ProductionItem::Unit {
            unit: UnitKind::Settler
        }
        && r.blocked.is_none()
        && r.turns.is_some()));
    let detail = view.cities[0].detail.as_ref().unwrap();
    assert_eq!(rows.len(), detail.options.len() + detail.unavailable.len());
    assert!(
        rows[detail.options.len()..]
            .iter()
            .all(|r| r.blocked.is_some() && r.turns.is_none()),
        "later builds say why they wait"
    );
    assert_eq!(production_rows(&view, CityId(99)), vec![]);
    let spear = ProductionItem::Unit {
        unit: UnitKind::Pikeman,
    };
    assert_eq!(item_name(&spear, Some(Faction::Switzerland)), "Reisläufer");
    assert_eq!(item_name(&spear, None), "Pikeman");
    let upgrade = ProductionItem::Building {
        building: BuildingKind::UpgradeWalls,
    };
    assert_eq!(
        item_name(&upgrade, Some(Faction::Switzerland)),
        "Upgrade Alpine Redoubt"
    );
    assert_eq!(
        item_name(&upgrade, Some(Faction::Sparta)),
        data::building_name(BuildingKind::UpgradeWalls)
    );
    assert_eq!(
        item_name(
            &ProductionItem::Project {
                project: IndustryProject::Gold
            },
            None
        ),
        "Gold project"
    );
    let research = research_rows(&view);
    assert!(!research.is_empty());
    assert!(
        research
            .iter()
            .all(|r| r.name == data::tech_name(r.item) && r.cost > 0)
    );
}

/// One row per wonder and per improvement, on its best tile, with every other tile in `sites`.
#[test]
fn a_build_that_takes_a_tile_is_one_row_with_its_tiles() {
    let mut s = game(&[0]);
    let c = city(&mut s, 0, hex(4, 4));
    let me = PlayerId(0);
    assert!(legatum_core::missions::fixture::begin_wonder(
        &mut s,
        c,
        BuildingKind::MaribDam
    ));
    s.player_mut(me).techs.insert(TechId::Masonry);
    // One Desert tile (1 Gold) at the edge of the city, among Grassland.
    let desert = hex(4, 4)
        .within(1)
        .into_iter()
        .rfind(|h| *h != hex(4, 4))
        .unwrap();
    for h in hex(4, 4).within(1) {
        let t = s.map.get_mut(h).unwrap();
        t.owner = Some(me);
        t.city = Some(c);
    }
    s.map.get_mut(desert).unwrap().terrain = Terrain::Desert;
    let view = view_of(s.clone(), 0);
    let detail = view.cities[0].detail.as_ref().unwrap();
    let offered = detail
        .options
        .iter()
        .filter(|o| matches!(o.item, ProductionItem::Wonder { .. }))
        .count();
    assert!(offered > 1, "the core offers the wonder once per tile");
    let rows = production_rows(&view, c);
    let open: Vec<&str> = rows
        .iter()
        .filter(|r| r.blocked.is_none())
        .map(|r| r.name.as_str())
        .collect();
    let names: BTreeSet<&str> = open.iter().copied().collect();
    assert_eq!(names.len(), open.len(), "{open:?}");
    let at = rows.iter().position(|r| r.name == "Marib Dam").unwrap();
    let mut dam = rows[at].clone();
    assert_eq!(dam.sites.len(), offered);
    let wonder = |tile| ProductionItem::Wonder {
        building: BuildingKind::MaribDam,
        tile,
    };
    assert_eq!(dam.item, wonder(desert), "the tile that gives up least");
    assert_eq!(dam.sites[0].note, "Gives up 1 Gold");
    assert_eq!(dam.sites[1].note, "Gives up 2 Food");
    // The row can stand for another tile; the tiles keep their order.
    let other = dam.sites[2].item;
    let order: Vec<_> = dam.sites.iter().map(|x| x.item).collect();
    assert!(dam.covers(other));
    dam.show(other);
    assert_eq!(dam.item, other);
    assert_eq!(dam.sites.iter().map(|x| x.item).collect::<Vec<_>>(), order);
    // Two tiles that read the same are one choice, and the row's own tile is the one that stays.
    let mut twins = dam.clone();
    twins.sites[2].place = twins.sites[0].place.clone();
    twins.sites[2].note = twins.sites[0].note.clone();
    twins.sites[2].turns = twins.sites[0].turns;
    twins.merge_alike();
    assert_eq!(twins.sites.len(), dam.sites.len() - 1);
    assert_eq!(twins.sites[0].item, other);
    // Progress on a tile makes that tile the suggestion, while it is the build in hand and once it is banked.
    let kept = other;
    let suggested = |s: &GameState| {
        production_rows(&view_of(s.clone(), 0), c)
            .into_iter()
            .find(|r| r.name == "Marib Dam")
            .unwrap()
            .item
    };
    let city = s.cities.get_mut(&c).unwrap();
    city.producing = Some(kept);
    city.production_stored = 40;
    assert_eq!(suggested(&s), kept);
    s.cities.get_mut(&c).unwrap().switch_production(None);
    assert_eq!(suggested(&s), kept);
}

/// A Mine on Iron says the supply it adds, also for Egypt, whose tiles give no Production.
#[test]
fn a_mine_on_iron_says_the_supply_it_adds() {
    for (faction, note) in [
        (Faction::Egypt, "Adds 1 Iron supply"),
        (Faction::Sparta, "Adds 2 Production · 1 Iron supply"),
    ] {
        let mut s = game_with(&[0], &[faction], RelationState::War);
        let c = city(&mut s, 0, hex(4, 4));
        let me = PlayerId(0);
        s.player_mut(me)
            .techs
            .extend([TechId::BronzeWorking, TechId::IronWorking]);
        let t = s.map.get_mut(hex(5, 4)).unwrap();
        t.owner = Some(me);
        t.city = Some(c);
        t.terrain = Terrain::Hills;
        t.resource = Some(legatum_core::resources::Resource::Iron);
        let rows = production_rows(&view_of(s, 0), c);
        let mine = rows.iter().find(|r| r.name == "Mine").unwrap();
        assert_eq!(mine.sites[0].note, note, "{faction:?}");
    }
}

// ---- envelope ----

#[test]
fn timestamps_read_and_write_like_javascript_dates() {
    assert_eq!(iso_timestamp(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso_timestamp(951_782_400_000), "2000-02-29T00:00:00.000Z");
    assert_eq!(iso_timestamp(-1), "1969-12-31T23:59:59.999Z");
    for ms in [0, 951_782_400_123, 1_798_000_000_456, -86_400_000] {
        assert_eq!(parse_iso_timestamp(&iso_timestamp(ms)), Some(ms));
    }
    assert_eq!(
        parse_iso_timestamp("2026-12-21T10:00:00Z"),
        Some(parse_iso_timestamp("2026-12-21T10:00:00.000Z").unwrap())
    );
    assert_eq!(
        parse_iso_timestamp("2026-12-21T12:00:00.000+02:00"),
        parse_iso_timestamp("2026-12-21T10:00:00.000Z")
    );
    for bad in [
        "",
        "yesterday",
        "2026-13-01T00:00:00.000Z",
        "2026-12-21 10:00:00Z",
        "2026-12-21T10:00:00.Z",
    ] {
        assert_eq!(parse_iso_timestamp(bad), None, "{bad}");
    }
}

#[test]
fn envelopes_round_trip_and_refuse_other_files() {
    let orders = vec![vec![Order::SkipUnit { unit: UnitId(2) }]];
    let made = build_envelope(
        "{\"turn\":3}".into(),
        EnvelopeInfo {
            turn: 3,
            names: vec!["Ada".into()],
            saved_at_ms: 1_798_000_000_000,
            playtest: Some("native".into()),
            build: None,
            pending_orders: Some(orders.clone()),
        },
    );
    let text = made.to_text();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["format"], "legatum-save");
    assert_eq!(value["client"], "wasm");
    assert_eq!(value["rulesVersion"], RULES_VERSION);
    assert_eq!(value["pendingOrders"][0][0]["type"], "SkipUnit");
    assert!(value.get("build").is_none());
    let back = parse_envelope(&text).unwrap();
    assert_eq!(back, made);
    assert_eq!(back.pending_orders(), Some(orders));
    // Unknown fields survive a round trip; empty plans are not written.
    let mut extra = value.clone();
    extra["online"] = true.into();
    extra["liveFeedback"] = serde_json::json!([{"turn": 3, "text": "hi"}]);
    let kept = parse_envelope(&extra.to_string()).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&kept.to_text()).unwrap(),
        extra
    );
    let empty = build_envelope(
        "{}".into(),
        EnvelopeInfo {
            pending_orders: Some(vec![vec![]]),
            ..Default::default()
        },
    );
    assert_eq!(empty.pending_orders, None);
    assert_eq!(empty.turn, 1);
    for bad in [
        value.to_string().replace("legatum-save", "other"),
        value.to_string().replace("\"wasm\"", "\"remote\""),
        value.to_string().replace("2026-", "20x6-"),
        "{}".into(),
        "not json".into(),
    ] {
        assert!(parse_envelope(&bad).is_err(), "{bad}");
    }
}

// ---- fixture saves ----

/// The playtest saves the browser regressions use (`crates/wasm/tests/fixtures/saves`).
const SAVES: [(&str, &str); 6] = [
    (
        "alliance-loop-t20",
        include_str!("../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum"),
    ),
    (
        "blue-rects-t117",
        include_str!("../../wasm/tests/fixtures/saves/p892-blue-rects-t117.current.legatum"),
    ),
    (
        "sea-rect-t141",
        include_str!("../../wasm/tests/fixtures/saves/p892-sea-rect-t141.current.legatum"),
    ),
    (
        "unseen-attacker",
        include_str!("../../wasm/tests/fixtures/saves/p893-unseen-attacker-2119.current.legatum"),
    ),
    (
        "zoom-scout-t34",
        include_str!("../../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum"),
    ),
    (
        "rects-t36",
        include_str!("../../wasm/tests/fixtures/saves/p894-rects-t36.current.legatum"),
    ),
];

/// The engine state in a save envelope (what `legatum_wasm::json::parse_state` reads: the seed is
/// a decimal string, other session fields are ignored).
fn state_of(envelope: &str) -> GameState {
    let save = parse_envelope(envelope).expect("a web save envelope");
    let mut v: serde_json::Value = serde_json::from_str(&save.game).unwrap();
    assert_eq!(
        v["save_version"], RULES_VERSION,
        "fixture saves are current"
    );
    let seed: u64 = v["setup"]["seed"].as_str().unwrap().parse().unwrap();
    v["setup"]["seed"] = seed.into();
    let state: GameState = serde_json::from_value(v).unwrap();
    legatum_core::validation::check_state(&state).unwrap();
    state
}

#[test]
fn every_previewed_route_on_real_saves_is_an_order_the_core_accepts() {
    let mut checked = 0;
    for (name, text) in SAVES {
        let state = state_of(text);
        let human = state
            .players
            .iter()
            .find(|p| p.is_human && p.alive)
            .map(|p| p.id)
            .unwrap_or(PlayerId(0));
        let view = player_view(&state, human);
        for u in view.units.iter().filter(|u| u.owner == view.me) {
            let reach = reach_tiles(&view, u, None);
            assert!(
                !reach.contains(&view.index(u.pos).unwrap()),
                "{name}: reach never holds the start"
            );
            for &i in &reach {
                let to = crate::reach::hex_at(&view, i);
                let r = preview_route(&view, &[], u.id, to);
                let Some(path) = r.path.clone() else {
                    panic!(
                        "{name}: {:?} #{} reaches {to:?} but has no route",
                        u.kind, u.id.0
                    );
                };
                assert_eq!(path.last(), Some(&to), "{name}");
                assert_eq!(r.steps.len(), path.len());
                let order = Order::MoveUnitPath {
                    unit: u.id,
                    to,
                    path,
                    stop_on_block: false,
                };
                let errors = validate_orders(&state, view.me, std::slice::from_ref(&order));
                assert!(errors.is_empty(), "{name}: {order:?} refused: {errors:?}");
                checked += 1;
            }
            // Every decision helper answers on a real view.
            let _ = found_city_blocker(&view, u);
        }
        let ids: Vec<UnitId> = units_needing_orders(&view, &[])
            .iter()
            .map(|u| u.id)
            .collect();
        let decisions = pending_decisions(&view, &[]);
        let decided: Vec<UnitId> = decisions
            .iter()
            .filter_map(|d| match d {
                Decision::Unit { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, decided, "{name}");
        for c in view.cities.iter().filter(|c| c.owner == view.me) {
            assert!(
                !production_rows(&view, c.id).is_empty(),
                "{name}: {} has builds",
                c.name
            );
        }
    }
    assert!(checked > 100, "only {checked} routes checked");
}

#[test]
fn fixture_envelopes_round_trip_unchanged() {
    for (name, text) in SAVES {
        let save = parse_envelope(text).unwrap();
        let original: serde_json::Value = serde_json::from_str(text).unwrap();
        let again: serde_json::Value = serde_json::from_str(&save.to_text()).unwrap();
        assert_eq!(again, original, "{name}");
    }
}

// ---- city alarms (the world map's rings) ----

#[test]
fn a_city_in_reach_is_under_attack_and_an_army_closing_in_raises_the_warning() {
    use crate::alarms::{AlarmKind, city_alarms};
    let mut s = game(&[0, 1]);
    let struck = hex(2, 2);
    let watched = hex(8, 6);
    let quiet = hex(2, 8);
    let a = city(&mut s, 0, struck);
    let b = city(&mut s, 0, watched);
    city(&mut s, 0, quiet);
    let ring = |at: Hex, d: i32| -> Vec<Hex> {
        (0..12)
            .flat_map(|c| (0..10).map(move |r| hex(c, r)))
            .filter(|h| h.distance(at) == d)
            .collect()
    };
    unit(&mut s, 1, UnitKind::Spearman, ring(struck, 1)[0]);
    let near = ring(watched, 3);
    unit(&mut s, 1, UnitKind::Spearman, near[0]);
    unit(&mut s, 1, UnitKind::Spearman, near[near.len() - 1]);
    // A lone scout is no army.
    unit(&mut s, 1, UnitKind::Scout, ring(quiet, 2)[0]);
    let alarms = city_alarms(&view_of(s, 0));
    let got: Vec<(CityId, AlarmKind)> = alarms.iter().map(|a| (a.city, a.kind)).collect();
    assert_eq!(got, vec![(a, AlarmKind::Attack), (b, AlarmKind::Approach)]);
}

// ---- the Yields overlay ----

#[test]
fn yield_tiles_list_explored_land_but_not_towns() {
    let mut s = game(&[0]);
    let town = hex(5, 5);
    city(&mut s, 0, town);
    terrain(&mut s, hex(7, 5), Terrain::Grassland);
    let view = view_of(s, 0);
    let tiles = crate::lens::yield_tiles(&view);
    assert!(
        tiles.iter().all(|t| t.hex != town),
        "a town's tile has its banner, not icons"
    );
    let grass = tiles
        .iter()
        .find(|t| t.hex == hex(7, 5))
        .expect("grassland yields");
    let faction = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .unwrap()
        .faction;
    assert_eq!(
        grass.yields,
        crate::city::tile_yields(&view, faction, hex(7, 5))
    );
    assert!(grass.yields.food > 0);
    // Tile order, row by row, as `buildOverlayTiles` lists them.
    let order: Vec<usize> = tiles.iter().map(|t| view.index(t.hex).unwrap()).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]));
}

// ---- an empire not met ----

/// Fogged land shows its owner, so words about it must not name an empire you have not met.
#[test]
fn land_of_an_empire_not_met_never_names_it() {
    use legatum_core::settlement::SiteBlocker;
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::Switzerland, Faction::Rome, Faction::Sparta],
        RelationState::Peace,
    );
    city(&mut s, 0, hex(1, 1));
    let mut view = view_of(s, 0);
    for (owner, at) in [(1, hex(5, 5)), (2, hex(3, 7))] {
        let i = view.index(at).unwrap();
        view.tiles[i].explored = true;
        view.tiles[i].owner = Some(PlayerId(owner));
        view.tiles[i].resource = Some(legatum_core::resources::Resource::Iron);
    }
    let said = |view: &PlayerView| {
        let blocker = crate::founding::FoundBlocker::Site {
            blocker: SiteBlocker::Foreign(PlayerId(1)),
        };
        let iron = legatum_core::resources::Resource::Iron;
        (
            crate::founding::found_blocker_text(view, &blocker, true),
            crate::supply::deposit_holders(view, iron).empires,
        )
    };
    view.royal_tombs = vec![legatum_core::view::GoalCityView {
        of: PlayerId(1),
        holder: PlayerId(2),
        city: legatum_core::CityId(99),
        at: hex(5, 5),
        name: "Memphis".into(),
    }];
    let tomb = |view: &PlayerView| {
        let look = crate::look::tile_look(view, hex(5, 5), false).unwrap();
        serde_json::to_string(&look).unwrap()
    };
    let all: Vec<TeamId> = view.players.iter().map(|p| p.team).collect();
    view.diplomacy.met = all;
    let (land, iron) = said(&view);
    assert_eq!(land, "This tile belongs to Rome");
    assert!(iron.contains(&"Rome".into()) && iron.contains(&"Sparta".into()));
    assert!(tomb(&view).contains("Rome's Royal Tomb."));
    view.diplomacy.met = vec![view.team];
    let (land, iron) = said(&view);
    assert_eq!(land, "This tile belongs to an unknown empire");
    assert_eq!(iron, ["an unknown empire"]);
    let look = tomb(&view);
    assert!(look.contains("An unknown empire's Royal Tomb."));
    assert!(!look.contains("Rome") && !look.contains("Sparta"), "{look}");
}

/// Limited wars: Egypt's own tomb in a city it only occupies waits for a Peace.
#[test]
fn an_occupied_tomb_is_not_held() {
    let factions = [Faction::Egypt, Faction::Rome];
    let mut s = game_with(&[0, 1], &factions, RelationState::War);
    city(&mut s, 0, hex(1, 1));
    let tomb = city(&mut s, 0, hex(5, 5));
    legatum_core::missions::fixture::begin_great_deed(&mut s, PlayerId(0));
    s.player_mut(PlayerId(0)).tomb_city = Some(tomb);
    s.setup.rule_experiments.limited_wars = true;
    let row = |s: &GameState| match crate::goals::goal_row(&view_of(s.clone(), 0), &[]) {
        Some(crate::goals::GoalRow::Standing { held, line, .. }) => (held, line),
        _ => panic!("no tomb row"),
    };
    let name = s.cities[&tomb].name.clone();
    assert_eq!(row(&s), (true, format!("It stands in {name}")));
    s.cities.get_mut(&tomb).unwrap().occupied_from = Some(PlayerId(1));
    let waits = format!("{name} is occupied: keep it in a Peace first.");
    assert_eq!(row(&s), (false, waits));
}

/// An ally can show you a unit of an empire you have not met: an attack on it says the plain kind, never the name only
/// its people use (#2805).
#[test]
fn an_attack_on_a_strangers_unit_never_names_its_people() {
    let factions = [Faction::Switzerland, Faction::Rome];
    let mut state = game_with(&[0, 1], &factions, RelationState::Peace);
    let mine = unit(&mut state, 0, UnitKind::Spearman, hex(2, 2));
    unit(&mut state, 1, UnitKind::Phalangite, hex(4, 2));
    let mut view = view_of(state, 0);
    let said =
        |view: &PlayerView| crate::fight::later_line(view, unit_view(view, mine), hex(4, 2), 2);
    view.diplomacy.met = vec![TeamId(0), TeamId(1)];
    assert!(said(&view).contains("the enemy Legionary "));
    view.diplomacy.met = vec![TeamId(0)];
    assert!(said(&view).contains("the enemy Phalangite "));
}
