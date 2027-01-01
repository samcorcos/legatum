//! Limited wars: occupation, settlements, weariness and the neighbours' answer.

use crate::diplomacy::{RelationState, TreatyKind, pact, pair};
use crate::events::Event;
use crate::game::{blank_game, spawn_unit};
use crate::hex::Hex;
use crate::limited_wars::{self, Claim, Conquest, WarToll};
use crate::orders::Order;
use crate::rules::battle;
use crate::state::{GameSetup, GameState, Map};
use crate::types::*;
use crate::{economy, player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

mod concessions;
mod impose;
mod reparations;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);

struct World {
    s: GameState,
    /// B's capital, then its three other cities.
    b: Vec<CityId>,
    a: Vec<CityId>,
}

/// A fourth empire plays on B's team.
fn world_with<const N: usize>(factions: [Faction; N]) -> World {
    let mut setup = GameSetup::all_ai(7);
    setup.width = 36;
    setup.height = 24;
    setup.barbarians = false;
    setup.rule_experiments.start_met = true;
    setup.players.truncate(N);
    for (p, f) in setup.players.iter_mut().zip(factions) {
        p.faction = f;
    }
    if N > 3 {
        setup.players[3].team = setup.players[1].team;
    }
    let mut s = blank_game(&setup, Map::new(36, 24, Terrain::Grassland));
    let a = vec![
        add_city(&mut s, A, Hex::from_offset(4, 4), 6),
        add_city(&mut s, A, Hex::from_offset(4, 10), 4),
    ];
    let b = [(14, 4), (14, 9), (14, 14), (20, 4)]
        .map(|(q, r)| add_city(&mut s, B, Hex::from_offset(q, r), 6))
        .to_vec();
    add_city(&mut s, C, Hex::from_offset(30, 18), 4);
    for p in &mut s.players {
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
    }
    war(&mut s, A, B);
    World { s, a, b }
}

fn world() -> World {
    world_with([Faction::Switzerland, Faction::Germany, Faction::Athens])
}

fn add_city(s: &mut GameState, owner: PlayerId, at: Hex, pop: i32) -> CityId {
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
            t.owner = Some(owner);
            t.city = Some(id);
        }
    }
    id
}

fn war(s: &mut GameState, a: PlayerId, b: PlayerId) {
    let teams = pair(s.team_of(a), s.team_of(b));
    let turn = s.turn;
    let d = s.diplomacy.as_mut().unwrap();
    d.relations
        .iter_mut()
        .find(|r| (r.a, r.b) == teams)
        .unwrap()
        .state = RelationState::War;
    if d.limited.tolls.iter().all(|t| (t.a, t.b) != teams) {
        d.limited.tolls.push(WarToll {
            a: teams.0,
            b: teams.1,
            since: turn,
            units_lost: [0; 2],
            cities_destroyed: [0; 2],
        });
        d.limited.tolls.sort_by_key(|t| (t.a, t.b));
    }
}

fn toll(s: &mut GameState, a: PlayerId, b: PlayerId) -> &mut WarToll {
    let teams = pair(s.team_of(a), s.team_of(b));
    let d = s.diplomacy.as_mut().unwrap();
    d.limited
        .tolls
        .iter_mut()
        .find(|t| (t.a, t.b) == teams)
        .unwrap()
}

/// `by`'s army takes `city` and leaves a garrison.
fn take(s: &mut GameState, city: CityId, by: PlayerId) {
    battle::capture_city(s, city, by, &mut Vec::new());
    let at = s.cities[&city].pos;
    if s.units_at(at).next().is_none() {
        spawn_unit(s, by, UnitKind::Spearman, at);
    }
}

/// `team`'s remembered conquest points before their weight.
fn usual(s: &GameState, team: TeamId) -> i32 {
    let all = s.diplomacy.iter().flat_map(|d| &d.limited.conquests);
    all.filter(|c| c.team == team)
        .map(|c| c.cities + c.payments)
        .sum()
}

fn turn(s: &GameState, orders: &[(PlayerId, Order)]) -> (GameState, Vec<Event>) {
    let mut by: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
    for (p, o) in orders {
        by.entry(*p).or_default().push(o.clone());
    }
    for (p, list) in &by {
        assert!(
            validate_orders(s, *p, list).is_empty(),
            "{p:?} {list:?}: {:?}",
            validate_orders(s, *p, list)
        );
    }
    resolve_turn(s, &by)
}

/// `from` offers the settlement, and `to` signs it the turn after.
fn settle(
    s: &GameState,
    from: PlayerId,
    to: PlayerId,
    cities: &[CityId],
) -> (GameState, Vec<Event>) {
    let (s, _) = turn(
        s,
        &[(
            from,
            Order::ProposeSettlement {
                to: s.team_of(to),
                cities: cities.to_vec(),
                impose: false,
                concession: None,
            },
        )],
    );
    turn(&s, &[(to, answer(&s, true))])
}

fn answer(s: &GameState, accept: bool) -> Order {
    let p = s.diplomacy.as_ref().unwrap().proposals.first().unwrap();
    Order::RespondToProposal {
        proposal: p.id,
        accept,
        explanation: None,
    }
}

fn at_war(s: &GameState, a: PlayerId, b: PlayerId) -> bool {
    s.diplomacy
        .as_ref()
        .unwrap()
        .at_war(s.team_of(a), s.team_of(b))
}

fn refused(s: &GameState, p: PlayerId, o: Order) -> String {
    validate_orders(s, p, &[o])[0].message.clone()
}

#[test]
fn an_occupied_city_pays_and_scores_nothing_and_stays_theirs() {
    let mut w = world();
    let (capital, town) = (w.b[0], w.b[1]);
    let vp = crate::scoring::team_vp(&w.s, w.s.team_of(A));
    take(&mut w.s, capital, A);
    take(&mut w.s, town, A);
    let c = &w.s.cities[&town];
    assert_eq!((c.owner, c.occupied_from), (A, Some(B)));
    assert_eq!(c.population, 3, "the first capture halves it");
    assert_eq!(economy::city_yields(&w.s, c).total.gold, 0);
    assert_eq!(economy::city_yields(&w.s, c).total.production, 0);
    assert_eq!(crate::scoring::team_vp(&w.s, w.s.team_of(A)), vp);
    assert!(crate::scoring::capital_stands(&w.s, B));
    let (after, _) = turn(&w.s, &[]);
    assert_eq!(
        after.cities[&town].population, 3,
        "it neither grows nor starves"
    );
    let row = |p| {
        player_view(&after, p)
            .cities
            .iter()
            .find(|c| c.id == town)
            .unwrap()
            .occupied_from
    };
    assert_eq!((row(A), row(B)), (Some(B), Some(B)));
}

#[test]
fn a_third_army_occupies_and_a_friend_gives_back() {
    let mut w = world();
    let town = w.b[1];
    war(&mut w.s, C, B);
    war(&mut w.s, C, A);
    take(&mut w.s, town, A);
    w.s.units.clear();
    take(&mut w.s, town, C);
    let c = &w.s.cities[&town];
    assert_eq!((c.owner, c.occupied_from, c.population), (C, Some(B), 3));
    // A's unit would be locked against B, whose city it is, not C.
    let lock = crate::rules::occupation::entering_lock(&w.s, A, c);
    assert_eq!(lock, Some(B));
    w.s.units.clear();
    take(&mut w.s, town, B);
    let c = &w.s.cities[&town];
    assert_eq!((c.owner, c.occupied_from, c.population), (B, None, 3));
}

#[test]
fn a_third_army_at_peace_with_the_owner_sends_the_city_home() {
    let mut w = world();
    let town = w.b[1];
    war(&mut w.s, C, A);
    take(&mut w.s, town, A);
    w.s.units.clear();
    take(&mut w.s, town, C);
    let (s, events) = turn(&w.s, &[]);
    assert_eq!(
        (s.cities[&town].owner, s.cities[&town].occupied_from),
        (B, None)
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::WarSettled { returned, .. } if returned.len() == 1))
    );
}

#[test]
fn a_liberated_capital_is_the_capital_again() {
    let mut w = world();
    let capital = w.b[0];
    take(&mut w.s, capital, A);
    assert!(!w.s.cities[&capital].is_capital);
    // The empire may have moved its capital: then it keeps the new one.
    let moved = w.s.cities.values().any(|c| c.owner == B && c.is_capital);
    let (s, _) = settle(&w.s, A, B, &[]);
    assert_eq!(s.cities[&capital].owner, B);
    assert_eq!(s.cities[&capital].is_capital, !moved);
    assert_eq!(
        s.cities
            .values()
            .filter(|c| c.owner == B && c.is_capital)
            .count(),
        1
    );
}

#[test]
fn a_settlement_keeps_the_named_cities_and_returns_the_rest() {
    let mut w = world();
    let (keep, back, mine) = (w.b[1], w.b[2], w.a[1]);
    take(&mut w.s, keep, A);
    take(&mut w.s, back, A);
    take(&mut w.s, mine, B);
    let (s, events) = settle(&w.s, A, B, &[keep]);
    assert!(!at_war(&s, A, B));
    let owner = |c: CityId| (s.cities[&c].owner, s.cities[&c].occupied_from);
    assert_eq!(owner(keep), (A, None));
    assert_eq!(owner(back), (B, None));
    assert_eq!(owner(mine), (A, None));
    assert_eq!(usual(&s, s.team_of(A)), 400);
    assert_eq!(usual(&s, s.team_of(B)), 0);
    let settled = events.iter().find_map(|e| match e {
        Event::WarSettled {
            ceded, returned, ..
        } => Some((ceded.len(), returned.len())),
        _ => None,
    });
    assert_eq!(settled, Some((1, 2)));
    assert!(s.diplomacy.as_ref().unwrap().limited.tolls.is_empty());
    // Once its resistance is over, the annexed city works like any other.
    let (mut now, _) = turn(&s, &[]);
    now.cities.get_mut(&keep).unwrap().resistance = 0;
    now.units.clear();
    assert!(economy::city_yields(&now, &now.cities[&keep]).total.food > 0);
}

/// Treaties settle before the last turn is scored: the capital kept that turn wins the game.
#[test]
fn a_city_kept_on_the_last_turn_decides_the_winner() {
    use crate::data::DEFAULT_TURN_LIMIT;
    for (limit, last) in [(Some(20), 20), (None, DEFAULT_TURN_LIMIT)] {
        let mut w = world();
        w.s.setup.turn_limit = limit;
        w.s.turn = last - 1;
        toll(&mut w.s, A, B).since = last - 1;
        let capital = w.b[0];
        w.s.cities.get_mut(&capital).unwrap().original_capital = true;
        take(&mut w.s, capital, A);
        w.s.fought = [w.s.team_of(A), w.s.team_of(B)].into();
        let (s, _) = settle(&w.s, A, B, &[capital]);
        assert!(s.finished, "{limit:?}");
        assert_eq!(s.winner, Some(s.team_of(A)), "{limit:?}");
        // Unsigned, nobody scores the occupied capital and the game is drawn.
        let (s, _) = turn(&w.s, &[]);
        let (s, _) = turn(&s, &[]);
        assert!(s.finished && s.winner.is_none(), "{limit:?}");
    }
}

#[test]
fn a_plain_peace_returns_everything_and_carries_no_gold() {
    let mut w = world();
    let town = w.b[1];
    take(&mut w.s, town, A);
    let peace = |gold| Order::ProposeTreaty {
        to: TeamId(1),
        kind: TreatyKind::Peace,
        gold,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    w.s.player_mut(A).gold = 500;
    refused(&w.s, A, peace(50));
    let (s, _) = turn(&w.s, &[(A, peace(0))]);
    let at = s.cities[&town].pos;
    let guard = s.units_at(at).next().unwrap().id;
    let (s, _) = turn(&s, &[(B, answer(&s, true))]);
    assert_eq!(s.units[&guard].pos, at);
    assert!(s.units[&guard].needs_orders);
    let (walked, _) = turn(&s, &[]);
    assert!(
        (1..=s.unit_moves_of(&s.units[&guard])).contains(&at.distance(walked.units[&guard].pos))
    );
    assert_eq!(
        (s.cities[&town].owner, s.cities[&town].occupied_from),
        (B, None)
    );
}

#[test]
fn a_city_no_army_holds_may_be_demanded_and_counts_double() {
    let mut w = world();
    let (held, asked) = (w.b[1], w.b[2]);
    take(&mut w.s, held, A);
    let (s, _) = settle(&w.s, A, B, &[held, asked]);
    assert_eq!((s.cities[&held].owner, s.cities[&asked].owner), (A, A));
    assert_eq!(usual(&s, s.team_of(A)), 1200);
    assert_eq!(limited_wars::conquest_target(&s), Some(s.team_of(A)));
    assert_eq!(crate::diplomacy::pact::pact_target(&s), Some(s.team_of(A)));
}

#[test]
fn an_offer_cannot_name_a_free_capital_an_unknown_city_or_the_proposers_own() {
    let mut w = world();
    let to_b = w.s.team_of(B);
    let offer = |cities: Vec<CityId>| Order::ProposeSettlement {
        to: to_b,
        cities,
        impose: false,
        concession: None,
    };
    assert!(refused(&w.s, A, offer(vec![w.b[0]])).contains("capital"));
    refused(&w.s, A, offer(vec![w.a[1]]));
    refused(&w.s, A, offer(vec![w.b[1], w.b[1]]));
    let missing = refused(&w.s, A, offer(vec![CityId(9999)]));
    let hidden = w.b[1];
    let i = w.s.map.index(w.s.cities[&hidden].pos).unwrap();
    w.s.player_mut(A).explored = crate::bitset::BitSet::new(36 * 24);
    w.s.player_mut(A).tile_memory[i] = None;
    assert_eq!(refused(&w.s, A, offer(vec![hidden])), missing);
}

#[test]
fn an_offer_lapses_without_a_cooldown_when_the_front_moves() {
    let mut w = world();
    let (held, next) = (w.b[1], w.b[2]);
    take(&mut w.s, held, A);
    let order = Order::ProposeSettlement {
        to: w.s.team_of(B),
        cities: vec![held],
        impose: false,
        concession: None,
    };
    let (mut s, _) = turn(&w.s, &[(A, order.clone())]);
    let yes = answer(&s, true);
    take(&mut s, next, A);
    let (s, _) = resolve_turn(&s, &BTreeMap::from([(B, vec![yes])]));
    assert!(at_war(&s, A, B));
    assert_eq!(s.cities[&held].occupied_from, Some(B));
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    turn(&s, &[(A, order)]);
}

#[test]
fn celts_demand_nothing_and_mongols_pull_the_walls_down() {
    let w = world_with([Faction::Celts, Faction::Germany, Faction::Athens]);
    let why = refused(
        &w.s,
        A,
        Order::ProposeSettlement {
            to: w.s.team_of(B),
            cities: vec![w.b[1]],
            impose: false,
            concession: None,
        },
    );
    assert!(why.contains("sack"), "{why}");
    let mut w = world_with([Faction::Mongols, Faction::Germany, Faction::Athens]);
    let asked = w.b[1];
    let c = w.s.cities.get_mut(&asked).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    let (s, _) = settle(&w.s, A, B, &[asked]);
    assert_eq!(s.cities[&asked].owner, A);
    assert!(!s.cities[&asked].buildings.contains(&BuildingKind::Walls));
}

#[test]
fn weariness_adds_turns_units_and_cities_and_cuts_gold() {
    let mut w = world();
    let team = |p: PlayerId| w.s.team_of(p);
    let (ta, tb) = (team(A), team(B));
    w.s.turn = 11;
    toll(&mut w.s, A, B).since = 1;
    toll(&mut w.s, A, B).units_lost = [1, 3];
    take(&mut w.s, w.b[1], A);
    let b = limited_wars::weariness(&w.s, tb, ta).unwrap();
    assert_eq!((b.turns, b.units, b.cities, b.total), (30, 12, 15, 57));
    let a = limited_wars::weariness(&w.s, ta, tb).unwrap();
    assert_eq!((a.turns, a.units, a.cities, a.total), (30, 4, 0, 34));
    assert_eq!(
        limited_wars::cut_at_weariness(100, limited_wars::highest_weariness(&w.s, B)),
        28
    );
    assert_eq!(
        limited_wars::cut_at_weariness(100, limited_wars::highest_weariness(&w.s, C)),
        0,
        "a bystander pays nothing"
    );
    for c in [w.b[0], w.b[2], w.b[3]] {
        take(&mut w.s, c, A);
    }
    let b = limited_wars::weariness(&w.s, tb, ta).unwrap();
    assert_eq!((b.cities, b.total), (60, 102));
}

#[test]
fn units_lost_in_battle_tire_only_their_own_side() {
    let mut w = world();
    let at = Hex::from_offset(9, 9);
    let strong = spawn_unit(&mut w.s, A, UnitKind::Tank, at);
    let near = at.neighbors()[0];
    spawn_unit(&mut w.s, B, UnitKind::Spearman, near);
    let (s, _) = turn(
        &w.s,
        &[(
            A,
            Order::MoveUnit {
                unit: strong,
                to: near,
            },
        )],
    );
    let t = &s.diplomacy.as_ref().unwrap().limited.tolls[0];
    assert_eq!(t.units_lost, [0, 1]);
}

/// A save from when weariness set a last turn still loads, and its War has none.
#[test]
fn an_old_save_with_a_countdown_loads_and_the_war_goes_on() {
    let mut w = world();
    toll(&mut w.s, A, B).units_lost = [30, 30];
    let mut json = serde_json::to_value(&w.s).unwrap();
    json["diplomacy"]["limited"]["tolls"][0]["countdown"] =
        serde_json::json!({ "ends_turn": w.s.turn + 1, "tired": 1, "cities": [] });
    let mut s: GameState = serde_json::from_value(json).unwrap();
    for _ in 0..4 {
        s = turn(&s, &[]).0;
        assert!(at_war(&s, A, B), "turn {}", s.turn);
    }
}

/// However long and costly, a War ends only by a signature, imposed terms or a side's fall (#4606).
#[test]
fn a_war_nobody_settles_goes_on_and_its_cities_stay_occupied() {
    for overrun in [false, true] {
        let mut w = world();
        let lost = if overrun { &w.b[..] } else { &w.b[1..2] };
        for c in lost {
            take(&mut w.s, *c, A);
        }
        toll(&mut w.s, A, B).units_lost = [9, 9];
        let mut s = w.s.clone();
        for _ in 0..70 {
            let (next, events) = turn(&s, &[]);
            assert!(at_war(&next, A, B), "turn {}", next.turn);
            assert!(
                !events.iter().any(|e| matches!(
                    e,
                    Event::PeaceEstablished { .. } | Event::WarSettled { .. }
                ))
            );
            s = next;
        }
        for c in lost {
            let c = &s.cities[c];
            assert_eq!((c.owner, c.occupied_from), (A, Some(B)));
        }
        let (a, b) = (s.team_of(A), s.team_of(B));
        assert_eq!(limited_wars::weariness(&s, b, a).unwrap().total, 150);
        assert_eq!(
            limited_wars::cut_at_weariness(100, limited_wars::highest_weariness(&s, B)),
            75,
            "it stops there"
        );
    }
}

/// Each side is told, once a step and by itself, what the War has come to cost it.
#[test]
fn a_side_is_warned_as_its_weariness_passes_each_step() {
    let mut w = world();
    toll(&mut w.s, A, B).units_lost = [0, 5];
    let (a, b) = (w.s.team_of(A), w.s.team_of(B));
    let mut s = w.s.clone();
    let mut told = Vec::new();
    for _ in 0..60 {
        let (next, events) = turn(&s, &[]);
        for p in [A, B, C] {
            let seen = crate::event_visibility::visible_events(
                &events,
                &player_view(&s, p),
                &player_view(&next, p),
            );
            for e in seen {
                if let crate::event_visibility::VisibleEvent::Complete(Event::WarWearied {
                    team,
                    enemy,
                    total,
                }) = e
                {
                    assert_eq!(
                        limited_wars::weariness(&next, team, enemy).unwrap().total,
                        total
                    );
                    told.push((p, team, enemy, total));
                }
            }
        }
        s = next;
    }
    let steps = |p, team, enemy| -> Vec<i32> {
        let ours = told.iter().filter(|t| (t.0, t.1, t.2) == (p, team, enemy));
        ours.map(|t| t.3).collect()
    };
    assert_eq!(steps(A, a, b), [51, 102, 150]);
    assert_eq!(steps(B, b, a), [50, 101, 150]);
    assert_eq!(told.len(), 6, "nobody hears of another side's: {told:?}");
}

/// The Inca use no Gold: their army eats more instead.
#[test]
fn weariness_raises_what_an_inca_army_eats() {
    let mut w = world_with([Faction::Rome, Faction::Inca, Faction::Athens]);
    for x in 9..14 {
        spawn_unit(&mut w.s, B, UnitKind::Spearman, Hex::from_offset(x, 9));
    }
    let rested = economy::inca_army_food_upkeep_total(&w.s, B);
    assert!(rested > 0);
    toll(&mut w.s, A, B).units_lost = [0, 25];
    assert_eq!(limited_wars::highest_weariness(&w.s, B), 100);
    assert_eq!(
        economy::inca_army_food_upkeep_total(&w.s, B),
        rested + rested / 2
    );
    let paid: i32 = (w.b.iter())
        .map(|c| economy::inca_city_food_upkeep(&w.s, *c))
        .sum();
    assert_eq!(paid, rested + rested / 2);
    // The breakdown says how much of it is weariness.
    let line = |name: &str| -> i32 {
        let all =
            w.b.iter()
                .map(|c| economy::city_yields(&w.s, &w.s.cities[c]));
        all.flat_map(|y| y.sources)
            .filter(|l| l.label.starts_with(name))
            .map(|l| l.yields.food)
            .sum()
    };
    assert_eq!(line("Mit'a army upkeep"), -rested);
    assert_eq!(line("War weariness"), -(rested / 2));
}

#[test]
fn an_empire_with_every_city_occupied_lives_until_it_signs_them_away() {
    let mut w = world();
    let all = w.b.clone();
    for c in &all {
        take(&mut w.s, *c, A);
    }
    let foreign = w.a[1];
    let (s, _) = turn(&w.s, &[]);
    assert!(s.player(B).alive);
    let (s, _) = settle(&w.s, A, B, &all[1..]);
    assert!(s.player(B).alive);
    assert_eq!(s.cities[&all[0]].owner, B);
    // Signing every city away ends the empire, and what its own army held goes home first.
    take(&mut w.s, foreign, B);
    let mut ended = w.s.clone();
    for c in &all {
        ended.cities.get_mut(c).unwrap().occupied_from = None;
    }
    crate::rules::units::check_elimination(&mut ended, &mut Vec::new());
    assert!(!ended.player(B).alive);
    assert_eq!(
        (
            ended.cities[&foreign].owner,
            ended.cities[&foreign].occupied_from
        ),
        (A, None)
    );
}

#[test]
fn conquest_is_forgotten_and_ties_go_to_the_lower_team() {
    let mut w = world();
    let (ta, tb) = (w.s.team_of(A), w.s.team_of(B));
    w.s.turn = 30;
    for (team, turn) in [(tb, 30), (ta, 11)] {
        w.s.diplomacy
            .as_mut()
            .unwrap()
            .limited
            .conquests
            .push(Conquest::plain(team, turn, 1200));
    }
    assert_eq!(limited_wars::conquest_target(&w.s), Some(ta.min(tb)));
    w.s.turn = 31;
    assert_eq!(limited_wars::conquest_points(&w.s, ta), 0);
    assert_eq!(limited_wars::conquest_target(&w.s), Some(tb));
}

#[test]
fn the_same_city_is_not_given_away_twice() {
    let mut w = world();
    let town = w.b[1];
    war(&mut w.s, C, B);
    let ask = |p: PlayerId| {
        (
            p,
            Order::ProposeSettlement {
                to: TeamId(1),
                cities: vec![town],
                impose: false,
                concession: None,
            },
        )
    };
    assert_eq!(w.s.team_of(B), TeamId(1));
    let (s, _) = turn(&w.s, &[ask(A), ask(C)]);
    let yes: Vec<(PlayerId, Order)> = s
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .map(|p| {
            (
                B,
                Order::RespondToProposal {
                    proposal: p.id,
                    accept: true,
                    explanation: None,
                },
            )
        })
        .collect();
    assert_eq!(yes.len(), 2);
    let (s, events) = turn(&s, &yes);
    let ceded: usize = events
        .iter()
        .filter_map(|e| match e {
            Event::WarSettled { ceded, .. } => Some(ceded.len()),
            _ => None,
        })
        .sum();
    assert_eq!(ceded, 1);
    assert_ne!(at_war(&s, A, B), at_war(&s, C, B), "only one War ends");
}

#[test]
fn the_view_prices_each_city_and_names_who_could_join() {
    let mut w = world();
    let town = w.b[1];
    take(&mut w.s, town, A);
    let v = player_view(&w.s, A);
    let l = v.diplomacy.limited.as_ref().unwrap();
    let front = &l.wars[0];
    let row = |id: CityId| front.cities.iter().find(|c| c.city == id).map(|c| c.points);
    assert_eq!(row(town), Some(400));
    assert_eq!(row(w.b[2]), Some(800));
    assert_eq!(row(w.b[0]), None, "a free capital can't be demanded");
    assert!(!front.joiners.contains(&v.team));
    assert!(
        player_view(&w.s, C)
            .diplomacy
            .limited
            .as_ref()
            .unwrap()
            .wars
            .is_empty()
    );
}

#[test]
fn the_war_record_survives_a_save() {
    let mut w = world();
    take(&mut w.s, w.b[1], A);
    let (ta, tb) = (w.s.team_of(A), w.s.team_of(B));
    toll(&mut w.s, A, B).units_lost = [2, 3];
    let held: &Claim = &limited_wars::occupations(&w.s, ta, tb)[0];
    assert_eq!((held.legal, held.holder), (B, A));
    let back: GameState = serde_json::from_str(&serde_json::to_string(&w.s).unwrap()).unwrap();
    assert_eq!(back.diplomacy, w.s.diplomacy);
}

#[test]
fn an_occupied_city_view_offers_nothing_to_build() {
    let mut w = world();
    let techs = crate::types::TechId::ALL;
    w.s.player_mut(A).techs.extend(techs.iter().copied());
    take(&mut w.s, w.b[1], A);
    let v = player_view(&w.s, A);
    let c = v.cities.iter().find(|c| c.id == w.b[1]).unwrap();
    assert!(c.detail.as_ref().unwrap().options.is_empty());
}

/// A has just annexed enough to unite its neighbours; C stands close with an army.
fn conqueror() -> World {
    let mut w = world();
    add_city(&mut w.s, C, Hex::from_offset(8, 14), 4);
    let team = w.s.team_of(A);
    let turn = w.s.turn;
    w.s.diplomacy
        .as_mut()
        .unwrap()
        .limited
        .conquests
        .push(Conquest::plain(team, turn, 1200));
    w
}

#[test]
fn a_pact_against_a_conqueror_stands_until_it_launches() {
    let w = conqueror();
    let (ta, tb, tc) = (w.s.team_of(A), w.s.team_of(B), w.s.team_of(C));
    let pledge = |join| Order::Coalition { against: ta, join };
    let (s, events) = turn(&w.s, &[(C, pledge(true))]);
    let pact = |s: &GameState| s.diplomacy.as_ref().unwrap().pact.clone();
    assert!(
        pact(&s).is_some_and(|p| p.members.contains_key(&tc)),
        "{events:?}"
    );
    let (mut s, _) = turn(&s, &[(B, pledge(true))]);
    let p = pact(&s).expect("still standing");
    assert!(p.members.contains_key(&tb) && p.members.contains_key(&tc));
    for x in 0..6 {
        spawn_unit(&mut s, C, UnitKind::Tank, Hex::from_offset(24 + x, 20));
    }
    let (s, _) = turn(&s, &[]);
    assert!(pact(&s).unwrap().launched.is_some());
    assert!(at_war(&s, A, C));
}

#[test]
fn a_neighbour_has_met_the_conqueror_and_is_near() {
    let mut w = conqueror();
    let (ta, tc) = (w.s.team_of(A), w.s.team_of(C));
    let near = |s: &GameState| {
        player_view(s, C)
            .diplomacy
            .pact
            .clone()
            .is_some_and(|p| p.target == ta && p.neighbour)
    };
    // No city of theirs need have been seen: the pact itself is open to it.
    let tiles = w.s.map.tiles.len();
    w.s.player_mut(C).explored = crate::bitset::BitSet::new(tiles);
    w.s.player_mut(C).tile_memory.clear();
    assert!(near(&w.s));
    let joiners = |s: &GameState| {
        let l = player_view(s, A).diplomacy.limited.clone().unwrap();
        l.wars[0].joiners.clone()
    };
    assert!(joiners(&w.s).contains(&tc));
    let d = w.s.diplomacy.as_mut().unwrap();
    d.contacts = Some([pair(ta, w.s.players[1].team)].into());
    assert!(!near(&w.s));
}

#[test]
fn a_fallen_enemy_stops_the_weariness() {
    let mut w = world();
    war(&mut w.s, B, C);
    w.s.turn = 20;
    for (a, b) in [(A, B), (B, C)] {
        toll(&mut w.s, a, b).since = 1;
    }
    for c in w.b.clone() {
        take(&mut w.s, c, A);
    }
    assert!(limited_wars::highest_weariness(&w.s, C) > 0);
    let (s, _) = settle(&w.s, A, B, &w.b);
    assert!(!s.player(B).alive);
    assert_eq!(limited_wars::highest_weariness(&s, C), 0);
    assert!(s.diplomacy.as_ref().unwrap().limited.tolls.is_empty());
}

#[test]
fn a_war_counts_the_losses_of_the_turn_it_is_declared() {
    let mut w = world();
    let (ta, tc) = (w.s.team_of(A), w.s.team_of(C));
    let at = Hex::from_offset(9, 9);
    let near = at.neighbors()[0];
    let tank = spawn_unit(&mut w.s, A, UnitKind::Tank, at);
    spawn_unit(&mut w.s, C, UnitKind::Spearman, near);
    let (s, _) = turn(
        &w.s,
        &[
            (
                A,
                Order::DeclareWar {
                    against: tc,
                    breach: false,
                },
            ),
            (
                A,
                Order::MoveUnit {
                    unit: tank,
                    to: near,
                },
            ),
        ],
    );
    let d = s.diplomacy.as_ref().unwrap();
    let t = d
        .limited
        .tolls
        .iter()
        .find(|t| (t.a, t.b) == pair(ta, tc))
        .unwrap();
    assert_eq!(t.units_lost, [0, 1]);
}

#[test]
fn a_named_settlement_lapses_when_the_city_is_freed_the_same_turn() {
    let mut w = world();
    let town = w.b[1];
    take(&mut w.s, town, A);
    w.s.units.clear();
    w.s.cities.get_mut(&town).unwrap().hp = 0;
    let pos = w.s.cities[&town].pos;
    let freer = spawn_unit(&mut w.s, B, UnitKind::Spearman, pos.neighbors()[0]);
    let to = w.s.team_of(B);
    let (s, events) = turn(
        &w.s,
        &[
            (
                A,
                Order::ProposeSettlement {
                    to,
                    cities: vec![town],
                    impose: false,
                    concession: None,
                },
            ),
            (
                B,
                Order::MoveUnit {
                    unit: freer,
                    to: pos,
                },
            ),
        ],
    );
    assert_eq!(
        (s.cities[&town].owner, s.cities[&town].occupied_from),
        (B, None)
    );
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert!(events.iter().any(|e| matches!(e,
        Event::OrderFailed { reason, .. } if reason == limited_wars::WAR_MOVED_ON)));
}

#[test]
fn an_occupied_city_joins_no_province_until_it_is_yours() {
    let mut w = world();
    crate::provinces::reconcile(&mut w.s, &mut Vec::new());
    let town = w.b[1];
    take(&mut w.s, town, A);
    let (s, _) = turn(&w.s, &[]);
    let own = &s.player(A).provinces;
    assert!(!own.hand_run.contains(&town) && own.of(town).is_none());
    // Its rightful owner keeps the place for it.
    assert!(s.player(B).provinces.hand_run.contains(&town));
    // A Peace that keeps it gives its place to its new owner.
    let (s, _) = settle(&w.s, A, B, &[town]);
    assert_eq!(s.cities[&town].occupied_from, None);
    let own = &s.player(A).provinces;
    assert!(own.hand_run.contains(&town) || own.of(town).is_some());
    assert!(!s.player(B).provinces.hand_run.contains(&town));
}

#[test]
fn a_city_changing_hands_again_in_one_war_is_halved_once() {
    let mut w = world();
    let town = w.b[1];
    for by in [A, B, A] {
        w.s.units.clear();
        take(&mut w.s, town, by);
        assert_eq!(w.s.cities[&town].population, 3);
    }
    let (s, _) = settle(&w.s, A, B, &[]);
    assert!(s.diplomacy.as_ref().unwrap().limited.stormed.is_empty());
}

fn proposes(s: &GameState, to: PlayerId, cities: &[CityId]) -> Order {
    Order::ProposeSettlement {
        to: s.team_of(to),
        cities: cities.to_vec(),
        impose: false,
        concession: None,
    }
}

fn plain_peace(s: &GameState, to: PlayerId) -> Order {
    Order::ProposeTreaty {
        to: s.team_of(to),
        kind: TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    }
}

#[test]
fn a_plain_peace_does_not_give_away_the_turns_own_capture() {
    let mut w = world();
    let town = w.b[1];
    w.s.cities.get_mut(&town).unwrap().hp = 0;
    let to = w.s.cities[&town].pos;
    let unit = spawn_unit(&mut w.s, A, UnitKind::Spearman, to.neighbors()[0]);
    let peace = plain_peace(&w.s, B);
    let (s, events) = turn(&w.s, &[(A, peace), (A, Order::MoveUnit { unit, to })]);
    assert_eq!(s.cities[&town].occupied_from, Some(B));
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert!(events.iter().any(|e| matches!(e,
        Event::OrderFailed { reason, .. } if reason == limited_wars::WAR_MOVED_ON)));
}

#[test]
fn refusing_an_offer_the_map_overtook_starts_no_cooldown() {
    let mut w = world();
    let town = w.b[1];
    take(&mut w.s, town, A);
    let (mut s, _) = turn(&w.s, &[(A, proposes(&w.s, B, &[town]))]);
    s.units.clear();
    s.cities.get_mut(&town).unwrap().hp = 0;
    let to = s.cities[&town].pos;
    let unit = spawn_unit(&mut s, B, UnitKind::Spearman, to.neighbors()[0]);
    let no = answer(&s, false);
    let (s, events) = turn(&s, &[(B, no), (B, Order::MoveUnit { unit, to })]);
    assert_eq!(s.cities[&town].occupied_from, None);
    let d = s.diplomacy.as_ref().unwrap();
    assert!(d.proposals.is_empty() && d.peace_cooldowns.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalInvalidated { .. }))
    );
}

#[test]
fn a_ceded_citys_aircraft_never_move_to_an_occupied_one() {
    let mut w = world();
    let (ceded, held) = (w.b[1], w.a[1]);
    // B's only other bases are a city it occupies, the nearest, and its capital.
    w.s.cities.get_mut(&held).unwrap().pos = Hex::from_offset(13, 8);
    take(&mut w.s, held, B);
    let id = w.s.alloc_unit_id();
    w.s.aircraft.push(crate::state::Aircraft {
        id,
        kind: UnitKind::Fighter,
        city: ceded,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    crate::buy_city::transfer_city(&mut w.s, ceded, C, &mut Vec::new());
    let base = w.s.aircraft[0].city;
    assert_ne!(base, held);
    assert_eq!(w.s.cities[&base].owner, B);
}

#[test]
fn the_view_counts_the_conquests_still_remembered_when_a_peace_takes_effect() {
    let mut w = world();
    let team = w.s.team_of(A);
    w.s.turn = 40;
    let turn = 42 - limited_wars::CONQUEST_TURNS;
    let d = w.s.diplomacy.as_mut().unwrap();
    d.limited.conquests.push(Conquest::plain(team, turn, 400));
    let l = player_view(&w.s, A).diplomacy.limited.clone().unwrap();
    let c = &l.conquests[0];
    assert_eq!((c.points, c.at_signing, c.at_answer), (400, 400, 0));
    assert_eq!((c.remembered(41), c.remembered(42)), (400, 0));
    // When a rival's are forgotten is not told.
    let l = player_view(&w.s, B).diplomacy.limited.clone().unwrap();
    assert!(l.conquests[0].earned.is_empty());
}

#[test]
fn an_occupied_colony_is_a_colony_again_once_it_is_kept() {
    let mut w = world();
    w.s.setup.rule_experiments.colonies = true;
    let colony = w.b[3];
    assert!(w.s.overseas(w.s.cities[&colony].pos));
    take(&mut w.s, colony, A);
    let colonies = |s: &GameState| {
        let v = player_view(s, A);
        let c = v.cities.iter().find(|c| c.id == colony).unwrap();
        c.detail.as_ref().unwrap().colony
    };
    assert!(!colonies(&w.s));
    let (s, _) = settle(&w.s, A, B, &[colony]);
    assert!(colonies(&s));
}

fn losses(s: &GameState) -> [u32; 2] {
    s.diplomacy.as_ref().unwrap().limited.tolls[0].units_lost
}

/// Three of A's Spearmen storm B's second city, which has `hp` and one weak Spearman.
fn storm(hp: i32, supporters: usize) -> GameState {
    let mut w = world();
    let city = w.b[1];
    let at = w.s.cities[&city].pos;
    w.s.turn = 27;
    toll(&mut w.s, A, B).since = 1;
    w.s.cities.get_mut(&city).unwrap().hp = hp;
    let around = at.neighbors();
    let weak = |s: &mut GameState, at: Hex| {
        let id = spawn_unit(s, B, UnitKind::Spearman, at);
        s.units.get_mut(&id).unwrap().hp = 4;
        id
    };
    weak(&mut w.s, at);
    let mut orders = Vec::new();
    for near in &around[..supporters] {
        let unit = weak(&mut w.s, *near);
        orders.push((B, Order::MoveUnit { unit, to: at }));
    }
    for near in &around[3..6] {
        let unit = spawn_unit(&mut w.s, A, UnitKind::Spearman, *near);
        orders.push((A, Order::MoveUnit { unit, to: at }));
    }
    let (s, _) = turn(&w.s, &orders);
    assert_eq!(s.cities[&city].owner, A, "hp {hp}: it falls");
    s
}

#[test]
fn every_unit_a_storm_kills_counts_once() {
    for hp in [0, 1] {
        let s = storm(hp, 0);
        assert_eq!(losses(&s), [0, 1], "hp {hp}");
        let (a, b) = (s.team_of(A), s.team_of(B));
        assert_eq!(limited_wars::weariness(&s, b, a).unwrap().units, 4);
    }
    // The supporters who moved in to help have no battle report of their own.
    assert_eq!(losses(&storm(0, 2)), [0, 3]);
    assert!(storm(1, 0).diplomacy.unwrap().limited.fallen.is_empty());
}

#[test]
fn aircraft_lost_with_their_city_count() {
    let mut w = world();
    let city = w.b[1];
    for _ in 0..2 {
        crate::rules::air::base_new(&mut w.s, city, UnitKind::Bomber);
    }
    w.s.cities.get_mut(&city).unwrap().hp = 0;
    let at = w.s.cities[&city].pos;
    let unit = spawn_unit(&mut w.s, A, UnitKind::Spearman, at.neighbors()[0]);
    let (s, _) = turn(&w.s, &[(A, Order::MoveUnit { unit, to: at })]);
    assert_eq!(s.cities[&city].owner, A);
    assert_eq!(losses(&s), [0, 2]);
}

/// India's network, the price of a Settler and of an Alliance, and the Diwan count the
/// cities an empire owns: an occupied one joins them with the Peace that keeps it.
#[test]
fn an_occupied_city_changes_no_price_and_links_no_network() {
    let mut w = world_with([Faction::India, Faction::Germany, Faction::Athens]);
    let near = add_city(&mut w.s, B, Hex::from_offset(8, 4), 6);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let read = |s: &GameState| {
        let capital = &s.cities[&w.a[0]];
        let action = player_view(s, A)
            .diplomacy
            .actions
            .iter()
            .map(|a| a.upkeep)
            .max();
        (
            economy::production_cost(s, A, settler),
            economy::city_totals(s, capital).food,
            action,
        )
    };
    let before = read(&w.s);
    take(&mut w.s, near, A);
    assert_eq!(read(&w.s), before, "occupied");
    let mut cache = crate::yields_cache::ViewCache::default();
    let capital = |s: &GameState, cache: &mut crate::yields_cache::ViewCache| {
        cache.begin(s);
        let c = &s.cities[&w.a[0]];
        let mut entry = cache.take(s, c);
        let food = entry
            .totals(s, c, c.population, c.resistance, c.producing)
            .food;
        cache.put(c.id, entry);
        food
    };
    assert_eq!(capital(&w.s, &mut cache), before.1);
    let mut kept = w.s.clone();
    kept.cities.get_mut(&near).unwrap().occupied_from = None;
    let after = read(&kept);
    assert!(after.0 > before.0 && after.1 > before.1);
    assert!(after.2 > before.2, "{after:?}");
    assert_eq!(
        capital(&kept, &mut cache),
        after.1,
        "a kept city is new to the cache"
    );
}

#[test]
fn a_city_the_swiss_only_occupy_advertises_no_bounty() {
    let mut w = world_with([Faction::Germany, Faction::Athens, Faction::Switzerland]);
    w.s.players[2].gold = 500;
    let bounty = |s: &GameState, id: CityId| {
        let v = player_view(s, A);
        v.cities.iter().find(|c| c.id == id).unwrap().capture_bounty
    };
    war(&mut w.s, B, C);
    take(&mut w.s, w.b[1], C);
    spawn_unit(&mut w.s, A, UnitKind::Scout, Hex::from_offset(13, 9));
    assert!(w.s.cities[&w.b[1]].occupied_from.is_some());
    assert_eq!(bounty(&w.s, w.b[1]), None);
    w.s.cities.get_mut(&w.b[1]).unwrap().occupied_from = None;
    assert!(bounty(&w.s, w.b[1]).is_some_and(|g| g > 0));
}

fn destroyed(s: &GameState, victim: PlayerId, by: PlayerId) -> u32 {
    let (v, b) = (s.team_of(victim), s.team_of(by));
    limited_wars::weariness(s, v, b).unwrap().cities as u32 / 15
}

#[test]
fn an_occupied_city_destroyed_is_its_legal_owners_loss() {
    let mut w = world_with([Faction::Rome, Faction::Germany, Faction::Celts]);
    war(&mut w.s, A, C);
    war(&mut w.s, B, C);
    let city = w.b[1];
    take(&mut w.s, city, A);
    w.s.cities.get_mut(&city).unwrap().population = 1;
    w.s.cities.get_mut(&city).unwrap().hp = 0;
    let at = w.s.cities[&city].pos;
    let garrison: Vec<UnitId> = w.s.units_at(at).map(|u| u.id).collect();
    // The Celts sack it: their point, B's loss, and only a dead unit for A.
    let mut sacked = w.s.clone();
    for id in &garrison {
        sacked.units.get_mut(id).unwrap().hp = 4;
    }
    let unit = spawn_unit(&mut sacked, C, UnitKind::Tank, at.neighbors()[0]);
    let (sacked, _) = turn(&sacked, &[(C, Order::MoveUnit { unit, to: at })]);
    // Anyone may shell it once it stands empty, B included, but nobody destroys it that way.
    let shelled = |by: PlayerId| {
        let mut s = w.s.clone();
        for id in &garrison {
            s.units.remove(id);
        }
        let unit = spawn_unit(&mut s, by, UnitKind::Archer, at.neighbors()[0]);
        turn(&s, &[(by, Order::RangedAttack { unit, target: at })]).0
    };
    for by in [B, C] {
        let s = shelled(by);
        assert_eq!(s.cities[&city].population, 1, "{by:?}");
        assert_eq!(usual(&s, s.team_of(by)), 0);
        assert_eq!((destroyed(&s, A, by), destroyed(&s, B, C)), (0, 0));
    }
    assert!(!sacked.cities.contains_key(&city));
    assert_eq!((destroyed(&sacked, A, C), destroyed(&sacked, B, C)), (0, 1));
    assert_eq!(usual(&sacked, sacked.team_of(C)), 400);
    assert!(sacked.diplomacy.unwrap().limited.destroyed.is_empty());
}

#[test]
fn a_celtic_ally_gives_a_city_back_instead_of_sacking_it() {
    let mut w = world_with([Faction::Rome, Faction::Germany, Faction::Celts]);
    let team = w.s.players[1].team;
    w.s.players[2].team = team;
    let city = w.b[1];
    take(&mut w.s, city, A);
    battle::capture_city(&mut w.s, city, C, &mut Vec::new());
    assert_eq!(
        (w.s.cities[&city].owner, w.s.cities[&city].occupied_from),
        (B, None)
    );
}

#[test]
fn a_plane_shot_down_before_its_base_falls_counts_for_the_fighter_only() {
    let mut w = world();
    war(&mut w.s, B, C);
    let home = w.b[1];
    w.s.cities.get_mut(&home).unwrap().hp = 0;
    let near = add_city(&mut w.s, A, Hex::from_offset(10, 9), 4);
    let base = |s: &mut GameState, city: CityId, kind: UnitKind| {
        crate::rules::air::base_new(s, city, kind);
        s.aircraft.last().unwrap().id
    };
    base(&mut w.s, near, UnitKind::Fighter);
    let ours = base(&mut w.s, home, UnitKind::Bomber);
    let (from, to) = (w.s.cities[&near].pos, w.s.cities[&home].pos);
    spawn_unit(&mut w.s, B, UnitKind::Scout, from.neighbors()[0]);
    let taker = spawn_unit(&mut w.s, C, UnitKind::Spearman, to.neighbors()[0]);
    let lost = |hp: i32| {
        let mut s = w.s.clone();
        s.aircraft.iter_mut().find(|a| a.id == ours).unwrap().hp = hp;
        let strike = Order::AirStrike {
            plane: ours,
            target: from,
        };
        let walk = Order::MoveUnit { unit: taker, to };
        let (s, _) = turn(&s, &[(B, strike), (C, walk)]);
        assert!(s.cities[&home].owner == C && s.aircraft.iter().all(|a| a.id != ours));
        let units = |by: PlayerId| {
            let (b, by) = (s.team_of(B), s.team_of(by));
            limited_wars::weariness(&s, b, by).unwrap().units / 4
        };
        (units(A), units(C))
    };
    assert_eq!(lost(1), (1, 0), "shot down over A");
    assert_eq!(lost(100), (0, 1), "home again, then lost with its base");
}

#[test]
fn occupied_people_break_no_tie() {
    let mut w = world();
    w.s.cities.get_mut(&w.a[1]).unwrap().population = 6;
    for id in [w.b[2], w.b[3]] {
        take(&mut w.s, id, A);
    }
    w.s.turn = 50;
    toll(&mut w.s, A, B).since = 49;
    // Both complete a hold this turn, level on VP: population decides, and it is level too.
    w.s.setup.rule_experiments.vp_target = Some(1);
    w.s.fought = w.s.teams().into_iter().collect();
    for p in [A, B] {
        crate::missions::fixture::score(&mut w.s, p, 1);
        let team = w.s.team_of(p);
        w.s.vp_holds.insert(team, crate::data::VP_HOLD_TURNS - 1);
    }
    let (s, _) = turn(&w.s, &[]);
    assert!(s.finished);
    assert_eq!(s.winner, None);
}

#[test]
fn a_settlement_that_changes_the_conqueror_dissolves_the_pact() {
    let mut w = conqueror();
    let (ta, tb, tc) = (w.s.team_of(A), w.s.team_of(B), w.s.team_of(C));
    // The conqueror is C; A is about to draw level with it, and ties go to the lowest id.
    w.s.diplomacy.as_mut().unwrap().limited.conquests[0].team = tc;
    for x in 0..6 {
        spawn_unit(&mut w.s, B, UnitKind::Tank, Hex::from_offset(12 + x, 20));
    }
    for c in &w.b[1..] {
        take(&mut w.s, *c, A);
    }
    let offer = Order::ProposeSettlement {
        to: tb,
        cities: w.b[1..].to_vec(),
        impose: false,
        concession: None,
    };
    let (s, _) = turn(&w.s, &[(A, offer)]);
    let pledge = Order::Coalition {
        against: tc,
        join: true,
    };
    let (s, events) = turn(
        &s,
        &[(B, answer(&s, true)), (B, pledge.clone()), (A, pledge)],
    );
    assert_eq!(pact::pact_target(&s), Some(ta));
    assert!(s.diplomacy.as_ref().unwrap().pact.is_none(), "{events:?}");
    let (s, _) = turn(&s, &[]);
    assert!(!at_war(&s, A, C) && !at_war(&s, B, C));
}

#[test]
fn a_pact_ends_as_the_conquest_is_forgotten() {
    let mut w = conqueror();
    let ta = w.s.team_of(A);
    let d = w.s.diplomacy.as_mut().unwrap();
    d.limited.conquests[0].turn = 1;
    w.s.turn = limited_wars::CONQUEST_TURNS;
    for x in 0..6 {
        spawn_unit(&mut w.s, C, UnitKind::Tank, Hex::from_offset(24 + x, 20));
    }
    assert_eq!(pact::pact_target(&w.s), Some(ta));
    let pledge = Order::Coalition {
        against: ta,
        join: true,
    };
    let (s, events) = turn(&w.s, &[(B, pledge.clone()), (C, pledge)]);
    assert!(s.diplomacy.as_ref().unwrap().pact.is_none(), "{events:?}");
    let (s, _) = turn(&s, &[]);
    assert!(!at_war(&s, A, C));
}

#[test]
fn the_celts_free_a_city_unless_at_war_with_its_owner() {
    // Whose city it is: a teammate's, an empire's at Peace, an enemy's.
    for (friend, enemy) in [(true, false), (false, false), (false, true)] {
        let factions = [Faction::Celts, Faction::Germany, Faction::Athens];
        let mut w = world_with(factions);
        if friend {
            let team = w.s.players[0].team;
            w.s.player_mut(C).team = team;
        }
        if enemy {
            war(&mut w.s, A, C);
        }
        war(&mut w.s, B, C);
        let town = add_city(&mut w.s, C, Hex::from_offset(8, 14), 4);
        take(&mut w.s, town, B);
        w.s.cities.get_mut(&town).unwrap().hp = 0;
        let at = w.s.cities[&town].pos;
        for u in w.s.units.values_mut() {
            u.hp = 4;
        }
        let near: Vec<Hex> = at.neighbors().into_iter().take(2).collect();
        let one = spawn_unit(&mut w.s, A, UnitKind::Tank, near[0]);
        let two = spawn_unit(&mut w.s, A, UnitKind::Tank, near[1]);
        let v = player_view(&w.s, A);
        let mode = crate::AttackMode::Melee;
        let hits = [crate::forecast::AlongsideAttack { unit: two, mode }];
        let single = crate::forecast_attack(&v, one, at).unwrap().sack_gold;
        let pooled = crate::forecast::forecast_city_assault(&v, one, at, mode, &hits);
        let pooled = pooled.unwrap().sack_gold;
        assert_eq!((single.is_some(), pooled.is_some()), (enemy, enemy));
        let (s, events) = turn(&w.s, &[(A, Order::MoveUnit { unit: one, to: at })]);
        let owner = s.cities.get(&town).map(|c| (c.owner, c.occupied_from));
        assert_eq!(owner, (!enemy).then_some((C, None)), "{events:?}");
        let points = usual(&s, s.team_of(A));
        assert_eq!(points, 400 * i32::from(enemy));
    }
}

#[test]
fn a_dead_empires_alliance_ends_with_it() {
    for signed in [true, false] {
        let World { mut s, b, .. } = world();
        for city in &b {
            take(&mut s, *city, A);
        }
        let teams = pair(s.team_of(B), s.team_of(C));
        let turn_now = s.turn;
        let d = s.diplomacy.as_mut().unwrap();
        let mut relations = d.relations.iter_mut();
        let r = relations.find(|r| (r.a, r.b) == teams).unwrap();
        r.state = RelationState::Alliance;
        r.security = Some(crate::diplomacy::SecurityTreaty {
            id: 1,
            started_turn: turn_now,
            protected_until: turn_now + 10,
            coalition_target: None,
        });
        let s = if signed {
            settle(&s, A, B, &b).0
        } else {
            let impose = Order::ProposeSettlement {
                to: teams.0,
                cities: b.clone(),
                impose: true,
                concession: None,
            };
            turn(&s, &[(A, impose)]).0
        };
        assert!(!s.player(B).alive, "signed {signed}");
        let d = s.diplomacy.as_ref().unwrap();
        let r = d.relations.iter().find(|r| (r.a, r.b) == teams).unwrap();
        assert_ne!(r.state, RelationState::Alliance, "signed {signed}");
        assert_eq!(r.security, None, "signed {signed}");
        assert_eq!(economy::treaty_upkeep(&s, C).total, 0, "signed {signed}");
    }
}

#[test]
fn a_fallen_empires_offer_frees_its_teams_slot_at_once() {
    let mut w = world_with([
        Faction::Switzerland,
        Faction::Germany,
        Faction::Athens,
        Faction::Sparta,
    ]);
    let d = PlayerId(3);
    add_city(&mut w.s, d, Hex::from_offset(24, 18), 4);
    for city in &w.b {
        take(&mut w.s, *city, A);
    }
    war(&mut w.s, B, C);
    let town = add_city(&mut w.s, C, Hex::from_offset(30, 6), 4);
    take(&mut w.s, town, B);
    let offer = |s: &GameState, to, cities: &[CityId]| Order::ProposeSettlement {
        to: s.team_of(to),
        cities: cities.to_vec(),
        impose: false,
        concession: None,
    };
    let (s, _) = turn(
        &w.s,
        &[(A, offer(&w.s, B, &w.b)), (B, offer(&w.s, C, &[town]))],
    );
    let open = &s.diplomacy.as_ref().unwrap().proposals;
    let to_b = open.iter().find(|p| p.proposer == A).unwrap().id;
    let sign = Order::RespondToProposal {
        proposal: to_b,
        accept: true,
        explanation: None,
    };
    let (s, events) = turn(&s, &[(B, sign)]);
    assert!(!s.player(B).alive && s.player(d).alive);
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert!(events.iter().any(
        |e| matches!(e, Event::ProposalInvalidated { proposal, .. } if proposal.proposer == B)
    ));
    assert!(validate_orders(&s, d, &[offer(&s, C, &[])]).is_empty());
}

fn raze(city: CityId, razing: bool) -> Order {
    Order::Raze { city, razing }
}

/// A holds B's second city with a garrison and may raze it from this turn on.
fn occupier() -> (World, CityId) {
    let mut w = world();
    let town = w.b[1];
    take(&mut w.s, town, A);
    (w.s, _) = turn(&w.s, &[]);
    (w, town)
}

fn garrison(s: &GameState, city: CityId) -> &crate::state::Unit {
    s.units_at(s.cities[&city].pos).next().unwrap()
}

#[test]
fn the_inca_gain_food_while_razing_an_occupied_city() {
    let mut w = world_with([Faction::Inca, Faction::Germany, Faction::Athens]);
    let town = w.b[1];
    take(&mut w.s, town, A);
    let (s, _) = turn(&w.s, &[]);
    let (next, events) = turn(&s, &[(A, raze(town, true))]);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityRazeTick {
            owner: A,
            gold: 0,
            food: Some(10),
            ..
        }
    )));
    assert_eq!(next.cities[&town].occupied_from, Some(B));
}

#[test]
fn an_occupied_city_burns_one_population_a_turn_until_it_is_gone() {
    let mut w = world();
    let town = w.b[1];
    take(&mut w.s, town, A);
    assert!(refused(&w.s, A, raze(town, true)).contains("from the turn after its capture"));
    let (mut s, _) = turn(&w.s, &[]);
    let (unit, gold_before) = (garrison(&s, town).id, s.player(A).gold);
    let unburned = turn(&s, &[]).0.player(A).gold - gold_before;
    let mut order = vec![(A, raze(town, true))];
    for left in [2, 1] {
        let (next, events) = turn(&s, &order);
        order.clear();
        assert_eq!(next.cities[&town].population, left);
        assert_eq!(next.cities[&town].occupied_from, Some(B));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::CityRazeTick { from: B, owner: A, population_left, gold: 10, .. }
                if *population_left == left
        )));
        assert_eq!(usual(&next, next.team_of(A)), 0);
        // Its legal owner hears of it with nobody near.
        let seen = |p| {
            let (before, after) = (player_view(&s, p), player_view(&next, p));
            crate::event_visibility::visible_events(&events, &before, &after)
                .iter()
                .any(|e| serde_json::to_string(e).unwrap().contains("CityRazeTick"))
        };
        assert_eq!((seen(A), seen(B), seen(C)), (true, true, false));
        if left == 2 {
            assert_eq!(next.player(A).gold - s.player(A).gold, unburned + 10);
        }
        s = next;
    }
    assert!(crate::rules::occupation::lock(&s, &s.units[&unit]).is_some());
    let (s, events) = turn(&s, &[]);
    assert!(!s.cities.contains_key(&town));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityRazed {
            from: B,
            by: A,
            ordered: true,
            occupied: true,
            ..
        }
    )));
    // One conquest, one lost city for its owner, no land for anyone.
    assert_eq!(usual(&s, s.team_of(A)), 400);
    assert_eq!((destroyed(&s, B, A), destroyed(&s, A, B)), (1, 0));
    assert!(s.map.tiles.iter().all(|t| t.city != Some(town)));
    // The army is free, and asks for orders.
    let u = &s.units[&unit];
    assert!(crate::rules::occupation::lock(&s, u).is_none());
    assert_eq!((u.standing_order, u.needs_orders), (None, true));
    // Peace doesn't count it a second time.
    let (s, _) = settle(&s, A, B, &[]);
    assert!(!at_war(&s, A, B));
    assert_eq!(usual(&s, s.team_of(A)), 400);
}

#[test]
fn a_raze_stops_when_ordered_and_keeps_the_people_left() {
    let (w, town) = occupier();
    let (s, _) = turn(&w.s, &[(A, raze(town, true))]);
    assert!(s.cities[&town].razing);
    let (s, _) = turn(&s, &[(A, raze(town, false))]);
    let (s, _) = turn(&s, &[]);
    let c = &s.cities[&town];
    assert_eq!(
        (c.population, c.razing, c.occupied_from),
        (2, false, Some(B))
    );
    assert_eq!(usual(&s, s.team_of(A)), 0);
}

#[test]
fn a_city_freed_while_it_burns_keeps_the_people_left() {
    let (w, town) = occupier();
    let (mut s, _) = turn(&w.s, &[(A, raze(town, true))]);
    let at = s.cities[&town].pos;
    let unit = garrison(&s, town).id;
    s.units.remove(&unit);
    battle::capture_city(&mut s, town, B, &mut Vec::new());
    spawn_unit(&mut s, B, UnitKind::Spearman, at);
    let (s, _) = turn(&s, &[]);
    let c = &s.cities[&town];
    assert_eq!((c.owner, c.occupied_from), (B, None));
    assert_eq!((c.population, c.razing), (2, false));
}

#[test]
fn peace_stops_a_raze_whoever_gets_the_city() {
    for kept in [false, true] {
        let mut w = world();
        let town = w.b[1];
        w.s.cities.get_mut(&town).unwrap().population = 10;
        take(&mut w.s, town, A);
        let (s, _) = turn(&w.s, &[]);
        let (s, _) = turn(&s, &[(A, raze(town, true))]);
        let named: &[CityId] = if kept { &[town] } else { &[] };
        let (s, _) = settle(&s, A, B, named);
        let c = &s.cities[&town];
        assert_eq!(c.owner, if kept { A } else { B });
        assert_eq!((c.occupied_from, c.razing, c.population), (None, false, 2));
        assert_eq!(usual(&s, s.team_of(A)), 400 * i32::from(kept));
    }
}

#[test]
fn no_garrison_no_raze() {
    let (w, town) = occupier();
    let (mut s, _) = turn(&w.s, &[(A, raze(town, true))]);
    let unit = garrison(&s, town).id;
    s.units.remove(&unit);
    assert!(refused(&s, A, raze(town, true)).contains("needs your military unit"));
    let (s, _) = turn(&s, &[]);
    let c = &s.cities[&town];
    assert_eq!((c.population, c.razing), (2, false));
}

#[test]
fn razing_an_empires_last_city_ends_it_and_the_war() {
    let (w, town) = occupier();
    let mut s = w.s;
    for id in w.b.iter().filter(|id| **id != town) {
        s.cities.remove(id);
        for t in s.map.tiles.iter_mut().filter(|t| t.city == Some(*id)) {
            (t.city, t.owner) = (None, None);
        }
    }
    s.cities.get_mut(&town).unwrap().population = 1;
    let (before, a) = (player_view(&s, A), s.team_of(A));
    let (s, events) = turn(&s, &[(A, raze(town, true))]);
    assert!(!s.player(B).alive);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::PlayerEliminated { player: B, .. }))
    );
    assert_eq!(usual(&s, a), 400);
    assert!(s.diplomacy.as_ref().unwrap().limited.tolls.is_empty());
    let told = crate::event_visibility::visible_events(&events, &before, &player_view(&s, A));
    assert!(
        serde_json::to_string(&told).unwrap().contains("decisive"),
        "the raze is the blow that ended it"
    );
}

/// Only a battle counts as fighting a rival (#4191): not a raze, tick by tick or to the ground.
#[test]
fn razing_a_city_is_no_fight() {
    let (w, town) = occupier();
    let mut s = w.s;
    s.cities.get_mut(&town).unwrap().population = 2;
    for _ in 0..2 {
        (s, _) = turn(&s, &[(A, raze(town, true))]);
    }
    assert!(!s.cities.contains_key(&town));
    assert!(s.fought.is_empty());
}

/// Nor is freeing a city whose garrison has gone.
#[test]
fn walking_in_to_free_a_teammates_city_is_no_fight() {
    let mut w = world_with([
        Faction::Switzerland,
        Faction::Germany,
        Faction::Athens,
        Faction::Sparta,
    ]);
    add_city(&mut w.s, D, Hex::from_offset(26, 6), 4);
    let town = w.b[1];
    take(&mut w.s, town, A);
    let (guard, to) = (garrison(&w.s, town).id, w.s.cities[&town].pos);
    w.s.units.remove(&guard);
    w.s.cities.get_mut(&town).unwrap().hp = 0;
    let unit = spawn_unit(&mut w.s, D, UnitKind::Spearman, to.neighbor(1));
    let (s, events) = turn(&w.s, &[(D, Order::MoveUnit { unit, to })]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CityLiberated { by: Some(D), .. })),
        "{events:?}"
    );
    assert!(s.fought.is_empty());
}

#[test]
fn capitals_and_cities_of_your_own_side_are_never_razed() {
    let mut w = world();
    let capital = w.b[0];
    take(&mut w.s, capital, A);
    let (mut s, _) = turn(&w.s, &[]);
    assert!(refused(&s, A, raze(capital, true)).contains("original capital"));
    // Held from an empire it is not at War with, a teammate's included.
    let (mine, theirs) = (w.a[1], w.b[1]);
    take(&mut s, theirs, A);
    s.cities.get_mut(&theirs).unwrap().resistance = 0;
    s.cities.get_mut(&theirs).unwrap().occupied_from = Some(C);
    assert!(refused(&s, A, raze(theirs, true)).contains("not at War"));
    // One it founded, too.
    s.cities.get_mut(&mine).unwrap().occupied_from = Some(B);
    let at = s.cities[&mine].pos;
    spawn_unit(&mut s, A, UnitKind::Spearman, at);
    assert!(refused(&s, A, raze(mine, true)).contains("founded by you"));
}

/// Stockpiles (#4200) and occupation: a deposit pays whoever owns its city by law and holds it,
/// from the turn that becomes true, and no stock changes hands with a city.
#[test]
fn an_occupied_citys_deposit_pays_nobody_until_the_city_is_settled() {
    use crate::industry::SupplyKind::Iron;
    use crate::rules::test_support::stock;
    let iron = |s: &GameState| [A, B, C].map(|p| crate::stockpile::held(s.player(p), Iron));
    // Under the city itself, then on a tile beside it.
    for beside in [false, true] {
        let mut w = world();
        let town = w.b[1];
        let centre = w.s.cities[&town].pos;
        let at = if beside { centre.neighbor(0) } else { centre };
        for p in [A, B, C] {
            w.s.player_mut(p).techs.insert(TechId::IronWorking);
            stock(&mut w.s, p, &[(Iron, 7)]);
        }
        let tile = w.s.map.get_mut(at).unwrap();
        (tile.resource, tile.improved) = (Some(crate::resources::Resource::Iron), true);
        let (free, _) = turn(&w.s, &[]);
        // Germany's deposits pay double.
        let pays = iron(&free)[1] - 7;
        assert!(pays > 0 && iron(&free) == [7, 7 + pays, 7]);
        let (to_a, to_b) = ([7 + pays / 2, 7, 7], [7, 7 + pays, 7]);

        take(&mut w.s, town, A);
        w.s.cities.get_mut(&town).unwrap().resistance = 0;
        assert_eq!(iron(&w.s), [7, 7, 7], "a captor takes no stock");
        let mut guarded = w.s.clone();
        if beside {
            spawn_unit(&mut guarded, A, UnitKind::Spearman, at);
        }
        let (held, _) = turn(&guarded, &[]);
        assert!(limited_wars::is_occupied(&held, &held.cities[&town]));
        assert_eq!(iron(&held), [7, 7, 7], "a garrison on the deposit too");

        // Kept at Peace, it pays A from the turn it is signed; sent home, it pays B.
        let (kept, _) = settle(&w.s, A, B, &[town]);
        assert_eq!((owner_of(&kept, town), iron(&kept)), (A, to_a));
        let (home, _) = settle(&w.s, A, B, &[]);
        assert_eq!((owner_of(&home, town), iron(&home)), (B, to_b));

        // Freed in battle, it pays its owner that turn.
        let mut freed = w.s.clone();
        let guard = freed.units_at(centre).next().unwrap().id;
        freed.units.get_mut(&guard).unwrap().hp = 1;
        freed.cities.get_mut(&town).unwrap().hp = 0;
        let unit = spawn_unit(&mut freed, B, UnitKind::Tank, centre.neighbor(3));
        let (freed, _) = turn(&freed, &[(B, Order::MoveUnit { unit, to: centre })]);
        assert_eq!((owner_of(&freed, town), iron(&freed)), (B, to_b));

        // Razed, its deposit is nobody's.
        let mut razed = w.s.clone();
        let c = razed.cities.get_mut(&town).unwrap();
        (c.population, c.razing) = (1, true);
        let (razed, _) = turn(&razed, &[]);
        assert!(!razed.cities.contains_key(&town));
        assert_eq!(iron(&razed), [7, 7, 7]);
    }
}

fn owner_of(s: &GameState, city: CityId) -> PlayerId {
    s.cities[&city].owner
}

/// An occupied city's works stand idle, however strong the garrison and long after resistance ends:
/// they make nothing.
#[test]
fn an_occupied_citys_works_make_nothing() {
    use crate::industry::SupplyKind::{Coal, Iron, Niter, Steel};
    use crate::rules::test_support::stock;
    let mut w = world();
    w.s.setup.rule_experiments.industry = true;
    let (forge, plant) = (w.b[1], w.b[2]);
    for (city, buildings) in [
        (forge, vec![BuildingKind::Forge]),
        (
            plant,
            vec![BuildingKind::Factory, BuildingKind::HaberBoschPlant],
        ),
    ] {
        w.s.cities
            .get_mut(&city)
            .unwrap()
            .buildings
            .extend(buildings);
    }
    for p in [A, B] {
        w.s.player_mut(p).techs.extend(TechId::ALL);
        stock(
            &mut w.s,
            p,
            &[(Iron, 50), (Coal, 50), (Steel, 20), (Niter, 20)],
        );
    }
    let goods = |s: &GameState| {
        [A, B].map(|p| [Iron, Coal, Steel, Niter].map(|k| crate::stockpile::held(s.player(p), k)))
    };
    let start = goods(&w.s);
    let (free, _) = turn(&w.s, &[]);
    let [idle, [iron, coal, steel, niter]] = goods(&free);
    assert_eq!(idle, start[0]);
    assert!(iron < 50 && coal < 50, "{iron} {coal}");
    assert!(steel > 20 && niter > 20, "{steel} {niter}");
    for city in [forge, plant] {
        take(&mut w.s, city, A);
        w.s.cities.get_mut(&city).unwrap().resistance = 0;
        let centre = w.s.cities[&city].pos;
        for n in 0..6 {
            spawn_unit(&mut w.s, A, UnitKind::Tank, centre.neighbor(n));
        }
    }
    let mut s = w.s.clone();
    for _ in 0..3 {
        s = turn(&s, &[]).0;
        for city in [forge, plant] {
            assert!(limited_wars::is_occupied(&s, &s.cities[&city]));
        }
        assert_eq!(goods(&s), start);
    }
}

/// A captured city's build ends, so what it set aside is its owner's to spend again.
#[test]
fn capturing_a_city_gives_its_builds_materials_back_to_its_owner() {
    use crate::industry::SMALL_COST as COST;
    use crate::industry::SupplyKind::Iron;
    use crate::rules::test_support::stock;
    use crate::stockpile::free;
    let mut w = world();
    let town = w.b[1];
    for p in [A, B] {
        w.s.player_mut(p).techs.insert(TechId::IronWorking);
    }
    stock(&mut w.s, B, &[(Iron, COST)]);
    let unit = UnitKind::Pikeman;
    w.s.cities.get_mut(&town).unwrap().producing = Some(ProductionItem::Unit { unit });
    assert_eq!(free(&w.s, B, Iron, None), 0);
    take(&mut w.s, town, A);
    assert_eq!(free(&w.s, B, Iron, None), COST);
    assert_eq!(free(&w.s, A, Iron, None), 0);
}

/// A city given up at Peace with a build under way: the new owner pays for it from its own stock or
/// it stops, and the old owner's materials are free again. Nothing moves between the two stocks.
#[test]
fn a_ceded_citys_build_is_paid_by_its_new_owner_or_stops() {
    use crate::industry::SMALL_COST as COST;
    use crate::industry::SupplyKind::Iron;
    use crate::rules::test_support::stock;
    use crate::stockpile::{free, held};
    let mut w = world();
    for p in [A, B] {
        w.s.player_mut(p).techs.extend(TechId::ALL);
    }
    w.s.setup.rule_experiments.industry = false;
    stock(&mut w.s, A, &[(Iron, COST)]);
    stock(&mut w.s, B, &[(Iron, 2 * COST)]);
    let item = ProductionItem::Unit {
        unit: UnitKind::Pikeman,
    };
    let two = [w.b[1], w.b[2]];
    for c in two {
        w.s.cities.get_mut(&c).unwrap().producing = Some(item);
    }
    assert_eq!(free(&w.s, B, Iron, None), 0);
    for c in two {
        crate::buy_city::transfer_city(&mut w.s, c, A, &mut Vec::new());
    }
    // A can pay for one of the two.
    let builds = two.map(|c| w.s.cities[&c].producing);
    assert_eq!(builds, [Some(item), None]);
    assert_eq!([A, B].map(|p| held(w.s.player(p), Iron)), [COST, 2 * COST]);
    assert_eq!([A, B].map(|p| free(&w.s, p, Iron, None)), [0, 2 * COST]);
}

/// While a city is occupied a Peace settles cities only: it carries no material, as it carries no Gold.
#[test]
fn a_peace_carries_materials_only_while_no_city_is_occupied() {
    use crate::industry::SupplyKind::Iron;
    use crate::rules::test_support::stock;
    let mut w = world();
    w.s.setup.deals = true;
    for p in [A, B] {
        w.s.player_mut(p).techs.insert(TechId::IronWorking);
    }
    stock(&mut w.s, A, &[(Iron, 25)]);
    // A trade needs a road between the two capitals.
    for i in 0..w.s.map.tiles.len() {
        w.s.map.tiles[i].road = 1;
    }
    w.s.map.roaded = true;
    let peace = Order::ProposeTreaty {
        to: TeamId(1),
        kind: TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![crate::diplomacy::ResourceTerm {
            resource: crate::SupplyKind::Iron,
            amount: 10,
        }],
    };
    let iron = |s: &GameState| [A, B].map(|p| crate::stockpile::held(s.player(p), Iron));
    let (offered, _) = turn(&w.s, &[(A, peace.clone())]);
    assert_eq!(iron(&offered), [25, 0]);
    let accept = answer(&offered, true);
    // Signed, the lump moves once.
    let (mut s, _) = turn(&offered, &[(B, accept.clone())]);
    assert!(!at_war(&s, A, B));
    for _ in 0..3 {
        assert_eq!(iron(&s), [15, 10]);
        s = turn(&s, &[]).0;
    }

    // A city that falls the turn it is signed ends the offer: no material moves, the War goes on.
    let mut late = offered.clone();
    let town = w.b[1];
    let centre = late.cities[&town].pos;
    late.cities.get_mut(&town).unwrap().hp = 0;
    let unit = spawn_unit(&mut late, A, UnitKind::Tank, centre.neighbor(3));
    let (late, events) = turn(
        &late,
        &[
            (A, Order::MoveUnit { unit, to: centre }),
            (B, accept.clone()),
        ],
    );
    assert!(limited_wars::is_occupied(&late, &late.cities[&town]));
    assert!(at_war(&late, A, B));
    assert_eq!(iron(&late), [25, 0]);
    assert!(events.iter().any(|e| matches!(e,
        Event::ProposalInvalidated { reason, .. } if reason == limited_wars::WAR_MOVED_ON)));

    // Nor can one be offered, or an older one signed, once a city is occupied.
    let mut taken = offered.clone();
    take(&mut taken, town, A);
    assert_eq!(refused(&taken, B, accept), limited_wars::WAR_MOVED_ON);
    take(&mut w.s, town, A);
    assert!(refused(&w.s, A, peace).contains("decides only who owns them"));
}

/// An imposed Peace moves cities, never materials.
#[test]
fn an_imposed_peace_moves_no_materials() {
    use crate::industry::SupplyKind::{Iron, Steel};
    use crate::rules::test_support::stock;
    let mut w = world();
    for c in w.b.clone() {
        take(&mut w.s, c, A);
    }
    stock(&mut w.s, A, &[(Iron, 3)]);
    stock(&mut w.s, B, &[(Iron, 40), (Steel, 12)]);
    let order = Order::ProposeSettlement {
        to: w.s.team_of(B),
        cities: vec![w.b[1]],
        impose: true,
        concession: None,
    };
    let (s, _) = turn(&w.s, &[(A, order)]);
    assert!(!at_war(&s, A, B));
    assert_eq!((owner_of(&s, w.b[1]), owner_of(&s, w.b[2])), (A, B));
    for p in [A, B] {
        assert_eq!(s.player(p).stock, w.s.player(p).stock, "{p:?}");
    }
}

/// B is Byzantium at War with A and C, and A takes its capital this turn.
fn falling_byzantium() -> World {
    let mut w = world_with([Faction::Switzerland, Faction::Byzantium, Faction::Athens]);
    w.s.setup.barbarians = true;
    w.s.barbarians = Some(Default::default());
    war(&mut w.s, C, B);
    let at = w.s.cities[&w.b[0]].pos;
    w.s.cities.get_mut(&w.b[0]).unwrap().hp = 0;
    let unit = spawn_unit(&mut w.s, A, UnitKind::Spearman, at.neighbors()[0]);
    w.s.units.get_mut(&unit).unwrap().goto = Some(at);
    w
}

#[test]
fn the_fall_of_constantinople_gives_each_army_the_towns_it_occupies() {
    let mut w = falling_byzantium();
    take(&mut w.s, w.b[1], A);
    take(&mut w.s, w.b[2], C);
    // C was razing its town: the fall stops that, as a Peace does.
    let burning = w.s.cities.get_mut(&w.b[2]).unwrap();
    (burning.population, burning.resistance, burning.razing) = (5, 0, true);
    let field = spawn_unit(&mut w.s, B, UnitKind::Archer, Hex::from_offset(14, 17));
    let (s, events) = turn(&w.s, &[]);
    assert!(!s.player(B).alive);
    for (city, owner) in [(w.b[0], A), (w.b[1], A), (w.b[2], C)] {
        let c = &s.cities[&city];
        assert_eq!((c.owner, c.occupied_from), (owner, None));
    }
    assert!(!s.cities[&w.b[2]].razing);
    assert!(!s.cities.contains_key(&w.b[3]));
    // The capital is 8 points and a town 4, each counted once.
    let points = |p| usual(&s, s.team_of(p));
    assert_eq!((points(A), points(C)), (1200, 400));
    let settled: Vec<usize> = events
        .iter()
        .filter_map(|e| match e {
            Event::WarSettled { ceded, .. } => Some(ceded.len()),
            _ => None,
        })
        .collect();
    assert_eq!(settled, [3]);
    // The rebels still know which cities were taken from them.
    let rebels = &s.barbarians.as_ref().unwrap().uprisings;
    assert_eq!(rebels.get(&field), Some(&w.b[2]));
    let (next, _) = turn(&s, &[]);
    assert_eq!(next.cities[&w.b[2]].owner, C, "it stays put");
}

/// A turn's gains are weighed once, together, by where every change of the turn leaves the team.
#[test]
fn a_fall_is_weighed_with_what_else_the_turn_brought() {
    let mut w = falling_byzantium();
    take(&mut w.s, w.b[1], A);
    // A also burns down the last of a town of C's.
    war(&mut w.s, A, C);
    let burnt = add_city(&mut w.s, C, Hex::from_offset(26, 12), 1);
    take(&mut w.s, burnt, A);
    let c = w.s.cities.get_mut(&burnt).unwrap();
    (c.population, c.resistance, c.razing) = (1, 0, true);
    let team = w.s.team_of(A);
    let shown = player_view(&w.s, A).byzantine_capitals[0].clone();
    assert_eq!(shown.conquests, 1200, "the fall alone");
    let (s, events) = turn(&w.s, &[]);
    assert!(!s.player(B).alive && !s.cities.contains_key(&burnt));
    let d = s.diplomacy.as_ref().unwrap();
    assert!(d.limited.annexed.is_empty() && d.limited.destroyed.is_empty());
    let mut rows = crate::position::known(&w.s, team);
    rows.retain(|r| r.player != B);
    for r in &mut rows {
        r.cities = crate::position::legal_cities(&s, r.player);
    }
    let weight = crate::position::position(&rows, team).weight;
    assert_ne!(weight, 100, "it matters where the fall leaves A");
    let one = Conquest::new(team, s.turn, 1600, 0, weight);
    let of_a = |c: &&Conquest| c.team == team;
    let all: Vec<_> = d.limited.conquests.iter().filter(of_a).collect();
    assert_eq!(all, [&one]);
    let told = |e: &&Event| matches!(e, Event::ConquestsCounted { team: t, .. } if *t == team);
    assert_eq!(events.iter().filter(told).count(), 1);
}

/// The market opens after the fall, so an empire that is out neither trades nor delivers.
#[test]
fn a_fallen_byzantium_sells_nothing_at_the_market_or_by_deal() {
    use crate::diplomacy::{PeaceProposal, ProposalId, RelationState, ResourceTerm, TreatyKind};
    use crate::industry::SupplyKind::{Coal, Iron};
    use crate::rules::test_support::stock;
    let mut w = falling_byzantium();
    w.s.setup.industry = true;
    w.s.setup = crate::industry::apply(&w.s.setup);
    // A deal needs a trade road.
    let ends = [
        w.s.cities[&w.b[3]].pos,
        w.s.cities_of(C).next().unwrap().pos,
    ];
    crate::roads::connect(&mut w.s.map, ends[0], &ends[1..]);
    let (b, c) = (w.s.team_of(B), w.s.team_of(C));
    let d = w.s.diplomacy.as_mut().unwrap();
    let relation = d
        .relations
        .iter_mut()
        .find(|r| (r.a, r.b) == (b.min(c), b.max(c)))
        .unwrap();
    relation.state = RelationState::Peace;
    let relation_version = relation.version;
    d.proposals.push(PeaceProposal {
        id: ProposalId(900),
        kind: TreatyKind::Trade,
        settlement: None,
        explanation: None,
        from: c,
        to: b,
        proposer: C,
        created_turn: w.s.turn,
        respond_by: w.s.turn + 5,
        relation_version,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![ResourceTerm {
            resource: Iron,
            amount: -10,
        }],
        consents: vec![c],
        needs: Vec::new(),
        required_teams: Vec::new(),
    });
    for p in [A, B, C] {
        let player = w.s.player_mut(p);
        player.techs.extend(TechId::ALL);
        player.gold = 5_000;
    }
    stock(&mut w.s, B, &[(Iron, 100)]);
    w.s.player_mut(B).sell_above.insert(Iron, 0);
    let orders = [
        (
            B,
            Order::MarketSell {
                kind: Iron,
                amount: 40,
            },
        ),
        (
            B,
            Order::MarketBuy {
                kind: Coal,
                amount: 10,
            },
        ),
        (
            B,
            Order::RespondToProposal {
                proposal: ProposalId(900),
                accept: true,
                explanation: None,
            },
        ),
    ];
    // While Constantinople stands, all three go through.
    let mut standing = w.s.clone();
    standing.units.retain(|_, u| u.owner != A);
    let trades = |events: &[Event]| {
        events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::MarketBought { player: B, .. } | Event::MarketSold { player: B, .. }
                )
            })
            .count()
    };
    let iron = |s: &GameState, p| crate::stockpile::held(s.player(p), Iron);
    let (s, events) = turn(&standing, &orders);
    assert!(s.player(B).alive);
    assert_eq!((trades(&events), iron(&s, C)), (2, 10));

    let (s, events) = turn(&w.s, &orders);
    assert!(!s.player(B).alive);
    // The Coal was paid for before the city fell, and never arrives. Nothing is sold.
    assert_eq!((trades(&events), iron(&s, A), iron(&s, C)), (1, 0, 0));
    assert_eq!(s.market, [(Coal, 10)].into());
    assert_eq!(crate::stockpile::held(s.player(B), Coal), 0);
    assert!(s.player(B).arriving.is_empty());
    // Its standing sale stays silent, and the position is a valid save, on later turns too.
    let (next, events) = turn(&s, &[]);
    assert_eq!((trades(&events), &next.market), (0, &s.market));
    crate::validation::check_state(&next).unwrap();
}

#[test]
fn an_attacker_that_turns_barbarian_with_the_fall_no_longer_shows_its_tile() {
    let mut w = falling_byzantium();
    let town = w.s.cities[&w.b[3]].pos;
    // One shoots from the field and rises as a rebel, one from the town that becomes a camp.
    let shots = [Hex::from_offset(14, 17), town].map(|at| {
        let unit = spawn_unit(&mut w.s, B, UnitKind::Archer, at);
        let target = at.neighbors()[0].neighbors()[0];
        spawn_unit(&mut w.s, A, UnitKind::Spearman, target);
        (unit, target)
    });
    let orders = shots.map(|(unit, target)| (B, Order::RangedAttack { unit, target }));
    let (s, events) = turn(&w.s, &orders);
    assert!(!s.player(B).alive);
    for (unit, _) in shots {
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::Battle { attacker, attacker_owner: B, .. } if attacker.unit() == Some(unit)
            )),
            "{unit:?} shot"
        );
        let u = &s.units[&unit];
        assert!(u.owner.is_barbarian());
        assert!(u.attack_revealed_to.is_empty());
        assert_eq!((u.attack_revealed_turn, u.attack_revealed_at), (None, None));
    }
}

#[test]
fn a_city_byzantium_only_occupies_goes_home_when_it_falls() {
    let mut w = falling_byzantium();
    take(&mut w.s, w.a[1], B);
    let (s, _) = turn(&w.s, &[]);
    let c = &s.cities[&w.a[1]];
    assert_eq!((c.owner, c.occupied_from), (A, None));
    assert_eq!(usual(&s, s.team_of(A)), 800, "only the capital");
}

#[test]
fn an_offer_naming_a_fallen_byzantiums_cities_lapses() {
    let mut w = world_with([
        Faction::Switzerland,
        Faction::Byzantium,
        Faction::Athens,
        Faction::Germany,
    ]);
    add_city(&mut w.s, PlayerId(3), Hex::from_offset(30, 4), 5);
    take(&mut w.s, w.b[1], A);
    let offer = Order::ProposeSettlement {
        to: w.s.team_of(B),
        cities: vec![w.b[1]],
        impose: false,
        concession: None,
    };
    let (mut s, _) = turn(&w.s, &[(A, offer)]);
    let sign = answer(&s, true);
    let at = s.cities[&w.b[0]].pos;
    s.cities.get_mut(&w.b[0]).unwrap().hp = 0;
    let unit = spawn_unit(&mut s, A, UnitKind::Spearman, at.neighbors()[0]);
    s.units.get_mut(&unit).unwrap().goto = Some(at);
    // The living teammate signs it the turn Byzantium falls.
    let (next, _) = turn(&s, &[(PlayerId(3), sign)]);
    assert!(!next.player(B).alive && next.player(PlayerId(3)).alive);
    assert!(at_war(&next, A, PlayerId(3)), "the War goes on without it");
    assert!(next.diplomacy.as_ref().unwrap().proposals.is_empty());
    assert_eq!(next.cities[&w.b[1]].owner, A);
    assert_eq!(usual(&next, next.team_of(A)), 1200, "each city once");
}

/// Why `me` can't declare War on `enemy` now.
fn war_refused(s: &GameState, me: PlayerId, enemy: PlayerId) -> Option<String> {
    let order = Order::DeclareWar {
        against: s.team_of(enemy),
        breach: false,
    };
    let said = validate_orders(s, me, &[order]);
    said.first().map(|e| e.message.clone())
}

const INSIDE: &str = "You can't declare War while you have units in their territory";

/// Occupied land is the territory of the empire whose army holds it, until a Peace returns it (#4136).
#[test]
fn units_in_occupied_land_hold_up_a_war_on_its_occupier_only() {
    let World { mut s, b, .. } = world();
    let d = s.diplomacy.as_mut().unwrap();
    for r in &mut d.relations {
        r.guarantee_until = 0;
    }
    // Keep passage during negotiations so the test measures the transfer of ownership.
    d.open_borders.insert(pair(TeamId(0), TeamId(2)));
    take(&mut s, b[1], A);
    let at = s.cities[&b[1]].pos.neighbor(0);
    spawn_unit(&mut s, C, UnitKind::Spearman, at);
    assert_eq!(war_refused(&s, C, A).as_deref(), Some(INSIDE));
    assert_eq!(war_refused(&s, C, B), None);
    let (s, _) = settle(&s, A, B, &[]);
    assert_eq!(s.cities[&b[1]].owner, B);
    assert_eq!(war_refused(&s, C, A), None);
    assert_eq!(war_refused(&s, C, B).as_deref(), Some(INSIDE));
}

/// Land that passes to Constantinople's captor is the captor's at once; a lost town's land is nobody's.
#[test]
fn units_by_constantinople_hold_up_a_war_on_its_captor_and_those_by_a_lost_town_do_not() {
    let mut w = falling_byzantium();
    let d = w.s.diplomacy.as_mut().unwrap();
    for r in &mut d.relations {
        r.guarantee_until = 0;
    }
    let beside = |s: &GameState, city: CityId| s.cities[&city].pos.neighbor(3);
    let (by_capital, by_town) = (beside(&w.s, w.b[0]), beside(&w.s, w.b[3]));
    let inside = spawn_unit(&mut w.s, C, UnitKind::Spearman, by_capital);
    let near_camp = spawn_unit(&mut w.s, C, UnitKind::Spearman, by_town);
    // A unit Byzantium's rival grew over turns barbarian with the rest.
    let rebel = spawn_unit(&mut w.s, B, UnitKind::Archer, Hex::from_offset(30, 17));
    let at = w.s.units[&rebel].pos;
    (w.s.diplomacy.as_mut().unwrap().grown_over).insert(rebel, at);
    assert_eq!(war_refused(&w.s, C, A), None);

    let (mut s, _) = turn(&w.s, &[]);
    assert_eq!(s.cities[&w.b[0]].owner, A);
    assert!(s.units[&rebel].owner.is_barbarian());
    assert_eq!(war_refused(&s, C, A).as_deref(), Some(INSIDE));
    s.units.remove(&inside);
    assert!(s.units.contains_key(&near_camp));
    assert_eq!(s.map.get(by_town).unwrap().owner, None);
    assert_eq!(war_refused(&s, C, A), None);
}

#[test]
fn project_gold_forecast_counts_weariness_once_for_the_empire() {
    let mut w = world();
    let s = &mut w.s;
    s.setup.rule_experiments.industry = true;
    s.turn = 50;
    toll(s, A, B).since = 1;
    s.player_mut(B).techs.extend(TechId::ALL);
    let id = w.b[1];
    for cid in &w.b {
        s.cities.get_mut(cid).unwrap().name = "Berlin".into();
    }
    economy::install_building(s.cities.get_mut(&id).unwrap(), BuildingKind::Factory);
    let v = player_view(s, B);
    assert!(crate::view::ai_view(s, B).economy.gold_forecast.is_none());
    let plan = v.economy.gold_forecast.as_ref().unwrap();
    assert_eq!(plan.forecast(&BTreeMap::new()), v.economy.gold_per_turn);
    let item = ProductionItem::Project {
        project: IndustryProject::Gold,
    };
    let detail = v
        .cities
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    let y = detail
        .options
        .iter()
        .find(|o| o.item == item)
        .unwrap()
        .yields
        .total;
    let forecast = plan.forecast(&BTreeMap::from([(id, (y.gold, y.science))]));
    assert!(forecast.total - v.economy.gold_per_turn.total < y.gold - detail.yields.total.gold);
    s.cities.get_mut(&id).unwrap().producing = Some(item);
    assert_eq!(forecast, economy::player_income(s, B).gold);
    let (after, _) = resolve_turn(s, &BTreeMap::new());
    assert_eq!(forecast.total, after.player(B).gold - s.player(B).gold);
}
