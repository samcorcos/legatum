//! What a second independent review reproduced on 2026-12-28.
use super::*;
use crate::view::player_view;

const GRANARY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Granary,
};

fn with(f: Faction, deed: impl Fn(&Deed) -> bool) -> Slot {
    Slot::all()
        .find(|x| x.mission(f).deeds.iter().any(&deed))
        .unwrap()
}

fn pursue(x: Slot, city: Option<CityId>) -> Order {
    Order::PursueMission {
        target: None,
        chapter: x.chapter,
        route: x.route,
        city,
    }
}

/// An empire of this people late in the game, with every earlier Age done.
fn late(f: Faction, x: Slot) -> (GameState, CityId, CityId) {
    let (mut s, capital, town) = game();
    s.player_mut(P0).faction = f;
    open_age(&mut s, x.age());
    for chapter in 1..x.chapter {
        finish(&mut s, slot(chapter, 1), capital);
    }
    (s, capital, town)
}

/// Whatever happened to the map since, the city that holds the wonder fits.
#[test]
fn the_city_with_the_wonder_always_fits_its_mission() {
    for f in Faction::ALL {
        let x = with(f, |d| matches!(d, Deed::Wonder(_)));
        let (mut s, capital, town) = late(f, x);
        let which = x.mission(f).deeds.iter().find_map(|d| match d {
            Deed::Wonder(which) => *which,
            _ => None,
        });
        let wonder = which.unwrap_or(BuildingKind::GreatLibrary);
        crate::landmarks::complete(&mut s, town, wonder, at(13, 4));
        // The capital fell; the next one is four tiles from the wonder's city.
        s.cities.get_mut(&capital).unwrap().owner = P1;
        let near = found(&mut s, P0, at(12, 8));
        for (id, is_capital) in [(capital, false), (near, true), (town, false)] {
            s.cities.get_mut(&id).unwrap().is_capital = is_capital;
        }
        s.cities.get_mut(&town).unwrap().population = 30;
        assert_eq!(city_blocker(&s, P0, x, town), None, "{f:?}");
        // A named wonder keeps its mission there; any other mission may raise a second one elsewhere.
        let named = city_blocker(&s, P0, x, near).is_some_and(|why| why.contains("already stands"));
        assert!(!named || which.is_some(), "{f:?}");
        // Nor when it is the capital itself.
        s.cities.get_mut(&near).unwrap().is_capital = false;
        s.cities.get_mut(&town).unwrap().is_capital = true;
        assert_eq!(city_blocker(&s, P0, x, town), None, "{f:?}");
        assert!(validate_orders(&s, P0, &[pursue(x, Some(town))]).is_empty());
        // A city still resisting waits, as for every mission.
        s.cities.get_mut(&town).unwrap().resistance = 2;
        assert!(city_blocker(&s, P0, x, town).is_some());
    }
}

/// `s` after P1 takes P0's city, which is then no capital, whoever holds it.
fn captured(s: &mut GameState, city: CityId, by: PlayerId) {
    let pos = {
        let c = s.cities.get_mut(&city).unwrap();
        (c.owner, c.is_capital) = (by, false);
        c.pos
    };
    for t in s.map.tiles.iter_mut().filter(|t| t.city == Some(city)) {
        t.owner = Some(by);
    }
    s.map.get_mut(pos).unwrap().owner = Some(by);
}

/// Losing the capital closes no pair, neither while it is gone nor once it is retaken: only a new
/// city becomes a capital, and there may be no room for one.
#[test]
fn a_lost_capital_closes_no_pair() {
    for f in Faction::ALL {
        let (mut s, capital, big) = late(f, slot(8, 1));
        let towns = [at(12, 10), at(19, 4), at(19, 10)].map(|h| found(&mut s, P0, h));
        s.cities.get_mut(&big).unwrap().population = 14;
        for x in Slot::all() {
            finish(&mut s, x, big);
            s.player_mut(P0).missions.get_mut(&x.key()).unwrap().scoring = false;
        }
        for held in ["yours", "lost", "retaken"] {
            if held != "yours" {
                captured(&mut s, capital, if held == "lost" { P1 } else { P0 });
                assert!(s.capital_of(P0).is_none());
            }
            let expect = if held == "lost" { big } else { capital };
            assert_eq!(home(&s, P0).unwrap().id, expect, "{f:?} {held}");
            let v = player_view(&s, P0);
            assert_eq!(home_in_view(&v), Some(expect));
            for chapter in 1..=CHAPTERS {
                // The others need a rival or a kind of land, with a capital or without.
                let plain: Vec<_> = (1..=ROUTES)
                    .map(|r| slot(chapter, r))
                    .filter(|x| always_open(x.mission(f)))
                    .collect();
                let open = plain.iter().any(|x| {
                    s.cities_of(P0).any(|c| {
                        check_order(&s, &s, P0, chapter, x.route, Some(c.id), None).is_ok()
                    })
                });
                assert!(
                    plain.is_empty() || open,
                    "{f:?} chapter {chapter}, capital {held}"
                );
            }
        }
        assert_eq!(towns.len(), 3);
    }
}

/// Without a capital, a refusal and the card name the city that counts as one.
#[test]
fn a_stand_in_for_the_capital_is_named() {
    let (mut s, capital, town) = game();
    let near = found(&mut s, P0, at(12, 8));
    s.cities.get_mut(&town).unwrap().population = 9;
    captured(&mut s, capital, P1);
    let name = s.cities[&town].name.clone();
    let why = |s: &GameState, c, site| site_blocker(s, P0, &s.cities[&c], site);
    assert_eq!(
        why(&s, near, Site::Distant(6)).unwrap(),
        format!("Only 4 tiles from {name}, needs 6")
    );
    let counts = format!("{name} counts as your capital");
    assert_eq!(why(&s, town, Site::Distant(6)).unwrap(), counts);
    assert_eq!(why(&s, town, Site::Provincial).unwrap(), counts);
    assert_eq!(
        why(&s, near, Site::Capital).unwrap(),
        format!("Only in {name}, which counts as your capital")
    );
    assert_eq!(why(&s, town, Site::Capital), None);
    let named = |s: &GameState| {
        let v = player_view(s, P0).missions;
        v.iter().find_map(|m| m.stand_in)
    };
    assert_eq!(named(&s), Some(town));
    s.cities.get_mut(&town).unwrap().is_capital = true;
    assert_eq!(named(&s), None);
}

/// A road to the old home still counts when the home moves, and the deed never goes back and
/// forth with the size of two cities. A road cut under the same home does count as cut.
#[test]
fn a_road_stays_done_when_the_home_moves() {
    let (mut s, capital, town) = game();
    let other = found(&mut s, P0, at(12, 10));
    let m = Mission {
        name: "Test",
        why: "",
        prize: Prize::Gold { amount: 1 },
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Road],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    let mut turn = |s: &GameState| {
        count(s, P0, &mut r, &m, &[]);
        progress(s, P0, &r, 0, Deed::Road, None).done
    };
    assert!(!turn(&s));
    let bare = s.map.clone();
    crate::roads::connect(&mut s.map, at(4, 4), &[at(12, 4)]);
    let roads = s.map.clone();
    assert!(turn(&s));
    s.map = bare;
    assert!(!turn(&s), "cut");
    s.map = roads;
    assert!(turn(&s));
    captured(&mut s, capital, P1);
    for (big, small) in [(other, town), (town, other), (other, town)] {
        s.cities.get_mut(&big).unwrap().population = 9;
        s.cities.get_mut(&small).unwrap().population = 3;
        assert_eq!(home(&s, P0).unwrap().id, big);
        assert!(turn(&s));
    }
}

/// Once begun, a mission does not ask again where the home is, and one that scores for holding
/// its city keeps scoring.
#[test]
fn a_moved_home_takes_nothing_back() {
    let (mut s, capital, town) = late(Faction::Russia, slot(5, 1));
    let held = slot(4, 1);
    finish(&mut s, held, town);
    let running = Slot::all()
        .find(|x| matches!(x.mission(Faction::Russia).site, [Site::Distant(_), ..]))
        .unwrap();
    begin(&mut s, running, town);
    s.cities.get_mut(&town).unwrap().population = 20;
    captured(&mut s, capital, P1);
    assert_eq!(home(&s, P0).unwrap().id, town);
    for _ in 0..3 {
        update(&mut s, &mut Vec::new());
        assert_eq!(status(&s, P0, held), Status::Scored);
        assert_ne!(status(&s, P0, running), Status::Available);
    }
}

/// A great deed that stands in a city can't be done twice either: Rome's Colonia when the rival's
/// border has drawn back.
#[test]
fn the_city_with_the_great_deed_always_fits_its_mission() {
    let x = with(Faction::Rome, |d| *d == Deed::GreatDeed);
    let (mut s, capital, town) = late(Faction::Rome, x);
    assert_eq!(x.mission(Faction::Rome).site, [Site::Frontier(4)]);
    assert!(city_blocker(&s, P0, x, town).is_some());
    s.player_mut(P0).colonia_city = Some(town);
    assert!(goals::met(&s, P0));
    assert_eq!(city_blocker(&s, P0, x, town), None);
    assert!(city_blocker(&s, P0, x, capital).is_some());
}

/// The Inca use no Gold: a prize that can't be handed over is Food for the mission's city.
#[test]
fn an_inca_prize_is_never_gold() {
    let (mut s, _, town) = late(Faction::Inca, slot(1, 1));
    // No room for the units.
    for h in at(12, 4).within_iter(2) {
        s.map.get_mut(h).unwrap().terrain = Terrain::Ocean;
    }
    let granary = BuildingKind::Granary;
    s.cities.get_mut(&town).unwrap().buildings.insert(granary);
    let before = (s.player(P0).gold, s.cities[&town].food_stored);
    let mut paid = 0;
    for x in Slot::all() {
        let prize = x.mission(Faction::Inca).prize;
        let amount = prize_price(Faction::Inca, prize);
        paid += amount;
        assert_eq!(award(&mut s, P0, town, prize), Prize::Food { amount });
    }
    let hall = Prize::Building { building: granary };
    for prize in [hall, Prize::Gold { amount: 90 }] {
        let amount = prize_price(Faction::Inca, prize);
        paid += amount;
        assert_eq!(award(&mut s, P0, town, prize), Prize::Food { amount });
    }
    assert_eq!(
        (s.player(P0).gold, s.cities[&town].food_stored),
        (before.0, before.1 + paid)
    );
    assert_eq!(
        text::prize(Faction::Inca, Prize::Food { amount: 1264 }),
        "1,264 Food"
    );
    // With the peoples' own rules switched off they use Gold like everybody else.
    s.setup.rule_experiments.faction_rules_off =
        crate::experiments::FactionRuleSet::parse_list("inca_mita").unwrap();
    let gold = Prize::Gold { amount: 90 };
    assert_eq!(award(&mut s, P0, town, gold), gold);
}

/// A prize stops at the treasury's cap, and only what came in is left out of a hoard.
#[test]
fn a_prize_never_fills_the_treasury_past_its_cap() {
    let (mut s, capital, town) = late(Faction::Switzerland, slot(5, 2));
    let hoard = with(Faction::Switzerland, |d| matches!(d, Deed::Treasury(_)));
    begin(&mut s, hoard, capital);
    s.player_mut(P0).gold = crate::validation::MAX_GOLD - 100;
    let own = |s: &GameState| saved(s, P0, record(s, P0, hoard).unwrap());
    let earned = own(&s);
    let prize = Prize::Gold { amount: 800 };
    assert_eq!(award(&mut s, P0, town, prize), Prize::Gold { amount: 100 });
    assert_eq!(s.player(P0).gold, crate::validation::MAX_GOLD);
    assert_eq!(own(&s), earned);
}

/// The screens show the total to reach as the treasury, less the Gold saved, plus the Gold asked
/// for. Spending leaves that total alone, a gift raises it, and a total once reached stays done.
#[test]
fn a_hoard_has_one_total_to_reach() {
    let (mut s, capital, _) = late(Faction::Switzerland, slot(5, 2));
    let hoard = with(Faction::Switzerland, |d| matches!(d, Deed::Treasury(_)));
    s.player_mut(P0).gold = 160;
    begin(&mut s, hoard, capital);
    let deed = hoard
        .mission(Faction::Switzerland)
        .deeds
        .iter()
        .position(|d| matches!(d, Deed::Treasury(_)))
        .unwrap();
    let shown = |s: &GameState| {
        let r = record(s, P0, hoard).unwrap();
        let d = hoard.mission(Faction::Switzerland).deeds[deed];
        progress(s, P0, r, deed, d, None)
    };
    let total = |s: &GameState| {
        let d = shown(s);
        s.player(P0).gold - d.saved.unwrap_or(d.have) + d.need
    };
    let need = shown(&s).need;
    assert_eq!(total(&s), 160 + need);
    s.player_mut(P0).gold = 40;
    assert_eq!(total(&s), 160 + need);
    unearned(&mut s, P0, 50);
    s.player_mut(P0).gold += 50;
    assert_eq!(total(&s), 210 + need);
    s.player_mut(P0).gold = 210 + need;
    assert!(shown(&s).done);
}

/// The player's fifty builds all stay when the mission's work goes ahead of them, and the longer
/// queue can be reordered but never made longer still.
#[test]
fn a_full_queue_still_takes_a_mission() {
    let (mut s, _, town) = late(Faction::Rome, slot(1, 1));
    s.player_mut(P0).is_human = true;
    let x = Slot::all()
        .find(|x| x.mission(Faction::Rome).name == "Give land to the poor")
        .unwrap();
    let c = s.cities.get_mut(&town).unwrap();
    (c.population, c.producing) = (4, None);
    let archer = ProductionItem::Unit {
        unit: UnitKind::Archer,
    };
    // Keep the mission’s Spearman in era without requiring a strategic deposit.
    assert_eq!(s.era_of(P0), 0);
    let mine = vec![archer; 50];
    let queue = |queue: &[ProductionItem]| Order::SetProductionQueue {
        city: town,
        queue: queue.to_vec(),
    };
    let begin = pursue(x, Some(town));
    let next = player_view(&s, P0)
        .missions
        .iter()
        .find(|m| (m.chapter, m.route) == (x.chapter, x.route))
        .and_then(|m| m.cities.iter().find(|c| c.city == town)?.next)
        .expect("it has work");
    let line: Vec<_> = [next].into_iter().chain(mine.clone()).collect();
    let orders = [queue(&mine), begin.clone(), queue(&line)];
    assert_eq!(validate_orders(&s, P0, &orders), vec![]);
    // The app's queue and the engine's own are the same.
    for orders in [&orders[..], &orders[..2]] {
        let after = resolve_turn(&s, &BTreeMap::from([(P0, orders.to_vec())])).0;
        let c = &after.cities[&town];
        assert_eq!((c.producing, c.production_queue.len()), (Some(next), 50));
        let mut turned = line.clone();
        turned.swap(0, 1);
        assert_eq!(validate_orders(&after, P0, &[queue(&turned)]), vec![]);
        turned.push(GRANARY);
        assert_eq!(validate_orders(&after, P0, &[queue(&turned)]).len(), 1);
    }
    // Without a mission fifty is the most, as in every game.
    assert_eq!(validate_orders(&s, P0, &[queue(&line)]).len(), 1);
}

/// FNV-1a over what a saved record depends on: which deeds each slot of each tree has, in order.
fn digest() -> u64 {
    let mut words = String::new();
    for f in Faction::ALL {
        for x in Slot::all() {
            words += &format!("{f:?} {} {:?}\n", x.key(), x.mission(f).deeds);
        }
    }
    words.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The trees of each edition, oldest first. Add a line for a new edition; never change an old one.
const EDITIONS: [u64; 7] = [
    0x23e5_43c9_9dd3_d58c,
    0xfd5e_b12c_875a_9741,
    0xdf07_9ded_1c7c_ec58,
    0x708a_b4d5_c800_3574,
    0x4372_e801_0ed2_545d,
    0x4376_3128_93fd_977c,
    0x8e60_b202_0536_f914,
];

#[test]
fn the_edition_changes_with_the_deeds() {
    assert_eq!(
        EDITIONS.len(),
        EDITION as usize,
        "one line for each edition"
    );
    assert_eq!(
        *EDITIONS.last().unwrap(),
        digest(),
        "A deed or a slot of a mission tree changed, so saved games would be misread. Raise \
         `missions::EDITION` and add {:#x} at the end of `EDITIONS`; leave the older lines alone.",
        digest()
    );
}

/// Counts are kept by the deed's place, so another edition's game is refused, not misread.
#[test]
fn only_a_game_of_these_trees_is_read() {
    let check = crate::validation::check_state;
    let setup = crate::state::GameSetup::standard(7, [Faction::India, Faction::Rome]);
    let s = crate::new_game(&setup);
    let json = serde_json::to_value(&s).unwrap();
    assert_eq!(json["mission_edition"], EDITION);
    assert_eq!(check(&s), Ok(()));
    for edition in [None, Some(EDITION + 1)] {
        let mut old = json.clone();
        match edition {
            Some(n) => old["mission_edition"] = n.into(),
            None => drop(old.as_object_mut().unwrap().remove("mission_edition")),
        }
        let old: GameState = serde_json::from_value(old).unwrap();
        assert_eq!(check(&old), Err(WRONG_EDITION.into()));
    }
}
