//! The attack card, the AI and the engine must agree on what taking Constantinople costs
//! (`legatum_core::conquest_charge`, issue 4506).
use crate::fixture::planner;
use legatum_core::diplomacy::{RelationState, pair};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::limited_wars::{Countdown, WarToll, occupations};
use legatum_core::rules::battle::capture_city;
use legatum_core::rules::cities::found_city;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::view::player_view;
use legatum_core::*;
use std::collections::BTreeMap;

const A: PlayerId = PlayerId(0);
const BYZ: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);

struct World {
    s: GameState,
    /// A town of each empire's, in the order of the players.
    towns: Vec<CityId>,
}

/// A walks into Constantinople this turn. `teammates`: D plays on Byzantium's team.
fn world(teammates: bool) -> World {
    let mut setup = GameSetup::all_ai(11);
    (setup.width, setup.height, setup.barbarians) = (40, 24, false);
    setup.rule_experiments.start_met = true;
    setup.players.truncate(4);
    let factions = [
        Faction::Switzerland,
        Faction::Byzantium,
        Faction::Athens,
        Faction::Rome,
    ];
    for (i, (p, f)) in setup.players.iter_mut().zip(factions).enumerate() {
        (p.faction, p.team) = (f, TeamId(i as u8));
    }
    if teammates {
        setup.players[3].team = TeamId(1);
    }
    let mut s = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
    s.turn = 60;
    let at = Hex::from_offset;
    let mut city = |owner, x, y| {
        let settler = spawn_unit(&mut s, owner, UnitKind::Settler, at(x, y));
        let id = found_city(&mut s, settler, &mut Vec::new()).unwrap();
        s.cities.get_mut(&id).unwrap().population = 6;
        id
    };
    let mut towns = Vec::new();
    let mut capital = None;
    for (p, x) in [(A, 4), (BYZ, 13), (C, 22), (D, 31)] {
        let first = city(p, x, 4);
        if p == BYZ {
            capital = Some(first);
        }
        towns.push(city(p, x, 10));
        city(p, x, 16);
    }
    for p in &mut s.players {
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
        p.gold = 500;
    }
    // Unequal armies, so that the weight is not 100%.
    for (p, n, x) in [(A, 6, 6), (C, 3, 24), (D, 2, 33)] {
        for i in 0..n {
            spawn_unit(&mut s, p, UnitKind::Spearman, at(x, 5 + i));
        }
    }
    let capital = capital.unwrap();
    let place = s.cities[&capital].pos;
    s.cities.get_mut(&capital).unwrap().hp = 0;
    let army = spawn_unit(&mut s, A, UnitKind::Spearman, place.neighbors()[3]);
    s.units.get_mut(&army).unwrap().goto = Some(place);
    let mut w = World { s, towns };
    w.war(A, BYZ, false);
    w
}

impl World {
    fn relate(&mut self, a: PlayerId, b: PlayerId, state: RelationState) -> (TeamId, TeamId) {
        let teams = pair(self.s.team_of(a), self.s.team_of(b));
        let d = self.s.diplomacy.as_mut().unwrap();
        let relation = d.relations.iter_mut().find(|r| (r.a, r.b) == teams);
        relation.unwrap().state = state;
        teams
    }

    /// `a` and `b` are at War, and if it `ends` this turn, each has held its cities since that was
    /// announced.
    fn war(&mut self, a: PlayerId, b: PlayerId, ends: bool) {
        let teams = self.relate(a, b, RelationState::War);
        let (turn, s) = (self.s.turn, &mut self.s);
        let held = occupations(s, teams.0, teams.1);
        let tolls = &mut s.diplomacy.as_mut().unwrap().limited.tolls;
        tolls.retain(|t| (t.a, t.b) != teams);
        tolls.push(WarToll {
            a: teams.0,
            b: teams.1,
            since: turn - 30,
            units_lost: [0; 2],
            cities_destroyed: [0; 2],
            countdown: ends.then_some(Countdown {
                ends_turn: turn,
                tired: teams.0,
                held,
            }),
        });
        tolls.sort_by_key(|t| (t.a, t.b));
    }

    /// An army of `by` takes `of`'s town.
    fn take(&mut self, of: PlayerId, by: PlayerId) -> CityId {
        let town = self.towns[usize::from(of.0)];
        capture_city(&mut self.s, town, by, &mut Vec::new());
        let at = self.s.cities[&town].pos;
        spawn_unit(&mut self.s, by, UnitKind::Spearman, at);
        town
    }

    /// It burns down this turn.
    fn burn(&mut self, town: CityId) {
        let c = self.s.cities.get_mut(&town).unwrap();
        (c.population, c.resistance, c.razing) = (1, 0, true);
    }
}

/// Each case: its name, whether D plays on Byzantium's team, what else happens that turn, and the
/// usual points all of it brings A.
type Case = (&'static str, bool, fn(&mut World), i32);

#[test]
fn the_card_the_ai_and_the_engine_charge_the_same_for_constantinople() {
    let cases: [Case; 10] = [
        ("the fall alone", false, |_| {}, 800),
        (
            "A holds a Byzantine town",
            false,
            |w| {
                w.take(BYZ, A);
            },
            1200,
        ),
        (
            "a War that ends",
            false,
            |w| {
                w.war(A, C, false);
                w.take(C, A);
                w.war(A, C, true);
            },
            1200,
        ),
        (
            "a War that ends, and leaves A without a town",
            false,
            |w| {
                w.war(A, C, false);
                w.take(A, C);
                w.war(A, C, true);
            },
            800,
        ),
        (
            "a city that burns down",
            false,
            |w| {
                w.war(A, C, false);
                let town = w.take(C, A);
                w.burn(town);
            },
            1200,
        ),
        (
            "a city that burns down as its War ends",
            false,
            |w| {
                w.war(A, C, false);
                let town = w.take(C, A);
                w.war(A, C, true);
                w.burn(town);
            },
            1200,
        ),
        (
            "a town of A's that Byzantium held to the War's end",
            false,
            |w| {
                w.take(A, BYZ);
                w.war(A, BYZ, true);
            },
            800,
        ),
        (
            "a town of a teammate of Byzantium's",
            true,
            |w| {
                w.take(D, A);
                w.war(A, BYZ, true);
            },
            1200,
        ),
        (
            "A's town, held by a teammate of Byzantium's",
            true,
            |w| {
                w.take(A, D);
                w.war(A, BYZ, true);
            },
            800,
        ),
        (
            "an ally of A's keeps a Byzantine town",
            false,
            |w| {
                w.relate(A, D, RelationState::Alliance);
                w.war(BYZ, D, false);
                w.take(BYZ, D);
            },
            800,
        ),
    ];
    let mut weights = std::collections::BTreeSet::new();
    for (name, teammates, change, usual) in cases {
        let mut w = world(teammates);
        change(&mut w);
        let view = player_view(&w.s, A);
        let fall = &view.byzantine_capitals[0];
        let card = fall.charge.expect(name);
        let [_, ai] = planner(&view, 1).points_with_fall(fall);
        let (next, _) = resolve_turn(&w.s, &BTreeMap::new());
        assert!(!next.player(BYZ).alive, "{name}: Constantinople falls");
        let team = next.team_of(A);
        let conquests = &next.diplomacy.as_ref().unwrap().limited.conquests;
        let charged: Vec<_> = conquests.iter().filter(|c| c.team == team).collect();
        assert_eq!(charged.len(), 1, "{name}: weighed once");
        assert_eq!((card.cities, charged[0].cities), (usual, usual), "{name}");
        assert_eq!(
            (card.points, ai),
            (charged[0].points, charged[0].points),
            "{name}: the card, the AI and the engine"
        );
        weights.insert(charged[0].weight);
    }
    assert!(weights.len() > 3, "the cases differ in weight: {weights:?}");
}
