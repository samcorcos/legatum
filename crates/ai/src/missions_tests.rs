use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
use legatum_core::missions::MissionCity;
use legatum_core::{CityId, Faction, TeamId, TechId, UnitClass, UnitId};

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
    mission_fixture(f, s, test)
}

fn mission_fixture(f: Faction, s: Slot, test: fn(Deed) -> bool) -> PlayerView {
    let mut v = ViewBuilder::new(18, 10)
        .faction(f)
        .known_techs(&TechId::ALL)
        .gold(3000)
        .city_with_detail(1, ME, off(3, 3), 5)
        .city(2, ENEMY, off(15, 3), 4)
        .unit(1, ME, UnitKind::Archer, off(3, 3))
        .unit(2, ME, UnitKind::Spearman, off(6, 3))
        .build();
    v.rule_experiments.missions = true;
    v.players[0].faction_goal_done = false;
    v.diplomacy.legacy = false;
    v.diplomacy.deals = true;
    v.diplomacy.met = vec![TeamId(2)];
    v.missions.push(MissionView {
        player: ME,
        chapter: s.chapter,
        route: s.route,
        status: Status::Active,
        blocker: None,
        city: Some(CityId(1)),
        city_name: None,
        since: Some(12),
        prize_given: false,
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

fn hard(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v, 42);
    p.difficulty = AiDifficulty::Hard;
    p
}

fn build(v: &PlayerView) -> Option<Item> {
    let mut p = hard(v);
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
        next: None,
        city: CityId(1),
        blocker: None,
        deeds: m.deeds.clone(),
    });
    let mut p = hard(&v);
    p.choose_missions();
    assert!(matches!(
        p.orders.as_slice(),
        [Order::PursueMission {
            city: Some(CityId(1)),
            ..
        }]
    ));
    v.rule_experiments.missions = false;
    assert!(!hard(&v).plays_missions());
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
            next: None,
            city,
            blocker: None,
            deeds,
        });
    }
    let mut p = hard(&v);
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
fn a_camp_makes_a_quiet_city_a_viable_repel_site() {
    // The Camps estimate and Repel both use visible camp sites.
    let mut v = fixture(|d| matches!(d, Deed::Repel(_)));
    assert_eq!(hard(&v).camp_turns(1), None);
    let mut p = hard(&v);
    p.choose_missions();
    assert!(
        p.orders.is_empty(),
        "keep the counter when the raider leaves sight"
    );
    v.turn += 20;
    let mut p = hard(&v);
    p.choose_missions();
    assert!(matches!(
        p.orders.as_slice(),
        [Order::PursueMission { city: None, .. }]
    ));
    v.barbarian_camps
        .push(legatum_core::view::BarbarianCampView {
            pos: off(8, 3),
            visible: true,
        });
    let mut p = hard(&v);
    assert_eq!(p.camp_turns(1), Some(8));
    p.choose_missions();
    assert!(p.orders.is_empty());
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
    let v = fixture(|d| matches!(d, Deed::Build(B::Granary)));
    assert_eq!(build(&v), Some(building(B::Granary)));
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
                class: UnitClass::Ranged,
                ..
            }
        )
    });
    assert!(
        matches!(build(&v),Some(Item::Unit{unit}) if data::unit_class(unit)==Some(UnitClass::Ranged))
    );
    // The units need not stay: nobody is called back to the city.
    let mut p = hard(&v);
    p.mission_troops(&[&v.units[0], &v.units[1]]);
    assert!(p.orders.is_empty());
    for d in &mut v.missions[0].deeds {
        (d.have, d.done) = (d.need, true);
    }
    assert_eq!(build(&v), None);
}

#[test]
fn garrison_repel_and_veterans_draw_defenders() {
    for test in [
        (|d| matches!(d, Deed::Garrison { .. })) as fn(Deed) -> bool,
        |d| matches!(d, Deed::Repel(_)),
        |d| matches!(d, Deed::Veterans { .. }),
    ] {
        let mut v = fixture(test);
        v.units[1].level = 4;
        let mut p = hard(&v);
        p.mission_troops(&[&v.units[1]]);
        assert!(
            p.orders
                .iter()
                .any(|o| matches!(o,Order::MoveUnit{to,..} if to.distance(v.cities[0].pos)<=1))
        );
    }
}

#[test]
fn abroad_sends_a_unit_into_an_open_border() {
    let mut v = fixture(|d| matches!(d, Deed::Abroad { .. }));
    let target = off(8, 3);
    let i = v.index(target).unwrap();
    v.tiles[i].owner = Some(ENEMY);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    let mut p = hard(&v);
    assert!(p.wants_friends());
    p.mission_troops(&[&v.units[1]]);
    assert!(p.orders.contains(&Order::MoveUnit {
        unit: UnitId(2),
        to: target
    }));
}

#[test]
fn peace_partners_gifts_and_savings() {
    assert!(hard(&fixture(|d| matches!(d, Deed::Peace(_)))).mission_peace());
    assert!(hard(&fixture(|d| matches!(d, Deed::Friends(_)))).wants_friends());
    let v = fixture(|d| matches!(d, Deed::Gift(_)));
    let mut p = hard(&v);
    assert_eq!(
        p.plan_coalition_gift(&[]),
        Some(Order::GiveGold {
            to: ENEMY,
            amount: 1
        })
    );
    let v = fixture(|d| matches!(d, Deed::Treasury(_)));
    let mut p = hard(&v);
    p.choose_missions();
    assert_eq!(p.age_card_savings, v.economy.gold);
    assert_eq!(p.allocation.gold_floor, v.economy.gold);
}

#[test]
fn great_deed_requires_the_active_slot() {
    let mut v = fixture(|d| d == Deed::GreatDeed);
    assert!(hard(&v).goal_pending());
    assert!(great_deed_finishes(&v));
    v.missions[0].status = Status::Scored;
    assert!(!hard(&v).goal_pending());
    assert!(!great_deed_finishes(&v));
}

#[test]
fn conquest_and_denial_price_only_visible_targets() {
    let mut v = fixture(|d| matches!(d, Deed::Conquer(_)));
    assert!(hard(&v).conquest_victory_value(&v.cities[1]) > 0);
    let m = &mut v.missions[0];
    m.player = ENEMY;
    m.status = Status::Scored;
    m.chapter = 4;
    m.city = None;
    assert_eq!(hard(&v).held_points(&v.cities[1]), 0);
    v.missions[0].city = Some(CityId(2));
    assert_eq!(hard(&v).held_points(&v.cities[1]), 1);
    assert_eq!(hard(&v).capture_goal_swing(&v.cities[1]).1, 1);
    v.missions[0].chapter = 2;
    assert_eq!(hard(&v).held_points(&v.cities[1]), 0);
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
    let p = hard(&v);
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
    let mut p = hard(&v);
    p.pillage_standing(&[&v.units[1]]);
    assert!(p.orders.contains(&Order::Pillage { unit: UnitId(2) }));
    let mut full = hard(&v);
    full.plan_military();
    assert!(full.orders.contains(&Order::Pillage { unit: UnitId(2) }));
    v.rule_experiments.missions = false;
    let mut p = hard(&v);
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
                next: None,
                city: CityId(id),
                blocker: (id == 3 && i == 1).then(|| "wrong site".into()),
                deeds: m.deeds.clone(),
            });
        }
    }
    let mut p = hard(&v);
    p.choose_missions();
    assert_eq!(p.orders.len(), 2);
    for (m, id) in v.missions.iter().zip([3, 1]) {
        assert!(p.orders.contains(&Order::PursueMission {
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
        next: None,
        city: CityId(3),
        blocker: None,
        deeds: m.deeds.clone(),
    });
    let mut p = hard(&v);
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
    let mut p = hard(&v);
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
    assert_eq!(hard(&v).raid_value(&v.cities[1]), 0);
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
    let mut p = hard(&v);
    p.mission_troops(&[&v.units[1]]);
    assert!(p.has_acted(UnitId(2)));
    assert!(!p.orders.iter().any(|o| matches!(o, Order::MoveUnit { .. })));
    for d in &mut v.missions[0].deeds {
        d.done = true;
    }
    let mut p = hard(&v);
    p.mission_troops(&[&v.units[1]]);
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
    let mut p = hard(&v);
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
        player: ME,
        chapter: 2,
        route: 1,
        status: Status::Scored,
        blocker: None,
        city: None,
        city_name: None,
        since: None,
        prize_given: true,
        deeds: vec![],
        stand_in: None,
        next: None,
        cities: vec![],
    };
    v.missions.push(done.clone());
    let p = hard(&v);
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
    assert_eq!(hard(&v).mission_value(first, 20, &[]), 0);
}

#[test]
fn a_stalled_mission_yields_only_when_something_else_can_be_done() {
    let mut v = fixture(|d| matches!(d, Deed::Raid(_)));
    let stops = |v: &PlayerView| {
        let mut p = hard(v);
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

#[test]
fn a_wonder_is_only_ever_the_work_of_a_mission() {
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
    let p = hard(&v);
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
    assert_eq!(p.missing_great_work(), 1);
    // The mission's own VP is all it pays: standing, it is worth nothing to take.
    v.missions[0].status = Status::Available;
    let p = hard(&v);
    assert!(p.work_plan().is_none());
    assert_eq!(p.missing_great_work(), 0);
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
        hard(v)
            .mission_cost(&v.cities[0], slot(&v.missions[0]), &v.missions[0].deeds, 0)
            .unwrap()
    };
    let closed = cost(&v);
    v.diplomacy.open_borders.push((v.team, TeamId(2)));
    assert!(cost(&v) < closed);
}

#[test]
fn already_met_counters_do_not_divide_by_zero() {
    let mut v = fixture(|d| matches!(d, Deed::Conquer(_)));
    let m = &mut v.missions[0];
    for d in &mut m.deeds {
        d.have = d.need;
    }
    assert_eq!(hard(&v).mission_conquest(&v.cities[1]), 0);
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
    let mut p = hard(&v);
    assert_eq!(p.colonia_student(), Some(v.units[1].id));
    p.plan_military();
    assert!(
        !p.orders
            .iter()
            .any(|o| matches!(o,Order::MoveUnit{unit,..} if *unit==v.units[1].id))
    );
    v.units[1].level = legatum_core::goals::MISSION_COLONIA_LEVEL;
    assert_eq!(hard(&v).colonia_student(), None);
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
        let p = hard(v);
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
        let mut p = hard(v);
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
        next: None,
        city: CityId(1),
        blocker: None,
        deeds: std::mem::take(&mut offered.deeds),
    }];
    v.missions.push(offered);
    let mut p = hard(&v);
    p.choose_missions();
    let begun = Order::PursueMission {
        chapter: s.chapter,
        route: s.route,
        city: Some(CityId(1)),
    };
    assert!(p.orders.contains(&begun), "{:?}", p.orders);
    v.missions = vec![base];
    let mut p = hard(&v);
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

fn egypt_gift(index: usize, need: i32) -> PlayerView {
    let gift = |d| matches!(d, Deed::Gift(_));
    let slot = Slot::all()
        .filter(|s| s.mission(Faction::Egypt).deeds.iter().copied().any(gift))
        .nth(index)
        .unwrap();
    let mut v = mission_fixture(Faction::Egypt, slot, gift);
    v.missions[0]
        .deeds
        .iter_mut()
        .find(|d| !d.done)
        .unwrap()
        .need = need;
    v
}

#[test]
fn gift_savings_survive_quiet_turns_without_blocking_payment() {
    use crate::Brain;
    let mut v = egypt_gift(0, 10);
    v.economy.gold_per_turn.total = 2;
    let mut brain = crate::fixture::brain(&v, 42, AiDifficulty::Hard);
    for gold in [2, 4, 6, 8, 10] {
        v.turn += 1;
        v.economy.gold = gold;
        let orders = brain.orders(&v);
        let gifts: Vec<_> = orders
            .iter()
            .filter(|o| matches!(o, Order::GiveGold { .. }))
            .collect();
        if gold < 10 {
            assert!(gifts.is_empty());
            assert_eq!(brain.effective_turn_allocation(&v).gold_floor, gold);
        } else {
            assert_eq!(
                gifts,
                [&Order::GiveGold {
                    to: ENEMY,
                    amount: 10
                }]
            );
        }
    }
}

#[test]
fn gift_caps_savings_and_releases_them_for_defence() {
    use crate::operation::{Operation, OperationKind};
    let mut v = egypt_gift(0, 100);
    v.economy.gold = 110;
    v.economy.gold_per_turn.total = 5;
    let mut p = hard(&v);
    p.allocation.gold_floor = 11;
    assert_eq!(p.plan_coalition_gift(&[]), None);
    p.choose_missions();
    assert_eq!((p.age_card_savings, p.allocation.gold_floor), (100, 100));

    let mut p = hard(&v);
    p.decisions.operations = 1;
    p.campaigns.operation = Some(Operation::new(
        OperationKind::Defend {
            city: CityId(1),
            reserve: 0,
        },
        v.turn,
        5,
        2,
    ));
    assert_eq!(p.plan_coalition_gift(&[]), None);
    p.choose_missions();
    assert_eq!((p.age_card_savings, p.allocation.gold_floor), (0, 0));

    v.cities[0].is_capital = true;
    let mut p = hard(&v);
    p.ctx.threat[0] = 10000;
    assert_eq!(p.plan_coalition_gift(&[]), None);
    p.choose_missions();
    assert_eq!(p.allocation.gold_floor, 0);
}

#[test]
fn failed_gift_retries_with_a_legal_partner_and_visible_net_progress() {
    use legatum_core::diplomacy::{Relation, RelationState};
    let mut v = egypt_gift(0, 100);
    v.economy.gold = 100;
    assert_eq!(hard(&v).plan_coalition_gift(&[TeamId(2)]), None);
    assert_eq!(
        hard(&v).plan_coalition_gift(&[]),
        Some(Order::GiveGold {
            to: ENEMY,
            amount: 100
        })
    );
    // A surprise declaration prevents the transfer. Core reports unchanged gold and progress.
    v.turn += 1;
    v.diplomacy.relations.push(Relation {
        a: v.team,
        b: TeamId(2),
        state: RelationState::War,
        effective_turn: v.turn,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: Some(1),
        declarers: vec![TeamId(2)],
    });
    let mut p = hard(&v);
    assert_eq!(p.plan_coalition_gift(&[]), None);
    p.choose_missions();
    assert_eq!((p.age_card_savings, p.allocation.gold_floor), (0, 0));
    v.diplomacy.met.push(TeamId(3));
    let to = legatum_core::PlayerId(3);
    assert_eq!(
        hard(&v).plan_coalition_gift(&[]),
        Some(Order::GiveGold { to, amount: 100 })
    );
    // The recipient gave 30 back. Only the net 70 counts.
    v.turn += 1;
    v.economy.gold = 30;
    v.missions[0]
        .deeds
        .iter_mut()
        .find(|d| !d.done)
        .unwrap()
        .have = 70;
    assert_eq!(
        hard(&v).plan_coalition_gift(&[]),
        Some(Order::GiveGold { to, amount: 30 })
    );
}

#[test]
fn shared_gift_pays_the_larger_remainder_once_and_requires_missions() {
    let mut v = egypt_gift(0, 40);
    let mut second = egypt_gift(1, 60).missions.remove(0);
    let mut city = v.cities[0].clone();
    city.id = CityId(3);
    city.pos = off(8, 3);
    v.cities.push(city);
    second.city = Some(CityId(3));
    v.missions.push(second);
    v.economy.gold = 60;
    let mut p = hard(&v);
    let gift = p.plan_coalition_gift(&[]).unwrap();
    assert_eq!(
        gift,
        Order::GiveGold {
            to: ENEMY,
            amount: 60
        }
    );
    p.orders.push(gift);
    p.choose_missions();
    assert_eq!(
        (p.gold_left, p.age_card_savings, p.allocation.gold_floor),
        (0, 0, 0)
    );
    v.rule_experiments.missions = false;
    let off = hard(&v).plan_coalition_gift(&[]);
    v.missions.clear();
    assert_eq!(off, hard(&v).plan_coalition_gift(&[]));
}

#[test]
fn gift_purchases_survive_ineligible_payments_and_a_besieged_town() {
    use crate::Brain;
    use legatum_core::diplomacy::{Relation, RelationState};
    for (income, partner, siege) in [
        (10, true, false),
        (0, true, false),
        (-5, true, false),
        (10, false, false),
        (10, true, true),
    ] {
        let mut v = egypt_gift(0, 100);
        v.economy.gold = 900;
        v.economy.gold_per_turn.total = income;
        let mut board = ViewBuilder::new(18, 10)
            .faction(Faction::Egypt)
            .city_with_detail(1, ME, off(3, 3), 5)
            .city_with_detail(3, ME, off(10, 3), 5)
            .city(2, ENEMY, off(15, 3), 4);
        if siege {
            board = board.unit(3, ENEMY, UnitKind::Spearman, off(11, 3)).unit(
                4,
                ENEMY,
                UnitKind::Archer,
                off(11, 4),
            );
            v.diplomacy.met.push(TeamId(3));
        }
        if siege || !partner {
            v.diplomacy.relations.push(Relation {
                a: v.team,
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: v.turn,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            });
        }
        let board = board.build();
        v.cities = board.cities;
        v.units = board.units;
        v.cities[0].is_capital = true;
        v.cities[1].is_capital = false;
        for city in v.cities.iter_mut().filter(|c| c.owner == ME) {
            for option in &mut city.detail.as_mut().unwrap().options {
                if matches!(option.item, Item::Unit { .. }) {
                    option.buy_cost = Some(100);
                }
            }
        }
        let mut brain = crate::fixture::brain(&v, 42, AiDifficulty::Hard);
        let orders = brain.orders(&v);
        let floor = brain.effective_turn_allocation(&v).gold_floor;
        let buys: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::BuyItem {
                    city,
                    item: Item::Unit { .. },
                } => Some(*city),
                _ => None,
            })
            .collect();
        let payment = orders.iter().find_map(|o| match o {
            Order::GiveGold { amount, .. } => Some(*amount),
            _ => None,
        });
        let can_pay = partner && !siege && income > 0;
        assert_eq!(payment, can_pay.then_some(100));
        assert!(
            !buys.is_empty(),
            "income={income}, partner={partner}, siege={siege}, floor={floor}"
        );
        if siege {
            assert!(buys.contains(&CityId(3)), "town undefended: {buys:?}");
        }
    }
}

#[test]
fn a_nearly_funded_gift_keeps_its_city_but_stalled_work_yields() {
    // A five-turn alternative would beat either the old 22-turn forecast
    // or the corrected two turns with the old ten-turn idle penalty.
    for (gold, income, met, exposed, stop) in [
        (400, 20, true, false, false),
        (400, 20, true, true, false),
        (0, 20, true, true, true),
        (400, 20, false, true, true),
        (420, 20, true, false, false),
        (0, 20, true, false, true),
        (400, 0, true, false, true),
        (400, 20, false, false, true),
    ] {
        let mut v = egypt_gift(0, 420);
        v.turn = 47;
        v.economy.gold = gold;
        v.economy.gold_per_turn.total = income;
        if !met {
            v.diplomacy.met.clear();
        }
        let rival = egypt_gift(1, 80).missions.remove(0);
        offer(&mut v, rival.chapter, rival.route, 10);
        v.missions[1].cities[0].deeds = rival.deeds;
        let mut town = v.cities[0].clone();
        town.id = CityId(3);
        town.pos = off(10, 3);
        town.is_capital = false;
        v.cities.push(town);
        let mut p = hard(&v);
        if exposed {
            p.ctx.threat[1] = 10000;
        }
        if let Some(order) = p.plan_coalition_gift(&[]) {
            p.orders.push(order);
        }
        p.choose_missions();
        if exposed {
            assert_eq!((p.age_card_savings, p.allocation.gold_floor), (0, 0));
            assert!(!p.orders.iter().any(|o| matches!(o, Order::GiveGold { .. })));
        }
        assert_eq!(
            p.orders
                .iter()
                .any(|o| matches!(o, Order::PursueMission { city: None, .. })),
            stop,
            "{gold} gold, {income} per turn, met={met}"
        );
    }
}

#[test]
fn swiss_defence_reserve_is_not_gift_progress() {
    let gift = |d| matches!(d, Deed::Gift(_));
    let mut slots = Slot::all().filter(|s| {
        s.mission(Faction::Switzerland)
            .deeds
            .iter()
            .copied()
            .any(gift)
    });
    let mut v = mission_fixture(Faction::Switzerland, slots.next().unwrap(), gift);
    v.turn = 47;
    v.economy.gold = 100;
    v.economy.gold_per_turn.total = 20;
    v.missions[0]
        .deeds
        .iter_mut()
        .find(|p| !p.done)
        .unwrap()
        .need = 100;
    let rival = slots.next().unwrap();
    offer(&mut v, rival.chapter, rival.route, 10);
    let progress = &mut v.missions[1].cities[0].deeds[0];
    progress.done = false;
    progress.need = 90;
    let mut p = hard(&v);
    assert_eq!(p.ordinary_gold_reserve(), 100);
    assert_eq!(p.plan_coalition_gift(&[]), None);
    p.choose_missions();
    assert!(
        p.orders
            .iter()
            .any(|o| matches!(o, Order::PursueMission { city: None, .. }))
    );
}

#[test]
fn gift_forecast_excludes_committed_gold_and_strike_but_survives_defend() {
    use crate::operation::{Operation, OperationKind};
    let mut v = egypt_gift(0, 420);
    v.economy.gold = 900;
    for (kind, credit) in [
        (
            OperationKind::Defend {
                city: CityId(1),
                reserve: 400,
            },
            400,
        ),
        (
            OperationKind::Strike {
                against: TeamId(3),
                target: CityId(2),
                buy: true,
            },
            0,
        ),
    ] {
        let mut p = hard(&v);
        p.gold_left = 400;
        p.decisions.operations = 1;
        p.campaigns.operation = Some(Operation::new(kind, v.turn, 5, 2));
        assert_eq!(p.plan_coalition_gift(&[]), None);
        assert_eq!(p.gift_credit, credit);
    }
}
