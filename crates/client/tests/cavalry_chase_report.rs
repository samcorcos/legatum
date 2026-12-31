//! What a player learns of a target their cavalry chased out of sight (#4642): the turn's events as
//! the player gets them, and the report made of them, tell nothing of what happened to it unseen.

mod common;

use common::{game_with, hex, spawn_city, spawn_unit};
use legatum_client::report::format_events;
use legatum_core::diplomacy::RelationState;
use legatum_core::event_visibility::{event_visibility_view, visible_events};
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);

/// A road along row 5, and a Forest across it that hides what is beyond.
fn field() -> GameState {
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::Switzerland, Faction::Rome, Faction::India],
        RelationState::War,
    );
    for col in 0..11 {
        s.map.get_mut(hex(col, 5)).unwrap().road = 1;
    }
    for (player, at) in [(0, hex(1, 9)), (1, hex(10, 9)), (2, hex(10, 0))] {
        spawn_city(&mut s, player, "Home", at);
    }
    s
}

fn forest(s: &mut GameState, cols: [i32; 2]) {
    for col in cols {
        s.map.get_mut(hex(col, 5)).unwrap().terrain = Terrain::Forest;
    }
}

fn walk(unit: UnitId, path: &[Hex]) -> Order {
    Order::MoveUnitPath {
        unit,
        to: *path.last().unwrap(),
        path: path.to_vec(),
        stop_on_block: false,
    }
}

struct Seen {
    after: GameState,
    /// The player's own events, as sent to them.
    events: String,
    report: Vec<String>,
}

fn play(mut s: GameState, orders: &BTreeMap<PlayerId, Vec<Order>>) -> Seen {
    for player in 0..3 {
        visibility::reveal_all_to_team(&mut s, PlayerId(player));
    }
    let before = event_visibility_view(&s, ME);
    let (after, events) = resolve_turn(&s, orders);
    let failed: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::OrderFailed { .. }))
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    let view = player_view(&after, ME);
    let told = visible_events(&events, &before, &view);
    let report = format_events(Some(&before), &view, &told)
        .into_iter()
        .map(|l| l.text)
        .collect();
    Seen {
        after,
        events: serde_json::to_string_pretty(&told).unwrap(),
        report,
    }
}

#[test]
fn an_upgrade_out_of_sight_stays_hidden() {
    let run = |upgrade: bool| {
        let mut s = field();
        forest(&mut s, [6, 7]);
        let horse = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(0, 5));
        let spotter = spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 3));
        let archer = spawn_unit(&mut s, 1, UnitKind::Archer, hex(8, 5));
        s.map.get_mut(hex(8, 5)).unwrap().owner = Some(PlayerId(1));
        let to = data::unit_stats(UnitKind::Archer).upgrades_to.unwrap();
        let rome = s.players.iter_mut().find(|p| p.id == PlayerId(1)).unwrap();
        rome.gold = 10_000;
        rome.stock.insert(industry::SupplyKind::Iron, 10);
        rome.techs
            .extend(data::unit_requires(s.setup.rule_experiments, to));
        let mut orders = BTreeMap::from([(
            ME,
            vec![
                Order::MoveUnit {
                    unit: horse,
                    to: hex(8, 5),
                },
                walk(spotter, &[hex(8, 2), hex(8, 1), hex(8, 0)]),
            ],
        )]);
        if upgrade {
            orders.insert(PlayerId(1), vec![Order::UpgradeUnit { unit: archer }]);
        }
        let seen = play(s, &orders);
        assert_eq!(seen.after.units[&archer].kind != UnitKind::Archer, upgrade);
        seen
    };
    let (same, upgraded) = (run(false), run(true));
    assert!(
        same.report
            .iter()
            .any(|l| l == "Your Horseman chased Rome's Archer out of sight without catching it. Needs orders."),
        "{:?}",
        same.report
    );
    assert_eq!(same.events, upgraded.events);
    assert_eq!(same.report, upgraded.report);
}

/// A Scout runs to `end`, where India's Horseman strikes it. A second Horseman of the player's sees
/// that tile in the middle of the turn, and at neither end of it.
fn struck_in_passing(hp: i32) -> (Seen, UnitId, UnitId) {
    let mut s = field();
    forest(&mut s, [6, 7]);
    let horse = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(0, 5));
    let spotter = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(5, 3));
    let scout = spawn_unit(&mut s, 1, UnitKind::Scout, hex(6, 5));
    s.units.get_mut(&scout).unwrap().hp = hp;
    let killer = spawn_unit(&mut s, 2, UnitKind::Horseman, hex(11, 5));
    let passing = [hex(6, 3), hex(7, 3), hex(8, 3), hex(8, 2)];
    let orders = BTreeMap::from([
        (
            ME,
            vec![
                Order::MoveUnit {
                    unit: horse,
                    to: hex(6, 5),
                },
                walk(spotter, &passing),
            ],
        ),
        (PlayerId(1), vec![walk(scout, &[hex(7, 5), hex(8, 5)])]),
        (
            PlayerId(2),
            vec![walk(killer, &[hex(10, 5), hex(9, 5), hex(8, 5)])],
        ),
    ]);
    let seen = play(s, &orders);
    assert_eq!(
        seen.after.units[&spotter].pos,
        hex(8, 2),
        "it only passed by"
    );
    (seen, horse, scout)
}

#[test]
fn a_death_glimpsed_only_in_passing_stays_hidden() {
    let ((alive, horse, scout), (dead, ..)) = (struck_in_passing(100), struck_in_passing(1));
    assert_eq!(alive.after.units[&scout].pos, hex(8, 5));
    assert!(alive.after.units[&scout].hp < 100, "it was struck");
    assert!(!dead.after.units.contains_key(&scout));
    assert_eq!(alive.events, dead.events);
    assert_eq!(alive.report, dead.report);
    assert!(
        dead.report
            .iter()
            .any(|l| l.contains("out of sight without catching it")),
        "{:?}",
        dead.report
    );
    let (a, d) = (&alive.after.units[&horse], &dead.after.units[&horse]);
    assert_eq!(
        (a.pos, a.moves_left, a.needs_orders),
        (d.pos, d.moves_left, d.needs_orders)
    );
}

#[test]
fn a_target_the_player_sees_fall_is_reported_as_that() {
    let mut s = field();
    let horse = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(0, 5));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 3));
    let scout = spawn_unit(&mut s, 1, UnitKind::Scout, hex(7, 5));
    s.units.get_mut(&scout).unwrap().hp = 1;
    let killer = spawn_unit(&mut s, 2, UnitKind::Horseman, hex(9, 5));
    let go = |unit, to| vec![Order::MoveUnit { unit, to }];
    let seen = play(
        s,
        &BTreeMap::from([
            (ME, go(horse, hex(7, 5))),
            (PlayerId(2), go(killer, hex(7, 5))),
        ]),
    );
    assert!(!seen.after.units.contains_key(&scout));
    assert!(seen.events.contains("UnitDestroyed"), "{}", seen.events);
    assert!(!seen.events.contains("AttackPursuit"), "{}", seen.events);
}

#[test]
fn a_target_that_its_own_shot_reveals_is_not_called_out_of_sight() {
    // The turn 112 case: the target shoots, so the player sees it when the turn ends.
    let mut s = field();
    forest(&mut s, [6, 7]);
    let horse = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(0, 5));
    let spotter = spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 3));
    let archer = spawn_unit(&mut s, 1, UnitKind::Archer, hex(8, 5));
    let seen = play(
        s,
        &BTreeMap::from([
            (
                ME,
                vec![
                    Order::MoveUnit {
                        unit: horse,
                        to: hex(8, 5),
                    },
                    walk(spotter, &[hex(8, 2), hex(8, 1), hex(8, 0)]),
                ],
            ),
            (
                PlayerId(1),
                vec![Order::RangedAttack {
                    unit: archer,
                    target: hex(8, 3),
                }],
            ),
        ]),
    );
    let view = player_view(&seen.after, ME);
    assert!(
        view.units.iter().any(|u| u.id == archer),
        "its shot shows it"
    );
    let line = |l: &&String| l.contains("Horseman") && l.contains("Archer");
    let told: Vec<_> = seen.report.iter().filter(line).collect();
    assert_eq!(told.len(), 1, "{:?}", seen.report);
    assert!(
        told[0].starts_with("Your Horseman couldn't reach Rome's Archer"),
        "{told:?}"
    );
}

#[test]
fn a_target_seen_again_does_not_tell_where_it_was_hidden() {
    // The Swiss Scout crosses the mountains, which stops the Horseman, and comes out beside a
    // Scout of the player's. The tile where the way was lost stays unnamed.
    let mut s = game_with(
        &[0, 1],
        &[Faction::Mongols, Faction::Switzerland],
        RelationState::War,
    );
    for row in 0..s.map.height {
        s.map.get_mut(hex(4, row)).unwrap().terrain = Terrain::Mountains;
    }
    for col in 3..7 {
        s.map.get_mut(hex(col, 5)).unwrap().road = 1;
    }
    spawn_city(&mut s, 0, "Home", hex(1, 9));
    spawn_city(&mut s, 1, "Home", hex(10, 9));
    let horse = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(1, 5));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 5));
    let scout = spawn_unit(&mut s, 1, UnitKind::Scout, hex(3, 5));
    for player in 0..2 {
        visibility::reveal_all_to_team(&mut s, PlayerId(player));
    }
    let before = event_visibility_view(&s, ME);
    let go = |unit, to| vec![Order::MoveUnit { unit, to }];
    let orders = BTreeMap::from([
        (ME, go(horse, hex(3, 5))),
        (PlayerId(1), go(scout, hex(6, 5))),
    ]);
    let (after, events) = resolve_turn(&s, &orders);
    assert_eq!(after.units[&scout].pos, hex(6, 5), "{events:?}");
    let view = player_view(&after, ME);
    let seen = |h: Hex| {
        [&before, &view]
            .iter()
            .any(|v| v.tile(h).is_some_and(|t| t.visible))
    };
    assert!(!seen(hex(5, 5)) && seen(hex(6, 5)));
    let told = visible_events(&events, &before, &view);
    let mut outcome = None;
    for e in told.iter().filter_map(|e| e.as_event()) {
        match e {
            Event::MoveBlocked { at, toward, .. } => {
                assert!(seen(*at) && seen(*toward), "names a hidden tile: {e:?}")
            }
            Event::AttackPursuit {
                outcome: o,
                target_at,
                ..
            } => outcome = Some((*o, *target_at)),
            _ => {}
        }
    }
    assert_eq!(
        outcome,
        Some((events::PursuitOutcome::Followed, Some(hex(6, 5))))
    );
}
