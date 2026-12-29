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
