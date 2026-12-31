//! What a player learns of a pursuit (#4642, #4670): the turn's events as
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
    check_blocked_pursuit(UnitKind::Horseman, 6);
}

#[test]
fn a_blocked_spearman_does_not_name_a_tile_seen_only_in_passing() {
    check_blocked_pursuit(UnitKind::Spearman, 6);
}

#[test]
fn a_blocked_tank_does_not_name_a_tile_seen_only_in_passing() {
    check_blocked_pursuit(UnitKind::Tank, 6);
}

#[test]
fn the_spotter_can_leave_even_if_the_target_stays_put() {
    check_blocked_pursuit(UnitKind::Tank, 5);
}

fn check_blocked_pursuit(kind: UnitKind, end_col: i32) {
    // The Swiss Scout crosses the mountains and either stays hidden at (5, 5) or
    // comes back into view at (6, 5). The pursuer stops on the near side.
    let end = hex(end_col, 5);
    let (mut s, orders, attacker, scout) = mountain_crossing(kind, end);
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 5));
    for player in 0..3 {
        visibility::reveal_all_to_team(&mut s, PlayerId(player));
    }
    let before = event_visibility_view(&s, ME);
    let (after, events) = resolve_turn(&s, &orders);
    assert_eq!(after.units[&scout].pos, end, "{events:?}");
    assert_eq!(
        after.units[&attacker].pos,
        hex(3, 5),
        "{kind:?}: {events:?}"
    );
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
    let expected = if seen(end) {
        (events::PursuitOutcome::Followed, Some(end))
    } else {
        (events::PursuitOutcome::LostSight, None)
    };
    assert_eq!(outcome, Some(expected));
}

fn mountain_crossing(
    kind: UnitKind,
    end: Hex,
) -> (GameState, BTreeMap<PlayerId, Vec<Order>>, UnitId, UnitId) {
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::Mongols, Faction::Switzerland, Faction::India],
        RelationState::War,
    );
    for row in 0..s.map.height {
        s.map.get_mut(hex(4, row)).unwrap().terrain = Terrain::Mountains;
    }
    for col in 3..11 {
        s.map.get_mut(hex(col, 5)).unwrap().road = 1;
    }
    spawn_city(&mut s, 0, "Home", hex(1, 9));
    spawn_city(&mut s, 1, "Home", hex(10, 9));
    spawn_city(&mut s, 2, "Home", hex(10, 0));
    let attacker = spawn_unit(&mut s, 0, kind, hex(1, 5));
    // Give the Spearman a third move so it still seeks a route after two steps.
    if kind == UnitKind::Spearman {
        let u = s.units.get_mut(&attacker).unwrap();
        u.promotions.push(VeteranPerk::Vanguard);
        u.moves_left = 3;
    }
    let go = |unit, to| Order::MoveUnit { unit, to };
    let mut attack = vec![go(attacker, hex(3, 5))];
    if kind != UnitKind::Horseman {
        // Foot units and tanks need a spotter. The spotter sees (5, 5) only in passing.
        let spotter = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(7, 3));
        attack.push(walk(spotter, &[hex(6, 3), hex(5, 3), hex(5, 2)]));
    }
    let scout = spawn_unit(&mut s, 1, UnitKind::Scout, hex(3, 5));
    let orders = BTreeMap::from([(ME, attack), (PlayerId(1), vec![go(scout, end)])]);
    (s, orders, attacker, scout)
}

#[test]
fn a_blocked_pursuer_does_not_reveal_a_hidden_death() {
    for kind in [UnitKind::Spearman, UnitKind::Tank] {
        let (mut s, mut orders, attacker, scout) = mountain_crossing(kind, hex(5, 5));
        // A third empire strikes the Scout after the spotter leaves.
        let killer = spawn_unit(&mut s, 2, UnitKind::Horseman, hex(9, 5));
        orders.insert(
            PlayerId(2),
            vec![walk(killer, &[hex(8, 5), hex(7, 5), hex(6, 5), hex(5, 5)])],
        );
        let alive = play(s.clone(), &orders);
        s.units.get_mut(&scout).unwrap().hp = 1;
        let dead = play(s, &orders);
        assert!(alive.after.units[&scout].hp < 100);
        assert!(!dead.after.units.contains_key(&scout));
        assert!(alive.events.contains("LostSight"));
        assert_eq!(
            alive.after.units[&attacker].needs_orders,
            dead.after.units[&attacker].needs_orders
        );
        assert_eq!(alive.events, dead.events);
        assert_eq!(alive.report, dead.report);
    }
}

fn escaping_horse(hp: i32, witnessed: bool) -> (Seen, UnitId, UnitId) {
    let mut s = field();
    let spear = spawn_unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
    let horse = spawn_unit(&mut s, 1, UnitKind::Horseman, hex(6, 5));
    s.units.get_mut(&horse).unwrap().hp = hp;
    let killer = spawn_unit(&mut s, 2, UnitKind::Horseman, hex(11, 5));
    if witnessed {
        spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 3));
    }
    let orders = BTreeMap::from([
        (
            ME,
            vec![Order::MoveUnit {
                unit: spear,
                to: hex(6, 5),
            }],
        ),
        (PlayerId(1), vec![walk(horse, &[hex(7, 5), hex(8, 5)])]),
        (
            PlayerId(2),
            vec![walk(killer, &[hex(10, 5), hex(9, 5), hex(8, 5)])],
        ),
    ]);
    (play(s, &orders), spear, horse)
}

#[test]
fn an_escaping_horse_can_die_unseen() {
    let (alive, spear, horse) = escaping_horse(100, false);
    let (dead, ..) = escaping_horse(1, false);
    assert_eq!(alive.after.units[&horse].pos, hex(8, 5));
    assert!(alive.after.units[&horse].hp < 100);
    assert!(!dead.after.units.contains_key(&horse));
    let (a, d) = (&alive.after.units[&spear], &dead.after.units[&spear]);
    assert_eq!(a.pos, hex(5, 5));
    assert!(!a.needs_orders);
    assert_eq!((a.pos, a.needs_orders), (d.pos, d.needs_orders));
    assert_eq!(alive.events, dead.events);
    assert_eq!(alive.report, dead.report);
    assert!(
        alive
            .report
            .iter()
            .any(|line| line.contains("your Spearman lost sight of it")),
        "{:?}",
        alive.report
    );
}

#[test]
fn a_witnessed_horse_death_is_not_an_escape() {
    let (dead, _, horse) = escaping_horse(1, true);
    assert!(!dead.after.units.contains_key(&horse));
    assert!(dead.events.contains("UnitDestroyed"));
    assert!(!dead.events.contains("AttackPursuit"));
    assert!(
        !dead
            .report
            .iter()
            .any(|line| line.contains("rode away") || line.contains("lost sight"))
    );
}

#[test]
fn no_pursuer_reveals_a_hidden_loss() {
    // All active ground units can be targets. A Settler is captured instead of killed.
    let ground = UnitKind::ALL
        .into_iter()
        .filter(|&k| !data::is_aircraft(k) && k != UnitKind::HeirToTheThrone);
    for kind in ground.clone().filter(|&k| data::unit_stats(k).military) {
        for prey in ground.clone() {
            let mut s = field();
            let attacker = spawn_unit(&mut s, 0, kind, hex(0, 5));
            // The spotter loses sight in the round of the strike. A pursuer with
            // moves left must stop without learning whether the target survived.
            let spotter = spawn_unit(&mut s, 0, UnitKind::Scout, hex(5, 3));
            let target = spawn_unit(&mut s, 1, prey, hex(6, 5));
            s.units.get_mut(&target).unwrap().hp = 1;
            // Army totals are public. India attacks an identical second unit in the
            // survival case, so only the identity of the hidden casualty changes.
            let other = spawn_unit(&mut s, 1, prey, hex(8, 2));
            s.units.get_mut(&other).unwrap().hp = 1;
            let killer = spawn_unit(&mut s, 2, UnitKind::AutonomousArmour, hex(11, 5));
            let mut orders = BTreeMap::from([
                (
                    ME,
                    vec![
                        Order::MoveUnit {
                            unit: attacker,
                            to: hex(6, 5),
                        },
                        walk(spotter, &[hex(6, 3), hex(7, 3), hex(7, 2)]),
                    ],
                ),
                (
                    PlayerId(1),
                    vec![
                        walk(target, &[hex(7, 5), hex(8, 5)]),
                        walk(other, &[hex(9, 2), hex(9, 3)]),
                    ],
                ),
            ]);
            orders.insert(
                PlayerId(2),
                vec![walk(killer, &[hex(10, 5), hex(10, 4), hex(9, 3)])],
            );
            let alive = play(s.clone(), &orders);
            orders.insert(
                PlayerId(2),
                vec![walk(killer, &[hex(10, 5), hex(9, 5), hex(8, 5)])],
            );
            let lost = play(s, &orders);
            let case = format!("{kind:?} pursuing {prey:?}");
            assert_eq!(alive.after.units[&target].pos, hex(8, 5), "{case}");
            let removed = |seen: &Seen, id| {
                seen.after
                    .units
                    .get(&id)
                    .is_none_or(|u| u.owner != PlayerId(1))
            };
            assert!(
                removed(&alive, other) && removed(&lost, target),
                "{case}: {:?}",
                lost.report
            );
            assert!(
                alive.events.contains("AttackPursuit"),
                "{case}: {:?}",
                alive.report
            );
            let a = &alive.after.units[&attacker];
            let b = &lost.after.units[&attacker];
            assert_eq!(
                (a.pos, a.moves_left, a.needs_orders),
                (b.pos, b.moves_left, b.needs_orders),
                "{case}"
            );
            assert_eq!(alive.events, lost.events, "{case}");
            assert_eq!(alive.report, lost.report, "{case}");
            assert!(
                player_view(&alive.after, ME) == player_view(&lost.after, ME),
                "{case}: player views differ"
            );
        }
    }
}

#[test]
fn a_friend_behind_stopped_pursuers_cannot_reveal_a_hidden_death() {
    let run = |hp, witness| {
        let mut s = field();
        s.players[0].gold = 100;
        // The narrow road makes the Horseman wait for the two Musketmen or detour south.
        for col in [0, 1, 2, 4, 5] {
            s.map.get_mut(hex(col, 5)).unwrap().road = 0;
        }
        for row in [4, 6] {
            s.map.get_mut(hex(2, row)).unwrap().terrain = Terrain::Mountains;
        }
        s.map.get_mut(hex(3, 4)).unwrap().terrain = Terrain::Hills;
        let first = spawn_unit(&mut s, 0, UnitKind::Musketman, hex(1, 5));
        let second = spawn_unit(&mut s, 0, UnitKind::Musketman, hex(2, 5));
        let friend = spawn_unit(&mut s, 0, UnitKind::Horseman, hex(0, 5));
        let spotter = spawn_unit(&mut s, 0, UnitKind::Scout, hex(5, 3));
        let target = spawn_unit(&mut s, 1, UnitKind::Scout, hex(6, 5));
        s.units.get_mut(&target).unwrap().hp = hp;
        let killer = spawn_unit(&mut s, 2, UnitKind::Horseman, hex(10, 5));
        if witness {
            spawn_unit(&mut s, 0, UnitKind::Scout, hex(8, 3));
        }
        let go = |unit, col| Order::MoveUnit {
            unit,
            to: hex(col, 5),
        };
        let orders = BTreeMap::from([
            (
                ME,
                vec![
                    go(first, 6),
                    go(second, 6),
                    go(friend, 4),
                    walk(spotter, &[hex(6, 3), hex(7, 2)]),
                ],
            ),
            (PlayerId(1), vec![walk(target, &[hex(7, 5), hex(8, 5)])]),
            (PlayerId(2), vec![walk(killer, &[hex(9, 5), hex(8, 5)])]),
        ]);
        let seen = play(s, &orders);
        assert_eq!(seen.after.units.contains_key(&target), hp == 100);
        (seen, friend)
    };
    let (alive, friend) = run(100, false);
    let (dead, _) = run(1, false);
    let (seen, _) = run(1, true);
    assert_eq!(alive.after.units[&friend].pos, hex(2, 5));
    assert_eq!(alive.after.units[&friend], dead.after.units[&friend]);
    // If the team saw the kill, the destination clears and the detour stays available.
    assert_eq!(seen.after.units[&friend].pos, hex(4, 6));
    assert_eq!(alive.events, dead.events);
    assert_eq!(alive.report, dead.report);
    assert!(seen.events.contains("UnitDestroyed"));
}
