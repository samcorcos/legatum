use super::*;
use crate::rules::test_support::*;
use crate::{GameState, Order, player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn war_pair() -> (GameState, CityId, CityId, UnitId, UnitId) {
    let mut s = game(&[0, 1]);
    s.setup.rule_experiments.formations = true;
    let home = city(&mut s, 0, hex(1, 1), 3);
    let enemy = city(&mut s, 1, hex(8, 5), 3);
    let u1 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let u2 = unit(&mut s, 0, UnitKind::Archer, hex(4, 5));
    crate::visibility::update_explored(&mut s);
    let idx = s.map.index(hex(8, 5)).unwrap();
    s.player_mut(P0).explored.set(idx);
    (s, home, enemy, u1, u2)
}

#[test]
fn form_reinforce_goal_and_switch_off_validation() {
    let (mut s, home, enemy, u1, u2) = war_pair();
    let v = player_view(&s, P0);

    // Forming an Army of 2 works and assigns General slot 0.
    let form = Order::FormArmy {
        units: vec![u1, u2],
        goal: FormationGoal::Assault { city: enemy },
        name: Some("First Army".into()),
    };
    let (fs, next_id, errs) = current(&v, std::slice::from_ref(&form));
    assert!(errs.is_empty(), "{errs:?}");
    assert_eq!(next_id, 1);
    assert_eq!(fs.len(), 1);
    assert_eq!(fs[0].general_slot, Some(0));
    assert_eq!(fs[0].units, vec![u1, u2]);
    assert_eq!(fs[0].goal, FormationGoal::Assault { city: enemy });

    // Hold goal on own city works too.
    let hold = Order::FormArmy {
        units: vec![u1],
        goal: FormationGoal::Hold { city: home },
        name: None,
    };
    let (fs2, _, errs2) = current(&v, &[hold]);
    assert!(errs2.is_empty(), "{errs2:?}");
    assert_eq!(fs2[0].goal, FormationGoal::Hold { city: home });

    // Forged FormationReport is always rejected.
    let report = Order::FormationReport {
        formations: vec![],
        next_id: 0,
    };
    assert!(!validate_orders(&s, P0, &[report]).is_empty());

    // With switch off, FormArmy is rejected and state JSON omits formation fields.
    s.setup.rule_experiments.formations = false;
    assert!(!validate_orders(&s, P0, &[form]).is_empty());
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("formations"));
    assert!(!json.contains("fallen_generals"));
}

#[test]
fn dissolve_and_remove_apply_after_combat_and_cannot_dodge_general_loss() {
    let mut s = game(&[0, 1]);
    s.setup.rule_experiments.formations = true;
    let home = city(&mut s, 0, hex(1, 1), 3);
    let _enemy_city = city(&mut s, 1, hex(10, 8), 3);
    let doomed = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&doomed).unwrap().hp = 5;
    let attacker = unit(&mut s, 1, UnitKind::Spearman, hex(6, 5));
    crate::visibility::update_explored(&mut s);

    // Put `doomed` in a 1-unit Army with General slot 0 and mark pending_dissolve = true.
    let report = Order::FormationReport {
        formations: vec![Formation {
            id: FormationId(0),
            owner: P0,
            general_slot: Some(0),
            name: "Doomed".into(),
            units: vec![doomed],
            goal: FormationGoal::Hold { city: home },
            by_hand: vec![],
            starting_size: 1,
            lost: 0,
            quiet: 0,
            ask: None,
            pending_dissolve: true,
            pending_remove: vec![],
        }],
        next_id: 1,
    };
    let attack = Order::MoveUnit {
        unit: attacker,
        to: hex(5, 5),
    };
    let orders = BTreeMap::from([(P0, vec![report.clone()]), (P1, vec![attack])]);
    let (after_killed, _) = resolve_turn(&s, &orders);
    assert!(!after_killed.units.contains_key(&doomed));
    assert!(after_killed.player(P0).formations.is_empty());
    // General 0 died in combat despite DissolveArmy being ordered that turn!
    assert_eq!(after_killed.player(P0).fallen_generals, vec![0]);

    // If the unit survives combat (no enemy attack), DissolveArmy succeeds and General 0 returns
    // to the pool (NOT fallen).
    let (after_safe, _) = resolve_turn(&s, &BTreeMap::from([(P0, vec![report])]));
    assert!(after_safe.units.contains_key(&doomed));
    assert!(after_safe.player(P0).formations.is_empty());
    assert!(after_safe.player(P0).fallen_generals.is_empty());
}

#[test]
fn movement_round_bars_non_goal_city_entry_and_allows_direct_order() {
    let mut s = game(&[0, 1]);
    s.setup.rule_experiments.formations = true;
    let _home = city(&mut s, 0, hex(1, 1), 3);
    let named = city(&mut s, 1, hex(10, 8), 3);
    let unnamed = city(&mut s, 1, hex(6, 5), 3);
    s.cities.get_mut(&unnamed).unwrap().hp = 0;
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    crate::visibility::update_explored(&mut s);

    let formation = Formation {
        id: FormationId(0),
        owner: P0,
        general_slot: Some(0),
        name: "Army 1".into(),
        units: vec![u],
        goal: FormationGoal::Assault { city: named },
        by_hand: vec![],
        starting_size: 1,
        lost: 0,
        quiet: 0,
        ask: None,
        pending_dissolve: false,
        pending_remove: vec![],
    };
    let step_in = Order::MoveUnit {
        unit: u,
        to: hex(6, 5),
    };
    // Under Army control: barred from entering `unnamed`.
    let (blocked, _) = resolve_turn(
        &s,
        &BTreeMap::from([(
            P0,
            vec![
                step_in.clone(),
                Order::FormationReport {
                    formations: vec![formation.clone()],
                    next_id: 1,
                },
            ],
        )]),
    );
    assert_eq!(blocked.cities[&unnamed].owner, P1);
    assert_eq!(blocked.units[&u].pos, hex(5, 5));

    // Direct manual order (`by_hand` contains `u`): allowed to enter `unnamed`.
    let mut manual = formation;
    manual.by_hand.push(u);
    let (entered, _) = resolve_turn(
        &s,
        &BTreeMap::from([(
            P0,
            vec![
                step_in,
                Order::FormationReport {
                    formations: vec![manual],
                    next_id: 1,
                },
            ],
        )]),
    );
    assert_eq!(entered.cities[&unnamed].owner, P0);
}

#[test]
fn stall_switches_to_ask_without_disbanding_and_fourth_army_gets_unnamed_commander() {
    let (mut s, home, enemy, u1, u2) = war_pair();
    let u3 = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
    let u4 = unit(&mut s, 0, UnitKind::Spearman, hex(2, 3));
    crate::visibility::update_explored(&mut s);

    // 4 Armies: slots 0, 1, 2, then None (unnamed commander).
    let v = player_view(&s, P0);
    let orders = vec![
        Order::FormArmy {
            units: vec![u1],
            goal: FormationGoal::Hold { city: home },
            name: None,
        },
        Order::FormArmy {
            units: vec![u2],
            goal: FormationGoal::Hold { city: home },
            name: None,
        },
        Order::FormArmy {
            units: vec![u3],
            goal: FormationGoal::Hold { city: home },
            name: None,
        },
        Order::FormArmy {
            units: vec![u4],
            goal: FormationGoal::Assault { city: enemy },
            name: None,
        },
    ];
    let (mut fs, _, errs) = current(&v, &orders);
    assert!(errs.is_empty(), "{errs:?}");
    assert_eq!(
        fs.iter().map(|f| f.general_slot).collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2), None]
    );

    // Stalling after STALL_TURNS sets ask = Some(Stalled) without disbanding.
    fs[3].quiet = STALL_TURNS - 1;
    s.player_mut(P0).formations = fs;
    let v2 = player_view(&s, P0);
    let (fs2, _, _) = current(&v2, &[]);
    assert_eq!(fs2.len(), 4);
    assert_eq!(fs2[3].ask, Some(FormationAsk::Stalled));
    assert_eq!(fs2[3].units, vec![u4]);
    assert_eq!(fs2[3].authorized_enemy_city(), None);
}

#[test]
fn capture_shows_finished_on_next_turn_and_clears_after_one_turn() {
    let mut s = game(&[0, 1]);
    s.setup.rule_experiments.formations = true;
    let _home = city(&mut s, 0, hex(1, 1), 3);
    let target1 = city(&mut s, 1, hex(6, 5), 3);
    let target2 = city(&mut s, 1, hex(10, 8), 3);
    s.cities.get_mut(&target1).unwrap().hp = 0;
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    crate::visibility::update_explored(&mut s);
    for h in [hex(6, 5), hex(10, 8)] {
        let idx = s.map.index(h).unwrap();
        s.player_mut(P0).explored.set(idx);
    }

    // Turn T: Army assaults and captures `target1`.
    let formation = Formation {
        id: FormationId(0),
        owner: P0,
        general_slot: Some(0),
        name: "Army 1".into(),
        units: vec![u],
        goal: FormationGoal::Assault { city: target1 },
        by_hand: vec![],
        starting_size: 1,
        lost: 0,
        quiet: 0,
        ask: None,
        pending_dissolve: false,
        pending_remove: vec![],
    };
    let (after_capture, _) = resolve_turn(
        &s,
        &BTreeMap::from([(
            P0,
            vec![
                Order::MoveUnit {
                    unit: u,
                    to: hex(6, 5),
                },
                Order::FormationReport {
                    formations: vec![formation],
                    next_id: 1,
                },
            ],
        )]),
    );
    assert_eq!(after_capture.cities[&target1].owner, P0);

    // Turn T+1 planning: `Finished` MUST remain visible in both view and `current(&v, &[])`.
    let v_t1 = player_view(&after_capture, P0);
    assert_eq!(
        v_t1.formations[0].goal,
        FormationGoal::Hold { city: target1 }
    );
    assert_eq!(v_t1.formations[0].ask, Some(FormationAsk::Finished));
    let (fs_t1, next_id, errs) = current(&v_t1, &[]);
    assert!(errs.is_empty());
    assert_eq!(fs_t1[0].goal, FormationGoal::Hold { city: target1 });
    assert_eq!(fs_t1[0].ask, Some(FormationAsk::Finished));

    // Path 1: Player assigns a new Assault goal on Turn T+1 -> clears `Finished` cleanly.
    let assign_next = Order::SetArmyGoal {
        formation: FormationId(0),
        goal: FormationGoal::Assault { city: target2 },
    };
    let (fs_reassigned, _, errs2) = current(&v_t1, &[assign_next]);
    assert!(errs2.is_empty(), "{errs2:?}");
    assert_eq!(
        fs_reassigned[0].goal,
        FormationGoal::Assault { city: target2 }
    );
    assert_eq!(fs_reassigned[0].ask, None);

    // Path 2: Player gives no new goal on Turn T+1 -> `Finished` clears at end of Turn T+1 so
    // Turn T+2 does not repeat the prompt.
    let (after_t1, _) = resolve_turn(
        &after_capture,
        &BTreeMap::from([(
            P0,
            vec![Order::FormationReport {
                formations: fs_t1,
                next_id,
            }],
        )]),
    );
    let v_t2 = player_view(&after_t1, P0);
    assert_eq!(
        v_t2.formations[0].goal,
        FormationGoal::Hold { city: target1 }
    );
    assert_eq!(v_t2.formations[0].ask, None);
}
