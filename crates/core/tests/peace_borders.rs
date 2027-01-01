//! Peace closes foreign borders to every unit kind unless a separate rule opens them.
//! War, Alliance and Open Borders open passage.
use legatum_core::diplomacy::RelationState;
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);
const THEM: PlayerId = PlayerId(1);

fn h(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

/// Two teams at Peace on a 12x8 plain; `THEM` owns columns 4 and 5.
fn world(mine: Faction) -> GameState {
    let mut setup = GameSetup::all_ai(5);
    setup.width = 12;
    setup.height = 8;
    setup.players.truncate(2);
    setup.players[0].faction = mine;
    setup.players[1].faction = Faction::India;
    setup.players[1].team = TeamId(1);
    let mut s = blank_game(&setup, Map::new(12, 8, Terrain::Grassland));
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    for r in 0..8 {
        for c in 4..=5 {
            s.map.get_mut(h(c, r)).unwrap().owner = Some(THEM);
        }
    }
    // A corner city keeps each team alive (no cities = eliminated).
    for (p, at) in [(ME, h(0, 7)), (THEM, h(11, 7))] {
        let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    s
}

fn set_relation(s: &mut GameState, state: RelationState) {
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = state;
    }
}

const ALL: [UnitKind; 37] = UnitKind::ALL;

#[test]
fn mongols_units_cannot_cross_at_peace() {
    let s = world(Faction::Mongols);
    for kind in ALL {
        assert!(!s.passage_allowed(ME, kind, Some(THEM)), "{kind:?}");
        // Own land and unowned land stay open to everyone.
        assert!(s.passage_allowed(ME, kind, Some(ME)));
        assert!(s.passage_allowed(ME, kind, None));
    }
}

#[test]
fn no_faction_has_open_peace_borders_by_default() {
    for faction in Faction::ALL {
        let s = world(faction);
        for kind in ALL {
            assert!(
                !s.passage_allowed(ME, kind, Some(THEM)),
                "{faction:?} {kind:?}"
            );
        }
    }
}

#[test]
fn war_and_alliance_open_every_unit_kind() {
    for state in [RelationState::War, RelationState::Alliance] {
        let mut s = world(Faction::Mongols);
        set_relation(&mut s, state);
        for kind in ALL {
            assert!(
                s.passage_allowed(ME, kind, Some(THEM)),
                "{state:?} {kind:?}"
            );
            assert!(
                s.passage_allowed(THEM, kind, Some(ME)),
                "{state:?} {kind:?}"
            );
        }
    }
}

#[test]
fn the_player_view_agrees_with_the_engine() {
    for faction in [Faction::Mongols, Faction::Byzantium, Faction::Celts] {
        for state in [
            RelationState::Peace,
            RelationState::War,
            RelationState::Alliance,
        ] {
            let mut s = world(faction);
            set_relation(&mut s, state);
            let v = player_view(&s, ME);
            for kind in ALL {
                for owner in [None, Some(ME), Some(THEM)] {
                    assert_eq!(
                        v.passage_allowed(ME, kind, owner),
                        s.passage_allowed(ME, kind, owner),
                        "{faction:?} {state:?} {kind:?} {owner:?}"
                    );
                    assert_eq!(
                        v.entry_table(ME, kind).can_enter(&v, owner),
                        s.passage_allowed(ME, kind, owner)
                    );
                }
            }
        }
    }
}

fn move_order(unit: UnitId, to: Hex) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(ME, vec![Order::MoveUnit { unit, to }])])
}

#[test]
fn mongols_spearmen_scouts_and_settlers_cannot_cross_at_peace() {
    let mut s = world(Faction::Mongols);
    for (kind, row) in [
        (UnitKind::Spearman, 2),
        (UnitKind::Scout, 4),
        (UnitKind::Settler, 6),
    ] {
        let unit = spawn_unit(&mut s, ME, kind, h(3, row));
        let errors = rules::validate_orders(
            &s,
            ME,
            &[Order::MoveUnit {
                unit,
                to: h(4, row),
            }],
        );
        assert!(!errors.is_empty(), "{kind:?}");
        let (next, _) = resolve_turn(&s, &move_order(unit, h(5, row)));
        assert_ne!(
            next.map.get(next.units[&unit].pos).unwrap().owner,
            Some(THEM)
        );
    }
}

#[test]
fn a_spearman_ordered_across_the_border_by_a_stale_client_never_enters() {
    let mut s = world(Faction::Mongols);
    let spearman = spawn_unit(&mut s, ME, UnitKind::Spearman, h(3, 2));
    let (next, _) = resolve_turn(&s, &move_order(spearman, h(5, 2)));
    let at = next.units[&spearman].pos;
    assert_ne!(
        next.map.get(at).unwrap().owner,
        Some(THEM),
        "stood at {at:?}"
    );
}

#[test]
fn the_same_spearman_crosses_once_at_war() {
    let mut s = world(Faction::Mongols);
    set_relation(&mut s, RelationState::War);
    let spearman = spawn_unit(&mut s, ME, UnitKind::Spearman, h(3, 2));
    assert!(
        rules::validate_orders(
            &s,
            ME,
            &[Order::MoveUnit {
                unit: spearman,
                to: h(5, 2)
            }]
        )
        .is_empty()
    );
}

#[test]
fn mongols_keeps_its_extra_move() {
    let plain = data::unit_stats_for(Faction::Celts, UnitKind::Pikeman).moves;
    let glass = data::unit_stats_for(Faction::Mongols, UnitKind::Pikeman).moves;
    assert_eq!(glass, plain + 1);
}

/// `world(Sparta)` with THEM turned into a Mongols empire that owns a city at (11, 1).
/// Its two border columns (4 and 5) stay owned by it.
fn hall_world() -> (GameState, CityId) {
    let mut s = world(Faction::Sparta);
    s.players[1].faction = Faction::Mongols;
    let settler = spawn_unit(&mut s, THEM, UnitKind::Settler, h(11, 1));
    let city = rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    for r in 0..8 {
        for c in 4..=5 {
            s.map.get_mut(h(c, r)).unwrap().owner = Some(THEM);
        }
    }
    (s, city)
}

#[test]
fn the_station_does_not_open_a_border() {
    let (mut s, city) = hall_world();
    let spearman = spawn_unit(&mut s, ME, UnitKind::Spearman, h(3, 2));
    let go = |s: &GameState| {
        rules::validate_orders(
            s,
            ME,
            &[Order::MoveUnit {
                unit: spearman,
                to: h(5, 2),
            }],
        )
    };
    assert!(!go(&s).is_empty(), "closed before the Station exists");
    s.cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::YamRelayStation);
    s.player_mut(THEM).hall_city = Some(city);
    assert!(!go(&s).is_empty());
    let (next, _) = resolve_turn(&s, &move_order(spearman, h(5, 2)));
    assert_ne!(
        next.map.get(next.units[&spearman].pos).unwrap().owner,
        Some(THEM)
    );
    // The public view agrees with the engine for every kind.
    let v = player_view(&s, ME);
    assert_eq!(v.courier_halls.len(), 1);
    for kind in ALL {
        assert_eq!(
            v.entry_table(ME, kind).can_enter(&v, Some(THEM)),
            s.passage_allowed(ME, kind, Some(THEM)),
            "{kind:?}"
        );
    }
}

#[test]
fn sparta_leaves_mongol_land_at_peace_in_as_many_turns_as_the_walk_needs() {
    let (mut s, city) = hall_world();
    s.cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::YamRelayStation);
    s.player_mut(THEM).hall_city = Some(city);
    let at = h(6, 4);
    for row in 0..8 {
        for col in 2..=11 {
            s.map.get_mut(h(col, row)).unwrap().owner = Some(THEM);
        }
    }
    for i in 0..s.map.len() {
        s.player_mut(ME).explored.set(i);
    }
    let id = spawn_unit(&mut s, ME, UnitKind::Spearman, at);
    let mut remaining: i32 = 5;
    while remaining > 0 {
        let start = s.units[&id].pos;
        let v = player_view(&s, ME);
        let unit = v.units.iter().find(|u| u.id == id).unwrap();
        let moves = v.next_turn_moves(unit, start);
        let path = unit.exit_path.as_ref().unwrap();
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        let end = next.units[&id].pos;
        assert_eq!(Some(&end), path.last());
        assert_eq!(
            start.distance(end),
            remaining.min(moves),
            "from {start:?} along {path:?}, {remaining} to go"
        );
        remaining = (remaining - moves).max(0);
        assert_eq!(next.unit_in_open_land(&next.units[&id]), remaining == 0);
        s = next;
    }
}

#[test]
fn an_embarked_unit_leaves_and_cancels_an_old_route() {
    let mut s = world(Faction::Sparta);
    let at = h(4, 3);
    s.player_mut(ME).techs.insert(TechId::Sailing);
    s.map.get_mut(at).unwrap().terrain = Terrain::Coast;
    let id = spawn_unit(&mut s, ME, UnitKind::Spearman, at);
    let u = s.units.get_mut(&id).unwrap();
    u.goto = Some(h(5, 3));
    u.path = vec![h(5, 3)];
    u.path_stop_on_block = true;
    let (next, _) = resolve_turn(&s, &BTreeMap::new());
    assert!(next.unit_in_open_land(&next.units[&id]));
    assert_eq!(next.units[&id].goto, None);
}

#[test]
fn neither_the_exit_preview_nor_a_refusal_probes_fog() {
    let mut s = world(Faction::Sparta);
    let at = h(5, 4);
    let id = spawn_unit(&mut s, ME, UnitKind::Spearman, at);
    let preview = |s: &GameState| {
        let view = player_view(s, ME);
        let path = view
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap()
            .exit_path
            .clone();
        (
            path,
            rules::validate_orders(s, ME, &[Order::SkipUnit { unit: id }]),
            rules::validate_orders(
                s,
                ME,
                &[Order::MoveUnit {
                    unit: id,
                    to: h(10, 4),
                }],
            ),
        )
    };
    let before = preview(&s);
    let hidden = h(10, 4);
    s.map.get_mut(hidden).unwrap().owner = Some(THEM);
    spawn_unit(&mut s, THEM, UnitKind::Archer, hidden);
    assert_eq!(preview(&s), before);
    assert!(
        player_view(&s, THEM)
            .units
            .iter()
            .all(|u| u.owner == THEM || u.exit_path.is_none())
    );
}

#[test]
fn no_movement_budget_means_wait_and_barbarians_never_need_an_exit() {
    let mut s = world(Faction::Sparta);
    let id = spawn_unit(&mut s, ME, UnitKind::Spearman, h(4, 3));
    let mut v = player_view(&s, ME);
    v.units.iter_mut().find(|u| u.id == id).unwrap().max_moves = 0;
    assert!(rules::movement::exit_plans(&v)[&id].path.is_empty());
    v.units.iter_mut().find(|u| u.id == id).unwrap().owner = PlayerId::BARBARIAN;
    assert!(!rules::movement::exit_plans(&v).contains_key(&id));
}

fn corridor() -> GameState {
    let mut s = world(Faction::Sparta);
    for i in 0..s.map.len() {
        s.player_mut(ME).explored.set(i);
    }
    for r in [2, 4] {
        for c in 2..=10 {
            s.map.get_mut(h(c, r)).unwrap().terrain = Terrain::Mountains;
        }
    }
    s.map.get_mut(h(10, 3)).unwrap().terrain = Terrain::Mountains;
    for c in 4..=9 {
        s.map.get_mut(h(c, 3)).unwrap().owner = Some(THEM);
    }
    s
}

#[test]
fn a_friend_opening_the_only_exit_does_not_change_stay_orders() {
    let mut s = corridor();
    let exit = h(3, 3);
    s.map.get_mut(exit).unwrap().terrain = Terrain::Hills;
    let unit = spawn_unit(&mut s, ME, UnitKind::Spearman, h(4, 3));
    let friend = spawn_unit(&mut s, ME, UnitKind::Spearman, exit);
    let leave = Order::MoveUnit {
        unit: friend,
        to: h(2, 3),
    };
    let view = player_view(&s, ME);
    let rear = view.units.iter().find(|u| u.id == unit).unwrap();
    assert_eq!(rear.exit_path.as_deref(), Some([].as_slice()));
    for stay in [
        Order::SkipUnit { unit },
        Order::SleepUnit {
            unit,
            until_healed: false,
        },
        Order::SleepUnit {
            unit,
            until_healed: true,
        },
        Order::SetAutoFire {
            unit,
            enabled: true,
            target: None,
        },
    ] {
        let alone = validate_orders(&s, ME, std::slice::from_ref(&stay));
        assert_eq!(alone.len(), 1);
        assert!(alone[0].message.contains("Move closer"));
        let mut orders = [stay, leave.clone()];
        for i in 0..2 {
            let errors = validate_orders(&s, ME, &orders);
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].index, i);
            assert_eq!(errors[0].message, alone[0].message);
            orders.reverse();
        }
    }

    // Without an order it waits at the blocked exit, then walks out next turn.
    let waiting = resolve_turn(&s, &BTreeMap::from([(ME, vec![leave.clone()])])).0;
    assert_eq!(waiting.units[&unit].pos, h(4, 3));
    let next = resolve_turn(&waiting, &BTreeMap::new()).0;
    assert_eq!(next.units[&unit].pos, exit);

    // An explicit move can follow the friend in either order this turn.
    let mut orders = vec![Order::MoveUnit { unit, to: exit }, leave];
    for _ in 0..2 {
        assert!(validate_orders(&s, ME, &orders).is_empty());
        let next = resolve_turn(&s, &BTreeMap::from([(ME, orders.clone())])).0;
        assert_eq!(next.units[&unit].pos, exit);
        orders.reverse();
    }
}

#[test]
fn a_column_keeps_marching_past_the_border_on_one_set_of_orders() {
    for terrain in [Terrain::Grassland, Terrain::Hills] {
        let mut s = corridor();
        for c in 0..=9 {
            s.map.get_mut(h(c, 3)).unwrap().terrain = terrain;
        }
        let ids = [4, 5, 6].map(|c| spawn_unit(&mut s, ME, UnitKind::Spearman, h(c, 3)));
        let home = [h(0, 3), h(0, 4), h(0, 5)];
        let orders = ids
            .into_iter()
            .zip(home)
            .map(|(unit, to)| Order::MoveUnit { unit, to })
            .collect::<Vec<_>>();
        assert!(validate_orders(&s, ME, &orders).is_empty());
        let mut first = BTreeMap::from([(ME, orders)]);
        for _ in 0..7 {
            s = resolve_turn(&s, &first).0;
            first.clear();
            let view = player_view(&s, ME);
            for (id, to) in ids.into_iter().zip(home) {
                let u = &s.units[&id];
                if u.pos != to {
                    assert_eq!(u.goto, Some(to), "{terrain:?} unit {id:?} turn {}", s.turn);
                }
                if !s.unit_in_open_land(u) {
                    let rear = view.units.iter().find(|u| u.id == id).unwrap();
                    assert!(!rear.exit_path.as_ref().unwrap().is_empty());
                    // Ordering just the follower also has to work.
                    let next = h(u.pos.to_offset().0 - 1, 3);
                    assert!(
                        validate_orders(&s, ME, &[Order::MoveUnit { unit: id, to: next }])
                            .is_empty()
                    );
                }
            }
        }
        assert_eq!(ids.map(|id| s.units[&id].pos), home);
    }
}

#[test]
fn a_column_follows_friends_out_with_and_without_orders() {
    let mut s = corridor();
    // Allocate ids rear first so planning in unit order fails.
    let ids = [7, 6, 5].map(|c| spawn_unit(&mut s, ME, UnitKind::Spearman, h(c, 3)));
    for targets in [vec![5, 4, 3], vec![6, 5, 3], vec![6], vec![]] {
        let orders = ids
            .into_iter()
            .zip(targets)
            .map(|(unit, c)| Order::MoveUnit { unit, to: h(c, 3) })
            .collect::<Vec<_>>();
        assert_eq!(validate_orders(&s, ME, &orders), vec![]);
        let (n, _) = resolve_turn(&s, &BTreeMap::from([(ME, orders)]));
        for id in ids {
            assert!(
                n.units[&id].pos.to_offset().0 < s.units[&id].pos.to_offset().0,
                "{id:?}"
            );
        }
    }
}

#[test]
fn a_valid_exit_route_continues_across_turns() {
    let mut s = world(Faction::Sparta);
    for i in 0..s.map.len() {
        s.player_mut(ME).explored.set(i);
    }
    for c in 2..=10 {
        for r in 0..8 {
            s.map.get_mut(h(c, r)).unwrap().owner = Some(THEM);
        }
    }
    let unit = spawn_unit(&mut s, ME, UnitKind::Spearman, h(6, 4));
    let to = h(1, 4);
    for order in [
        Order::MoveUnit { unit, to },
        Order::MoveUnitPath {
            unit,
            to,
            stop_on_block: true,
            path: (1..6).rev().map(|c| h(c, 4)).collect(),
        },
    ] {
        assert_eq!(
            validate_orders(&s, ME, std::slice::from_ref(&order)),
            vec![]
        );
        let (n, _) = resolve_turn(&s, &BTreeMap::from([(ME, vec![order])]));
        assert_eq!(n.units[&unit].goto, Some(to));
        assert!(!n.units[&unit].needs_orders);
        let (next, _) = resolve_turn(&n, &BTreeMap::new());
        assert!(next.units[&unit].pos.distance(to) < n.units[&unit].pos.distance(to));
    }
}

#[test]
fn a_boxed_guard_waits_until_the_city_owner_declares_war() {
    let mut s = world(Faction::Sparta);
    let at = h(7, 4);
    let set = spawn_unit(&mut s, THEM, UnitKind::Settler, at);
    rules::cities::found_city(&mut s, set, &mut vec![]).unwrap();
    let id = spawn_unit(&mut s, ME, UnitKind::Spearman, at);
    for n in at.neighbors() {
        spawn_unit(&mut s, THEM, UnitKind::Spearman, n);
    }
    s.turn = 50;
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s.units[&id].pos, at);
    let orders = vec![Order::DeclareWar {
        against: TeamId(0),
        breach: false,
    }];
    let (n, events) = resolve_turn(&s, &BTreeMap::from([(THEM, orders)]));
    assert!(n.at_war(ME, THEM));
    assert!(events.iter().any(
        |e| matches!(e,Event::GuardLeft{unit,why:events::GuardExit::WarBegan,..} if *unit==id)
    ));
}

#[test]
fn a_scout_prefers_a_known_exit_to_a_nearer_unexplored_border() {
    let mut s = world(Faction::Sparta);
    for r in 0..8 {
        for c in 0..12 {
            let at = h(c, r);
            if c >= 2 {
                s.map.get_mut(at).unwrap().owner = Some(THEM);
            }
            if c <= 8 {
                let i = s.map.index(at).unwrap();
                s.player_mut(ME).explored.set(i);
            }
        }
    }
    let unit = spawn_unit(&mut s, ME, UnitKind::Scout, h(6, 4));
    let view = player_view(&s, ME);
    let exit = view
        .units
        .iter()
        .find(|u| u.id == unit)
        .unwrap()
        .exit_path
        .as_ref()
        .unwrap();
    assert!(exit.last().unwrap().to_offset().0 < 6);
    assert!(!validate_orders(&s, ME, &[Order::MoveUnit { unit, to: h(7, 4) }]).is_empty());
    let (n, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(n.units[&unit].pos, *exit.last().unwrap());
}
