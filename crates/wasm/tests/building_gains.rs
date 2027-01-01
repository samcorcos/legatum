//! What a build row promises is what the city gets (#4777). Real saved games are played one turn with and without each
//! building, for every people and every building a city can have, and the difference is compared with the promise.
use legatum_core::state::GameState;
use legatum_core::types::{CityId, IndustryProject, ProductionItem, UnitKind, Yields};
use legatum_core::view::{CityDetail, PlayerView, player_view};
use legatum_core::{BuildingKind, Faction, Order, PlayerId, economy, resolve_turn};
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
    let game = legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap();
    let session = Session::from_save_json(&game, |_| BrainKind::Scripted).unwrap();
    session.state.clone()
}

fn food(food: i32) -> Yields {
    Yields::new(food, 0, 0, 0)
}

/// With nothing being built, before roads share Food: what a row's number counts.
fn idle(d: &CityDetail) -> Yields {
    d.idle_yields.as_ref().unwrap().total - food(d.shared_food)
}

/// What the city makes with its build going on, less what a project or a governor makes of it. Egypt's build progress
/// counts as the Food it came from.
fn working(d: &CityDetail, faction: Faction) -> Yields {
    let mut sum = Yields::ZERO;
    for s in &d.yields.sources {
        let made_from_production = [
            "Gold project",
            "Science project",
            "Food project",
            "Governor",
            "Recursive AI (",
        ]
        .iter()
        .any(|l| s.label.starts_with(l) && (faction == Faction::Egypt || !l.starts_with("Rec")));
        if !made_from_production && !s.label.ends_with(" by road") {
            sum += s.yields;
        }
    }
    if faction == Faction::Egypt {
        sum = Yields::new(sum.food + sum.production, 0, sum.gold, sum.science);
    }
    sum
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
    /// Something else changed the city that turn, such as a claimed tile or an enemy on its land.
    skipped: usize,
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
    for p in &mut state.players {
        p.gold = 1_000_000;
        p.researching = None;
        p.research_queue.clear();
        // Some of these saves are older than missions that ask for a payment, and can't play one on.
        p.missions.clear();
    }
    for (i, c) in state.cities.values_mut().enumerate() {
        // What a city makes must not change its number, so one in three trains a Scout and one in three runs a project.
        match i % 3 {
            0 => {
                c.producing = Some(ProductionItem::Unit {
                    unit: UnitKind::Scout,
                })
            }
            1 => {
                c.producing = Some(ProductionItem::Project {
                    project: IndustryProject::Gold,
                })
            }
            _ => {}
        }
        c.food_stored = legatum_core::data::growth_threshold(c.population) / 2;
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
        all.skipped += t.skipped;
        all.not_listed += t.not_listed;
        all.scouts += t.scouts;
        all.projects += t.projects;
        all.silk_roads += t.silk_roads;
        all.road_food += t.road_food;
        all.wrong.extend(t.wrong);
    }
    println!(
        "checked {} (locked {}, Scouts {}, projects {}, not the listed yields {}, Silk Roads {}, road Food {}), skipped {}",
        all.checked,
        all.locked,
        all.scouts,
        all.projects,
        all.not_listed,
        all.silk_roads,
        all.road_food,
        all.skipped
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
            if building == BuildingKind::Roadworks {
                continue; // Its roads change other cities, so it has its own test.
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
            for (at, faction, id, gain, open) in promised {
                let one = |v: &[PlayerView]| cities(&v[at]).get(&id).map(|d| (*d).clone());
                let (Some(was), Some(plain), Some(with)) =
                    (one(&before), one(&baseline), one(&after))
                else {
                    t.skipped += 1;
                    continue;
                };
                if idle(&was) != idle(&plain)
                    || plain.producing != with.producing
                    || !with.buildings.contains(&building)
                {
                    t.skipped += 1;
                    continue;
                }
                let got = idle(&with) - idle(&plain);
                let got_working = working(&with, faction) - working(&plain, faction);
                if got != gain.total || got_working != gain.total {
                    t.wrong.push(format!(
                        "{name} {faction:?} {id:?} {building:?} making {:?}: promised {:?}, got {got:?}, working {got_working:?}",
                        plain.producing, gain.total
                    ));
                }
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
                t.skipped += 1;
                continue;
            }
            let got = now.walls_max_hp() - was.walls_max_hp();
            let mut best = now.clone();
            best.walls_upgrades = legatum_core::data::MAX_WALL_UPGRADES;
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
        // Upgrade Walls gives health, which such a city does keep.
        gains(d)
            .into_iter()
            .filter(|(_, g)| g.0.walls.is_none())
            .count()
    };
    assert!(promises(&start) > 0);
    for (what, change) in changes {
        let mut state = start.clone();
        change(&mut state, city.id);
        assert_eq!(promises(&state), 0, "{what}");
    }
}

#[test]
fn roadworks_open_the_silk_road_and_share_the_food_their_row_promised() {
    let all = on_every_save(|name, start| {
        let mut t = Tally::default();
        let before = views(&start);
        let baseline = views(&resolve_turn(&start, &BTreeMap::new()).0);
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
        for round in 0..rows.iter().map(Vec::len).max().unwrap_or(0) {
            for (at, own) in rows.iter().enumerate() {
                let Some((id, gain)) = own.get(round) else {
                    continue;
                };
                let player = &start.players[at];
                let orders =
                    BTreeMap::from([(player.id, vec![Order::BuyItem { city: *id, item }])]);
                let after = player_view(&resolve_turn(&start, &orders).0, player.id);
                let (plain, with) = (cities(&baseline[at]), cities(&after));
                let (Some(was), Some(a), Some(b)) =
                    (cities(&before[at]).remove(id), plain.get(id), with.get(id))
                else {
                    t.skipped += 1;
                    continue;
                };
                // Today's harvest is what the number is for, so another city's change that turn voids the comparison.
                let promised_again = gains(a).remove(&BuildingKind::Roadworks);
                if promised_again.is_none_or(|g| g.0.road_food != gain.road_food) {
                    println!(
                        "harvest changed: {name} {:?} {id:?}: {:?}",
                        player.faction, gain.road_food
                    );
                    t.skipped += 1;
                    continue;
                }
                if idle(was) != idle(a) || !b.buildings.contains(&BuildingKind::Roadworks) {
                    t.skipped += 1;
                    continue;
                }
                let shared = |all: &BTreeMap<CityId, &CityDetail>| {
                    all.values().map(|d| d.shared_food).sum::<i32>()
                };
                let food = shared(&with) - shared(&plain);
                let got = idle(b) - idle(a);
                if got != gain.total || (food - gain.road_food).abs() > 1 {
                    t.wrong.push(format!(
                        "{name} {:?} {id:?}: promised {:?} and {} Food by road, got {got:?} and {food}",
                        player.faction, gain.total, gain.road_food
                    ));
                }
                t.checked += 1;
                t.silk_roads +=
                    usize::from(gain.after.is_some() && player.faction == Faction::Mongols);
                t.road_food += usize::from(gain.road_food > 0);
            }
        }
        t
    });
    assert!(all.silk_roads > 0 && all.road_food > 0);
}
