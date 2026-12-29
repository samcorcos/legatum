use super::*;
use crate::diplomacy::{ActiveGptDeal, ActiveResourceDeal, RelationState};
use crate::resources::Resource;
use crate::rules::cities::tests::P2;
use crate::view::player_view;

const SPEARMAN: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Spearman,
};
const GRANARY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Granary,
};

/// `game` for a human of this people.
fn human(f: Faction) -> (GameState, CityId, CityId) {
    let (mut s, capital, town) = game();
    let p = s.player_mut(P0);
    (p.faction, p.is_human) = (f, true);
    (s, capital, town)
}

fn named(f: Faction, name: &str) -> Slot {
    Slot::all().find(|x| x.mission(f).name == name).unwrap()
}

fn pursue(x: Slot, city: Option<CityId>) -> Vec<Order> {
    vec![Order::PursueMission {
        chapter: x.chapter,
        route: x.route,
        city,
    }]
}

fn play(s: &GameState, orders: Vec<Order>) -> GameState {
    assert_eq!(validate_orders(s, P0, &orders), vec![]);
    resolve_turn(s, &BTreeMap::from([(P0, orders)])).0
}

fn peace(s: &mut GameState) {
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::Peace;
    }
}

fn explore_all(s: &mut GameState) {
    for i in 0..s.map.len() {
        s.player_mut(P0).explored.set(i);
    }
}

/// `s` with an enemy Spearman on `pos`, which P0 can't see.
fn with_hidden(s: &GameState, owner: PlayerId, pos: Hex) -> GameState {
    let mut hidden = s.clone();
    crate::game::spawn_unit(&mut hidden, owner, UnitKind::Spearman, pos);
    let v = player_view(&hidden, P0);
    assert!(!v.tiles[v.index(pos).unwrap()].visible);
    hidden
}

/// The advice a player reads and the orders they may give never tell of a unit they can't see.
#[test]
fn a_hidden_enemy_on_the_road_changes_no_advice() {
    let (mut s, capital, town) = human(Faction::Rome);
    // Not every technology: the last ones see the whole map.
    let known = TechId::ALL.into_iter().filter(|t| data::era_index(*t) <= 3);
    s.player_mut(P0).techs.extend(known);
    open_age(&mut s, 3);
    finish(&mut s, slot(1, 1), capital);
    s.cities.get_mut(&town).unwrap().walls_level = 1;
    crate::roads::connect(&mut s.map, at(4, 4), &[at(12, 4)]);
    explore_all(&mut s);
    let x = named(Faction::Rome, "Camp like a legion");
    let road = at(8, 4);
    assert!(s.map.is_road(road));
    let hidden = with_hidden(&s, P1, road);
    let offer = |s: &GameState| {
        let v = player_view(s, P0).missions;
        let m = v.into_iter().find(|m| m.chapter == x.chapter).unwrap();
        m.cities.into_iter().find(|c| c.city == town).unwrap()
    };
    assert!(offer(&s).deeds[1].done, "joined by the road they know");
    assert_eq!(offer(&hidden).next, None);
    assert_eq!(
        player_view(&s, P0).missions,
        player_view(&hidden, P0).missions
    );
    // What the city would make after the order, as later orders are checked against it.
    let planned = |s: &GameState| {
        let (errors, after) =
            rules::cities::validate_city_orders_projected(s, P0, &pursue(x, Some(town)));
        assert!(errors.is_empty());
        after.cities[&town].producing
    };
    assert_eq!(planned(&s), planned(&hidden));
    // The same while it is under way. The turn itself reads the true board.
    let [open, hidden] = [s, hidden].map(|mut s| {
        begin(&mut s, x, town);
        s
    });
    let missions = |s: &GameState| player_view(s, P0).missions;
    assert_eq!(missions(&open), missions(&hidden));
    let works = ProductionItem::Building {
        building: BuildingKind::Roadworks,
    };
    assert_eq!(play(&open, vec![]).cities[&town].producing, None);
    assert_eq!(play(&hidden, vec![]).cities[&town].producing, Some(works));
}

/// Imported Iron comes by road. A party to a deal is told when nothing arrives (user, 2026-12-28,
/// #3695), so no soldier is advised that the city can't be supplied for.
#[test]
fn a_cut_import_advises_no_soldier_that_needs_it() {
    let mut s = test_game(&[
        (Faction::Rome, 0),
        (Faction::Athens, 1),
        (Faction::India, 2),
    ]);
    s.setup.rule_experiments.missions = true;
    s.setup.deals = true;
    peace(&mut s);
    let war = [s.team_of(P0), s.team_of(P2)];
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if war.contains(&r.a) && war.contains(&r.b) {
            r.state = RelationState::War;
        }
    }
    found(&mut s, P0, at(3, 6));
    let town = found(&mut s, P0, at(3, 14));
    found(&mut s, P1, at(15, 6));
    found(&mut s, P2, at(15, 16));
    open_age(&mut s, 2);
    s.player_mut(P0).is_human = true;
    for p in [P0, P1] {
        let techs = [
            TechId::BronzeWorking,
            TechId::IronWorking,
            TechId::Mathematics,
        ];
        s.player_mut(p).techs.extend(crate::eras::era_techs(0));
        s.player_mut(p).techs.extend(techs);
    }
    s.map.get_mut(at(15, 6)).unwrap().resource = Some(Resource::Iron);
    crate::roads::connect(&mut s.map, at(3, 6), &[at(15, 6)]);
    explore_all(&mut s);
    let deal = ActiveResourceDeal {
        from: P1,
        to: P0,
        resource: Resource::Iron,
        amount: 1,
        turns_left: 10,
    };
    s.diplomacy.as_mut().unwrap().resource_deals.push(deal);
    let hidden = with_hidden(&s, P2, at(9, 6));
    let x = named(Faction::Rome, "Give land to the poor");
    let advised = |s: &GameState| {
        let next = player_view(s, P0)
            .missions
            .iter()
            .find(|m| (m.chapter, m.route) == (x.chapter, x.route))
            .and_then(|m| m.cities.iter().find(|c| c.city == town)?.next);
        let Some(item @ ProductionItem::Unit { unit }) = next else {
            assert!(next.is_none());
            return None;
        };
        let order = Order::SetProduction { city: town, item };
        assert!(rules::validate_orders(s, P0, &[order]).is_empty());
        crate::resources::unit_need(unit)
    };
    assert_eq!(advised(&s), Some(Resource::Iron));
    assert_eq!(advised(&hidden), None);
}

/// Rome's "Feed the city" saves what the empire earns: Gold per turn from a deal is left out as
/// far as it was really paid, and paying one is never a saving.
#[test]
fn gold_per_turn_from_a_deal_fills_no_hoard() {
    let (mut s, capital, _) = human(Faction::Rome);
    let x = named(Faction::Rome, "Feed the city");
    peace(&mut s);
    crate::roads::connect(&mut s.map, at(4, 4), &[at(4, 14)]);
    explore_all(&mut s);
    s.player_mut(P0).gold = 100;
    s.player_mut(P1).gold = 100;
    begin(&mut s, x, capital);
    let after = |s: &GameState, deals: &[(PlayerId, PlayerId)]| {
        let mut s = s.clone();
        for &(from, to) in deals {
            s.diplomacy.as_mut().unwrap().gpt_deals.push(ActiveGptDeal {
                from,
                to,
                gold_per_turn: 10,
                turns_left: 5,
            });
        }
        let s = play(&s, vec![]);
        let v = player_view(&s, P0).missions;
        let m = v.iter().find(|m| m.status == Status::Active).unwrap();
        (
            s.player(P0).gold,
            m.deeds[2].have,
            saved(&s, P0, record(&s, P0, x).unwrap()),
        )
    };
    let (gold, have, own) = after(&s, &[]);
    assert!(have > 0);
    assert_eq!(after(&s, &[(P1, P0)]), (gold + 10, have, own));
    assert_eq!(after(&s, &[(P0, P1)]), (gold - 10, 0, own - 10));
    assert_eq!(after(&s, &[(P1, P0), (P0, P1)]).2, own - 10);
    // A payer with no Gold pays nothing, and nothing is taken off.
    let mut broke = s.clone();
    broke.player_mut(P1).gold = 0;
    for i in 0..60 {
        crate::game::spawn_unit(&mut broke, P1, UnitKind::Spearman, at(i % 20, 16 + i / 20));
    }
    assert_eq!(after(&broke, &[(P1, P0)]), (gold, have, own));
    // Gold that only covers a debt never reached the treasury.
    s.player_mut(P0).gold = 0;
    s.player_mut(P0).missions.clear();
    begin(&mut s, x, capital);
    for i in 0..60 {
        crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(i % 20, 16 + i / 20));
    }
    assert_eq!(after(&s, &[]), (0, 0, 0));
    assert_eq!(after(&s, &[(P1, P0)]), (0, 0, 0));
}

/// The canal stands and the road is joined: the mission can still begin there, and scores a turn
/// later, never on the turn it begins.
#[test]
fn a_mission_begins_where_everything_is_already_done() {
    for is_human in [true, false] {
        let (mut s, capital, town) = human(Faction::Mongols);
        s.player_mut(P0).is_human = is_human;
        open_age(&mut s, 4);
        for chapter in 1..=2 {
            finish(&mut s, slot(chapter, 1), capital);
        }
        let x = named(Faction::Mongols, "Carry rice to the north");
        crate::landmarks::complete(&mut s, town, BuildingKind::GrandCanal, at(13, 4));
        s.player_mut(P0).great_work_completed = Some(BuildingKind::GrandCanal);
        crate::roads::connect(&mut s.map, at(4, 4), &[at(12, 4)]);
        explore_all(&mut s);
        assert_eq!(city_blocker(&s, P0, x, town), None);
        s.cities.get_mut(&town).unwrap().producing = Some(GRANARY);
        let vp = scoring::vp_total(&s, P0);
        let begun = play(&s, pursue(x, Some(town)));
        assert_eq!(status(&begun, P0, x), Status::Active);
        assert_eq!(begun.cities[&town].producing, Some(GRANARY));
        assert_eq!(scoring::vp_total(&begun, P0), vp);
        let v = player_view(&begun, P0).missions;
        let m = v.iter().find(|m| m.status == Status::Active).unwrap();
        assert!(m.deeds.iter().all(|d| d.done) && m.next.is_none());
        let last = play(&begun, vec![]);
        assert_eq!(status(&last, P0, x), Status::Scored);
        assert_eq!(scoring::vp_total(&last, P0), vp + 1);
    }
}

/// Beginning a mission moves one queued item to the front. Every other build waits its turn, and
/// is still there when the mission stops.
#[test]
fn a_mission_keeps_every_queued_build() {
    let (mut s, _, town) = human(Faction::Rome);
    let x = named(Faction::Rome, "Give land to the poor");
    let c = s.cities.get_mut(&town).unwrap();
    (c.population, c.producing) = (4, Some(GRANARY));
    c.production_queue = vec![SPEARMAN; 4];
    let line = |s: &GameState| {
        let c = &s.cities[&town];
        let mut line: Vec<_> = c.producing.into_iter().collect();
        line.extend(&c.production_queue);
        line
    };
    let kept = [SPEARMAN, GRANARY, SPEARMAN, SPEARMAN, SPEARMAN];
    let begun = play(&s, pursue(x, Some(town)));
    assert_eq!(line(&begun), kept);
    assert_eq!(line(&play(&begun, pursue(x, None))), kept);
    // A Spearman under way with more behind it is one of the player's builds too.
    s.cities.get_mut(&town).unwrap().producing = Some(SPEARMAN);
    let walls = named(Faction::Rome, "Camp like a legion");
    open_age(&mut s, 3);
    finish(&mut s, slot(1, 1), town);
    s.player_mut(P0).techs.insert(TechId::Masonry);
    let begun = play(&s, pursue(walls, Some(town)));
    let rest = &line(&begun)[1..];
    assert_eq!(rest, [SPEARMAN; 5], "{:?}", line(&begun));
}

/// Each Walls upgrade in the queue is a build of its own.
#[test]
fn a_mission_takes_one_walls_upgrade_from_the_queue() {
    let (mut s, _, town) = human(Faction::Rome);
    s.player_mut(P0).techs.extend(TechId::ALL);
    let x = Slot::all()
        .find(|x| x.mission(Faction::Rome).deeds.contains(&Deed::Fortify(1)))
        .unwrap();
    let up = ProductionItem::Building {
        building: BuildingKind::UpgradeWalls,
    };
    begin(&mut s, x, town);
    let c = s.cities.get_mut(&town).unwrap();
    c.walls_level = 1;
    c.production_queue = vec![up, up, GRANARY];
    let next = play(&s, vec![]);
    let c = &next.cities[&town];
    assert_eq!(c.producing, Some(up));
    assert_eq!(c.production_queue, [up, GRANARY]);
}

/// A project in the queue is the player's: the mission runs its own and gives the city back.
#[test]
fn a_queued_project_outlives_the_missions_own() {
    let (mut s, capital, _) = human(Faction::Mongols);
    s.player_mut(P0).techs.extend(TechId::ALL);
    let x = named(Faction::Mongols, "Seize the craftsmen");
    let science = ProductionItem::Project {
        project: IndustryProject::Science,
    };
    begin(&mut s, x, capital);
    let c = s.cities.get_mut(&capital).unwrap();
    c.production_queue = vec![science, GRANARY];
    let begun = play(&s, vec![]);
    assert_eq!(begun.cities[&capital].producing, Some(science));
    assert_eq!(begun.cities[&capital].production_queue, [science, GRANARY]);
    let stopped = play(&begun, pursue(x, None));
    assert_eq!(stopped.cities[&capital].producing, Some(science));
    assert_eq!(stopped.cities[&capital].production_queue, [GRANARY]);
    // Once the mission has had its turns, the same project is one the player picked.
    let mut done = s.clone();
    let r = done.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.counts[1] = 7;
    done.cities.get_mut(&capital).unwrap().producing = Some(science);
    done = play(&play(&done, vec![]), vec![]);
    assert_eq!(done.cities[&capital].producing, Some(science));
}

/// One of two is trained, the second is finished this turn: the city goes back to its queue.
#[test]
fn a_city_trains_no_more_than_its_mission_asks_for() {
    let (mut s, _, town) = human(Faction::Rome);
    let x = named(Faction::Rome, "Give land to the poor");
    s.cities.get_mut(&town).unwrap().population = 4;
    begin(&mut s, x, town);
    let cost = data::unit_stats_for(Faction::Rome, UnitKind::Spearman).cost;
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.counts[1] = 1;
    let c = s.cities.get_mut(&town).unwrap();
    c.producing = Some(SPEARMAN);
    c.production_stored = cost - 1;
    c.production_queue = vec![GRANARY];
    let next = play(&s, vec![]);
    assert_eq!(record(&next, P0, x).unwrap().counts[1], 2);
    assert_eq!(next.cities[&town].producing, Some(GRANARY));
    // With none counted before, the next one does start.
    s.player_mut(P0).missions.get_mut(&x.key()).unwrap().counts[1] = 0;
    assert_eq!(play(&s, vec![]).cities[&town].producing, Some(SPEARMAN));
}

/// The city finishes its Granary and turns to the Food project, which first runs next turn.
#[test]
fn a_project_counts_only_the_turns_it_ran() {
    let (mut s, _, town) = human(Faction::Switzerland);
    let x = named(Faction::Switzerland, "Open the pass");
    let known = TechId::ALL
        .into_iter()
        .filter(|t| data::era_index(*t) <= x.age());
    s.player_mut(P0).techs.extend(known);
    s.cities.get_mut(&town).unwrap().population = 3;
    begin(&mut s, x, town);
    let cost = data::building_stats_for(Faction::Switzerland, BuildingKind::Granary).cost;
    let c = s.cities.get_mut(&town).unwrap();
    c.producing = Some(GRANARY);
    c.production_stored = cost - 1;
    let food = ProductionItem::Project {
        project: IndustryProject::Food,
    };
    let ran = |s: &GameState| record(s, P0, x).unwrap().counts[1];
    s = play(&s, vec![]);
    assert_eq!((s.cities[&town].producing, ran(&s)), (Some(food), 0));
    for turn in 1..=7 {
        assert_eq!(s.cities[&town].producing, Some(food));
        s = play(&s, vec![]);
        assert_eq!(ran(&s), turn);
    }
    assert_ne!(s.cities[&town].producing, Some(food));
}

/// Beside what a mission does, a game without missions must not notice this module at all.
#[test]
fn a_game_without_missions_ignores_mission_records() {
    let (mut s, _, town) = human(Faction::Rome);
    s.setup.rule_experiments.missions = false;
    s.player_mut(P0).missions.clear();
    let c = s.cities.get_mut(&town).unwrap();
    c.production_queue = vec![SPEARMAN, GRANARY, SPEARMAN];
    for _ in 0..12 {
        assert!(player_view(&s, P0).missions.is_empty());
        assert_eq!(
            validate_orders(&s, P0, &pursue(slot(1, 1), Some(town))).len(),
            1
        );
        s = play(&s, vec![]);
        assert!(s.player(P0).missions.is_empty());
    }
    let json = serde_json::to_value(&s).unwrap();
    assert!(json["players"][0].get("missions").is_none());
}

#[test]
fn the_factory_points_to_a_later_mission_only_while_the_town_fits() {
    let (mut s, _, town) = human(Faction::Russia);
    let source = slot(4, 1);
    let target = slot(6, 1);
    finish(&mut s, source, town);
    s.turn = 2;
    award(&mut s, P0, town, source.mission(Faction::Russia).prize);
    s.cities.get_mut(&town).unwrap().population = 10;
    explore_all(&mut s);
    let hint = |s: &GameState, p| {
        player_view(s, p)
            .missions
            .into_iter()
            .find_map(|m| m.prize_use)
    };
    assert_eq!(status(&s, P0, target), Status::Locked);
    assert_eq!(
        hint(&s, P0).unwrap(),
        "You have the Factory for “Move the factories east”. Start at population 10 or less."
    );
    crate::roads::connect(&mut s.map, at(4, 4), &[at(12, 4)]);
    assert!(hint(&s, P0).unwrap().contains("Factory and road"));
    assert_eq!(hint(&s, P0), hint(&with_hidden(&s, P1, at(8, 4)), P0));
    assert_eq!(hint(&s, P1), None);
    s.cities.get_mut(&town).unwrap().population = 11;
    assert_eq!(hint(&s, P0), None);
    s.cities.get_mut(&town).unwrap().population = 10;
    s.turn += 1;
    assert_eq!(hint(&s, P0), None);
    s.turn -= 1;
    begin(&mut s, target, town);
    assert_eq!(hint(&s, P0), None);
    finish(&mut s, target, town);
    assert_eq!(hint(&s, P0), None);
}

#[test]
fn prizes_need_the_exact_building_in_the_same_city() {
    let (mut s, capital, _) = human(Faction::Aztecs);
    s.turn = 2;
    finish(&mut s, slot(6, 1), capital);
    // The later Research Lab needs a distant city, never this capital.
    let hint = |s: &GameState| {
        player_view(s, P0)
            .missions
            .into_iter()
            .find_map(|m| m.prize_use)
    };
    assert_eq!(hint(&s), None);
    let (mut s, _, town) = human(Faction::Switzerland);
    s.turn = 2;
    finish(&mut s, slot(3, 2), town);
    award(
        &mut s,
        P0,
        town,
        Prize::Building {
            building: BuildingKind::Bank,
        },
    );
    assert!(hint(&s).unwrap().contains("Bank for “Mint the franc”"));
}

#[test]
fn building_prizes_used_in_later_chapters() {
    let mut links = 0;
    for faction in Faction::ALL {
        for (source, mission) in deeds(faction) {
            if let Prize::Building { building } = mission.prize {
                links += deeds(faction)
                    .filter(|(s, m)| {
                        s.chapter > source.chapter && m.deeds.contains(&Deed::Build(building))
                    })
                    .count();
            }
        }
    }
    assert_eq!(links, 32, "recheck the prize links when editing a tree");
}

#[test]
fn buying_an_old_unit_remains_legal_but_no_longer_advances_muster() {
    let (mut s, _, town) = human(Faction::Rome);
    let x = named(Faction::Rome, "Give land to the poor");
    s.cities.get_mut(&town).unwrap().population = 4;
    s.player_mut(P0).gold = 2000;
    begin(&mut s, x, town);
    let purchase = |s: &GameState| {
        let next = play(
            s,
            vec![Order::BuyItem {
                city: town,
                item: SPEARMAN,
            }],
        );
        record(&next, P0, x).unwrap().counts[1]
    };
    assert_eq!(purchase(&s), 1);
    s.player_mut(P0).techs.extend(crate::eras::era_techs(0));
    assert_eq!(purchase(&s), 0);
}
