//! What a build row promises is what the city gets (#4777). Real saved games are played one turn with and without each
//! building, for every people and every building a city can have, and the difference is compared with the promise.
use legatum_core::industry::SupplyKind;
use legatum_core::state::GameState;
use legatum_core::types::{
    CityId, IndustryProject, ProductionItem, ScienceConversion, TechId, UnitKind, Yields,
};
use legatum_core::view::{CityDetail, PlayerView, player_view};
use legatum_core::{BuildingKind, Faction, Order, PlayerId, data, economy, resolve_turn};
use legatum_wasm::session::{BrainKind, Session};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};

const SAVES: &[(&str, &[u8])] = &[
    (
        "t20",
        include_bytes!("../../../app/e2e/saves/p892-alliance-loop-t20.current.legatum.gz"),
    ),
    (
        "t81",
        include_bytes!("../../../app/e2e/saves/media/media-coast-t81.current.legatum.gz"),
    ),
    (
        "t142",
        include_bytes!("../../../app/e2e/saves/media/media-alesia-t142.current.legatum.gz"),
    ),
    (
        "t178",
        include_bytes!("../../../app/e2e/saves/media/media-front-t178.current.legatum.gz"),
    ),
    (
        "t210",
        include_bytes!("../../../app/e2e/saves/media/media-memphis-t210.current.legatum.gz"),
    ),
    (
        "t220",
        include_bytes!("../../../app/e2e/saves/media/media-race-t220.current.legatum.gz"),
    ),
    (
        "t234",
        include_bytes!("../../../app/e2e/saves/media/media-tanks-t234.current.legatum.gz"),
    ),
    (
        "t282",
        include_bytes!("../../../app/e2e/saves/media/media-tenochtitlan-t282.current.legatum.gz"),
    ),
];

fn load(save: &[u8]) -> GameState {
    let mut text = String::new();
    flate2::read::GzDecoder::new(save)
        .read_to_string(&mut text)
        .unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut game: serde_json::Value =
        serde_json::from_str(wrapper["game"].as_str().unwrap()).unwrap();
    // Some of these saves are older than missions that ask for a payment, so the game refuses them as they are. The
    // archive describes the game with its missions.
    game.as_object_mut().unwrap().remove("archive");
    for player in game["players"].as_array_mut().unwrap() {
        player.as_object_mut().unwrap().remove("missions");
    }
    let game = legatum_wasm::json::fixture_state(&game.to_string()).unwrap();
    let session = Session::from_save_json(&game, |_| BrainKind::Scripted).unwrap();
    session.state.clone()
}

fn food(food: i32) -> Yields {
    Yields::new(food, 0, 0, 0)
}

/// With nothing being built, before Science is converted and roads share Food: what a row's number counts.
fn idle(d: &CityDetail) -> Yields {
    let y = d.idle_yields.as_ref().unwrap();
    let conversion = y.sources.iter().find(|s| s.conversion);
    y.total - conversion.map_or(Yields::ZERO, |s| s.yields) - food(d.shared_food)
}

/// What the city makes with its build going on, less what a project or a governor makes of it.
fn working(d: &CityDetail) -> Yields {
    let egypt = d
        .yields
        .sources
        .iter()
        .any(|s| s.label.starts_with("The Nile"));
    let mut sum = Yields::ZERO;
    for s in &d.yields.sources {
        let l = &s.label;
        let made_from_production = [
            "Gold project",
            "Science project",
            "Food project",
            "Governor",
            "Science conversion",
        ]
        .iter()
        .any(|p| l.starts_with(p))
            || (egypt && l.starts_with("Recursive AI ("));
        if !made_from_production && !l.ends_with(" by road") {
            sum += s.yields;
        }
    }
    sum
}

/// What a building that adds `gain` with nothing being built adds while the city builds: Egypt's surplus Food, what
/// is left after its people eat, becomes build progress, and the rest stays Food.
fn while_building(plain: &CityDetail, population: i32, faction: Faction, gain: Yields) -> Yields {
    if faction != Faction::Egypt || !economy::egypt_nile_builds(plain.producing) {
        return gain;
    }
    let surplus = |more: i32| (idle(plain).food + more - 2 * population).max(0);
    let builds = surplus(gain.food) - surplus(0);
    Yields::new(gain.food - builds, builds, gain.gold, gain.science)
}

fn cities(view: &PlayerView) -> BTreeMap<CityId, &CityDetail> {
    view.cities
        .iter()
        .filter_map(|c| Some((c.id, &**c.detail.as_ref()?)))
        .collect()
}

fn gains(d: &CityDetail) -> BTreeMap<BuildingKind, (economy::BuildingGain, bool)> {
    let open = d.options.iter().map(|o| (o.item, &o.gain, true));
    let locked = d.unavailable.iter().map(|u| (u.item, &u.gain, false));
    open.chain(locked)
        .filter_map(|(item, gain, open)| match item {
            ProductionItem::Building { building } => Some((building, (*gain.clone()?, open))),
            _ => None,
        })
        .collect()
}

#[derive(Default)]
struct Tally {
    seen: BTreeSet<(Faction, BuildingKind)>,
    checked: usize,
    locked: usize,
    /// Something else changed the city that turn, such as a claimed tile, so the turn is compared with the next row, and
    /// this row with the building standing in the city as it was.
    changed: usize,
    /// Egypt's Food gain went partly to Food and partly to build progress.
    split: usize,
    /// Why a promise could not be checked, and how often.
    skipped: BTreeMap<&'static str, usize>,
    not_listed: usize,
    /// While the city trains a Scout or runs a project, which its number leaves out.
    scouts: usize,
    projects: usize,
    silk_roads: usize,
    road_food: usize,
    wrong: Vec<String>,
}

fn views(s: &GameState) -> Vec<PlayerView> {
    s.players.iter().map(|p| player_view(s, p.id)).collect()
}

/// A saved game in which nothing else changes a city this turn: no research ends, no empire is short of Gold and no city
/// grows or starves.
fn quiet(save: &[u8]) -> GameState {
    let mut state = load(save);
    // Every new game has Industry on.
    state.setup.industry = true;
    state.setup.rule_experiments.industry = true;
    for p in &mut state.players {
        p.gold = 1_000_000;
        p.researching = None;
        p.research_queue.clear();
        // Every city buys at once, so the empire must have the Steel and the rest for all of them.
        for kind in SupplyKind::ALL {
            p.stock.insert(kind, 1_000);
        }
    }
    for (i, c) in state.cities.values_mut().enumerate() {
        // What a city makes must not change its number, so half train a Scout and half run a project. None is left idle:
        // a governor would pick something for it, and the pick can be finished the same turn.
        c.producing = Some(if i % 2 == 0 {
            ProductionItem::Unit {
                unit: UnitKind::Scout,
            }
        } else {
            ProductionItem::Project {
                project: IndustryProject::Gold,
            }
        });
        c.governor_pick = None;
        c.production_queue.clear();
        c.food_stored = data::growth_threshold(c.population) / 2;
    }
    state
}

/// Runs `check` on every save, four at a time, and adds up what they found.
fn on_every_save(check: impl Fn(&str, GameState) -> Tally + Sync) -> Tally {
    let next = AtomicUsize::new(0);
    let tallies: Vec<Tally> = std::thread::scope(|scope| {
        let run = || {
            let mut out = Vec::new();
            while let Some((name, save)) = SAVES.get(next.fetch_add(1, Ordering::Relaxed)) {
                out.push(check(name, quiet(save)));
            }
            out
        };
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(run)).collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    let mut all = Tally::default();
    for t in tallies {
        all.seen.extend(t.seen);
        all.checked += t.checked;
        all.locked += t.locked;
        all.changed += t.changed;
        all.split += t.split;
        for (why, n) in t.skipped {
            *all.skipped.entry(why).or_default() += n;
        }
        all.not_listed += t.not_listed;
        all.scouts += t.scouts;
        all.projects += t.projects;
        all.silk_roads += t.silk_roads;
        all.road_food += t.road_food;
        all.wrong.extend(t.wrong);
    }
    assert!(all.skipped.is_empty(), "skipped {:?}", all.skipped);
    println!(
        "checked {} (locked {}, Scouts {}, projects {}, not the listed yields {}, Silk Roads {}, road Food {}, changed that turn {}, split {})",
        all.checked,
        all.locked,
        all.scouts,
        all.projects,
        all.not_listed,
        all.silk_roads,
        all.road_food,
        all.changed,
        all.split
    );
    assert!(
        all.wrong.is_empty(),
        "{} wrong:\n{}",
        all.wrong.len(),
        all.wrong.join("\n")
    );
    all
}

#[test]
fn every_building_gives_every_people_what_its_row_promised() {
    let all = on_every_save(|name, start| {
        let mut t = Tally::default();
        let before = views(&start);
        let baseline = views(&resolve_turn(&start, &BTreeMap::new()).0);
        for building in BuildingKind::ALL {
            // Roads change other cities, and Walls give strength and health, so each has its own test.
            if matches!(
                building,
                BuildingKind::Roadworks | BuildingKind::Walls | BuildingKind::UpgradeWalls
            ) {
                continue;
            }
            // Every city gets the building at once: bought where the game sells it, else standing when the turn starts.
            let item = ProductionItem::Building { building };
            let mut state = start.clone();
            let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
            let mut promised = Vec::new();
            for (view, player) in before.iter().zip(&start.players) {
                for (id, d) in cities(view) {
                    let Some((gain, open)) = gains(d).remove(&building) else {
                        continue;
                    };
                    if d.options
                        .iter()
                        .any(|o| o.item == item && o.buy_block.is_none())
                    {
                        let order = Order::BuyItem { city: id, item };
                        orders.entry(player.id).or_default().push(order);
                    } else {
                        economy::install_building(state.cities.get_mut(&id).unwrap(), building);
                    }
                    promised.push((player.id.0 as usize, player.faction, id, gain, open));
                }
            }
            if promised.is_empty() {
                continue;
            }
            let after = views(&resolve_turn(&state, &orders).0);
            let mut standing = start.clone();
            for (_, _, id, ..) in &promised {
                economy::install_building(standing.cities.get_mut(id).unwrap(), building);
            }
            let standing = views(&standing);
            for (at, faction, id, gain, open) in promised {
                let one = |v: &[PlayerView]| cities(&v[at]).get(&id).map(|d| (*d).clone());
                let (Some(was), Some(plain), Some(with)) =
                    (one(&before), one(&baseline), one(&after))
                else {
                    *t.skipped.entry("the city was lost").or_default() += 1;
                    continue;
                };
                if !with.buildings.contains(&building) {
                    *t.skipped.entry("the building did not arrive").or_default() += 1;
                    continue;
                }
                if plain.buildings.contains(&building) {
                    *t.skipped.entry("the city finished it anyway").or_default() += 1;
                    continue;
                }
                let mut promise = gain.total;
                let stands = idle(&one(&standing).unwrap()) - idle(&was);
                if stands != promise {
                    t.wrong.push(format!(
                        "{name} {faction:?} {id:?} {building:?}: promised {promise:?}, gives {stands:?} at once"
                    ));
                }
                if idle(&was) != idle(&plain) {
                    t.changed += 1;
                    let Some((again, _)) = gains(&plain).remove(&building) else {
                        *t.skipped.entry("the next row has no number").or_default() += 1;
                        continue;
                    };
                    promise = again.total;
                }
                let got = idle(&with) - idle(&plain);
                let city =
                    |v: &[PlayerView]| v[at].cities.iter().find(|c| c.id == id).unwrap().population;
                // Bought while the city was building it, so the city goes on with something else.
                let same_build = plain.producing == with.producing;
                let wanted = while_building(&plain, city(&baseline), faction, promise);
                let got_working = working(&with) - working(&plain);
                if got != promise || (same_build && got_working != wanted) {
                    t.wrong.push(format!(
                        "{name} {faction:?} {id:?} {building:?} making {:?}: promised {promise:?}, got {got:?}; working {wanted:?}, got {got_working:?}",
                        plain.producing
                    ));
                }
                t.split += usize::from(same_build && wanted.food > 0 && wanted.production > 0);
                let rules = start.setup.rule_experiments;
                let listed = rules.building_stats_for(faction, building).yields;
                if gain.total == Yields::ZERO && listed != Yields::ZERO {
                    println!("nothing gained: {name} {faction:?} {building:?}, listed {listed:?}");
                }
                t.checked += 1;
                t.not_listed += usize::from(listed != gain.total);
                t.locked += usize::from(!open);
                match with.producing {
                    Some(ProductionItem::Unit { .. }) => t.scouts += 1,
                    Some(ProductionItem::Project { .. }) => t.projects += 1,
                    _ => {}
                }
                t.seen.insert((faction, building));
            }
        }
        t
    });
    for faction in Faction::ALL {
        let of: Vec<_> = all
            .seen
            .iter()
            .filter(|s| s.0 == faction)
            .map(|s| s.1)
            .collect();
        println!("{faction:?}: {of:?}");
        assert!(of.len() >= 5, "{faction:?} is hardly checked: {of:?}");
    }
    assert!(all.seen.contains(&(Faction::Egypt, BuildingKind::Granary)));
    assert!(all.locked > 0 && all.not_listed > 0 && all.scouts > 0 && all.projects > 0);
}

/// A hungry Egyptian city that trains a Scout eats part of what a building adds and builds with the rest.
#[test]
fn a_hungry_egyptian_city_eats_part_of_its_food_and_builds_with_the_rest() {
    let mut start = quiet(SAVES[4].1);
    let egypt = start.players.iter().find(|p| p.faction == Faction::Egypt);
    let egypt = egypt.unwrap().id;
    let ids: Vec<CityId> = start.cities_of(egypt).map(|c| c.id).collect();
    let mut splits = 0;
    for id in ids {
        for population in 1..40 {
            let c = start.cities.get_mut(&id).unwrap();
            c.population = population;
            c.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Scout,
            });
            let view = player_view(&start, egypt);
            let Some(plain) = cities(&view).remove(&id) else {
                break;
            };
            for (building, (gain, _)) in gains(plain) {
                let wanted = while_building(plain, population, Faction::Egypt, gain.total);
                if wanted.food <= 0 || wanted.production <= 0 {
                    continue;
                }
                let mut built = start.clone();
                economy::install_building(built.cities.get_mut(&id).unwrap(), building);
                let after = player_view(&built, egypt);
                let with = cities(&after).remove(&id).unwrap();
                assert_eq!(
                    working(with) - working(plain),
                    wanted,
                    "{building:?} at {population}"
                );
                splits += 1;
            }
        }
    }
    assert!(splits > 0);
}

/// After the last technology half the Science becomes Food, Production or Gold. No row counts that, so none changes when
/// the player picks another or an order stops it.
#[test]
fn a_library_promises_its_science_whatever_science_is_converted_into() {
    for faction in [Faction::Egypt, Faction::Rome] {
        let mut start = quiet(SAVES[4].1);
        let egypt = start.players.iter().find(|p| p.faction == Faction::Egypt);
        let id = egypt.unwrap().id;
        let at = id.0 as usize;
        start.players[at].faction = faction;
        start.players[at].techs = TechId::ALL.iter().copied().collect();
        let city = start.cities_of(id).map(|c| c.id).next().unwrap();
        let c = start.cities.get_mut(&city).unwrap();
        c.buildings.clear();
        let convert = |to| {
            let mut s = start.clone();
            s.players[at].science_conversion = to;
            s
        };
        let promises = |s: &GameState| gains(cities(&player_view(s, id))[&city]);
        let plain = promises(&convert(ScienceConversion::Gold));
        let library = plain[&BuildingKind::Library].0.total;
        assert!(library.science > 0);
        assert_eq!(
            library,
            Yields::new(0, 0, 0, library.science),
            "{faction:?}"
        );
        for to in [ScienceConversion::Food, ScienceConversion::Production] {
            let state = convert(to);
            assert_eq!(promises(&state), plain, "{faction:?} {to:?}");
            let mut built = state.clone();
            economy::install_building(built.cities.get_mut(&city).unwrap(), BuildingKind::Library);
            let (was, now) = (player_view(&state, id), player_view(&built, id));
            let got = idle(cities(&now)[&city]) - idle(cities(&was)[&city]);
            assert_eq!(got, library, "{faction:?} {to:?}");
            // It really is converted, and the row leaves that out.
            let whole = |v: &PlayerView| cities(v)[&city].idle_yields.as_ref().unwrap().total;
            let extra = whole(&now) - whole(&was) - got;
            assert!(
                extra.food + extra.production > 0,
                "{faction:?} {to:?}: {extra:?}"
            );
            // An order to change it, and another step of Recursive AI, which stops it.
            let order = Order::SetScienceConversion {
                to: ScienceConversion::Gold,
            };
            let changed = resolve_turn(&state, &BTreeMap::from([(id, vec![order])])).0;
            assert_eq!(
                changed.players[at].science_conversion,
                ScienceConversion::Gold
            );
            let kept = resolve_turn(&state, &BTreeMap::new()).0;
            assert_eq!(promises(&changed), promises(&kept), "{faction:?} {to:?}");
            let mut stopped = state.clone();
            stopped.players[at].recursive_ai.under_way = true;
            assert_eq!(promises(&stopped), plain, "{faction:?} {to:?}");
        }
    }
}

#[test]
fn upgrade_walls_adds_the_health_its_row_promised() {
    let item = ProductionItem::Building {
        building: BuildingKind::UpgradeWalls,
    };
    let all = on_every_save(|name, mut start| {
        let mut t = Tally::default();
        // From no upgrade to the last but one.
        for (i, c) in start.cities.values_mut().enumerate() {
            c.walls_upgrades = (i % 5) as u8;
        }
        let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        let mut promised = Vec::new();
        for view in views(&start) {
            for (id, d) in cities(&view) {
                let row = d.options.iter().find(|o| o.item == item);
                let Some(o) = row.filter(|o| o.buy_block.is_none()) else {
                    continue;
                };
                let order = Order::BuyItem { city: id, item };
                orders
                    .entry(start.cities[&id].owner)
                    .or_default()
                    .push(order);
                promised.push((id, o.gain.as_ref().unwrap().walls.unwrap()));
            }
        }
        let plain = resolve_turn(&start, &BTreeMap::new()).0;
        let after = resolve_turn(&start, &orders).0;
        for (id, walls) in promised {
            let (was, now) = (&plain.cities[&id], &after.cities[&id]);
            if was.wall_tier() != start.cities[&id].wall_tier()
                || now.walls_upgrades == was.walls_upgrades
            {
                *t.skipped.entry("upgraded in both turns").or_default() += 1;
                continue;
            }
            let got = now.walls_max_hp() - was.walls_max_hp();
            let mut best = now.clone();
            best.walls_upgrades = data::MAX_WALL_UPGRADES;
            if (got, best.walls_max_hp()) != (walls.added, walls.most) {
                t.wrong
                    .push(format!("{name} {id:?}: promised {walls:?}, got {got}"));
            }
            t.checked += 1;
        }
        t
    });
    assert!(all.checked > 0);
}

/// Walls follow their owner's era, so their row must too: every people's, in every era, built and then measured.
#[test]
fn new_walls_give_the_strength_and_health_their_row_promised() {
    let start = quiet(SAVES[4].1);
    let item = ProductionItem::Building {
        building: BuildingKind::Walls,
    };
    let owner = start.players.iter().find(|p| p.faction == Faction::Egypt);
    let owner = owner.unwrap().id;
    let id = start.cities_of(owner).map(|c| c.id).next().unwrap();
    let mut seen = BTreeMap::new();
    for faction in Faction::ALL {
        for era in 0..data::MAX_WALL_TIER {
            let mut state = start.clone();
            let p = &mut state.players[owner.0 as usize];
            p.faction = faction;
            p.techs = TechId::ALL
                .iter()
                .copied()
                .filter(|t| legatum_core::eras::era_of_tech(*t) < era || *t == TechId::Masonry)
                .collect();
            assert_eq!(state.era_of(owner), era, "{faction:?}");
            let c = state.cities.get_mut(&id).unwrap();
            c.buildings.clear();
            (c.walls_level, c.walls_upgrades, c.walls_damage) = (0, 0, 0);
            c.producing = Some(item);
            c.production_stored = 10_000;
            let before = player_view(&state, owner);
            let gain = gains(cities(&before)[&id]).remove(&BuildingKind::Walls);
            if faction == Faction::Mongols {
                assert_eq!(gain, None, "the Mongols never build Walls");
                continue;
            }
            let (gain, _) = gain.unwrap();
            let walls = gain.new_walls.unwrap();
            let mut bare = state.clone();
            bare.cities.get_mut(&id).unwrap().producing = None;
            let of = |s: &GameState| {
                let view = player_view(&resolve_turn(s, &BTreeMap::new()).0, owner);
                let c = view.cities.into_iter().find(|c| c.id == id).unwrap();
                (c.strength, c.walls_max_hp, c.walls_hp, c.population)
            };
            let (was, now) = (of(&bare), of(&state));
            assert_eq!(was.3, now.3);
            assert_eq!(
                (walls.strength, walls.health, walls.health),
                (now.0 - was.0, now.1 - was.1, now.2),
                "{faction:?} in era {era}"
            );
            seen.insert((faction, era), walls);
        }
    }
    println!("{seen:?}");
    assert_eq!(
        seen.len(),
        (Faction::ALL.len() - 1) * usize::from(data::MAX_WALL_TIER)
    );
    let last = |f| seen[&(f, data::MAX_WALL_TIER - 1)];
    assert_eq!(
        (last(Faction::Rome).strength, last(Faction::Rome).health),
        (15, 500)
    );
    assert_eq!(
        (
            last(Faction::Switzerland).strength,
            last(Faction::Switzerland).standard
        ),
        (23, 15)
    );
}

/// The empire with the most cities, as `faction`, with every technology, no roads and Food to spare.
fn road_empire(faction: Faction) -> (GameState, PlayerId) {
    let mut start = quiet(SAVES[3].1);
    let owned = start.cities.values().fold(BTreeMap::new(), |mut n, c| {
        *n.entry(c.owner).or_insert(0) += 1;
        n
    });
    let owner = *owned.iter().max_by_key(|(_, n)| **n).unwrap().0;
    let at = owner.0 as usize;
    start.players[at].faction = faction;
    start.players[at].techs = TechId::ALL.iter().copied().collect();
    for tile in &mut start.map.tiles {
        tile.road = 0;
    }
    for c in start.cities.values_mut().filter(|c| c.owner == owner) {
        c.buildings = [
            BuildingKind::Granary,
            BuildingKind::Mill,
            BuildingKind::Library,
            BuildingKind::University,
        ]
        .into_iter()
        .collect();
        c.population = 4;
        c.resistance = 0;
    }
    (start, owner)
}

/// The Food that each city's Roadworks row promises.
fn road_promises(s: &GameState, owner: PlayerId) -> BTreeMap<CityId, i32> {
    let view = player_view(s, owner);
    let own = cities(&view).into_iter();
    own.filter_map(|(id, d)| Some((id, gains(d).remove(&BuildingKind::Roadworks)?.0.road_food)))
        .collect()
}

/// The Food a turn that Roadworks in `city` really add to what the empire shares.
fn roads_share(state: &GameState, owner: PlayerId, city: CityId) -> i32 {
    let item = ProductionItem::Building {
        building: BuildingKind::Roadworks,
    };
    let laid = resolve_turn(
        state,
        &BTreeMap::from([(owner, vec![Order::BuyItem { city, item }])]),
    )
    .0;
    let mut built = state.clone();
    economy::install_building(
        built.cities.get_mut(&city).unwrap(),
        BuildingKind::Roadworks,
    );
    for (tile, laid) in built.map.tiles.iter_mut().zip(&laid.map.tiles) {
        tile.road = laid.road;
    }
    built.map.roaded = laid.map.roaded;
    (ten_turns(built, owner) - ten_turns(state.clone(), owner)) / 10
}

/// Food made from Science, or by a Food project, can stop with one order, so new roads promise nothing of it.
#[test]
fn roadworks_promise_the_same_food_whatever_science_is_converted_into() {
    let (start, owner) = road_empire(Faction::Rome);
    let at = owner.0 as usize;
    let roads = |s: &GameState| road_promises(s, owner);
    let convert = |to| {
        let mut s = start.clone();
        s.players[at].science_conversion = to;
        s
    };
    let gold = convert(ScienceConversion::Gold);
    let plain = roads(&gold);
    println!("{plain:?}");
    let (&city, &promised) = plain.iter().max_by_key(|(_, n)| **n).unwrap();
    assert!(promised > 0);
    let shares = |s: &GameState| roads_share(s, owner, city);
    assert_eq!(shares(&gold), promised);
    let food = convert(ScienceConversion::Food);
    assert!(
        shares(&food) > promised,
        "converted Science must be shared here"
    );
    assert_eq!(roads(&food), plain);
    assert_eq!(roads(&convert(ScienceConversion::Production)), plain);
    // Another step of Recursive AI stops the conversion.
    let mut stopped = food.clone();
    stopped.players[at].recursive_ai.under_way = true;
    assert_eq!(roads(&stopped), plain);
    assert_eq!(shares(&stopped), promised);
    // An order changes it. Cities grew that turn, so the next row is compared with what the roads really share.
    let to = ScienceConversion::Production;
    let order = Order::SetScienceConversion { to };
    let changed = resolve_turn(&food, &BTreeMap::from([(owner, vec![order])])).0;
    assert_eq!(changed.players[at].science_conversion, to);
    assert_eq!(shares(&changed), roads(&changed)[&city]);
    // A Food project in every city.
    let mut projects = gold.clone();
    for c in projects.cities.values_mut().filter(|c| c.owner == owner) {
        c.producing = Some(ProductionItem::Project {
            project: IndustryProject::Food,
        });
    }
    assert!(shares(&projects) > promised);
    assert_eq!(roads(&projects), plain);
}

/// Nothing temporary counts: not who picked a build (a governor's pick is made faster), and not a project. Only in
/// Egypt does building change the promise, since its surplus Food builds and so is not shared.
#[test]
fn roadworks_promise_the_same_food_whoever_picked_the_build() {
    let project = |project| ProductionItem::Project { project };
    let grow = Some(project(IndustryProject::Grow));
    let builds = [
        None,
        grow,
        Some(project(IndustryProject::Food)),
        Some(project(IndustryProject::Gold)),
        Some(project(IndustryProject::Science)),
        Some(ProductionItem::Unit {
            unit: UnitKind::Scout,
        }),
        Some(ProductionItem::Building {
            building: BuildingKind::Market,
        }),
    ];
    for faction in Faction::ALL {
        let (start, owner) = road_empire(faction);
        let making = |item, governor: bool| {
            let mut s = start.clone();
            s.players[owner.0 as usize].science_conversion = ScienceConversion::Food;
            for c in s.cities.values_mut().filter(|c| c.owner == owner) {
                c.producing = item;
                c.governor_pick = item.filter(|_| governor);
            }
            s
        };
        let plain = road_promises(&making(None, false), owner);
        assert!(plain.values().any(|n| *n > 0), "{faction:?}: {plain:?}");
        for item in builds {
            let promises = road_promises(&making(item, false), owner);
            assert_eq!(
                road_promises(&making(item, true), owner),
                promises,
                "{faction:?} {item:?}: the governor's pick"
            );
            if faction != Faction::Egypt || !economy::egypt_nile_builds(item) {
                assert_eq!(promises, plain, "{faction:?} {item:?}");
            }
        }
        if faction == Faction::Egypt {
            // The governor's Grow really is faster, and the player's shares what the row promises.
            let unconverted = |governor| {
                let mut s = making(grow, governor);
                s.players[owner.0 as usize].science_conversion = ScienceConversion::Gold;
                s
            };
            let (&city, &promised) = plain.iter().max_by_key(|(_, n)| **n).unwrap();
            assert_eq!(roads_share(&unconverted(false), owner, city), promised);
            assert!(roads_share(&unconverted(true), owner, city) > promised);
        }
    }
}

/// These cities don't keep what they make, so their rows promise no number.
#[test]
fn a_city_that_does_not_keep_its_yields_promises_nothing() {
    type Change = fn(&mut GameState, CityId);
    let changes: [(&str, Change); 4] = [
        ("razed", |s, id| {
            s.cities.get_mut(&id).unwrap().razing = true
        }),
        ("resisting", |s, id| {
            s.cities.get_mut(&id).unwrap().resistance = 3
        }),
        ("held by an occupation", |s, id| {
            let owner = s.cities[&id].owner;
            let enemy = s.players.iter().find(|p| p.alive && s.at_war(owner, p.id));
            s.cities.get_mut(&id).unwrap().occupied_from = Some(enemy.unwrap().id);
        }),
        ("paying for the Royal Tomb", |s, id| {
            let owner = s.cities[&id].owner.0 as usize;
            s.players[owner].tomb_work = true;
        }),
    ];
    let start = quiet(SAVES[3].1);
    let at_war = |c: &&legatum_core::state::City| {
        let mut others = start.players.iter();
        c.resistance == 0 && others.any(|p| p.alive && start.at_war(c.owner, p.id))
    };
    let city = start.cities.values().find(at_war).unwrap();
    let promises = |s: &GameState| {
        let view = player_view(s, city.owner);
        let d = cities(&view)[&city.id];
        // Walls give strength and health, which such a city does keep.
        gains(d)
            .into_iter()
            .filter(|(_, g)| g.0.walls.is_none() && g.0.new_walls.is_none())
            .count()
    };
    assert!(promises(&start) > 0);
    for (what, change) in changes {
        let mut state = start.clone();
        change(&mut state, city.id);
        assert_eq!(promises(&state), 0, "{what}");
    }
}

/// Food sharing adds over ten turn numbers at one harvest: it pays out its tenths of a Food in turn.
fn ten_turns(mut state: GameState, player: PlayerId) -> i32 {
    let first = state.turn;
    let of = |turn| {
        state.turn = turn;
        let view = player_view(&state, player);
        cities(&view).values().map(|d| d.shared_food).sum::<i32>()
    };
    (first..first + 10).map(of).sum()
}

#[test]
fn roadworks_open_the_silk_road_and_share_the_food_their_row_promised() {
    let all = on_every_save(|name, start| {
        let mut t = Tally::default();
        let before = views(&start);
        let unchanged = resolve_turn(&start, &BTreeMap::new()).0;
        let baseline = views(&unchanged);
        let item = ProductionItem::Building {
            building: BuildingKind::Roadworks,
        };
        let rows: Vec<Vec<_>> = before
            .iter()
            .map(|view| {
                let own = cities(view).into_iter().filter_map(|(id, d)| {
                    let row = d
                        .options
                        .iter()
                        .find(|o| o.item == item && o.buy_block.is_none())?;
                    Some((id, *row.gain.clone()?))
                });
                own.collect()
            })
            .collect();
        let shared = |state: &GameState| -> Vec<i32> {
            let own = rows.iter().zip(&state.players);
            own.map(|(own, p)| match own[..] {
                [] => 0,
                _ => ten_turns(state.clone(), p.id),
            })
            .collect()
        };
        let (shared_before, shared_after) = (shared(&start), shared(&unchanged));
        for round in 0..rows.iter().map(Vec::len).max().unwrap_or(0) {
            for (at, own) in rows.iter().enumerate() {
                let Some((id, gain)) = own.get(round) else {
                    continue;
                };
                let player = &start.players[at];
                let orders =
                    BTreeMap::from([(player.id, vec![Order::BuyItem { city: *id, item }])]);
                let played = resolve_turn(&start, &orders).0;
                let after = player_view(&played, player.id);
                let (plain, with) = (cities(&baseline[at]), cities(&after));
                let (Some(was), Some(a), Some(b)) =
                    (cities(&before[at]).remove(id), plain.get(id), with.get(id))
                else {
                    *t.skipped.entry("the city was lost").or_default() += 1;
                    continue;
                };
                if !b.buildings.contains(&BuildingKind::Roadworks) {
                    *t.skipped.entry("the building did not arrive").or_default() += 1;
                    continue;
                }
                // The row's own promise: the building and the roads it lays, in the cities as they were when it was read.
                let mut standing = start.clone();
                economy::install_building(
                    standing.cities.get_mut(id).unwrap(),
                    BuildingKind::Roadworks,
                );
                for (tile, laid) in standing.map.tiles.iter_mut().zip(&played.map.tiles) {
                    tile.road = laid.road;
                }
                standing.map.roaded = played.map.roaded;
                let view = player_view(&standing, player.id);
                let stands = idle(cities(&view)[id]) - idle(was);
                let food = ten_turns(standing, player.id) - shared_before[at];
                if stands != gain.total || food.max(0) / 10 != gain.road_food {
                    t.wrong.push(format!(
                        "{name} {:?} {id:?}: promised {:?} and {} Food by road, gives {stands:?} and {food} over ten turn numbers",
                        player.faction, gain.total, gain.road_food
                    ));
                }
                // Then the turn is played. The harvest can change as it ends, so that is compared with the next row.
                let Some((now, _)) = gains(a).remove(&BuildingKind::Roadworks) else {
                    *t.skipped.entry("the next row has no number").or_default() += 1;
                    continue;
                };
                t.changed += usize::from(idle(was) != idle(a) || now.road_food != gain.road_food);
                let got = idle(b) - idle(a);
                let food = ten_turns(played, player.id) - shared_after[at];
                if got != now.total || food.max(0) / 10 != now.road_food {
                    t.wrong.push(format!(
                        "{name} {:?} {id:?}: promised {:?} and {} Food by road, got {got:?} and {food} in ten turns",
                        player.faction, now.total, now.road_food
                    ));
                }
                t.checked += 1;
                t.silk_roads += usize::from(now.silk_road > 0);
                t.road_food += usize::from(now.road_food > 0);
            }
        }
        t
    });
    assert!(all.silk_roads > 0 && all.road_food > 0);
}

/// Compare every improvement offered to the same empire under each people's rules.
/// Finish one tile per city each turn, including for the Inca who cannot buy it.
#[test]
fn improvement_promises_match_the_finished_tiles() {
    for faction in Faction::ALL {
        let (mut state, owner) = road_empire(faction);
        state.player_mut(owner).science_conversion = ScienceConversion::Gold;
        // road_empire changes population. Its saved Food could grow every city on this turn.
        for city in state.cities.values_mut().filter(|c| c.owner == owner) {
            city.food_stored = data::growth_threshold(city.population) / 2;
            city.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Scout,
            });
            city.production_stored = 0;
        }
        for tile in &mut state.map.tiles {
            if tile.owner == Some(owner) {
                tile.improved = false;
                tile.pillaged = false;
                tile.terrain_improvement = None;
            }
        }
        let view = player_view(&state, owner);
        let ai = legatum_core::view::ai_view(&state, owner);
        let decisions = cities(&ai);
        let mut choices = BTreeMap::new();
        for (id, d) in cities(&view) {
            for o in &d.options {
                let ProductionItem::Improvement { tile, improvement } = o.item else {
                    continue;
                };
                let choice = decisions[&id]
                    .options
                    .iter()
                    .find(|a| a.item == o.item)
                    .unwrap();
                assert!(choice.gain.is_none());
                assert_eq!(
                    choice.improvement.as_ref().unwrap().gain,
                    o.improvement.as_ref().unwrap().gain
                );
                let gain = o.gain.as_ref().expect("city yield preview").total;
                choices
                    .entry(id)
                    .or_insert_with(Vec::new)
                    .push((tile, improvement, gain, idle(d)));
            }
        }
        let baseline = resolve_turn(&state, &BTreeMap::new()).0;
        let next = player_view(&baseline, owner);
        let plain = cities(&next);
        let mut checked = 0;
        for index in 0..choices.values().map(Vec::len).max().unwrap() {
            let mut built = state.clone();
            let mut promised = Vec::new();
            for (&id, options) in &choices {
                let Some(&(tile, kind, gain, before)) = options.get(index) else {
                    continue;
                };
                legatum_core::improvements::complete_kind(&mut built, tile, kind);
                let now = economy::city_yield_totals(&built, &built.cities[&id], None, None);
                assert_eq!(now - before, gain, "{faction:?} {id:?} {kind:?}");
                // When a turn changes other yields too, use the row for that turn, as for buildings.
                let d = plain[&id];
                let item = ProductionItem::Improvement {
                    tile,
                    improvement: kind,
                };
                let Some(row) = d.options.iter().find(|o| o.item == item) else {
                    continue;
                };
                promised.push((id, kind, idle(d) + row.gain.as_ref().unwrap().total));
            }
            let after = resolve_turn(&built, &BTreeMap::new()).0;
            let with = player_view(&after, owner);
            let finished = cities(&with);
            for (id, kind, expected) in promised {
                assert_eq!(idle(finished[&id]), expected, "{faction:?} {id:?} {kind:?}");
                checked += 1;
            }
        }
        assert!(checked > 0, "{faction:?}");
    }
}
