//! Provinces (#4107): who runs which city, what a governor picks, and its boost.

use crate::events::Event;
use crate::game::blank_game;
use crate::governor;
use crate::hex::Hex;
use crate::orders::Order;
use crate::provinces::*;
use crate::resources::Resource;
use crate::rules::battle;
use crate::state::{GameSetup, GameState, Map};
use crate::{economy, player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn world(faction: Faction) -> GameState {
    let mut setup = GameSetup::all_ai(7);
    (setup.width, setup.height) = (48, 30);
    setup.barbarians = false;
    setup.rule_experiments.start_met = true;
    setup.players.truncate(2);
    setup.players[0].faction = faction;
    setup.players[0].is_human = true;
    setup.players[1].faction = Faction::Germany;
    let mut s = blank_game(&setup, Map::new(48, 30, Terrain::Grassland));
    add_city(&mut s, FOE, (45, 27), 3);
    s
}

fn add_city(s: &mut GameState, owner: PlayerId, at: (i32, i32), pop: i32) -> CityId {
    let at = Hex::from_offset(at.0, at.1);
    let id = s.alloc_city_id();
    let first = !s.cities.values().any(|c| c.founder == owner);
    s.cities.insert(
        id,
        crate::state::City {
            population: pop,
            ..crate::rules::test_support::bare_city(id, owner, at, first)
        },
    );
    for h in at.within(1) {
        if let Some(t) = s.map.get_mut(h) {
            (t.owner, t.city) = (Some(owner), Some(id));
        }
    }
    id
}

/// Five hand-run cities along the top, then province cities at `rest`.
fn empire(rest: &[(i32, i32)]) -> (GameState, Vec<CityId>, Vec<CityId>) {
    let mut s = world(Faction::Rome);
    let hand = (0..5)
        .map(|i| add_city(&mut s, ME, (3 + 3 * i, 3), 4))
        .collect::<Vec<_>>();
    reconcile(&mut s, &mut vec![]);
    let rest = rest.iter().map(|at| add_city(&mut s, ME, *at, 4)).collect();
    reconcile(&mut s, &mut vec![]);
    (s, hand, rest)
}

fn play(s: &GameState, orders: Vec<Order>) -> (GameState, Vec<Event>) {
    assert_eq!(validate_orders(s, ME, &orders), Vec::new());
    resolve_turn(s, &BTreeMap::from([(ME, orders)]))
}

fn war(s: &mut GameState, on: bool) {
    use crate::diplomacy::RelationState::{Peace, War};
    let teams = (s.team_of(ME), s.team_of(FOE));
    let d = s.diplomacy.as_mut().unwrap();
    let r = d
        .relations
        .iter_mut()
        .find(|r| (r.a, r.b) == crate::diplomacy::pair(teams.0, teams.1));
    r.unwrap().state = if on { War } else { Peace };
}

const LIBRARY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Library,
};
const FORGE: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Forge,
};

#[test]
fn five_cities_by_hand_then_provinces_of_five_by_distance() {
    // Six cities in reach of each other fill one province and begin another; a far one stands alone.
    let near = [(5, 9), (8, 9), (11, 9), (14, 9), (17, 9), (17, 12)];
    let mut at = near.to_vec();
    at.push((40, 9));
    let (s, hand, rest) = empire(&at);
    let own = &s.player(ME).provinces;
    assert_eq!(own.hand_run, hand);
    let sizes: Vec<usize> = own.provinces.iter().map(|p| p.cities.len()).collect();
    assert_eq!(sizes, [5, 1, 1]);
    assert_eq!(own.provinces[0].cities, rest[..5]);
    assert_eq!(own.provinces[0].name, "Gallia Narbonensis");
    // Nothing moves on its own.
    let mut again = s.clone();
    reconcile(&mut again, &mut vec![]);
    assert_eq!(again.player(ME).provinces, s.player(ME).provinces);
}

#[test]
fn the_settler_preview_matches_what_founding_does() {
    let (s, ..) = empire(&[(5, 9)]);
    let view = player_view(&s, ME);
    for at in [(9, 9), (12, 9), (30, 20)] {
        let preview = joins(&view, Hex::from_offset(at.0, at.1)).unwrap();
        let mut after = s.clone();
        let id = add_city(&mut after, ME, at, 1);
        reconcile(&mut after, &mut vec![]);
        let p = province_of(&after, &after.cities[&id]).unwrap();
        match preview {
            Joins::Province { id, name } => assert_eq!((id, &name), (p.id, &p.name)),
            Joins::NewProvince { name } => {
                assert_eq!(p.cities, [id]);
                assert_eq!(name.as_deref(), Some(p.name.as_str()));
            }
            Joins::HandRun => panic!("five cities are already run by hand"),
        }
    }
    let fresh = world(Faction::Rome);
    let at = Hex::from_offset(9, 9);
    assert_eq!(joins(&player_view(&fresh, ME), at), Some(Joins::HandRun));
}

#[test]
fn the_governor_builds_faster_and_the_player_does_not() {
    let (mut s, hand, rest) = empire(&[(5, 9)]);
    s.player_mut(ME).techs.insert(TechId::Writing);
    let (s, _) = play(&s, vec![]);
    let c = &s.cities[&rest[0]];
    let item = c.producing.expect("the governor never leaves a city idle");
    assert_eq!(c.governor_pick, Some(item));
    let plain = |s: &GameState| {
        let mut c = s.cities[&rest[0]].clone();
        c.governor_pick = None;
        economy::city_yield_totals(s, &c, c.producing, None).production
    };
    let made = |s: &GameState| {
        let c = &s.cities[&rest[0]];
        economy::city_yields(s, c)
    };
    let y = made(&s);
    assert_eq!(y.total.production, plain(&s) + boost(plain(&s)));
    assert!(y.sources.iter().any(|y| y.label.contains("Governor")));
    // Hand-run cities wait for the player.
    assert_eq!(s.cities[&hand[0]].producing, None);

    // Ordering the very same item makes it the player's.
    let order = Order::SetProduction {
        city: rest[0],
        item,
    };
    let (s, _) = play(&s, vec![order]);
    if s.cities[&rest[0]].producing == Some(item) {
        assert_eq!(s.cities[&rest[0]].governor_pick, None);
        assert_eq!(made(&s).total.production, plain(&s));
    }
}

#[test]
fn a_governors_project_is_boosted_and_gives_way_to_the_players_queue() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    let city = rest[0];
    let project = ProductionItem::Project {
        project: IndustryProject::Gold,
    };
    let c = s.cities.get_mut(&city).unwrap();
    (c.producing, c.governor_pick) = (Some(project), Some(project));
    assert!(boosted(&s.cities[&city], Some(project)));
    s.player_mut(ME).techs.insert(TechId::Writing);
    s.cities.get_mut(&city).unwrap().production_queue = vec![LIBRARY];
    let (s, _) = play(&s, vec![]);
    let c = &s.cities[&city];
    assert_eq!((c.producing, c.governor_pick), (Some(LIBRARY), None));
}

/// The Mongols' tank brigade, whose work is a Gold project, begun in a province city.
#[test]
fn a_mission_takes_over_what_the_governor_was_already_making() {
    use crate::missions::{Deed, Slot};
    let slot = Slot::all()
        .find(|s| {
            let m = s.mission(Faction::Mongols);
            matches!(
                m.deeds,
                [Deed::Subsidy(_), Deed::Work(IndustryProject::Gold, _)]
            )
        })
        .unwrap();
    let [gold, science] = [IndustryProject::Gold, IndustryProject::Science]
        .map(|project| ProductionItem::Project { project });
    let mut s = world(Faction::Mongols);
    let ids: Vec<CityId> = (0..6)
        .map(|i| add_city(&mut s, ME, (3 + 3 * i, 3 + 3 * (i / 5)), 4))
        .collect();
    reconcile(&mut s, &mut vec![]);
    let city = ids[5];
    assert!(s.player(ME).provinces.of(city).is_some());
    for t in TechId::ALL {
        s.player_mut(ME).techs.insert(t);
    }
    s.world_age = slot.age();
    for before in Slot::all().filter(|b| b.chapter < slot.chapter) {
        s.player_mut(ME).missions.insert(
            before.key(),
            serde_json::from_value(serde_json::json!({
                "city": ids[0], "city_name": "", "base_population": 1, "counts": [], "started": 1, "done": 1, "scoring": true
            }))
            .unwrap(),
        );
    }
    let c = s.cities.get_mut(&city).unwrap();
    (c.producing, c.governor_pick) = (Some(gold), Some(gold));
    // The view says what the project makes with the governor's boost, and without it.
    let detail = |s: &GameState| {
        let v = player_view(s, ME);
        v.cities
            .into_iter()
            .find(|c| c.id == city)
            .unwrap()
            .detail
            .unwrap()
    };
    let mut plain = s.clone();
    plain.cities.get_mut(&city).unwrap().governor_pick = None;
    let (with, without) = (detail(&s), detail(&plain));
    let normal = with.normal_speed.as_ref().unwrap();
    assert!(with.governed && with.yields != normal.yields);
    assert_eq!(
        (&normal.yields, normal.turns),
        (&without.yields, without.turns_to_complete)
    );
    assert_eq!(without.normal_speed, None);
    let begin = Order::PursueMission {
        target: None,
        chapter: slot.chapter,
        route: slot.route,
        city: Some(city),
    };
    // Taken over by the player in the same turn, the city still keeps the mission's project.
    let swap = vec![
        Order::JoinProvince { city: ids[0] },
        begin.clone(),
        Order::RunByHand { city: Some(city) },
    ];
    assert!(validate_orders(&s, ME, &swap).is_empty());
    let (taken, _) = play(&s, swap);
    assert!(taken.player(ME).provinces.hand_run.contains(&city));
    assert_eq!(taken.cities[&city].producing, Some(gold));
    assert_eq!(taken.player(ME).missions[&slot.key()].counts[1], 1);

    let (mut s, _) = play(&s, vec![begin]);
    let c = &s.cities[&city];
    assert_eq!((c.producing, c.governor_pick), (Some(gold), None));
    let ran = |s: &GameState| s.player(ME).missions[&slot.key()].counts[1];
    assert_eq!(ran(&s), 1, "the first turn counts");

    // A governor's project gives way at once, so that turn counts too.
    let c = s.cities.get_mut(&city).unwrap();
    (c.producing, c.governor_pick) = (Some(science), Some(science));
    let (s, _) = play(&s, vec![]);
    let c = &s.cities[&city];
    assert_eq!((c.producing, c.governor_pick), (Some(gold), None));
    assert_eq!(ran(&s), 2);
}

#[test]
fn an_empty_queue_hands_the_city_back() {
    let (s, _, rest) = empire(&[(5, 9)]);
    let clear = Order::SetProductionQueue {
        city: rest[0],
        queue: vec![],
    };
    let (s, _) = play(&s, vec![clear]);
    assert!(s.cities[&rest[0]].governor_pick.is_some());
}

#[test]
fn the_governor_skips_a_factory_without_the_steel() {
    use crate::industry::SupplyKind::{Coal, Steel};
    let (mut s, _, rest) = empire(&[(5, 9)]);
    s.setup.rule_experiments.industry = true;
    let id = rest[0];
    s.player_mut(ME).techs.extend(TechId::ALL);
    s.player_mut(ME).stock.extend([(Steel, 50), (Coal, 50)]);
    let city = s.cities.get_mut(&id).unwrap();
    city.population = 10;
    economy::install_building(city, BuildingKind::Forge);
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    assert!(governor::can_start(&s, &s.cities[&id], factory));
    let (next, _) = play(
        &s,
        vec![Order::MarketSell {
            kind: Steel,
            amount: 50,
        }],
    );
    let city = &next.cities[&id];
    assert!(!governor::can_start(&next, city, factory));
    assert_ne!(
        city.governor_pick.expect("another build or project"),
        factory
    );
    assert_eq!(city.producing, city.governor_pick);
}

#[test]
fn the_governor_never_picks_what_is_the_players_to_order() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    for t in TechId::ALL {
        s.player_mut(ME).techs.insert(t);
    }
    for industry in [false, true] {
        s.setup.rule_experiments.industry = industry;
        for focus in [
            ProvinceFocus::Balanced,
            ProvinceFocus::Food,
            ProvinceFocus::Industry,
            ProvinceFocus::Gold,
            ProvinceFocus::Science,
        ] {
            let mut c = s.cities[&rest[0]].clone();
            for _ in 0..60 {
                let item = governor::choose(&s, &c, focus, None).expect("never idle");
                match item {
                    ProductionItem::Building { building } => {
                        let rules = s.setup.rule_experiments;
                        let need =
                            crate::resources::building_need_in(rules, s.player(ME), building);
                        assert_eq!(need, None, "{building:?}");
                        // Safe interior city (no neighbour within 4 tiles) never picks Walls.
                        assert!(!crate::data::is_walls_line(building));
                        c.buildings.insert(building);
                    }
                    ProductionItem::Improvement { .. } => break,
                    ProductionItem::Project { .. } => break,
                    other => panic!("{other:?} is the player's to order"),
                }
            }
        }
    }
    // Even on a border city at War, the governor never picks UpgradeWalls or reinforces finished Walls.
    let border_tile = Hex::from_offset(8, 9);
    remember_owner(&mut s, ME, border_tile, FOE);
    war(&mut s, true);
    let mut c = s.cities[&rest[0]].clone();
    let mut picked_walls = 0;
    for _ in 0..60 {
        let item = governor::choose(&s, &c, ProvinceFocus::Balanced, None).expect("never idle");
        match item {
            ProductionItem::Building { building } => {
                assert_ne!(building, BuildingKind::UpgradeWalls);
                if building == BuildingKind::Walls {
                    assert!(!c.walls_complete(), "never reinforce finished Walls");
                    picked_walls += 1;
                }
                c.buildings.insert(building);
            }
            ProductionItem::Improvement { .. } | ProductionItem::Project { .. } => break,
            other => panic!("{other:?} is the player's to order"),
        }
    }
    assert_eq!(picked_walls, 1);
}

#[test]
fn focus_steers_the_first_build() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    for t in TechId::ALL {
        s.player_mut(ME).techs.insert(t);
    }
    let first = |focus| {
        let mut c = s.cities[&rest[0]].clone();
        c.population = 8;
        governor::choose(&s, &c, focus, None)
    };
    let science = first(ProvinceFocus::Science);
    assert_eq!(science, Some(LIBRARY));
    assert_ne!(first(ProvinceFocus::Gold), science);
}

#[test]
fn every_people_gets_a_governor_that_always_has_work() {
    for faction in Faction::ALL {
        let mut s = world(faction);
        let mut last = CityId(0);
        for i in 0..6 {
            last = add_city(&mut s, ME, (3 + 3 * i, 3), 4);
        }
        for _ in 0..12 {
            s = resolve_turn(&s, &BTreeMap::new()).0;
            let c = &s.cities[&last];
            assert!(c.producing.is_some(), "{faction:?} idle on {}", s.turn);
        }
    }
}

#[test]
fn a_city_taken_in_war_keeps_its_place_until_peace() {
    let (mut s, hand, rest) = empire(&[(3, 6), (30, 20)]);
    war(&mut s, true);
    battle::capture_city(&mut s, hand[0], FOE, &mut vec![]);
    reconcile(&mut s, &mut vec![]);
    assert!(s.player(ME).provinces.hand_run.contains(&hand[0]));
    assert!(replacements(&s, ME).is_empty());

    // Won back: its own place again.
    let mut back = s.clone();
    battle::capture_city(&mut back, hand[0], ME, &mut vec![]);
    reconcile(&mut back, &mut vec![]);
    assert_eq!(back.player(ME).provinces.hand_run, hand);

    // Peace settles the loss: the bordering province city is offered, the far one is not.
    war(&mut s, false);
    keep(&mut s, hand[0]);
    reconcile(&mut s, &mut vec![]);
    let near = s.cities[&rest[0]].pos;
    for n in near.within(3) {
        let t = s.map.get_mut(n).unwrap();
        if t.city.is_none() {
            (t.owner, t.city) = (Some(ME), Some(rest[0]));
        }
    }
    // Its land now meets the second hand-run city's.
    let v = player_view(&s, ME).provinces;
    assert!(v.offer);
    assert_eq!(v.replacements, [rest[0]]);

    // A no ends the prompt, not the choice.
    apply_order(&mut s, ME, &Order::RunByHand { city: None }, &mut vec![]);
    let v = player_view(&s, ME).provinces;
    assert!(!v.offer && v.replacements.is_empty() && v.free_choice);
    apply_order(
        &mut s,
        ME,
        &Order::RunByHand {
            city: Some(rest[0]),
        },
        &mut vec![],
    );
    let own = &s.player(ME).provinces;
    assert!(own.hand_run.contains(&rest[0]) && own.of(rest[0]).is_none());
    assert_eq!(own.hand_run.len(), HAND_RUN_CITIES);

    // Taken again later, the lost city finds its place filled.
    war(&mut s, true);
    battle::capture_city(&mut s, hand[0], ME, &mut vec![]);
    keep(&mut s, hand[0]);
    reconcile(&mut s, &mut vec![]);
    assert!(s.player(ME).provinces.of(hand[0]).is_some());
}

#[test]
fn a_small_empire_without_provinces_fills_its_own_places() {
    let mut s = world(Faction::Rome);
    let a = add_city(&mut s, ME, (3, 3), 3);
    let b = add_city(&mut s, ME, (30, 3), 3);
    reconcile(&mut s, &mut vec![]);
    s.cities.remove(&b);
    reconcile(&mut s, &mut vec![]);
    assert!(!s.player(ME).provinces.offer);
    let c = add_city(&mut s, ME, (30, 20), 3);
    reconcile(&mut s, &mut vec![]);
    assert_eq!(s.player(ME).provinces.hand_run, [a, c]);
}

/// A Peace leaves `city` to the army that holds it.
fn keep(s: &mut GameState, city: CityId) {
    s.cities.get_mut(&city).unwrap().occupied_from = None;
}

#[test]
fn a_captured_city_joins_a_province_once_a_peace_keeps_it() {
    let (mut s, ..) = empire(&[(5, 9)]);
    let town = add_city(&mut s, FOE, (8, 9), 4);
    reconcile(&mut s, &mut vec![]);
    war(&mut s, true);
    battle::capture_city(&mut s, town, ME, &mut vec![]);
    reconcile(&mut s, &mut vec![]);
    assert!(s.player(ME).provinces.of(town).is_none());
    keep(&mut s, town);
    reconcile(&mut s, &mut vec![]);
    let own = &s.player(ME).provinces;
    assert_eq!(own.of(town).map(|p| p.id), Some(own.provinces[0].id));
}

#[test]
fn the_forge_is_asked_for_once() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    for t in TechId::ALL {
        s.player_mut(ME).techs.insert(t);
    }
    let c = s.cities.get_mut(&rest[0]).unwrap();
    c.population = 12;
    c.buildings.insert(BuildingKind::Workshop);
    assert!(!asks_forge(&s, &s.cities[&rest[0]]), "no Iron yet");
    crate::rules::test_support::stock(&mut s, ME, &[(crate::SupplyKind::Iron, 10)]);
    assert!(asks_forge(&s, &s.cities[&rest[0]]));
    assert!(!governor::may_pick(&s, &s.cities[&rest[0]], FORGE));
    let (s, _) = play(&s, vec![Order::DeclineForge { city: rest[0] }]);
    assert!(!asks_forge(&s, &s.cities[&rest[0]]));
    // Still the player's to build.
    let order = Order::SetProduction {
        city: rest[0],
        item: FORGE,
    };
    assert_eq!(validate_orders(&s, ME, &[order]), Vec::new());
}

#[test]
fn a_saved_game_keeps_its_provinces() {
    let (s, ..) = empire(&[(5, 9)]);
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    let json = serde_json::to_string(&s).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.player(ME).provinces, s.player(ME).provinces);
}

/// Only the governor's pick is boosted, in every view, and a cache kept between views never
/// carries the boost over to a build the player took over. Debug builds also check every cached
/// read against a fresh one.
#[test]
fn a_boost_never_leaks_into_another_builds_forecast() {
    use crate::view::{ViewDetail, player_view_cached, player_view_detail, public_view};
    let food = ProductionItem::Project {
        project: IndustryProject::Food,
    };
    for pick in [LIBRARY, food] {
        let (mut s, _, rest) = empire(&[(5, 9)]);
        s.player_mut(ME).techs.insert(TechId::Writing);
        let city = rest[0];
        let c = s.cities.get_mut(&city).unwrap();
        c.population = 5;
        (c.producing, c.governor_pick) = (Some(pick), Some(pick));
        let mut cache = crate::yields_cache::ViewCache::default();
        let cached = |s: &GameState, cache: &mut crate::yields_cache::ViewCache| {
            player_view_cached(s, ME, &public_view(s), ViewDetail::Full, cache)
        };
        let boosted = cached(&s, &mut cache);
        assert_eq!(boosted, player_view(&s, ME));
        let made = |v: &crate::view::PlayerView, item: ProductionItem| {
            let c = v.cities.iter().find(|c| c.id == city).unwrap();
            let options = &c.detail.as_ref().unwrap().options;
            options
                .iter()
                .find(|o| o.item == item)
                .map(|o| o.yields.total)
        };
        let unit = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        assert_eq!(
            made(
                &player_view_detail(&s, ME, &public_view(&s), ViewDetail::Decisions),
                unit
            ),
            made(&boosted, unit)
        );
        s.cities.get_mut(&city).unwrap().governor_pick = None;
        assert_eq!(cached(&s, &mut cache), player_view(&s, ME));
    }
}

/// A rival of the same people may use the same names, so its provinces stay unknown to us.
#[test]
fn an_unseen_rivals_provinces_change_nothing_in_our_view() {
    let mut s = world(Faction::Rome);
    s.players[1].faction = Faction::Rome;
    for i in 0..5 {
        add_city(&mut s, ME, (3 + 3 * i, 3), 4);
    }
    reconcile(&mut s, &mut vec![]);
    let before = player_view(&s, ME).provinces;
    for i in 0..5 {
        add_city(&mut s, FOE, (30 + 3 * i, 24), 4);
    }
    reconcile(&mut s, &mut vec![]);
    let theirs = &s.player(FOE).provinces.provinces;
    assert_eq!(Some(&theirs[0].name), before.next_name.as_ref());
    assert_eq!(player_view(&s, ME).provinces, before);
}

/// Egypt's Grow makes no Production, so the governor's boost goes to the surplus Food that grows it.
#[test]
fn a_governors_grow_project_gains_surplus_food() {
    let mut s = world(Faction::Egypt);
    let ids: Vec<CityId> = (0..6)
        .map(|i| add_city(&mut s, ME, (3 + 3 * i, 3 + 3 * (i / 5)), 4))
        .collect();
    reconcile(&mut s, &mut vec![]);
    let grow = ProductionItem::Project {
        project: IndustryProject::Grow,
    };
    let food = |s: &GameState| economy::city_yields(s, &s.cities[&ids[5]]).total.food;
    let c = s.cities.get_mut(&ids[5]).unwrap();
    (c.producing, c.governor_pick) = (Some(grow), None);
    let plain = food(&s);
    let surplus = plain - crate::data::FOOD_PER_POP * 4;
    assert!(surplus > 0);
    s.cities.get_mut(&ids[5]).unwrap().governor_pick = Some(grow);
    assert_eq!(food(&s), plain + boost(surplus));
}

/// A governor scores an upgrade by what it adds, without counting the tier it replaces again.
#[test]
fn a_governor_counts_an_upgrades_own_gain_only() {
    let mut s = world(Faction::Rome);
    let id = add_city(&mut s, ME, (6, 6), 6);
    let total = |c: &City| economy::city_yield_totals(&s, c, None, None);
    for (lower, upper) in [
        (BuildingKind::Library, BuildingKind::University),
        (BuildingKind::Market, BuildingKind::Bank),
        (BuildingKind::Workshop, BuildingKind::Factory),
    ] {
        let plain = s.cities[&id].clone();
        let mut city = plain.clone();
        economy::install_building(&mut city, lower);
        let gain = crate::governor::building_gain(&s, &city, total(&city), upper);
        let from_nothing = crate::governor::building_gain(&s, &plain, total(&plain), upper);
        let first = total(&city) - total(&plain);
        assert_eq!(first + gain, from_nothing, "{upper:?}");
    }
}

#[test]
fn once_a_province_exists_the_first_five_may_join_provinces_and_return() {
    let give = |c: CityId| Order::JoinProvince { city: c };
    let take = |c: CityId| Order::RunByHand { city: Some(c) };

    // Before the empire has a province, hand-run cities cannot join one — even in the Industrial era.
    let mut small = world(Faction::Rome);
    small.player_mut(ME).techs = TechId::ALL.into_iter().collect();
    let solo = add_city(&mut small, ME, (3, 3), 4);
    reconcile(&mut small, &mut vec![]);
    assert!(!player_view(&small, ME).provinces.free_choice);
    assert_eq!(validate_orders(&small, ME, &[give(solo)]).len(), 1);

    // As soon as a province forms (even in the Ancient era), free choice unlocks.
    let (mut s, hand, rest) = empire(&[(5, 9), (40, 20)]);
    let v = player_view(&s, ME);
    assert!(v.provinces.free_choice);
    let near = s.cities[&hand[0]].pos;
    assert!(matches!(joins(&v, near), Some(Joins::Province { .. })));
    // The empire is full, and a province city is not the player's to give.
    assert_eq!(validate_orders(&s, ME, &[take(rest[1])]).len(), 1);
    assert_eq!(validate_orders(&s, ME, &[give(rest[0])]).len(), 1);
    // Giving one away frees its place for another in the same turn, in that order only.
    assert_eq!(
        validate_orders(&s, ME, &[take(rest[1]), give(hand[0])]).len(),
        1
    );
    let (swapped, _) = play(&s, vec![give(hand[0]), take(rest[1])]);
    let own = &swapped.player(ME).provinces;
    assert!(own.hand_run.contains(&rest[1]) && own.of(hand[0]).is_some());
    assert_eq!(own.hand_run.len(), HAND_RUN_CITIES);

    // A project would never end, so it stops for the governor. Other work goes on.
    s.player_mut(ME).techs.insert(TechId::Writing);
    let gold = ProductionItem::Project {
        project: IndustryProject::Gold,
    };
    s.cities.get_mut(&hand[0]).unwrap().producing = Some(gold);
    s.cities.get_mut(&hand[1]).unwrap().producing = Some(LIBRARY);
    let (s, _) = play(&s, vec![give(hand[0]), give(hand[1])]);
    let own = &s.player(ME).provinces;
    assert_eq!(own.hand_run, hand[2..]);
    assert_eq!(own.of(hand[0]).map(|p| p.id), own.of(rest[0]).map(|p| p.id));
    assert!(s.cities[&hand[0]].governor_pick.is_some());
    let kept = &s.cities[&hand[1]];
    assert!(kept.producing == Some(LIBRARY) || kept.buildings.contains(&BuildingKind::Library));
    // Nothing is offered and nothing drifts back.
    assert!(!own.offer);
    let (s, _) = play(&s, vec![]);
    assert_eq!(s.player(ME).provinces.hand_run, hand[2..]);

    // Any province city may take a free place, bordering or not.
    let (s, _) = play(&s, vec![take(rest[1]), take(hand[0])]);
    assert_eq!(s.player(ME).provinces.hand_run.len(), HAND_RUN_CITIES);
    assert_eq!(validate_orders(&s, ME, &[take(hand[1])]).len(), 1);
}

#[test]
fn taking_the_last_province_city_keeps_free_choice_open_in_the_same_turn_and_later() {
    let (mut s, hand, rest) = empire(&[(5, 9)]);
    // Lose one hand-run city so four remain by hand and one stands in the only province.
    s.cities.remove(&hand[4]);
    reconcile(&mut s, &mut vec![]);
    let (swapped, _) = play(
        &s,
        vec![
            Order::RunByHand {
                city: Some(rest[0]),
            },
            Order::JoinProvince { city: hand[0] },
        ],
    );
    let own = &swapped.player(ME).provinces;
    assert!(own.hand_run.contains(&rest[0]) && own.of(hand[0]).is_some());

    // Taking the only province city without giving one back leaves no provinces, yet free choice stays open.
    let (five, _) = play(
        &s,
        vec![Order::RunByHand {
            city: Some(rest[0]),
        }],
    );
    let v = player_view(&five, ME);
    assert!(v.provinces.provinces.is_empty() && v.provinces.free_choice);
    assert!(matches!(
        joins(&v, five.cities[&hand[0]].pos),
        Some(Joins::NewProvince { .. })
    ));
    let (again, _) = play(&five, vec![Order::JoinProvince { city: hand[0] }]);
    assert!(again.player(ME).provinces.of(hand[0]).is_some());
}

#[test]
fn every_city_may_be_given_away_and_one_taken_back() {
    let (s, hand, _) = empire(&[(5, 9)]);
    let give = hand.iter().map(|c| Order::JoinProvince { city: *c });
    let (s, _) = play(&s, give.collect());
    let own = &s.player(ME).provinces;
    assert!(own.hand_run.is_empty() && !own.provinces.is_empty());
    let back = Order::RunByHand {
        city: Some(hand[1]),
    };
    let (s, _) = play(&s, vec![back]);
    assert_eq!(s.player(ME).provinces.hand_run, [hand[1]]);
}

#[test]
fn a_loss_is_offered_a_replacement_only_while_the_player_runs_all_five() {
    for given in [false, true] {
        let (mut s, hand, _) = empire(&[(3, 6)]);
        if given {
            let city = hand[4];
            apply_order(&mut s, ME, &Order::JoinProvince { city }, &mut vec![]);
        }
        s.cities.remove(&hand[3]);
        reconcile(&mut s, &mut vec![]);
        assert_eq!(s.player(ME).provinces.offer, !given);
    }
}

const WALLS: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Walls,
};

/// Record `owner` in `viewer`'s `tile_memory` at `h` (and on the map tile itself).
fn remember_owner(s: &mut GameState, viewer: PlayerId, h: Hex, owner: PlayerId) {
    if let Some(t) = s.map.get_mut(h) {
        t.owner = Some(owner);
    }
    let idx = s.map.index(h).unwrap();
    let len = s.map.len();
    let p = s.player_mut(viewer);
    if p.tile_memory.len() < len {
        p.tile_memory.resize(len, None);
    }
    p.tile_memory[idx] = Some(crate::state::TileMemory {
        owner: Some(owner),
        ruin: false,
        improved: false,
        terrain_improvement: None,
        pillaged: false,
        city: None,
    });
}

#[test]
fn finished_walls_full_or_damaged_are_never_picked() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    s.player_mut(ME).techs.insert(TechId::Masonry);
    s.player_mut(ME).techs.insert(TechId::Writing);
    remember_owner(&mut s, ME, Hex::from_offset(8, 9), FOE);
    war(&mut s, true);
    let id = rest[0];
    // Complete full Walls: never picked again.
    {
        let c = s.cities.get_mut(&id).unwrap();
        economy::install_building(c, BuildingKind::Walls);
        c.walls_level = 1;
        c.walls_damage = 0;
    }
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(LIBRARY)
    );
    // Damaged completed Walls: still never reinforced by the governor.
    s.cities.get_mut(&id).unwrap().walls_damage = 25;
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(LIBRARY)
    );
}

#[test]
fn partly_built_walls_resume_with_remaining_cost() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    s.player_mut(ME).techs.insert(TechId::Masonry);
    s.player_mut(ME).techs.insert(TechId::Writing);
    let id = rest[0];
    let pos = s.cities[&id].pos;
    // Give 3 real land Production (City center 1 + 1 Hill 2 = 3, no floor slack; boosted 4) and a
    // Stone tile for a Deep Quarry (which would beat full 100-Prod Walls via lookahead).
    let ring = pos.neighbors();
    s.map.get_mut(ring[0]).unwrap().terrain = Terrain::Hills;
    let stone = ring[1];
    s.map.get_mut(stone).unwrap().resource = Some(Resource::Stone);
    remember_owner(&mut s, ME, Hex::from_offset(8, 9), FOE);
    war(&mut s, true);
    // Partly built Walls with only 20% left (~20 Production): Quarry (30) + Walls (20) is much
    // slower than finishing Walls directly (20 / 4 = 5 turns), so governor resumes Walls at once.
    {
        let c = s.cities.get_mut(&id).unwrap();
        c.walls_level = 1;
        c.walls_damage = c.walls_max_hp() / 5;
        assert!(!c.walls_complete());
    }
    let remaining = economy::city_production_cost(&s, &s.cities[&id], WALLS);
    assert!(remaining > 0 && remaining <= 25, "remaining={remaining}");
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(WALLS)
    );
}

#[test]
fn war_walls_beat_repairs_and_peace_walls_follow_priority_order() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    s.setup.rule_experiments.industry = true;
    for t in [
        TechId::Masonry,
        TechId::Writing,
        TechId::Currency,
        TechId::BronzeWorking,
        TechId::Irrigation,
        TechId::CropRotation,
        TechId::Education,
        TechId::Banking,
    ] {
        s.player_mut(ME).techs.insert(t);
    }
    let id = rest[0];
    let pos = s.cities[&id].pos;
    let farm_tile = pos.neighbors()[0];
    {
        let t = s.map.get_mut(farm_tile).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
        t.pillaged = true;
    }
    remember_owner(&mut s, ME, Hex::from_offset(8, 9), FOE);
    war(&mut s, true);
    // At War: unfinished Walls beat a pillaged Farm repair under every focus.
    for focus in [
        ProvinceFocus::Balanced,
        ProvinceFocus::Food,
        ProvinceFocus::Industry,
        ProvinceFocus::Gold,
        ProvinceFocus::Science,
    ] {
        assert_eq!(
            governor::choose(&s, &s.cities[&id], focus, None),
            Some(WALLS),
            "war Walls must beat repair under {focus:?}"
        );
    }

    // At Peace, clear the pillaged tile and raise city Production to >= 8 while keeping Food
    // surplus >= 3 at population 5 (so University is unlocked):
    // City center (2F, 1P) + 2 mined Hills (6P) + 1 Lumber Mill Forest (1F, 2P) +
    // 2 improved Wheat Farms (10F) + 1 unimproved Grassland (2F) = 15F, 9P (surplus 5, w = (3,4,4,4)).
    war(&mut s, false);
    s.map.get_mut(farm_tile).unwrap().pillaged = false;
    s.map.get_mut(farm_tile).unwrap().improved = false;
    s.map.get_mut(farm_tile).unwrap().terrain_improvement = None;
    let ring = pos.neighbors();
    for h in &ring[0..2] {
        let t = s.map.get_mut(*h).unwrap();
        t.terrain = Terrain::Hills;
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Mine);
    }
    {
        let t = s.map.get_mut(ring[2]).unwrap();
        t.terrain = Terrain::Forest;
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::LumberMill);
    }
    for h in &ring[3..5] {
        let t = s.map.get_mut(*h).unwrap();
        t.resource = Some(Resource::Wheat);
        t.improved = true;
    }
    // Keep ring[5] as unimproved Grassland so a plain-land Farm is also a candidate.
    s.cities.get_mut(&id).unwrap().population = 5;
    let y = economy::city_yield_totals(&s, &s.cities[&id], None, None);
    assert!(
        y.production >= 8 && y.food - crate::data::FOOD_PER_POP * 5 >= 3,
        "{y:?}"
    );

    // Core tier-1 buildings (Market, Library, Workshop, Granary) beat Peace Walls under Balanced.
    let mut city = s.cities[&id].clone();
    let mut seen_before_walls = Vec::new();
    for _ in 0..10 {
        let pick = governor::choose(&s, &city, ProvinceFocus::Balanced, None).unwrap();
        if pick == WALLS {
            break;
        }
        if let ProductionItem::Building { building } = pick {
            seen_before_walls.push(building);
            economy::install_building(&mut city, building);
        } else {
            panic!("unexpected item before Peace Walls in >=8 Prod city: {pick:?}");
        }
    }
    for b in [
        BuildingKind::Market,
        BuildingKind::Library,
        BuildingKind::Workshop,
        BuildingKind::Granary,
    ] {
        assert!(
            seen_before_walls.contains(&b),
            "{b:?} should come before Peace Walls, got {seen_before_walls:?}"
        );
    }
    // Once those four stand, Peace Walls beat University, Bank, Mill and plain-land Farms.
    assert_eq!(
        governor::choose(&s, &city, ProvinceFocus::Balanced, None),
        Some(WALLS)
    );
    // Peace Walls is not multiplied by focus: Science puts University first, Gold puts Bank first,
    // Food puts plain-land Farm / Mill first, while Industry (no remaining Production buildings
    // here) and Balanced build Walls before University, Bank, Mill and plain-land Farms.
    assert_eq!(
        governor::choose(&s, &city, ProvinceFocus::Science, None),
        Some(ProductionItem::Building {
            building: BuildingKind::University
        })
    );
    assert_eq!(
        governor::choose(&s, &city, ProvinceFocus::Gold, None),
        Some(ProductionItem::Building {
            building: BuildingKind::Bank
        })
    );
    assert_eq!(
        governor::choose(&s, &city, ProvinceFocus::Food, None),
        Some(ProductionItem::Improvement {
            improvement: ImprovementKind::Farm,
            tile: ring[5]
        })
    );
    assert_eq!(
        governor::choose(&s, &city, ProvinceFocus::Industry, None),
        Some(WALLS)
    );
}

#[test]
fn unexplored_allied_and_teammate_borders_trigger_no_walls() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    s.player_mut(ME).techs.insert(TechId::Masonry);
    let id = rest[0];
    let near = Hex::from_offset(8, 9);
    // Rival owns `near` on the map, but ME has not explored it (`tile_memory` empty): no Walls!
    s.map.get_mut(near).unwrap().owner = Some(FOE);
    war(&mut s, true);
    assert_eq!(governor::border_neighbour(&s, &s.cities[&id]), None);
    assert_ne!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(WALLS)
    );

    // Once remembered in `tile_memory`, War Walls are picked.
    remember_owner(&mut s, ME, near, FOE);
    assert_eq!(
        governor::border_neighbour(&s, &s.cities[&id]),
        Some((FOE, true))
    );
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(WALLS)
    );

    // Allied border: no Walls.
    war(&mut s, false);
    {
        let teams = (s.team_of(ME), s.team_of(FOE));
        let d = s.diplomacy.as_mut().unwrap();
        let r = d
            .relations
            .iter_mut()
            .find(|r| (r.a, r.b) == crate::diplomacy::pair(teams.0, teams.1))
            .unwrap();
        r.state = crate::diplomacy::RelationState::Alliance;
    }
    assert_eq!(governor::border_neighbour(&s, &s.cities[&id]), None);
    assert_ne!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(WALLS)
    );

    // Teammate border: no Walls.
    s.players[1].team = s.players[0].team;
    assert_eq!(governor::border_neighbour(&s, &s.cities[&id]), None);

    // Dead empire's remembered land: no Walls.
    s.players[1].team = TeamId(1);
    {
        let teams = (s.team_of(ME), s.team_of(FOE));
        let d = s.diplomacy.as_mut().unwrap();
        let r = d
            .relations
            .iter_mut()
            .find(|r| (r.a, r.b) == crate::diplomacy::pair(teams.0, teams.1))
            .unwrap();
        r.state = crate::diplomacy::RelationState::Peace;
    }
    s.players[1].alive = false;
    assert_eq!(governor::border_neighbour(&s, &s.cities[&id]), None);
}

#[test]
fn free_acceleration_lookahead_and_exceptions() {
    let (mut s, _, rest) = empire(&[(5, 9)]);
    s.player_mut(ME).techs.insert(TechId::Masonry);
    let id = rest[0];
    let pos = s.cities[&id].pos;
    let stone = pos.neighbors()[0];
    s.map.get_mut(stone).unwrap().resource = Some(Resource::Stone);
    let quarry = ProductionItem::Improvement {
        improvement: ImprovementKind::Quarry,
        tile: stone,
    };
    remember_owner(&mut s, ME, Hex::from_offset(8, 9), FOE);
    war(&mut s, true);

    // 1. Land Production is 1 (raised to 3 by CITY_MIN_PRODUCTION): +2 Deep Quarry adds 0 real
    //    Production, so it is NEVER called free and governor starts Walls directly.
    assert_eq!(
        economy::city_yield_totals(&s, &s.cities[&id], None, None).production,
        crate::data::CITY_MIN_PRODUCTION
    );
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(WALLS)
    );

    // 2. Give 3 real land Production (City center 1 + 1 Hill 2 = 3, no floor slack; boosted 4).
    //    Deep Quarry (30 Prod, +2 -> base 5, boosted 6): 8 + 17 = 25 <= 25, so Quarry comes first!
    s.map.get_mut(pos.neighbors()[1]).unwrap().terrain = Terrain::Hills;
    assert_eq!(
        economy::city_yield_totals(&s, &s.cities[&id], None, None).production,
        3
    );
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(quarry)
    );

    // 3. While building the Quarry, `governor_next` in PlayerView counts the Quarry as finished
    //    and says Walls, and once the Quarry completes the next turn actually picks Walls.
    let (s_quarry, _) = play(&s, vec![]);
    assert_eq!(s_quarry.cities[&id].producing, Some(quarry));
    let v = player_view(&s_quarry, ME);
    let detail = v
        .cities
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert_eq!(detail.governor_next, Some(WALLS));
    let mut after = s_quarry.clone();
    for _ in 0..10 {
        if after.cities[&id].producing == Some(WALLS) {
            break;
        }
        after = play(&after, vec![]).0;
    }
    assert_eq!(after.cities[&id].producing, Some(WALLS));
    assert_eq!(after.cities[&id].governor_pick, Some(WALLS));
    // And PlayerView explains why the governor chose Walls, and `governor_next` won't re-pick Walls.
    let v_walls = player_view(&after, ME);
    let d_walls = v_walls
        .cities
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert_eq!(d_walls.governor_walls_neighbour, Some(FOE));
    assert_ne!(d_walls.governor_next, Some(WALLS));

    // 4. Under attack (`walls_work_blocked`): skip the Quarry lookahead and start Walls at once.
    let mut attacked = s.clone();
    attacked.cities.get_mut(&id).unwrap().last_attacked_turn = Some(attacked.turn);
    assert!(crate::rules::cities::walls_work_blocked(
        &attacked,
        &attacked.cities[&id]
    ));
    assert_eq!(
        governor::choose(
            &attacked,
            &attacked.cities[&id],
            ProvinceFocus::Balanced,
            None
        ),
        Some(WALLS)
    );

    // 5. General lookahead (non-Walls): at 5 Production (City center 1 + 1 Hill 2 + Workshop 2 = 5,
    //    boosted 6) under Science focus, Research Lab (+6 Sci, 360 Prod, score 2000) beats a
    //    bare-Hill Mine (+1 Prod, 40 Prod, score 1500) on regular score, yet Mine + Research Lab =
    //    7 + 52 = 59 <= 60 turns, so the general lookahead picks the Mine first!
    let mut lab_state = s.clone();
    lab_state.setup.rule_experiments.industry = true;
    war(&mut lab_state, false);
    lab_state.player_mut(ME).tile_memory.clear();
    for t in [
        TechId::Writing,
        TechId::Education,
        TechId::BronzeWorking,
        TechId::Electronics,
    ] {
        lab_state.player_mut(ME).techs.insert(t);
    }
    lab_state.map.get_mut(stone).unwrap().resource = None;
    let hill = pos.neighbors()[1];
    for h in &pos.neighbors()[2..6] {
        let t = lab_state.map.get_mut(*h).unwrap();
        t.resource = Some(Resource::Wheat);
        t.improved = true;
    }
    {
        let c = lab_state.cities.get_mut(&id).unwrap();
        c.population = 8;
        economy::install_building(c, BuildingKind::Granary);
        economy::install_building(c, BuildingKind::Mill);
        economy::install_building(c, BuildingKind::Workshop);
        economy::install_building(c, BuildingKind::University);
    }
    assert_eq!(
        economy::city_yield_totals(&lab_state, &lab_state.cities[&id], None, None).production,
        5
    );
    let hill_mine = ProductionItem::Improvement {
        improvement: ImprovementKind::Mine,
        tile: hill,
    };
    assert_eq!(
        governor::choose(
            &lab_state,
            &lab_state.cities[&id],
            ProvinceFocus::Science,
            None
        ),
        Some(hill_mine)
    );
}

#[test]
fn byzantium_governed_rate_matches_real_turn_progress() {
    let mut s = world(Faction::Byzantium);
    s.setup.rule_experiments.peoples_test = true;
    s.player_mut(ME).techs.insert(TechId::Masonry);
    let ids: Vec<CityId> = (0..6)
        .map(|i| add_city(&mut s, ME, (3 + 3 * i, 3 + 3 * (i / 5)), 4))
        .collect();
    reconcile(&mut s, &mut vec![]);
    let id = ids[5];
    let pos = s.cities[&id].pos;
    let stone = pos.neighbors()[0];
    s.map.get_mut(stone).unwrap().resource = Some(Resource::Stone);
    // 3 real land Production (City center 1 + 1 Hill 2 = 3) -> boosted 4, sends half (2) to
    // Constantinople, keeps 2.
    s.map.get_mut(pos.neighbors()[1]).unwrap().terrain = Terrain::Hills;
    let squatted = economy::denied_near(&s, &s.cities[&id]);
    let rate = governor::governed_rate(&s, &s.cities[&id], &squatted, None, &[]);
    assert_eq!(rate, 2);

    // Put FOE at War on the border: at rate 2 -> 3 after Deep Quarry (30 Prod, +2 -> base 5,
    // boosted 6, sends 3, keeps 3), Quarry+Walls = 15 + 34 = 49 <= 50, so governor picks Quarry.
    let quarry = ProductionItem::Improvement {
        improvement: ImprovementKind::Quarry,
        tile: stone,
    };
    remember_owner(
        &mut s,
        ME,
        Hex::from_offset(pos.to_offset().0 + 3, pos.to_offset().1),
        FOE,
    );
    war(&mut s, true);
    assert_eq!(
        governor::choose(&s, &s.cities[&id], ProvinceFocus::Balanced, None),
        Some(quarry)
    );
    // Verify real turn progress matches `rate = 2` on each turn of building the Quarry!
    let (s1, _) = play(&s, vec![]);
    assert_eq!(s1.cities[&id].producing, Some(quarry));
    assert_eq!(s1.cities[&id].production_stored, rate);
    let (s2, _) = play(&s1, vec![]);
    assert_eq!(s2.cities[&id].production_stored, 2 * rate);
}

#[test]
fn mongols_constantinople_and_egypt_border_walls_rules() {
    // Mongols never pick Walls even at War on a border.
    let mut mongols = world(Faction::Mongols);
    mongols.player_mut(ME).techs.insert(TechId::Masonry);
    let ids: Vec<CityId> = (0..6)
        .map(|i| add_city(&mut mongols, ME, (3 + 3 * i, 3 + 3 * (i / 5)), 4))
        .collect();
    reconcile(&mut mongols, &mut vec![]);
    let pos = mongols.cities[&ids[5]].pos;
    remember_owner(
        &mut mongols,
        ME,
        Hex::from_offset(pos.to_offset().0 + 3, pos.to_offset().1),
        FOE,
    );
    war(&mut mongols, true);
    assert_ne!(
        governor::choose(
            &mongols,
            &mongols.cities[&ids[5]],
            ProvinceFocus::Balanced,
            None
        ),
        Some(WALLS)
    );

    // Constantinople with the Walls of Constantinople never picks ordinary Walls.
    let mut byz = world(Faction::Byzantium);
    byz.player_mut(ME).techs.insert(TechId::Masonry);
    let cap = add_city(&mut byz, ME, (5, 9), 4);
    economy::install_building(
        byz.cities.get_mut(&cap).unwrap(),
        BuildingKind::WallsOfConstantinople,
    );
    let pos = byz.cities[&cap].pos;
    remember_owner(
        &mut byz,
        ME,
        Hex::from_offset(pos.to_offset().0 + 3, pos.to_offset().1),
        FOE,
    );
    war(&mut byz, true);
    assert_ne!(
        governor::choose(&byz, &byz.cities[&cap], ProvinceFocus::Balanced, None),
        Some(WALLS)
    );

    // Egypt builds border Walls on a War border (without Production lookahead).
    let mut egypt = world(Faction::Egypt);
    egypt.player_mut(ME).techs.insert(TechId::Masonry);
    let ids: Vec<CityId> = (0..6)
        .map(|i| add_city(&mut egypt, ME, (3 + 3 * i, 3 + 3 * (i / 5)), 4))
        .collect();
    reconcile(&mut egypt, &mut vec![]);
    let pos = egypt.cities[&ids[5]].pos;
    remember_owner(
        &mut egypt,
        ME,
        Hex::from_offset(pos.to_offset().0 + 3, pos.to_offset().1),
        FOE,
    );
    war(&mut egypt, true);
    assert_eq!(
        governor::choose(
            &egypt,
            &egypt.cities[&ids[5]],
            ProvinceFocus::Balanced,
            None
        ),
        Some(WALLS)
    );
}
