use super::*;
use crate::rules::test_support::{city, game, hex, resolve_units, unit};
use crate::view::{player_view, tests::P0};
use crate::{Order, visibility};
use UnitKind::*;

#[test]
fn round_two_contact_includes_only_explicitly_forecast_support() {
    let mut s = game(&[0, 1]);
    let to = hex(5, 4);
    let c = city(&mut s, 1, to, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let guard = unit(&mut s, 1, Spearman, to);
    let helper = unit(&mut s, 1, Spearman, to.neighbor(2));
    let attacker = unit(&mut s, 0, Pikeman, hex(3, 4));
    visibility::update_explored(&mut s);
    let view = player_view(&s, P0);
    let movement = AssaultMovement {
        routes: vec![AssaultRoute {
            unit: attacker,
            path: vec![hex(4, 4), to],
        }],
        departing: vec![attacker],
    };
    let ordinary = forecast_city_assault_with_movement(
        &view,
        attacker,
        to,
        AttackMode::Melee,
        &[],
        Some(&movement),
    )
    .unwrap();
    assert!(ordinary.supporters.is_empty());
    let named =
        forecast_city_assault_supported(&view, attacker, to, AttackMode::Melee, &[], &[helper])
            .unwrap();
    assert_eq!(named.supporters[0].unit, helper);
    assert!(named.reply > ordinary.reply);

    let step = |unit| Order::MoveUnit { unit, to };
    for (prediction, defence) in [(ordinary, vec![]), (named, vec![step(helper)])] {
        let orders = [(P0, vec![step(attacker)]), (PlayerId(1), defence)].into();
        let (next, _) = resolve_units(&s, &orders);
        assert_eq!(next.units[&attacker].pos, hex(4, 4));
        assert_eq!(prediction.reply, 100 - next.units[&attacker].hp);
        assert_eq!(prediction.garrison.unwrap().hp_after, next.units[&guard].hp);
        assert_eq!(
            prediction.supporters.first().map_or(100, |u| u.hp_after),
            next.units[&helper].hp
        );
    }
}

#[test]
fn entering_guards_share_melee_hits_like_resolution() {
    for (hp, attacks) in [
        (
            [70, 87],
            &[(Spearman, 100), (Horseman, 100), (Pikeman, 100)][..],
        ),
        ([87, 87], &[(Spearman, 100), (Horseman, 100)][..]),
        ([56, 99], &[(Horseman, 98)][..]),
    ] {
        for kinds in [
            [Spearman, Pikeman],
            [Pikeman, Spearman],
            [Spearman; 2],
            [Pikeman; 2],
        ] {
            let mut s = game(&[0, 1]);
            s.players[1].faction = Faction::Byzantium;
            s.setup.players[1].faction = Faction::Byzantium;
            city(&mut s, 0, hex(2, 4), 2);
            let to = hex(5, 4);
            let c = city(&mut s, 1, to, 5);
            let target = s.cities.get_mut(&c).unwrap();
            target.hp = 0;
            target
                .buildings
                .extend([BuildingKind::Walls, BuildingKind::WallsOfConstantinople]);
            target.walls_level = 1;
            let guards = [0, 1].map(|i| {
                let id = unit(&mut s, 1, kinds[i], to.neighbor(i));
                s.units.get_mut(&id).unwrap().hp = hp[i];
                id
            });
            let queue: Vec<_> = attacks
                .iter()
                .enumerate()
                .map(|(i, &(kind, hp))| {
                    let id = unit(&mut s, 0, kind, to.neighbor(3 + i));
                    s.units.get_mut(&id).unwrap().hp = hp;
                    AlongsideAttack {
                        unit: id,
                        mode: AttackMode::Melee,
                    }
                })
                .collect();
            visibility::update_explored(&mut s);
            let view = player_view(&s, P0);
            let orders = queue
                .iter()
                .map(|a| Order::MoveUnit { unit: a.unit, to })
                .collect();
            let relief = guards.map(|unit| Order::MoveUnit { unit, to }).to_vec();
            let (next, _) = resolve_units(&s, &[(P0, orders), (PlayerId(1), relief)].into());
            let expected = guards.map(|id| next.units[&id].hp);
            for a in &queue {
                let f = forecast_city_assault_supported(&view, a.unit, to, a.mode, &queue, &guards)
                    .unwrap();
                let actual =
                    guards.map(|id| f.supporters.iter().find(|u| u.unit == id).unwrap().hp_after);
                let case = format!("{kinds:?} {hp:?} selected {:?}", a.unit);
                assert_eq!(actual, expected, "{case}");
                assert_eq!(f.walls_hp_after, 1000, "{case}");
                assert_eq!(f.capture_chance, 0, "{case}");
                assert_eq!(
                    f.reply.min(s.units[&a.unit].hp),
                    s.units[&a.unit].hp - next.units.get(&a.unit).map_or(0, |u| u.hp),
                    "{case}"
                );
            }
        }
    }
}

#[test]
fn standing_city_relief_matches_movement() {
    let wave = &[(Spearman, 65), (Horseman, 30), (Phalangite, 16)][..];
    for (hp, guard, relief, attacks) in [
        (80, None, &[(Spearman, 100)][..], &[(Spearman, 100)][..]),
        (28, None, &[(Musketman, 100), (Knight, 7)], &[(Tank, 100)]),
        (
            14,
            None,
            &[(Spearman, 15)],
            &[(Knight, 96), (Horseman, 87), (Pikeman, 18)],
        ),
        (1, None, &[(Spearman, 73), (Rifleman, 81)], wave),
        (1, None, &[(Rifleman, 81), (Spearman, 73)], wave),
        (1, None, &[(Spearman, 73); 2], wave),
        (1, None, &[(Spearman, 5), (Rifleman, 8)], wave),
        (1, Some(81), &[(Spearman, 73)], wave),
        // Splitting later hits by direct garrison damage left the supporter at 1 HP
        // and incorrectly prevented capture. Neither defender has experience.
        (1, Some(9), &[(Spearman, 56)], wave),
    ] {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(2, 4), 2);
        let to = hex(5, 4);
        let c = city(&mut s, 1, to, 5);
        s.cities.get_mut(&c).unwrap().hp = hp;
        let mut spawn = |owner, kind, pos, hp| {
            let id = unit(&mut s, owner, kind, pos);
            s.units.get_mut(&id).unwrap().hp = hp;
            id
        };
        let g = guard.map(|hp| spawn(1, Rifleman, to, hp));
        let helpers: Vec<_> = relief
            .iter()
            .enumerate()
            .map(|(i, &(k, h))| spawn(1, k, to.neighbor(i), h))
            .collect();
        let queue: Vec<_> = attacks
            .iter()
            .enumerate()
            .map(|(i, &(k, h))| AlongsideAttack {
                unit: spawn(0, k, to.neighbor(3 + i), h),
                mode: AttackMode::Melee,
            })
            .collect();
        visibility::update_explored(&mut s);
        let view = player_view(&s, P0);
        let step = |unit| Order::MoveUnit { unit, to };
        let orders = queue.iter().map(|a| step(a.unit)).collect();
        let moves = helpers.iter().copied().map(step).collect();
        let (next, _) = resolve_units(&s, &[(P0, orders), (PlayerId(1), moves)].into());
        let after = |id| next.units.get(&id).map_or(0, |u| u.hp);
        if guard == Some(9) {
            assert_eq!(next.cities[&c].owner, P0);
        }
        for a in &queue {
            let f = forecast_city_assault_supported(&view, a.unit, to, a.mode, &queue, &helpers)
                .unwrap();
            let case = format!(
                "city {hp}, guard {guard:?}, relief {relief:?}, selected {:?}",
                a.unit
            );
            assert_eq!(
                f.capture_chance,
                if next.cities[&c].owner == P0 { 100 } else { 0 },
                "{case}"
            );
            assert_eq!(f.garrison.map(|u| u.hp_after), g.map(after), "{case}");
            assert_eq!(f.supporters.len(), helpers.len());
            for (u, &id) in f.supporters.iter().zip(&helpers) {
                assert_eq!((u.unit, u.hp_after), (id, after(id)), "{case}");
            }
            assert_eq!(
                f.reply.min(s.units[&a.unit].hp),
                s.units[&a.unit].hp - after(a.unit),
                "{case}"
            );
        }
    }
}

#[test]
fn relief_forecast_cannot_see_level_up_healing() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(2, 4), 2);
    let to = hex(5, 4);
    let c = city(&mut s, 1, to, 5);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let guard = unit(&mut s, 1, Rifleman, to.neighbor(0));
    s.units.get_mut(&guard).unwrap().hp = 65;
    let attacker = unit(&mut s, 0, Spearman, to.neighbor(3));
    visibility::update_explored(&mut s);
    let orders = [
        (P0, vec![Order::MoveUnit { unit: attacker, to }]),
        (PlayerId(1), vec![Order::MoveUnit { unit: guard, to }]),
    ]
    .into();
    for (xp, actual) in [(0, 50), (15, 70)] {
        s.units.get_mut(&guard).unwrap().xp = xp;
        let view = player_view(&s, P0);
        assert_eq!(view.units.iter().find(|u| u.id == guard).unwrap().xp, None);
        let f =
            forecast_city_assault_supported(&view, attacker, to, AttackMode::Melee, &[], &[guard])
                .unwrap();
        assert_eq!(f.supporters[0].hp_after, 50);
        assert_eq!(resolve_units(&s, &orders).0.units[&guard].hp, actual);
    }
}

#[test]
fn shots_and_incoming_support_match_the_turn() {
    // At zero HP the Archer holds its shot for the incoming guard only if the
    // city started empty. Even a 4 HP garrison takes the entire volley instead.
    for city_hp in [0, 1, 25, 100] {
        for guard_hp in [None, Some(4), Some(65)] {
            for relief_hp in [12, 45, 100] {
                for melee in [false, true] {
                    let mut s = game(&[0, 1]);
                    let to = hex(5, 4);
                    let c = city(&mut s, 1, to, 3);
                    s.cities.get_mut(&c).unwrap().hp = city_hp;
                    let guard = guard_hp.map(|hp| {
                        let id = unit(&mut s, 1, Spearman, to);
                        s.units.get_mut(&id).unwrap().hp = hp;
                        id
                    });
                    let helper = unit(&mut s, 1, Spearman, to.neighbor(0));
                    s.units.get_mut(&helper).unwrap().hp = relief_hp;
                    let archer = unit(&mut s, 0, Archer, to.neighbor(2));
                    let mut queue = vec![AlongsideAttack {
                        unit: archer,
                        mode: AttackMode::Ranged,
                    }];
                    let mut orders = vec![Order::RangedAttack {
                        unit: archer,
                        target: to,
                    }];
                    if melee {
                        let spear = unit(&mut s, 0, Spearman, to.neighbor(3));
                        queue.push(AlongsideAttack {
                            unit: spear,
                            mode: AttackMode::Melee,
                        });
                        orders.push(Order::MoveUnit { unit: spear, to });
                    }
                    visibility::update_explored(&mut s);
                    let view = player_view(&s, P0);
                    let (next, _) = resolve_units(
                        &s,
                        &[
                            (P0, orders),
                            (PlayerId(1), vec![Order::MoveUnit { unit: helper, to }]),
                        ]
                        .into(),
                    );
                    // An idle defender can heal after combat. Compare its HP before
                    // that rest, since no hit reached it during the assault.
                    let after = |id| {
                        next.units
                            .get(&id)
                            .map_or(0, |u| if u.acted { u.hp } else { s.units[&id].hp })
                    };
                    let captured = next.cities[&c].owner == P0;
                    if city_hp == 0 && relief_hp == 45 && melee {
                        match guard_hp {
                            None => assert_eq!((after(helper), captured), (0, true)),
                            Some(4) => assert_eq!((after(helper), captured), (8, false)),
                            _ => {}
                        }
                    }
                    for a in &queue {
                        let f = forecast_city_assault_supported(
                            &view,
                            a.unit,
                            to,
                            a.mode,
                            &queue,
                            &[helper],
                        )
                        .unwrap();
                        let case = format!(
                            "city {city_hp}, guard {guard_hp:?}, helper {relief_hp}, melee {melee}, selected {:?}",
                            a.unit
                        );
                        assert_eq!(f.supporters[0].hp_after, after(helper), "{case}");
                        assert_eq!(f.garrison.map(|u| u.hp_after), guard.map(after), "{case}");
                        assert_eq!(f.capture_chance, if captured { 100 } else { 0 }, "{case}");
                        assert_eq!(f.reply.min(100), 100 - after(a.unit), "{case}");
                    }
                }
            }
        }
    }
}
