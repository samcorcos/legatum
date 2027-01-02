use legatum_core::diplomacy::{
    DiplomacyState, DiplomacyView, ProposalId, RelationState, TreatyKind,
};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{City, Map};
use legatum_core::*;

fn h(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}
/// Gold the fixture's one city per empire makes each turn (its center tile), which these
/// otherwise empty economies earn on top of every treaty cost.
const CITY_GOLD: i32 = 1;
fn game(teams: &[u8]) -> GameState {
    let mut setup = GameSetup::all_ai(19);
    // These tests isolate treaty rules from unit upkeep in their empty economies.
    setup.width = 16;
    setup.height = 12;
    setup.players.truncate(teams.len());
    for (p, team) in setup.players.iter_mut().zip(teams) {
        p.team = TeamId(*team);
    }
    let mut s = blank_game(&setup, Map::new(16, 12, Terrain::Grassland));
    // A city in the bottom row keeps every party alive (no cities = eliminated), so tests
    // isolate diplomacy from conquest.
    for i in 0..teams.len() {
        let settler = spawn_unit(
            &mut s,
            PlayerId(i as u8),
            UnitKind::Settler,
            h(i as i32 * 5, 11),
        );
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    // These tests isolate treaty rules from first contact (tested on its own below).
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    s
}
fn connect_first_two(s: &mut GameState) {
    roads::connect(&mut s.map, h(0, 11), &[h(5, 11)]);
    for (i, tile) in s.map.tiles.iter().enumerate() {
        if tile.is_road() {
            for p in &mut s.players {
                p.explored.set(i);
            }
        }
    }
}

fn war(to: u8) -> Order {
    Order::DeclareWar {
        against: TeamId(to),
        breach: false,
    }
}
fn offer(to: u8) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind: TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    }
}
fn response(id: u32, accept: bool) -> Order {
    Order::RespondToProposal {
        proposal: ProposalId(id),
        accept,
        explanation: None,
    }
}
fn step(s: &GameState, orders: &[(u8, Vec<Order>)]) -> (GameState, Vec<Event>) {
    resolve_turn(
        s,
        &orders
            .iter()
            .map(|(p, os)| (PlayerId(*p), os.clone()))
            .collect(),
    )
}
fn establish_war(s: &GameState) -> GameState {
    step(s, &[(0, vec![war(1)])]).0
}
fn relation(s: &GameState) -> &legatum_core::diplomacy::Relation {
    s.diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(0), TeamId(1))
        .unwrap()
}
fn city(s: &mut GameState, p: u8, at: Hex) -> CityId {
    let id = s.alloc_city_id();
    s.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            id,
            owner: PlayerId(p),
            founder: PlayerId(p),
            name: "Border city".into(),
            pos: at,
            population: 2,
            food_stored: 0,
            production_stored: 0,
            producing: None,
            bought: None,
            production_queue: Vec::new(),
            production_banked: Vec::new(),
            walls_fraction: 0,
            production_queue_notified: Default::default(),
            last_purchase_turn: None,
            buildings: Default::default(),
            walls_level: 0,
            walls_upgrades: 0,
            walls_damage: 0,
            hp: data::CITY_HP,
            grown_tiles: Vec::new(),
            tiles_claimed: 0,
            is_capital: false,
            original_capital: false,
            greece_captive_paid: Default::default(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: 1,
            resistance: 0,
            razing: false,
            governor_pick: None,
            forge_declined: false,
        },
    );
    s.map.get_mut(at).unwrap().owner = Some(PlayerId(p));
    s.map.get_mut(at).unwrap().city = Some(id);
    id
}
#[test]
fn a_declaration_at_plain_peace_is_a_surprise_war_that_attacks_this_turn() {
    // G20 (Civ 6 surprise war): with no Alliance, War starts at the start of this
    // turn's resolution, so the attack ordered with it resolves in the same turn.
    let mut s = game(&[0, 1]);
    let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(4, 4));
    let b = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(5, 4));
    assert!(!s.at_war(PlayerId(0), PlayerId(1)));
    let view = player_view(&s, PlayerId(0));
    assert!(forecast_attack(&view, a, h(5, 4)).is_none());
    let forecast = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == war(1))
        .unwrap();
    assert_eq!(
        forecast.effective_turn, 1,
        "War starts in the turn it is declared"
    );
    assert_eq!(forecast.blocked_reason, None);
    let (next, events) = step(
        &s,
        &[(
            0,
            vec![
                war(1),
                Order::MoveUnit {
                    unit: a,
                    to: h(5, 4),
                },
            ],
        )],
    );
    assert!(next.units[&b].hp < 100);
    assert!(events.iter().any(|e| matches!(e, Event::Battle { .. })));
    assert_eq!(next.turn, 2);
    assert!(next.at_war(PlayerId(0), PlayerId(1)));
    assert_eq!(
        events
            .iter()
            .filter(
                |e| matches!(e, Event::WarDeclared { relation } if relation.effective_turn == 1)
            )
            .count(),
        1,
        "declared once, effective this turn"
    );
    assert_eq!(relation(&next).state, RelationState::War);
}

#[test]
fn declaration_wakes_sleepers_for_an_existing_peaceful_army_only_once() {
    for kind in [UnitKind::Settler, UnitKind::Spearman] {
        for declarer in [0, 1] {
            let mut s = game(&[0, 1]);
            // This test exercises diplomacy wakeups with ordinary movement range.
            s.player_mut(PlayerId(0)).faction = Faction::Switzerland;
            let sleeper = spawn_unit(&mut s, PlayerId(0), kind, h(6, 4));
            let enemy = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(8, 4));
            let arrival = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(6, 8));
            let sleep = vec![(
                0,
                vec![Order::SleepUnit {
                    unit: sleeper,
                    until_healed: false,
                }],
            )];
            let wake = Event::UnitAwakened {
                unit: sleeper,
                owner: PlayerId(0),
                unit_kind: kind,
                at: h(6, 4),
            };
            let (s, events) = step(&s, &sleep);
            assert_eq!(s.units[&sleeper].standing_order, Some(StandingOrder::Sleep));
            assert!(!events.contains(&wake));
            assert!(
                player_view(&s, PlayerId(0))
                    .units
                    .iter()
                    .any(|u| u.id == enemy)
            );
            let s = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();

            let (mut s, events) = step(&s, &[(declarer, vec![war(1 - declarer)])]);
            assert!(s.at_war(PlayerId(0), PlayerId(1)));
            assert_eq!(s.units[&sleeper].standing_order, None);
            assert!(s.units[&sleeper].needs_orders);
            assert_eq!(events.iter().filter(|e| **e == wake).count(), 1);

            // Re-sleeping accepts this army, including after a save/load boundary.
            for orders in [&sleep[..], &[]] {
                let (next, events) = step(&s, orders);
                assert_eq!(
                    next.units[&sleeper].standing_order,
                    Some(StandingOrder::Sleep)
                );
                assert!(!next.units[&sleeper].needs_orders);
                assert!(!events.contains(&wake));
                s = serde_json::from_str(&serde_json::to_string(&next).unwrap()).unwrap();
            }
            let (s, events) = step(
                &s,
                &[(
                    1,
                    vec![Order::MoveUnit {
                        unit: arrival,
                        to: h(6, 6),
                    }],
                )],
            );
            assert_eq!(s.units[&sleeper].standing_order, None);
            assert!(s.units[&sleeper].needs_orders);
            assert_eq!(events.iter().filter(|e| **e == wake).count(), 1);
        }
    }
}

#[test]
fn simultaneous_declarations_have_one_war_id_and_no_defender() {
    let s = game(&[0, 1]);
    let (s, events) = step(&s, &[(1, vec![war(0)]), (0, vec![war(1)])]);
    assert_eq!(relation(&s).declarers, [TeamId(0), TeamId(1)]);
    assert_eq!(relation(&s).war_id, Some(1));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::WarDeclared { .. }))
            .count(),
        1
    );
    assert!(
        validate_orders(&s, PlayerId(0), &[war(1)])[0]
            .message
            .contains("Already")
    );
}

#[test]
fn offers_have_three_response_turns_and_peace_has_ten_guaranteed_resolutions() {
    let s = establish_war(&game(&[0, 1])); // P2
    let (s, _) = step(&s, &[(0, vec![offer(1)])]); // P3, reply through P5
    let p = &s.diplomacy.as_ref().unwrap().proposals[0];
    assert_eq!((p.created_turn, p.respond_by), (3, 5));
    let (s, _) = step(&s, &[]); // P4
    let (s, _) = step(&s, &[]); // P5: last legal response
    assert!(validate_orders(&s, PlayerId(1), &[response(1, true)]).is_empty());
    let (s, events) = step(&s, &[(1, vec![response(1, true)])]); // P6 peace
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::PeaceEstablished { .. }))
    );
    assert_eq!(relation(&s).guarantee_until, 16);
    assert!(!validate_orders(&s, PlayerId(0), &[war(1)]).is_empty()); // R6 protected
    assert_eq!(
        player_view(&s, PlayerId(0))
            .diplomacy
            .actions
            .iter()
            .find(|a| a.order == war(1))
            .unwrap()
            .effective_turn,
        16
    );
    let (s, _) = step(&s, &[]); // P7, R7 protected
    assert!(!validate_orders(&s, PlayerId(0), &[war(1)]).is_empty());
    let mut s = step(&s, &[]).0; // P8
    while s.turn < 16 {
        assert!(!validate_orders(&s, PlayerId(0), &[war(1)]).is_empty());
        s = step(&s, &[]).0;
    }
    // A declaration cannot be queued on the last protected planning turn.
    assert!(validate_orders(&s, PlayerId(0), &[war(1)]).is_empty());
    assert!(
        step(&s, &[(0, vec![war(1)])])
            .0
            .at_war(PlayerId(0), PlayerId(1))
    );
}

#[test]
fn athens_sparta_save_sequence_cannot_restart_war_at_turns_199_or_204() {
    // Extracted from peace-flipflop-athens-20261025-0915.legatum: Athens declared
    // on 193, offered Peace on 194, and Sparta accepted on 195 (Peace effective
    // 196, old guarantee_until 199). Athens declared on 199, offered again on
    // 200, Sparta accepted on 201 (Peace effective 202, until 205), and Athens
    // queued War on 204 for the 205 boundary. Chronicle turns label resolution;
    // Relation.effective_turn labels when the new state begins.
    let mut s = game(&[0, 3]);
    s.players[0].faction = Faction::Sparta;
    s.players[1].faction = Faction::Athens;
    s.turn = 196;
    let r = s.diplomacy.as_mut().unwrap().relations.get_mut(0).unwrap();
    r.state = RelationState::Peace;
    r.effective_turn = 196;
    r.guarantee_until = 199;
    s.turn = 199;
    assert!(validate_orders(&s, PlayerId(1), &[war(0)]).is_empty());
    s.diplomacy.as_mut().unwrap().relations[0].guarantee_until =
        196 + legatum_core::diplomacy::PEACE_TRUCE_TURNS;
    assert!(
        !validate_orders(&s, PlayerId(1), &[war(0)]).is_empty(),
        "a new treaty would still protect turn 199"
    );

    s.turn = 202;
    let r = s.diplomacy.as_mut().unwrap().relations.get_mut(0).unwrap();
    r.effective_turn = 202;
    r.guarantee_until = 205;
    s.turn = 204;
    assert!(!validate_orders(&s, PlayerId(1), &[war(0)]).is_empty());
    s.turn = 205;
    assert!(validate_orders(&s, PlayerId(1), &[war(0)]).is_empty());
    let r = s.diplomacy.as_mut().unwrap().relations.get_mut(0).unwrap();
    r.guarantee_until = 202 + legatum_core::diplomacy::PEACE_TRUCE_TURNS;
    for turn in [202, 204, 205, 210, 211] {
        s.turn = turn;
        let errors = validate_orders(&s, PlayerId(1), &[war(0)]);
        assert!(!errors.is_empty(), "turn {turn} must be protected");
        assert!(errors[0].message.contains("Peace with Sparta"));
        assert!(errors[0].message.contains("through turn 211"));
    }
    assert!(!legatum_core::diplomacy::surprise_war(
        s.diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(3))
            .unwrap(),
        s.turn
    ));
    s.turn = 212;
    assert!(validate_orders(&s, PlayerId(1), &[war(0)]).is_empty());
    assert!(legatum_core::diplomacy::surprise_war(
        s.diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(3))
            .unwrap(),
        s.turn
    ));
}

#[test]
fn unanswered_offers_expire_only_after_last_response_and_rejection_is_reported() {
    let s = establish_war(&game(&[0, 1]));
    let (s, _) = step(&s, &[(0, vec![offer(1)])]);
    let (rejected, events) = step(&s, &[(1, vec![response(1, false)])]);
    assert!(rejected.diplomacy.unwrap().proposals.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalRejected { .. }))
    );
    let (s, _) = step(&s, &[]);
    let (s, _) = step(&s, &[]);
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 1);
    let (s, events) = step(&s, &[]);
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalExpired { .. }))
    );
}

#[test]
fn teammate_lower_id_wins_and_all_teammates_see_the_superseded_order() {
    let s = establish_war(&game(&[0, 0, 1]));
    let (s, events) = step(&s, &[(1, vec![offer(1)]), (0, vec![offer(1)])]);
    assert_eq!(
        s.diplomacy.as_ref().unwrap().proposals[0].proposer,
        PlayerId(0)
    );
    assert!(events.iter().any(|e| matches!(e, Event::OrderSuperseded { decision } if decision.player == PlayerId(1) && decision.winner == PlayerId(0))));
    assert_eq!(
        player_view(&s, PlayerId(0)).diplomacy.superseded,
        player_view(&s, PlayerId(1)).diplomacy.superseded
    );
    assert!(player_view(&s, PlayerId(2)).diplomacy.superseded.is_empty());
    let s = step(&s, &[(2, vec![response(1, true)])]).0;
    assert!(!s.at_war(PlayerId(1), PlayerId(2)));
    assert!(!validate_orders(&s, PlayerId(0), &[war(0)]).is_empty());
}

#[test]
fn competing_proposals_and_withdrawal_before_acceptance_are_deterministic() {
    let s = establish_war(&game(&[0, 1]));
    let (s, events) = step(&s, &[(1, vec![offer(0)]), (0, vec![offer(1)])]);
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 1);
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals[0].from, TeamId(0));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::OrderFailed {
            player: PlayerId(1),
            ..
        }
    )));
    let (s, events) = step(
        &s,
        &[
            (
                0,
                vec![Order::WithdrawProposal {
                    proposal: ProposalId(1),
                }],
            ),
            (1, vec![response(1, true)]),
        ],
    );
    assert_eq!(relation(&s).state, RelationState::War);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalWithdrawn { .. }))
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::OrderFailed {
            player: PlayerId(1),
            ..
        }
    )));
}

#[test]
fn accepting_peace_does_not_cancel_the_current_city_assault_which_voids_the_offer() {
    let mut s = establish_war(&game(&[0, 1]));
    let c = city(&mut s, 1, h(6, 4));
    // P1 keeps its own original capital elsewhere, so the capitals victory does not end the game
    // with the assault.
    let home = city(&mut s, 1, h(13, 9));
    s.cities.get_mut(&home).unwrap().original_capital = true;
    let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 4));
    let (mut s, _) = step(&s, &[(0, vec![offer(1)])]);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let (s, events) = step(
        &s,
        &[
            (
                0,
                vec![Order::MoveUnit {
                    unit: a,
                    to: h(6, 4),
                }],
            ),
            (1, vec![response(1, true)]),
        ],
    );
    assert_eq!(s.cities[&c].owner, PlayerId(0));
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(1)));
    assert_eq!(relation(&s).state, RelationState::War);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CityCaptured { .. }))
    );
}

#[test]
fn three_way_neutral_claimant_is_undamaged_and_blocks_occupation() {
    let mut s = establish_war(&game(&[0, 1, 2]));
    let target = h(6, 5);
    let positions = target.neighbors();
    let mut ids = Vec::new();
    for i in 0..3 {
        ids.push(spawn_unit(
            &mut s,
            PlayerId(i),
            UnitKind::Spearman,
            positions[i as usize],
        ));
    }
    let orders: Vec<_> = ids
        .iter()
        .enumerate()
        .map(|(p, id)| {
            (
                p as u8,
                vec![Order::MoveUnit {
                    unit: *id,
                    to: target,
                }],
            )
        })
        .collect();
    let (s, events) = step(&s, &orders);
    assert_eq!(s.units[&ids[2]].hp, 100);
    assert!(!s.units.values().any(|u| u.pos == target));
    let battles: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::Battle { .. }))
        .collect();
    assert_eq!(battles.len(), 1);
    assert!(matches!(
        battles[0],
        Event::Battle {
            attacker_owner: PlayerId(0),
            defender: events::Defender::Unit {
                owner: PlayerId(1),
                ..
            },
            ..
        }
    ));
}

#[test]
fn peaceful_claimants_never_fight_the_stronger_enters_and_neutral_occupants_block() {
    // Units of teams at Peace claiming one tile: the stronger moves in, the other stays put,
    // and nobody fights or captures (Sam, 2026-11-22). Equal strength is drawn by seed.
    for civilian in [false, true] {
        let mut s = game(&[0, 1]);
        let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(4, 4));
        let b = spawn_unit(
            &mut s,
            PlayerId(1),
            if civilian {
                UnitKind::Settler
            } else {
                UnitKind::Spearman
            },
            h(6, 4),
        );
        let (next, events) = step(
            &s,
            &[
                (
                    0,
                    vec![Order::MoveUnit {
                        unit: a,
                        to: h(5, 4),
                    }],
                ),
                (
                    1,
                    vec![Order::MoveUnit {
                        unit: b,
                        to: h(5, 4),
                    }],
                ),
            ],
        );
        let entered: Vec<_> = [a, b]
            .into_iter()
            .filter(|u| next.units[u].pos == h(5, 4))
            .collect();
        assert_eq!(entered.len(), 1, "exactly one enters");
        if civilian {
            assert_eq!(entered, [a], "the Spearman is stronger than the Settler");
            assert_eq!(next.units[&b].owner, PlayerId(1), "never captured");
        }
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Battle { .. } | Event::SettlerCaptured { .. }))
        );
        s.units.get_mut(&b).unwrap().pos = h(5, 4);
        let next = step(
            &s,
            &[(
                0,
                vec![Order::MoveUnit {
                    unit: a,
                    to: h(5, 4),
                }],
            )],
        )
        .0;
        assert_eq!(next.units[&a].pos, s.units[&a].pos);
    }
}

#[test]
fn closed_borders_require_progress_to_exit_and_forbid_healing_fortifying_or_attacking() {
    let mut s = game(&[0, 1, 2]);
    // Byzantium may peacefully camp foreign land, and Celts land causes attrition.
    // This fixture isolates closed-border egress from both faction rules.
    s.player_mut(PlayerId(0)).faction = Faction::Switzerland;
    s.player_mut(PlayerId(1)).faction = Faction::Switzerland;
    let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(6, 5));
    for tile in h(6, 5).within(2) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(1));
    }
    s.units.get_mut(&a).unwrap().hp = 60;
    s.units.get_mut(&a).unwrap().fortify = 6;
    let view = player_view(&s, PlayerId(0));
    let healing = view
        .units
        .iter()
        .find(|u| u.id == a)
        .unwrap()
        .resting_heal
        .as_ref()
        .unwrap();
    assert_eq!(healing.total, 0);
    assert_eq!(healing.parts, vec![("Closed foreign territory".into(), 0)]);
    let skip = Order::SkipUnit { unit: a };
    assert!(!validate_orders(&s, PlayerId(0), std::slice::from_ref(&skip)).is_empty());
    let (walking, _) = step(&s, &[(0, vec![skip])]);
    assert_eq!((walking.units[&a].hp, walking.units[&a].fortify), (60, 0));
    assert_ne!(walking.units[&a].pos, h(6, 5));
    let toward_exit = h(6, 5).neighbors()[0];
    let (s, _) = step(
        &s,
        &[(
            0,
            vec![Order::MoveUnit {
                unit: a,
                to: toward_exit,
            }],
        )],
    );
    assert_eq!(s.units[&a].pos, toward_exit);
    let (next, _) = step(
        &s,
        &[(
            0,
            vec![Order::MoveUnit {
                unit: a,
                to: h(6, 5),
            }],
        )],
    );
    assert!(
        next.unit_in_open_land(&next.units[&a]),
        "invalid move defaults to walking out"
    );
    let mut s = s;
    spawn_unit(
        &mut s,
        PlayerId(2),
        UnitKind::Spearman,
        toward_exit.neighbors()[0],
    );
    let (s, _) = step(&s, &[(0, vec![war(2), walk(a, toward_exit.neighbor(1))])]);
    let order = Order::RangedAttack {
        unit: a,
        target: toward_exit.neighbors()[0],
    };
    assert!(!validate_orders(&s, PlayerId(0), &[order]).is_empty());
    assert!(
        forecast_attack(&player_view(&s, PlayerId(0)), a, toward_exit.neighbors()[0]).is_none()
    );
}

#[test]
fn explicit_attack_forecasts_reject_closed_territory_like_validation() {
    let (mut s, _) = step(&game(&[0, 1, 2, 0]), &[(0, vec![war(2)])]);
    let origin = h(6, 5);
    let target = h(7, 5);
    let archer = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, origin);
    spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, target);
    let shot = Order::RangedAttack {
        unit: archer,
        target,
    };
    for owner in [
        Some(PlayerId(1)),
        None,
        Some(PlayerId(0)),
        Some(PlayerId(2)),
        Some(PlayerId(3)),
    ] {
        s.map.get_mut(origin).unwrap().owner = owner;
        let view = player_view(&s, PlayerId(0));
        let closed = owner == Some(PlayerId(1));
        for mode in [AttackMode::Melee, AttackMode::Ranged] {
            assert_eq!(
                forecast_attack_mode(&view, archer, target, mode).is_none(),
                closed
            );
        }
        assert_eq!(forecast_attack(&view, archer, target).is_none(), closed);
        let errors = validate_orders(&s, PlayerId(0), std::slice::from_ref(&shot));
        if closed {
            assert_eq!(
                errors,
                vec![OrderError {
                    index: 0,
                    message: "Move closer to an exit from closed foreign territory".into()
                }]
            );
        } else {
            assert!(errors.is_empty(), "{errors:?}");
        }
    }
}

#[test]
fn neutral_units_do_not_block_city_healing() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, h(5, 5));
    s.cities.get_mut(&c).unwrap().hp = 100;
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(6, 5));
    let (s, _) = step(&s, &[]);
    assert!(s.cities[&c].hp > 100);
}

#[test]
fn save_load_continuation_preserves_pending_offers_versions_timers_and_events() {
    let s = establish_war(&game(&[0, 1]));
    let (s, _) = step(&s, &[(0, vec![offer(1)])]);
    let mut live = s;
    let mut restored: GameState =
        serde_json::from_str(&serde_json::to_string(&live).unwrap()).unwrap();
    let mut orders_by_turn = vec![vec![(1, vec![response(1, true)])]];
    orders_by_turn.extend((0..legatum_core::diplomacy::PEACE_TRUCE_TURNS).map(|_| vec![]));
    orders_by_turn.push(vec![(0, vec![war(1)])]);
    for orders in orders_by_turn {
        let (next, events) = step(&live, &orders);
        let (loaded_next, loaded_events) = step(&restored, &orders);
        assert_eq!(next.hash(), loaded_next.hash());
        assert_eq!(events, loaded_events);
        live = next;
        restored = serde_json::from_str(&serde_json::to_string(&loaded_next).unwrap()).unwrap();
    }
    assert!(live.at_war(PlayerId(0), PlayerId(1)));
}

#[test]
fn proposals_and_superseded_orders_are_private_but_declarations_are_public() {
    let s = establish_war(&game(&[0, 1, 2]));
    let (after, events) = step(&s, &[(0, vec![offer(1)])]);
    assert!(
        player_view(&after, PlayerId(2))
            .diplomacy
            .proposals
            .is_empty()
    );
    for p in 0..3 {
        let before_view = player_view(&s, PlayerId(p));
        let after_view = player_view(&after, PlayerId(p));
        let visible = event_visibility::visible_events(&events, &before_view, &after_view);
        assert_eq!(!visible.is_empty(), p != 2);
    }
    assert_eq!(
        validate_orders(&after, PlayerId(2), &[response(1, true)]),
        validate_orders(&after, PlayerId(2), &[response(999, true)])
    );
}

#[test]
fn legacy_saves_keep_all_war_and_new_games_start_peace() {
    let s = game(&[0, 1]);
    let mut json = serde_json::to_value(&s).unwrap();
    json.as_object_mut().unwrap().remove("diplomacy");
    let legacy: GameState = serde_json::from_value(json).unwrap();
    assert!(legacy.at_war(PlayerId(0), PlayerId(1)));
    assert!(legacy.diplomacy.is_none());
    assert!(player_view(&legacy, PlayerId(0)).diplomacy.legacy);
    assert!(!s.at_war(PlayerId(0), PlayerId(1)));
    let mut fresh = DiplomacyState::new([TeamId(0), TeamId(1)].into_iter());
    fresh.meet(TeamId(0), TeamId(1)); // game() starts every pair in contact.
    assert_eq!(s.diplomacy, Some(fresh));
}

#[test]
fn eliminated_team_cannot_accept_and_a_peace_on_the_last_turn_counts() {
    let mut s = establish_war(&game(&[0, 1, 2]));
    s.player_mut(PlayerId(0)).faction = legatum_core::Faction::Celts;
    let (mut s, _) = step(&s, &[(0, vec![offer(1)])]);
    // The Celts sack P1's last city in the same resolution as its acceptance.
    let last = s.cities_of(PlayerId(1)).next().unwrap().id;
    let at = s.cities[&last].pos;
    s.cities.get_mut(&last).unwrap().hp = 1;
    s.cities.get_mut(&last).unwrap().original_capital = false;
    let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 10));
    let (after, events) = step(
        &s,
        &[
            (0, vec![Order::MoveUnit { unit: a, to: at }]),
            (1, vec![response(1, true)]),
        ],
    );
    assert!(!after.player(PlayerId(1)).alive);
    assert!(after.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::PeaceEstablished { .. }))
    );
    // Treaties move cities, so they are signed before the last turn is scored.
    s.setup.turn_limit = Some(s.turn);
    let (after, events) = step(&s, &[(1, vec![response(1, true)])]);
    assert!(after.finished);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::PeaceEstablished { .. }))
    );
}

#[test]
fn pending_team_diplomacy_never_exposes_other_teams_or_military_orders() {
    let s = game(&[0, 0, 1]);
    let mut v = player_view(&s, PlayerId(0));
    let orders = [
        (
            PlayerId(1),
            vec![war(1), Order::SkipUnit { unit: UnitId(2) }],
        ),
        (PlayerId(2), vec![war(0)]),
    ];
    diplomacy::with_pending(&mut v, orders.iter().map(|(p, os)| (*p, os.as_slice())));
    assert_eq!(v.diplomacy.queued.len(), 1);
    assert_eq!(v.diplomacy.queued[0].player, PlayerId(1));
    assert_eq!(v.diplomacy.queued[0].order, war(1));
}

#[test]
fn stale_proposal_is_invalidated_instead_of_accepted() {
    let s = establish_war(&game(&[0, 1]));
    let (mut s, _) = step(&s, &[(0, vec![offer(1)])]);
    s.diplomacy.as_mut().unwrap().relations[0].version += 1;
    let (s, events) = step(&s, &[(1, vec![response(1, true)])]);
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalInvalidated { .. }))
    );
    assert_eq!(relation(&s).state, RelationState::War);
}

fn rich(mut s: GameState) -> GameState {
    for p in &mut s.players {
        p.gold = 500;
    }
    s
}
fn leave(to: u8) -> Order {
    Order::BreakTreaty {
        with: TeamId(to),
        agreement: legatum_core::diplomacy::Agreement::Security,
    }
}
fn betray(to: u8) -> Order {
    Order::DeclareWar {
        against: TeamId(to),
        breach: true,
    }
}
fn ally_offer(to: u8) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind: TreatyKind::Alliance,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    }
}
fn alliance(s: &GameState, from: u8, to: u8) -> GameState {
    let (s, _) = step(s, &[(from, vec![ally_offer(to)])]);
    let id = s
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.from == TeamId(from) && p.to == TeamId(to))
        .unwrap()
        .id
        .0;
    step(&s, &[(to, vec![response(id, true)])]).0
}
fn alliance_relation(s: &GameState, a: u8, b: u8) -> &legatum_core::diplomacy::Relation {
    s.diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(a), TeamId(b))
        .unwrap()
}

#[test]
fn alliance_activates_with_empty_treasuries_and_no_payment() {
    let s = game(&[0, 0, 1]);
    assert!(s.players.iter().all(|p| p.gold == 0));
    assert!(validate_orders(&s, PlayerId(0), &[ally_offer(1)]).is_empty());
    let (s, _) = step(&s, &[(0, vec![ally_offer(1)])]);
    let id = s.diplomacy.as_ref().unwrap().proposals[0].id.0;
    assert!(validate_orders(&s, PlayerId(2), &[response(id, true)]).is_empty());
    let (s, events) = step(&s, &[(2, vec![response(id, true)])]);
    assert_eq!(alliance_relation(&s, 0, 1).state, RelationState::Alliance);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TreatyActivated { .. }))
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::TreatyPayment { .. }))
    );
}

#[test]
fn former_ally_stays_in_closed_land_then_can_attack_once_war_is_declared_on_it() {
    let mut s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let turn = s.turn;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(1)))
        .unwrap()
        .security
        .as_mut()
        .unwrap()
        .protected_until = turn;
    for tile in h(6, 5).within(2) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(1));
    }
    let archer = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(6, 5));
    let target = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(7, 5));
    let (s, _) = step(&s, &[(0, vec![leave(1)])]);
    assert_eq!(alliance_relation(&s, 0, 1).state, RelationState::Peace);
    assert_eq!(s.units[&archer].pos, h(6, 5));
    assert!(!s.unit_in_open_land(&s.units[&archer]));
    let shot = Order::RangedAttack {
        unit: archer,
        target: h(7, 5),
    };
    assert!(!validate_orders(&s, PlayerId(0), std::slice::from_ref(&shot)).is_empty());
    let (peace, _) = step(&s, &[]);
    assert_ne!(peace.units[&archer].pos, h(6, 5));
    // It can't start the War from in there (#4136); the other side can.
    assert!(!validate_orders(&s, PlayerId(0), &[war(1)]).is_empty());
    let (s, _) = step(&s, &[(1, vec![war(0)])]);
    assert_eq!(s.units[&archer].pos, h(6, 5));
    assert!(s.unit_in_open_land(&s.units[&archer]));
    assert!(s.units.contains_key(&target));
    assert!(validate_orders(&s, PlayerId(0), &[shot]).is_empty());
}

#[test]
fn alliance_upkeep_is_a_gold_cost_in_income_and_bankruptcy_forecasts() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let income = economy::player_income(&s, PlayerId(0));
    let upkeep = income
        .gold
        .parts
        .iter()
        .find(|(label, _)| label.starts_with("Treaty upkeep: Alliance with"))
        .unwrap();
    assert_eq!(upkeep.1, -TreatyKind::Alliance.upkeep());
    assert_eq!(economy::upkeep(&s, PlayerId(0)), 1);
    assert_eq!(economy::upkeep(&s, PlayerId(2)), 0);
    // One more city for one side changes nothing: both pay for the smaller empire. Once the
    // ally has two as well, both pay 2.
    let mut grown = s.clone();
    city(&mut grown, 0, h(4, 4));
    assert_eq!(economy::upkeep(&grown, PlayerId(0)), 1);
    city(&mut grown, 1, h(4, 8));
    for p in [0, 1] {
        assert_eq!(economy::upkeep(&grown, PlayerId(p)), 2);
        let gold = economy::player_income(&grown, PlayerId(p)).gold;
        assert!(gold.parts.iter().any(|(label, amount)| {
            label.starts_with("Treaty upkeep: Alliance with") && *amount == -2
        }));
    }
    let gold = s.player(PlayerId(0)).gold;
    let (mut s, _) = step(&s, &[]);
    assert_eq!(s.player(PlayerId(0)).gold, gold - 1 + CITY_GOLD);
    // A treasury that the upkeep would tip below zero is forecast as bankrupt, with the Alliance
    // upkeep in its breakdown. The city's 1 Gold pays the 1 Gold Alliance upkeep, so a third
    // Spearman (beyond two free) supplies the deficit.
    s.player_mut(PlayerId(0)).gold = 0;
    for r in 4..7 {
        spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(8, r));
    }
    let forecast = player_view(&s, PlayerId(0))
        .economy
        .bankruptcy
        .clone()
        .unwrap();
    assert!(
        forecast
            .gold
            .parts
            .iter()
            .any(|(label, n)| label.starts_with("Treaty upkeep") && *n == -1)
    );
}

/// Sam, 2026-12-31 (#4752): "if it's like an 8 city allying with the 4 city, they both only pay
/// four." The offer, the AI's price and the charge all give that number.
#[test]
fn both_allies_pay_for_the_cities_of_the_smaller_empire() {
    // Team 0 has two empires, team 1 and team 2 one each.
    let mut s = rich(game(&[0, 0, 1, 2]));
    let own = |s: &GameState, p| legatum_core::limited_wars::owned_cities(s, PlayerId(p)).count();
    // Each fixture empire starts with one city; the rest stand in rows of their own.
    let grow = |s: &mut GameState, p: u8, to: i32| {
        for col in 1..to {
            city(s, p, h(col * 2, i32::from(p) * 3));
        }
    };
    for (p, cities) in [(0, 8), (1, 6), (2, 4)] {
        grow(&mut s, p, cities);
        assert_eq!(own(&s, p), cities as usize);
    }
    let quote = |s: &GameState, me, to| {
        let v = player_view(s, PlayerId(me));
        let action = v.diplomacy.actions.iter().find(|a| {
            matches!(a.order, Order::ProposeTreaty { to: t, kind: TreatyKind::Alliance, .. } if t == TeamId(to))
        });
        let upkeep = action.unwrap().upkeep;
        assert_eq!(v.treaty_upkeep(TreatyKind::Alliance, TeamId(to)), upkeep);
        upkeep
    };
    assert_eq!(
        (quote(&s, 0, 1), quote(&s, 1, 1), quote(&s, 2, 0)),
        (4, 4, 4)
    );
    assert_eq!(quote(&s, 0, 2), 1, "the other neighbour has one city");
    let (offered, _) = step(&s, &[(0, vec![ally_offer(1)])]);
    let id = offered.diplomacy.as_ref().unwrap().proposals[0].id.0;
    let (mut allied, _) = step(&offered, &[(2, vec![response(id, true)])]);
    for p in 0..3 {
        assert_eq!(economy::upkeep(&allied, PlayerId(p)), 4, "empire {p}");
    }
    assert_eq!(economy::upkeep(&allied, PlayerId(3)), 0);
    // An eliminated teammate has no cities, and is not the smallest empire.
    allied.players[1].alive = false;
    allied.cities.retain(|_, c| c.owner != PlayerId(1));
    assert_eq!(economy::upkeep(&allied, PlayerId(0)), 4);
    // A city the ally only occupies is not one of its own.
    let held = allied.cities.values_mut().find(|c| c.owner == PlayerId(2));
    held.unwrap().occupied_from = Some(PlayerId(3));
    assert_eq!(economy::upkeep(&allied, PlayerId(0)), 3);
    let v = player_view(&allied, PlayerId(0));
    assert_eq!(v.treaty_upkeep(TreatyKind::Alliance, TeamId(1)), 3);
}

/// The price follows the smaller empire, so for an empire not met it would tell how many cities it has.
#[test]
fn no_alliance_price_is_quoted_for_an_empire_not_met() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, h(4, 2));
    city(&mut s, 1, h(4, 7));
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    let price = |s: &GameState| {
        let v = player_view(s, PlayerId(0));
        let offer = v
            .diplomacy
            .actions
            .iter()
            .find(|a| a.order == ally_offer(1));
        offer.map(|a| (a.upkeep, a.blocked_reason.is_some()))
    };
    assert_eq!(price(&s), Some((0, true)));
    let d = s.diplomacy.as_mut().unwrap();
    d.meet(TeamId(0), TeamId(1));
    assert_eq!(price(&s), Some((2, false)));
}

#[test]
fn alliance_upkeep_is_waived_while_at_war_with_a_team_close_to_winning() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    // Team 0 goes to War with team 2; nobody is close to winning yet, so the Alliance pays.
    let (mut s, _) = step(&s, &[(0, vec![war(2)])]);
    assert!(s.teams_at_war(TeamId(0), TeamId(2)));
    let target = scoring::team_target(&s, TeamId(2));
    assert!(target > scoring::NEAR_VICTORY_VP);
    assert!(!scoring::near_victory(&s, TeamId(2)));
    assert_eq!(economy::upkeep(&s, PlayerId(0)), 1);
    assert_eq!(diplomacy::upkeep_waived_by(&s, TeamId(0), TeamId(1)), None);
    assert!(
        player_view(&s, PlayerId(0))
            .diplomacy
            .upkeep_waivers
            .is_empty()
    );
    // Within 2 VP of its target: the Alliance pays nothing, for both allies, and the Gold
    // breakdown shows the waiver as its own line.
    s.setup.rule_experiments.vp_target = Some(scoring::NEAR_VICTORY_VP as u8);
    assert!(scoring::near_victory(&s, TeamId(2)));
    assert_eq!(
        diplomacy::upkeep_waived_by(&s, TeamId(0), TeamId(1)),
        Some(TeamId(2))
    );
    assert_eq!(economy::upkeep(&s, PlayerId(0)), 0);
    assert_eq!(economy::upkeep(&s, PlayerId(1)), 0);
    // Every price of the Alliance can say so, for both allies.
    let waivers = |p| {
        player_view(&s, PlayerId(p))
            .diplomacy
            .upkeep_waivers
            .clone()
    };
    assert!(waivers(0).contains(&(TeamId(1), Some(TeamId(2)))));
    assert!(waivers(1).contains(&(TeamId(0), Some(TeamId(2)))));
    let gold = economy::player_income(&s, PlayerId(0)).gold;
    assert!(gold.parts.iter().any(|(label, n)| *n == 1
        && label.starts_with("Treaty upkeep: Alliance with")
        && label.contains("free while at War with")));
    let before = s.player(PlayerId(0)).gold;
    let (next, _) = step(&s, &[]);
    let (control, _) = {
        let mut paying = s.clone();
        paying.setup.rule_experiments.vp_target = None;
        step(&paying, &[])
    };
    assert_eq!(
        next.player(PlayerId(0)).gold - before,
        control.player(PlayerId(0)).gold - before + 1,
        "the waived Gold stays in the treasury"
    );
    // On a victory hold counts too, whatever the VP.
    s.setup.rule_experiments.vp_target = None;
    assert!(!scoring::near_victory(&s, TeamId(2)));
    s.vp_holds.insert(TeamId(2), 1);
    assert_eq!(economy::upkeep(&s, PlayerId(0)), 0);
    // A near-winner the Alliance is not at War with waives nothing.
    s.vp_holds.clear();
    s.vp_holds.insert(TeamId(1), 1);
    assert_eq!(economy::upkeep(&s, PlayerId(0)), 1);
}

#[test]
fn leaving_inside_the_window_costs_gold_and_is_a_visible_betrayal() {
    use legatum_core::diplomacy::BETRAYAL_TURNS;
    let s = alliance(&rich(game(&[0, 1])), 0, 1);
    let breach = TreatyKind::Alliance.breach_cost();
    let view = player_view(&s, PlayerId(0));
    let action = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == leave(1))
        .unwrap();
    assert_eq!((action.cost, action.betrayal), (breach, true));
    assert_eq!(action.effective_turn, s.turn + 1);
    let gold = s.player(PlayerId(0)).gold;
    let (s, events) = step(&s, &[(0, vec![leave(1)])]);
    assert_eq!(alliance_relation(&s, 0, 1).state, RelationState::Peace);
    assert_eq!(
        s.player(PlayerId(0)).gold,
        gold - breach - 1 + CITY_GOLD,
        "breach and upkeep"
    );
    let betrayal = s.diplomacy.as_ref().unwrap().betrayals[0].clone();
    assert_eq!(
        (betrayal.by, betrayal.against, betrayal.until),
        (TeamId(0), TeamId(1), s.turn + BETRAYAL_TURNS)
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::AllianceBetrayed { .. }))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TreatyBreached { cost, .. } if *cost == breach))
    );
    // Everyone sees the record; the betrayer can't offer an Alliance until it expires.
    for p in 0..2 {
        assert_eq!(
            player_view(&s, PlayerId(p)).diplomacy.betrayals,
            vec![betrayal.clone()]
        );
    }
    let message = validate_orders(&s, PlayerId(0), &[ally_offer(1)])[0]
        .message
        .clone();
    assert!(
        message.contains(&format!("until turn {}", betrayal.until)),
        "{message}"
    );
    assert!(
        validate_orders(&s, PlayerId(1), &[ally_offer(0)]).is_empty(),
        "the betrayed side may still forgive"
    );
    let mut s = s;
    while s.turn < betrayal.until - 1 {
        s = step(&s, &[]).0;
    }
    assert!(validate_orders(&s, PlayerId(0), &[ally_offer(1)]).is_empty());
    assert!(player_view(&s, PlayerId(1)).diplomacy.betrayals.is_empty());
    let s = step(&s, &[]).0;
    assert!(s.diplomacy.as_ref().unwrap().betrayals.is_empty());
}

#[test]
fn leaving_after_the_window_is_free_takes_effect_next_turn_and_is_no_betrayal() {
    let mut s = alliance(&rich(game(&[0, 1])), 0, 1);
    let until = alliance_relation(&s, 0, 1)
        .security
        .as_ref()
        .unwrap()
        .protected_until;
    while s.turn + 1 < until {
        s = step(&s, &[]).0;
    }
    let gold = s.player(PlayerId(1)).gold;
    let (s, events) = step(&s, &[(1, vec![leave(0)])]);
    assert_eq!(alliance_relation(&s, 0, 1).state, RelationState::Peace);
    assert_eq!(
        s.player(PlayerId(1)).gold,
        gold - 1 + CITY_GOLD,
        "only this turn's upkeep"
    );
    assert!(s.diplomacy.as_ref().unwrap().betrayals.is_empty());
    assert!(events.iter().any(|e| matches!(e,
        Event::TreatyEnded { reason, .. } if reason.ends_with("left the Alliance"))));
    // At plain Peace a declaration is a surprise war again.
    let (s, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(s.teams_at_war(TeamId(0), TeamId(1)));
}

#[test]
fn war_on_an_ally_needs_an_explicit_betrayal_and_starts_next_turn() {
    let mut s = alliance(&rich(game(&[0, 1])), 0, 1);
    while alliance_relation(&s, 0, 1)
        .security
        .as_ref()
        .unwrap()
        .protected_until
        > s.turn
    {
        s = step(&s, &[]).0;
    }
    assert!(
        validate_orders(&s, PlayerId(0), &[war(1)])[0]
            .message
            .contains("leave the Alliance first")
    );
    let gold = s.player(PlayerId(0)).gold;
    let (s, events) = step(&s, &[(0, vec![betray(1)])]);
    assert!(s.teams_at_war(TeamId(0), TeamId(1)));
    assert_eq!(relation(&s).effective_turn, s.turn, "effective next turn");
    // Outside the window it costs no Gold but is still a betrayal.
    assert_eq!(s.player(PlayerId(0)).gold, gold - 1 + CITY_GOLD);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::AllianceBetrayed { .. }))
    );
}

#[test]
fn simultaneous_wars_on_allies_charge_and_record_both_betrayers() {
    let s = alliance(&rich(game(&[0, 1])), 0, 1);
    let cost = TreatyKind::Alliance.breach_cost();
    let gold = [s.player(PlayerId(0)).gold, s.player(PlayerId(1)).gold];
    assert!(validate_orders(&s, PlayerId(0), &[betray(1)]).is_empty());
    assert!(validate_orders(&s, PlayerId(1), &[betray(0)]).is_empty());
    let (next, events) = step(&s, &[(0, vec![betray(1)]), (1, vec![betray(0)])]);
    assert!(at_war(&next, 0, 1));
    for p in 0..2 {
        assert_eq!(
            next.player(PlayerId(p)).gold,
            gold[p as usize] - cost - 1 + CITY_GOLD
        );
    }
    let d = next.diplomacy.as_ref().unwrap();
    assert_eq!(d.betrayals.len(), 2);
    for (a, b) in [(TeamId(0), TeamId(1)), (TeamId(1), TeamId(0))] {
        assert!(
            d.betrayals
                .iter()
                .any(|record| record.by == a && record.against == b)
        );
    }
    assert_eq!(relation(&next).declarers, [TeamId(0), TeamId(1)]);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::TreatyBreached { .. }))
            .count(),
        2
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::AllianceBetrayed { .. }))
            .count(),
        2
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::TreatyEnded { .. }))
            .count(),
        1
    );
}

#[test]
fn allies_may_enter_each_others_territory_but_not_attack() {
    let mut s = rich(game(&[0, 1, 2]));
    for p in &mut s.players {
        p.faction = Faction::Switzerland;
    }
    city(&mut s, 1, h(8, 5));
    assert!(!s.passage_allowed(
        PlayerId(0),
        legatum_core::UnitKind::Spearman,
        Some(PlayerId(1))
    ));
    let s = alliance(&s, 0, 1);
    assert!(s.passage_allowed(
        PlayerId(0),
        legatum_core::UnitKind::Spearman,
        Some(PlayerId(1))
    ));
    assert!(s.passage_allowed(
        PlayerId(1),
        legatum_core::UnitKind::Spearman,
        Some(PlayerId(0))
    ));
    assert!(!s.passage_allowed(
        PlayerId(2),
        legatum_core::UnitKind::Spearman,
        Some(PlayerId(1))
    ));
    assert!(!s.at_war(PlayerId(0), PlayerId(1)));
    assert!(s.shares_vision(PlayerId(0), PlayerId(1)));
}

#[test]
fn newly_allied_sight_is_remembered_when_its_source_disbands_next_turn() {
    let mut s = rich(game(&[0, 1, 2]));
    let scout = spawn_unit(&mut s, PlayerId(1), UnitKind::Scout, h(12, 2));
    visibility::update_explored(&mut s);
    let native = scoring::explored_land_tiles(&s, PlayerId(0));
    assert!(
        !player_view(&s, PlayerId(0))
            .tile(h(12, 2))
            .unwrap()
            .explored
    );
    let s = alliance(&s, 0, 1);
    let borrowed: Vec<_> = player_view(&s, PlayerId(0))
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| tile.visible)
        .map(|(i, _)| i)
        .collect();
    assert!(player_view(&s, PlayerId(0)).tile(h(12, 2)).unwrap().visible);
    let s: GameState = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    let (s, _) = step(&s, &[(1, vec![Order::DisbandUnit { unit: scout }])]);
    let view = player_view(&s, PlayerId(0));
    assert!(!view.tile(h(12, 2)).unwrap().visible);
    for i in borrowed {
        assert!(
            view.tiles[i].explored,
            "forgot tile {i} shared on activation"
        );
        assert_eq!(view.tiles[i].terrain, Some(Terrain::Grassland));
    }
    assert_eq!(scoring::explored_land_tiles(&s, PlayerId(0)), native);
    assert!(
        !s.player(PlayerId(0))
            .explored
            .get(s.map.index(h(12, 2)).unwrap())
    );
}

#[test]
fn shared_sight_is_one_hop_observations_survive_exit_and_byzantium_earns_only_native_exploration() {
    let mut setup = GameSetup::all_ai(123);
    setup.width = 60;
    setup.height = 14;
    setup.players.truncate(3);
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    let mut s = blank_game(&setup, Map::new(60, 14, Terrain::Grassland));
    for i in 0..3 {
        let settler = spawn_unit(
            &mut s,
            PlayerId(i),
            UnitKind::Settler,
            h(2 + i as i32 * 20, 2),
        );
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    let mut s = rich(s);
    visibility::update_explored(&mut s);
    // Twenty hexes apart: these empires meet by fixture, not by sight.
    s.diplomacy
        .as_mut()
        .unwrap()
        .meet_all(&[TeamId(0), TeamId(1), TeamId(2)]);
    let native = scoring::explored_land_tiles(&s, PlayerId(0));
    let s = alliance(&alliance(&s, 0, 1), 1, 2);
    let a = player_view(&s, PlayerId(0));
    assert!(a.tile(h(22, 2)).unwrap().visible);
    assert!(!a.tile(h(42, 2)).unwrap().visible);
    // Every treasury is public (rules 31), allied or not.
    assert_eq!(a.players[1].gold, s.player(PlayerId(1)).gold);
    assert_eq!(scoring::explored_land_tiles(&s, PlayerId(0)), native);
    let s = step(&s, &[]).0; // Save borrowed observations without claiming native exploration.
    let s: GameState = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    let s = step(&s, &[(0, vec![leave(1)])]).0;
    let a = player_view(&s, PlayerId(0));
    assert!(!a.tile(h(22, 2)).unwrap().visible);
    assert!(a.tile(h(22, 2)).unwrap().explored);
    assert!(!a.units.iter().any(|u| u.owner == PlayerId(1)));
    assert_eq!(scoring::explored_land_tiles(&s, PlayerId(0)), native);
}

fn at_war(s: &GameState, a: u8, b: u8) -> bool {
    s.teams_at_war(TeamId(a), TeamId(b))
}
fn joined_events(events: &[Event]) -> Vec<(u8, u8, u8)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::WarJoined { relation, ally, .. } => Some((relation.a.0, relation.b.0, ally.0)),
            _ => None,
        })
        .collect()
}
fn proposal_to(s: &GameState, to: u8) -> legatum_core::diplomacy::PeaceProposal {
    s.diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.to == TeamId(to))
        .cloned()
        .expect("a proposal to that team")
}
fn blocked(s: &GameState, player: u8, order: &Order) -> Option<String> {
    player_view(s, PlayerId(player))
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == *order)
        .and_then(|a| a.blocked_reason.clone())
}

#[test]
fn an_alliance_with_an_enemy_or_an_enemys_ally_is_refused_with_a_reason() {
    // 1 is allied with 2, so 0's war on 2 is a war on 1 too: no Alliance with either.
    let s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    let s = step(&s, &[(0, vec![war(2)])]).0;
    assert!(at_war(&s, 0, 1) && at_war(&s, 0, 2));
    for to in [1, 2] {
        let reason = blocked(&s, 0, &ally_offer(to)).expect("blocked");
        assert!(reason.contains("at War"), "{reason}");
        assert!(!validate_orders(&s, PlayerId(0), &[ally_offer(to)]).is_empty());
    }
}

#[test]
fn declaring_war_on_a_team_tied_to_you_by_another_alliance_is_refused() {
    // 0 and 2 are both allied with 1: they are one side, so 0 cannot declare on 2.
    let s = alliance(&alliance(&rich(game(&[0, 1, 2])), 0, 1), 1, 2);
    let errors = validate_orders(&s, PlayerId(0), &[war(2)]);
    assert!(
        errors[0].message.contains("inside your Alliance"),
        "{errors:?}"
    );
    // A war on a direct ally whose Alliance is the only link is the betrayal, as before.
    let s = alliance(&rich(game(&[0, 1])), 0, 1);
    assert!(validate_orders(&s, PlayerId(0), &[betray(1)]).is_empty());
}

#[test]
fn surprise_war_cannot_pull_defensive_ally_in_on_last_truce_turn() {
    let mut s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    let turn = s.turn;
    let r = s
        .diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(1)))
        .unwrap();
    r.guarantee_until = turn + 1;
    // The direct declaration on 2 is a surprise war now. The 0-1 treaty protects
    // this resolution even though a declaration for the next boundary would be legal.
    let reason = blocked(&s, 0, &war(2)).expect("defensive join must be blocked");
    assert!(reason.contains("holds through turn"), "{reason}");
    let (next, events) = step(&s, &[(0, vec![war(2)])]);
    assert!(!next.at_war(PlayerId(0), PlayerId(1)));
    assert!(!next.at_war(PlayerId(0), PlayerId(2)));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::WarDeclared { .. }))
    );
}

#[test]
fn alliance_offer_cannot_join_a_war_on_the_last_truce_turn() {
    let mut s = rich(game(&[0, 1, 2]));
    s = step(&s, &[(2, vec![war(0)])]).0;
    let turn = s.turn;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(1), TeamId(2)))
        .unwrap()
        .guarantee_until = turn + 1;
    let reason = blocked(&s, 1, &ally_offer(0)).expect("the truce blocks this Alliance");
    assert!(reason.contains("holds through turn"), "{reason}");
    assert!(!validate_orders(&s, PlayerId(1), &[ally_offer(0)]).is_empty());
}

#[test]
fn alliance_acceptance_at_boundary_cannot_pull_a_truced_ally_into_war() {
    let mut s = alliance(&rich(game(&[0, 1, 2])), 0, 2);
    let turn = s.turn;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(1), TeamId(2)))
        .unwrap()
        .guarantee_until = turn + 10;
    let (s, _) = step(&s, &[(0, vec![ally_offer(1)])]);
    let offer = proposal_to(&s, 1);
    let (next, events) = step(
        &s,
        &[(1, vec![response(offer.id.0, true)]), (2, vec![betray(0)])],
    );
    assert!(!next.allied(PlayerId(0), PlayerId(1)));
    assert!(at_war(&next, 0, 2));
    assert!(!at_war(&next, 1, 2));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalInvalidated { reason, .. }
        if reason.contains("holds through turn")))
    );
}

#[test]
fn signing_and_leaving_an_alliance_cannot_erase_a_peace_truce() {
    let s = establish_war(&rich(game(&[0, 1])));
    let s = step(&s, &[(0, vec![offer(1)])]).0;
    let peace = step(&s, &[(1, vec![response(1, true)])]).0;
    let until = relation(&peace).guarantee_until;
    let allied = alliance(&peace, 0, 1);
    assert_eq!(relation(&allied).guarantee_until, until);
    assert!(!validate_orders(&allied, PlayerId(0), &[betray(1)]).is_empty());
    let left = step(&allied, &[(0, vec![leave(1)])]).0;
    assert_eq!(relation(&left).guarantee_until, until);
    assert!(!validate_orders(&left, PlayerId(0), &[war(1)]).is_empty());
}

#[test]
fn alliances_need_first_contact_and_sight_records_it_for_both_sides() {
    let mut s = game(&[0, 1]);
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    let mut s = rich(s);
    let alliance = ally_offer(1);
    let errors = validate_orders(&s, PlayerId(0), std::slice::from_ref(&alliance));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, diplomacy::NOT_MET);
    // Peace and War don't need contact.
    assert!(validate_orders(&s, PlayerId(0), &[war(1)]).is_empty());
    let view = player_view(&s, PlayerId(0));
    assert!(view.diplomacy.met.is_empty());
    assert!(
        view.diplomacy
            .actions
            .iter()
            .any(|a| a.order == alliance && a.blocked_reason.as_deref() == Some(diplomacy::NOT_MET))
    );
    // An offer made before contact can't be accepted either (e.g. one created by a fixture).
    let mut offered = s.clone();
    offered
        .diplomacy
        .as_mut()
        .unwrap()
        .meet(TeamId(0), TeamId(1));
    let (mut offered, _) = step(&offered, &[(0, vec![alliance.clone()])]);
    offered.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    let errors = validate_orders(&offered, PlayerId(1), &[response(1, true)]);
    assert_eq!(errors[0].message, diplomacy::NOT_MET);
    assert!(validate_orders(&offered, PlayerId(1), &[response(1, false)]).is_empty());
    // A unit of team 1 coming into team 0's sight is contact for both, and it is permanent.
    let scout = spawn_unit(&mut s, PlayerId(1), UnitKind::Scout, h(1, 10));
    visibility::update_explored(&mut s);
    assert!(s.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)));
    assert_eq!(player_view(&s, PlayerId(1)).diplomacy.met, vec![TeamId(0)]);
    assert!(validate_orders(&s, PlayerId(0), std::slice::from_ref(&alliance)).is_empty());
    assert!(validate_orders(&s, PlayerId(1), &[ally_offer(0)]).is_empty());
    s.units.remove(&scout);
    visibility::update_explored(&mut s);
    assert!(validate_orders(&s, PlayerId(0), &[alliance]).is_empty());
    // Saves from before the rule have no contact record: every pair counts as met.
    let mut legacy = serde_json::to_value(game(&[0, 1])).unwrap();
    legacy["diplomacy"]
        .as_object_mut()
        .unwrap()
        .remove("contacts");
    let legacy: GameState = serde_json::from_value(legacy).unwrap();
    assert!(legacy.diplomacy.as_ref().unwrap().contacts.is_none());
    assert!(legacy.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)));
}

// ---- Calls to arms: defenders join at once, an ally's own war is a call it may decline ----

fn calls_for(s: &GameState, p: u8) -> Vec<legatum_core::diplomacy::WarCall> {
    player_view(s, PlayerId(p)).diplomacy.calls.clone()
}
fn join(call: &legatum_core::diplomacy::WarCall) -> Order {
    response(call.id.0, true)
}
fn decline(call: &legatum_core::diplomacy::WarCall) -> Order {
    response(call.id.0, false)
}
fn rel(s: &GameState, a: u8, b: u8) -> &legatum_core::diplomacy::Relation {
    s.diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(a), TeamId(b))
        .unwrap()
}

#[test]
fn a_team_attacked_in_a_war_is_defended_by_its_allies_in_the_same_turn() {
    // 1 is 2's ally; 0 declares on 2 (a surprise war that starts this turn).
    let s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    let (s, events) = step(&s, &[(0, vec![war(2)])]);
    assert!(at_war(&s, 0, 2) && at_war(&s, 1, 0), "the defender joins");
    assert!(!at_war(&s, 1, 2), "allies fight on the same side");
    assert_eq!(joined_events(&events), [(0, 1, 2)]);
    let joined = rel(&s, 0, 1);
    assert_eq!(joined.declarers, [TeamId(0)], "the declarer started both");
    assert_eq!(joined.war_id, rel(&s, 0, 2).war_id);
    assert_eq!(joined.effective_turn, s.turn - 1, "effective the same turn");
    assert!(calls_for(&s, 1).is_empty() && calls_for(&s, 2).is_empty());
}

#[test]
fn an_allys_war_is_a_call_to_arms_and_joining_is_an_order() {
    use legatum_core::diplomacy::CALL_WINDOW_TURNS;
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (s, events) = step(&s, &[(0, vec![war(2)])]);
    assert!(at_war(&s, 0, 2));
    assert!(!at_war(&s, 1, 2), "the ally is asked, not dragged in");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CallToArms { call } if call.team == TeamId(1)))
    );
    let calls = calls_for(&s, 1);
    assert_eq!(calls.len(), 1);
    let call = &calls[0];
    assert_eq!((call.ally, call.target), (TeamId(0), TeamId(2)));
    assert_eq!(call.created_turn, s.turn);
    assert_eq!(call.respond_by, s.turn + CALL_WINDOW_TURNS - 1);
    assert!(calls_for(&s, 0).is_empty() && calls_for(&s, 2).is_empty());
    // The inbox offers Join and Decline, both open, free and no betrayal.
    let view = player_view(&s, PlayerId(1));
    for accept in [true, false] {
        let a = view
            .diplomacy
            .actions
            .iter()
            .find(|a| a.order == response(call.id.0, accept))
            .expect("an action for the call");
        assert_eq!(
            (a.blocked_reason.clone(), a.cost, a.betrayal),
            (None, 0, false)
        );
        assert_eq!(a.effective_turn, s.turn + 1);
    }
    let (s, events) = step(&s, &[(1, vec![join(call)])]);
    assert!(at_war(&s, 1, 2), "joining puts it at War with the target");
    assert!(!at_war(&s, 0, 1));
    assert!(calls_for(&s, 1).is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CallAnswered { joined: true, .. }))
    );
    assert_eq!(joined_events(&events), [(1, 2, 0)]);
    let r = rel(&s, 1, 2);
    assert_eq!(r.declarers, [TeamId(1)], "the joiner chose this war");
    assert_eq!(r.war_id, rel(&s, 0, 2).war_id);
}

fn call_answers(events: &[Event]) -> Vec<(ProposalId, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::CallAnswered { call, joined, .. } => Some((call.id, *joined)),
            _ => None,
        })
        .collect()
}

#[test]
fn one_allys_two_calls_can_be_answered_independently_in_either_order() {
    let s = rich(game(&[0, 1, 2, 3]));
    let s = step(&s, &[(0, vec![war(2), war(3)])]).0;
    let s = alliance(&s, 0, 1);
    let mut calls = calls_for(&s, 1);
    calls.sort_by_key(|c| c.target);
    let [a, b] = calls.as_slice() else {
        panic!("expected two calls")
    };
    assert_eq!((a.target, b.target), (TeamId(2), TeamId(3)));
    let errors = validate_orders(&s, PlayerId(1), &[join(a), decline(b), decline(a)]);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].index, 2);

    for orders in [vec![join(a), decline(b)], vec![decline(b), join(a)]] {
        assert!(validate_orders(&s, PlayerId(1), &orders).is_empty());
        let (next, events) = step(&s, &[(1, orders)]);
        assert!(calls_for(&next, 1).is_empty());
        assert!(at_war(&next, 1, 2) && !at_war(&next, 1, 3));
        assert_eq!(joined_events(&events), [(1, 2, 0)]);
        assert_eq!(call_answers(&events), [(b.id, false), (a.id, true)]);
    }
    let (next, events) = step(&s, &[(1, vec![join(a), join(b)])]);
    assert!(at_war(&next, 1, 2) && at_war(&next, 1, 3));
    assert_eq!(joined_events(&events).len(), 2);
    assert_eq!(call_answers(&events).len(), 2);
}

#[test]
fn teammates_compete_only_for_the_same_call_and_can_trade_with_the_caller() {
    let mut s = rich(game(&[0, 1, 2, 1]));
    s.setup.deals = true;
    connect_first_two(&mut s);
    let s = alliance(&s, 0, 1);
    let s = step(&s, &[(0, vec![war(2)])]).0;
    let call = calls_for(&s, 1).remove(0);
    let orders = vec![
        Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Trade,
            gold: 5,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        },
        decline(&call),
    ];
    let errors = validate_orders(&s, PlayerId(1), &orders);
    assert!(errors.is_empty(), "{errors:?}");
    let (next, events) = step(&s, &[(3, vec![join(&call)]), (1, orders)]);
    assert_eq!(call_answers(&events), [(call.id, false)]);
    assert!(!at_war(&next, 1, 2));
    assert!(
        next.diplomacy
            .as_ref()
            .unwrap()
            .proposals
            .iter()
            .any(|p| p.kind == TreatyKind::Trade && p.from == TeamId(1))
    );
    assert!(events.iter().any(|e| matches!(e, Event::OrderSuperseded { decision } if decision.player == PlayerId(3) && decision.winner == PlayerId(1))));
}

#[test]
fn two_allies_can_be_declined_separately_but_only_one_join_starts_the_war() {
    let s = alliance(&rich(game(&[0, 1, 2, 3])), 0, 1);
    let s = alliance(&s, 2, 1);
    let s = step(&s, &[(0, vec![war(3)]), (2, vec![war(3)])]).0;
    let calls = calls_for(&s, 1);
    let [a, b] = calls.as_slice() else {
        panic!("expected two calls")
    };
    assert_ne!(a.ally, b.ally);
    assert_eq!((a.target, b.target), (TeamId(3), TeamId(3)));
    let declines = vec![decline(a), decline(b)];
    assert!(validate_orders(&s, PlayerId(1), &declines).is_empty());
    let (next, events) = step(&s, &[(1, declines)]);
    assert!(!at_war(&next, 1, 3));
    assert!(calls_for(&next, 1).is_empty());
    let answered = call_answers(&events);
    assert_eq!(answered.len(), 2);
    assert!(answered.contains(&(a.id, false)) && answered.contains(&(b.id, false)));

    let joins = vec![join(a), join(b)];
    assert!(validate_orders(&s, PlayerId(1), &joins).is_empty());
    let (next, events) = step(&s, &[(1, joins)]);
    assert!(at_war(&next, 1, 3));
    assert!(calls_for(&next, 1).is_empty());
    assert_eq!(joined_events(&events).len(), 1);
    let answered = call_answers(&events);
    assert_eq!(answered.len(), 1);
    let other = if answered[0].0 == a.id { b } else { a };
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CallLapsed { call, .. } if call.id == other.id))
    );
}

#[test]
fn answering_a_call_does_not_delay_a_direct_declaration() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let s = step(&s, &[(0, vec![war(2)])]).0;
    let call = calls_for(&s, 1).remove(0);
    for orders in [vec![join(&call), war(2)], vec![war(2), join(&call)]] {
        assert!(validate_orders(&s, PlayerId(1), &orders).is_empty());
        let (next, events) = step(&s, &[(1, orders)]);
        assert!(at_war(&next, 1, 2));
        assert_eq!(rel(&next, 1, 2).effective_turn, s.turn);
        assert!(joined_events(&events).is_empty());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CallLapsed { call: c, reason, .. }
                    if c.id == call.id && reason.starts_with("Already at War with ")))
        );
    }
}

#[test]
fn a_call_whose_war_is_over_says_whose_war_ended() {
    let mut s = rich(game(&[0, 1, 2]));
    s.players[0].faction = Faction::Mongols;
    s.players[2].faction = Faction::Celts;
    let s = alliance(&s, 0, 1);
    let mut s = step(&s, &[(0, vec![war(2)])]).0;
    let call = calls_for(&s, 1).remove(0);
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(2)))
        .unwrap()
        .state = RelationState::Peace;
    let errors = validate_orders(&s, PlayerId(1), &[join(&call)]);
    assert_eq!(errors[0].message, "Mongols' War on Celts ended");
}

#[test]
fn declining_a_call_keeps_the_alliance_and_the_peace_with_no_penalty() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (s, _) = step(&s, &[(0, vec![war(2)])]);
    let call = calls_for(&s, 1).remove(0);
    let gold = s.player(PlayerId(1)).gold;
    let (s, events) = step(&s, &[(1, vec![decline(&call)])]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CallAnswered { joined: false, .. }))
    );
    assert_eq!(alliance_relation(&s, 0, 1).state, RelationState::Alliance);
    assert!(!at_war(&s, 1, 2));
    assert!(s.diplomacy.as_ref().unwrap().betrayals.is_empty());
    assert!(calls_for(&s, 1).is_empty());
    assert_eq!(
        s.player(PlayerId(1)).gold,
        gold - 1 + CITY_GOLD,
        "only the upkeep"
    );
    // The ally can still call: nothing remembers the refusal, and 2 is not at war with 1.
    assert!(
        validate_orders(&s, PlayerId(1), &[war(2)]).is_empty(),
        "1 may still choose its own war later"
    );
}

#[test]
fn an_unanswered_call_lapses_and_the_peace_stands() {
    use legatum_core::diplomacy::CALL_WINDOW_TURNS;
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (mut s, _) = step(&s, &[(0, vec![war(2)])]);
    assert_eq!(calls_for(&s, 1).len(), 1);
    let mut lapsed = false;
    for _ in 0..CALL_WINDOW_TURNS {
        let (next, events) = step(&s, &[]);
        lapsed |= events.iter().any(|e| matches!(e, Event::CallLapsed { .. }));
        s = next;
    }
    assert!(lapsed && calls_for(&s, 1).is_empty());
    assert!(!at_war(&s, 1, 2));
    assert_eq!(alliance_relation(&s, 0, 1).state, RelationState::Alliance);
}

#[test]
fn a_call_ends_when_the_war_does_or_the_alliance_does() {
    let s = alliance(&rich(game(&[0, 1, 2, 3])), 0, 1);
    let (s, _) = step(&s, &[(0, vec![war(2)])]);
    let call = calls_for(&s, 1).remove(0);
    // The war ends in Peace: the call is void.
    let (s2, _) = step(&s, &[(2, vec![offer(0)])]);
    let p = proposal_to(&s2, 0);
    let (s2, _) = step(&s2, &[(0, vec![response(p.id.0, true)])]);
    assert!(!at_war(&s2, 0, 2));
    assert!(calls_for(&s2, 1).is_empty());
    assert!(validate_orders(&s2, PlayerId(1), &[join(&call)]).len() == 1);
    // The ally leaves the Alliance: the call is void too.
    let (s3, events) = step(&s, &[(1, vec![leave(0)])]);
    assert!(calls_for(&s3, 1).is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CallLapsed { reason, .. } if reason.contains("Alliance")))
    );
}

#[test]
fn a_call_to_arms_names_the_ally_the_target_and_that_declining_changes_nothing_in_the_offer() {
    let s = alliance(&rich(game(&[0, 1, 2, 3])), 0, 1);
    let view = player_view(&s, PlayerId(0));
    let action = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == war(2))
        .unwrap();
    use legatum_core::diplomacy::NewWar;
    let new = |team, enemy| NewWar {
        team: TeamId(team),
        enemy: TeamId(enemy),
    };
    assert!(action.new_wars.is_empty(), "nobody defends 2");
    assert_eq!(action.calls, [new(1, 2)], "the ally would be asked");
    // With an ally of the target, the defender is a certain war.
    let s = alliance(&s, 2, 3);
    let view = player_view(&s, PlayerId(0));
    let action = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == war(2))
        .unwrap();
    assert_eq!(action.new_wars, [new(3, 0)], "2's ally fights us");
    assert_eq!(action.calls, [new(1, 2)]);
    let (s, _) = step(&s, &[(0, vec![war(2)])]);
    assert!(at_war(&s, 0, 2) && at_war(&s, 3, 0));
    assert!(!at_war(&s, 1, 2) && !at_war(&s, 1, 3), "1 is only asked");
    // 1 joins: 2's ally 3 now defends against 1 too, at once.
    let call = calls_for(&s, 1).remove(0);
    let (s, _) = step(&s, &[(1, vec![join(&call)])]);
    assert!(at_war(&s, 1, 2) && at_war(&s, 1, 3));
    assert!(calls_for(&s, 1).is_empty());
}

#[test]
fn signing_an_alliance_during_a_war_joins_defended_wars_and_calls_for_declared_ones() {
    use legatum_core::diplomacy::NewWar;
    let new = |team, enemy| NewWar {
        team: TeamId(team),
        enemy: TeamId(enemy),
    };
    // 0 declared on 2 (an aggressor); 3 declared on 1 (1 is the defender).
    let s = rich(game(&[0, 1, 2, 3]));
    let s = step(&s, &[(0, vec![war(2)])]).0;
    let s = step(&s, &[(3, vec![war(1)])]).0;
    let quote = player_view(&s, PlayerId(0))
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == ally_offer(1))
        .cloned()
        .unwrap();
    assert_eq!(quote.blocked_reason, None);
    assert_eq!(quote.new_wars, [new(0, 3)], "0 joins the war 1 defends");
    assert_eq!(quote.calls, [new(1, 2)], "1 is asked to join 0's war");
    let s = alliance(&s, 0, 1);
    assert!(at_war(&s, 0, 3), "the defended war is joined at once");
    assert!(!at_war(&s, 1, 2), "the declared war is a call");
    let calls = calls_for(&s, 1);
    assert_eq!(calls.len(), 1);
    assert_eq!((calls[0].ally, calls[0].target), (TeamId(0), TeamId(2)));
    assert!(calls_for(&s, 0).is_empty(), "1 declared nothing");
}

#[test]
fn a_peace_does_not_need_the_ally_that_declined() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let s = step(&s, &[(0, vec![war(2)])]).0;
    let call = calls_for(&s, 1).remove(0);
    let s = step(&s, &[(1, vec![decline(&call)])]).0;
    let (s, _) = step(&s, &[(2, vec![offer(0)])]);
    let p = proposal_to(&s, 0);
    assert_eq!(
        player_view(&s, PlayerId(0)).diplomacy.proposals[0].needs,
        [TeamId(0)]
    );
    assert_eq!(
        player_view(&s, PlayerId(0)).diplomacy.proposals[0].required_teams,
        [TeamId(0), TeamId(2)]
    );
    assert!(player_view(&s, PlayerId(1)).diplomacy.proposals.is_empty());
    let (s, _) = step(&s, &[(0, vec![response(p.id.0, true)])]);
    assert!(!at_war(&s, 0, 2));
}

#[test]
fn separate_peace_preserves_the_alliance_and_its_allys_war() {
    let s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    let (s, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(at_war(&s, 0, 1) && at_war(&s, 0, 2));
    let before_ally = player_view(&s, PlayerId(2));
    let (s, created) = step(&s, &[(1, vec![offer(0)])]);
    let p = proposal_to(&s, 0);
    let parties = [TeamId(0), TeamId(1)];
    assert!(created.iter().any(|event| matches!(event,
        Event::ProposalCreated { proposal } if proposal.required_teams.as_slice() == parties)));
    assert!(
        event_visibility::visible_events(&created, &before_ally, &player_view(&s, PlayerId(2)))
            .iter()
            .all(|event| !matches!(
                event,
                event_visibility::VisibleEvent::Complete(Event::ProposalCreated { .. })
            ))
    );
    assert_eq!(
        player_view(&s, PlayerId(0)).diplomacy.proposals[0].required_teams,
        parties
    );
    assert!(player_view(&s, PlayerId(2)).diplomacy.proposals.is_empty());
    let (s, accepted) = step(&s, &[(0, vec![response(p.id.0, true)])]);
    assert!(
        accepted.iter().any(|event| matches!(event,
        Event::ProposalAccepted { proposal, .. } if proposal.required_teams.as_slice() == parties))
    );
    assert!(!at_war(&s, 0, 1) && at_war(&s, 0, 2));
    assert_eq!(alliance_relation(&s, 1, 2).state, RelationState::Alliance);
    assert_eq!(rel(&s, 0, 1).guarantee_until, s.turn + 10);
    assert_eq!(rel(&s, 0, 2).guarantee_until, 0);
}

#[test]
fn a_new_call_after_separate_peace_cannot_break_that_pairs_truce() {
    let s = rich(game(&[0, 1, 2]));
    let s = step(&s, &[(0, vec![war(1)]), (2, vec![war(0)])]).0;
    assert!(at_war(&s, 0, 1) && at_war(&s, 0, 2));
    let s = step(&s, &[(1, vec![offer(0)])]).0;
    let p = proposal_to(&s, 0);
    let s = step(&s, &[(0, vec![response(p.id.0, true)])]).0;
    assert!(!at_war(&s, 0, 1) && at_war(&s, 0, 2));
    let s = alliance(&s, 1, 2);
    assert_eq!(alliance_relation(&s, 1, 2).state, RelationState::Alliance);
    let call = calls_for(&s, 1).remove(0);
    assert_eq!(call.target, TeamId(0));
    assert!(
        blocked(&s, 1, &join(&call))
            .unwrap()
            .contains("holds through turn")
    );
    assert_eq!(blocked(&s, 1, &decline(&call)), None);
    assert!(at_war(&s, 0, 2));
}

#[test]
fn a_team_with_two_permanent_teammates_makes_one_pairwise_peace() {
    let s = rich(game(&[0, 0, 1, 2]));
    let s = step(&s, &[(0, vec![war(1)]), (3, vec![war(0)])]).0;
    assert!(at_war(&s, 0, 1) && at_war(&s, 0, 2));
    let s = step(&s, &[(2, vec![offer(0)])]).0;
    let p = proposal_to(&s, 0);
    assert_eq!(
        player_view(&s, PlayerId(1)).diplomacy.proposals[0].required_teams,
        [TeamId(0), TeamId(1)]
    );
    let s = step(&s, &[(1, vec![response(p.id.0, true)])]).0;
    assert!(!at_war(&s, 0, 1) && at_war(&s, 0, 2));
    assert!(!s.at_war(PlayerId(0), PlayerId(2)) && !s.at_war(PlayerId(1), PlayerId(2)));
}

#[test]
fn a_guaranteed_peace_blocks_the_defender_who_would_have_to_break_it() {
    // 1 defends 2; 1 and 0 hold a guaranteed Peace, so 0 cannot declare on 2 yet.
    let mut s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    let turn = s.turn;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(1)))
        .unwrap()
        .guarantee_until = turn + 5;
    let errors = validate_orders(&s, PlayerId(0), &[war(2)]);
    assert!(
        errors[0].message.contains("holds through turn"),
        "{errors:?}"
    );
}

#[test]
fn a_call_to_join_is_blocked_by_a_guaranteed_peace_with_the_target() {
    let mut s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (next, _) = step(&s, &[(0, vec![war(2)])]);
    s = next;
    let call = calls_for(&s, 1).remove(0);
    let turn = s.turn;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(1), TeamId(2)))
        .unwrap()
        .guarantee_until = turn + 1;
    let reason = blocked(&s, 1, &join(&call)).expect("join is blocked");
    assert!(reason.contains("holds through turn"), "{reason}");
    assert_eq!(blocked(&s, 1, &decline(&call)), None, "declining is open");
}

#[test]
fn a_call_to_join_cannot_break_peace_with_the_targets_defender() {
    // 0-1 and 2-3 are allied. Joining 0's war on 2 would make 3 defend against 1.
    let mut s = alliance(&alliance(&rich(game(&[0, 1, 2, 3])), 0, 1), 2, 3);
    let (next, _) = step(&s, &[(0, vec![war(2)])]);
    s = next;
    let call = calls_for(&s, 1).remove(0);
    let until = s.turn + 5;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(1), TeamId(3)))
        .unwrap()
        .guarantee_until = until;
    let reason = blocked(&s, 1, &join(&call)).expect("the defender's truce blocks joining");
    assert!(
        reason.contains("would join this War, but their Peace with"),
        "{reason}"
    );
    assert!(
        reason.contains(&format!("through turn {}", until - 1)),
        "{reason}"
    );
    assert_eq!(blocked(&s, 1, &decline(&call)), None);
    let (next, events) = step(&s, &[(1, vec![join(&call)])]);
    assert!(!at_war(&next, 1, 2) && !at_war(&next, 1, 3));
    assert_eq!(rel(&next, 1, 3).guarantee_until, until);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { reason: failed, .. } if failed == &reason))
    );
}

#[test]
fn a_chain_of_alliances_defends_and_calls_only_direct_allies() {
    // 0-1-2 are chained; 3 declares on 0: only 1 (0's direct ally) defends.
    let s = alliance(&alliance(&rich(game(&[0, 1, 2, 3])), 0, 1), 1, 2);
    let (s, _) = step(&s, &[(3, vec![war(0)])]);
    assert!(at_war(&s, 3, 0) && at_war(&s, 3, 1));
    assert!(!at_war(&s, 3, 2), "2 is only the ally of an ally");
}

#[test]
fn a_heal_order_is_refused_in_closed_foreign_land_where_nothing_heals() {
    let mut s = game(&[0, 1, 2]);
    s.player_mut(PlayerId(0)).faction = Faction::Switzerland;
    s.player_mut(PlayerId(1)).faction = Faction::Switzerland;
    let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(6, 5));
    for tile in h(6, 5).within(2) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(1));
    }
    s.units.get_mut(&a).unwrap().hp = 60;
    let errs = legatum_core::validate_orders(
        &s,
        PlayerId(0),
        &[Order::SleepUnit {
            unit: a,
            until_healed: true,
        }],
    );
    assert_eq!(errs.len(), 1);
    assert!(
        errs[0].message.contains("closed foreign"),
        "{}",
        errs[0].message
    );
}

#[test]
fn peace_prevents_an_earlier_alliance_offer_from_restarting_the_war_on_acceptance() {
    // 0 attacks both neighbours. 2 offers 1 an Alliance before 1 offers 0 paid Peace.
    let mut s = rich(game(&[0, 1, 2]));
    s.setup.deals = true;
    connect_first_two(&mut s);
    s.player_mut(PlayerId(1)).faction = Faction::Switzerland;
    s.player_mut(PlayerId(1)).gold = 1000;
    let (s, _) = step(&s, &[(0, vec![war(1), war(2)])]);
    let (s, _) = step(&s, &[(2, vec![ally_offer(1)])]);
    let peace = Order::ProposeTreaty {
        to: TeamId(0),
        kind: TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 5,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    let (s, _) = step(&s, &[(1, vec![peace])]);
    let alliance = proposal_to(&s, 1).id;
    let peace = proposal_to(&s, 0).id;
    let (s, events) = step(
        &s,
        &[
            (0, vec![response(peace.0, true)]),
            (1, vec![response(alliance.0, true)]),
        ],
    );

    assert_eq!(rel(&s, 0, 1).state, RelationState::Peace);
    assert_eq!(rel(&s, 0, 1).guarantee_until, s.turn + 10);
    assert_eq!(rel(&s, 1, 2).state, RelationState::Peace);
    assert!(at_war(&s, 0, 2));
    let d = s.diplomacy.as_ref().unwrap();
    assert!(d.proposals.is_empty());
    assert_eq!(d.gpt_deals.len(), 1);
    let deal = &d.gpt_deals[0];
    assert_eq!(
        (deal.from, deal.to, deal.gold_per_turn),
        (PlayerId(1), PlayerId(0), 5)
    );
    assert!(events.iter().any(|e| matches!(e,
        Event::PeaceEstablished { relation } if relation == rel(&s, 0, 1)
    )));
    assert!(events.iter().any(|e| matches!(e,
        Event::ProposalInvalidated { proposal, reason, .. }
        if proposal.id == alliance && reason.contains("holds through turn")
    )));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::WarJoined { .. } | Event::TreatyActivated { .. }))
    );
}

#[test]
fn a_second_alliance_cannot_extend_a_defensive_join_through_a_fresh_truce() {
    // 2 joins 1 against 0. That makes 2's pending Alliance with 3 incompatible with 3's Peace.
    let s = rich(game(&[0, 1, 2, 3]));
    let (s, _) = step(&s, &[(0, vec![war(1), war(3)])]);
    let (s, _) = step(
        &s,
        &[
            (1, vec![ally_offer(2)]),
            (2, vec![ally_offer(3)]),
            (3, vec![offer(0)]),
        ],
    );
    let accept = |to| (to, vec![response(proposal_to(&s, to).id.0, true)]);
    let (s, _) = step(&s, &[accept(0), accept(2), accept(3)]);
    assert!(at_war(&s, 0, 2));
    assert_eq!(rel(&s, 0, 3).state, RelationState::Peace);
    assert_eq!(rel(&s, 0, 3).guarantee_until, s.turn + 10);
    assert_eq!(rel(&s, 2, 3).state, RelationState::Peace);
}

#[test]
fn an_alliance_offer_made_impossible_by_a_same_turn_peace_is_withdrawn() {
    // 2 attacked 0, and 1 fights 2 too. On one turn 1 accepts 2's Peace and offers 0 an
    // Alliance; allies defend each other at once, so that Alliance would drag 1 back into war on
    // 2 through a guaranteed Peace. The offer is withdrawn instead of waiting in 0's inbox.
    let s = rich(game(&[0, 1, 2]));
    let (s, _) = step(&s, &[(2, vec![war(0)]), (1, vec![war(2)])]);
    let (s, _) = step(&s, &[(2, vec![offer(1)])]);
    let peace = s
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.from == TeamId(2) && p.to == TeamId(1))
        .unwrap()
        .id
        .0;
    assert!(
        validate_orders(&s, PlayerId(1), &[response(peace, true), ally_offer(0)]).is_empty(),
        "each order is legal on its own"
    );
    let (s, events) = step(&s, &[(1, vec![response(peace, true), ally_offer(0)])]);
    let d = s.diplomacy.as_ref().unwrap();
    assert_eq!(
        d.relation(TeamId(1), TeamId(2)).unwrap().state,
        RelationState::Peace
    );
    assert!(d.proposals.is_empty(), "{:?}", d.proposals);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ProposalInvalidated { reason, .. } if reason.contains("holds through turn")
    )));
}

#[test]
fn entering_war_and_signing_peace_with_unmet_empire_records_contact() {
    // 0 and 1 are allied; 0 has NOT met 2. When 2 declares war on 1, 0 joins defensively and
    // records contact with 2 so signing Peace later never leaves them unmet.
    let mut s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    {
        let d = s.diplomacy.as_mut().unwrap();
        let mut contacts = std::collections::BTreeSet::new();
        contacts.insert(legatum_core::diplomacy::pair(TeamId(0), TeamId(1)));
        contacts.insert(legatum_core::diplomacy::pair(TeamId(1), TeamId(2)));
        d.contacts = Some(contacts);
        assert!(!d.met(TeamId(0), TeamId(2)));
    }
    let (s, _) = step(&s, &[(2, vec![war(1)])]);
    assert!(at_war(&s, 0, 2));
    assert!(
        s.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(2)),
        "defensive war-join must record contact between belligerents"
    );

    // Even if a pre-existing save is already at War without contact recorded, signing Peace
    // records contact so the Peace screen and subsequent diplomacy treat them as met.
    let mut s = s;
    {
        let d = s.diplomacy.as_mut().unwrap();
        d.contacts = Some(std::collections::BTreeSet::new());
        assert!(!d.met(TeamId(0), TeamId(2)));
    }
    let (s, _) = step(&s, &[(2, vec![offer(0)])]);
    let p = proposal_to(&s, 0);
    let (s, _) = step(&s, &[(0, vec![response(p.id.0, true)])]);
    assert!(!at_war(&s, 0, 2));
    assert!(
        s.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(2)),
        "signing Peace must record contact between former belligerents"
    );
    assert!(
        player_view(&s, PlayerId(0))
            .diplomacy
            .met
            .contains(&TeamId(2)),
        "PlayerView.diplomacy.met must include the Peace partner"
    );
}

#[test]
fn peace_offer_cooldown_is_ten_turns_while_other_treaties_stay_five_turns() {
    use legatum_core::diplomacy::{DEAL_OFFER_COOLDOWN_TURNS, PEACE_OFFER_COOLDOWN_TURNS};

    // Peace offer declined: 10-turn cooldown.
    let s = establish_war(&game(&[0, 1]));
    let (s, _) = step(&s, &[(0, vec![offer(1)])]);
    let p = proposal_to(&s, 1);
    let (s, _) = step(&s, &[(1, vec![response(p.id.0, false)])]);
    let declined_turn = s.turn;
    let cd = s
        .diplomacy
        .as_ref()
        .unwrap()
        .peace_cooldowns
        .iter()
        .find(|c| c.from == TeamId(0) && c.to == TeamId(1) && c.kind == TreatyKind::Peace)
        .expect("declined Peace offer must record a cooldown");
    assert_eq!(cd.retry_turn, declined_turn + PEACE_OFFER_COOLDOWN_TURNS);
    assert_eq!(PEACE_OFFER_COOLDOWN_TURNS, 10);

    // Retained in state and PlayerView through turn declined_turn + 9; pruned on declined_turn + 10.
    let mut s = s;
    for _ in 0..(PEACE_OFFER_COOLDOWN_TURNS - 1) {
        assert!(
            player_view(&s, PlayerId(0))
                .diplomacy
                .peace_cooldowns
                .iter()
                .any(|c| c.from == TeamId(0)
                    && c.to == TeamId(1)
                    && c.kind == TreatyKind::Peace
                    && c.retry_turn == declined_turn + PEACE_OFFER_COOLDOWN_TURNS),
            "Peace cooldown must remain active on turn {} before retry_turn {}",
            s.turn,
            declined_turn + PEACE_OFFER_COOLDOWN_TURNS
        );
        s = step(&s, &[]).0;
    }
    assert!(
        player_view(&s, PlayerId(0))
            .diplomacy
            .peace_cooldowns
            .iter()
            .any(|c| c.kind == TreatyKind::Peace),
        "Peace cooldown must still be active on turn {}",
        s.turn
    );
    s = step(&s, &[]).0;
    assert_eq!(s.turn, declined_turn + PEACE_OFFER_COOLDOWN_TURNS);
    assert!(
        s.diplomacy
            .as_ref()
            .unwrap()
            .peace_cooldowns
            .iter()
            .all(|c| c.kind != TreatyKind::Peace),
        "Peace cooldown must clear on turn {}",
        s.turn
    );

    // Open Borders and Alliance offers declined: 5-turn cooldown.
    for kind in [TreatyKind::OpenBorders, TreatyKind::Alliance] {
        let mut base = rich(game(&[0, 1]));
        base.setup.deals = true;
        let order = Order::ProposeTreaty {
            to: TeamId(1),
            kind,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let (s, _) = step(&base, &[(0, vec![order])]);
        let p = proposal_to(&s, 1);
        let (mut s, _) = step(&s, &[(1, vec![response(p.id.0, false)])]);
        let declined = s.turn;
        let cd = s
            .diplomacy
            .as_ref()
            .unwrap()
            .peace_cooldowns
            .iter()
            .find(|c| c.from == TeamId(0) && c.to == TeamId(1) && c.kind == kind)
            .expect("declined treaty offer must record a cooldown");
        assert_eq!(cd.retry_turn, declined + DEAL_OFFER_COOLDOWN_TURNS);
        assert_eq!(DEAL_OFFER_COOLDOWN_TURNS, 5);

        for _ in 0..(DEAL_OFFER_COOLDOWN_TURNS - 1) {
            assert!(
                player_view(&s, PlayerId(0))
                    .diplomacy
                    .peace_cooldowns
                    .iter()
                    .any(|c| c.kind == kind && c.retry_turn == declined + DEAL_OFFER_COOLDOWN_TURNS),
                "{kind:?} cooldown must remain active on turn {}",
                s.turn
            );
            s = step(&s, &[]).0;
        }
        assert!(
            player_view(&s, PlayerId(0))
                .diplomacy
                .peace_cooldowns
                .iter()
                .any(|c| c.kind == kind),
            "{kind:?} cooldown must still be active on turn {}",
            s.turn
        );
        s = step(&s, &[]).0;
        assert_eq!(s.turn, declined + DEAL_OFFER_COOLDOWN_TURNS);
        assert!(
            s.diplomacy
                .as_ref()
                .unwrap()
                .peace_cooldowns
                .iter()
                .all(|c| c.kind != kind),
            "{kind:?} cooldown must clear on turn {}",
            s.turn
        );
    }
}

#[test]
fn diplomacy_reasons_name_empires_by_faction_not_player_name() {
    let mut s = rich(game(&[0, 1, 2]));
    s.players[0].faction = Faction::Rome;
    s.players[1].faction = Faction::Mongols;
    s.players[2].faction = Faction::Athens;
    let (s, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(at_war(&s, 0, 1));
    let d = s.diplomacy.as_ref().unwrap();
    let reason = d
        .alliance_conflict(&s, TeamId(0), TeamId(1), None)
        .expect("an Alliance between two teams at War is refused");
    assert!(
        reason.starts_with("Rome is at War with Mongols"),
        "{reason}"
    );
    assert!(!reason.contains("AI "), "{reason}");

    // Two empires of the same faction keep the player name that tells them apart.
    let mut twin = s.clone();
    twin.players[1].faction = Faction::Rome;
    let d = twin.diplomacy.as_ref().unwrap();
    let reason = d
        .alliance_conflict(&twin, TeamId(0), TeamId(1), None)
        .unwrap();
    let (n0, n1) = (&twin.players[0].name, &twin.players[1].name);
    assert!(
        reason.starts_with(&format!("Rome · {n0} is at War with Rome · {n1}")),
        "{reason}"
    );
}

/// Teams 1 and 2 both play Rome; team 0 plays Athens. Only the pairs in `met` have met.
fn twins(mut s: GameState, met: &[(u8, u8)]) -> GameState {
    for (p, f) in s
        .players
        .iter_mut()
        .zip([Faction::Athens, Faction::Rome, Faction::Rome])
    {
        p.faction = f;
    }
    s.setup.deals = true;
    s.diplomacy.as_mut().unwrap().contacts =
        Some(met.iter().map(|&(a, b)| (TeamId(a), TeamId(b))).collect());
    s
}

/// The suffix that tells two empires of one people apart also says that a second one plays, so a
/// reader who has met only one of them never sees it (#4553).
#[test]
fn a_twin_is_told_apart_only_by_a_reader_who_has_met_both() {
    let base = rich(game(&[0, 1, 2]));
    let name = base.players[1].name.clone();
    for (met, rome) in [
        (&[(0, 1)][..], "Rome".to_string()),
        (&[(0, 1), (1, 2)], "Rome".to_string()),
        (&[(0, 1), (0, 2)], format!("Rome · {name}")),
    ] {
        let error = |s: &GameState, o: Order| {
            validate_orders(s, PlayerId(0), &[o])
                .remove(0)
                .message
                .clone()
        };

        // Upkeep in the Gold breakdown, and declaring War on an ally.
        let allied = twins(alliance(&base, 0, 1), met);
        let upkeep = economy::treaty_upkeep(&allied, PlayerId(0));
        assert_eq!(upkeep.parts[0].0, format!("Alliance with {rome}"));
        assert_eq!(
            error(&allied, war(1)),
            format!("You are allied with {rome}: leave the Alliance first, or betray it")
        );

        // A guaranteed Peace.
        let mut peace = twins(base.clone(), met);
        let turn = peace.turn;
        let d = peace.diplomacy.as_mut().unwrap();
        let r = d
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)));
        r.unwrap().guarantee_until = turn + 5;
        let text = error(&peace, war(1));
        assert!(
            text.starts_with(&format!("Peace with {rome} holds")),
            "{text}"
        );

        // An Alliance refused after a betrayal.
        let mut betrayed = twins(base.clone(), met);
        let d = betrayed.diplomacy.as_mut().unwrap();
        d.betrayals.push(legatum_core::diplomacy::Betrayal {
            by: TeamId(0),
            against: TeamId(1),
            turn,
            until: turn + 9,
        });
        let text = error(&betrayed, ally_offer(1));
        assert!(
            text.starts_with(&format!("{rome} won't ally with Athens")),
            "{text}"
        );

        // A trade they can't supply.
        let mut trade = twins(base.clone(), met);
        connect_first_two(&mut trade);
        for p in &mut trade.players {
            p.techs = TechId::ALL.iter().copied().collect();
        }
        let ask = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![legatum_core::diplomacy::ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -5,
            }],
        };
        let text = error(&trade, ask);
        assert!(text.contains(&format!("; {rome} has ")), "{text}");
    }
}

/// Both sides read the one report line, so the suffix waits until both have met the twin.
#[test]
fn a_line_two_teams_read_tells_a_twin_apart_only_once_both_have_met_it() {
    let base = game(&[0, 1, 2]);
    let name = base.players[1].name.clone();
    for (met, rome) in [
        (&[(0, 1)][..], "Rome".to_string()),
        (&[(0, 1), (0, 2)], "Rome".to_string()),
        (&[(0, 1), (1, 2)], "Rome".to_string()),
        (&[(0, 1), (0, 2), (1, 2)], format!("Rome · {name}")),
    ] {
        let mut s = twins(base.clone(), met);
        let d = s.diplomacy.as_mut().unwrap();
        d.open_borders.insert((TeamId(0), TeamId(1)));
        let close = Order::BreakTreaty {
            with: TeamId(0),
            agreement: legatum_core::diplomacy::Agreement::OpenBorders,
        };
        let (_, events) = step(&s, &[(1, vec![close])]);
        let reason = events.iter().find_map(|e| match e {
            Event::BordersClosed { reason, .. } => Some(reason.clone()),
            _ => None,
        });
        assert_eq!(reason.unwrap(), format!("{rome} closed the borders"));
    }
}

#[test]
fn alliance_refusal_calls_its_reader_you() {
    let mut s = rich(game(&[0, 1, 2]));
    for (p, f) in [Faction::Rome, Faction::Mongols, Faction::Athens]
        .into_iter()
        .enumerate()
    {
        s.players[p].faction = f;
    }
    // 1 and 2 are allies, and only 2 is at War with 0.
    let mut s = alliance(&s, 1, 2);
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(2)))
        .unwrap()
        .state = RelationState::War;
    assert_eq!(
        blocked(&s, 0, &ally_offer(1)).unwrap(),
        "You are at War with Athens: end that War before this Alliance"
    );
    assert_eq!(
        blocked(&s, 1, &ally_offer(0)).unwrap(),
        "Athens is at War with Rome: end that War before this Alliance"
    );
    // The recipient of 1's offer, then the report line that both sides read.
    let d = s.diplomacy.as_ref().unwrap();
    let says = |reader| {
        d.alliance_conflict(&s, TeamId(1), TeamId(0), reader)
            .unwrap()
    };
    assert_eq!(
        says(Some(TeamId(0))),
        "Athens is at War with you: end that War before this Alliance"
    );
    assert_eq!(
        says(None),
        "Athens is at War with Rome: end that War before this Alliance"
    );
}

#[test]
fn alliance_refusal_never_names_an_empire_the_reader_has_not_met() {
    // 0 is allied to 1, and 1 to 2; 2 is at War with 3. 0 has met 3 but never 2, so the reason
    // 0's Alliance offer to 3 is refused must not name 2 (first-contact rule), on either side.
    let mut s = rich(game(&[0, 1, 2, 3]));
    for (p, f) in [
        Faction::Rome,
        Faction::Mongols,
        Faction::Athens,
        Faction::Celts,
    ]
    .into_iter()
    .enumerate()
    {
        s.players[p].faction = f;
    }
    let s = alliance(&s, 0, 1);
    let mut s = alliance(&s, 1, 2);
    {
        let d = s.diplomacy.as_mut().unwrap();
        d.relations
            .iter_mut()
            .find(|r| r.between(TeamId(2), TeamId(3)))
            .unwrap()
            .state = RelationState::War;
        let mut contacts = std::collections::BTreeSet::new();
        for (a, b) in [(0, 1), (1, 2), (0, 3), (1, 3), (2, 3)] {
            contacts.insert(legatum_core::diplomacy::pair(TeamId(a), TeamId(b)));
        }
        d.contacts = Some(contacts);
        assert!(!d.met(TeamId(0), TeamId(2)));
    }
    let reason = blocked(&s, 0, &ally_offer(3)).expect("the chained War blocks this Alliance");
    assert_eq!(
        reason,
        "An unknown empire is at War with Celts: end that War before this Alliance"
    );
    let d = s.diplomacy.as_ref().unwrap();
    let recipient = d.alliance_conflict(&s, TeamId(3), TeamId(0), None).unwrap();
    assert_eq!(
        recipient,
        "Celts are at War with an unknown empire: end that War before this Alliance"
    );

    // The verb agrees with the people.
    for (faction, says) in [(Faction::Inca, "Inca are"), (Faction::Rome, "Rome is")] {
        let mut s = s.clone();
        s.players[0].faction = Faction::Egypt;
        s.players[3].faction = faction;
        let d = s.diplomacy.as_ref().unwrap();
        let reason = d.alliance_conflict(&s, TeamId(3), TeamId(0), None).unwrap();
        assert!(
            reason.starts_with(&format!("{says} at War with")),
            "{reason}"
        );
    }

    // Once 0 has met 2, the reason names it.
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    let reason = blocked(&s, 0, &ally_offer(3)).unwrap();
    assert!(
        reason.starts_with("Athens is at War with Celts"),
        "{reason}"
    );
}

#[test]
fn peace_closing_borders_wakes_sleep_and_heal_without_claiming_full_heal() {
    let mut s = rich(game(&[0, 1]));
    // Isolate closed-border healing from faction rules (Byzantium camping / Celts attrition).
    s.player_mut(PlayerId(0)).faction = Faction::Switzerland;
    s.player_mut(PlayerId(1)).faction = Faction::Switzerland;
    let s = step(&s, &[(0, vec![war(1)])]).0;
    assert!(at_war(&s, 0, 1));
    let mut s = s;
    for tile in h(6, 5).within(2) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(1));
    }
    let wounded_pos = h(6, 5);
    let nearly_full_pos = h(7, 5);
    let sleeper_pos = h(5, 5);
    let wounded = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, wounded_pos);
    let nearly_full = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, nearly_full_pos);
    let sleeper = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, sleeper_pos);

    let (mut s, _) = step(&s, &[(1, vec![offer(0)])]);
    let p = proposal_to(&s, 0);
    s.units.get_mut(&wounded).unwrap().hp = 55;
    s.units.get_mut(&nearly_full).unwrap().hp = 95;
    s.units.get_mut(&sleeper).unwrap().hp = 55;

    // Accept peace on the same turn the units take Heal / Sleep orders inside enemy borders.
    let (s, events) = step(
        &s,
        &[(
            0,
            vec![
                response(p.id.0, true),
                Order::SleepUnit {
                    unit: wounded,
                    until_healed: true,
                },
                Order::SleepUnit {
                    unit: nearly_full,
                    until_healed: true,
                },
                Order::SleepUnit {
                    unit: sleeper,
                    until_healed: false,
                },
            ],
        )],
    );
    assert!(!at_war(&s, 0, 1));
    assert!(!s.unit_in_open_land(&s.units[&wounded]));

    // Wounded healer healed 55 -> 65 before peace settled, then woke because borders closed.
    assert_eq!(s.units[&wounded].hp, 65);
    assert_eq!(s.units[&wounded].standing_order, None);
    assert!(s.units[&wounded].needs_orders);
    assert_eq!(s.units[&wounded].fortify, 0);
    assert!(events.contains(&Event::HealStopped {
        unit: wounded,
        owner: PlayerId(0),
        unit_kind: UnitKind::Spearman,
        at: wounded_pos,
    }));
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::UnitHealed { unit, .. } if *unit == wounded
    )));

    // Nearly-full healer finished healing to 100 HP before peace closed borders: normal UnitHealed.
    assert_eq!(s.units[&nearly_full].hp, legatum_core::data::UNIT_HP);
    assert_eq!(s.units[&nearly_full].standing_order, None);
    assert!(s.units[&nearly_full].needs_orders);
    assert!(events.contains(&Event::UnitHealed {
        unit: nearly_full,
        owner: PlayerId(0),
        unit_kind: UnitKind::Spearman,
        at: nearly_full_pos,
    }));
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::HealStopped { unit, .. } if *unit == nearly_full
    )));

    // Peace also wakes sleepers, without a Heal notice.
    assert_eq!(s.units[&sleeper].standing_order, None);
    assert!(s.units[&sleeper].needs_orders);
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::HealStopped { unit, .. } | Event::UnitHealed { unit, .. } if *unit == sleeper
    )));

    let (s, next_events) = step(&s, &[]);
    assert_ne!(s.units[&sleeper].pos, sleeper_pos);
    assert_eq!(s.units[&sleeper].hp, 65);
    assert!(
        !next_events
            .iter()
            .any(|e| matches!(e, Event::HealStopped { .. }))
    );
}

#[test]
fn a_relation_is_found_wherever_it_is_listed() {
    use legatum_core::diplomacy::relation_between;
    for count in [2u8, 3, 8] {
        let in_order = DiplomacyState::new((0..count).map(TeamId)).relations;
        let mut backwards = in_order.clone();
        backwards.reverse();
        let one_missing = in_order[1..].to_vec();
        let gaps = DiplomacyState::new((0..count).map(|t| TeamId(t * 3 + 1))).relations;
        for list in [in_order, backwards, one_missing, gaps, Vec::new()] {
            for a in 0..count * 3 + 2 {
                for b in 0..count * 3 + 2 {
                    let (a, b) = (TeamId(a), TeamId(b));
                    assert_eq!(
                        relation_between(&list, a, b),
                        list.iter().find(|r| r.between(a, b)),
                        "{a:?} {b:?} in {list:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_disband_between_two_paths_does_not_change_what_the_second_may_cross() {
    let mut s = establish_war(&game(&[0, 1]));
    s.players[0].faction = Faction::India;
    for i in 0..s.map.len() {
        s.players[0].explored.set(i);
    }
    let a = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(1, 2));
    let b = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(10, 3));
    let c = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(10, 5));
    legatum_core::visibility::update_explored(&mut s);
    let path = |unit, cells: &[(i32, i32)]| Order::MoveUnitPath {
        unit,
        to: h(cells.last().unwrap().0, cells.last().unwrap().1),
        path: cells.iter().map(|&(c, r)| h(c, r)).collect(),
        stop_on_block: false,
    };
    let orders = vec![
        path(a, &[(2, 2), (3, 2)]),
        Order::DisbandUnit { unit: b },
        path(c, &[(7, 5), (8, 5), (9, 5), (10, 5), (11, 5)]),
    ];
    let (_, events) = step(&s, &[(0, orders)]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. }))
    );
}

#[test]
fn the_bankruptcy_forecast_keeps_the_upkeep_waiver_on_a_victory_hold() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (mut s, _) = step(&s, &[(0, vec![war(2)])]);
    s.vp_holds.insert(TeamId(2), 1);
    let id = s.cities_of(PlayerId(0)).next().unwrap().id;
    let c = s.cities.get_mut(&id).unwrap();
    c.producing = Some(ProductionItem::Unit {
        unit: UnitKind::Spearman,
    });
    c.production_stored = 500;
    s.players[0].gold = -1;
    assert_eq!(player_view(&s, PlayerId(0)).economy.bankruptcy, None);
}

// ---------------------------------------------------------------------------
// Surprise wars: automatic defensive joins in order validation (#3907)
// ---------------------------------------------------------------------------

fn deals_game(teams: &[u8]) -> GameState {
    let mut setup = GameSetup::all_ai(19);
    setup.deals = true;
    setup.width = 24;
    setup.height = 12;
    setup.players.truncate(teams.len());
    for (p, team) in setup.players.iter_mut().zip(teams) {
        p.team = TeamId(*team);
    }
    let mut s = blank_game(&setup, Map::new(24, 12, Terrain::Grassland));
    for i in 0..teams.len() {
        let settler = spawn_unit(
            &mut s,
            PlayerId(i as u8),
            UnitKind::Settler,
            h(i as i32 * 4, 11),
        );
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    let all_teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&all_teams);
    rich(s)
}

fn open_borders(s: &GameState, from: u8, to: u8) -> GameState {
    let offer_ob = Order::ProposeTreaty {
        to: TeamId(to),
        kind: TreatyKind::OpenBorders,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    let (s, _) = step(s, &[(from, vec![offer_ob])]);
    let id = s
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.from == TeamId(from) && p.to == TeamId(to))
        .expect("open borders proposal")
        .id
        .0;
    step(&s, &[(to, vec![response(id, true)])]).0
}

fn spawn_bomber(s: &mut GameState, owner: u8, city_id: CityId) -> UnitId {
    let id = s.alloc_unit_id();
    s.aircraft.push(legatum_core::state::Aircraft {
        id,
        kind: UnitKind::Bomber,
        city: city_id,
        hp: data::UNIT_HP,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    s.players[owner as usize].techs.insert(TechId::Flight);
    id
}

fn reveal_all(s: &mut GameState, player: u8) {
    for i in 0..s.map.len() {
        s.players[player as usize].explored.set(i);
    }
    legatum_core::visibility::update_explored(s);
}

fn corridor_fixture() -> (GameState, CityId) {
    // 16x9 ocean with a grassland strip on row 3 (cols 1..=10) so the only land route from A
    // to B's city crosses C's closed tiles at (4,3) and (5,3).
    let mut setup = GameSetup::all_ai(23);
    setup.deals = true;
    setup.width = 16;
    setup.height = 9;
    setup.players.truncate(3);
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    let mut map = Map::new(16, 9, Terrain::Ocean);
    for col in 1..=10 {
        map.get_mut(h(col, 3)).unwrap().terrain = Terrain::Grassland;
    }
    map.get_mut(h(5, 2)).unwrap().terrain = Terrain::Grassland;
    let mut s = blank_game(&setup, map);
    let city_a = city(&mut s, 0, h(1, 3));
    city(&mut s, 1, h(8, 3));
    let city_c = city(&mut s, 2, h(5, 2));
    for tile in [h(4, 3), h(5, 3)] {
        let t = s.map.get_mut(tile).unwrap();
        t.owner = Some(PlayerId(2));
        t.city = Some(city_c);
    }
    let all_teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&all_teams);
    s = alliance(&rich(s), 1, 2);
    reveal_all(&mut s, 0);
    (s, city_a)
}

#[test]
fn surprise_war_validation_matches_resolution_across_defensive_entrant_cases() {
    // 1. Direct defender: move through, move to, explicit path, ranged, pillage (under Open
    //    Borders), and air strike. Each must validate cleanly with the declaration and resolve
    //    with no OrderFailed (and fail validation without the declaration).
    enum ActionKind {
        MoveThrough,
        MoveTo,
        ExplicitPath,
        Ranged,
        Pillage,
        AirStrike,
        BreachFlagAtPlainPeace,
    }
    for case in [
        ActionKind::MoveThrough,
        ActionKind::MoveTo,
        ActionKind::ExplicitPath,
        ActionKind::Ranged,
        ActionKind::Pillage,
        ActionKind::AirStrike,
        ActionKind::BreachFlagAtPlainPeace,
    ] {
        let (mut s, city_a) = corridor_fixture();
        // Give player 0 sight along the corridor without interfering with movement.
        spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(2, 3));
        let (decl, order, expect_battle, expect_pillage): (Order, Order, bool, bool) = match case {
            ActionKind::MoveThrough => {
                let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
                (
                    war(1),
                    Order::MoveUnit {
                        unit: u,
                        to: h(8, 3),
                    },
                    false,
                    false,
                )
            }
            ActionKind::MoveTo => {
                let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
                (
                    war(1),
                    Order::MoveUnit {
                        unit: u,
                        to: h(4, 3),
                    },
                    false,
                    false,
                )
            }
            ActionKind::ExplicitPath => {
                let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
                (
                    war(1),
                    Order::MoveUnitPath {
                        unit: u,
                        to: h(5, 3),
                        path: vec![h(4, 3), h(5, 3)],
                        stop_on_block: false,
                    },
                    false,
                    false,
                )
            }
            ActionKind::Ranged => {
                let archer = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(2, 3));
                spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(4, 3));
                (
                    war(1),
                    Order::RangedAttack {
                        unit: archer,
                        target: h(4, 3),
                    },
                    true,
                    false,
                )
            }
            ActionKind::Pillage => {
                s = open_borders(&s, 0, 2);
                s.map.get_mut(h(4, 3)).unwrap().improved = true;
                let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(4, 3));
                // Only a unit the borders grew over can be inside as the War starts (#4136).
                s.diplomacy.as_mut().unwrap().grown_over.insert(u, h(4, 3));
                (war(1), Order::Pillage { unit: u }, false, true)
            }
            ActionKind::AirStrike => {
                let bomber = spawn_bomber(&mut s, 0, city_a);
                spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(4, 3));
                (
                    war(1),
                    Order::AirStrike {
                        plane: bomber,
                        target: h(4, 3),
                    },
                    true,
                    false,
                )
            }
            ActionKind::BreachFlagAtPlainPeace => {
                // `breach: true` at plain Peace is still a surprise war (phase zero ignores breach).
                let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
                (
                    Order::DeclareWar {
                        against: TeamId(1),
                        breach: true,
                    },
                    Order::MoveUnitPath {
                        unit: u,
                        to: h(5, 3),
                        path: vec![h(4, 3), h(5, 3)],
                        stop_on_block: false,
                    },
                    false,
                    false,
                )
            }
        };
        reveal_all(&mut s, 0);

        // Without the declaration, the order is invalid.
        assert!(
            !validate_orders(&s, PlayerId(0), std::slice::from_ref(&order)).is_empty(),
            "order without war declaration should be refused"
        );
        // With the declaration, validation passes and resolution executes with no OrderFailed.
        let batch = vec![decl, order];
        let errors = validate_orders(&s, PlayerId(0), &batch);
        assert!(errors.is_empty(), "validation failed: {errors:?}");
        let (next, events) = step(&s, &[(0, batch)]);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0))),
            "resolution failed: {events:?}"
        );
        assert!(at_war(&next, 0, 1));
        assert!(at_war(&next, 0, 2));
        if expect_battle {
            assert!(
                events.iter().any(|e| matches!(e, Event::Battle { .. })),
                "expected battle: {events:?}"
            );
        }
        if expect_pillage {
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::TilePillaged { .. })),
                "expected pillage: {events:?}"
            );
        }
    }

    // 2. Direct target: ordinary explicit path into target's closed borders (also broken before).
    {
        let mut s = deals_game(&[0, 1]);
        let b_city = city(&mut s, 1, h(7, 4));
        s.map.get_mut(h(6, 4)).unwrap().owner = Some(PlayerId(1));
        s.map.get_mut(h(6, 4)).unwrap().city = Some(b_city);
        let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(5, 4));
        reveal_all(&mut s, 0);
        let path = Order::MoveUnitPath {
            unit: u,
            to: h(6, 4),
            path: vec![h(6, 4)],
            stop_on_block: false,
        };
        assert!(!validate_orders(&s, PlayerId(0), std::slice::from_ref(&path)).is_empty());
        let batch = vec![war(1), path];
        assert!(validate_orders(&s, PlayerId(0), &batch).is_empty());
        let (next, events) = step(&s, &[(0, batch)]);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. })),
            "{events:?}"
        );
        assert_eq!(next.units[&u].pos, h(6, 4));
    }

    // 3. Several defenders (1 allied to 2 and 3) AND two targets where one also defends the
    //    other (0 declares on 1 and 2; 1-2 allied, 2-3 allied -> 1, 2, AND 3 all open).
    {
        let mut s = deals_game(&[0, 1, 2, 3]);
        s = alliance(&s, 1, 2);
        s = alliance(&s, 1, 3);
        let c2 = city(&mut s, 2, h(5, 3));
        s.map.get_mut(h(4, 3)).unwrap().owner = Some(PlayerId(2));
        s.map.get_mut(h(4, 3)).unwrap().city = Some(c2);
        let c3 = city(&mut s, 3, h(5, 6));
        s.map.get_mut(h(4, 6)).unwrap().owner = Some(PlayerId(3));
        s.map.get_mut(h(4, 6)).unwrap().city = Some(c3);
        let u2 = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
        let u3 = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 6));
        reveal_all(&mut s, 0);
        let batch = vec![
            war(1),
            Order::MoveUnitPath {
                unit: u2,
                to: h(4, 3),
                path: vec![h(4, 3)],
                stop_on_block: false,
            },
            Order::MoveUnit {
                unit: u3,
                to: h(4, 6),
            },
        ];
        assert!(validate_orders(&s, PlayerId(0), &batch).is_empty());
        let (next, events) = step(&s, &[(0, batch)]);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. })),
            "{events:?}"
        );
        assert!(at_war(&next, 0, 2) && at_war(&next, 0, 3));
        assert_eq!(next.units[&u2].pos, h(4, 3));
        assert_eq!(next.units[&u3].pos, h(4, 6));
    }
    {
        // Two targets: 0 declares on 1 AND 2. 1-2 allied, 2-3 allied. 3 is 2's direct defender.
        let mut s = deals_game(&[0, 1, 2, 3]);
        s = alliance(&s, 1, 2);
        s = alliance(&s, 2, 3);
        let c3 = city(&mut s, 3, h(5, 5));
        s.map.get_mut(h(4, 5)).unwrap().owner = Some(PlayerId(3));
        s.map.get_mut(h(4, 5)).unwrap().city = Some(c3);
        let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 5));
        reveal_all(&mut s, 0);
        let enter_3 = Order::MoveUnitPath {
            unit: u,
            to: h(4, 5),
            path: vec![h(4, 5)],
            stop_on_block: false,
        };
        // Declaring on 1 alone does NOT open 3 (secondary ally).
        assert!(!validate_orders(&s, PlayerId(0), &[war(1), enter_3.clone()]).is_empty());
        // Declaring on both 1 and 2 opens 3 in either declaration order.
        for decls in [[war(1), war(2)], [war(2), war(1)]] {
            let batch = vec![decls[0].clone(), decls[1].clone(), enter_3.clone()];
            assert!(validate_orders(&s, PlayerId(0), &batch).is_empty());
            let (next, events) = step(&s, &[(0, batch)]);
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::OrderFailed { .. })),
                "{events:?}"
            );
            assert!(at_war(&next, 0, 3));
            assert_eq!(next.units[&u].pos, h(4, 5));
        }
    }
}

#[test]
fn surprise_war_validation_rejects_non_entrants_blocked_declarations_and_breaches() {
    // 1. Neutral team (3), ally of an entrant (4 allied to 2, where 2 defends 1), and issuer's
    //    own ally's optional call (5 allied to 0 -> gets optional call on 1, never auto-joins).
    {
        let mut s = deals_game(&[0, 1, 2, 3, 4]);
        s = alliance(&s, 1, 2);
        s = alliance(&s, 2, 4); // secondary ally of 1 via 2
        // Put 0 allied to 3? Keep 3 neutral; test issuer's own ally separately below.
        for (owner, col, row) in [(3u8, 6, 2), (4u8, 6, 6)] {
            let c = city(&mut s, owner, h(col + 1, row));
            s.map.get_mut(h(col, row)).unwrap().owner = Some(PlayerId(owner));
            s.map.get_mut(h(col, row)).unwrap().city = Some(c);
            spawn_unit(&mut s, PlayerId(owner), UnitKind::Spearman, h(col, row));
        }
        let u_neutral = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(5, 2));
        let a_neutral = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(4, 2));
        let u_chain = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(5, 6));
        let a_chain = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(4, 6));
        reveal_all(&mut s, 0);

        for bad in [
            Order::MoveUnit {
                unit: u_neutral,
                to: h(6, 2),
            },
            Order::MoveUnitPath {
                unit: u_neutral,
                to: h(6, 2),
                path: vec![h(6, 2)],
                stop_on_block: false,
            },
            Order::RangedAttack {
                unit: a_neutral,
                target: h(6, 2),
            },
            Order::MoveUnit {
                unit: u_chain,
                to: h(6, 6),
            },
            Order::MoveUnitPath {
                unit: u_chain,
                to: h(6, 6),
                path: vec![h(6, 6)],
                stop_on_block: false,
            },
            Order::RangedAttack {
                unit: a_chain,
                target: h(6, 6),
            },
        ] {
            let batch = vec![war(1), bad.clone()];
            let errs = validate_orders(&s, PlayerId(0), &batch);
            assert!(
                errs.iter().any(|e| e.index == 1),
                "expected refusal for {bad:?}, got {errs:?}"
            );
            // For MoveUnitPath and RangedAttack, resolution also fails them.
            if !matches!(bad, Order::MoveUnit { .. }) {
                let (_, events) = step(&s, &[(0, batch)]);
                assert!(
                    events.iter().any(
                        |e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0))
                    ),
                    "expected resolution OrderFailed for {bad:?}, got {events:?}"
                );
            }
        }
    }

    // 2. Issuer's own ally (team 2) gets an optional call when 0 declares on 1; team 2 does not
    //    join War against 0 or 1 automatically.
    {
        let mut s = deals_game(&[0, 1, 2]);
        s = alliance(&s, 0, 2);
        let archer = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(4, 4));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(6, 4));
        reveal_all(&mut s, 0);
        let shot = Order::RangedAttack {
            unit: archer,
            target: h(6, 4),
        };
        let errs = validate_orders(&s, PlayerId(0), &[war(1), shot.clone()]);
        assert!(errs.iter().any(|e| e.index == 1), "{errs:?}");
        let (next, events) = step(&s, &[(0, vec![war(1), shot])]);
        assert!(!at_war(&next, 0, 2) && !at_war(&next, 2, 1));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0)))
        );
    }

    // 3. Truce with target (1), truce with defender (2), same-side conflict, conflicting earlier
    //    diplomatic order, and invalid declaration -> nothing projected.
    {
        // Truce with target 1
        let (mut s, _) = corridor_fixture();
        let turn = s.turn;
        s.diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)))
            .unwrap()
            .guarantee_until = turn + 1;
        let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
        reveal_all(&mut s, 0);
        let errs = validate_orders(
            &s,
            PlayerId(0),
            &[
                war(1),
                Order::MoveUnitPath {
                    unit: u,
                    to: h(4, 3),
                    path: vec![h(4, 3)],
                    stop_on_block: false,
                },
            ],
        );
        assert!(errs.iter().any(|e| e.index == 0), "{errs:?}");
        assert!(errs.iter().any(|e| e.index == 1), "{errs:?}");

        // Truce with defender 2
        let (mut s, _) = corridor_fixture();
        let turn = s.turn;
        s.diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(2)))
            .unwrap()
            .guarantee_until = turn + 1;
        let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
        reveal_all(&mut s, 0);
        let errs = validate_orders(
            &s,
            PlayerId(0),
            &[
                war(1),
                Order::MoveUnitPath {
                    unit: u,
                    to: h(4, 3),
                    path: vec![h(4, 3)],
                    stop_on_block: false,
                },
            ],
        );
        assert!(errs.iter().any(|e| e.index == 0), "{errs:?}");
        assert!(errs.iter().any(|e| e.index == 1), "{errs:?}");

        // Same-side conflict (0 allied to 2, 2 allied to 1 -> 0 cannot declare on 1)
        let mut s = deals_game(&[0, 1, 2, 3]);
        s = alliance(&s, 0, 2);
        s = alliance(&s, 2, 1);
        s = alliance(&s, 1, 3);
        let c3 = city(&mut s, 3, h(6, 5));
        s.map.get_mut(h(5, 5)).unwrap().owner = Some(PlayerId(3));
        s.map.get_mut(h(5, 5)).unwrap().city = Some(c3);
        let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(4, 5));
        reveal_all(&mut s, 0);
        let errs = validate_orders(
            &s,
            PlayerId(0),
            &[
                war(1),
                Order::MoveUnitPath {
                    unit: u,
                    to: h(5, 5),
                    path: vec![h(5, 5)],
                    stop_on_block: false,
                },
            ],
        );
        assert!(errs.iter().any(|e| e.index == 0), "{errs:?}");
        assert!(errs.iter().any(|e| e.index == 1), "{errs:?}");

        // Conflicting valid earlier diplomatic order toward 1 blocks the later DeclareWar(1)
        let (mut s, _) = corridor_fixture();
        let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
        reveal_all(&mut s, 0);
        let errs = validate_orders(
            &s,
            PlayerId(0),
            &[
                ally_offer(1),
                war(1),
                Order::MoveUnitPath {
                    unit: u,
                    to: h(4, 3),
                    path: vec![h(4, 3)],
                    stop_on_block: false,
                },
            ],
        );
        assert!(!errs.iter().any(|e| e.index == 0), "{errs:?}");
        assert!(errs.iter().any(|e| e.index == 1), "{errs:?}");
        assert!(errs.iter().any(|e| e.index == 2), "{errs:?}");

        // Duplicate declaration: first succeeds and opens defender, second fails as duplicate
        let errs = validate_orders(
            &s,
            PlayerId(0),
            &[
                war(1),
                war(1),
                Order::MoveUnitPath {
                    unit: u,
                    to: h(4, 3),
                    path: vec![h(4, 3)],
                    stop_on_block: false,
                },
            ],
        );
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert_eq!(errs[0].index, 1, "{errs:?}");
    }

    // 4. Breach of an Alliance: no joins projected; current move and peak behavior unchanged.
    {
        let mut s = deals_game(&[0, 1, 2]);
        s = alliance(&s, 0, 1);
        s = alliance(&s, 1, 2);
        let c2 = city(&mut s, 2, h(9, 4));
        s.map.get_mut(h(8, 4)).unwrap().owner = Some(PlayerId(2));
        s.map.get_mut(h(8, 4)).unwrap().city = Some(c2);
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(8, 4));
        let u_to_2 = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(7, 4));
        let archer_2 = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(6, 4));
        // Peak held by breached ally 1: existing peak-attack path still passes.
        let foot = h(3, 6);
        let peak = foot.neighbor(0);
        s.map.get_mut(peak).unwrap().terrain = Terrain::Mountains;
        let peak_attacker = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, foot);
        spawn_unit(&mut s, PlayerId(1), UnitKind::Archer, peak);
        reveal_all(&mut s, 0);

        let batch = vec![
            betray(1),
            Order::MoveUnitPath {
                unit: u_to_2,
                to: h(8, 4),
                path: vec![h(8, 4)],
                stop_on_block: false,
            },
            Order::RangedAttack {
                unit: archer_2,
                target: h(8, 4),
            },
            Order::MoveUnitPath {
                unit: peak_attacker,
                to: peak,
                path: vec![peak],
                stop_on_block: false,
            },
        ];
        let errs = validate_orders(&s, PlayerId(0), &batch);
        assert!(errs.iter().any(|e| e.index == 1), "{errs:?}");
        assert!(errs.iter().any(|e| e.index == 2), "{errs:?}");
        assert!(!errs.iter().any(|e| e.index == 0), "{errs:?}");
        assert!(!errs.iter().any(|e| e.index == 3), "{errs:?}");
    }
}

#[test]
fn surprise_war_explicit_path_through_known_entrant_unit_or_city_is_refused() {
    let (mut s, _) = corridor_fixture();
    s.players[0].faction = Faction::India;
    s = open_borders(&s, 0, 2);
    // Entrant 2 has a visible unit on (4,3); player 0 wants an explicit path through (4,3) to (5,3).
    spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(4, 3));
    let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
    reveal_all(&mut s, 0);

    let through_unit = Order::MoveUnitPath {
        unit: u,
        to: h(5, 3),
        path: vec![h(4, 3), h(5, 3)],
        stop_on_block: false,
    };
    let onto_unit = Order::MoveUnitPath {
        unit: u,
        to: h(4, 3),
        path: vec![h(4, 3)],
        stop_on_block: false,
    };

    // Under plain Open Borders without a declaration, passing through 2's unit is legal.
    assert!(validate_orders(&s, PlayerId(0), std::slice::from_ref(&through_unit)).is_empty());

    // With surprise war on 1 (bringing 2 in), passing through 2's known unit is refused in both
    // planning and resolution.
    let batch = vec![war(1), through_unit.clone()];
    let errs = validate_orders(&s, PlayerId(0), &batch);
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].index, 1);
    assert!(
        errs[0].message.contains("known enemy"),
        "unexpected error: {errs:?}"
    );
    let (_, events) = step(&s, &[(0, batch)]);
    assert!(
        events.iter().any(
            |e| matches!(e, Event::OrderFailed { player, reason } if *player == PlayerId(0) && reason.contains("known enemy"))
        ),
        "{events:?}"
    );

    // Ending the path ON the entrant's visible unit (an attack) is still legal in both.
    let attack_batch = vec![war(1), onto_unit];
    assert!(validate_orders(&s, PlayerId(0), &attack_batch).is_empty());
    let (_, attack_events) = step(&s, &[(0, attack_batch)]);
    assert!(
        !attack_events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0))),
        "{attack_events:?}"
    );

    // Mongols are excepted from the "known enemy" intermediate-tile path block.
    let mut mongols = s.clone();
    mongols.players[0].faction = Faction::Mongols;
    let mongol_batch = vec![war(1), through_unit];
    assert!(validate_orders(&mongols, PlayerId(0), &mongol_batch).is_empty());
    let (_, mongol_events) = step(&mongols, &[(0, mongol_batch)]);
    assert!(
        !mongol_events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0))),
        "{mongol_events:?}"
    );

    // Passing through the entrant's visible city (not destination) is also refused for non-Mongols.
    let (mut s_city, _) = corridor_fixture();
    s_city.players[0].faction = Faction::India;
    s_city = open_borders(&s_city, 0, 2);
    // Make (4,2) and (6,2) grassland so a path (4,2)->(5,2 city)->(6,2) is possible.
    s_city.map.get_mut(h(4, 2)).unwrap().terrain = Terrain::Grassland;
    s_city.map.get_mut(h(4, 2)).unwrap().owner = None;
    s_city.map.get_mut(h(6, 2)).unwrap().terrain = Terrain::Grassland;
    let u_city = spawn_unit(&mut s_city, PlayerId(0), UnitKind::Horseman, h(4, 2));
    reveal_all(&mut s_city, 0);
    let through_city = Order::MoveUnitPath {
        unit: u_city,
        to: h(6, 2),
        path: vec![h(5, 2), h(6, 2)],
        stop_on_block: false,
    };
    assert!(validate_orders(&s_city, PlayerId(0), std::slice::from_ref(&through_city)).is_empty());
    let city_batch = vec![war(1), through_city];
    let city_errs = validate_orders(&s_city, PlayerId(0), &city_batch);
    assert_eq!(city_errs.len(), 1, "{city_errs:?}");
    assert!(
        city_errs[0].message.contains("known enemy"),
        "{city_errs:?}"
    );
}

#[test]
fn surprise_war_order_permutations_give_identical_verdicts_and_keep_automation_plain() {
    let (mut s, _) = corridor_fixture();
    s.players[0].techs.insert(TechId::Mathematics);
    s.players[0].techs.insert(TechId::IronWorking);
    s.players[0]
        .stock
        .insert(legatum_core::industry::SupplyKind::Iron, 10);
    s.players[0].gold = 500;
    // Place one unit per order type so every order targets a distinct unit.
    let u_auto = spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(3, 3));
    let u_move = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
    let u_path = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(3, 3));
    let u_ranged = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(2, 3));
    let u_disband = spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(1, 3));
    let u_upgrade = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(1, 3));
    spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(4, 3));
    reveal_all(&mut s, 0);

    let tagged: Vec<(&'static str, Order)> = vec![
        ("declare", war(1)),
        // Auto-explore stays on the plain view, so stepping into C's closed tile (4,3) is refused.
        (
            "auto",
            Order::SetAutomation {
                unit: u_auto,
                automation: Some(Automation::Explore),
                path: vec![h(4, 3)],
                stop_reason: None,
            },
        ),
        (
            "move",
            Order::MoveUnit {
                unit: u_move,
                to: h(4, 3),
            },
        ),
        (
            "path",
            Order::MoveUnitPath {
                unit: u_path,
                to: h(4, 3),
                path: vec![h(4, 3)],
                stop_on_block: false,
            },
        ),
        (
            "ranged",
            Order::RangedAttack {
                unit: u_ranged,
                target: h(4, 3),
            },
        ),
        ("disband", Order::DisbandUnit { unit: u_disband }),
        ("upgrade", Order::UpgradeUnit { unit: u_upgrade }),
    ];

    // Check several distinct permutations covering every relative ordering of auto/move/path/declare/disband/upgrade.
    let perms: &[&[usize]] = &[
        &[0, 1, 2, 3, 4, 5, 6],
        &[1, 2, 3, 4, 5, 6, 0],
        &[3, 1, 2, 0, 6, 5, 4],
        &[2, 3, 1, 6, 4, 0, 5],
        &[5, 6, 4, 3, 2, 1, 0],
        &[6, 0, 5, 2, 1, 4, 3],
    ];
    for perm in perms {
        let orders: Vec<Order> = perm.iter().map(|&i| tagged[i].1.clone()).collect();
        let errs = validate_orders(&s, PlayerId(0), &orders);
        let failed: Vec<(&str, String)> = errs
            .iter()
            .map(|e| (tagged[perm[e.index]].0, e.message.clone()))
            .collect();
        assert_eq!(
            failed.len(),
            1,
            "perm {perm:?} had unexpected errors: {failed:?}"
        );
        assert_eq!(failed[0].0, "auto", "perm {perm:?}: {failed:?}");
        assert!(
            failed[0].1.contains("closed borders"),
            "perm {perm:?}: {failed:?}"
        );
    }
}

#[test]
fn surprise_war_projection_does_not_leak_into_post_unit_city_or_raze_checks() {
    let (mut s, city_a) = corridor_fixture();
    // Give player 0 a conquered city to raze (size 1 with a based Bomber) plus disband & upgrade units.
    let raze_city = city(&mut s, 0, h(2, 3));
    {
        let rc = s.cities.get_mut(&raze_city).unwrap();
        rc.population = 1;
        rc.founder = PlayerId(1);
    }
    let bomber = spawn_bomber(&mut s, 0, raze_city);
    s.players[0].techs.insert(TechId::Mathematics);
    s.players[0].techs.insert(TechId::IronWorking);
    s.players[0]
        .stock
        .insert(legatum_core::industry::SupplyKind::Iron, 10);
    s.players[0].gold = 500;
    let u_disband = spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(1, 3));
    let u_upgrade = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(1, 3));
    reveal_all(&mut s, 0);

    let base_orders = vec![
        Order::DisbandUnit { unit: u_disband },
        Order::UpgradeUnit { unit: u_upgrade },
        Order::SetProduction {
            city: city_a,
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        },
        Order::BuyItem {
            city: city_a,
            item: ProductionItem::Unit {
                unit: UnitKind::Scout,
            },
        },
        Order::GiveGold {
            to: PlayerId(2),
            amount: 10,
        },
    ];
    let mut with_war = vec![war(1)];
    with_war.extend(base_orders.clone());

    let errs_plain = validate_orders(&s, PlayerId(0), &base_orders);
    let errs_war = validate_orders(&s, PlayerId(0), &with_war);
    assert!(errs_plain.is_empty(), "{errs_plain:?}");
    assert!(errs_war.is_empty(), "{errs_war:?}");

    let lost_plain =
        rules::cities::projected_raze_lost_aircraft(&s, PlayerId(0), raze_city, &base_orders);
    let lost_war =
        rules::cities::projected_raze_lost_aircraft(&s, PlayerId(0), raze_city, &with_war);
    assert_eq!(lost_plain, vec![bomber]);
    assert_eq!(lost_war, lost_plain);

    // An active GPT deal with entrant C does not break surprise-war projection or leak into
    // post-unit city validation.
    let mut with_deal = s.clone();
    with_deal
        .diplomacy
        .as_mut()
        .unwrap()
        .gpt_deals
        .push(legatum_core::diplomacy::ActiveGptDeal {
            from: PlayerId(2),
            to: PlayerId(0),
            gold_per_turn: 5,
            turns_left: 10,
        });
    let u_rider = spawn_unit(&mut with_deal, PlayerId(0), UnitKind::Horseman, h(3, 3));
    reveal_all(&mut with_deal, 0);
    let mut deal_batch = with_war.clone();
    deal_batch.push(Order::MoveUnitPath {
        unit: u_rider,
        to: h(5, 3),
        path: vec![h(4, 3), h(5, 3)],
        stop_on_block: false,
    });
    assert!(validate_orders(&with_deal, PlayerId(0), &deal_batch).is_empty());

    // Veteran promotions projected before unit orders remain visible on `ranged_state` when
    // firing at a defensive entrant.
    let mut with_promo = s.clone();
    let archer = spawn_unit(&mut with_promo, PlayerId(0), UnitKind::Archer, h(3, 3));
    with_promo.units.get_mut(&archer).unwrap().xp = 100;
    spawn_unit(&mut with_promo, PlayerId(2), UnitKind::Spearman, h(4, 3));
    reveal_all(&mut with_promo, 0);
    let promo_batch = vec![
        war(1),
        Order::PromoteUnit {
            unit: archer,
            perk: VeteranPerk::Volley,
        },
        Order::RangedAttack {
            unit: archer,
            target: h(4, 3),
        },
    ];
    let promo_errs = validate_orders(&with_promo, PlayerId(0), &promo_batch);
    assert!(promo_errs.is_empty(), "{promo_errs:?}");
}

#[test]
fn surprise_war_hidden_border_and_unmet_entrant_leak_no_information() {
    let mut s = deals_game(&[0, 1, 2]);
    s = alliance(&s, 1, 2);
    // Place team 2's city and unit far from team 0's sight so team 2 stays genuinely unmet.
    let c2_name = s.players[2].name.clone();
    let c2 = city(&mut s, 2, h(14, 4));
    let hidden = h(13, 4);
    s.map.get_mut(hidden).unwrap().owner = Some(PlayerId(2));
    s.map.get_mut(hidden).unwrap().city = Some(c2);
    spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, hidden);
    s.players[0].explored = legatum_core::bitset::BitSet::new(s.map.len());
    let u = spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(7, 4));
    let archer = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(7, 4));
    legatum_core::visibility::update_explored(&mut s);
    s.diplomacy
        .as_mut()
        .unwrap()
        .contacts
        .as_mut()
        .unwrap()
        .retain(|&(a, b)| {
            !((a == TeamId(0) && b == TeamId(2)) || (a == TeamId(2) && b == TeamId(0)))
        });
    assert!(!s.players[0].explored.get(s.map.index(hidden).unwrap()));

    // 1. Path into unexplored tile owned by unmet entrant -> generic terrain error, never names entrant.
    let path_errs = validate_orders(
        &s,
        PlayerId(0),
        &[
            war(1),
            Order::MoveUnitPath {
                unit: u,
                to: hidden,
                path: vec![h(8, 4), h(9, 4), h(10, 4), h(11, 4), h(12, 4), hidden],
                stop_on_block: false,
            },
        ],
    );
    assert!(path_errs.iter().any(|e| e.index == 1), "{path_errs:?}");
    for e in &path_errs {
        assert!(!e.message.contains(&c2_name), "{path_errs:?}");
    }

    // 2. Ranged attack onto fogged tile of unmet entrant -> sight error, never names entrant.
    let ranged_errs = validate_orders(
        &s,
        PlayerId(0),
        &[
            war(1),
            Order::RangedAttack {
                unit: archer,
                target: hidden,
            },
        ],
    );
    assert!(ranged_errs.iter().any(|e| e.index == 1), "{ranged_errs:?}");
    for e in &ranged_errs {
        assert!(!e.message.contains(&c2_name), "{ranged_errs:?}");
    }

    // 3. Truce with unmet entrant -> refusal uses "an unknown empire", never names entrant.
    let turn = s.turn;
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(2)))
        .unwrap()
        .guarantee_until = turn + 2;
    let truce_errs = validate_orders(&s, PlayerId(0), &[war(1)]);
    assert_eq!(truce_errs.len(), 1, "{truce_errs:?}");
    assert!(
        truce_errs[0].message.contains("unknown empire"),
        "{truce_errs:?}"
    );
    assert!(!truce_errs[0].message.contains(&c2_name), "{truce_errs:?}");

    // 4. An entrant's hidden unit standing on an explored-but-fogged tile does not leak through
    //    `MoveUnitPath` ("known enemy" checks only visible units), and `MoveUnit` into an
    //    unexplored tile owned by the unmet entrant stays an ordinary exploration order.
    s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(2)))
        .unwrap()
        .guarantee_until = 0;
    let fog_tile = h(10, 4);
    let past_fog = h(11, 4);
    let temp_scout = spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(9, 4));
    legatum_core::visibility::update_explored(&mut s);
    s.units.remove(&temp_scout);
    // Place unmet entrant 2's unit on (10,4) in fog (not currently visible to player 0).
    spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, fog_tile);
    let through_fog_unit = Order::MoveUnitPath {
        unit: u,
        to: past_fog,
        path: vec![h(8, 4), h(9, 4), fog_tile, past_fog],
        stop_on_block: false,
    };
    let fog_errs = validate_orders(&s, PlayerId(0), &[war(1), through_fog_unit]);
    assert!(fog_errs.is_empty(), "{fog_errs:?}");
    let explore_unmet = Order::MoveUnit {
        unit: u,
        to: hidden,
    };
    assert!(validate_orders(&s, PlayerId(0), std::slice::from_ref(&explore_unmet)).is_empty());
    assert!(validate_orders(&s, PlayerId(0), &[war(1), explore_unmet]).is_empty());
}

// No War by choice while your units are inside the enemy's land (issue 4136).

/// Gives `owner` the tiles within one of `at`.
fn hold_land(s: &mut GameState, owner: u8, at: Hex) {
    for tile in at.within(1) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(owner));
    }
}
fn walk(unit: UnitId, to: Hex) -> Order {
    Order::MoveUnit { unit, to }
}
fn open_both_ways(s: &mut GameState, a: u8, b: u8) {
    let d = s.diplomacy.as_mut().unwrap();
    d.open_borders.insert((TeamId(a), TeamId(b)));
    d.open_borders.insert((TeamId(b), TeamId(a)));
}
fn units_listed(s: &GameState, player: u8, order: &Order) -> Vec<UnitId> {
    player_view(s, PlayerId(player))
        .diplomacy
        .units_inside
        .iter()
        .filter(|u| u.order == *order)
        .flat_map(|u| u.units.clone())
        .collect()
}
fn failed(events: &[Event], player: u8) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::OrderFailed { player: p, reason } if *p == PlayerId(player) => {
                Some(reason.clone())
            }
            _ => None,
        })
        .collect()
}
fn betrayers(s: &GameState) -> Vec<(TeamId, TeamId)> {
    let records = &s.diplomacy.as_ref().unwrap().betrayals;
    records.iter().map(|b| (b.by, b.against)).collect()
}
const INSIDE: &str = "You can't declare War while you have units in their territory";

#[test]
fn war_waits_until_every_unit_of_the_team_has_left() {
    // Players 0 and 1 share a team; 2 owns the land.
    for (owner, kind, reason) in [
        (0, UnitKind::Spearman, INSIDE),
        (0, UnitKind::Settler, INSIDE),
        (
            1,
            UnitKind::Spearman,
            "You can't declare War while your teammate has units in their territory",
        ),
    ] {
        let mut s = game(&[0, 0, 1]);
        hold_land(&mut s, 2, h(6, 5));
        open_both_ways(&mut s, 0, 1);
        let unit = spawn_unit(&mut s, PlayerId(owner), kind, h(6, 5));
        assert_eq!(blocked(&s, 0, &war(1)).as_deref(), Some(reason));
        assert_eq!(units_listed(&s, 0, &war(1)), [unit]);
        assert!(!validate_orders(&s, PlayerId(0), &[war(1)]).is_empty());
        let (next, _) = step(&s, &[(0, vec![war(1)])]);
        assert!(!at_war(&next, 0, 1));
        // Outside, the same declaration is free, and nothing is listed.
        s.units.get_mut(&unit).unwrap().pos = h(6, 8);
        assert_eq!(blocked(&s, 0, &war(1)), None);
        assert!(units_listed(&s, 0, &war(1)).is_empty());
        let (next, _) = step(&s, &[(0, vec![war(1)])]);
        assert!(at_war(&next, 0, 1));
    }
}

#[test]
fn marching_in_with_the_declaration_still_works() {
    let mut s = game(&[0, 1]);
    hold_land(&mut s, 1, h(6, 5));
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 7));
    let to = h(6, 5)
        .within(1)
        .into_iter()
        .find(|t| t.distance(h(6, 7)) == 1)
        .unwrap();
    let orders = vec![war(1), walk(unit, to)];
    assert!(validate_orders(&s, PlayerId(0), &orders).is_empty());
    let (s, _) = step(&s, &[(0, orders)]);
    assert!(at_war(&s, 0, 1));
    assert_eq!(s.units[&unit].pos, to);
}

#[test]
fn only_the_side_that_is_outside_can_declare() {
    let mut s = game(&[0, 1]);
    hold_land(&mut s, 1, h(6, 5));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    let (s, _) = step(&s, &[(0, vec![war(1)]), (1, vec![war(0)])]);
    assert!(at_war(&s, 0, 1));
    assert_eq!(rel(&s, 0, 1).declarers, [TeamId(1)]);
}

#[test]
fn ending_open_borders_requires_a_walk_on_the_next_turn() {
    let mut s = game(&[0, 1]);
    s.setup.deals = true;
    let mut s = open_borders(&s, 0, 1);
    assert!(s.borders_open(PlayerId(0), PlayerId(1)));
    hold_land(&mut s, 1, h(6, 5));
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    let end = Order::BreakTreaty {
        with: TeamId(0),
        agreement: legatum_core::diplomacy::Agreement::OpenBorders,
    };
    let (s, _) = step(&s, &[(1, vec![end])]);
    assert_eq!(s.units[&unit].pos, h(6, 5));
    assert!(!s.unit_in_open_land(&s.units[&unit]));
    let (s, _) = step(&s, &[]);
    assert!(s.unit_in_open_land(&s.units[&unit]));
}

#[test]
fn new_borders_require_an_exit_unless_a_valid_surprise_war_opens_them() {
    let mut s = game(&[0, 1]);
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(8, 5));
    let settler = spawn_unit(&mut s, PlayerId(1), UnitKind::Settler, h(8, 4));
    let (s, _) = step(&s, &[(1, vec![Order::FoundCity { unit: settler }])]);
    assert!(!s.unit_in_open_land(&s.units[&unit]));
    let (walked, _) = step(&s, &[]);
    assert!(walked.unit_in_open_land(&walked.units[&unit]));
    assert_eq!(blocked(&s, 0, &war(1)), None);
    let (fought, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(at_war(&fought, 0, 1));
    assert_eq!(fought.units[&unit].pos, h(8, 5));
}

#[test]
fn a_unit_the_borders_grew_over_does_not_hold_up_war_until_it_moves() {
    let mut s = game(&[0, 1]);
    open_both_ways(&mut s, 0, 1);
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(8, 5));
    // A new city's first ring is claimed at the end of the turn it is founded in.
    let settler = spawn_unit(&mut s, PlayerId(1), UnitKind::Settler, h(8, 4));
    let (s, _) = step(&s, &[(1, vec![Order::FoundCity { unit: settler }])]);
    assert_eq!(s.map.get(h(8, 5)).unwrap().owner, Some(PlayerId(1)));
    assert_eq!(blocked(&s, 0, &war(1)), None);
    // It stays exempt while it stands still, across a save.
    let (s, _) = step(&s, &[]);
    let s: GameState = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(blocked(&s, 0, &war(1)), None);
    // Another tile of the same land is a tile it walked onto.
    let to = h(8, 5)
        .within(1)
        .into_iter()
        .find(|t| {
            *t != h(8, 5)
                && *t != h(8, 4)
                && s.map.get(*t).is_some_and(|t| t.owner == Some(PlayerId(1)))
        })
        .unwrap();
    let (s, _) = step(&s, &[(0, vec![walk(unit, to)])]);
    assert_eq!(s.units[&unit].pos, to);
    assert_eq!(blocked(&s, 0, &war(1)).as_deref(), Some(INSIDE));
}

#[test]
fn a_unit_with_no_way_out_can_be_disbanded_even_in_an_allied_city() {
    let mut s = game(&[0, 1]);
    hold_land(&mut s, 1, h(6, 5));
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    for tile in h(6, 5).within(1).into_iter().filter(|t| *t != h(6, 5)) {
        s.map.get_mut(tile).unwrap().terrain = Terrain::Mountains;
    }
    assert_eq!(blocked(&s, 0, &war(1)).as_deref(), Some(INSIDE));
    let (s, _) = step(&s, &[(0, vec![Order::DisbandUnit { unit }])]);
    assert_eq!(blocked(&s, 0, &war(1)), None);

    for kind in [UnitKind::Spearman, UnitKind::Settler] {
        let mut s = alliance(&rich(game(&[0, 1])), 0, 1);
        let at = h(5, 11);
        assert_eq!(s.city_at(at).unwrap().owner, PlayerId(1));
        let unit = spawn_unit(&mut s, PlayerId(0), kind, at);
        assert_eq!(units_listed(&s, 0, &betray(1)), [unit], "{kind:?}");
        let disband = Order::DisbandUnit { unit };
        assert!(validate_orders(&s, PlayerId(0), std::slice::from_ref(&disband)).is_empty());
        let (s, events) = step(&s, &[(0, vec![disband])]);
        assert!(!s.units.contains_key(&unit));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitDisbanded { unit: u, reason, .. }
            if *u == unit && reason == "Disbanded by order"))
        );
        assert_eq!(blocked(&s, 0, &betray(1)), None, "{kind:?}");
    }
}

/// The unit still stands inside when the turn starts, so the War or betrayal has to wait a turn,
/// even with the Disband ordered beside it.
#[test]
fn disbanding_the_unit_inside_lets_the_war_start_next_turn() {
    for breach in [false, true] {
        let mut s = rich(game(&[0, 1]));
        if breach {
            s = alliance(&s, 0, 1);
        }
        let declare = if breach { betray(1) } else { war(1) };
        hold_land(&mut s, 1, h(6, 5));
        let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
        let both = vec![Order::DisbandUnit { unit }, declare.clone()];
        let errors = validate_orders(&s, PlayerId(0), &both);
        assert!(
            errors.len() == 1 && errors[0].message == INSIDE,
            "{errors:?}"
        );
        let (s, _) = step(&s, &[(0, both)]);
        assert!(!s.units.contains_key(&unit) && !s.at_war(PlayerId(0), PlayerId(1)));
        assert_eq!(blocked(&s, 0, &declare), None);
        let (s, _) = step(&s, &[(0, vec![declare])]);
        assert!(s.at_war(PlayerId(0), PlayerId(1)));
    }
}

#[test]
fn land_of_a_defender_who_would_join_counts_and_an_existing_enemys_does_not() {
    let mut s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    hold_land(&mut s, 1, h(6, 5));
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    let reason = blocked(&s, 0, &war(2)).expect("1 would defend 2");
    assert!(
        reason.starts_with("You can't declare War while you have units in ")
            && reason.ends_with("would defend them"),
        "{reason}"
    );
    assert_eq!(units_listed(&s, 0, &war(2)), [unit]);

    // At War with 1 already, its land is a battlefield, not a reason to wait.
    let s = establish_war(&game(&[0, 1, 2]));
    let mut s = s;
    hold_land(&mut s, 1, h(6, 5));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    assert_eq!(blocked(&s, 0, &war(2)), None);
}

#[test]
fn a_betrayal_is_refused_from_inside_and_again_if_a_unit_walks_in_that_turn() {
    let mut s = alliance(&rich(game(&[0, 1])), 0, 1);
    hold_land(&mut s, 1, h(6, 5));
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    assert_eq!(blocked(&s, 0, &betray(1)).as_deref(), Some(INSIDE));

    s.units.get_mut(&unit).unwrap().pos = h(6, 7);
    assert_eq!(blocked(&s, 0, &betray(1)), None);
    let to = h(6, 5)
        .within(1)
        .into_iter()
        .find(|t| t.distance(h(6, 7)) == 1)
        .unwrap();
    // Walking in turns the betrayal down before any Gold, record or change to the Alliance.
    let (quiet, _) = step(&s, &[(0, vec![walk(unit, to)])]);
    let (tried, events) = step(&s, &[(0, vec![betray(1), walk(unit, to)])]);
    assert_eq!(failed(&events, 0), [INSIDE]);
    assert_eq!(rel(&tried, 0, 1).state, RelationState::Alliance);
    assert_eq!(tried.players[0].gold, quiet.players[0].gold);
    assert_eq!(rel(&tried, 0, 1), rel(&quiet, 0, 1));
    assert_eq!(betrayers(&tried), []);
    // Staying outside, the same betrayal goes through.
    let (s, _) = step(&s, &[(0, vec![betray(1)])]);
    assert!(at_war(&s, 0, 1));
    assert_eq!(betrayers(&s), [(TeamId(0), TeamId(1))]);
}

#[test]
fn a_call_to_arms_waits_for_units_inside_and_stays_open() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (mut s, _) = step(&s, &[(0, vec![war(2)])]);
    hold_land(&mut s, 2, h(6, 5));
    open_both_ways(&mut s, 1, 2);
    let call = calls_for(&s, 1).remove(0);
    let unit = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(6, 5));
    assert_eq!(
        blocked(&s, 1, &join(&call)).as_deref(),
        Some("You can't join this War while you have units in their territory")
    );
    assert_eq!(units_listed(&s, 1, &join(&call)), [unit]);
    assert_eq!(blocked(&s, 1, &decline(&call)), None);

    // Joining from outside while the unit walks in: the answer fails and the call is still there.
    s.units.get_mut(&unit).unwrap().pos = h(6, 7);
    let to = h(6, 5)
        .within(1)
        .into_iter()
        .find(|t| t.distance(h(6, 7)) == 1)
        .unwrap();
    let (s, events) = step(&s, &[(1, vec![join(&call), walk(unit, to)])]);
    assert_eq!(failed(&events, 1).len(), 1);
    assert!(!at_war(&s, 1, 2));
    assert_eq!(calls_for(&s, 1), std::slice::from_ref(&call));
    // Out again, it can join on the call's last turn.
    let mut s = s;
    s.units.get_mut(&unit).unwrap().pos = h(6, 7);
    let (s, _) = step(&s, &[(1, vec![join(&call)])]);
    assert!(at_war(&s, 1, 2));
}

/// `p`'s diplomacy, but for the comparison that weighs conquests. It repeats every known empire's
/// army strength, which is public (`PlayerPublic::army`), so a unit out of sight does move it.
fn without_public_armies(s: &GameState, p: u8) -> DiplomacyView {
    let mut d = DiplomacyView::clone(&player_view(s, PlayerId(p)).diplomacy);
    if let Some(limited) = &mut d.limited {
        limited.standings.clear();
    }
    d
}

#[test]
fn an_alliance_that_starts_a_war_waits_and_tells_the_other_side_nothing() {
    // 2 attacks 1, so an ally of 1 defends it at once.
    let mut s = rich(game(&[0, 1, 2]));
    s = step(&s, &[(2, vec![war(1)])]).0;
    hold_land(&mut s, 2, h(6, 5));
    let mut inside = s.clone();
    spawn_unit(&mut inside, PlayerId(0), UnitKind::Spearman, h(6, 5));
    let reason = blocked(&inside, 0, &ally_offer(1)).expect("it would be at War with 2");
    assert!(reason.starts_with("You can't sign this Alliance while you have units in "));

    // Acceptance checks positions at the boundary. Give 0 passage so its
    // unit really is still inside when 1 answers.
    open_both_ways(&mut s, 0, 2);
    let (offered, _) = step(&s, &[(0, vec![ally_offer(1)])]);
    let id = offered.diplomacy.as_ref().unwrap().proposals[0].id.0;
    let mut inside = offered.clone();
    spawn_unit(&mut inside, PlayerId(0), UnitKind::Spearman, h(6, 5));
    // 1 can't see the unit, and neither its choices nor their reasons give it away.
    assert_eq!(
        without_public_armies(&inside, 1),
        without_public_armies(&offered, 1)
    );
    let (after, events) = step(&inside, &[(1, vec![response(id, true)])]);
    assert_eq!(rel(&after, 0, 1).state, RelationState::Peace);
    assert!(!at_war(&after, 0, 2));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ProposalInvalidated { reason, .. }
            if reason == "This Alliance would start a War that can't begin yet"
    )));
    let (after, _) = step(&offered, &[(1, vec![response(id, true)])]);
    assert_eq!(rel(&after, 0, 1).state, RelationState::Alliance);
    assert!(at_war(&after, 0, 2));
}

#[test]
fn an_ally_defends_at_once_with_units_inside_the_attacker() {
    let mut s = alliance(&rich(game(&[0, 1, 2])), 1, 2);
    hold_land(&mut s, 0, h(6, 5));
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(6, 5));
    let (s, _) = step(&s, &[(0, vec![war(2)])]);
    assert!(at_war(&s, 0, 1), "defending an ally is not a choice");
}

#[test]
fn the_refusal_never_moves_with_what_the_player_cannot_see() {
    let mut s = game(&[0, 1, 2]);
    hold_land(&mut s, 1, h(6, 5));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    let view = |s: &GameState| without_public_armies(s, 0);
    let mut hidden = s.clone();
    spawn_unit(&mut hidden, PlayerId(1), UnitKind::Spearman, h(12, 1));
    spawn_unit(&mut hidden, PlayerId(2), UnitKind::Spearman, h(6, 1));
    assert_eq!(view(&s), view(&hidden));
}

/// A unit that walks onto land bought earlier the same turn walked in: only whoever stood there
/// when the land changed hands is let off.
#[test]
fn walking_onto_land_bought_the_same_turn_refuses_a_betrayal_and_keeps_the_gold_and_alliance() {
    let mut s = alliance(&rich(game(&[0, 1])), 0, 1);
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 8));
    let city = *s.cities.iter().find(|(_, c)| c.pos == h(5, 11)).unwrap().0;
    let to = h(5, 9);
    let buy = Order::BuyTile { city, tile: to };
    let march = walk(unit, to);
    assert!(validate_orders(&s, PlayerId(1), std::slice::from_ref(&buy)).is_empty());
    assert!(validate_orders(&s, PlayerId(0), &[betray(1), march.clone()]).is_empty());
    let (quiet, _) = step(&s, &[(0, vec![march.clone()]), (1, vec![buy.clone()])]);
    let (tried, events) = step(&s, &[(0, vec![betray(1), march]), (1, vec![buy.clone()])]);
    assert_eq!(tried.map.get(to).unwrap().owner, Some(PlayerId(1)));
    assert_eq!(tried.units[&unit].pos, to);
    assert_eq!(failed(&events, 0), [INSIDE]);
    assert_eq!(tried.players[0].gold, quiet.players[0].gold);
    assert_eq!(rel(&tried, 0, 1).state, RelationState::Alliance);
    assert_eq!(rel(&tried, 0, 1), rel(&quiet, 0, 1));
    assert_eq!(blocked(&tried, 0, &betray(1)).as_deref(), Some(INSIDE));

    // Already standing there when it is bought, the same unit holds nothing up.
    s.units.get_mut(&unit).unwrap().pos = to;
    let (next, events) = step(&s, &[(0, vec![betray(1)]), (1, vec![buy])]);
    assert_eq!(next.map.get(to).unwrap().owner, Some(PlayerId(1)));
    assert_eq!(failed(&events, 0), [""; 0]);
    assert!(at_war(&next, 0, 1));
}

#[test]
fn walking_onto_land_bought_the_same_turn_fails_an_accepted_call_too() {
    let s = alliance(&rich(game(&[0, 1, 2])), 0, 1);
    let (mut s, _) = step(&s, &[(0, vec![war(2)])]);
    open_both_ways(&mut s, 1, 2);
    let call = calls_for(&s, 1).remove(0);
    let unit = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(10, 8));
    let city = *s.cities.iter().find(|(_, c)| c.pos == h(10, 11)).unwrap().0;
    let to = h(10, 9);
    let buy = Order::BuyTile { city, tile: to };
    let (s, events) = step(
        &s,
        &[(1, vec![join(&call), walk(unit, to)]), (2, vec![buy])],
    );
    assert_eq!(s.units[&unit].pos, to);
    assert_eq!(s.map.get(to).unwrap().owner, Some(PlayerId(2)));
    assert_eq!(failed(&events, 1).len(), 1);
    assert!(!at_war(&s, 1, 2));
    assert_eq!(calls_for(&s, 1), std::slice::from_ref(&call));
}

/// Land claimed after the turn's moves catches a unit that arrived on it this turn, and walking
/// off and back again ends the exemption.
#[test]
fn land_claimed_after_a_unit_arrived_grew_over_it_until_it_leaves() {
    let mut s = game(&[0, 1]);
    open_both_ways(&mut s, 0, 1);
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(8, 6));
    let settler = spawn_unit(&mut s, PlayerId(1), UnitKind::Settler, h(8, 4));
    let found = Order::FoundCity { unit: settler };
    let (s, _) = step(&s, &[(0, vec![walk(unit, h(8, 5))]), (1, vec![found])]);
    assert_eq!(s.units[&unit].pos, h(8, 5));
    assert_eq!(s.map.get(h(8, 5)).unwrap().owner, Some(PlayerId(1)));
    assert_eq!(blocked(&s, 0, &war(1)), None);
    let (s, _) = step(&s, &[(0, vec![walk(unit, h(8, 6))])]);
    let (s, _) = step(&s, &[(0, vec![walk(unit, h(8, 5))])]);
    assert_eq!(s.units[&unit].pos, h(8, 5));
    assert_eq!(blocked(&s, 0, &war(1)).as_deref(), Some(INSIDE));
}

/// The refusal names the owner and the land of the same units, those in the target's land first.
#[test]
fn the_refusal_names_whose_units_stand_in_the_land_it_names() {
    // Players 0 and 1 share a team; 3 is allied with 2 and would defend it.
    let mut s = game(&[0, 0, 1, 2]);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(1), TeamId(2)) {
            r.state = RelationState::Alliance;
        }
    }
    hold_land(&mut s, 2, h(6, 5));
    hold_land(&mut s, 3, h(12, 5));
    let own = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(12, 5));
    let mates = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(6, 5));
    assert_eq!(
        blocked(&s, 0, &war(1)).as_deref(),
        Some("You can't declare War while your teammate has units in their territory")
    );
    assert_eq!(blocked(&s, 1, &war(1)).as_deref(), Some(INSIDE));
    assert_eq!(units_listed(&s, 0, &war(1)), [own, mates]);
    s.units.get_mut(&own).unwrap().pos = h(6, 4);
    for player in [0, 1] {
        assert_eq!(
            blocked(&s, player, &war(1)).as_deref(),
            Some("You can't declare War while you and your teammate have units in their territory")
        );
    }
    // Both in the defender's land: the same rule for the land that is named.
    s.units.get_mut(&own).unwrap().pos = h(12, 5);
    s.units.get_mut(&mates).unwrap().pos = h(12, 4);
    let reason = blocked(&s, 0, &war(1)).unwrap();
    assert!(
        reason.starts_with("You can't declare War while you and your teammate have units in ")
            && reason.ends_with("would defend them"),
        "{reason}"
    );
}

fn after_free_exit(teams: &[u8]) -> GameState {
    let mut s = alliance(&rich(game(teams)), 0, 1);
    let until = alliance_relation(&s, 0, 1)
        .security
        .as_ref()
        .unwrap()
        .protected_until;
    while s.turn + 1 < until {
        s = step(&s, &[]).0;
    }
    step(&s, &[(0, vec![leave(1)])]).0
}

fn forecast_targets(s: &GameState, seat: u8, order: Order) -> Vec<TeamId> {
    let view = player_view(s, PlayerId(seat));
    let a = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == order)
        .expect("forecast");
    assert_eq!(a.betrayal, !a.betrayed_teams.is_empty());
    a.betrayed_teams.clone()
}

#[test]
fn former_ally_window_uses_the_effective_turn_and_the_leaving_team() {
    let mut s = after_free_exit(&[0, 1, 0]);
    let exit = s.turn;
    let saved = serde_json::to_string(s.diplomacy.as_ref().unwrap()).unwrap();
    s.diplomacy = Some(serde_json::from_str(&saved).unwrap());
    for elapsed in 0..=10 {
        let marked = elapsed < 10;
        assert_eq!(
            forecast_targets(&s, 2, war(1)),
            if marked { vec![TeamId(1)] } else { vec![] }
        );
        assert!(forecast_targets(&s, 1, war(0)).is_empty());
        let (fought, _) = step(&s, &[(2, vec![war(1)]), (1, vec![war(0)])]);
        let records = &fought.diplomacy.as_ref().unwrap().betrayals;
        assert_eq!(records.len(), usize::from(marked));
        if marked {
            assert_eq!(
                (records[0].by, records[0].against, records[0].turn),
                (TeamId(0), TeamId(1), exit + elapsed)
            );
        }
        s = step(&s, &[]).0;
    }
}

/// Peace after a War leaves a truce, and the former-ally window opens no way around it.
#[test]
fn a_truce_still_forbids_war_on_a_former_ally() {
    let s = after_free_exit(&[0, 1]);
    let s = step(&s, &[(0, vec![war(1)])]).0;
    assert_eq!(s.diplomacy.as_ref().unwrap().betrayals.len(), 1);
    let s = step(&s, &[(0, vec![offer(1)])]).0;
    let id = s.diplomacy.as_ref().unwrap().proposals[0].id.0;
    let s = step(&s, &[(1, vec![response(id, true)])]).0;
    assert!(!at_war(&s, 0, 1));
    for p in [0, 1] {
        let refused = validate_orders(&s, PlayerId(p), &[war(1 - p)]);
        assert_eq!(refused.len(), 1, "{refused:?}");
    }
    assert_eq!(s.diplomacy.as_ref().unwrap().betrayals.len(), 1);
}

#[test]
fn renewed_alliance_clears_the_previous_exit_and_its_victim_is_free() {
    let s = alliance(&after_free_exit(&[0, 1]), 0, 1);
    let s = step(&s, &[(1, vec![leave(0)])]).0;
    assert_eq!(s.diplomacy.as_ref().unwrap().betrayals.len(), 1);
    assert!(forecast_targets(&s, 0, war(1)).is_empty());
    assert_eq!(forecast_targets(&s, 1, war(0)), [TeamId(0)]);
    let s = step(&s, &[(0, vec![war(1)])]).0;
    assert_eq!(s.diplomacy.as_ref().unwrap().betrayals.len(), 1);
}

#[test]
fn former_ally_call_is_voluntary_but_automatic_defence_is_not() {
    let s = alliance(&after_free_exit(&[0, 1, 2]), 0, 2);
    let defended = step(&s, &[(1, vec![war(2)])]).0;
    assert!(at_war(&defended, 0, 1));
    assert!(defended.diplomacy.as_ref().unwrap().betrayals.is_empty());
    let called = step(&s, &[(2, vec![war(1)])]).0;
    let join = response(calls_for(&called, 0)[0].id.0, true);
    assert_eq!(forecast_targets(&called, 0, join.clone()), [TeamId(1)]);
    let joined = step(&called, &[(0, vec![join])]).0;
    assert_eq!(
        joined.diplomacy.as_ref().unwrap().betrayals[0].against,
        TeamId(1)
    );
}

#[test]
fn signing_into_an_existing_war_is_a_choice_but_a_new_attack_is_not() {
    let s = after_free_exit(&[0, 1, 2]);
    let attacked = step(&s, &[(1, vec![war(2)])]).0;
    assert_eq!(forecast_targets(&attacked, 0, ally_offer(2)), [TeamId(1)]);
    for (from, to) in [(0, 2), (2, 0)] {
        let joined = alliance(&attacked, from, to);
        let b = &joined.diplomacy.as_ref().unwrap().betrayals;
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].by, b[0].against), (TeamId(0), TeamId(1)));
    }
    let proposed = step(&s, &[(0, vec![ally_offer(2)])]).0;
    let id = proposed.diplomacy.as_ref().unwrap().proposals[0].id.0;
    let defended = step(
        &proposed,
        &[(2, vec![response(id, true)]), (1, vec![war(2)])],
    )
    .0;
    assert!(at_war(&defended, 0, 1));
    assert!(defended.diplomacy.as_ref().unwrap().betrayals.is_empty());
    let s = alliance(&s, 1, 2);
    let defended = step(&s, &[(0, vec![war(2)])]).0;
    assert!(at_war(&defended, 0, 1));
    assert!(defended.diplomacy.as_ref().unwrap().betrayals.is_empty());
}

#[test]
fn an_early_exit_and_war_share_only_the_same_turn_record() {
    let s = alliance(&rich(game(&[0, 1])), 0, 1);
    let exited = step(&s, &[(0, vec![leave(1)])]).0;
    for delay in 0..=1 {
        let mut ready = exited.clone();
        if delay == 1 {
            ready = step(&ready, &[]).0;
        }
        let fought = step(&ready, &[(0, vec![war(1)])]).0;
        assert!(at_war(&fought, 0, 1));
        let records = &fought.diplomacy.as_ref().unwrap().betrayals;
        assert_eq!(records.len(), 1 + delay);
        assert_eq!(records[delay].turn, ready.turn);
        assert_eq!(records[delay].until, ready.turn + 20);
    }
}

#[test]
fn calls_use_the_turn_the_team_joins_the_war() {
    let exited = after_free_exit(&[0, 1, 2]);
    for delay in [8, 9] {
        let mut s = alliance(&exited, 0, 2);
        while s.turn < exited.turn + delay - 1 {
            s = step(&s, &[]).0;
        }
        let called = step(&s, &[(2, vec![war(1)])]).0;
        let join = response(calls_for(&called, 0)[0].id.0, true);
        let forecast = forecast_targets(&called, 0, join.clone());
        let joined = step(&called, &[(0, vec![join])]).0;
        assert!(at_war(&joined, 0, 1));
        assert_eq!(joined.turn, exited.turn + delay + 1);
        assert_eq!(forecast, if delay == 8 { vec![TeamId(1)] } else { vec![] });
        assert_eq!(
            joined.diplomacy.as_ref().unwrap().betrayals.len(),
            forecast.len()
        );
    }
}

#[test]
fn sent_alliance_offers_keep_the_warning_until_signing_is_safe() {
    let exited = after_free_exit(&[0, 1, 2]);
    let mut attacked = step(&exited, &[(1, vec![war(2)])]).0;
    for delay in [7, 8] {
        while attacked.turn < exited.turn + delay {
            attacked = step(&attacked, &[]).0;
        }
        let expected = if delay == 7 { vec![TeamId(1)] } else { vec![] };
        assert_eq!(forecast_targets(&attacked, 0, ally_offer(2)), expected);
        let sent = step(&attacked, &[(0, vec![ally_offer(2)])]).0;
        assert_eq!(forecast_targets(&sent, 0, ally_offer(2)), expected);
        let id = sent.diplomacy.as_ref().unwrap().proposals[0].id.0;
        let signed = step(&sent, &[(2, vec![response(id, true)])]).0;
        assert!(at_war(&signed, 0, 1));
        assert_eq!(signed.turn, exited.turn + delay + 2);
        assert_eq!(
            signed.diplomacy.as_ref().unwrap().betrayals.len(),
            expected.len()
        );
    }
}

// A War that units inside hold up (#4136) never started, so it betrays no former ally (#4172).

#[test]
fn a_war_on_a_former_ally_held_up_by_units_inside_is_no_betrayal() {
    let mut s = after_free_exit(&[0, 1]);
    hold_land(&mut s, 1, h(6, 5));
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 5));
    // The warning stays on the held-up choice, and the refusal says what to do first.
    assert_eq!(forecast_targets(&s, 0, war(1)), [TeamId(1)]);
    assert_eq!(blocked(&s, 0, &war(1)).as_deref(), Some(INSIDE));
    let tried = step(&s, &[(0, vec![war(1)])]).0;
    assert!(!at_war(&tried, 0, 1));
    assert_eq!(betrayers(&tried), []);
    // Trying neither restarts the ten turns nor uses them up.
    let quiet = step(&s, &[]).0;
    assert_eq!(tried.diplomacy, quiet.diplomacy);
    let mut out = tried.clone();
    out.units.get_mut(&unit).unwrap().pos = h(6, 8);
    let fought = step(&out, &[(0, vec![war(1)])]).0;
    assert!(at_war(&fought, 0, 1));
    assert_eq!(betrayers(&fought), [(TeamId(0), TeamId(1))]);
    // A unit that takes the ten turns to leave leaves a War that betrays nobody.
    assert!(tried.unit_in_open_land(&tried.units[&unit]));
    let mut late = s.clone();
    open_both_ways(&mut late, 0, 1);
    while late.turn < s.turn + 10 {
        late = step(&late, &[]).0;
    }
    assert_eq!(blocked(&late, 0, &war(1)).as_deref(), Some(INSIDE));
    late.units.get_mut(&unit).unwrap().pos = h(6, 8);
    let fought = step(&late, &[(0, vec![war(1)])]).0;
    assert!(at_war(&fought, 0, 1));
    assert_eq!(betrayers(&fought), []);
}

#[test]
fn a_call_or_alliance_against_a_former_ally_held_up_by_units_inside_is_no_betrayal() {
    // 0 left 1. Its unit walks into 1's land as it answers.
    let start = |s: &GameState| {
        let mut s = s.clone();
        hold_land(&mut s, 1, h(6, 5));
        open_both_ways(&mut s, 0, 1);
        let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(6, 7));
        let ring = h(6, 5).within(1);
        let to = ring.into_iter().find(|t| t.distance(h(6, 7)) == 1);
        (s, walk(unit, to.unwrap()))
    };
    let exited = after_free_exit(&[0, 1, 2]);
    let called = step(&alliance(&exited, 0, 2), &[(2, vec![war(1)])]).0;
    let (called, walk_in) = start(&called);
    let join = response(calls_for(&called, 0)[0].id.0, true);
    let (held, events) = step(&called, &[(0, vec![join.clone(), walk_in])]);
    assert_eq!(failed(&events, 0).len(), 1);
    assert!(!at_war(&held, 0, 1));
    assert_eq!(betrayers(&held), []);
    let joined = step(&called, &[(0, vec![join])]).0;
    assert_eq!(betrayers(&joined), [(TeamId(0), TeamId(1))]);

    // 1 attacks 2, and 2 signs an Alliance with 0 that would bring 0 into that War.
    let attacked = step(&exited, &[(1, vec![war(2)])]).0;
    let offered = step(&attacked, &[(0, vec![ally_offer(2)])]).0;
    let id = offered.diplomacy.as_ref().unwrap().proposals[0].id.0;
    let (offered, walk_in) = start(&offered);
    let sign = vec![response(id, true)];
    let held = step(&offered, &[(2, sign.clone()), (0, vec![walk_in])]).0;
    assert_eq!(rel(&held, 0, 2).state, RelationState::Peace);
    assert!(!at_war(&held, 0, 1));
    assert_eq!(betrayers(&held), []);
    let signed = step(&offered, &[(2, sign)]).0;
    assert_eq!(betrayers(&signed), [(TeamId(0), TeamId(1))]);
}

#[test]
fn border_growth_does_not_block_war_during_the_forced_walk() {
    let mut s = game(&[0, 1, 2]);
    let at = h(6, 5);
    for tile in at.within(3) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(1));
    }
    for i in 0..s.map.len() {
        s.player_mut(PlayerId(0)).explored.set(i);
    }
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, at);
    s.diplomacy.as_mut().unwrap().grown_over.insert(unit, at);
    let (n, _) = step(&s, &[]);
    let to = n.units[&unit].pos;
    assert_ne!(to, at);
    assert_eq!(
        n.diplomacy.as_ref().unwrap().grown_over.get(&unit),
        Some(&to)
    );
    assert!(blocked(&n, 0, &war(1)).is_none());
    s.map.get_mut(to).unwrap().owner = Some(PlayerId(2));
    let (n, _) = step(&s, &[(0, vec![walk(unit, to)])]);
    assert_eq!(n.units[&unit].pos, to);
    assert!(!n.diplomacy.as_ref().unwrap().grown_over.contains_key(&unit));
    assert!(blocked(&n, 0, &war(2)).is_some());
}
