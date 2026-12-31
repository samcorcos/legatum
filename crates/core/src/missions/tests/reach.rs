//! Which rival cities an army can get to (`missions::reach`), on a field with one row across it
//! that each test makes into water, mountains, closed land or fog.
use super::named::{Field, field, names, set_war};
use super::*;
use crate::state::Tile;

const NEAREST: Deed = Deed::Take {
    aim: Aim::Nearest,
    cities: 1,
    terms: Terms::Taken,
};
const P2: PlayerId = PlayerId(2);
/// Between the home cities (row 4) and the rival's (rows 10 and 14), on nobody's land.
const ROW: i32 = 7;

/// Change every tile of the row.
fn row(s: &mut GameState, change: impl Fn(&mut Tile)) {
    for x in 0..s.map.width {
        let i = s.map.index(at(x, ROW)).unwrap();
        change(&mut s.map.tiles[i]);
    }
}

fn wall(s: &mut GameState, terrain: Terrain) {
    row(s, |t| t.terrain = terrain);
}

fn way(s: &GameState, c: CityId) -> Option<Way> {
    let city = &s.cities[&c];
    Reach::new(s, P0).way(city, city.owner)
}

fn preview(s: &GameState, f: &Field) -> Result<Vec<CityId>, String> {
    let (_, m) = hand_made(s, f.town, &[NEAREST]);
    targets::preview(&Reach::new(s, P0), &m).map(|t| t.iter().map(|t| t.city).collect())
}

fn know(s: &mut GameState, tech: TechId) {
    s.player_mut(P0).techs.insert(tech);
}

#[test]
fn an_open_road_is_priced_in_moves() {
    let f = field();
    let near = way(&f.s, f.near).unwrap();
    assert_eq!((near.water, near.through.len()), (0, 0));
    assert!(near.cost >= 6, "{near:?}");
    // Rough ground costs more, and the order follows the cost, not the distance.
    let mut s = f.s.clone();
    wall(&mut s, Terrain::Hills);
    assert!(way(&s, f.near).unwrap().cost > near.cost);
}

/// A lake or a sea stops an army until its people can cross it.
#[test]
fn water_opens_with_its_technology() {
    let f = field();
    let mut s = f.s.clone();
    s.player_mut(P0).techs.remove(&crate::data::EMBARK_TECH);
    wall(&mut s, Terrain::Coast);
    assert_eq!(way(&s, f.near), None);
    let why = preview(&s, &f).unwrap_err();
    assert!(why.contains("No known route"), "{why}");
    know(&mut s, crate::data::EMBARK_TECH);
    assert_eq!(way(&s, f.near).unwrap().water, 1);
    assert_eq!(preview(&s, &f), Ok(vec![f.near, f.far]));
    // Deep water needs the colonies' rule and its own technology.
    wall(&mut s, Terrain::Ocean);
    assert_eq!(way(&s, f.near), None);
    know(&mut s, crate::colonies::OCEAN_TECH);
    assert_eq!(way(&s, f.near), None);
}

#[test]
fn an_ocean_is_crossed_only_with_colonies_and_its_technology() {
    // Wider than the strip the colonies take, so the field lies at home.
    let mut s = crate::rules::test_support::war_game(
        7,
        20 + crate::colonies::WIDTH,
        20,
        &[(Faction::Russia, 0), (Faction::Rome, 1)],
    );
    s.setup.rule_experiments.colonies = true;
    found(&mut s, P0, at(8, 3));
    let theirs = found(&mut s, P1, at(8, 12));
    (0..s.map.len()).for_each(|i| s.player_mut(P0).explored.set(i));
    wall(&mut s, Terrain::Ocean);
    know(&mut s, crate::data::EMBARK_TECH);
    s.player_mut(P0).techs.remove(&crate::colonies::OCEAN_TECH);
    assert_eq!(way(&s, theirs), None);
    know(&mut s, crate::colonies::OCEAN_TECH);
    assert_eq!(way(&s, theirs).unwrap().water, 1);
}

/// The last step may be made from the water.
#[test]
fn an_island_city_is_reached_from_the_coast() {
    let f = field();
    let mut s = f.s.clone();
    for h in s.cities[&f.near].pos.neighbors() {
        let i = s.map.index(h).unwrap();
        s.map.tiles[i].terrain = Terrain::Coast;
    }
    s.player_mut(P0).techs.remove(&crate::data::EMBARK_TECH);
    assert_eq!(preview(&s, &f), Ok(vec![f.far]));
    know(&mut s, crate::data::EMBARK_TECH);
    assert!(way(&s, f.near).unwrap().water > 0);
}

#[test]
fn only_a_mountain_people_crosses_the_mountains() {
    let f = field();
    let mut s = f.s.clone();
    wall(&mut s, Terrain::Mountains);
    assert_eq!(way(&s, f.near), None);
    s.player_mut(P0).faction = Faction::Switzerland;
    assert!(way(&s, f.near).is_some());
}

/// A near city no army can get to gives way to a distant one, and is never even a spare.
#[test]
fn a_blocked_neighbour_gives_way_to_a_distant_rival() {
    let f = field();
    let mut s = f.s.clone();
    for h in s.cities[&f.near].pos.neighbors() {
        let i = s.map.index(h).unwrap();
        s.map.tiles[i].terrain = Terrain::Mountains;
    }
    assert_eq!(preview(&s, &f), Ok(vec![f.far]));
}

/// War opens the land of the empire it is fought against and no other.
#[test]
fn the_land_between_decides() {
    let f = field();
    let mut s = f.s.clone();
    row(&mut s, |t| t.owner = Some(P2));
    assert_eq!(way(&s, f.near), None);
    assert_eq!(
        preview(&s, &f).unwrap_err(),
        "No known route to a rival city it can name"
    );
    // Its own land never closes a city, at War or not.
    let mut own = f.s.clone();
    row(&mut own, |t| t.owner = Some(P1));
    set_war(&mut own, P1, None);
    assert_eq!(way(&own, f.near).unwrap().through, []);
    // Leave to pass, an Alliance or a War with the third empire each open it, and are named.
    let (a, b) = (s.team_of(P0), s.team_of(P2));
    let mut leave = s.clone();
    leave
        .diplomacy
        .as_mut()
        .unwrap()
        .open_borders
        .insert((a, b));
    let mut allied = s.clone();
    allied.diplomacy.as_mut().unwrap().start_alliance(a, b);
    let mut war = s.clone();
    set_war(&mut war, P2, Some(4));
    for open in [leave, allied, war] {
        assert_eq!(way(&open, f.near).unwrap().through, [P2]);
    }
}

/// An ally's city lets the army through. Anybody else's stops it.
#[test]
fn an_allied_city_is_a_gate() {
    let f = field();
    let mut s = f.s.clone();
    wall(&mut s, Terrain::Mountains);
    let gate = at(12, ROW);
    let i = s.map.index(gate).unwrap();
    s.map.tiles[i].terrain = Terrain::Grassland;
    found(&mut s, P2, gate);
    let (a, b) = (s.team_of(P0), s.team_of(P2));
    s.diplomacy.as_mut().unwrap().open_borders.insert((a, b));
    assert_eq!(way(&s, f.near), None);
    let mut war = s.clone();
    set_war(&mut war, P2, Some(4));
    assert_eq!(way(&war, f.near), None);
    s.diplomacy.as_mut().unwrap().start_alliance(a, b);
    assert_eq!(way(&s, f.near).unwrap().through, [P2]);
}

/// The army crosses it in one turn and never stops inside, nor attacks from inside.
#[test]
fn an_allied_city_is_crossed_in_one_move_or_not_at_all() {
    let f = field();
    let mut s = f.s.clone();
    // The gate stands beside the rival city, in a row of mountains.
    let (gate, goal) = (at(12, 9), s.cities[&f.near].pos);
    assert_eq!(gate.distance(goal), 1);
    for x in 0..s.map.width {
        s.map.get_mut(at(x, 9)).unwrap().terrain = Terrain::Mountains;
    }
    s.map.get_mut(gate).unwrap().terrain = Terrain::Grassland;
    let id = found(&mut s, P2, at(4, 7));
    s.cities.get_mut(&id).unwrap().pos = gate;
    let (a, b) = (s.team_of(P0), s.team_of(P2));
    s.diplomacy.as_mut().unwrap().start_alliance(a, b);
    let beyond = |s: &mut GameState, terrain| {
        for h in gate.neighbors().into_iter().filter(|h| *h != goal) {
            if h.to_offset().1 > 9 {
                s.map.get_mut(h).unwrap().terrain = terrain;
            }
        }
    };
    assert!(way(&s, f.near).is_some(), "out onto flat land");
    // Out onto hills takes more than an ordinary infantry unit's two moves.
    beyond(&mut s, Terrain::Hills);
    assert_eq!(way(&s, f.near), None);
    beyond(&mut s, Terrain::Mountains);
    assert_eq!(way(&s, f.near), None, "straight into an attack");
}

/// Rough ground does not slow the Inca, so another city can be the nearest to them.
#[test]
fn the_nearest_city_follows_the_peoples_own_movement() {
    let f = field();
    let mut s = f.s.clone();
    for y in 5..=9 {
        for x in 8..s.map.width {
            s.map.get_mut(at(x, y)).unwrap().terrain = Terrain::Hills;
        }
    }
    assert_eq!(preview(&s, &f), Ok(vec![f.far, f.near]));
    s.player_mut(P0).faction = Faction::Inca;
    assert_eq!(preview(&s, &f), Ok(vec![f.near, f.far]));
    let off = &mut s.setup.rule_experiments.faction_rules_off;
    off.insert(crate::experiments::FactionRule::IncaTerrainMobility);
    assert_eq!(preview(&s, &f), Ok(vec![f.far, f.near]));
}

/// Everything a player is told about its missions, the cities each could go to included.
fn told(s: &GameState) -> String {
    let v = views(s, P0, &s.player(P0).explored);
    let v: Vec<_> = v
        .iter()
        .map(|m| (&m.blocker, &m.targets, &m.demand, &m.cities))
        .collect();
    serde_json::to_string(&v).unwrap()
}

/// What each order to begin a mission is answered.
fn answers(s: &GameState) -> Vec<Result<(), String>> {
    let cities: Vec<_> = s.cities_of(P0).map(|c| c.id).collect();
    Slot::all()
        .flat_map(|x| cities.iter().map(move |c| (x, *c)))
        .map(|(x, c)| check_order(s, s, P0, x.chapter, x.route, Some(c)))
        .collect()
}

/// A Yam Relay Station opens its holder's land to everybody. Of an empire never met, it says nothing.
#[test]
fn a_strangers_station_changes_nothing_a_player_is_told() {
    let mut f = field();
    open_age(&mut f.s, 9);
    row(&mut f.s, |t| t.owner = Some(P2));
    let town = found(&mut f.s, P2, at(17, 16));
    let i = f.s.map.index(at(17, 16)).unwrap();
    let mut seen = f.s.player(P0).explored.clone();
    seen = {
        let mut left = BitSet::new(f.s.map.len());
        (0..f.s.map.len())
            .filter(|n| *n != i && seen.get(*n))
            .for_each(|n| left.set(n));
        left
    };
    f.s.player_mut(P0).explored = seen;
    let (a, b) = (f.s.team_of(P0), f.s.team_of(P2));
    let build = |s: &mut GameState| {
        let c = s.cities.get_mut(&town).unwrap();
        c.buildings.insert(BuildingKind::YamRelayStation);
        s.player_mut(P2).hall_city = Some(town);
    };
    let mut met = f.s.clone();
    let contacts = f.s.diplomacy.as_mut().unwrap().contacts.as_mut().unwrap();
    contacts.remove(&(a.min(b), a.max(b)));
    let mut with = f.s.clone();
    build(&mut with);
    assert_eq!(told(&f.s), told(&with));
    assert_eq!(answers(&f.s), answers(&with));
    assert_eq!(way(&with, f.near), None);
    // Of an empire it has met, the station is known and opens the way.
    assert_eq!(way(&met, f.near), None);
    build(&mut met);
    assert_eq!(way(&met, f.near).unwrap().through, [P2]);
}

/// A game saved and loaded each turn goes on as the one never saved: the names stay, the way is cut
/// off and opens again.
#[test]
fn a_reloaded_game_keeps_the_names_and_the_warning() {
    let mut f = field();
    let slot = super::named::take_slot(&mut f.s, f.town);
    begin(&mut f.s, slot, f.town);
    f.s.player_mut(P0).is_human = true;
    let named = names(record(&f.s, P0, slot).unwrap());
    let (mut played, mut loaded) = (f.s.clone(), f.s);
    for (turn, owner) in [None, Some(P2), Some(P2), None, None]
        .into_iter()
        .enumerate()
    {
        loaded = serde_json::from_str(&serde_json::to_string(&loaded).unwrap()).unwrap();
        for s in [&mut played, &mut loaded] {
            row(s, |t| t.owner = owner);
            *s = resolve_turn(s, &BTreeMap::new()).0;
            let r = record(s, P0, slot).unwrap();
            assert_eq!(names(r), named);
            assert_eq!(r.cut_off, owner.is_some(), "turn {turn}");
        }
        assert_eq!(played.hash(), loaded.hash(), "turn {turn}");
    }
}

/// What lies in the fog changes nothing a player is shown.
#[test]
fn unseen_ground_is_no_way_and_gives_nothing_away() {
    let f = field();
    let mut s = f.s.clone();
    let mut left = BitSet::new(s.map.len());
    for i in 0..s.map.len() {
        if s.map.hex_at(i).to_offset().1 != ROW {
            left.set(i);
        }
    }
    s.player_mut(P0).explored = left;
    open_age(&mut s, 9);
    let (open, answered) = (told(&s), answers(&s));
    assert_eq!(way(&s, f.near), None);
    wall(&mut s, Terrain::Mountains);
    row(&mut s, |t| t.owner = Some(P2));
    assert_eq!((told(&s), answers(&s)), (open, answered));
}

/// A border that closes after the mission began is told once, and cancels nothing.
#[test]
fn a_closed_border_warns_once_and_never_cancels() {
    let mut f = field();
    let slot = super::named::take_slot(&mut f.s, f.town);
    begin(&mut f.s, slot, f.town);
    f.s.player_mut(P0).is_human = true;
    let named = names(record(&f.s, P0, slot).unwrap());
    let turn = |s: &mut GameState| {
        let mut events = Vec::new();
        update(s, &mut events);
        assert_eq!(names(record(s, P0, slot).unwrap()), named, "{events:?}");
        events
            .iter()
            .filter(|e| matches!(e, Event::MissionCutOff { .. }))
            .count()
    };
    assert_eq!(turn(&mut f.s), 0);
    for _ in 0..2 {
        row(&mut f.s, |t| t.owner = Some(P2));
        assert_eq!((turn(&mut f.s), turn(&mut f.s)), (1, 0));
        row(&mut f.s, |t| t.owner = None);
        assert_eq!(turn(&mut f.s), 0);
    }
}

/// The whole tree, with a city list for each mission, asks for one search per rival team.
#[test]
fn a_full_tree_searches_once_for_each_rival() {
    let mut f = field();
    found(&mut f.s, P0, at(8, 4));
    found(&mut f.s, P2, at(17, 13));
    open_age(&mut f.s, 9);
    let before = super::super::reach::searches();
    let v = views(&f.s, P0, &f.s.player(P0).explored);
    assert!(
        v.iter()
            .any(|m| m.cities.iter().any(|c| c.targets.len() == 3))
    );
    assert_eq!(super::super::reach::searches() - before, 2);
}

/// What a full view of the missions costs on a large map: eight empires with eight towns each, all
/// of it known, and three Wars. Run it by hand, before and after a change to the search:
/// `cargo test -p legatum-core --release a_large_map -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn a_large_map_is_searched_quickly() {
    let people = [
        Faction::Russia,
        Faction::Rome,
        Faction::India,
        Faction::Egypt,
        Faction::Athens,
        Faction::Celts,
        Faction::Germany,
        Faction::Sparta,
    ];
    let seats: Vec<_> = people.into_iter().zip(0..).collect();
    let mut s = crate::rules::test_support::war_game(7, 120, 80, &seats);
    for (seat, _) in people.iter().enumerate() {
        let (x, y) = (15 + 28 * (seat as i32 % 4), 10 + 40 * (seat as i32 / 4));
        for n in 0..8 {
            found(
                &mut s,
                PlayerId(seat as u8),
                at(x + 6 * (n % 4) - 9, y + 7 * (n / 4)),
            );
        }
    }
    (0..s.map.len()).for_each(|i| s.player_mut(P0).explored.set(i));
    let teams = s.teams();
    let mut d = crate::diplomacy::DiplomacyState::new(teams.iter().copied());
    for a in &teams {
        for b in teams.iter().filter(|b| *b > a) {
            d.meet(*a, *b);
        }
    }
    s.diplomacy = Some(d);
    for (war, foe) in [1, 2, 5].into_iter().enumerate() {
        set_war(&mut s, PlayerId(foe), Some(war as u32 + 1));
    }
    open_age(&mut s, 9);
    let seen = s.player(P0).explored.clone();
    let before = super::super::reach::searches();
    let mut times: Vec<_> = (0..15)
        .map(|_| {
            let start = std::time::Instant::now();
            std::hint::black_box(views(&s, P0, &seen));
            start.elapsed()
        })
        .collect();
    times.sort();
    let searches = (super::super::reach::searches() - before) / times.len();
    println!(
        "median {:?}, {searches} searches a view",
        times[times.len() / 2]
    );
}
