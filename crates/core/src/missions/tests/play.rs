use super::*;

const MELEE: Deed = Deed::Muster {
    class: UnitClass::Melee,
    units: 2,
};

/// A people's mission that asks for a deed like this, and its place.
fn mission_with(f: Faction, test: impl Fn(&Deed) -> bool) -> Slot {
    Slot::all()
        .find(|x| x.mission(f).deeds.iter().any(&test))
        .expect("a mission with the deed")
}

fn trained(city: CityId, unit: UnitKind) -> Event {
    Event::ProductionCompleted {
        city,
        owner: P0,
        item: ProductionItem::Unit { unit },
    }
}

/// A project never finishes, so a city left with one would never do anything else.
#[test]
fn stopping_or_moving_a_mission_gives_the_city_back_its_queue() {
    let (mut s, capital, town) = game();
    s.player_mut(P0).is_human = true;
    s.player_mut(P0).faction = Faction::Rome;
    s.player_mut(P0).techs.extend(TechId::ALL);
    let x = mission_with(Faction::Rome, |d| matches!(d, Deed::Work(..)));
    let project = x
        .mission(Faction::Rome)
        .deeds
        .iter()
        .find_map(|d| match d {
            Deed::Work(project, _) => Some(ProductionItem::Project { project: *project }),
            _ => None,
        })
        .unwrap();
    let mine = ProductionItem::Building {
        building: BuildingKind::Library,
    };
    for to in [None, Some(capital)] {
        let mut s = s.clone();
        begin(&mut s, x, town);
        let c = s.cities.get_mut(&town).unwrap();
        c.population = 6;
        c.producing = Some(project);
        c.production_queue = vec![mine];
        let seen = s.clone();
        apply_order(
            &mut s,
            &seen,
            P0,
            x.chapter,
            x.route,
            to,
            None,
            None,
            &mut Vec::new(),
        );
        assert_eq!(s.cities[&town].producing, Some(mine), "{to:?}");
    }
    // A build is finished, whatever becomes of the mission.
    begin(&mut s, x, town);
    s.cities.get_mut(&town).unwrap().producing = Some(mine);
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        x.chapter,
        x.route,
        None,
        None,
        None,
        &mut Vec::new(),
    );
    assert_eq!(s.cities[&town].producing, Some(mine));
}

/// Units march off as soon as they are trained, and the city stops at the number asked for.
#[test]
fn units_the_city_trains_count_wherever_they_go() {
    let (mut s, capital, town) = game();
    s.cities.get_mut(&town).unwrap().population = 5;
    let (mut r, m) = hand_made(&s, town, &[MELEE]);
    assert!(auto::next_item(&s, P0, &r, &m, None, &[]).is_some());
    let men = [
        trained(town, UnitKind::Spearman),
        trained(town, UnitKind::Archer),
        trained(capital, UnitKind::Spearman),
    ];
    count(&s, P0, &mut r, &m, &men);
    assert_eq!(progress(&s, P0, &r, 0, MELEE, None).have, 1);
    // A prize is not trained.
    let prize = Prize::Units {
        unit: UnitKind::Spearman,
        count: 2,
    };
    assert_eq!(award(&mut s, P0, town, prize), prize);
    count(&s, P0, &mut r, &m, &[]);
    assert_eq!(progress(&s, P0, &r, 0, MELEE, None).have, 1);
    count(&s, P0, &mut r, &m, &men[..1]);
    assert!(progress(&s, P0, &r, 0, MELEE, None).done);
    assert_eq!(auto::next_item(&s, P0, &r, &m, None, &[]), None);
}

#[test]
fn only_gold_the_empire_earned_fills_a_hoard() {
    let (mut s, _, town) = game();
    let hoard = Deed::Treasury(100);
    let x = slot(1, 1);
    let (r, m) = hand_made(&s, town, &[Deed::Treasury(100)]);
    s.player_mut(P0).missions.insert(x.key(), r);
    s.player_mut(P1).gold = 500;
    award(&mut s, P0, town, Prize::Gold { amount: 300 });
    crate::diplomacy::move_deal_gold(&mut s, Some((P1, P0, 200)), &mut Vec::new());
    let mut r = record(&s, P0, x).unwrap().clone();
    assert_eq!(progress(&s, P0, &r, 0, hoard, None).have, 0);
    s.player_mut(P0).gold += 100;
    count(&s, P0, &mut r, &m, &[]);
    s.player_mut(P0).gold = 0;
    assert!(progress(&s, P0, &r, 0, hoard, None).done, "it may be spent");
}

#[test]
fn growth_stays_done_once_reached() {
    let (mut s, _, town) = game();
    let (mut r, m) = hand_made(&s, town, &[Deed::Grow(2)]);
    let start = s.cities[&town].population;
    for (population, done) in [
        (start + 1, false),
        (start, false),
        (start + 2, true),
        (1, true),
    ] {
        s.cities.get_mut(&town).unwrap().population = population;
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(progress(&s, P0, &r, 0, m.deeds[0], None).done, done);
    }
}

/// Egypt stores no new Food while it builds, so its city must run the Grow project to grow.
#[test]
fn an_egyptian_city_grows_for_its_mission() {
    let (mut s, _, town) = game();
    let p = s.player_mut(P0);
    (p.is_human, p.faction) = (true, Faction::Egypt);
    let x = mission_with(Faction::Egypt, |d| matches!(d, Deed::Grow(_)));
    let known = TechId::ALL
        .into_iter()
        .filter(|t| data::era_index(*t) <= x.age());
    s.player_mut(P0).techs.extend(known);
    let deeds = x.mission(Faction::Egypt).deeds;
    let (i, need) = deeds
        .iter()
        .enumerate()
        .find_map(|(i, d)| match d {
            Deed::Grow(n) => Some((i, *n)),
            _ => None,
        })
        .unwrap();
    let start = s.cities[&town].population;
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        x.chapter,
        x.route,
        Some(town),
        None,
        None,
        &mut Vec::new(),
    );
    for _ in 0..120 {
        (s, _) = resolve_turn(&s, &BTreeMap::new());
        if s.cities[&town].population >= start + need {
            break;
        }
    }
    let done =
        record(&s, P0, x).is_none_or(|r| !r.active || progress(&s, P0, r, i, deeds[i], None).done);
    assert!(done, "population {start} -> {}", s.cities[&town].population);
    assert_ne!(
        s.cities[&town].producing,
        Some(ProductionItem::Project {
            project: IndustryProject::Grow
        }),
        "it stops growing for the mission"
    );
}

/// Retaking the city ends a second go and brings the VP back at once.
#[test]
fn retaking_the_city_ends_the_second_go() {
    let (mut s, _, town) = game();
    let third = found(&mut s, P0, at(12, 10));
    let x = slot(4, 1);
    finish(&mut s, x, town);
    s.cities.get_mut(&town).unwrap().owner = P1;
    update(&mut s, &mut Vec::new());
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        4,
        1,
        Some(third),
        None,
        None,
        &mut Vec::new(),
    );
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, x), Status::Active);
    s.cities.get_mut(&town).unwrap().owner = P0;
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert_eq!(status(&s, P0, x), Status::Scored);
    assert_eq!(record(&s, P0, x).unwrap().city, town);
    assert!(matches!(
        ev[..],
        [Event::MissionCompleted {
            again: true,
            prize: None,
            ..
        }]
    ));
}

/// A mission that names no wonder may ask another city for a different one. A wonder is never built
/// twice while it stands: lost, it must be retaken; razed, it can be raised again.
#[test]
fn an_empire_may_raise_several_wonders_but_never_the_same_one_twice() {
    let refused = |s: &GameState, city, b| {
        crate::economy::building_blocker(s, &s.cities[&city], b, true)
            .is_some_and(|why| why == "This empire has already built this wonder")
    };
    let (mut s, capital, town) = game();
    let (library, dam) = (BuildingKind::GreatLibrary, BuildingKind::MaribDam);
    let x = mission_with(s.player(P0).faction, |d| matches!(d, Deed::Wonder(None)));
    let tile = at(5, 4);
    crate::landmarks::complete(&mut s, capital, library, tile);
    if let Some(why) = city_blocker(&s, P0, x, town) {
        assert!(!why.contains("wonder"), "{why}");
    }
    begin(&mut s, x, town);
    assert!(refused(&s, town, library));
    assert!(!refused(&s, town, dam));
    s.map.get_mut(tile).unwrap().owner = Some(P1);
    assert!(refused(&s, town, library), "lost, it must be retaken");
    s.map.get_mut(tile).unwrap().landmark = None;
    assert!(!refused(&s, town, library), "razed, it can be raised again");
}

/// Which wonder and where is a choice for good, so the city leaves it to the player.
#[test]
fn the_player_places_the_wonder() {
    let (mut s, _, town) = game();
    s.player_mut(P0).techs.extend(TechId::ALL);
    let (r, m) = hand_made(&s, town, &[Deed::Wonder(None)]);
    assert_eq!(auto::next_item(&s, P0, &r, &m, None, &[]), None);
}

#[test]
fn a_city_byzantium_buys_is_bought_and_not_taken() {
    let (s, _, town) = game();
    let (mut r, m) = hand_made(&s, town, &[Deed::Buy(1)]);
    let bought = Event::CityBought {
        city: s.cities_of(P1).next().unwrap().id,
        buyer: P0,
        seller: P1,
        paid: 100,
    };
    count(&s, P0, &mut r, &m, &[bought]);
    assert_eq!(r.counts, [1]);
}

/// A level 2 veteran is enough here, only while the mission is under
/// way, and even one waiting on the spot cannot finish it on the turn it begins.
#[test]
fn a_level_two_veteran_founds_the_colonia_and_not_on_the_turn_it_begins() {
    let (mut s, capital, _) = game();
    s.player_mut(P0).faction = Faction::Rome;
    open_age(&mut s, 6);
    let x = mission_with(Faction::Rome, |d| *d == Deed::GreatDeed);
    for chapter in 1..x.chapter {
        finish(&mut s, slot(chapter, 1), capital);
    }
    for h in at(4, 14).within(2) {
        s.map.get_mut(h).unwrap().owner = Some(P1);
    }
    let host = found(&mut s, P0, at(4, 9));
    let c = s.cities.get_mut(&host).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    (c.walls_level, c.walls_upgrades) = (1, 1);
    let id = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(8, 14));
    s.units.get_mut(&id).unwrap().xp = rules::promotion::threshold(goals::COLONIA_LEVEL).unwrap();
    assert!(goals::colonia_site(&s, P0, at(8, 14)));
    assert!(!goals::founds_colonia(&s, &s.units[&id]), "no mission yet");
    crate::visibility::update_explored(&mut s);
    let pursue = Order::PursueMission {
        target: None,
        chapter: x.chapter,
        route: x.route,
        city: Some(host),
    };
    let orders = vec![pursue, Order::FoundCity { unit: id }];
    assert_eq!(validate_orders(&s, P0, &orders), vec![]);
    let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
    let colonia = next.player(P0).colonia_city.expect("founded");
    assert_eq!(status(&next, P0, x), Status::Active);
    let (last, _) = resolve_turn(&next, &BTreeMap::new());
    assert_eq!(status(&last, P0, x), Status::Scored);
    assert_eq!(record(&last, P0, x).unwrap().city, colonia);

    begin(&mut s, x, host);
    assert!(goals::founds_colonia(&s, &s.units[&id]));
}

#[test]
fn muster_counts_each_unit_in_its_era_and_keeps_earlier_credit() {
    let (mut s, _, town) = game();
    s.cities.get_mut(&town).unwrap().population = 5;
    let (mut r, m) = hand_made(&s, town, &[MELEE]);
    let old = trained(town, UnitKind::Spearman);
    let current = trained(town, UnitKind::Phalangite);
    let enter = |player| Event::EraEntered {
        player,
        era: 2,
        first: false,
    };
    s.player_mut(P0).techs.extend(crate::eras::era_techs(0));
    assert_eq!(s.era_of(P0), 1);
    // A purchase, then a free technology, then production of the same kind.
    let events = [old.clone(), enter(P0), old.clone(), enter(P1)];
    count(&s, P0, &mut r, &m, &events);
    assert_eq!(r.counts[0], 1);
    // No technology or Iron. Do not recommend another Spearman.
    assert_eq!(auto::next_item(&s, P0, &r, &m, None, &[]), None);
    count(&s, P0, &mut r, &m, &[old]);
    assert_eq!(r.counts[0], 1);
    count(&s, P0, &mut r, &m, &[current]);
    assert_eq!(r.counts[0], 2);
    assert!(qualifies_for_muster(UnitKind::Pikeman, UnitClass::Melee, 1));
    assert!(!qualifies_for_muster(
        UnitKind::Horseman,
        UnitClass::Mounted,
        7
    ));
    assert!(qualifies_for_muster(
        UnitKind::AutonomousArmour,
        UnitClass::Mounted,
        8
    ));
}

/// One build of Russia's Conscript gives two, and a Muster counts both (#5308, #5343).
#[test]
fn muster_counts_both_conscripts_of_one_build() {
    let (mut s, capital, _) = game();
    for (faction, ablated, expected) in [
        (Faction::Russia, true, 1),
        (Faction::Russia, false, 2),
        (Faction::Rome, false, 1),
    ] {
        s.player_mut(P0).faction = faction;
        s.setup.rule_experiments.faction_rules_off = if ablated {
            crate::experiments::FactionRuleSet::from_iter([
                crate::experiments::FactionRule::RussiaConscript,
            ])
        } else {
            crate::experiments::FactionRuleSet::EMPTY
        };
        let events = [trained(capital, UnitKind::Musketman)];
        assert_eq!(
            super::super::trained(&s, &events, P0, capital, UnitClass::Melee),
            expected,
            "{faction:?} ablated={ablated}"
        );
    }
}

#[test]
fn muster_hint_uses_the_games_unlock_and_materials() {
    let (mut s, _, town) = game();
    let (_, m) = hand_made(&s, town, &[MELEE]);
    for era in 0..3 {
        s.player_mut(P0).techs.extend(crate::eras::era_techs(era));
    }
    for (industry, unlock, material) in [
        (false, TechId::Gunpowder, "Niter"),
        (true, TechId::PikeAndShot, "Munitions"),
    ] {
        s.setup.rule_experiments.industry = industry;
        s.player_mut(P0).techs.remove(&unlock);
        let (index, hint) = text::muster(&s, P0, &m).unwrap();
        assert_eq!(index, 0);
        assert!(
            hint.contains(data::tech_name_in(s.setup.rule_experiments, unlock)),
            "{hint}"
        );
        assert!(hint.contains(material), "{hint}");
    }
}

#[test]
fn starting_a_mission_offers_the_same_wonder_sites_as_an_active_mission() {
    for f in Faction::ALL {
        let (mut s, capital, town) = game();
        let x = mission_with(f, |d| matches!(d, Deed::Wonder(_)));
        s.player_mut(P0).faction = f;
        s.player_mut(P0).is_human = true;
        s.player_mut(P0).techs.extend(TechId::ALL);
        open_age(&mut s, x.age());
        for prior in x.needs() {
            finish(&mut s, prior, capital);
        }
        s.map.get_mut(at(13, 4)).unwrap().terrain = Terrain::Hills;
        for id in [capital, town] {
            s.cities
                .get_mut(&id)
                .unwrap()
                .buildings
                .insert(BuildingKind::Bank);
        }
        let v = crate::view::player_view(&s, P0);
        let m = v
            .missions
            .iter()
            .find(|m| m.player == P0 && m.chapter == x.chapter && m.route == x.route)
            .unwrap();
        let host = m
            .cities
            .iter()
            .find(|c| c.blocker.is_none())
            .expect("eligible city");
        let city = host.city;
        let mut offered = Vec::new();
        for w in &host.wonders {
            let ProductionItem::Wonder { building, .. } = w.option.item else {
                panic!()
            };
            offered.push(w.option.item);
            offered.extend(w.other_sites.iter().map(|site| ProductionItem::Wonder {
                building,
                tile: site.tile,
            }));
        }
        assert!(!offered.is_empty(), "{f:?}");
        let orders = vec![
            Order::PursueMission {
                target: None,
                chapter: x.chapter,
                route: x.route,
                city: Some(city),
            },
            Order::SetProductionQueue {
                city,
                queue: vec![offered[0]],
            },
        ];
        let errors = validate_orders(&s, P0, &orders);
        assert!(errors.is_empty(), "{f:?}: {errors:?}");
        let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
        assert_eq!(next.cities[&city].producing, Some(offered[0]), "{f:?}");
        begin(&mut s, x, city);
        let active = crate::view::player_view(&s, P0);
        let detail = active
            .cities
            .iter()
            .find(|c| c.id == city)
            .unwrap()
            .detail
            .as_ref()
            .unwrap();
        let actual: Vec<_> = detail
            .options
            .iter()
            .map(|o| o.item)
            .filter(|o| data::is_great_work_item(*o))
            .collect();
        assert_eq!(offered, actual, "{f:?}");
    }
}

#[test]
fn a_mission_only_offers_wonders_the_city_can_place() {
    let (mut s, capital, town) = game();
    let f = Faction::Egypt;
    let x = mission_with(f, |d| matches!(d, Deed::Wonder(_)));
    s.player_mut(P0).faction = f;
    open_age(&mut s, x.age());
    for prior in x.needs() {
        finish(&mut s, prior, capital);
    }
    s.map.get_mut(at(13, 4)).unwrap().terrain = Terrain::Hills;
    let offered = |s: &GameState| {
        crate::view::player_view(s, P0)
            .missions
            .iter()
            .find(|m| m.player == P0 && m.chapter == x.chapter && m.route == x.route)
            .unwrap()
            .cities
            .iter()
            .find(|c| c.city == town)
            .unwrap()
            .wonders
            .len()
    };
    for id in [capital, town] {
        s.cities
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert(BuildingKind::Bank);
    }
    assert_eq!(offered(&s), 0, "missing Steam Power");
    s.player_mut(P0).techs.extend(TechId::ALL);
    assert_eq!(offered(&s), 1);
    let mut blocked = s.clone();
    blocked
        .cities
        .get_mut(&town)
        .unwrap()
        .buildings
        .remove(&BuildingKind::Bank);
    assert_eq!(offered(&blocked), 0, "missing Bank");
    let mut completed = s.clone();
    crate::landmarks::complete(&mut completed, capital, BuildingKind::SuezCanal, at(5, 4));
    assert_eq!(offered(&completed), 0, "already built");
    for tile in &mut s.map.tiles {
        if tile.city == Some(town) {
            tile.city = None;
        }
    }
    assert_eq!(offered(&s), 0, "no site");
}

#[test]
fn mission_wonder_forecasts_keep_progress_on_the_exact_tile() {
    let (mut base, capital, town) = game();
    let f = Faction::Mongols;
    base.player_mut(P0).faction = f;
    base.player_mut(P0).techs.extend(TechId::ALL);
    let x = mission_with(f, |d| matches!(d, Deed::Wonder(_)));
    open_age(&mut base, x.age());
    for prior in x.needs() {
        finish(&mut base, prior, capital);
    }
    let sites = landmarks::candidates(&base, &base.cities[&town], BuildingKind::GrandCanal);
    assert!(sites.len() > 2);
    for &saved in &sites[..2] {
        let mut s = base.clone();
        s.cities.get_mut(&town).unwrap().bank(saved, 160);
        let v = crate::view::player_view(&s, P0);
        let host = v
            .missions
            .iter()
            .find(|m| m.player == P0 && m.chapter == x.chapter && m.route == x.route)
            .unwrap()
            .cities
            .iter()
            .find(|c| c.city == town)
            .unwrap();
        let mut shown = Vec::new();
        for group in &host.wonders {
            let o = &group.option;
            let forecast = |item| (item, o.production_banked, o.production_stored, o.turns);
            shown.push(forecast(o.item));
            shown.extend(group.other_sites.iter().map(|site| {
                forecast(ProductionItem::Wonder {
                    building: BuildingKind::GrandCanal,
                    tile: site.tile,
                })
            }));
        }
        begin(&mut s, x, town);
        let active = crate::view::player_view(&s, P0);
        let detail = active
            .cities
            .iter()
            .find(|c| c.id == town)
            .unwrap()
            .detail
            .as_ref()
            .unwrap();
        let actual: Vec<_> = detail
            .options
            .iter()
            .filter(|o| sites.contains(&o.item))
            .map(|o| (o.item, o.production_banked, o.production_stored, o.turns))
            .collect();
        assert_eq!(shown, actual, "{saved:?}");
    }
}

#[test]
fn moving_the_mission_releases_the_old_wonder_before_the_new_build() {
    let (mut s, capital, town) = game();
    let other = found(&mut s, P0, at(12, 12));
    let f = Faction::Mongols;
    s.player_mut(P0).faction = f;
    s.player_mut(P0).techs.extend(TechId::ALL);
    let x = mission_with(f, |d| matches!(d, Deed::Wonder(_)));
    open_age(&mut s, x.age());
    for prior in x.needs() {
        finish(&mut s, prior, capital);
    }
    begin(&mut s, x, town);
    let old = landmarks::candidates(&s, &s.cities[&town], BuildingKind::GrandCanal)[0];
    s.cities.get_mut(&town).unwrap().producing = Some(old);
    let v = crate::view::player_view(&s, P0);
    let host = v
        .missions
        .iter()
        .find(|m| m.player == P0 && m.chapter == x.chapter && m.route == x.route)
        .unwrap()
        .cities
        .iter()
        .find(|c| c.city == other)
        .unwrap();
    let item = host.wonders[0].option.item;
    let orders = vec![
        Order::PursueMission {
            target: None,
            chapter: x.chapter,
            route: x.route,
            city: Some(other),
        },
        Order::SetProductionQueue {
            city: town,
            queue: vec![],
        },
        Order::SetProductionQueue {
            city: other,
            queue: vec![item],
        },
    ];
    assert!(validate_orders(&s, P0, &orders).is_empty());
    let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
    assert_ne!(next.cities[&town].producing, Some(old));
    assert_eq!(next.cities[&other].producing, Some(item));
}

/// India's mission asks for any wonder and a Factory. `queue` follows the wonder that finishes this
/// turn, with 20 Production to spare. Returns the state before the turn.
fn last_wonder(queue: Vec<ProductionItem>, factory: bool) -> (GameState, CityId, Slot) {
    let (mut s, capital, town) = game();
    s.player_mut(P0).faction = Faction::India;
    s.player_mut(P0).is_human = true;
    s.player_mut(P0).techs.extend(TechId::ALL);
    let x = mission_with(Faction::India, |d| matches!(d, Deed::Wonder(None)));
    open_age(&mut s, x.age());
    for prior in x.needs() {
        finish(&mut s, prior, capital);
    }
    if factory {
        let c = s.cities.get_mut(&town).unwrap();
        c.buildings.insert(BuildingKind::Factory);
    }
    begin(&mut s, x, town);
    // The player picks every build here.
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.auto = false;
    let dam = ProductionItem::Wonder {
        building: BuildingKind::MaribDam,
        tile: at(13, 4),
    };
    let cost = crate::economy::city_production_cost(&s, &s.cities[&town], dam);
    let c = s.cities.get_mut(&town).unwrap();
    c.producing = Some(dam);
    c.production_stored = cost + 20;
    c.production_queue = queue;
    (s, town, x)
}

fn canal() -> ProductionItem {
    ProductionItem::Wonder {
        building: BuildingKind::GrandCanal,
        tile: at(12, 5),
    }
}

fn told(events: &[Event]) -> Vec<&str> {
    (events.iter())
        .filter_map(|e| match e {
            Event::OrderFailed { reason, .. } => Some(reason.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_finished_mission_drops_its_other_wonders_and_keeps_the_rest_of_the_queue() {
    let none = BTreeMap::new();
    let library = ProductionItem::Building {
        building: BuildingKind::Library,
    };
    let arsenal = ProductionItem::Wonder {
        building: BuildingKind::VenetianArsenal,
        tile: at(11, 4),
    };
    let (s, town, x) = last_wonder(
        vec![
            canal(),
            library,
            arsenal,
            ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        ],
        true,
    );
    let (next, events) = resolve_turn(&s, &none);
    assert!(record(&next, P0, x).unwrap().scoring);
    let name = &s.cities[&town].name;
    assert_eq!(
        told(&events),
        [format!(
            "{name} skipped queued Grand Canal and Venetian Arsenal: the mission is done"
        )]
    );
    assert!(
        !(events.iter()).any(|e| matches!(e, Event::MegaprojectStarted { .. })),
        "a wonder dropped the turn it started was never news"
    );
    // What was left over went on with the next build.
    let c = &next.cities[&town];
    assert_eq!(c.producing, Some(library));
    assert_eq!(
        c.production_queue,
        [ProductionItem::Unit {
            unit: UnitKind::Spearman
        }]
    );
    assert!(c.production_banked.is_empty());
    assert!(c.production_stored >= 20, "{}", c.production_stored);
    let (after, events) = resolve_turn(&next, &none);
    assert_eq!(told(&events), [""; 0]);
    assert_ne!(after.cities[&town].producing, Some(canal()));

    // With nothing else queued it waits for the player's next choice.
    let (s, town, _) = last_wonder(vec![canal()], true);
    let (next, _) = resolve_turn(&s, &none);
    let c = &next.cities[&town];
    assert_eq!((c.producing, c.production_queue.len()), (None, 0));
    assert!(c.production_banked.is_empty() && c.production_stored >= 20);
}

#[test]
fn the_next_wonder_starts_while_the_mission_still_runs() {
    let (s, town, x) = last_wonder(vec![canal()], false);
    let (next, events) = resolve_turn(&s, &BTreeMap::new());
    assert!(record(&next, P0, x).unwrap().active);
    assert_eq!(next.cities[&town].producing, Some(canal()));
    assert_eq!(told(&events), [""; 0]);
    // Done later by its other deed, it frees what the second wonder had already taken in.
    let mut s = next;
    let c = s.cities.get_mut(&town).unwrap();
    c.buildings.insert(BuildingKind::Factory);
    let stored = c.production_stored;
    let (next, events) = resolve_turn(&s, &BTreeMap::new());
    let c = &next.cities[&town];
    assert_eq!(told(&events).len(), 1);
    assert_eq!(c.producing, None);
    assert!(c.production_banked.is_empty() && c.production_stored >= stored);
}

/// A game where `f`'s great-deed mission can begin in the capital or the town, with every
/// technology known.
fn before_the_deed(f: Faction) -> (GameState, CityId, CityId, Slot) {
    let (mut s, capital, town) = game();
    let x = mission_with(f, |d| *d == Deed::GreatDeed);
    s.player_mut(P0).faction = f;
    s.player_mut(P0).is_human = true;
    s.player_mut(P0).techs.extend(TechId::ALL);
    open_age(&mut s, x.age());
    for prior in x.needs() {
        finish(&mut s, prior, capital);
    }
    for id in [capital, town] {
        let c = s.cities.get_mut(&id).unwrap();
        c.population = 8;
        c.buildings
            .extend([BuildingKind::Market, BuildingKind::Library]);
        c.buildings.insert(BuildingKind::Walls);
        (c.walls_level, c.walls_upgrades) = (1, 1);
    }
    crate::visibility::update_explored(&mut s);
    (s, capital, town, x)
}

fn pursue(x: Slot, city: Option<CityId>) -> Order {
    Order::PursueMission {
        target: None,
        chapter: x.chapter,
        route: x.route,
        city,
    }
}

fn host_of(v: &crate::view::PlayerView, x: Slot) -> CityId {
    let m = (v.missions.iter())
        .find(|m| m.player == P0 && m.chapter == x.chapter && m.route == x.route)
        .unwrap();
    m.cities
        .iter()
        .find(|c| c.blocker.is_none())
        .unwrap_or_else(|| panic!("no city can host: {:?}", m.cities))
        .city
}

#[test]
fn only_the_owner_sees_the_station_and_exit_previews() {
    let (mut s, _, _, _) = before_the_deed(Faction::Mongols);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    let scout = crate::game::spawn_unit(&mut s, P0, UnitKind::Scout, at(4, 13));
    crate::visibility::update_explored(&mut s);
    let mine = crate::view::player_view(&s, P0);
    assert!(mine.deed_preview.is_some());
    let unit = mine.units.iter().find(|u| u.id == scout).unwrap();
    assert!(!unit.exit_path.as_ref().unwrap().is_empty());
    for view in [
        crate::view::player_view(&s, P1),
        crate::view::watched_view(&s, P0),
        crate::view::observer_view_for(&s, P0),
    ] {
        assert!(view.deed_preview.is_none());
        let unit = view.units.iter().find(|u| u.id == scout).unwrap();
        assert!(unit.exit_path.is_none());
    }
}

/// #5028: the Station, the Diwan and the Walls of Constantinople can be chosen the turn their
/// mission begins, exactly as an active mission offers them.
#[test]
fn a_mission_offers_its_landmark_on_the_turn_it_begins() {
    for (f, building) in [
        (Faction::Mongols, BuildingKind::YamRelayStation),
        (Faction::India, BuildingKind::ImperialDiwan),
        (Faction::Byzantium, BuildingKind::WallsOfConstantinople),
    ] {
        let (mut s, _, _, x) = before_the_deed(f);
        let is_it = |item: &ProductionItem| {
            matches!(item, ProductionItem::Building { building: b }
                | ProductionItem::Wonder { building: b, .. } if *b == building)
        };
        let v = crate::view::player_view(&s, P0);
        let host = host_of(&v, x);
        let preview = v
            .deed_preview
            .as_deref()
            .unwrap_or_else(|| panic!("{f:?}: no preview"));
        assert_eq!((preview.chapter, preview.route), (x.chapter, x.route));
        let offered: Vec<(CityId, crate::view::ProductionOption)> = preview
            .builds
            .iter()
            .flat_map(|b| b.options.iter().map(|w| (b.city, w)))
            .flat_map(|(city, w)| {
                let others = w.other_sites.iter().map(|site| {
                    let mut o = w.option.clone();
                    o.item = ProductionItem::Wonder {
                        building,
                        tile: site.tile,
                    };
                    o.wonder = Some(site.clone());
                    o
                });
                std::iter::once(w.option.clone())
                    .chain(others)
                    .map(|o| (city, o))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(!offered.is_empty(), "{f:?}");
        let (city, item) = (offered[0].0, offered[0].1.item);
        let orders = vec![
            pursue(x, Some(host)),
            Order::SetProductionQueue {
                city,
                queue: vec![item],
            },
        ];
        assert_eq!(validate_orders(&s, P0, &orders), vec![], "{f:?}");
        assert!(
            !validate_orders(&s, P0, &orders[1..]).is_empty(),
            "{f:?}: the landmark still needs its mission"
        );
        let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
        assert_eq!(next.cities[&city].producing, Some(item), "{f:?}");
        assert!(
            next.cities[&city].production_stored > 0,
            "{f:?}: work begins at once"
        );

        begin(&mut s, x, host);
        let active = crate::view::player_view(&s, P0);
        assert_eq!(active.deed_preview, None, "{f:?}: nothing left to preview");
        let actual: Vec<_> = active
            .cities
            .iter()
            .filter_map(|c| Some((c.id, c.detail.as_ref()?)))
            .flat_map(|(id, d)| d.options.iter().map(move |o| (id, o.clone())))
            .filter(|(_, o)| is_it(&o.item))
            .collect();
        assert_eq!(offered, actual, "{f:?}");
    }
}

/// A landmark that still needs something says what, instead of asking for the mission.
#[test]
fn a_landmark_that_needs_more_says_so_on_the_turn_its_mission_begins() {
    let (mut s, capital, town, x) = before_the_deed(Faction::India);
    s.cities
        .get_mut(&town)
        .unwrap()
        .buildings
        .remove(&BuildingKind::Market);
    let v = crate::view::player_view(&s, P0);
    let preview = v.deed_preview.as_deref().unwrap();
    assert_eq!((preview.chapter, preview.route), (x.chapter, x.route));
    let at = preview.builds.iter().find(|b| b.city == capital).unwrap();
    assert!(at.options.is_empty());
    assert_eq!(
        at.unavailable.as_ref().unwrap().reason,
        format!("Build a Revenue Office in {} first", s.cities[&town].name)
    );
}

/// Work on the Royal Tomb can be ordered with its mission, and resolves that turn.
#[test]
fn the_royal_tomb_starts_on_the_turn_its_mission_begins() {
    let (s, _, _, x) = before_the_deed(Faction::Egypt);
    let v = crate::view::player_view(&s, P0);
    assert_eq!(v.actions.tomb, None);
    let host = host_of(&v, x);
    let tomb = v.deed_preview.as_deref().unwrap().actions.tomb.clone();
    assert_eq!(tomb.expect("offered").blocker, None);
    let work = Order::Action {
        action: crate::orders::Action::Tomb { build: true },
    };
    assert!(!validate_orders(&s, P0, std::slice::from_ref(&work)).is_empty());
    let orders = vec![pursue(x, Some(host)), work.clone()];
    assert_eq!(validate_orders(&s, P0, &orders), vec![]);
    let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
    assert!(next.player(P0).tomb_work);
    assert_eq!(next.player(P0).tomb_turns, 1);

    // Stopping the mission stops the work, so the same turn cannot also order it.
    let mut s = next;
    s.player_mut(P0).tomb_work = false;
    assert!(!validate_orders(&s, P0, &[pursue(x, None), work]).is_empty());
}

/// There is nothing to lay over the view for a mission that is still locked.
#[test]
fn a_locked_deed_has_no_preview() {
    let (mut s, capital, _, x) = before_the_deed(Faction::Mongols);
    s.player_mut(P0).missions.clear();
    assert_eq!(crate::view::player_view(&s, P0).deed_preview, None);
    for prior in x.needs() {
        finish(&mut s, prior, capital);
    }
    assert!(crate::view::player_view(&s, P0).deed_preview.is_some());
}
