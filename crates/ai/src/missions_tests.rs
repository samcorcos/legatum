use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
use crate::plan::PlanKind;
use legatum_core::missions::MissionCity;
use legatum_core::{AiDifficulty, CityId, Faction, TeamId, TechId, UnitClass, UnitId};
use std::collections::BTreeMap;

// Select real tree entries by deed, so reordering or renaming a chapter does not break the test.
fn fixture(test: fn(Deed) -> bool) -> PlayerView {
    let (f, s) = Faction::ALL
        .into_iter()
        .find_map(|f| {
            Slot::all()
                .find(|s| s.mission(f).deeds.iter().copied().any(test))
                .map(|s| (f, s))
        })
        .unwrap();
    let mut v = ViewBuilder::new(18, 10)
        .faction(f)
        .known_techs(&TechId::ALL)
        .gold(3000)
        .city_with_detail(1, ME, off(3, 3), 5)
        .city(2, ENEMY, off(15, 3), 4)
        .unit(1, ME, UnitKind::Archer, off(3, 3))
        .unit(2, ME, UnitKind::Spearman, off(6, 3))
        .build();
    v.players[0].faction_goal_done = false;
    v.diplomacy.legacy = false;
    v.diplomacy.deals = true;
    v.diplomacy.met = vec![TeamId(2)];
    v.missions.push(MissionView {
        targets: Vec::new(),
        demand: None,
        travellers: Default::default(),
        gifts_back: Default::default(),
        player: ME,
        chapter: s.chapter,
        route: s.route,
        status: Status::Active,
        blocker: None,
        city: Some(CityId(1)),
        city_name: None,
        since: Some(12),
        prize_given: false,
        prize_use: None,
        muster: None,
        deeds: s
            .mission(f)
            .deeds
            .iter()
            .map(|&d| DeedProgress {
                have: if test(d) { 0 } else { 1 },
                need: 1,
                done: !test(d),
                now: None,
                saved: None,
                total: None,
            })
            .collect(),
        stand_in: None,
        next: None,
        cities: vec![],
    });
    v
}

/// A `Take` mission under way that names the enemy city 2.
fn naming(terms: fn(Terms) -> bool, taken: Option<u32>) -> PlayerView {
    let (f, s) = Faction::ALL
        .into_iter()
        .find_map(|f| {
            let fits = |d: &Deed| matches!(d, Deed::Take { cities: 1, terms: t, .. } if terms(*t));
            Slot::all()
                .find(|s| s.mission(f).deeds.iter().any(fits))
                .map(|s| (f, s))
        })
        .expect("a mission with these terms");
    let mut v = fixture(|d| matches!(d, Deed::Take { .. }));
    v.players[0].faction = f;
    let m = &mut v.missions[0];
    (m.chapter, m.route) = (s.chapter, s.route);
    m.deeds = s
        .mission(f)
        .deeds
        .iter()
        .map(|_| DeedProgress {
            have: 0,
            need: 1,
            done: false,
            now: None,
            saved: None,
            total: None,
        })
        .collect();
    m.targets = vec![missions::TargetView {
        city: CityId(2),
        name: "Kiev".into(),
        owner: ENEMY,
        own: false,
        stand_in: false,
        way: Some(missions::Way {
            cost: 8,
            water: 0,
            through: Vec::new(),
        }),
        taken,
        captor: None,
        ringed: false,
        done: false,
    }];
    v
}

fn normal(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v, 42);
    p.difficulty = AiDifficulty::Normal;
    p
}

fn build(v: &PlayerView) -> Option<Item> {
    let mut p = normal(v);
    p.mission_production();
    p.orders.iter().find_map(|o| {
        if let Order::SetProduction { item, .. } = o {
            Some(*item)
        } else {
            None
        }
    })
}

#[test]
fn choose_one_city_only_and_ignore_the_disabled_tree() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    let m = &mut v.missions[0];
    m.status = Status::Available;
    m.city = None;
    m.cities.push(MissionCity {
        targets: Vec::new(),
        wonders: Vec::new(),
        next: None,
        city: CityId(1),
        blocker: None,
        deeds: m.deeds.clone(),
    });
    let mut p = normal(&v);
    p.choose_missions();
    assert!(matches!(
        p.orders.as_slice(),
        [Order::PursueMission {
            city: Some(CityId(1)),
            ..
        }]
    ));
    v.missions.clear();
    assert!(!normal(&v).plays_missions());
}

#[test]
fn completed_route_releases_its_city_for_the_cheapest_remaining_work() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    let mut other = v.cities.iter().find(|c| c.id == CityId(1)).unwrap().clone();
    other.id = CityId(3);
    other.pos = off(8, 3);
    v.cities.push(other);
    let mut scored = v.missions[0].clone();
    scored.route = scored.route % missions::ROUTES + 1;
    scored.status = Status::Scored;
    scored.city = Some(CityId(3));
    v.missions.push(scored);
    let m = &mut v.missions[0];
    m.status = Status::Available;
    m.city = None;
    for city in [CityId(1), CityId(3)] {
        let mut deeds = m.deeds.clone();
        for p in deeds.iter_mut().filter(|p| !p.done) {
            p.need = 10;
            p.have = if city == CityId(3) { 9 } else { 0 };
        }
        m.cities.push(MissionCity {
            targets: Vec::new(),
            wonders: Vec::new(),
            next: None,
            city,
            blocker: None,
            deeds,
        });
    }
    let mut p = normal(&v);
    p.choose_missions();
    assert!(matches!(
        p.orders.as_slice(),
        [Order::PursueMission {
            city: Some(CityId(3)),
            ..
        }]
    ));
}

#[test]
fn projects_buildings_growth_roads_and_walls_follow_the_city_quote() {
    let v = fixture(|d| matches!(d, Deed::Work(IndustryProject::Science, _)));
    assert_eq!(
        build(&v),
        Some(Item::Project {
            project: IndustryProject::Science
        })
    );
    let v = fixture(|d| matches!(d, Deed::Build(B::Workshop)));
    assert_eq!(build(&v), Some(building(B::Workshop)));
    let v = fixture(|d| matches!(d, Deed::Grow(_)));
    assert!(matches!(
        build(&v),
        Some(
            Item::Project {
                project: IndustryProject::Food
            } | Item::Building {
                building: B::Granary
            }
        )
    ));
    let mut v = fixture(|d| matches!(d, Deed::Road));
    // No capital in range: Roadworks would join nothing.
    v.cities[0].is_capital = false;
    assert_eq!(build(&v), None);
    let mut capital = v.cities[0].clone();
    capital.id = CityId(3);
    capital.is_capital = true;
    capital.pos = off(8, 3);
    v.cities.push(capital);
    assert_eq!(build(&v), Some(building(B::Roadworks)));
    let mut v = fixture(|d| matches!(d, Deed::Fortify(1)));
    assert_eq!(build(&v), Some(building(B::Walls)));
    v.cities[0].walls_level = 1;
    v.cities[0].walls_hp = 50;
    v.cities[0].walls_max_hp = 100;
    assert_eq!(build(&v), Some(building(B::Walls)));
    v.cities[0].walls = true;
    assert_eq!(build(&v), Some(building(B::UpgradeWalls)));
    v.cities[0].hp = 1;
    assert_eq!(build(&v), None);
}

#[test]
fn improvement_must_be_the_right_kind() {
    for kind in [ImprovementKind::Farm, ImprovementKind::Mine] {
        let v = if kind == ImprovementKind::Farm {
            fixture(|d| matches!(d, Deed::Improve(ImprovementKind::Farm, _)))
        } else {
            fixture(|d| matches!(d, Deed::Improve(ImprovementKind::Mine, _)))
        };
        let mut v = v;
        let detail = v.cities[0].detail.as_mut().unwrap();
        let mut option = detail.options[0].clone();
        option.item = Item::Improvement {
            improvement: kind,
            tile: off(3, 4),
        };
        detail.options.push(option.clone());
        assert_eq!(build(&v), Some(option.item));
    }
}

#[test]
fn muster_trains_what_is_missing_and_lets_the_units_leave() {
    let mut v = fixture(|d| {
        matches!(
            d,
            Deed::Muster {
                class: UnitClass::Melee,
                ..
            }
        )
    });
    assert!(
        matches!(build(&v),Some(Item::Unit{unit}) if data::unit_class(unit)==Some(UnitClass::Melee))
    );
    let mut late = v.clone();
    late.players.iter_mut().find(|p| p.id == ME).unwrap().era = 9;
    late.cities[0]
        .detail
        .as_mut()
        .unwrap()
        .options
        .retain(|o| !matches!(o.item, Item::Unit { unit } if data::unit_era_tier(unit) >= 8));
    assert_eq!(build(&late), None, "obsolete options cannot advance Muster");
    // The units need not stay: nobody is called back to the city.
    let mut p = normal(&v);
    p.mission_troops(&[&v.units[0], &v.units[1]], &[]);
    assert!(p.orders.is_empty());
    for d in &mut v.missions[0].deeds {
        (d.have, d.done) = (d.need, true);
    }
    assert_eq!(build(&v), None);
}

#[test]
fn garrison_home_defence_and_veterans_draw_defenders() {
    for test in [
        (|d| matches!(d, Deed::Garrison { .. })) as fn(Deed) -> bool,
        |d| {
            matches!(
                d,
                Deed::Rout {
                    place: Place::Home,
                    ..
                }
            )
        },
        |d| matches!(d, Deed::Veterans { .. }),
    ] {
        let mut v = fixture(test);
        v.units[1].level = 4;
        let mut p = normal(&v);
        p.mission_troops(&[&v.units[1]], &[]);
        assert!(
            p.orders
                .iter()
                .any(|o| matches!(o,Order::MoveUnit{to,..} if to.distance(v.cities[0].pos)<=1))
        );
    }
}

/// Our city 9 beside the mission's city 1, and the soldiers in `at` instead of the fixture's.
fn two_cities(test: fn(Deed) -> bool, at: &[Hex]) -> PlayerView {
    let mut v = fixture(test);
    let (mut city, soldier) = (v.cities[0].clone(), v.units[1].clone());
    (city.id, city.pos) = (CityId(9), off(7, 3));
    v.cities.push(city);
    v.units = (at.iter().zip(10..))
        .map(|(&pos, id)| {
            let mut u = soldier.clone();
            (u.id, u.pos) = (UnitId(id), pos);
            u
        })
        .collect();
    v
}

/// The soldiers that may leave and those posted, when `city` faces `percent` of one's strength.
fn soldiers(v: &PlayerView, city: u32, percent: i32) -> (Vec<u32>, Vec<u32>) {
    let mut p = normal(v);
    let own = crate::analysis::defense_power(v, &v.units[0]);
    for i in 0..p.ctx.own_cities.len() {
        p.ctx.threat[i] = i32::from(p.ctx.own_cities[i].id == CityId(city)) * own * percent / 100;
    }
    let army: Vec<_> = v.units.iter().collect();
    let (spare, posted) = p.mission_soldiers(&army);
    let ids = |us: Vec<&UnitView>| us.iter().map(|u| u.id.0).collect();
    (ids(spare), ids(posted))
}

/// A threatened city keeps the soldier it needs, whether that soldier already stands beside it or
/// is one step away. Otherwise a mission calls it off and the city calls it back, turn after turn.
#[test]
fn a_soldier_a_city_needs_is_not_spare_on_either_side_of_the_walk() {
    let garrison = |d| matches!(d, Deed::Garrison { .. });
    for pos in [off(6, 3), off(5, 3), off(4, 3)] {
        let (spare, _) = soldiers(&two_cities(garrison, &[pos]), 9, 50);
        assert!(spare.is_empty(), "needed at {pos:?}");
        let (spare, _) = soldiers(&two_cities(garrison, &[pos, off(7, 3)]), 9, 50);
        assert_eq!(spare, [10], "another soldier holds it, {pos:?}");
    }
}

#[test]
fn two_soldiers_do_not_both_leave_on_the_others_account() {
    let garrison = |d| matches!(d, Deed::Garrison { .. });
    let v = two_cities(garrison, &[off(6, 3), off(7, 3), off(8, 3)]);
    assert_eq!(soldiers(&v, 9, 80), (vec![10, 11], vec![12]));
    assert_eq!(soldiers(&v, 9, 180), (vec![10], vec![11, 12]));
    assert_eq!(soldiers(&v, 9, 0), (vec![10, 11, 12], vec![]));
    // Nobody is pinned to a city that falls even with them: the defence decides.
    assert_eq!(soldiers(&v, 9, 400), (vec![], vec![]));
}

/// The guard of a threatened mission city serves that mission, and no other mission takes it.
#[test]
fn a_needed_guard_serves_only_the_mission_where_it_stands() {
    let v = two_cities(|d| matches!(d, Deed::Garrison { .. }), &[off(4, 3)]);
    assert_eq!(soldiers(&v, 1, 50), (vec![], vec![10]));
    let moved = |city| {
        let mut v = v.clone();
        v.missions[0].city = Some(CityId(city));
        let mut p = normal(&v);
        p.mission_troops(&[], &[&v.units[0]]);
        (p.has_acted(UnitId(10)), p.orders)
    };
    let (held, orders) = moved(1);
    assert!(held, "on guard for the mission here");
    assert!(
        !orders
            .iter()
            .any(|o| matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. }))
    );
    assert_eq!(
        moved(9),
        (false, vec![]),
        "not fetched by the mission elsewhere"
    );
}

#[test]
fn veterans_deed_releases_defenders_once_done() {
    let mut v = fixture(|d| matches!(d, Deed::Veterans { .. }));
    v.units[1].level = 4;
    for d in &mut v.missions[0].deeds {
        d.have = d.need;
        d.done = true;
    }
    let mut p = normal(&v);
    p.mission_troops(&[&v.units[1]], &[]);
    assert!(
        !p.orders
            .iter()
            .any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == v.units[1].id))
    );
}

#[test]
fn abroad_sends_a_unit_into_an_open_border() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { .. }));
    let target = off(8, 3);
    let i = v.index(target).unwrap();
    v.tiles[i].owner = Some(ENEMY);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    let mut p = normal(&v);
    assert!(p.wants_friends());
    p.send_abroad();
    assert!(p.orders.contains(&Order::MoveUnit {
        unit: UnitId(2),
        to: target
    }));
}

/// The AI's Scout goes before a soldier, and the city's only defender never goes.
#[test]
fn abroad_prefers_a_scout_and_leaves_a_threatened_city_its_defender() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { .. }));
    let i = v.index(off(8, 3)).unwrap();
    v.tiles[i].owner = Some(ENEMY);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    let sent = |v: &PlayerView| {
        let mut p = normal(v);
        p.send_abroad();
        p.allocation
            .protected_units
            .iter()
            .copied()
            .collect::<Vec<_>>()
    };
    let mut scouted = v.clone();
    let mut scout = v.units[1].clone();
    (scout.id, scout.kind) = (UnitId(77), UnitKind::Scout);
    scout.pos = v.cities[0].pos.neighbors()[3];
    scouted.units.push(scout);
    assert_eq!(sent(&scouted), [UnitId(77)]);
    let mut p = normal(&v);
    p.ctx.threat.fill(500);
    assert!(p.last_defender(&v.units[0]));
}

/// A soldier locked in a captured city cannot go, so the next one does.
#[test]
fn abroad_passes_over_a_locked_garrison() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { .. }));
    let i = v.index(off(8, 3)).unwrap();
    v.tiles[i].owner = Some(ENEMY);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    let mut locked = v.units[1].clone();
    (locked.id, locked.pos, locked.occupation_lock) = (UnitId(9), off(7, 3), Some(ENEMY));
    v.units.push(locked);
    let mut p = normal(&v);
    p.send_abroad();
    assert!(!p.has_acted(UnitId(9)));
    assert!(p.has_acted(UnitId(2)));
}

/// Of two soldiers at a threatened city, a mission that wants two units takes only one.
#[test]
fn abroad_for_two_units_leaves_one_defender() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { units: 2, .. }));
    for h in [off(8, 3), off(8, 4)] {
        let i = v.index(h).unwrap();
        v.tiles[i].owner = Some(ENEMY);
    }
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    let home = v.cities[0].pos;
    v.units[1].pos = home.neighbors()[0];
    let gone = |threat: i32| {
        let mut p = normal(&v);
        p.ctx.threat.fill(threat);
        p.send_abroad();
        p.orders
            .iter()
            .filter(|o| matches!(o, Order::MoveUnit { to, .. } if to.distance(home) > 1))
            .count()
    };
    assert_eq!((gone(0), gone(500)), (2, 1));
}

/// The defence passes neither hold a unit back from its journey nor call it home.
#[test]
fn abroad_orders_outlast_the_defence() {
    for arrived in [false, true] {
        let mut v = fixture(|d| matches!(d, Deed::Abroad { units: 1, .. }));
        let home = v.cities[0].pos;
        let partner = if arrived {
            home.neighbors()[0]
        } else {
            off(8, 3)
        };
        let i = v.index(partner).unwrap();
        v.tiles[i].owner = Some(ENEMY);
        v.diplomacy.open_borders.push((v.team, TeamId(2)));
        v.units.remove(if arrived { 0 } else { 1 });
        v.units[0].pos = if arrived { partner } else { home };
        let id = v.units[0].id;
        let mut p = normal(&v);
        p.send_abroad();
        let order = |p: &Planner| {
            let of = |o: &&Order| legatum_core::rules::units::order_unit(o) == Some(id);
            p.orders.iter().find(of).cloned()
        };
        let before = order(&p);
        assert_eq!(matches!(before, Some(Order::MoveUnit { .. })), !arrived);
        p.replace_supported_order(id, Order::MoveUnit { unit: id, to: home });
        p.supported_defence_orders();
        assert_eq!(order(&p), before);
    }
}

#[test]
fn peace_partners_gifts_and_savings() {
    assert!(normal(&fixture(|d| matches!(d, Deed::Peace(_)))).mission_peace());
    assert!(normal(&fixture(|d| matches!(d, Deed::Friends(_)))).wants_friends());
    let v = fixture(|d| matches!(d, Deed::Gift(_)));
    let mut p = normal(&v);
    assert_eq!(
        p.plan_coalition_gift(&[]),
        Some(Order::GiveGold {
            to: ENEMY,
            amount: 1
        })
    );
    let v = fixture(|d| matches!(d, Deed::Treasury(_)));
    let mut p = normal(&v);
    p.choose_missions();
    assert_eq!(p.mission_savings, v.economy.gold);
    assert_eq!(p.allocation.gold_floor, v.economy.gold);
}

#[test]
fn great_deed_requires_the_active_slot() {
    let mut v = fixture(|d| d == Deed::GreatDeed);
    assert!(normal(&v).goal_pending());
    assert!(great_deed_finishes(&v));
    v.missions[0].status = Status::Scored;
    assert!(!normal(&v).goal_pending());
    assert!(!great_deed_finishes(&v));
}

#[test]
fn conquest_and_denial_price_only_visible_targets() {
    let mut v = naming(|t| t == Terms::Taken, None);
    assert!(normal(&v).conquest_victory_value(&v.cities[1]) > 0);
    let m = &mut v.missions[0];
    m.player = ENEMY;
    m.status = Status::Scored;
    m.chapter = 4;
    m.city = None;
    assert_eq!(normal(&v).held_points(&v.cities[1]), 0);
    v.missions[0].city = Some(CityId(2));
    assert_eq!(normal(&v).held_points(&v.cities[1]), 1);
    assert_eq!(normal(&v).capture_goal_swing(&v.cities[1]).1, 1);
    v.missions[0].chapter = 2;
    assert_eq!(normal(&v).held_points(&v.cities[1]), 0);
}

#[test]
fn distant_and_frontier_settlements_follow_explored_land() {
    let mut v = fixture(|d| matches!(d, Deed::Found(_)));
    let site = off(10, 3);
    assert!(fits(&v, site, Site::Distant(6)));
    assert!(!fits(&v, site, Site::Frontier(3)));
    let i = v.index(off(13, 3)).unwrap();
    v.tiles[i].owner = Some(ENEMY);
    assert!(fits(&v, site, Site::Frontier(3)));
}

/// An empire that lost its capital measures from the city that counts as one, as the rules do.
#[test]
fn an_empire_without_a_capital_still_plans_its_missions() {
    let mut v = fixture(|d| matches!(d, Deed::Road));
    v.cities[0].is_capital = false;
    let site = off(10, 3);
    for first in [Some(ME), None] {
        v.cities[0].original_capital_of = first;
        assert!(fits(&v, site, Site::Distant(6)));
        assert!(!fits(&v, site, Site::Distant(8)));
    }
    let mut host = v.cities[0].clone();
    (host.id, host.pos, host.population) = (CityId(3), off(8, 3), 2);
    v.cities.push(host);
    let p = normal(&v);
    let host = p.ctx.own_cities.iter().find(|c| c.id == CityId(3)).unwrap();
    assert!(p.road_hubs(host, Deed::Road).is_some());
}

#[test]
fn raid_makes_even_a_full_health_farm_pillage_worthwhile() {
    let mut v = fixture(|d| matches!(d, Deed::Raid(_)));
    v.units[1].pillage = Some(legatum_core::view::PillagePreview {
        improvement: ImprovementKind::Farm,
        heal: 0,
        gold: 0,
        food: None,
    });
    let mut p = normal(&v);
    p.pillage_standing(&[&v.units[1]]);
    assert!(p.orders.contains(&Order::Pillage { unit: UnitId(2) }));
    let mut full = normal(&v);
    full.plan_military();
    assert!(full.orders.contains(&Order::Pillage { unit: UnitId(2) }));
    v.missions.clear();
    let mut p = normal(&v);
    p.pillage_standing(&[&v.units[1]]);
    assert!(p.orders.is_empty());
}

#[test]
fn the_only_frontier_city_is_left_for_the_branch_that_needs_it() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    let mut second = v.cities[0].clone();
    second.id = CityId(3);
    second.pos = off(8, 3);
    second.is_capital = false;
    v.cities.push(second);
    let mut other = v.missions[0].clone();
    other.chapter = 1;
    other.route = other.route % missions::ROUTES + 1;
    other.deeds = slot(&other)
        .mission(v.faction_of(ME))
        .deeds
        .iter()
        .map(|_| DeedProgress {
            have: 1,
            need: 1,
            done: true,
            now: None,
            saved: None,
            total: None,
        })
        .collect();
    v.missions.push(other);
    for (i, m) in v.missions.iter_mut().enumerate() {
        m.status = Status::Available;
        m.city = None;
        for id in [1, 3] {
            m.cities.push(MissionCity {
                targets: Vec::new(),
                wonders: Vec::new(),
                next: None,
                city: CityId(id),
                blocker: (id == 3 && i == 1).then(|| "wrong site".into()),
                deeds: m.deeds.clone(),
            });
        }
    }
    let mut p = normal(&v);
    p.choose_missions();
    assert_eq!(p.orders.len(), 2);
    for (m, id) in v.missions.iter().zip([3, 1]) {
        assert!(p.orders.contains(&Order::PursueMission {
            target: None,
            route: m.route,
            chapter: m.chapter,
            city: Some(CityId(id))
        }));
    }
}

#[test]
fn moves_a_doomed_project_to_a_safe_host() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    let mut second = v.cities[0].clone();
    second.id = CityId(3);
    second.pos = off(10, 3);
    second.is_capital = false;
    v.cities.push(second);
    v.cities[0].hp = 1;
    v.diplomacy.legacy = true;
    v.units[0].owner = ENEMY;
    v.units[0].pos = off(4, 3);
    let m = &mut v.missions[0];
    m.cities.push(MissionCity {
        targets: Vec::new(),
        wonders: Vec::new(),
        next: None,
        city: CityId(3),
        blocker: None,
        deeds: m.deeds.clone(),
    });
    let mut p = normal(&v);
    p.choose_missions();
    assert!(matches!(
        p.orders.as_slice(),
        [Order::PursueMission {
            city: Some(CityId(3)),
            ..
        }]
    ));
}

#[test]
fn raid_ignores_bare_deposits_and_water_and_prices_only_a_weaker_enemy() {
    let mut v = fixture(|d| matches!(d, Deed::Raid(_)));
    v.diplomacy.legacy = true;
    let farm = off(13, 3);
    for (x, kind) in [
        (7, None),
        (8, Some(ImprovementKind::FishingBoats)),
        (13, Some(ImprovementKind::Farm)),
    ] {
        let i = v.index(off(x, 3)).unwrap();
        let tile = &mut v.tiles[i];
        tile.owner = Some(ENEMY);
        tile.resource = Some(legatum_core::Resource::Iron);
        tile.improvement = kind.map(|kind| legatum_core::view::TileImprovement {
            kind,
            upgraded: false,
            railways: false,
            pillaged: false,
            fertilizer_food: 0,
        });
    }
    crate::fixture::set_armies(&mut v, &[(ME, 200), (ENEMY, 100)]);
    let mut p = normal(&v);
    p.raid_enemy_resources(&[&v.units[1]]);
    assert!(
        p.orders.contains(&Order::MoveUnit {
            unit: UnitId(2),
            to: farm
        }),
        "{:?}",
        p.orders
    );
    assert!(p.raid_value(&v.cities[1]) > 0);
    crate::fixture::set_army(&mut v, ENEMY, 400);
    assert_eq!(normal(&v).raid_value(&v.cities[1]), 0);
}

#[test]
fn battles_abroad_favour_a_campaign_against_a_weaker_side_only() {
    fn abroad(d: Deed) -> bool {
        matches!(
            d,
            Deed::Rout {
                place: Place::Anywhere | Place::TheirLand,
                ..
            } | Deed::Encamp { .. }
        )
    }
    let mut v = fixture(abroad);
    v.diplomacy.legacy = true;
    crate::fixture::set_armies(&mut v, &[(ME, 200), (ENEMY, 100)]);
    assert!(normal(&v).field_battle_value(&v.cities[1]) > 0);
    crate::fixture::set_army(&mut v, ENEMY, 400);
    assert_eq!(normal(&v).field_battle_value(&v.cities[1]), 0);

    // Defending at home is no reason to march.
    let mut v = fixture(|d| {
        matches!(
            d,
            Deed::Rout {
                place: Place::Home,
                ..
            }
        )
    });
    v.diplomacy.legacy = true;
    crate::fixture::set_armies(&mut v, &[(ME, 200), (ENEMY, 100)]);
    assert_eq!(normal(&v).field_battle_value(&v.cities[1]), 0);
}

#[test]
fn egypt_grows_on_its_own_project() {
    let mut v = fixture(|d| matches!(d, Deed::Grow(_)));
    v.players[0].faction = Faction::Egypt;
    let s = Slot::all()
        .find(|s| {
            let deeds = s.mission(Faction::Egypt).deeds;
            deeds.iter().any(|d| matches!(d, Deed::Grow(_)))
        })
        .unwrap();
    (v.missions[0].chapter, v.missions[0].route) = (s.chapter, s.route);
    v.missions[0].deeds = s
        .mission(Faction::Egypt)
        .deeds
        .iter()
        .map(|d| DeedProgress {
            have: 0,
            need: 1,
            done: !matches!(d, Deed::Grow(_)),
            now: None,
            saved: None,
            total: None,
        })
        .collect();
    let detail = v.cities[0].detail.as_mut().unwrap();
    detail.buildings.push(B::Granary);
    let mut grow = detail
        .options
        .iter()
        .find(|o| matches!(o.item, Item::Project { .. }))
        .unwrap()
        .clone();
    grow.item = Item::Project {
        project: IndustryProject::Grow,
    };
    detail.options.push(grow.clone());
    assert_eq!(build(&v), Some(grow.item));
}

#[test]
fn abroad_keeps_arrivals_until_the_counter_finishes() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { .. }));
    let i = v.index(v.units[1].pos).unwrap();
    v.tiles[i].owner = Some(ENEMY);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    let mut p = normal(&v);
    p.send_abroad();
    assert!(p.has_acted(UnitId(2)));
    assert!(!p.orders.iter().any(|o| matches!(o, Order::MoveUnit { .. })));
    for d in &mut v.missions[0].deeds {
        d.done = true;
    }
    let mut p = normal(&v);
    p.send_abroad();
    assert!(!p.has_acted(UnitId(2)));
}

// Every city can begin a mission of the first Age that has none of these deeds.
fn offer(v: &mut PlayerView, chapter: u8, route: u8, have: i32) {
    let deeds: Vec<DeedProgress> = Slot::new(chapter, route)
        .unwrap()
        .mission(v.faction_of(ME))
        .deeds
        .iter()
        .map(|_| DeedProgress {
            have,
            need: 10,
            done: have >= 10,
            now: None,
            saved: None,
            total: None,
        })
        .collect();
    let mut m = v.missions[0].clone();
    m.chapter = chapter;
    m.route = route;
    m.status = Status::Available;
    m.city = None;
    m.since = None;
    m.deeds = vec![];
    m.cities = v
        .cities
        .iter()
        .filter(|c| c.owner == ME)
        .map(|c| MissionCity {
            targets: Vec::new(),
            wonders: Vec::new(),
            next: None,
            city: c.id,
            blocker: None,
            deeds: deeds.clone(),
        })
        .collect();
    v.missions.push(m);
}

#[test]
fn at_most_two_under_way_and_one_in_each_city() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    for id in [3, 4] {
        let mut c = v.cities[0].clone();
        c.id = CityId(id);
        c.pos = off(4 + id as i32, 6);
        v.cities.push(c);
    }
    // One is under way: only one more may begin, and not in its city.
    v.missions[0].status = Status::Active;
    let taken = v.missions[0].city;
    let mine = slot(&v.missions[0]);
    for s in Slot::all().filter(|s| *s != mine).take(4) {
        offer(&mut v, s.chapter, s.route, 9);
    }
    for m in v.missions.iter_mut().skip(1) {
        m.cities[0].blocker = Some("Already has a mission".into());
        m.cities[0].deeds.clear();
    }
    let mut p = normal(&v);
    p.choose_missions();
    let begun: Vec<_> = p
        .orders
        .iter()
        .filter_map(|o| match o {
            Order::PursueMission { city: Some(c), .. } => Some(*c),
            _ => None,
        })
        .collect();
    assert_eq!(begun.len(), 1, "{:?}", p.orders);
    assert!(Some(begun[0]) != taken);
}

#[test]
fn the_first_of_a_pair_is_worth_more_than_a_leftover() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    v.missions.clear();
    let first = Slot::new(3, 1).unwrap();
    let leftover = Slot::new(2, 2).unwrap();
    let mut done = MissionView {
        targets: Vec::new(),
        demand: None,
        travellers: Default::default(),
        gifts_back: Default::default(),
        player: ME,
        chapter: 2,
        route: 1,
        status: Status::Scored,
        blocker: None,
        city: None,
        city_name: None,
        since: None,
        prize_given: true,
        prize_use: None,
        muster: None,
        deeds: vec![],
        stand_in: None,
        next: None,
        cities: vec![],
    };
    v.missions.push(done.clone());
    let p = normal(&v);
    assert!(p.mission_value(first, 20, &[]) > p.mission_value(leftover, 20, &[]));
    // Its other half under way takes that extra away, and the last Age opens nothing.
    let other = Slot::new(3, 2).unwrap();
    assert_eq!(
        p.mission_value(first, 20, &[other]),
        p.mission_value(leftover, 20, &[])
    );
    let last = Slot::new(missions::CHAPTERS, 1).unwrap();
    assert_eq!(
        p.mission_value(last, 20, &[]),
        p.mission_value(leftover, 20, &[])
    );
    assert_eq!(
        p.mission_value(first, 0, &[]),
        p.mission_value(first, 1, &[])
    );
    done.status = Status::Lost;
    v.missions = vec![done];
    v.turn_limit = Some(v.turn + 5);
    assert_eq!(normal(&v).mission_value(first, 20, &[]), 0);
}

#[test]
fn a_stalled_mission_yields_only_when_something_else_can_be_done() {
    let mut v = fixture(|d| matches!(d, Deed::Raid(_)));
    let stops = |v: &PlayerView| {
        let mut p = normal(v);
        p.choose_missions();
        p.orders
            .iter()
            .any(|o| matches!(o, Order::PursueMission { city: None, .. }))
    };
    v.turn = 60;
    assert!(!stops(&v));
    let grows = Slot::all()
        .find(|s| {
            let m = s.mission(v.faction_of(ME));
            m.deeds.iter().all(|d| matches!(d, Deed::Grow(_)))
        })
        .unwrap_or(Slot::new(1, 1).unwrap());
    offer(&mut v, grows.chapter, grows.route, 0);
    assert!(stops(&v));
    v.turn = 20;
    assert!(!stops(&v));
}

/// A wonder's mission with every supporting building up.
fn wonder_host() -> PlayerView {
    let mut v = fixture(|d| matches!(d, Deed::Wonder(_)));
    v.turn = 90;
    let city = &mut v.cities[0];
    city.population = 12;
    let detail = city.detail.as_mut().unwrap();
    for b in [
        B::Library,
        B::Market,
        B::Bank,
        B::Workshop,
        B::Forge,
        B::Factory,
    ] {
        if !detail.buildings.contains(&b) {
            detail.buildings.push(b);
        }
    }
    v
}

/// The mission's wonder open on several tiles. Each site is its tile, the Food it costs and the
/// Production already there; `active` is the site being built, else `spare` is unassigned.
fn wonder_sites(sites: &[(Hex, i32, i32)], active: Option<usize>, spare: i32) -> (PlayerView, B) {
    let mut v = wonder_host();
    let detail = v.cities[0].detail.as_mut().unwrap();
    let mut option = detail.options[0].clone();
    (option.turns, option.cost) = (12, 400);
    for building in data::GREAT_WORKS {
        for (i, &(tile, food, work)) in sites.iter().enumerate() {
            option.item = Item::Wonder { building, tile };
            option.wonder = Some(legatum_core::view::WonderPreview {
                tile,
                lost: legatum_core::Yields::new(food, 0, 0, 0),
            });
            option.production_stored = work + spare;
            option.production_banked = if active == Some(i) { 0 } else { work };
            detail.options.push(option.clone());
        }
    }
    let building = normal(&v).work_plan().unwrap().building;
    let detail = v.cities[0].detail.as_mut().unwrap();
    detail.producing = active.map(|i| Item::Wonder {
        building,
        tile: sites[i].0,
    });
    detail.production_stored = active.map_or(spare, |i| sites[i].2);
    (v, building)
}

fn wonder_tile(sites: &[(Hex, i32, i32)], active: Option<usize>, spare: i32) -> Hex {
    let (v, building) = wonder_sites(sites, active, spare);
    let wish = normal(&v).mission_wish(0, &v.cities[0]);
    let Some(Item::Wonder { building: b, tile }) = wish else {
        panic!("the wonder comes first: {wish:?}");
    };
    assert_eq!(b, building);
    tile
}

#[test]
fn a_half_built_wonder_stays_on_its_tile() {
    let (a, b, c) = (off(3, 4), off(2, 3), off(4, 3));
    // Under way, or banked while the city builds something else.
    assert_eq!(wonder_tile(&[(a, 9, 101), (b, 0, 0)], Some(0), 0), a);
    assert_eq!(wonder_tile(&[(a, 9, 101), (b, 0, 0)], None, 30), a);
    // The most work wins, active or banked.
    assert_eq!(
        wonder_tile(&[(a, 0, 26), (b, 9, 101), (c, 3, 52)], Some(0), 0),
        b
    );
    assert_eq!(wonder_tile(&[(a, 9, 101), (b, 0, 52)], Some(0), 0), a);
    // Equal work: the one being built, so the work is not split.
    assert_eq!(wonder_tile(&[(a, 9, 101), (b, 0, 101)], Some(0), 0), a);
    assert_eq!(wonder_tile(&[(a, 9, 101), (b, 0, 101)], None, 0), b);
    // No work yet: unassigned Production belongs to no tile, so the cheapest tile wins.
    assert_eq!(wonder_tile(&[(a, 9, 0), (b, 0, 0)], None, 50), b);
    assert_eq!(wonder_tile(&[(a, 9, 0), (b, 0, 0)], Some(0), 0), b);
}

fn orders(v: &PlayerView) -> Vec<Order> {
    use crate::Brain;
    let faction = v.players[0].faction;
    crate::ScriptedBrain::with_difficulty(faction, 7, ME, AiDifficulty::Normal).orders(v)
}

fn moves_build(orders: &[Order]) -> Option<Item> {
    orders.iter().find_map(|o| match o {
        Order::SetProduction { city, item } if city.0 == 1 => Some(*item),
        _ => None,
    })
}

#[test]
fn the_last_point_does_not_move_a_begun_wonder() {
    let (begun, free) = (off(3, 4), off(2, 3));
    // Little work against none, and a tie close to the end.
    for (here, there, turns) in [(4, 0, 20), (350, 350, 3)] {
        let (mut v, _) = wonder_sites(&[(free, 0, there), (begun, 9, here)], Some(1), 0);
        let detail = v.cities[0].detail.as_mut().unwrap();
        for o in &mut detail.options {
            if matches!(o.item, Item::Wonder { .. }) {
                o.turns = turns;
            }
        }
        detail.turns_to_complete = Some(turns);
        v.standings = vec![legatum_core::view::TeamStanding {
            team: v.team,
            members: vec![ME],
            vp: 19,
            target: 20,
            victory_hold: None,
            fought: true,
        }]
        .into();
        assert!(normal(&v).pursuing_victory());
        let orders = orders(&v);
        assert_eq!(moves_build(&orders), None, "{orders:?}");
    }
}

#[test]
fn a_troop_paused_for_gold_gives_way_to_the_begun_wonder() {
    let (begun, free) = (off(3, 4), off(2, 3));
    let (mut v, building) = wonder_sites(&[(free, 0, 0), (begun, 9, 4)], None, 0);
    let troop = Item::Unit {
        unit: UnitKind::Spearman,
    };
    (v.economy.gold, v.economy.gold_per_turn.total) = (5, -3);
    let detail = v.cities[0].detail.as_mut().unwrap();
    (detail.producing, detail.turns_to_complete) = (Some(troop), Some(2));
    (detail.options).retain(|o| {
        o.item == troop || matches!(o.item, Item::Wonder { building: b, .. } if b == building)
    });
    let orders = orders(&v);
    let wonder = Item::Wonder {
        building,
        tile: begun,
    };
    assert_eq!(moves_build(&orders), Some(wonder), "{orders:?}");
}

#[test]
fn a_nearly_done_wonder_gives_way_only_to_its_own_better_tile() {
    let (a, b) = (off(3, 4), off(2, 3));
    let (mut v, building) = wonder_sites(&[(a, 0, 350), (b, 9, 390)], Some(0), 0);
    let detail = v.cities[0].detail.as_mut().unwrap();
    detail.turns_to_complete = Some(3);
    for o in &mut detail.options {
        if let Item::Wonder { tile, .. } = o.item {
            o.turns = if tile == a { 3 } else { 1 };
        }
    }
    let better = Item::Wonder { building, tile: b };
    assert_eq!(moves_build(&orders(&v)), Some(better));
    // Any other build this close to done is finished first.
    let detail = v.cities[0].detail.as_mut().unwrap();
    detail.producing = Some(Item::Building {
        building: B::University,
    });
    assert_eq!(build(&v), None);
}

#[test]
fn a_wonder_leaves_a_tile_that_is_no_longer_legal() {
    let mut v = wonder_host();
    let (lost, open) = (off(3, 4), off(2, 3));
    let detail = v.cities[0].detail.as_mut().unwrap();
    let mut option = detail.options[0].clone();
    option.turns = 12;
    for building in data::GREAT_WORKS {
        option.item = Item::Wonder {
            building,
            tile: open,
        };
        detail.options.push(option.clone());
    }
    let building = normal(&v).work_plan().unwrap().building;
    let detail = v.cities[0].detail.as_mut().unwrap();
    detail.producing = Some(Item::Wonder {
        building,
        tile: lost,
    });
    detail.production_stored = 101;
    assert_eq!(
        build(&v),
        Some(Item::Wonder {
            building,
            tile: open
        })
    );
}

#[test]
fn a_wonder_is_only_ever_the_work_of_a_mission() {
    let mut v = wonder_host();
    let detail = v.cities[0].detail.as_mut().unwrap();
    let mut option = detail.options[0].clone();
    let tile = off(3, 4);
    let f = v.players[0].faction;
    let which = slot(&v.missions[0])
        .mission(f)
        .deeds
        .iter()
        .find_map(|d| match d {
            Deed::Wonder(w) => Some(w.unwrap_or(B::MaribDam)),
            _ => None,
        })
        .unwrap();
    for building in data::GREAT_WORKS {
        option.item = Item::Wonder { building, tile };
        option.turns = 12;
        detail.options.push(option.clone());
    }
    let p = normal(&v);
    let plan = p.work_plan().expect("its mission is under way");
    assert_eq!(plan.host, CityId(1));
    if slot(&v.missions[0])
        .mission(f)
        .deeds
        .contains(&Deed::Wonder(Some(which)))
    {
        assert_eq!(plan.building, which);
    }
    assert!(matches!(
        build(&v),
        Some(Item::Wonder { .. } | Item::Building { .. })
    ));
    assert!(commission(&v).is_some());
    // The mission's own VP is all it pays: standing, it is worth nothing to take.
    v.missions[0].status = Status::Available;
    assert!(normal(&v).work_plan().is_none());
    assert!(commission(&v).is_none());
}

#[test]
fn great_deed_builds_goal_prerequisites_even_away_from_its_host() {
    let mut v = fixture(|d| d == Deed::GreatDeed);
    let f = Faction::Germany;
    v.players[0].faction = f;
    let s = Slot::all()
        .find(|s| s.mission(f).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    let m = &mut v.missions[0];
    m.chapter = s.chapter;
    m.route = s.route;
    m.city = Some(CityId(3));
    m.deeds = s
        .mission(f)
        .deeds
        .iter()
        .map(|d| DeedProgress {
            done: *d != Deed::GreatDeed,
            have: 0,
            need: 1,
            now: None,
            saved: None,
            total: None,
        })
        .collect();
    assert_eq!(build(&v), Some(building(B::Workshop)));
    v.missions[0].status = Status::Scored;
    assert_eq!(build(&v), None);
}

#[test]
fn the_same_assignment_costs_more_without_permission_to_enter() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { .. }));
    let cost = |v: &PlayerView| {
        normal(v)
            .mission_cost(
                &v.cities[0],
                slot(&v.missions[0]),
                &v.missions[0].deeds,
                &[],
                None,
            )
            .unwrap()
    };
    let closed = cost(&v);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    assert!(cost(&v) < closed);
}

#[test]
fn already_met_counters_do_not_divide_by_zero() {
    let mut v = naming(|t| t == Terms::Taken, None);
    assert!(normal(&v).mission_conquest(&v.cities[1]) > 0);
    v.missions[0].targets[0].done = true;
    assert_eq!(normal(&v).mission_conquest(&v.cities[1]), 0);
}

/// What the terms ask for decides whether a War goes on after the city falls.
#[test]
fn a_named_city_steers_the_peace() {
    let enemy = TeamId(2);
    let before = naming(|t| t == Terms::Return, None);
    assert!(!normal(&before).mission_settles(enemy));
    let v = naming(|t| t == Terms::Return, Some(10));
    assert!(normal(&v).mission_settles(enemy) && normal(&v).mission_returns(CityId(2)));
    assert!(!normal(&v).mission_keeps(CityId(2)));
    let v = naming(|t| t == Terms::Keep, Some(10));
    assert!(normal(&v).mission_settles(enemy) && normal(&v).mission_keeps(CityId(2)));
    let v = naming(|t| matches!(t, Terms::Hold(_)), Some(10));
    assert!(normal(&v).mission_holds_out(enemy) && !normal(&v).mission_settles(enemy));
}

/// A rival's mission that names our city is public, so the city is guarded; nobody else's is.
#[test]
fn an_empire_knows_which_of_its_cities_a_rival_names() {
    let mut v = naming(|t| t == Terms::Taken, None);
    assert!(normal(&v).named_by_rivals().is_empty(), "our own mission");
    let m = &mut v.missions[0];
    m.player = ENEMY;
    (m.targets[0].city, m.targets[0].owner) = (CityId(1), ME);
    assert!(normal(&v).is_named_by_rival(CityId(1)));
    assert!(!normal(&v).is_named_by_rival(CityId(2)));
}

#[test]
fn colonia_saves_one_student_before_the_mission_starts_and_rests_him() {
    let mut v = fixture(|d| d == Deed::GreatDeed);
    v.players[0].faction = Faction::Rome;
    let s = Slot::all()
        .find(|s| s.mission(Faction::Rome).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    let m = &mut v.missions[0];
    m.chapter = s.chapter;
    m.route = s.route;
    m.status = Status::Available;
    m.city = None;
    v.units[1].level = 1;
    v.units[1].hp = 65;
    let mut p = normal(&v);
    assert_eq!(p.colonia_student(), Some(v.units[1].id));
    p.plan_military();
    assert!(
        !p.orders
            .iter()
            .any(|o| matches!(o,Order::MoveUnit{unit,..} if *unit==v.units[1].id))
    );
    v.units[1].level = legatum_core::goals::COLONIA_LEVEL;
    assert_eq!(normal(&v).colonia_student(), None);
}

#[test]
fn roads_are_planned_through_cities_in_range() {
    let mut v = fixture(|d| matches!(d, Deed::Road));
    let capital = v.cities[0].clone();
    // The map is 18 wide: the host is 12 tiles from the capital, too far for one Roadworks.
    v.cities[0].is_capital = true;
    let mut host = capital.clone();
    host.id = CityId(3);
    host.is_capital = false;
    host.pos = off(15, 7);
    v.cities.push(host);
    assert!(capital.pos.distance(v.cities[2].pos) > data::ROADWORKS_RANGE);
    v.research.known.retain(|t| *t != TechId::Railways);
    let hubs = |v: &PlayerView, d| {
        let p = normal(v);
        let host = p.ctx.own_cities.iter().find(|c| c.id == CityId(3)).unwrap();
        p.road_hubs(host, d)
    };
    assert_eq!(hubs(&v, Deed::Road), None);
    // One Roadworks between them reaches both.
    let mut half = capital.clone();
    half.id = CityId(4);
    half.is_capital = false;
    half.pos = off(9, 5);
    v.cities.push(half);
    assert_eq!(hubs(&v, Deed::Road), Some(vec![CityId(4)]));
    assert_eq!(hubs(&v, Deed::Link(2)), Some(vec![CityId(4)]));
    assert_eq!(hubs(&v, Deed::Link(3)), None);
}

#[test]
fn a_treasury_begun_when_rich_and_spent_since_begins_again() {
    let mut v = fixture(|d| matches!(d, Deed::Treasury(_)));
    let stops = |v: &PlayerView| {
        let mut p = normal(v);
        p.choose_missions();
        p.orders
            .iter()
            .any(|o| matches!(o, Order::PursueMission { city: None, .. }))
    };
    let mission = slot(&v.missions[0]).mission(v.faction_of(ME));
    for (d, p) in mission.deeds.iter().zip(&mut v.missions[0].deeds) {
        if matches!(d, Deed::Treasury(_)) {
            (p.need, p.saved) = (600, Some(-100));
        } else {
            p.have = 0;
        }
    }
    assert!(!stops(&v));
    for (d, p) in mission.deeds.iter().zip(&mut v.missions[0].deeds) {
        if matches!(d, Deed::Treasury(_)) {
            p.saved = Some(-400);
        }
    }
    assert!(stops(&v));
}

/// A mission can begin where everything is done already, and then only has to wait a turn: the AI
/// takes it, and neither stops nor moves it.
#[test]
fn a_mission_with_everything_done_is_begun_and_kept() {
    let mut v = fixture(|d| matches!(d, Deed::Work(..)));
    let s = slot(&v.missions[0]);
    v.missions.clear();
    let mut base = fixture(|d| matches!(d, Deed::Work(..))).missions.remove(0);
    base.deeds
        .iter_mut()
        .for_each(|d| (d.have, d.done) = (1, true));
    let mut offered = base.clone();
    (offered.status, offered.city, offered.since) = (Status::Available, None, None);
    offered.cities = vec![MissionCity {
        targets: Vec::new(),
        wonders: Vec::new(),
        next: None,
        city: CityId(1),
        blocker: None,
        deeds: std::mem::take(&mut offered.deeds),
    }];
    v.missions.push(offered);
    let mut p = normal(&v);
    p.choose_missions();
    let begun = Order::PursueMission {
        target: None,
        chapter: s.chapter,
        route: s.route,
        city: Some(CityId(1)),
    };
    assert!(p.orders.contains(&begun), "{:?}", p.orders);
    v.missions = vec![base];
    let mut p = normal(&v);
    p.choose_missions();
    p.mission_production();
    assert!(
        !p.orders
            .iter()
            .any(|o| matches!(o, Order::PursueMission { .. })),
        "{:?}",
        p.orders
    );
}

#[test]
fn crowded_city_muster_mission_reads_no_room_in_decision_view() {
    use legatum_core::{
        GameSetup, Hex, PlayerId, Terrain, ViewDetail, game, missions::MissionRecord,
        player_view_detail, public_view, rules::cities::found_city, state::Map, visibility,
    };

    // Pick a faction and mission slot with a Melee Muster deed so era-0 Spearman qualifies
    // without strategic resources, techs, or buildings.
    let (faction, slot, class) = Faction::ALL
        .into_iter()
        .find_map(|f| {
            Slot::all().find_map(|s| {
                s.mission(f).deeds.iter().find_map(|d| match *d {
                    Deed::Muster {
                        class: UnitClass::Melee,
                        ..
                    } => Some((f, s, UnitClass::Melee)),
                    _ => None,
                })
            })
        })
        .expect("a faction has a Melee Muster mission");

    let mut setup = GameSetup::all_ai(11);
    setup.players.truncate(2);
    setup.players[0].faction = faction;
    let p0 = PlayerId(0);
    let mut s = game::blank_game(&setup, Map::new(12, 12, Terrain::Grassland));
    let center = Hex::from_offset(5, 5);
    let settler = game::spawn_unit(&mut s, p0, UnitKind::Settler, center);
    let city_id = found_city(&mut s, settler, &mut Vec::new()).expect("found city");
    s.cities.get_mut(&city_id).unwrap().population = 4;
    s.player_mut(p0).gold = 3000;

    let mission = slot.mission(faction);
    let counts = mission
        .deeds
        .iter()
        .map(|d| match d {
            Deed::Muster { .. } => 0,
            _ => 999,
        })
        .collect();
    let city_name = s.cities[&city_id].name.clone();
    let started = s.turn;
    s.player_mut(p0).missions.insert(
        slot.key(),
        MissionRecord {
            fires: Default::default(),
            city: city_id,
            city_name,
            started,
            base_population: 4,
            base_gold: 3000,
            active: true,
            done: None,
            scoring: false,
            counts,
            ran: None,
            auto: false,
            cut_off: false,
            targets: Vec::new(),
            demand: None,
            travellers: Default::default(),
            gifts: BTreeMap::new(),
            done_in: None,
        },
    );
    visibility::update_explored(&mut s);

    // With room around the city, Normal's mission planner builds a Muster unit from ViewDetail::Decisions.
    let open_view = player_view_detail(&s, p0, &public_view(&s), ViewDetail::Decisions);
    assert!(
        matches!(build(&open_view), Some(Item::Unit { unit }) if data::unit_class(unit) == Some(class)),
        "uncrowded city should start a Muster unit of class {class:?}, got {:?}",
        build(&open_view)
    );

    // Crowd the city center and every adjacent tile with friendly military units.
    for h in std::iter::once(center).chain(center.neighbors()) {
        game::spawn_unit(&mut s, p0, UnitKind::Spearman, h);
    }
    let crowded_view = player_view_detail(&s, p0, &public_view(&s), ViewDetail::Decisions);
    let city_detail = crowded_view
        .cities
        .iter()
        .find(|c| c.id == city_id)
        .and_then(|c| c.detail.as_ref())
        .expect("own city detail");
    assert!(
        city_detail
            .options
            .iter()
            .filter(
                |o| matches!(o.item, Item::Unit { unit } if data::unit_class(unit) == Some(class))
            )
            .all(|o| o.no_room),
        "ViewDetail::Decisions must flag no_room for Muster units in a crowded city"
    );
    assert_eq!(
        build(&crowded_view),
        None,
        "Normal mission planner must not queue an unspawnable Muster unit in a crowded city"
    );

    // Sanity check: clearing `no_room` restores the Muster pick, proving `no_room` (not funding
    // or another gate) is what stopped the build.
    let mut unflagged = crowded_view.clone();
    for o in &mut unflagged
        .cities
        .iter_mut()
        .find(|c| c.id == city_id)
        .unwrap()
        .detail
        .as_mut()
        .unwrap()
        .options
    {
        o.no_room = false;
    }
    assert!(
        matches!(build(&unflagged), Some(Item::Unit { unit }) if data::unit_class(unit) == Some(class)),
        "clearing no_room should re-enable the Muster unit pick"
    );
}

/// The names are fixed: with too few left there is nothing to plan, and a city no way leads to
/// now costs a long wait. A Spearman makes two moves a turn.
#[test]
fn a_city_without_a_way_is_a_long_wait() {
    let mut v = naming(|t| t == Terms::Taken, None);
    let price = |v: &PlayerView, n| normal(v).take_turns(&v.missions[0].targets, n, Terms::Taken);
    let open = price(&v, 1).unwrap();
    assert_eq!(price(&v, 2), None);
    v.missions[0].targets[0].way.as_mut().unwrap().cost = 12;
    assert_eq!(price(&v, 1), Some(open + 2));
    v.missions[0].targets[0].way = None;
    assert_eq!(price(&v, 1), Some(open - 4 + CUT_OFF_TURNS));
}

/// Without a way there is no reason to march, unless the army stands before the city already.
#[test]
fn a_city_no_way_leads_to_is_no_reason_for_a_war() {
    let mut v = naming(|t| t == Terms::Taken, None);
    let kiev = v.cities.iter().position(|c| c.id == CityId(2)).unwrap();
    let worth = |v: &PlayerView| normal(v).mission_conquest(&v.cities[kiev]);
    assert!(worth(&v) > 0);
    v.missions[0].targets[0].way = None;
    v.units.retain(|u| u.owner != ME);
    assert_eq!(worth(&v), 0);
    let at = v.cities[kiev].pos;
    let camp = ViewBuilder::new(18, 10)
        .unit(900, ME, UnitKind::Spearman, at.neighbors()[0])
        .unit(901, ME, UnitKind::Spearman, at.neighbors()[1])
        .build();
    v.units.extend(camp.units);
    assert!(worth(&v) > 0);
}

/// The orders follow: when the only way closes, the campaign for the city loses what the mission
/// added, and the mission makes room for one that can be done.
#[test]
fn a_closed_way_lowers_the_campaign_and_then_ends_the_mission() {
    let mut v = naming(|t| t == Terms::Taken, None);
    v.turn = 40;
    v.missions[0].since = Some(20);
    let army = (0..6).fold(ViewBuilder::new(18, 10), |b, i| {
        b.unit(
            910 + i,
            ME,
            UnitKind::Knight,
            off(12 + i as i32 / 3, 2 + i as i32 % 3),
        )
    });
    v.units.extend(army.build().units);
    at_war_with_enemy(&mut v);
    let campaign = |v: &PlayerView| {
        let p = normal(v);
        let target = |k: &PlanKind| {
            matches!(
                k,
                PlanKind::Campaign {
                    target: CityId(2),
                    ..
                }
            )
        };
        let found = p.plan_candidates().into_iter().find(|c| target(&c.kind));
        found.map(|c| c.value)
    };
    let stops = |v: &PlayerView| {
        let mut p = normal(v);
        p.choose_missions();
        let stop = |o: &Order| matches!(o, Order::PursueMission { city: None, .. });
        p.orders.iter().any(stop)
    };
    let mut shut = v.clone();
    shut.missions[0].targets[0].way = None;
    let (open, closed) = (campaign(&v), campaign(&shut));
    assert!(open.is_some());
    assert!(closed < open, "{closed:?} {open:?}");
    // Beside each other mission it could begin: does it give this one up, before and after?
    let chapter = v.missions[0].chapter;
    let others = Slot::all().filter(|s| s.chapter != chapter);
    let gives_up = others.map(|o| {
        [&v, &shut].map(|v| {
            let mut v = v.clone();
            offer(&mut v, o.chapter, o.route, 9);
            stops(&v)
        })
    });
    let gives_up: Vec<[bool; 2]> = gives_up.collect();
    assert!(gives_up.contains(&[false, true]), "{gives_up:?}");
    assert!(!gives_up.contains(&[true, false]), "{gives_up:?}");
}

/// Our mission asks the enemy for 100 Gold.
fn asking(change: impl Fn(&mut DemandView)) -> PlayerView {
    let mut v = naming(|t| t == Terms::Taken, None);
    let s = Slot::all()
        .find(|s| {
            let deeds = s.mission(Faction::Switzerland).deeds;
            deeds.iter().any(|d| matches!(d, Deed::Concession(_)))
        })
        .unwrap();
    v.players[0].faction = Faction::Switzerland;
    let m = &mut v.missions[0];
    (m.chapter, m.route) = (s.chapter, s.route);
    let mut d = DemandView {
        payer: ENEMY,
        ask: legatum_core::missions::Ask {
            gold: 100,
            gold_per_turn: 5,
            ..Default::default()
        },
        lacks: 0,
        output: 0,
        city: Some(CityId(2)),
        way: m.targets[0].way.clone(),
        reach: vec![CityId(2)],
        fought: false,
        taken: Vec::new(),
        claimed: Vec::new(),
        done: false,
    };
    change(&mut d);
    m.targets.clear();
    m.demand = Some(d);
    v
}

/// It marches for the payment, then stops at a town worth enough to the payer.
#[test]
fn a_payment_is_a_reason_for_a_war_until_a_town_is_taken() {
    let v = asking(|_| ());
    let kiev = |v: &PlayerView| v.cities.iter().find(|c| c.id == CityId(2)).unwrap().clone();
    assert!(normal(&v).mission_conquest(&kiev(&v)) > 0);
    let turns = |v: &PlayerView| normal(v).payment_turns(v.missions[0].demand.as_ref());
    let far = turns(&v).unwrap();
    let won = asking(|d| (d.fought, d.taken) = (true, vec![CityId(2)]));
    assert_eq!(normal(&won).mission_conquest(&kiev(&won)), 0);
    assert!(normal(&won).mission_collects(TeamId(2)));
    assert!(
        !normal(&won).mission_settles(TeamId(2)),
        "not for any Peace"
    );
    assert_eq!(turns(&won), Some(PEACE_TURNS));
    assert!(far > PEACE_TURNS);
    let shut = asking(|d| (d.city, d.way, d.reach) = (None, None, Vec::new()));
    assert_eq!(normal(&shut).mission_conquest(&kiev(&shut)), 0);
    assert!(turns(&shut).unwrap() > far);
    // The way to one city says nothing of another that lies behind a closed border.
    let mut two = v.clone();
    let mut oslo = kiev(&two);
    (oslo.id, oslo.pos) = (CityId(9), off(15, 8));
    two.cities.push(oslo.clone());
    assert!(normal(&two).mission_conquest(&kiev(&two)) > 0);
    assert_eq!(normal(&two).mission_conquest(&oslo), 0);
    two.missions[0]
        .demand
        .as_mut()
        .unwrap()
        .reach
        .push(CityId(9));
    assert!(normal(&two).mission_conquest(&oslo) > 0);
    // Taking Constantinople would end the empire that is to pay, even with the army before it.
    let mut fall = v.clone();
    let payer = fall.missions[0].demand.as_ref().unwrap().payer;
    let they = fall.players.iter_mut().find(|p| p.id == payer).unwrap();
    they.faction = Faction::Byzantium;
    let mut capital = kiev(&fall);
    capital.is_capital = false;
    fall.cities
        .iter_mut()
        .find(|c| c.id == capital.id)
        .unwrap()
        .is_capital = false;
    assert!(normal(&fall).mission_conquest(&capital) > 0);
    capital.is_capital = true;
    fall.cities
        .iter_mut()
        .find(|c| c.id == capital.id)
        .unwrap()
        .is_capital = true;
    assert_eq!(normal(&fall).mission_conquest(&capital), 0);
    // An older mission takes the credit for a Peace now, so it no longer waits for a payment.
    let mut back = naming(|t| t == Terms::Return, Some(20));
    back.missions.push(won.missions[0].clone());
    assert!(!normal(&back).mission_settles(TeamId(2)));
    back.missions[1].demand.as_mut().unwrap().claimed = vec![CityId(2)];
    assert!(normal(&back).mission_settles(TeamId(2)));
    // Neither side is looked at as an ally meanwhile.
    assert!(normal(&v).mission_payers().contains(&TeamId(2)));
}

/// The order for the second of two missions that name one city would be refused.
#[test]
fn two_missions_never_begin_with_one_city_in_the_same_turn() {
    let v = naming(|t| t == Terms::Taken, None);
    let names = &v.missions[0].targets[..];
    let offer = |chapter, city, names| Offer {
        slot: Slot::new(chapter, 1).unwrap(),
        city: CityId(city),
        cost: 10,
        names,
    };
    let begun = |a, b| best_offers(&[a, b], &[], 2, |_, _, _| 5).len();
    assert_eq!(begun(offer(1, 1, names), offer(3, 7, names)), 1);
    assert_eq!(begun(offer(1, 1, names), offer(3, 7, &[])), 2);
}

/// The engine lets a landmark start the turn its mission begins (#5028), and so does the AI's check.
#[test]
fn a_station_ordered_with_its_mission_is_kept() {
    let mut v = ViewBuilder::new(12, 10)
        .faction(Faction::Mongols)
        .city_with_detail(1, ME, off(3, 3), 5)
        .build();
    crate::fixture::begin_great_deed(&mut v);
    let (chapter, route) = (v.missions[0].chapter, v.missions[0].route);
    v.missions.clear();
    let begin = Order::PursueMission {
        target: None,
        chapter,
        route,
        city: Some(CityId(1)),
    };
    let build = Order::SetProduction {
        city: CityId(1),
        item: Item::Wonder {
            building: B::YamRelayStation,
            tile: off(3, 4),
        },
    };
    let mut orders = vec![begin.clone(), build.clone()];
    drop_closed_mission_builds(&v, &mut orders);
    assert_eq!(orders, [begin, build]);
}

#[test]
fn sarai_cannot_start_or_buy_the_station_after_stopping_its_mission() {
    let mut v = ViewBuilder::new(12, 10)
        .faction(Faction::Mongols)
        .city_with_detail(1, ME, off(3, 3), 5)
        .city_with_detail(2, ME, off(9, 3), 5)
        .build();
    crate::fixture::begin_great_deed(&mut v);
    let city = CityId(1);
    let item = Item::Wonder {
        building: B::YamRelayStation,
        tile: off(3, 4),
    };
    let build = Order::SetProduction { city, item };
    let buy = Order::BuyItem { city, item };
    let stop = Order::PursueMission {
        target: None,
        chapter: v.missions[0].chapter,
        route: v.missions[0].route,
        city: None,
    };
    let other = Order::SetProduction {
        city: CityId(2),
        item: Item::Unit {
            unit: UnitKind::Archer,
        },
    };
    for refused in [build.clone(), buy] {
        let mut orders = vec![stop.clone(), refused, other.clone()];
        drop_closed_mission_builds(&v, &mut orders);
        assert_eq!(orders, [stop.clone(), other.clone()]);
    }
    // The live AI, the scripted brain inside its search, drops it too.
    let mut brain = crate::search::SearchBrain::new(
        crate::ScriptedBrain::with_difficulty(Faction::Mongols, 1, ME, AiDifficulty::Normal),
        crate::search::SearchConfig::default(),
    );
    let mut orders = vec![stop.clone(), build.clone(), other.clone()];
    crate::Brain::finish_orders(&mut brain, &v, &v, &mut orders);
    assert_eq!(orders, [stop.clone(), other.clone()]);

    let mut before = vec![build.clone(), stop.clone()];
    drop_closed_mission_builds(&v, &mut before);
    assert_eq!(before, [build.clone(), stop]);

    // Each faction has only one great deed mission. Stopping a different
    // mission leaves that one open.
    let mut second = v.missions[0].clone();
    let s = Slot::all()
        .find(|s| !s.has_great_deed(Faction::Mongols))
        .unwrap();
    second.chapter = s.chapter;
    second.route = s.route;
    second.city = Some(CityId(2));
    v.missions.push(second);
    let unrelated = Order::PursueMission {
        target: None,
        chapter: s.chapter,
        route: s.route,
        city: None,
    };
    let mut orders = vec![unrelated.clone(), build.clone()];
    drop_closed_mission_builds(&v, &mut orders);
    assert_eq!(orders, [unrelated, build]);
}

#[test]
fn a_wonder_follows_its_mission_to_the_new_host() {
    let mut v = fixture(|d| d == Deed::Wonder(None));
    let city = CityId(2);
    v.cities[1].owner = ME;
    let m = &v.missions[0];
    let wonder = |city, tile| Order::SetProduction {
        city,
        item: Item::Wonder {
            building: B::SuezCanal,
            tile,
        },
    };
    for host in [None, Some(city)] {
        let change = Order::PursueMission {
            target: None,
            chapter: m.chapter,
            route: m.route,
            city: host,
        };
        let mut orders = vec![change.clone(), wonder(CityId(1), off(3, 4))];
        let mut expected = vec![change];
        if let Some(new) = host {
            let build = wonder(new, off(15, 4));
            orders.push(build.clone());
            expected.push(build);
        }
        drop_closed_mission_builds(&v, &mut orders);
        assert_eq!(orders, expected);
    }
}

#[test]
fn dropping_a_refused_diwan_changes_only_the_failure_event() {
    use legatum_core::{
        Event, GameSetup, game, player_view, resolve_turn, rules::cities::found_city, state::Map,
        validate_orders,
    };
    let mut setup = GameSetup::all_ai(31);
    setup.players.truncate(2);
    setup.players[0].faction = Faction::India;
    let mut state = game::blank_game(&setup, Map::new(12, 12, Terrain::Grassland));
    let settler = game::spawn_unit(&mut state, ME, UnitKind::Settler, off(4, 4));
    let city = found_city(&mut state, settler, &mut vec![]).unwrap();
    state.player_mut(ME).techs.insert(TechId::Currency);
    state
        .cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(B::Market);
    missions::fixture::begin_great_deed(&mut state, ME);
    let s = Slot::all()
        .find(|s| s.has_great_deed(Faction::India))
        .unwrap();
    let stop = Order::PursueMission {
        target: None,
        chapter: s.chapter,
        route: s.route,
        city: None,
    };
    let build = Order::SetProduction {
        city,
        item: Item::Building {
            building: B::ImperialDiwan,
        },
    };
    assert!(validate_orders(&state, ME, std::slice::from_ref(&build)).is_empty());
    let mut orders = vec![stop.clone(), build];
    let (original, mut events) = resolve_turn(&state, &BTreeMap::from([(ME, orders.clone())]));
    drop_closed_mission_builds(&player_view(&state, ME), &mut orders);
    assert_eq!(orders, [stop]);
    let (filtered, kept) = resolve_turn(&state, &BTreeMap::from([(ME, orders)]));
    assert_eq!(original, filtered);
    assert_eq!(events.len(), kept.len() + 1);
    events.retain(|e| !matches!(e, Event::OrderFailed { player: ME, .. }));
    assert_eq!(events, kept);
}

#[test]
fn the_mongols_wait_for_a_mission_fire_but_not_for_an_ordinary_city() {
    let mut v = fixture(|d| matches!(d, Deed::Raze(_)));
    let enemy = v.team_of(ENEMY);
    v.cities[1].owner = ME;
    v.cities[1].occupied_from = Some(ENEMY);
    v.cities[1].razing = true;
    assert!(!normal(&v).mission_holds_out(enemy));
    v.cities[1].raze_progress = Some((1, 4));
    assert!(normal(&v).mission_holds_out(enemy));
    assert!(normal(&v).burn_for_mission(&v.cities[1]));
    v.missions[0].status = Status::Scored;
    assert!(!normal(&v).burn_for_mission(&v.cities[1]));
}

#[test]
fn craftsmen_orders_choose_a_forge_and_wait_without_one() {
    let mut v = fixture(|d| {
        matches!(
            d,
            Deed::Take {
                aim: missions::Aim::Forge,
                ..
            }
        )
    });
    let targets = naming(|t| t == Terms::Triumph, None)
        .missions
        .remove(0)
        .targets;
    let m = &mut v.missions[0];
    m.status = Status::Available;
    m.city = None;
    m.cities.push(MissionCity {
        targets: Vec::new(),
        wonders: Vec::new(),
        next: None,
        city: CityId(1),
        blocker: None,
        deeds: m.deeds.clone(),
    });
    let mut p = normal(&v);
    p.choose_missions();
    assert!(p.orders.is_empty());
    v.missions[0].cities[0].targets = targets;
    let mut p = normal(&v);
    p.choose_missions();
    assert!(matches!(
        p.orders.as_slice(),
        [Order::PursueMission {
            target: Some(CityId(2)),
            city: Some(CityId(1)),
            ..
        }]
    ));
}

fn at_war_with_enemy(v: &mut PlayerView) {
    v.diplomacy.relations = vec![legatum_core::diplomacy::Relation {
        a: v.team,
        b: v.team_of(ENEMY),
        state: legatum_core::diplomacy::RelationState::War,
        effective_turn: 1,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: Some(1),
        declarers: Vec::new(),
    }];
}

#[test]
fn the_mongols_need_enough_population_within_reach_to_start_razing() {
    let mut v = fixture(|d| matches!(d, Deed::Raze(_)));
    offer(&mut v, 2, 2, 0);
    v.missions.remove(0);
    v.missions[0].cities[0].deeds[0].need = 8;
    let starts = |v: &PlayerView| {
        let mut p = normal(v);
        p.choose_missions();
        p.orders.iter().any(|o| {
            matches!(
                o,
                Order::PursueMission {
                    chapter: 2,
                    route: 2,
                    city: Some(_),
                    ..
                }
            )
        })
    };
    v.cities[1].population = 16;
    assert!(!starts(&v));
    at_war_with_enemy(&mut v);
    assert!(!starts(&v));
    v.units[0].pos = off(14, 3);
    v.units[1].pos = off(15, 4);
    v.cities[1].original_capital = true;
    assert!(!starts(&v));
    v.cities[1].original_capital = false;
    v.cities[1].population = 12;
    assert!(!starts(&v));
    v.cities[1].population = 16;
    assert!(starts(&v));
}

#[test]
fn garrison_mission_respects_combat_floor_and_weighs_build_time() {
    let mut v = fixture(|d| matches!(d, Deed::Garrison { .. }));
    // Clear existing units so the city needs a garrison unit.
    v.units.clear();
    // Era 5 (1-indexed `era = 5` => 0-indexed `era_of(me) = 4`, so `city_combat_floor >= 3`).
    v.players[0].era = 5;
    v.research.known = vec![
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Feudalism,
        TechId::Gunpowder,
        TechId::PikeAndShot,
        TechId::Rifling,
    ];
    assert_eq!(v.era_of(v.me), 4);
    let make_opt = |base: &legatum_core::view::ProductionOption,
                    unit: UnitKind,
                    turns: i32,
                    blocker: Option<&str>| {
        let mut o = base.clone();
        o.item = Item::Unit { unit };
        o.turns = turns;
        o.resource_blocker = blocker.map(str::to_string);
        o.no_room = false;
        o
    };
    let template = v.cities[0].detail.as_ref().unwrap().options[0].clone();
    // Spearman (era 0, 2t), Phalangite (era 1, 3t), Pikeman (era 2, 4t),
    // Musketman (era 3, 3t), Cavalry (era 4, 15t), Rifleman (era 4, 40t).
    v.cities[0].detail.as_mut().unwrap().options = vec![
        make_opt(&template, UnitKind::Spearman, 2, None),
        make_opt(&template, UnitKind::Phalangite, 3, None),
        make_opt(&template, UnitKind::Pikeman, 4, None),
        make_opt(&template, UnitKind::Musketman, 3, None),
        make_opt(&template, UnitKind::Cavalry, 15, None),
        make_opt(&template, UnitKind::Rifleman, 40, None),
    ];

    // 1. Among units passing `city_combat_floor` (era >= 3), a fast 3-turn Musketman beats both
    //    cheaper obsolete fodder (Spearman/Phalangite/Pikeman) and much slower top-era units
    //    (15-turn Cavalry, 40-turn Rifleman).
    assert_eq!(
        build(&v),
        Some(Item::Unit {
            unit: UnitKind::Musketman
        }),
        "Deed::Garrison must prefer fast floor-passing Musketman over obsolete fodder and 15t/40t units"
    );

    // 2. When Musketman is resource-blocked, 15-turn Cavalry beats 40-turn Rifleman while still
    //    excluding obsolete Spearman/Phalangite/Pikeman.
    let mut blocked_musket = v.clone();
    blocked_musket.cities[0].detail.as_mut().unwrap().options[3].resource_blocker =
        Some("Needs Niter".into());
    assert_eq!(
        build(&blocked_musket),
        Some(Item::Unit {
            unit: UnitKind::Cavalry
        }),
        "Deed::Garrison must prefer faster eligible Cavalry over 40-turn Rifleman and obsolete fodder"
    );

    // 3. When every unit >= floor is blocked, fall back gracefully to the highest-era buildable unit.
    let mut fallback = blocked_musket.clone();
    fallback.cities[0].detail.as_mut().unwrap().options[4].resource_blocker =
        Some("Needs Horses".into());
    fallback.cities[0].detail.as_mut().unwrap().options[5].resource_blocker =
        Some("Needs Steel".into());
    assert_eq!(
        build(&fallback),
        Some(Item::Unit {
            unit: UnitKind::Pikeman
        }),
        "Deed::Garrison fallback must pick highest-era buildable military unit"
    );
}

#[test]
fn mission_buys_skips_garrison_units_but_buys_swiss_mission_buildings_and_muster() {
    // (a) A non-Swiss faction must NOT spend Gold in `mission_buys` on a `Deed::Garrison`-only unit,
    //     even when it takes >3 turns and Gold is plentiful (production still trains it).
    let (gar_faction, gar_slot) = Faction::ALL
        .into_iter()
        .filter(|&f| f != Faction::Switzerland)
        .find_map(|f| {
            Slot::all()
                .find(|s| {
                    s.mission(f)
                        .deeds
                        .iter()
                        .any(|d| matches!(d, Deed::Garrison { .. }))
                })
                .map(|s| (f, s))
        })
        .expect("non-Swiss mission with Deed::Garrison");
    let mut v_gar = fixture(|d| matches!(d, Deed::Garrison { .. }));
    v_gar.units.clear();
    v_gar.players[0].faction = gar_faction;
    v_gar.economy.gold = 3000;
    v_gar.missions[0].chapter = gar_slot.chapter;
    v_gar.missions[0].route = gar_slot.route;
    v_gar.missions[0].deeds = gar_slot
        .mission(gar_faction)
        .deeds
        .iter()
        .map(|d| DeedProgress {
            have: if matches!(d, Deed::Garrison { .. }) {
                0
            } else {
                1
            },
            need: 1,
            done: !matches!(d, Deed::Garrison { .. }),
            now: None,
            saved: None,
            total: None,
        })
        .collect();
    let template = v_gar.cities[0].detail.as_ref().unwrap().options[0].clone();
    let mut unit_opt = template.clone();
    unit_opt.item = Item::Unit {
        unit: UnitKind::Pikeman,
    };
    unit_opt.turns = 10;
    unit_opt.buy_cost = Some(200);
    unit_opt.buy_block = None;
    unit_opt.resource_blocker = None;
    unit_opt.no_room = false;
    v_gar.cities[0].detail.as_mut().unwrap().options = vec![unit_opt];
    let mut p_gar = normal(&v_gar);
    p_gar.mission_buys();
    assert!(
        !p_gar
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { .. })),
        "mission_buys must not buy a unit wanted only for Deed::Garrison: {:?}",
        p_gar.orders
    );
    assert_eq!(
        build(&v_gar),
        Some(Item::Unit {
            unit: UnitKind::Pikeman
        }),
        "mission_production must still train the Deed::Garrison unit"
    );

    // (b) Switzerland at War (hoard released by `swiss_hoard_any_war`, still below 5,000 Gold)
    //     must still be able to buy a mission building in `mission_buys`.
    let (swiss_slot, building_kind) = Slot::all()
        .find_map(|s| {
            s.mission(Faction::Switzerland)
                .deeds
                .iter()
                .find_map(|d| match *d {
                    Deed::Build(b) if b != B::Walls && !data::is_great_work(b) => Some((s, b)),
                    _ => None,
                })
        })
        .expect("Switzerland mission with buyable Deed::Build");
    let mut v_swiss = ViewBuilder::new(24, 12)
        .faction(Faction::Switzerland)
        .known_techs(&TechId::ALL)
        .gold(3000)
        .city_with_detail(1, ME, off(3, 3), 12)
        .city(2, ME, off(9, 3), 5)
        .city(3, ENEMY, off(19, 3), 4)
        .build();
    v_swiss.players[0].faction_goal_done = false;
    v_swiss.turn = 80;
    v_swiss.economy.gold_per_turn.total = 100;
    v_swiss.diplomacy.legacy = false;
    v_swiss.diplomacy.deals = true;
    v_swiss.diplomacy.met = vec![TeamId(2)];
    at_war_with_enemy(&mut v_swiss);
    v_swiss.missions.push(MissionView {
        targets: Vec::new(),
        demand: None,
        travellers: Default::default(),
        gifts_back: Default::default(),
        player: ME,
        chapter: swiss_slot.chapter,
        route: swiss_slot.route,
        status: Status::Active,
        blocker: None,
        city: Some(CityId(1)),
        city_name: None,
        since: Some(12),
        prize_given: false,
        prize_use: None,
        muster: None,
        deeds: swiss_slot
            .mission(Faction::Switzerland)
            .deeds
            .iter()
            .map(|d| DeedProgress {
                have: if matches!(d, Deed::Build(_)) { 0 } else { 1 },
                need: 1,
                done: !matches!(d, Deed::Build(_)),
                now: None,
                saved: None,
                total: None,
            })
            .collect(),
        stand_in: None,
        next: None,
        cities: Vec::new(),
    });
    // Also attach Switzerland's Great Deed mission so `saving_for_goal()` is true while
    // `hoard_spent_at_war()` releases the reserve during war.
    crate::fixture::begin_great_deed(&mut v_swiss);
    let mut b_opt = v_swiss.cities[0].detail.as_ref().unwrap().options[0].clone();
    b_opt.item = Item::Building {
        building: building_kind,
    };
    b_opt.turns = 10;
    b_opt.buy_cost = Some(200);
    b_opt.buy_block = None;
    b_opt.resource_blocker = None;
    b_opt.no_room = false;
    v_swiss.cities[0].detail.as_mut().unwrap().options = vec![b_opt];
    let mut p_swiss = normal(&v_swiss);
    p_swiss.decisions.swiss_hoard_any_war = 1;
    assert!(
        p_swiss.saving_for_goal() && p_swiss.hoard_spent_at_war(),
        "test requires Switzerland to be saving for its hoard with wartime release active"
    );
    p_swiss.mission_buys();
    assert!(
        p_swiss.orders.contains(&Order::BuyItem {
            city: CityId(1),
            item: Item::Building {
                building: building_kind
            },
        }),
        "Switzerland at war must still buy a mission building via mission_buys: {:?}",
        p_swiss.orders
    );

    // (c) `Deed::Muster` unit purchases remain allowed in `mission_buys`.
    let mut v_muster = fixture(|d| matches!(d, Deed::Muster { .. }));
    v_muster.economy.gold = 3000;
    let era = v_muster.era_of(v_muster.me);
    let m = &v_muster.missions[0];
    let class = Slot::new(m.chapter, m.route)
        .unwrap()
        .mission(v_muster.faction_of(v_muster.me))
        .deeds
        .iter()
        .find_map(|d| match *d {
            Deed::Muster { class, .. } => Some(class),
            _ => None,
        })
        .unwrap();
    let muster_unit = UnitKind::ALL
        .into_iter()
        .find(|&u| missions::qualifies_for_muster(u, class, era))
        .expect("qualifying muster unit");
    let mut m_opt = v_muster.cities[0].detail.as_ref().unwrap().options[0].clone();
    m_opt.item = Item::Unit { unit: muster_unit };
    m_opt.turns = 10;
    m_opt.buy_cost = Some(200);
    m_opt.buy_block = None;
    m_opt.resource_blocker = None;
    m_opt.no_room = false;
    v_muster.cities[0].detail.as_mut().unwrap().options = vec![m_opt];
    let mut p_muster = normal(&v_muster);
    p_muster.mission_buys();
    assert!(
        p_muster.orders.contains(&Order::BuyItem {
            city: CityId(1),
            item: Item::Unit { unit: muster_unit },
        }),
        "Deed::Muster unit purchases must remain enabled in mission_buys: {:?}",
        p_muster.orders
    );
}
