//! A final-turn VP capture must survive both the conquest opening and tactical search (#1103).
use legatum_ai::{
    Brain,
    search::{SearchBrain, SearchConfig},
};
mod common;

use common::{assert_valid, at, flat_game_with, found_city_at, resolve_player};
use legatum_core::game::spawn_unit;
use legatum_core::rules::battle::capture_city;
use legatum_core::state::Map;
use legatum_core::visibility::update_explored;
use legatum_core::*;
use std::collections::BTreeMap;

const US: PlayerId = PlayerId(0);
const LEADER: PlayerId = PlayerId(1);
const ROME: PlayerId = PlayerId(2);

fn last_turn(mirror: bool) -> (GameState, UnitId) {
    last_turn_at(mirror, at(1, 1))
}

fn last_turn_at(mirror: bool, home: Hex) -> (GameState, UnitId) {
    let mut state = flat_game_with(
        7,
        16,
        12,
        Map::new(16, 12, Terrain::Grassland),
        &[Faction::Sparta, Faction::Mongols, Faction::Rome],
        |setup| {
            for player in &mut setup.players {
                player.difficulty = AiDifficulty::Hard;
            }
            setup.barbarians = false;
            setup.legacy_all_war = true;
            // Isolate the one point for holding Rome. Both contenders retain their own capital.
            setup.rule_experiments.vp_target = Some(1);
        },
    );
    found_city_at(&mut state, US, home);
    found_city_at(&mut state, LEADER, at(13, 2));
    let rome = found_city_at(&mut state, ROME, at(if mirror { 3 } else { 7 }, 5));
    let alternative = found_city_at(&mut state, ROME, at(if mirror { 7 } else { 3 }, 5));
    capture_city(&mut state, rome, LEADER, &mut vec![]);
    for _ in 1..data::VP_HOLD_TURNS {
        state = resolve_turn(&state, &BTreeMap::new()).0;
    }
    state.cities.get_mut(&rome).unwrap().hp = 1;
    // One unit can reach either city. Only the occupied capital is worth a point.
    state.cities.get_mut(&alternative).unwrap().hp = 1;
    let unit = spawn_unit(&mut state, US, UnitKind::Spearman, at(5, 5));
    update_explored(&mut state);
    (state, unit)
}

#[test]
fn taking_rome_breaks_the_visible_hold_on_the_last_turn() {
    let (state, unit) = last_turn(false);
    let view = player_view(&state, US);
    let team = view.team_of(LEADER);
    let standing = view.standings.iter().find(|s| s.team == team).unwrap();
    let hold = standing.victory_hold.unwrap();
    assert_eq!(hold.turns_held + 1, hold.turns_needed);
    assert_eq!(standing.vp, standing.target);
    let city = view.cities.iter().find(|c| c.name == "Rome").unwrap();
    assert!(city.visible);
    assert_eq!(city.owner, LEADER);
    assert!(view.players[LEADER.0 as usize].vp_sources.contains(&(
        VpSource::CapitalTaken { capital: city.id },
        scoring::CAPITAL_VP
    )));

    let (wait, _) = resolve_turn(&state, &BTreeMap::new());
    assert_eq!(wait.winner, Some(team));
    assert_eq!(wait.vp_holds[&team], hold.turns_needed);

    // A successful capture elsewhere still loses the game on this turn.
    let other = view
        .cities
        .iter()
        .find(|c| c.owner == ROME && c.visible)
        .unwrap();
    let divert = vec![Order::MoveUnit {
        unit,
        to: other.pos,
    }];
    assert_valid(&state, US, &divert);
    let (side, _) = resolve_player(&state, US, divert);
    assert_eq!(side.cities[&other.id].owner, US);
    assert_eq!(side.winner, Some(team));

    let orders = vec![Order::MoveUnit { unit, to: city.pos }];
    assert_valid(&state, US, &orders);
    let (take, events) = resolve_player(&state, US, orders);
    assert_eq!(take.cities[&city.id].owner, US);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::VictoryHoldBroken { team: t, .. } if *t == team))
    );
    assert!(!take.vp_holds.contains_key(&team));
    assert!(!take.finished);
}

fn hard(state: &GameState, config: SearchConfig) -> Vec<Order> {
    let mut brain = SearchBrain::new(common::seat_brain(state, US), config);
    let orders = brain.orders(&legatum_core::view::ai_view(state, US));
    assert_valid(state, US, &orders);
    orders
}

#[test]
fn hard_breaks_the_hold_on_either_side() {
    for mirror in [true, false] {
        let (state, _) = last_turn(mirror);
        for config in [SearchConfig::fast_hard(), SearchConfig::live_hard()] {
            let orders = hard(&state, config);
            let (next, events) = resolve_player(&state, US, orders);
            assert!(!next.finished, "mirror={mirror}, {config:?}");
            assert!(events.iter().any(|e| matches!(e, Event::VictoryHoldBroken {team,..} if *team==state.player(LEADER).team)));
        }
    }
}

#[test]
fn hard_can_defend_home_and_break_the_hold() {
    let (mut state, _) = last_turn(false);
    let home = state.cities.values().find(|c| c.owner == US).unwrap().id;
    state.cities.get_mut(&home).unwrap().hp = 1;
    let attacker = spawn_unit(&mut state, LEADER, UnitKind::Spearman, at(2, 1));
    state.units.get_mut(&attacker).unwrap().hp = 50;
    spawn_unit(&mut state, US, UnitKind::Archer, at(2, 2));
    update_explored(&mut state);
    let attack = vec![Order::MoveUnit {
        unit: attacker,
        to: state.cities[&home].pos,
    }];
    assert_valid(&state, LEADER, &attack);
    assert_eq!(
        resolve_player(&state, LEADER, attack.clone()).0.cities[&home].owner,
        LEADER
    );
    for config in [SearchConfig::fast_hard(), SearchConfig::live_hard()] {
        let orders = hard(&state, config);
        let (next, _) = resolve_turn(
            &state,
            &BTreeMap::from([(US, orders), (LEADER, attack.clone())]),
        );
        assert_eq!(next.cities[&home].owner, US);
        assert!(!next.finished);
    }
}

fn diplomacy(state: &mut GameState) {
    state.setup.legacy_all_war = false;
    let mut d = legatum_core::diplomacy::DiplomacyState::new((0..3).map(TeamId));
    d.meet(TeamId(0), TeamId(1));
    d.meet(TeamId(0), TeamId(2));
    state.diplomacy = Some(d);
    common::set_relation(state, 0, 2, legatum_core::diplomacy::RelationState::War, 1);
}

#[test]
fn hard_declares_only_when_the_capture_is_legal() {
    let (mut state, _) = last_turn(false);
    diplomacy(&mut state);
    let war = Order::DeclareWar {
        against: state.player(LEADER).team,
        breach: false,
    };
    for cfg in [SearchConfig::fast_hard(), SearchConfig::live_hard()] {
        let orders = hard(&state, cfg);
        assert!(orders.contains(&war));
        assert!(!resolve_player(&state, US, orders).0.finished);
    }
    common::relation_mut(&mut state, 0, 1).guarantee_until = state.turn + 5;
    assert!(!validate_orders(&state, US, &[war]).is_empty());
    assert_original_orders(&state, UnitKind::Archer);
}

// Full order lists recorded before the fix on d00ded94. Only production differs
// between the no-hold and the other controls.
fn assert_original_orders(state: &GameState, production: UnitKind) {
    let unit = state.units.values().find(|u| u.owner == US).unwrap().id;
    let city = state.cities.values().find(|c| c.owner == US).unwrap().id;
    let expected = [
        Order::SetResearch {
            tech: TechId::Masonry,
        },
        Order::SetProduction {
            city,
            item: ProductionItem::Unit { unit: production },
        },
        Order::PromoteUnit {
            unit,
            perk: VeteranPerk::Shock,
        },
        Order::MoveUnit { unit, to: at(3, 5) },
    ];
    for cfg in [SearchConfig::fast_hard(), SearchConfig::live_hard()] {
        assert_eq!(hard(state, cfg), expected);
    }
}

#[test]
fn no_deadline_or_no_reachable_capture_preserves_orders() {
    let (mut state, unit) = last_turn(false);
    state.units.get_mut(&unit).unwrap().pos = at(4, 5);
    update_explored(&mut state);
    assert_original_orders(&state, UnitKind::Archer);

    let (mut state, _) = last_turn(false);
    state
        .vp_holds
        .insert(state.player(LEADER).team, data::VP_HOLD_TURNS - 2);
    assert_original_orders(&state, UnitKind::Archer);
    state.vp_holds.clear();
    state.setup.rule_experiments.vp_target = Some(10);
    assert_original_orders(&state, UnitKind::Spearman);
}

#[test]
fn the_attack_needs_a_visible_source_a_short_route_and_enough_points() {
    let (state, unit) = last_turn(false);
    let view = legatum_core::view::ai_view(&state, US);
    let target = view.cities.iter().position(|c| c.name == "Rome").unwrap();
    let reserved = |v: &PlayerView| {
        let mut brain = SearchBrain::new(common::seat_brain(&state, US), SearchConfig::live_hard());
        let (_, trace) = brain.orders_with_decision_trace(v);
        trace
            .unwrap()
            .passes
            .get(&unit.0)
            .is_some_and(|passes| passes.contains(&"break_final_hold"))
    };
    assert!(reserved(&view));
    let mut hidden = view.clone();
    hidden.cities[target].visible = false;
    assert!(!reserved(&hidden));
    let mut distant = view.clone();
    distant
        .units
        .iter_mut()
        .find(|u| u.id == unit)
        .unwrap()
        .max_moves = 1;
    assert!(!reserved(&distant));
    let mut intact = view.clone();
    intact.cities[target].hp = view.cities[target].max_hp;
    assert!(!reserved(&intact));
    let mut extra = view.clone();
    extra
        .standings
        .iter_mut()
        .find(|s| s.team == view.team_of(LEADER))
        .unwrap()
        .vp += 1;
    assert!(!reserved(&extra));
}

#[test]
fn the_spare_spearman_breaks_the_hold_while_the_garrison_stays_home() {
    for guard_first in [true, false] {
        for from in [at(5, 10), at(3, 9), at(11, 9)] {
            for second_front in [false, true] {
                spare_defender(guard_first, from, second_front);
            }
        }
    }
}

fn spare_defender(guard_first: bool, from: Hex, second_front: bool) {
    let home = at(7, 9);
    let (mut state, default_unit) = last_turn_at(false, home);
    state.units.remove(&default_unit);
    let capital = state.cities.values_mut().find(|c| c.owner == US).unwrap();
    capital.hp = 1;
    let capital = capital.id;
    let guard = |s: &mut GameState| spawn_unit(s, US, UnitKind::Horseman, home);
    let spare = |s: &mut GameState| spawn_unit(s, US, UnitKind::Spearman, at(7, 7));
    let (guard, spare) = if guard_first {
        (guard(&mut state), spare(&mut state))
    } else {
        let field = spare(&mut state);
        (guard(&mut state), field)
    };
    let mut attack = vec![Order::MoveUnit {
        unit: spawn_unit(&mut state, LEADER, UnitKind::Horseman, from),
        to: home,
    }];
    if second_front {
        let to = at(12, 9);
        let other = found_city_at(&mut state, US, to);
        state.cities.get_mut(&other).unwrap().hp = 1;
        attack.push(Order::MoveUnit {
            unit: spawn_unit(&mut state, LEADER, UnitKind::Horseman, at(14, 9)),
            to,
        });
    }
    update_explored(&mut state);
    assert_valid(&state, LEADER, &attack);
    let resolve = |orders| {
        resolve_turn(
            &state,
            &BTreeMap::from([(US, orders), (LEADER, attack.clone())]),
        )
        .0
    };
    for unit in [guard, spare] {
        let send = vec![Order::MoveUnit { unit, to: at(7, 5) }];
        assert_valid(&state, US, &send);
        assert_eq!(
            resolve(send).finished,
            unit == guard,
            "{from:?} second={second_front}"
        );
    }
    for cfg in [SearchConfig::fast_hard(), SearchConfig::live_hard()] {
        let orders = hard(&state, cfg);
        let next = resolve(orders.clone());
        assert_eq!(
            next.cities[&capital].owner, US,
            "{from:?} second={second_front} {orders:?}"
        );
        assert_eq!(
            next.units[&spare].pos,
            at(7, 5),
            "{from:?} second={second_front} {orders:?}"
        );
        assert!(!next.finished);
        assert!(!next.vp_holds.contains_key(&state.player(LEADER).team));
    }
}

#[test]
fn the_ranged_garrison_fires_while_the_spare_breaks_the_hold() {
    for count in [1, 2] {
        let home = at(7, 9);
        let (mut state, default_unit) = last_turn_at(false, home);
        state.units.remove(&default_unit);
        let capital = state.cities.values_mut().find(|c| c.owner == US).unwrap();
        capital.hp = 1;
        let capital = capital.id;
        let guard = spawn_unit(&mut state, US, UnitKind::Archer, home);
        state.units.get_mut(&guard).unwrap().hp = 40 * count as i32;
        spawn_unit(&mut state, US, UnitKind::Spearman, at(7, 7));
        let mut attack = vec![];
        for from in [at(7, 10), at(6, 9)].into_iter().take(count) {
            let unit = spawn_unit(&mut state, LEADER, UnitKind::Spearman, from);
            state.units.get_mut(&unit).unwrap().hp = 40;
            attack.push(Order::MoveUnit { unit, to: home });
        }
        update_explored(&mut state);
        assert_valid(&state, LEADER, &attack);
        for cfg in [SearchConfig::fast_hard(), SearchConfig::live_hard()] {
            let orders = hard(&state, cfg);
            let (next, _) = resolve_turn(
                &state,
                &BTreeMap::from([(US, orders.clone()), (LEADER, attack.clone())]),
            );
            assert_eq!(next.cities[&capital].owner, US, "{count} {orders:?}");
            assert!(
                orders
                    .iter()
                    .any(|o| matches!(o, Order::RangedAttack { unit, .. } if *unit == guard))
            );
            assert!(!next.finished);
            assert!(!next.vp_holds.contains_key(&state.player(LEADER).team));
        }
    }
}
