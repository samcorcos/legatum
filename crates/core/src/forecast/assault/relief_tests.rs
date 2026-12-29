use super::*;
use crate::rules::test_support::{city, game, hex, resolve_units, unit};
use crate::view::{player_view, tests::P0};
use crate::{Order, visibility};
use UnitKind::*;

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
