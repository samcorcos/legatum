//! Limited wars: what the AI offers, signs and does about a conqueror.
mod common;

use common::{at, brain, found_city_at};
use legatum_ai::{Brain, DealSuggestion};
use legatum_core::diplomacy::{PeaceProposal, RelationState, TreatyKind, pair};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::limited_wars::{self, Conquest, WarToll};
use legatum_core::rules::battle::capture_city;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::*;
use std::collections::BTreeMap;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);
const LEVELS: [AiDifficulty; 3] = [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard];

/// A (strong) is at War with B, whose capital and three cities stand beside it; C is B's other neighbor.
struct World {
    s: GameState,
    b: Vec<CityId>,
}

fn city(s: &mut GameState, owner: PlayerId, x: i32, y: i32) -> CityId {
    let id = found_city_at(s, owner, at(x, y));
    s.cities.get_mut(&id).unwrap().population = 5;
    id
}

fn world() -> World {
    world_with(false)
}

/// `allied`: C is on B's team.
fn world_with(allied: bool) -> World {
    seats(if allied { &[1] } else { &[2] })
}

/// `teams`: the seat whose team C, then D (a city beside C's), plays on.
fn seats(teams: &[usize]) -> World {
    let mut setup = GameSetup::all_ai(11);
    setup.width = 36;
    setup.height = 24;
    setup.barbarians = false;
    setup.rule_experiments.start_met = true;
    setup.players.truncate(2 + teams.len());
    for (p, f) in setup.players.iter_mut().zip([
        Faction::Rome,
        Faction::Germany,
        Faction::Athens,
        Faction::Sparta,
    ]) {
        p.faction = f;
    }
    for (i, seat) in teams.iter().enumerate() {
        setup.players[2 + i].team = setup.players[*seat].team;
    }
    let mut s = blank_game(&setup, Map::new(36, 24, Terrain::Grassland));
    s.turn = 40;
    city(&mut s, A, 6, 6);
    city(&mut s, A, 6, 12);
    let b = [(14, 6), (14, 11), (14, 16), (20, 11)]
        .map(|(x, y)| city(&mut s, B, x, y))
        .to_vec();
    city(&mut s, C, 27, 11);
    if teams.len() > 1 {
        city(&mut s, D, 31, 16);
    }
    for p in &mut s.players {
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
    }
    for x in 7..12 {
        spawn_unit(&mut s, A, UnitKind::Horseman, at(x, 9));
    }
    for y in 9..13 {
        spawn_unit(&mut s, C, UnitKind::Horseman, at(25, y));
    }
    let d = s.diplomacy.as_mut().unwrap();
    let teams = pair(TeamId(0), TeamId(1));
    d.relations
        .iter_mut()
        .find(|r| (r.a, r.b) == teams)
        .unwrap()
        .state = RelationState::War;
    d.limited.tolls.push(WarToll {
        a: teams.0,
        b: teams.1,
        since: 30,
        units_lost: [0, 5],
        cities_destroyed: [0; 2],
        countdown: None,
    });
    World { s, b }
}

fn take(s: &mut GameState, city: CityId, by: PlayerId) {
    let teams = [s.team_of(by), s.team_of(s.cities[&city].owner)];
    s.fought.extend(teams);
    capture_city(s, city, by, &mut Vec::new());
    let pos = s.cities[&city].pos;
    if s.units_at(pos).next().is_none() {
        spawn_unit(s, by, UnitKind::Spearman, pos);
    }
}

fn signs(s: &GameState, who: PlayerId, from: PlayerId, cities: &[CityId]) -> Option<bool> {
    signs_at(s, who, from, cities, AiDifficulty::Hard)
}

fn signs_at(
    s: &GameState,
    who: PlayerId,
    from: PlayerId,
    cities: &[CityId],
    level: AiDifficulty,
) -> Option<bool> {
    let (s, offer) = limited_wars::draft_offer(s, from, s.team_of(who), cities, None)?;
    brain(&s, who, level).would_settle(&player_view(&s, who), &offer)
}

fn offered(s: &GameState, who: PlayerId) -> Option<Vec<CityId>> {
    brain(s, who, AiDifficulty::Hard)
        .orders(&player_view(s, who))
        .into_iter()
        .find_map(|o| match o {
            Order::ProposeSettlement { cities, .. } => Some(cities),
            _ => None,
        })
}

#[test]
fn a_loser_signs_away_what_it_lost_and_takes_a_better_deal() {
    let World { mut s, b } = world();
    take(&mut s, b[1], A);
    take(&mut s, b[2], A);
    assert_eq!(signs(&s, B, A, &[b[1], b[2]]), Some(true));
    assert_eq!(signs(&s, B, A, &[b[1]]), Some(true));
    assert_eq!(signs(&s, B, A, &[]), Some(true));
}

#[test]
fn a_loser_refuses_a_city_nobody_took_unless_its_own_come_home() {
    let World { mut s, b } = world();
    take(&mut s, b[1], A);
    assert_eq!(signs(&s, B, A, &[b[1], b[3]]), Some(false));
}

#[test]
fn a_winner_does_not_hand_everything_back() {
    let World { mut s, b } = world();
    take(&mut s, b[1], A);
    take(&mut s, b[2], A);
    assert_eq!(signs(&s, A, B, &[]), Some(false));
    assert_eq!(signs(&s, A, B, &[b[1], b[2]]), Some(true));
}

#[test]
fn a_tired_war_draws_an_offer_the_other_side_signs() {
    let World { mut s, b } = world();
    take(&mut s, b[1], A);
    let (who, other) = [(A, B), (B, A)]
        .into_iter()
        .find(|(who, _)| offered(&s, *who).is_some())
        .expect("one side offers");
    let cities = offered(&s, who).unwrap();
    assert_eq!(signs(&s, other, who, &cities), Some(true));
}

#[test]
fn a_neighbor_pledges_against_a_conqueror_at_every_level() {
    let World { mut s, b } = world();
    take(&mut s, b[1], A);
    let turn = s.turn;
    for _ in 0..3 {
        s.diplomacy
            .as_mut()
            .unwrap()
            .limited
            .conquests
            .push(Conquest {
                team: TeamId(0),
                points: 4,
                turn,
            });
    }
    let (s, _) = resolve_turn(&s, &Default::default());
    let pact = player_view(&s, C)
        .diplomacy
        .pact
        .clone()
        .expect("a pact against A");
    assert_eq!(pact.target, TeamId(0));
    for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
        assert!(
            brain(&s, C, level)
                .orders(&player_view(&s, C))
                .contains(&Order::Coalition {
                    against: TeamId(0),
                    join: true
                }),
            "{level:?}"
        );
    }
}

#[test]
fn nobody_signs_its_last_city_away_when_waiting_saves_one() {
    let World { mut s, b } = world();
    for c in &b[..3] {
        take(&mut s, *c, A);
    }
    s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 1;
    let (mut s, _) = resolve_turn(&s, &Default::default());
    assert!(
        s.diplomacy.as_ref().unwrap().limited.tolls[0]
            .countdown
            .is_some()
    );
    // Taken after the announcement: it goes home if nobody signs.
    take(&mut s, b[3], A);
    let offer = Order::ProposeSettlement {
        to: TeamId(1),
        cities: b.clone(),
        impose: false,
        concession: None,
    };
    let (s, _) = resolve_turn(&s, &[(A, vec![offer])].into());
    let id = s.diplomacy.as_ref().unwrap().proposals[0].id;
    for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
        let signed = brain(&s, B, level)
            .orders(&player_view(&s, B))
            .iter()
            .any(|o| {
                matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == id)
            });
        assert!(!signed, "{level:?} signed away its survival");
    }
}

#[test]
fn a_peace_that_asks_for_food_is_priced_as_any_deal() {
    let World { mut s, .. } = world();
    s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 15;
    let (s, mut offer) = limited_wars::draft_offer(&s, A, TeamId(1), &[], None).unwrap();
    let hard =
        |offer: &_| brain(&s, B, AiDifficulty::Hard).would_settle(&player_view(&s, B), offer);
    assert_eq!(hard(&offer), Some(true), "a tired side signs a plain Peace");
    offer.food_per_turn = -4;
    assert_eq!(hard(&offer), None, "the ordinary deal scoring answers it");
}

/// A holds `held` of B's cities when Peace is announced, then offers to keep `cities`; `s` is B's
/// turn to answer, with the offer open.
fn last_turns(held: usize, taken_later: bool, cities: impl Fn(&[CityId]) -> Vec<CityId>) -> World {
    let World { mut s, b } = world();
    for c in &b[..held] {
        take(&mut s, *c, A);
    }
    s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 1;
    let (mut s, _) = resolve_turn(&s, &Default::default());
    if taken_later {
        take(&mut s, b[3], A);
    }
    let offer = Order::ProposeSettlement {
        to: TeamId(1),
        cities: cities(&b),
        impose: false,
        concession: None,
    };
    let (s, _) = resolve_turn(&s, &[(A, vec![offer])].into());
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 1);
    World { s, b }
}

#[test]
fn an_offer_that_saves_cities_is_never_declined() {
    for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
        let cases = [
            ("everything goes home", last_turns(4, false, |_| Vec::new())),
            (
                "they ask for the last",
                last_turns(3, false, |b| vec![b[3]]),
            ),
        ];
        for (name, World { s, b }) in cases {
            let orders = brain(&s, B, level).orders(&player_view(&s, B));
            let (s, _) = resolve_turn(&s, &[(B, orders)].into());
            assert!(s.player(B).alive, "{level:?}, {name}");
            let kept = b.iter().filter(|c| s.cities[c].owner == B).count();
            assert_eq!(kept, 4, "{level:?}, {name}");
        }
    }
}

#[test]
fn a_quoted_answer_is_the_one_the_ai_gives() {
    // Peace already announced, announced as the offer opens or while it stands, and too far away.
    for (since, signed) in [(1, false), (20, false), (21, false), (26, true)] {
        let World { mut s, b } = world();
        take(&mut s, b[0], A);
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = since;
        let (s, _) = resolve_turn(&s, &Default::default());
        // Berlin for Munich: near the War's end the open offer alone brings Berlin home.
        let quoted = signs(&s, B, A, &[b[3]]);
        let offer = Order::ProposeSettlement {
            to: TeamId(1),
            cities: vec![b[3]],
            impose: false,
            concession: None,
        };
        let (s, _) = resolve_turn(&s, &[(A, vec![offer])].into());
        let live = s.diplomacy.as_ref().unwrap().proposals[0].clone();
        let answer = brain(&s, B, AiDifficulty::Hard).would_settle(&player_view(&s, B), &live);
        assert_eq!(
            (quoted, answer),
            (Some(signed), Some(signed)),
            "since {since}"
        );
    }
}

#[test]
fn nobody_offers_a_settlement_on_the_last_turn() {
    for occupied in [false, true] {
        let World { mut s, b } = world();
        if occupied {
            take(&mut s, b[1], A);
        }
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 1;
        for _ in 0..2 {
            s = resolve_turn(&s, &Default::default()).0;
        }
        for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
            for who in [A, B] {
                let orders = brain(&s, who, level).orders(&player_view(&s, who));
                assert_eq!(validate_orders(&s, who, &orders), [], "{who:?} {level:?}");
            }
        }
    }
}

/// `who` raises an army to match any conqueror's.
fn reinforce(s: &mut GameState, who: PlayerId) {
    for i in 0..20 {
        spawn_unit(s, who, UnitKind::Horseman, at(34, 1 + i));
    }
}

/// Whether A, one point short of uniting its neighbours with Berlin, offers to keep `city`.
fn volunteers(s: &GameState, city: CityId) -> bool {
    let mut s = s.clone();
    let turn = s.turn;
    let (team, points) = (TeamId(0), 4);
    let d = s.diplomacy.as_mut().unwrap();
    d.limited.conquests.push(Conquest { team, points, turn });
    d.limited.tolls[0].since = 1;
    let (s, _) = resolve_turn(&s, &Default::default());
    [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard].map(|level| {
        brain(&s, A, level)
            .orders(&player_view(&s, A))
            .iter()
            .any(|o| matches!(o, Order::ProposeSettlement { cities, .. } if cities.contains(&city)))
    }) != [false; 3]
}

#[test]
fn an_offer_stops_before_the_conquest_that_unites_the_neighbours() {
    // C, a third team, keeps its capital: too weak to stop A, until its army is as strong.
    let World { mut s, b } = world();
    take(&mut s, b[0], A);
    assert!(volunteers(&s, b[0]));
    let world = |teams: &[usize], strong| {
        let mut w = seats(teams);
        reinforce(&mut w.s, strong);
        w
    };
    let World { mut s, b } = world(&[2], C);
    city(&mut s, C, 22, 3);
    take(&mut s, b[0], A);
    assert!(!volunteers(&s, b[0]));

    // C is B's teammate: its capital stands for both. D is the neighbour.
    let World { mut s, b } = world(&[1, 3], D);
    city(&mut s, D, 22, 3);
    take(&mut s, b[0], A);
    assert!(!volunteers(&s, b[0]));

    // B holds C's capital by law beside its own: losing one leaves it Berlin.
    let World { mut s, .. } = world(&[2], C);
    let athens = s.cities.values().find(|c| c.founder == C).unwrap().id;
    city(&mut s, C, 31, 16);
    s.cities.get_mut(&athens).unwrap().owner = B;
    take(&mut s, athens, A);
    assert!(!volunteers(&s, athens));

    // Berlin is the last capital but A's own: taking it wins.
    let World { mut s, b } = world(&[2], C);
    let athens = s.cities.values().find(|c| c.founder == C).unwrap().id;
    city(&mut s, C, 31, 16);
    s.cities.get_mut(&athens).unwrap().owner = A;
    take(&mut s, b[0], A);
    assert!(volunteers(&s, b[0]));
}

#[test]
fn a_tired_side_signs_any_peace_that_asks_nothing_and_the_quote_says_so() {
    let accepts = |quote: &DealSuggestion, gold: i32| matches!(quote, DealSuggestion::Accepted { gold: least, .. } if gold >= *least);
    let mut signed = 0;
    // A is at 54, 57 and 60 weariness when quoted: the last two are tired by the answer.
    for since in [23, 22, 21, 1] {
        let World { mut s, .. } = world();
        s.setup.deals = true;
        s.player_mut(B).gold = 150;
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = since;
        let (s, _) = resolve_turn(&s, &Default::default());
        for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
            let quote = brain(&s, A, level).suggest_deal_gold(
                &player_view(&s, A),
                TeamId(1),
                TreatyKind::Peace,
                0,
                150,
                0,
            );
            for gold in [0, 10, 100] {
                let offer = Order::ProposeTreaty {
                    to: TeamId(0),
                    kind: TreatyKind::Peace,
                    gold,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                };
                assert_eq!(validate_orders(&s, B, std::slice::from_ref(&offer)), []);
                let (s, _) = resolve_turn(&s, &[(B, vec![offer])].into());
                let yes = brain(&s, A, level)
                    .orders(&player_view(&s, A))
                    .iter()
                    .any(|o| matches!(o, Order::RespondToProposal { accept: true, .. }));
                assert_eq!(
                    accepts(&quote, gold),
                    yes,
                    "since {since}, {level:?}, {gold}: {quote:?}"
                );
                signed += i32::from(yes);
            }
        }
    }
    assert!(signed >= 27, "{signed}");
}

#[test]
fn a_refused_or_ignored_settlement_is_not_sent_again_at_once() {
    for refused in [true, false] {
        let World { mut s, b } = world();
        s.player_mut(B).is_human = true;
        take(&mut s, b[1], A);
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 24;
        let offer = |s: &GameState| -> Vec<Order> {
            let mut o = brain(s, A, AiDifficulty::Hard).orders(&player_view(s, A));
            o.retain(|o| matches!(o, Order::ProposeSettlement { .. }));
            o
        };
        let first = offer(&s);
        assert_eq!(first.len(), 1);
        s = resolve_turn(&s, &[(A, first)].into()).0;
        let sent = s.diplomacy.as_ref().unwrap().proposals[0].id;
        while !s.diplomacy.as_ref().unwrap().proposals.is_empty() {
            let no = Order::RespondToProposal {
                proposal: sent,
                accept: false,
                explanation: None,
            };
            let answer = if refused { vec![no] } else { Vec::new() };
            s = resolve_turn(&s, &[(B, answer)].into()).0;
        }
        let retry = s.diplomacy.as_ref().unwrap().peace_cooldowns[0].retry_turn;
        while s.turn < retry
            && !limited_wars::counting_down(s.diplomacy.as_ref().unwrap(), TeamId(0), TeamId(1))
        {
            assert!(offer(&s).is_empty(), "refused {refused}, turn {}", s.turn);
            s = resolve_turn(&s, &Default::default()).0;
        }
        assert_eq!(offer(&s).len(), 1, "refused {refused}, turn {}", s.turn);
    }
}

#[test]
fn an_ai_does_not_sign_away_a_teammates_last_city() {
    for allied in [true, false] {
        let World { mut s, b } = world_with(allied);
        for c in &b[..3] {
            take(&mut s, *c, A);
        }
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 1;
        let (mut s, _) = resolve_turn(&s, &Default::default());
        // Taken after the announcement: waiting brings it home.
        take(&mut s, b[3], A);
        let quote = signs(&s, B, A, &b);
        let offer = Order::ProposeSettlement {
            to: s.team_of(B),
            cities: b.clone(),
            impose: false,
            concession: None,
        };
        let (s, _) = resolve_turn(&s, &[(A, vec![offer])].into());
        assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 1);
        assert_eq!(quote, Some(false), "allied {allied}");
        for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
            let orders = [B, C].map(|p| (p, brain(&s, p, level).orders(&player_view(&s, p))));
            let (s, _) = resolve_turn(&s, &orders.into());
            assert!(s.player(B).alive, "{level:?}, allied {allied}");
            assert_eq!(s.cities[&b[3]].owner, B, "{level:?}, allied {allied}");
        }
    }
}

/// `a` and `b` at War since `since`, with no losses.
fn at_war(s: &mut GameState, a: PlayerId, b: PlayerId, since: u32) {
    let teams = pair(s.team_of(a), s.team_of(b));
    let d = s.diplomacy.as_mut().unwrap();
    let mut relations = d.relations.iter_mut();
    let relation = relations.find(|r| (r.a, r.b) == teams).unwrap();
    relation.state = RelationState::War;
    d.limited.tolls.push(WarToll {
        a: teams.0,
        b: teams.1,
        since,
        units_lost: [0; 2],
        cities_destroyed: [0; 2],
        countdown: None,
    });
    d.limited.tolls.sort_by_key(|t| (t.a, t.b));
}

fn keep(s: &GameState, to: PlayerId, cities: &[CityId]) -> Vec<Order> {
    vec![Order::ProposeSettlement {
        to: s.team_of(to),
        cities: cities.to_vec(),
        impose: false,
        concession: None,
    }]
}

fn sign(s: &GameState) -> Vec<Order> {
    vec![Order::RespondToProposal {
        proposal: s.diplomacy.as_ref().unwrap().proposals[0].id,
        accept: true,
        explanation: None,
    }]
}

#[test]
fn an_ai_never_signs_the_last_capital_to_any_rival() {
    // Berlin is the last capital but one, whoever took the third.
    for (winner, loser) in [(A, C), (C, A)] {
        let World { mut s, b } = world();
        city(&mut s, C, 31, 16);
        at_war(&mut s, A, C, 30);
        let mut cities = s.cities.values();
        let capital = cities
            .find(|c| c.original_capital && c.founder == loser)
            .unwrap();
        let (capital, pos) = (capital.id, capital.pos);
        take(&mut s, capital, winner);
        s = resolve_turn(&s, &[(winner, keep(&s, loser, &[capital]))].into()).0;
        s = resolve_turn(&s, &[(loser, sign(&s))].into()).0;
        assert_eq!(s.cities[&capital].occupied_from, None);
        // B has never seen it: that it no longer stands is public.
        let mut explored = legatum_core::bitset::BitSet::new(s.map.tiles.len());
        for i in (0..s.map.tiles.len()).filter(|i| s.map.hex_at(*i).distance(pos) > 2) {
            explored.set(i);
        }
        s.player_mut(B).explored = explored;
        take(&mut s, b[0], A);
        let quote = signs(&s, B, A, &b[..1]);
        s = resolve_turn(&s, &[(A, keep(&s, B, &b[..1]))].into()).0;
        assert_eq!(quote, Some(false), "{winner:?}");
        for level in LEVELS {
            let orders = brain(&s, B, level).orders(&player_view(&s, B));
            let (s, _) = resolve_turn(&s, &[(B, orders)].into());
            assert_eq!(s.winner, None, "{level:?}, {winner:?}");
            assert_eq!(s.cities[&b[0]].occupied_from, Some(B), "{level:?}");
        }
    }
}

#[test]
fn two_settlements_signed_together_never_end_an_empire() {
    for level in LEVELS {
        // Both offers wait for one answer; then with both Wars at their deadline.
        let World { mut s, b } = seats(&[2, 1]);
        at_war(&mut s, B, C, 30);
        s.diplomacy.as_mut().unwrap().limited.tolls[0].units_lost = [0; 2];
        for (i, c) in b.iter().enumerate() {
            take(&mut s, *c, [A, C][i / 2]);
        }
        s = resolve_turn(&s, &Default::default()).0;
        let offers = [(A, keep(&s, B, &b[..2])), (C, keep(&s, B, &b[2..]))];
        s = resolve_turn(&s, &offers.into()).0;
        assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 2);
        let answers = [B, D].map(|p| (p, brain(&s, p, level).orders(&player_view(&s, p))));
        s = resolve_turn(&s, &answers.into()).0;
        assert!(s.player(B).alive, "{level:?}");

        let World { mut s, b } = seats(&[2, 1]);
        at_war(&mut s, B, C, 1);
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 1;
        for (c, by) in b.iter().zip([A, A, C]) {
            take(&mut s, *c, by);
        }
        s = resolve_turn(&s, &Default::default()).0;
        // Taken after the announcement: waiting brings it home.
        take(&mut s, b[3], C);
        s = resolve_turn(&s, &[(C, keep(&s, B, &b[2..]))].into()).0;
        let answers = [B, D].map(|p| (p, brain(&s, p, level).orders(&player_view(&s, p))));
        s = resolve_turn(&s, &answers.into()).0;
        assert_eq!(s.cities[&b[3]].owner, B, "{level:?}");
        assert!(s.player(B).alive, "{level:?}");
    }
}

fn capital(s: &GameState, by: PlayerId) -> CityId {
    let mut cities = s.cities.values();
    let capital = cities.find(|c| c.founder == by && c.original_capital);
    capital.unwrap().id
}

/// The game after every AI in `who` has answered.
fn answered(s: &GameState, who: &[PlayerId], level: AiDifficulty) -> GameState {
    let plan = |p: &PlayerId| (*p, brain(s, *p, level).orders(&player_view(s, *p)));
    resolve_turn(s, &who.iter().map(plan).collect()).0
}

#[test]
fn a_win_only_a_later_deadline_prevents_is_refused() {
    let World { mut s, b } = world();
    city(&mut s, C, 31, 16);
    at_war(&mut s, A, C, 30);
    at_war(&mut s, B, C, 14);
    let (rome, athens) = (capital(&s, A), capital(&s, C));
    take(&mut s, rome, C);
    s = resolve_turn(&s, &[(C, keep(&s, A, &[rome]))].into()).0;
    s = resolve_turn(&s, &[(A, sign(&s))].into()).0;
    take(&mut s, b[0], A);
    take(&mut s, athens, B);
    let quote = signs(&s, B, A, &b[..1]);
    s = resolve_turn(&s, &[(A, keep(&s, B, &b[..1]))].into()).0;
    assert_eq!(quote, Some(false));
    for level in LEVELS {
        let s = answered(&s, &[B], level);
        assert_eq!(s.winner, None, "{level:?}");
        assert_eq!(s.cities[&b[0]].occupied_from, Some(B), "{level:?}");
    }
}

/// B holds C's town while A holds all of B.
fn overrun_with_a_prize(since: u32) -> (World, CityId) {
    let World { mut s, b } = seats(&[2, 1]);
    s.diplomacy.as_mut().unwrap().limited.tolls[0].units_lost = [0; 2];
    at_war(&mut s, B, C, since);
    let prize = city(&mut s, C, 30, 7);
    take(&mut s, prize, B);
    for c in &b {
        take(&mut s, *c, A);
    }
    (World { s, b }, prize)
}

#[test]
fn an_ai_does_not_count_on_a_city_it_has_yet_to_get() {
    for level in LEVELS {
        // The town comes with the deadline the turn after, then only if C signs B's own offer.
        for (since, asks) in [(1, false), (30, true)] {
            let (World { s, b }, prize) = overrun_with_a_prize(since);
            let mut orders = vec![(A, keep(&s, B, &b))];
            if asks {
                orders.push((B, keep(&s, C, &[prize])));
            }
            let s = resolve_turn(&s, &orders.into_iter().collect()).0;
            let s = answered(&s, &[B, D], level);
            assert!(s.player(B).alive, "{level:?}, since {since}");
        }
        // Signed on the day the town is due, B lives on there.
        let (World { s, b }, prize) = overrun_with_a_prize(1);
        let s = resolve_turn(&s, &Default::default()).0;
        let s = resolve_turn(&s, &[(A, keep(&s, B, &b))].into()).0;
        let s = answered(&s, &[B, D], level);
        assert!(s.player(B).alive, "{level:?}");
        assert_eq!(s.cities[&prize].owner, B, "{level:?}");
    }
}

#[test]
fn a_city_promised_to_one_enemy_counts_when_answering_another() {
    for level in LEVELS {
        let World { mut s, b } = seats(&[2, 1]);
        s.diplomacy.as_mut().unwrap().limited.tolls[0].units_lost = [0; 2];
        at_war(&mut s, B, C, 30);
        let sparta = capital(&s, D);
        take(&mut s, sparta, A);
        for c in &b[..3] {
            take(&mut s, *c, C);
        }
        let offers = [(A, keep(&s, B, &b[3..])), (C, keep(&s, B, &b[..3]))];
        s = resolve_turn(&s, &offers.into()).0;
        assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 2);
        let s = answered(&s, &[B, D], level);
        assert!(s.player(B).alive && s.player(D).alive, "{level:?}");
    }
}

#[test]
fn two_offers_together_stop_before_the_neighbours_unite() {
    for level in LEVELS {
        // D is the neighbour who could join.
        let World { mut s, b } = seats(&[2, 3]);
        reinforce(&mut s, D);
        let second = city(&mut s, C, 27, 16);
        at_war(&mut s, A, C, 30);
        for c in [b[1], b[2], second] {
            take(&mut s, c, A);
        }
        // Both offers at once, then one after the other.
        for _ in 0..2 {
            s = answered(&s, &[A], level);
            let open = &s.diplomacy.as_ref().unwrap().proposals;
            let asked: usize = open
                .iter()
                .filter_map(|p| p.settlement.as_ref())
                .map(|t| t.cities.len())
                .sum();
            assert!(asked < 3, "{level:?}: {open:?}");
        }
    }
}

/// Whether a rival has won and who of B's living team has died after `turns` of orders.
fn ruin(s: &GameState, turns: &[BTreeMap<PlayerId, Vec<Order>>]) -> (bool, Vec<PlayerId>) {
    let team = s.team_of(B);
    let ours = s.players.iter().filter(|p| p.team == team && p.alive);
    let ours: Vec<PlayerId> = ours.map(|p| p.id).collect();
    let end = turns
        .iter()
        .fold(s.clone(), |s, orders| resolve_turn(&s, orders).0);
    let dead = ours.into_iter().filter(|p| !end.player(*p).alive).collect();
    (end.winner.is_some_and(|w| w != team), dead)
}

/// Signs every offer `from` sent that `which` picks.
fn sign_offers(
    s: &GameState,
    from: TeamId,
    which: impl Fn(&PeaceProposal) -> bool,
) -> BTreeMap<PlayerId, Vec<Order>> {
    let mut orders = BTreeMap::new();
    let open = &s.diplomacy.as_ref().unwrap().proposals;
    for p in open.iter().filter(|p| p.from == from && which(p)) {
        let who = s.players.iter().find(|q| q.team == p.to && q.alive);
        let yes = Order::RespondToProposal {
            proposal: p.id,
            accept: true,
            explanation: None,
        };
        let theirs: &mut Vec<Order> = orders.entry(who.unwrap().id).or_default();
        theirs.push(yes);
    }
    orders
}

/// Random occupations, deadlines and offers: no answer or offer ruins a team that waiting would have
/// spared.
#[test]
fn no_answer_ruins_a_team_that_waiting_spares() {
    use legatum_core::rng::Rng;
    let (mut signed, mut offered, mut bad) = (0, 0, Vec::new());
    // Seed 10528 fails: it turns on a treaty between two rivals that B can't see.
    let once_bad = [1422, 1752, 2140, 3360, 3796, 3816, 4591, 5236, 21527];
    let cases = once_bad.into_iter().chain(0..20);
    for case in cases {
        let mut rng = Rng::new(case);
        let mut roll = |n: u32| rng.range(0, i64::from(n) - 1) as u32;
        let World { mut s, .. } = seats([&[2, 1][..], &[2, 3], &[2, 2]][roll(3) as usize]);
        for (p, x, y) in [(C, 31, 6), (D, 31, 21)] {
            if roll(2) == 0 {
                city(&mut s, p, x, y);
            }
        }
        s.diplomacy.as_mut().unwrap().limited.tolls[0].units_lost = [0; 2];
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = [1, 7, 14, 30][roll(4) as usize];
        for (a, b) in [(A, C), (B, C), (A, D), (B, D), (C, D)] {
            let new = !s
                .diplomacy
                .as_ref()
                .unwrap()
                .at_war(s.team_of(a), s.team_of(b));
            if s.team_of(a) != s.team_of(b) && new && roll(3) > 0 {
                at_war(&mut s, a, b, [1, 7, 14, 30][roll(4) as usize]);
            }
        }
        let seize = |s: &mut GameState, roll: &mut dyn FnMut(u32) -> u32, one_in: u32| {
            for id in s.cities.keys().copied().collect::<Vec<_>>() {
                let c = &s.cities[&id];
                if c.occupied_from.is_some() || roll(one_in) > 0 {
                    continue;
                }
                let by = PlayerId(roll(4) as u8);
                let d = s.diplomacy.as_ref().unwrap();
                if s.player(by).alive && d.at_war(s.team_of(by), s.team_of(c.owner)) {
                    take(s, id, by);
                }
            }
        };
        seize(&mut s, &mut roll, 2);
        s = resolve_turn(&s, &Default::default()).0;
        if s.winner.is_some() {
            continue;
        }
        seize(&mut s, &mut roll, 4);
        // Everyone at War offers something.
        for _ in 0..1 + roll(2) {
            let mut offers = BTreeMap::new();
            let teams: Vec<TeamId> = s.teams();
            for p in [A, C, D, B] {
                for to in &teams {
                    if *to == s.team_of(p)
                        || !s.diplomacy.as_ref().unwrap().at_war(*to, s.team_of(p))
                    {
                        continue;
                    }
                    let team = s.team_of(p);
                    let mut cities = Vec::new();
                    for c in s.cities.values() {
                        let legal = c.occupied_from.unwrap_or(c.owner);
                        let (l, h) = (s.team_of(legal), s.team_of(c.owner));
                        let between = (l == team && h == *to) || (l == *to && h == team);
                        if (between && roll(4) > 0) || (l == *to && h == *to && roll(5) == 0) {
                            cities.push(c.id);
                        }
                    }
                    let offer = Order::ProposeSettlement {
                        to: *to,
                        cities,
                        impose: false,
                        concession: None,
                    };
                    if roll(3) > 0
                        && validate_orders(&s, p, std::slice::from_ref(&offer)).is_empty()
                    {
                        offers.entry(p).or_insert_with(Vec::new).push(offer);
                    }
                }
            }
            s = resolve_turn(&s, &offers).0;
        }
        if s.winner.is_some() || !s.player(B).alive {
            continue;
        }
        let team = s.team_of(B);
        let ai: Vec<PlayerId> = s
            .players
            .iter()
            .filter(|p| p.team == team && p.alive)
            .map(|p| p.id)
            .collect();
        let worse = |new: &(bool, Vec<PlayerId>), old: &(bool, Vec<PlayerId>)| {
            !old.0 && old.1.len() < ai.len() && (new.0 || new.1.iter().any(|p| !old.1.contains(p)))
        };
        let answers = LEVELS.map(|level| {
            ai.iter()
                .map(|p| (*p, brain(&s, *p, level).orders(&player_view(&s, *p))))
                .collect::<BTreeMap<_, _>>()
        });
        // The others sign our own offers or none, and may withdraw one of theirs.
        let open = &s.diplomacy.as_ref().unwrap().proposals;
        let incoming = open.iter().filter(|p| p.to == team);
        let withdrawn: Vec<_> = [None]
            .into_iter()
            .chain(incoming.map(|p| Some((p.proposer, p.id))))
            .collect();
        for (theirs, gone) in [false, true]
            .into_iter()
            .flat_map(|t| withdrawn.iter().map(move |w| (t, w)))
        {
            let mut others = sign_offers(&s, team, |_| theirs);
            if let Some((who, proposal)) = *gone {
                let orders = others.entry(who).or_default();
                orders.push(Order::WithdrawProposal { proposal });
            }
            let idle = BTreeMap::new;
            let waited = ruin(&s, &[others.clone(), idle(), idle(), idle()]);
            for (level, all) in LEVELS.iter().zip(&answers) {
                let mut orders = others.clone();
                for (p, all) in all {
                    let mut o = all.clone();
                    o.retain(|o| matches!(o, Order::RespondToProposal { .. }));
                    let yes =
                        |o: &&Order| matches!(o, Order::RespondToProposal { accept: true, .. });
                    signed += o.iter().filter(yes).count();
                    orders.insert(*p, o);
                }
                let after = ruin(&s, &[orders, idle(), idle(), idle()]);
                if worse(&after, &waited) {
                    bad.push((case, "answer", *level, after, waited.clone()));
                }
            }
        }
        // The team's own offers, whether everyone signs them or nobody does.
        let idle = BTreeMap::new;
        let silent = ruin(&s, &[idle(), idle(), idle(), idle(), idle()]);
        for (level, all) in LEVELS.iter().zip(&answers) {
            let mut orders = all.clone();
            for o in orders.values_mut() {
                o.retain(|o| matches!(o, Order::ProposeSettlement { .. }));
            }
            let sent = resolve_turn(&s, &orders).0;
            let signed = sign_offers(&sent, team, |p| p.created_turn == sent.turn);
            offered += signed.values().flatten().count();
            for replies in [signed, idle()] {
                let after = ruin(&s, &[orders.clone(), replies, idle(), idle(), idle()]);
                if worse(&after, &silent) {
                    bad.push((case, "offer", *level, after, silent.clone()));
                }
            }
        }
    }
    assert!(
        signed > 50 && offered > 0,
        "{signed} signed, {offered} offered"
    );
    assert!(
        bad.is_empty(),
        "{} {:#?}",
        bad.len(),
        &bad[..bad.len().min(6)]
    );
}

#[test]
fn an_ai_does_not_stake_its_last_city_on_a_treaty_that_can_lapse() {
    for level in LEVELS {
        for withdrawn in [false, true] {
            let World { mut s, b } = seats(&[2, 1]);
            s.diplomacy.as_mut().unwrap().limited.tolls[0].units_lost = [0; 2];
            at_war(&mut s, B, C, 30);
            let prize = city(&mut s, A, 30, 7);
            take(&mut s, prize, B);
            for c in &b {
                take(&mut s, *c, C);
            }
            let offers = [(A, keep(&s, B, &[prize])), (C, keep(&s, B, &b))];
            s = resolve_turn(&s, &offers.into()).0;
            let mut orders = BTreeMap::new();
            if withdrawn {
                let open = &s.diplomacy.as_ref().unwrap().proposals;
                let proposal = open.iter().find(|p| p.proposer == A).unwrap().id;
                orders.insert(A, vec![Order::WithdrawProposal { proposal }]);
            } else {
                // B's own attack on Ostia voids A's offer.
                let mut cities = s.cities.values_mut().filter(|c| c.owner == A);
                let ostia = cities.find(|c| !c.original_capital).unwrap();
                ostia.hp = 0;
                let pos = ostia.pos;
                for h in pos.neighbors().into_iter().take(2) {
                    spawn_unit(&mut s, B, UnitKind::Tank, h);
                }
            }
            for p in [B, D] {
                orders.insert(p, brain(&s, p, level).orders(&player_view(&s, p)));
            }
            let s = resolve_turn(&s, &orders).0;
            assert!(s.player(B).alive, "{level:?}, withdrawn {withdrawn}");
        }
    }
}

#[test]
fn a_team_trades_either_empires_town_for_a_capital() {
    for theirs in [B, D] {
        let World { mut s, b } = seats(&[2, 1]);
        at_war(&mut s, B, C, 30);
        let towns = [(31, 21), (26, 19)].map(|(x, y)| city(&mut s, D, x, y));
        let sparta = capital(&s, D);
        take(&mut s, sparta, C);
        let asked = if theirs == B { b[1] } else { towns[0] };
        let sent = resolve_turn(&s, &[(C, keep(&s, B, &[asked]))].into()).0;
        for level in LEVELS {
            let quote = signs_at(&s, B, C, &[asked], level);
            assert_eq!(quote, Some(true), "{level:?}, {theirs:?}");
            let s = answered(&sent, &[B, D], level);
            assert_eq!(s.cities[&asked].owner, C, "{level:?}, {theirs:?}");
            assert_eq!(s.cities[&sparta].owner, D, "{level:?}, {theirs:?}");
        }
    }
}

#[test]
fn a_teammates_falling_town_and_its_defenders_count_as_ours() {
    // Hard AIs fight a runaway on, unless a city of the team is about to fall.
    for owner in [B, D] {
        for near in [None, Some(B), Some(D)] {
            let World { mut s, .. } = seats(&[2, 1]);
            at_war(&mut s, B, C, 30);
            legatum_core::missions::fixture::score(&mut s, C, 3);
            let falling = city(&mut s, owner, 31, 21);
            let asked = city(&mut s, D, 26, 19);
            let sparta = capital(&s, D);
            take(&mut s, sparta, C);
            s.cities.get_mut(&falling).unwrap().hp = 60;
            spawn_unit(&mut s, C, UnitKind::Horseman, at(30, 21));
            for who in [B, C, D] {
                s.player_mut(who).gold = 100;
            }
            for who in [B, D] {
                let x = if near == Some(who) { 32 } else { 15 };
                if near.is_some() {
                    spawn_unit(&mut s, who, UnitKind::Spearman, at(x, 20));
                    spawn_unit(&mut s, who, UnitKind::Spearman, at(x, 21));
                }
            }
            let sent = resolve_turn(&s, &[(C, keep(&s, B, &[asked]))].into()).0;
            for level in LEVELS {
                let case = format!("{owner:?}'s town, defended by {near:?}, {level:?}");
                let peace = level != AiDifficulty::Hard || near.is_none();
                assert_eq!(signs_at(&s, B, C, &[asked], level), Some(peace), "{case}");
                let after = answered(&sent, &[B, D], level);
                assert_eq!(after.cities[&sparta].owner == D, peace, "{case}");
            }
        }
    }
}

#[test]
fn a_teammates_constantinople_counts_as_ours() {
    // Its capital takes the empire's own cities with it, never one it only occupies.
    for (byzantine, second, peace) in [
        (B, None, true),
        (D, None, false),
        (D, Some(A), false),
        (D, Some(D), true),
    ] {
        let World { mut s, .. } = seats(&[2, 1]);
        at_war(&mut s, B, C, 30);
        legatum_core::missions::fixture::score(&mut s, C, 3);
        let town = city(&mut s, B, 26, 19);
        take(&mut s, town, C);
        s.player_mut(byzantine).faction = Faction::Byzantium;
        if let Some(owner) = second {
            let id = city(&mut s, owner, 9, 19);
            if owner != byzantine {
                take(&mut s, id, byzantine);
            }
        }
        let seat = capital(&s, byzantine);
        let c = s.cities.get_mut(&seat).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_damage = 60;
        let beside = c.pos.neighbors()[0];
        spawn_unit(&mut s, C, UnitKind::Horseman, beside);
        let quote = signs(&s, B, C, &[]);
        assert_eq!(quote, Some(peace), "{byzantine:?}, {second:?}");
        // The capital's fall in the engine agrees.
        let fall = legatum_core::buy_city::capital_fall(&s, seat, C).unwrap();
        assert_eq!(!fall.cities.is_empty(), peace, "{byzantine:?}, {second:?}");
    }
}

#[test]
fn an_occupied_town_about_to_fall_is_no_reason_to_settle_with_a_runaway() {
    for occupied in [false, true] {
        let World { mut s, .. } = seats(&[2, 1]);
        at_war(&mut s, B, C, 30);
        legatum_core::missions::fixture::score(&mut s, C, 3);
        let town = city(&mut s, D, 26, 19);
        take(&mut s, town, C);
        let falling = city(&mut s, if occupied { A } else { D }, 9, 19);
        if occupied {
            take(&mut s, falling, D);
            s.units.retain(|_, u| u.owner != D);
        }
        s.cities.get_mut(&falling).unwrap().hp = 60;
        spawn_unit(&mut s, C, UnitKind::Horseman, at(8, 19));
        assert_eq!(signs(&s, B, C, &[]), Some(!occupied), "{occupied}");
    }
}

fn burned(s: &GameState, who: PlayerId, level: AiDifficulty) -> Vec<CityId> {
    brain(s, who, level)
        .orders(&player_view(s, who))
        .into_iter()
        .filter_map(|o| match o {
            Order::Raze { city, razing: true } => Some(city),
            _ => None,
        })
        .collect()
}

/// A holds B's three towns from last turn on; C, stronger than A, may join a coalition unless it
/// already fights A.
fn three_taken(points: i32, c_fights: bool) -> World {
    let World { mut s, b } = world();
    for id in &b[1..] {
        take(&mut s, *id, A);
        let c = s.cities.get_mut(id).unwrap();
        c.resistance = 0;
    }
    let turn = s.turn;
    let d = s.diplomacy.as_mut().unwrap();
    if points > 0 {
        let team = TeamId(0);
        let points = 4 * points;
        d.limited.conquests.push(Conquest { team, points, turn });
    }
    if c_fights {
        for r in &mut d.relations {
            r.state = RelationState::War;
        }
    } else {
        for y in 13..17 {
            spawn_unit(&mut s, C, UnitKind::Horseman, at(25, y));
        }
    }
    World { s, b }
}

#[test]
fn an_ai_keeps_the_cities_its_peace_would_keep() {
    let World { mut s, b } = world();
    take(&mut s, b[1], A);
    s.cities.get_mut(&b[1]).unwrap().resistance = 0;
    for level in LEVELS {
        assert_eq!(burned(&s, A, level), [], "{level:?}");
    }
}

#[test]
fn an_ai_burns_nothing_that_would_unite_a_neighbour_against_it() {
    // Two conquests already: a third, kept or burned, brings the coalition.
    let World { s, .. } = three_taken(2, false);
    for level in LEVELS {
        assert_eq!(burned(&s, A, level), [], "{level:?}");
    }
}

#[test]
fn an_ai_burns_only_what_it_would_hand_back_when_nobody_is_left_to_object() {
    // No neighbour is left to join a coalition, so its Peace would keep all three.
    let World { s, b } = three_taken(2, true);
    assert_eq!(burned(&s, A, AiDifficulty::Hard), []);
    // Its own open offer hands them back.
    let (s, _) = limited_wars::draft_offer(&s, A, TeamId(1), &[], None).unwrap();
    let burning = burned(&s, A, AiDifficulty::Hard);
    assert!(!burning.is_empty());
    assert!(burning.iter().all(|c| b[1..].contains(c)));
}

#[test]
fn an_ai_never_voids_its_own_peace_by_burning_a_city() {
    // Two conquests already: it signs a Peace that returns them all.
    let World { s, b } = three_taken(2, false);
    let (mut s, offer) = limited_wars::draft_offer(&s, B, TeamId(0), &[], None).unwrap();
    for id in &b[1..] {
        s.cities.get_mut(id).unwrap().population = 1;
    }
    for burning in [false, true] {
        for id in &b[1..] {
            s.cities.get_mut(id).unwrap().razing = burning;
        }
        let orders = brain(&s, A, AiDifficulty::Hard).orders(&player_view(&s, A));
        assert!(orders.iter().any(|o| matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == offer.id)));
        assert!(!(orders.iter()).any(|o| matches!(o, Order::Raze { razing: true, .. })));
        let stops = orders.iter().filter(|o| matches!(o, Order::Raze { .. }));
        assert_eq!(stops.count(), if burning { 3 } else { 0 });
    }
    // Its own open offer holds only the tick that would destroy a city and void it.
    let World { s, .. } = three_taken(2, true);
    let (mut s, _) = limited_wars::draft_offer(&s, A, TeamId(1), &[], None).unwrap();
    assert!(!burned(&s, A, AiDifficulty::Hard).is_empty());
    for id in &b[1..] {
        s.cities.get_mut(id).unwrap().population = 1;
    }
    assert_eq!(burned(&s, A, AiDifficulty::Hard), []);
}

#[test]
fn an_ai_counts_the_conquests_still_remembered_when_the_city_is_gone() {
    // Cities of 4 are gone in four turns. Two older conquests forgotten by then unite nobody.
    let World { mut s, b } = three_taken(2, false);
    for id in &b[1..] {
        s.cities.get_mut(id).unwrap().population = 4;
    }
    for (forgotten_in, burns) in [(3, true), (4, true), (5, false)] {
        let turn = s.turn + forgotten_in - limited_wars::CONQUEST_TURNS;
        s.diplomacy.as_mut().unwrap().limited.conquests[0].turn = turn;
        let burning = burned(&s, A, AiDifficulty::Hard);
        assert_eq!(!burning.is_empty(), burns, "{forgotten_in}");
    }
}

#[test]
fn an_ai_burns_nothing_the_turn_it_or_its_teammate_imposes_peace() {
    // Every city B owns is held: A imposes Peace now, for its teammate C too.
    for (teams, holder) in [(&[2], A), (&[0], C)] {
        let World { mut s, b } = seats(teams);
        for id in &b {
            take(&mut s, *id, holder);
            let c = s.cities.get_mut(id).unwrap();
            (c.resistance, c.population, c.razing) = (0, 1, !c.original_capital);
        }
        let orders = brain(&s, A, AiDifficulty::Hard).orders(&player_view(&s, A));
        let imposes = |o: &Order| matches!(o, Order::ProposeSettlement { impose: true, .. });
        assert!(orders.iter().any(imposes), "{holder:?}: {orders:?}");
        let orders = brain(&s, holder, AiDifficulty::Hard).orders(&player_view(&s, holder));
        let raze =
            |on: bool| move |o: &&Order| matches!(o, Order::Raze { razing, .. } if *razing == on);
        assert_eq!(orders.iter().filter(raze(true)).count(), 0, "{holder:?}");
        assert_eq!(orders.iter().filter(raze(false)).count(), 3, "{holder:?}");
    }
}

#[test]
fn launched_pact_refuses_voluntary_limited_wars_settlement_on_missed_draw_and_keeps_forced_peace() {
    use legatum_core::diplomacy::pact::CoalitionPact;

    let build_state = |with_launched_pact: bool| {
        let World { mut s, .. } = world();
        s.turn = 44;
        // Give B a modest VP lead (+1 VP) so `runaway_read()` exists with low score, allowing us
        // to select a seed where the seeded `runaway_leads` draw misses.
        legatum_core::missions::fixture::score(&mut s, B, 1);
        let d = s.diplomacy.as_mut().unwrap();
        let r01 = d
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)))
            .unwrap();
        r01.state = RelationState::War;
        r01.effective_turn = 40; // war_age = 4 (< 8)
        r01.war_id = Some(1);
        r01.declarers = vec![TeamId(0)];
        // Make Team 0 tired (`weariness = 4*3 + 15*4 = 72 >= TIRED_AT = 60`, `< WEARY = 100`)
        // with no occupied cities and no collapse.
        d.limited.tolls = vec![WarToll {
            a: TeamId(0),
            b: TeamId(1),
            since: 40,
            units_lost: [15, 0],
            cities_destroyed: [0; 2],
            countdown: None,
        }];
        if with_launched_pact {
            d.limited.conquests.push(Conquest {
                team: TeamId(1),
                points: 12,
                turn: 40,
            });
            let r12 = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(1), TeamId(2)))
                .unwrap();
            r12.state = RelationState::War;
            r12.effective_turn = 40;
            r12.war_id = Some(1);
            r12.declarers = vec![TeamId(0), TeamId(2)];
            d.pact = Some(CoalitionPact {
                target: TeamId(1),
                members: [(TeamId(0), 39), (TeamId(2), 39)].into_iter().collect(),
                formed_turn: 39,
                launched: Some(40),
            });
        }
        s
    };

    // Find a deterministic seed where the seeded runaway draw misses on the non-pact control
    // (proved by the tired Hard AI accepting 0-Gold settlement quote and offering voluntary Peace).
    let s_ctrl = build_state(false);
    let v_ctrl = player_view(&s_ctrl, A);
    let missed_draw_seed = (1u64..128)
        .find(|&seed| {
            let mut b = legatum_ai::ScriptedBrain::with_difficulty(
                s_ctrl.player(A).faction,
                seed,
                A,
                AiDifficulty::Hard,
            );
            let quote_ok = b.suggest_deal_gold(&v_ctrl, TeamId(1), TreatyKind::Peace, 0, 500, 500)
                == DealSuggestion::Accepted {
                    gold: 0,
                    affordable: true,
                };
            let offers_settlement = b
                .orders(&v_ctrl)
                .iter()
                .any(|o| matches!(o, Order::ProposeSettlement { to, .. } if *to == TeamId(1)));
            quote_ok && offers_settlement
        })
        .expect("must find a seed where seeded runaway draw misses on control");

    let make_hard = |state: &GameState| {
        legatum_ai::ScriptedBrain::with_difficulty(
            state.player(A).faction,
            missed_draw_seed,
            A,
            AiDifficulty::Hard,
        )
    };

    // With a launched pact targeting Team 1 (war_age = 4 < 8, no collapse) on the exact same
    // missed-draw seed: voluntary settlement offers, quotes, and incoming answers are all refused.
    let s_pact = build_state(true);
    let v_pact = player_view(&s_pact, A);
    let out_orders = make_hard(&s_pact).orders(&v_pact);
    assert!(
        !out_orders.iter().any(|o| matches!(
            o,
            Order::ProposeSettlement { to, .. }
                | Order::ProposeTreaty {
                    to,
                    kind: TreatyKind::Peace,
                    ..
                } if *to == TeamId(1)
        )),
        "launched pact (< 8t) must suppress voluntary Limited Wars settlement offers: {out_orders:?}"
    );
    assert_eq!(
        make_hard(&s_pact).suggest_deal_gold(&v_pact, TeamId(1), TreatyKind::Peace, 0, 999, 999),
        DealSuggestion::Refused { reason: None },
        "launched pact (< 8t) must refuse tired Limited Wars quote even on missed runaway draw"
    );

    // Live incoming no-cost Peace proposal from Team 1 is declined and war continues.
    let (s_sent, _) = resolve_turn(
        &s_pact,
        &[(
            B,
            vec![Order::ProposeSettlement {
                to: TeamId(0),
                cities: Vec::new(),
                impose: false,
                concession: None,
            }],
        )]
        .into(),
    );
    let v_sent = player_view(&s_sent, A);
    let pid = v_sent
        .diplomacy
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1))
        .expect("incoming settlement proposal pending")
        .id;
    let reply_orders = make_hard(&s_sent).orders(&v_sent);
    assert!(
        reply_orders.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: false, .. } if *proposal == pid
        )),
        "launched pact (< 8t) must decline incoming tired settlement on missed runaway draw: {reply_orders:?}"
    );
    let (s_after_reply, _) = resolve_turn(&s_sent, &[(A, reply_orders)].into());
    assert!(
        s_after_reply
            .diplomacy
            .as_ref()
            .unwrap()
            .at_war(TeamId(0), TeamId(1)),
        "war must continue after declining voluntary settlement"
    );

    // Core's forced weariness Peace is completely preserved when the war countdown expires.
    let mut s_forced = s_pact.clone();
    s_forced.diplomacy.as_mut().unwrap().limited.tolls[0].countdown =
        Some(limited_wars::Countdown {
            ends_turn: s_forced.turn,
            tired: TeamId(0),
            held: Vec::new(),
        });
    let v_forced = player_view(&s_forced, A);
    let forced_orders = make_hard(&s_forced).orders(&v_forced);
    let (s_after_forced, _) = resolve_turn(&s_forced, &[(A, forced_orders)].into());
    assert_eq!(
        s_after_forced
            .diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(1))
            .unwrap()
            .state,
        RelationState::Peace,
        "core forced weariness Peace must still take effect when the countdown ends"
    );
}

#[test]
fn launched_pact_uses_team_defenders_across_all_limited_wars_peace_paths() {
    use legatum_core::diplomacy::pact::CoalitionPact;

    let build_team_state = |deals: bool, teammate_defenders: bool| {
        // D (PlayerId(3)) is A's (PlayerId(0)) teammate on TeamId(0); C is on TeamId(2).
        let World { mut s, .. } = seats(&[2, 0]);
        s.setup.deals = deals;
        s.turn = 44;
        for p in &mut s.players {
            p.gold = 500;
        }
        // A's frontier city at (10,19) at 40/200 HP beside B's Horseman at (11,19), plus ten
        // additional B Horsemen elsewhere so ordinary Peace scoring strongly wants Peace.
        let low_city = city(&mut s, A, 10, 19);
        s.cities.get_mut(&low_city).unwrap().hp = 40;
        spawn_unit(&mut s, B, UnitKind::Horseman, at(11, 19));
        for x in 14..=23 {
            spawn_unit(&mut s, B, UnitKind::Horseman, at(x, 7));
        }
        if teammate_defenders {
            for x in 9..=11 {
                spawn_unit(&mut s, D, UnitKind::Spearman, at(x, 20));
            }
        }
        legatum_core::visibility::update_explored(&mut s);

        let d = s.diplomacy.as_mut().unwrap();
        let r01 = d
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)))
            .unwrap();
        r01.state = RelationState::War;
        r01.effective_turn = 40; // war_age = 4 (< 8)
        r01.war_id = Some(1);
        r01.declarers = vec![TeamId(0)];
        let r12 = d
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(1), TeamId(2)))
            .unwrap();
        r12.state = RelationState::War;
        r12.effective_turn = 40;
        r12.war_id = Some(1);
        r12.declarers = vec![TeamId(0), TeamId(2)];
        d.limited.tolls = vec![WarToll {
            a: TeamId(0),
            b: TeamId(1),
            since: 40,
            units_lost: [15, 0],
            cities_destroyed: [0; 2],
            countdown: None,
        }];
        d.limited.conquests.push(Conquest {
            team: TeamId(1),
            points: 12,
            turn: 40,
        });
        d.pact = Some(CoalitionPact {
            target: TeamId(1),
            members: [(TeamId(0), 39), (TeamId(2), 39)].into_iter().collect(),
            formed_turn: 39,
            launched: Some(40),
        });
        s
    };

    for deals in [false, true] {
        // 1. Teammate D's three Spearmen defend A's 40/200 HP city: team is NOT collapsing, so
        //    launched pact (< 8t) refuses outgoing offers, quotes, and live empty settlements.
        let s_def = build_team_state(deals, true);
        let v_def = player_view(&s_def, A);
        let out_def = brain(&s_def, A, AiDifficulty::Hard).orders(&v_def);
        assert!(
            !out_def.iter().any(|o| matches!(
                o,
                Order::ProposeSettlement { to, .. }
                    | Order::ProposeTreaty {
                        to,
                        kind: TreatyKind::Peace,
                        ..
                    } if *to == TeamId(1)
            )),
            "deals={deals}: teammate-defended team must not offer Peace/settlement against launched pact: {out_def:?}"
        );
        assert_eq!(
            brain(&s_def, A, AiDifficulty::Hard).suggest_deal_gold(
                &v_def,
                TeamId(1),
                TreatyKind::Peace,
                0,
                500,
                500
            ),
            DealSuggestion::Refused { reason: None },
            "deals={deals}: teammate-defended team must refuse Peace quote against launched pact"
        );

        let (s_def_t45, _) = resolve_turn(
            &s_def,
            &[(
                B,
                vec![Order::ProposeSettlement {
                    to: TeamId(0),
                    cities: Vec::new(),
                    impose: false,
                    concession: None,
                }],
            )]
            .into(),
        );
        assert_eq!(
            s_def_t45
                .diplomacy
                .as_ref()
                .unwrap()
                .pact
                .as_ref()
                .and_then(|p| p.launched),
            Some(40),
            "deals={deals}: launched pact must remain active on T45"
        );
        let v_def_t45 = player_view(&s_def_t45, A);
        let pid_def = v_def_t45
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1))
            .expect("empty settlement proposal pending on T45")
            .id;
        let reply_def = brain(&s_def_t45, A, AiDifficulty::Hard).orders(&v_def_t45);
        assert!(
            reply_def.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, accept: false, .. } if *proposal == pid_def
            )),
            "deals={deals}: teammate-defended team must decline incoming empty settlement on T45: {reply_def:?}"
        );

        // 2. Undefended control (without D's Spearmen): A's 40/200 HP city is collapsing, so
        //    team collapse lifts the launched-pact veto and A can settle.
        let s_undef = build_team_state(deals, false);
        let v_undef = player_view(&s_undef, A);
        assert!(
            matches!(
                brain(&s_undef, A, AiDifficulty::Hard).suggest_deal_gold(
                    &v_undef,
                    TeamId(1),
                    TreatyKind::Peace,
                    0,
                    500,
                    500
                ),
                DealSuggestion::Accepted { .. }
            ),
            "deals={deals}: undefended collapsing team must be allowed to settle against launched pact"
        );
        let (s_undef_t45, _) = resolve_turn(
            &s_undef,
            &[(
                B,
                vec![Order::ProposeSettlement {
                    to: TeamId(0),
                    cities: Vec::new(),
                    impose: false,
                    concession: None,
                }],
            )]
            .into(),
        );
        let v_undef_t45 = player_view(&s_undef_t45, A);
        let pid_undef = v_undef_t45
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1))
            .expect("undefended empty settlement proposal pending on T45")
            .id;
        let reply_undef = brain(&s_undef_t45, A, AiDifficulty::Hard).orders(&v_undef_t45);
        assert!(
            reply_undef.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid_undef
            )),
            "deals={deals}: undefended collapsing team must accept incoming empty settlement on T45: {reply_undef:?}"
        );
    }
}

/// What the search plays on from says what each War has cost and when it ends, as the view does.
#[test]
fn a_rollout_starts_from_the_wars_as_they_stand() {
    let mut w = world();
    let held = w.b[1];
    take(&mut w.s, held, A);
    let turn = w.s.turn;
    let claims = limited_wars::occupations(&w.s, TeamId(0), TeamId(1));
    assert_eq!(claims.len(), 1);
    let limited = &mut w.s.diplomacy.as_mut().unwrap().limited;
    let toll = &mut limited.tolls[0];
    (toll.since, toll.units_lost, toll.cities_destroyed) = (turn - 10, [3, 14], [1, 0]);
    toll.countdown = Some(limited_wars::Countdown {
        ends_turn: turn,
        tired: TeamId(1),
        held: claims,
    });
    // One conquest is forgotten next turn, the other later.
    let conquest = |turn, points| Conquest {
        team: TeamId(0),
        turn,
        points,
    };
    limited.conquests = vec![
        conquest(turn + 1 - limited_wars::CONQUEST_TURNS, 1),
        conquest(turn - 5, 2),
    ];
    for me in [A, B] {
        let view = player_view(&w.s, me);
        let prior = legatum_ai::search::prior_map(&view, 3);
        let sample = legatum_ai::search::determinize(&view, &prior, 5);
        let sampled = player_view(&sample, me);
        let (real, guess) = (
            view.diplomacy.limited.as_ref().unwrap(),
            sampled.diplomacy.limited.as_ref().unwrap(),
        );
        let (r, g) = (&real.wars[0], &guess.wars[0]);
        assert_eq!((g.mine, g.theirs), (r.mine, r.theirs), "{me:?}");
        assert_eq!(g.ends_turn, Some(turn), "{me:?}");
        assert_eq!(guess.gold_percent, real.gold_percent, "{me:?}");
        assert_eq!(guess.conquests, real.conquests, "{me:?}");
        // The War ends this turn, and the city held since before it was announced is kept.
        let (after, _) = resolve_turn(&sample, &BTreeMap::new());
        assert!(!after.at_war(A, B), "{me:?}");
        let c = &after.cities[&held];
        assert_eq!((c.owner, c.occupied_from), (A, None), "{me:?}");
    }
}

fn rollout(s: &GameState, me: PlayerId) -> GameState {
    let view = player_view(s, me);
    let prior = legatum_ai::search::prior_map(&view, 3);
    legatum_ai::search::determinize(&view, &prior, 5)
}

/// B's capital, held by A since before Peace was announced for the end of this turn.
fn due_today() -> World {
    let mut w = world();
    let capital = w.b[0];
    assert!(w.s.cities[&capital].original_capital);
    take(&mut w.s, capital, A);
    let held = limited_wars::occupations(&w.s, TeamId(0), TeamId(1));
    let toll = &mut w.s.diplomacy.as_mut().unwrap().limited.tolls[0];
    toll.countdown = Some(limited_wars::Countdown {
        ends_turn: w.s.turn,
        tired: TeamId(1),
        held,
    });
    w
}

/// The War's clock waits while a side holds its victory target, in a rollout too.
#[test]
fn a_rollout_waits_for_a_victory_hold_as_the_game_does() {
    let mut w = due_today();
    w.s.vp_holds.insert(TeamId(0), 3);
    for me in [A, B, C] {
        for s in [w.s.clone(), rollout(&w.s, me)] {
            assert_eq!(s.vp_holds, w.s.vp_holds, "{me:?}");
            let (after, _) = resolve_turn(&s, &BTreeMap::new());
            assert!(after.at_war(A, B), "{me:?}");
        }
    }
}

/// Every seat sees whose capital it was, so the Peace that hands it over scores it.
#[test]
fn a_rollout_scores_a_capital_kept_at_peace_from_every_seat() {
    let w = due_today();
    for me in [A, B, C] {
        for s in [w.s.clone(), rollout(&w.s, me)] {
            assert_eq!(s.cities[&w.b[0]].founder, B, "{me:?}");
            if me == C {
                continue; // Not at War with either, it isn't told when their War ends.
            }
            let (after, _) = resolve_turn(&s, &BTreeMap::new());
            let held = legatum_core::scoring::capitals_held(&after, A);
            assert_eq!(held.len(), 1, "{me:?}");
        }
    }
}

/// Which original capitals stand is public, whether or not the seat has seen them.
#[test]
fn a_rollout_knows_which_capitals_stand() {
    use legatum_core::scoring::capital_stands;
    let mut w = world();
    let second = city(&mut w.s, C, 31, 16);
    let capital = |s: &GameState, p| {
        let mut own = s.cities.values().filter(|c| c.founder == p);
        own.find(|c| c.original_capital).unwrap().id
    };
    let (hers, seen) = (capital(&w.s, C), w.s.cities[&second].pos);
    // A has seen C's second city but not its capital.
    let at = w.s.map.index(w.s.cities[&hers].pos).unwrap();
    let mut explored = legatum_core::bitset::BitSet::new(w.s.map.len());
    (0..w.s.map.len())
        .filter(|i| *i != at)
        .for_each(|i| explored.set(i));
    w.s.player_mut(A).explored = explored;
    let view = player_view(&w.s, A);
    assert!(view.cities.iter().any(|c| c.pos == seen));
    assert!(view.cities.iter().all(|c| c.id != hers));
    // B's was razed: another city is its capital now, not its original one.
    w.s.cities.remove(&w.b[0]);
    w.s.cities.get_mut(&w.b[1]).unwrap().is_capital = true;
    let sample = rollout(&w.s, A);
    for p in [A, B, C] {
        assert_eq!(capital_stands(&sample, p), p != B, "{p:?}");
        assert_eq!(capital_stands(&w.s, p), p != B, "{p:?}");
    }
    assert!(!sample.cities[&w.b[1]].original_capital);
}

/// A whole turn in the copy leaves each empire the stock the game does: an occupied city's deposit
/// pays nobody, and once the War ends it pays whoever keeps the city.
#[test]
fn a_rollout_pays_the_deposits_of_settled_cities_as_the_game_does() {
    use legatum_core::SupplyKind::Iron;
    let mut w = due_today();
    // A took one more city after the announcement: it goes home. C's city stays occupied by A.
    let (kept, home) = (w.b[0], w.b[1]);
    take(&mut w.s, home, A);
    let theirs = w.s.cities.values().find(|c| c.owner == C).unwrap().id;
    let wars = &mut w.s.diplomacy.as_mut().unwrap().relations;
    let with_c = wars.iter_mut().find(|r| r.between(TeamId(0), TeamId(2)));
    with_c.unwrap().state = RelationState::War;
    take(&mut w.s, theirs, A);
    for p in [A, B, C] {
        let player = w.s.player_mut(p);
        player.techs.insert(TechId::BronzeWorking);
        player.techs.insert(TechId::IronWorking);
        player.stock = [(Iron, 23)].into();
        player.reserve = [(Iron, 15)].into();
    }
    for id in [kept, home, theirs] {
        let c = w.s.cities.get_mut(&id).unwrap();
        c.resistance = 0;
        let at = c.pos.neighbor(0);
        w.s.map.get_mut(at).unwrap().resource = Some(legatum_core::resources::Resource::Iron);
    }
    let iron = |s: &GameState, p| s.player(p).stock.get(&Iron).copied().unwrap_or(0);
    let (real, _) = resolve_turn(&w.s, &BTreeMap::new());
    let owner = |s: &GameState| [kept, home, theirs].map(|id| s.cities[&id].owner);
    assert_eq!(owner(&real), [A, B, A]);
    assert!(iron(&real, A) > 23 && iron(&real, B) > 23);
    assert_eq!(iron(&real, C), 23);
    for me in [A, B] {
        let copy = rollout(&w.s, me);
        assert_eq!(copy.player(me).stock, w.s.player(me).stock, "{me:?}");
        assert_eq!(copy.player(me).reserve, w.s.player(me).reserve, "{me:?}");
        let (after, _) = resolve_turn(&copy, &BTreeMap::new());
        assert_eq!(owner(&after), owner(&real), "{me:?}");
        // A rival's private stock is unknown; what comes in is not.
        for p in [A, B, C] {
            let gain = iron(&after, p) - iron(&copy, p);
            assert_eq!(gain, iron(&real, p) - 23, "{me:?} {p:?}");
        }
    }
}
