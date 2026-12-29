//! Limited wars (Beta): what the AI offers, signs and does about a conqueror.
mod common;

use common::{at, brain, found_city_at};
use legatum_ai::{Brain, DealSuggestion};
use legatum_core::diplomacy::{RelationState, TreatyKind, pair};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::limited_wars::{self, Conquest, WarToll};
use legatum_core::rules::battle::capture_city;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::*;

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

fn world(limited: bool) -> World {
    world_with(limited, false)
}

/// `allied`: C is on B's team.
fn world_with(limited: bool, allied: bool) -> World {
    seats(limited, if allied { &[1] } else { &[2] })
}

/// `teams`: the seat whose team C, then D (a city beside C's), plays on.
fn seats(limited: bool, teams: &[usize]) -> World {
    let mut setup = GameSetup::all_ai(11);
    setup.width = 36;
    setup.height = 24;
    setup.barbarians = false;
    setup.rule_experiments.limited_wars = limited;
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
    if limited {
        d.limited.tolls.push(WarToll {
            a: teams.0,
            b: teams.1,
            since: 30,
            units_lost: [0, 5],
            cities_destroyed: [0; 2],
            countdown: None,
        });
    }
    World { s, b }
}

fn take(s: &mut GameState, city: CityId, by: PlayerId) {
    capture_city(s, city, by, &mut Vec::new());
    let pos = s.cities[&city].pos;
    if s.units_at(pos).next().is_none() {
        spawn_unit(s, by, UnitKind::Spearman, pos);
    }
}

fn signs(s: &GameState, who: PlayerId, from: PlayerId, cities: &[CityId]) -> Option<bool> {
    let (s, offer) = limited_wars::draft_offer(s, from, s.team_of(who), cities)?;
    brain(&s, who, AiDifficulty::Hard).would_settle(&player_view(&s, who), &offer)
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
    let World { mut s, b } = world(true);
    take(&mut s, b[1], A);
    take(&mut s, b[2], A);
    assert_eq!(signs(&s, B, A, &[b[1], b[2]]), Some(true));
    assert_eq!(signs(&s, B, A, &[b[1]]), Some(true));
    assert_eq!(signs(&s, B, A, &[]), Some(true));
}

#[test]
fn a_loser_refuses_a_city_nobody_took_unless_its_own_come_home() {
    let World { mut s, b } = world(true);
    take(&mut s, b[1], A);
    assert_eq!(signs(&s, B, A, &[b[1], b[3]]), Some(false));
}

#[test]
fn a_winner_does_not_hand_everything_back() {
    let World { mut s, b } = world(true);
    take(&mut s, b[1], A);
    take(&mut s, b[2], A);
    assert_eq!(signs(&s, A, B, &[]), Some(false));
    assert_eq!(signs(&s, A, B, &[b[1], b[2]]), Some(true));
}

#[test]
fn a_tired_war_draws_an_offer_the_other_side_signs() {
    let World { mut s, b } = world(true);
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
    let World { mut s, b } = world(true);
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
                points: 1,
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
fn without_the_beta_no_settlement_is_offered() {
    let World { mut s, b } = world(false);
    take(&mut s, b[1], A);
    assert_eq!(offered(&s, A), None);
    assert_eq!(offered(&s, B), None);
}

#[test]
fn nobody_signs_its_last_city_away_when_waiting_saves_one() {
    let World { mut s, b } = world(true);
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
    let World { mut s, .. } = world(true);
    s.diplomacy.as_mut().unwrap().limited.tolls[0].since = 15;
    let (s, mut offer) = limited_wars::draft_offer(&s, A, TeamId(1), &[]).unwrap();
    let hard =
        |offer: &_| brain(&s, B, AiDifficulty::Hard).would_settle(&player_view(&s, B), offer);
    assert_eq!(hard(&offer), Some(true), "a tired side signs a plain Peace");
    offer.food_per_turn = -4;
    assert_eq!(hard(&offer), None, "the ordinary deal scoring answers it");
}

/// A holds `held` of B's cities when Peace is announced, then offers to keep `cities`; `s` is B's
/// turn to answer, with the offer open.
fn last_turns(held: usize, taken_later: bool, cities: impl Fn(&[CityId]) -> Vec<CityId>) -> World {
    let World { mut s, b } = world(true);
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
        let World { mut s, b } = world(true);
        take(&mut s, b[0], A);
        s.diplomacy.as_mut().unwrap().limited.tolls[0].since = since;
        let (s, _) = resolve_turn(&s, &Default::default());
        // Berlin for Munich: near the War's end the open offer alone brings Berlin home.
        let quoted = signs(&s, B, A, &[b[3]]);
        let offer = Order::ProposeSettlement {
            to: TeamId(1),
            cities: vec![b[3]],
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
        let World { mut s, b } = world(true);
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

/// Whether A, one point short of uniting its neighbours with Berlin, offers to keep `city`.
fn volunteers(s: &GameState, city: CityId) -> bool {
    let mut s = s.clone();
    let turn = s.turn;
    let (team, points) = (TeamId(0), 1);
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
    // C, a third team, keeps its capital.
    let World { mut s, b } = world(true);
    take(&mut s, b[0], A);
    assert!(!volunteers(&s, b[0]));

    // C is B's teammate: its capital stands for both.
    let World { mut s, b } = world_with(true, true);
    take(&mut s, b[0], A);
    assert!(!volunteers(&s, b[0]));

    // B holds C's capital by law beside its own: losing one leaves it Berlin.
    let World { mut s, .. } = world(true);
    let athens = s.cities.values().find(|c| c.founder == C).unwrap().id;
    city(&mut s, C, 31, 16);
    s.cities.get_mut(&athens).unwrap().owner = B;
    take(&mut s, athens, A);
    assert!(!volunteers(&s, athens));

    // Berlin is the last capital but A's own: taking it wins.
    let World { mut s, b } = world(true);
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
        let World { mut s, .. } = world(true);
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
        let World { mut s, b } = world(true);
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
        let World { mut s, b } = world_with(true, allied);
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
        let World { mut s, b } = world(true);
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
        let World { mut s, b } = seats(true, &[2, 1]);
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

        let World { mut s, b } = seats(true, &[2, 1]);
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
