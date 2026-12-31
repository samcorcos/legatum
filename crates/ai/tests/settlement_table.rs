//! Limited wars: the Table Test, as a table (issue 4124). Each row is a staged War; each
//! answer is one a good player in that seat would give, and the others would find fair.
mod common;

use common::{at, brain, found_city_at};
use legatum_ai::Brain;
use legatum_core::diplomacy::{RelationState, pair};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::limited_wars::{self, Conquest, Countdown, WarToll};
use legatum_core::rules::battle::capture_city;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);

/// A holds the first `lost` of B's three towns and capital. Armies are counted in Horsemen.
#[derive(Clone, Copy, Debug)]
struct War {
    lost: usize,
    turns: u32,
    a: usize,
    b: usize,
    /// C's, next door to both.
    c: usize,
    /// Cities A already conquered elsewhere.
    points: i32,
}

struct World {
    s: GameState,
    /// B's towns, then its capital.
    b: Vec<CityId>,
}

fn stage(w: War) -> World {
    let mut setup = GameSetup::all_ai(11);
    (setup.width, setup.height, setup.barbarians) = (40, 24, false);
    setup.rule_experiments.start_met = true;
    setup.players.truncate(3);
    let factions = [Faction::Rome, Faction::Germany, Faction::Athens];
    for (p, f) in setup.players.iter_mut().zip(factions) {
        p.faction = f;
    }
    let mut s = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
    s.turn = 60;
    let mut city = |owner, x, y| {
        let id = found_city_at(&mut s, owner, at(x, y));
        s.cities.get_mut(&id).unwrap().population = 6;
        id
    };
    city(A, 6, 6);
    city(A, 6, 12);
    let capital = city(B, 20, 6);
    let mut b = [(14, 6), (14, 11), (14, 16)]
        .map(|(x, y)| city(B, x, y))
        .to_vec();
    b.push(capital);
    city(C, 12, 21);
    city(C, 22, 20);
    for p in &mut s.players {
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
    }
    let d = s.diplomacy.as_mut().unwrap();
    let teams = pair(TeamId(0), TeamId(1));
    let war = d.relations.iter_mut().find(|r| (r.a, r.b) == teams);
    war.unwrap().state = RelationState::War;
    d.limited.tolls.push(WarToll {
        a: teams.0,
        b: teams.1,
        since: 60 - w.turns,
        units_lost: [0; 2],
        cities_destroyed: [0; 2],
        countdown: None,
    });
    if w.points > 0 {
        d.limited
            .conquests
            .push(Conquest::plain(teams.0, 58, 400 * w.points));
    }
    for c in &b[..w.lost] {
        capture_city(&mut s, *c, A, &mut Vec::new());
    }
    // Armies stand apart, behind their own lines.
    for (owner, n, x) in [(A, w.a, 1), (B, w.b, 26), (C, w.c, 34)] {
        for i in 0..n {
            spawn_unit(
                &mut s,
                owner,
                UnitKind::Horseman,
                at(x + (i / 20) as i32, 2 + (i % 20) as i32),
            );
        }
    }
    World { s, b }
}

fn signs(w: &World, who: PlayerId, from: PlayerId, cities: &[CityId]) -> bool {
    let answers = [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard].map(|level| {
        let (s, offer) =
            limited_wars::draft_offer(&w.s, from, w.s.team_of(who), cities, None).unwrap();
        brain(&s, who, level)
            .would_settle(&player_view(&s, who), &offer)
            .unwrap()
    });
    assert_eq!(answers, [answers[2]; 3], "every level answers alike");
    answers[2]
}

/// What `who` sends the other: "imposes 2", "offers 3" (the cities A keeps) or "nothing".
fn sends(w: &World, who: PlayerId) -> String {
    sends_at(w, who, AiDifficulty::Hard)
}

fn sends_at(w: &World, who: PlayerId, level: AiDifficulty) -> String {
    let orders = brain(&w.s, who, level).orders(&player_view(&w.s, who));
    let sent = orders.into_iter().find_map(|o| match o {
        Order::ProposeSettlement { cities, impose, .. } => Some(format!(
            "{} {}",
            if impose { "imposes" } else { "offers" },
            cities.len()
        )),
        _ => None,
    });
    sent.unwrap_or("nothing".into())
}

/// Whether B signs away all `lost` cities, then all but one; whether A signs for all, all but one,
/// and none; what A sends.
fn answers(war: War) -> String {
    let w = stage(war);
    let held = &w.b[..war.lost];
    let yes = |who, from, keeps: &[&[CityId]]| -> String {
        let said = keeps
            .iter()
            .map(|k| if signs(&w, who, from, k) { "yes" } else { "no" });
        said.collect::<Vec<_>>().join(" ")
    };
    let (b, a) = (
        yes(B, A, &[held, &held[1..]]),
        yes(A, B, &[held, &held[1..], &[]]),
    );
    format!("{b} | {a} | {}", sends(&w, A))
}

fn check(rows: &[(War, &str)]) {
    let wrong: Vec<String> = rows
        .iter()
        .map(|(w, want)| (w, want, answers(*w)))
        .filter(|(_, want, got)| *want != got)
        .map(|(w, want, got)| format!("{w:?}\n  want {want}\n  got  {got}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const FRESH: u32 = 4;
const TIRED: u32 = 22;

fn war(lost: usize, turns: u32, b: usize, c: usize, points: i32) -> War {
    War {
        lost,
        turns,
        a: 10,
        b,
        c,
        points,
    }
}

/// The beaten side: it signs when it can't win its cities back in time, and holds out when it can.
#[test]
fn a_loser_signs_when_beaten_and_holds_out_when_it_can_win_back() {
    check(&[
        (war(1, FRESH, 2, 2, 0), "yes yes | yes no no | nothing"),
        (war(1, FRESH, 12, 2, 0), "no yes | yes no no | nothing"),
        (war(1, TIRED, 12, 2, 0), "yes yes | yes no no | offers 1"),
        (war(2, FRESH, 2, 2, 0), "yes yes | yes no no | offers 2"),
        // As strong as A it hopes for one city, three times as strong for all.
        (war(2, FRESH, 12, 2, 0), "no yes | yes no no | nothing"),
        (war(2, FRESH, 36, 2, 0), "no no | yes no no | nothing"),
        (war(3, FRESH, 36, 2, 0), "no no | yes no no | nothing"),
        (war(3, TIRED, 36, 2, 0), "yes yes | yes no no | offers 3"),
        // It never signs itself away: that wins nothing. A has no need of a signature now.
        (war(4, FRESH, 2, 2, 0), "no yes | no no no | imposes 4"),
        (war(4, TIRED, 36, 2, 0), "no yes | no no no | imposes 4"),
    ]);
}

/// The winner: the same War beside neighbours with a fifth, three fifths and 1.6 times its army.
#[test]
fn a_winner_takes_more_beside_weak_neighbours_and_less_beside_strong_ones() {
    check(&[
        (war(3, FRESH, 2, 2, 0), "yes yes | yes no no | offers 3"),
        (war(3, FRESH, 2, 6, 0), "yes yes | yes yes no | offers 2"),
        (war(3, FRESH, 2, 16, 0), "yes yes | yes yes yes | offers 2"),
        // Its capital alone is two conquests.
        (war(4, FRESH, 2, 2, 0), "no yes | no no no | imposes 4"),
        (war(4, FRESH, 2, 6, 0), "no yes | no no no | imposes 1"),
        (war(4, FRESH, 2, 16, 0), "no yes | no no no | imposes 1"),
        // With two conquests behind it, the next one is over the line.
        (war(2, FRESH, 2, 2, 2), "yes yes | yes no no | offers 2"),
        (war(3, FRESH, 2, 6, 2), "yes yes | yes yes yes | offers 0"),
        (war(2, FRESH, 2, 16, 2), "yes yes | yes yes yes | offers 0"),
        (war(4, FRESH, 2, 2, 2), "no yes | no no no | imposes 4"),
        (war(4, FRESH, 2, 6, 2), "no yes | no no no | imposes 1"),
        (war(4, FRESH, 2, 16, 2), "no yes | no no no | imposes 0"),
    ]);
}

/// The game ends this turn if A holds C's original capital and keeps B's.
fn last_capitals(w: War) -> World {
    let mut world = stage(w);
    let s = &mut world.s;
    s.fought = s.teams().into_iter().collect();
    let c = (s.cities.values()).find(|c| c.original_capital && c.owner == C);
    let id = c.expect("C's capital").id;
    let c = s.cities.get_mut(&id).unwrap();
    (c.owner, c.is_capital) = (A, false);
    // All of B's cities fell after the announcement, so the deadline gives none of them to A.
    let limited = &mut s.diplomacy.as_mut().unwrap().limited;
    limited.tolls[0].countdown = Some(Countdown {
        ends_turn: 60,
        tired: TeamId(1),
        held: Vec::new(),
    });
    world
}

/// No neighbours are left to fear once the game is won.
#[test]
fn a_winner_imposes_the_peace_that_wins_the_game() {
    // Easy forgets some orders on purpose (`difficulty::order_lapses`).
    for level in [AiDifficulty::Normal, AiDifficulty::Hard] {
        let w = last_capitals(war(4, TIRED, 2, 16, 2));
        let orders = brain(&w.s, A, level).orders(&player_view(&w.s, A));
        let imposed: Vec<Order> = orders
            .into_iter()
            .filter(|o| matches!(o, Order::ProposeSettlement { impose: true, .. }))
            .collect();
        let [Order::ProposeSettlement { cities, .. }] = &imposed[..] else {
            panic!("{level:?} imposes once: {imposed:?}");
        };
        assert!(
            cities.contains(&w.b[3]),
            "{level:?} keeps Berlin: {cities:?}"
        );
        let (after, _) = resolve_turn(&w.s, &[(A, imposed)].into());
        assert_eq!((after.finished, after.winner), (true, Some(TeamId(0))));
    }
}

/// The last capital wins nothing for a team that has never fought, and both sides know it.
#[test]
fn a_last_capital_is_no_win_for_a_team_that_never_fought() {
    for fought in [true, false] {
        let mut w = last_capitals(war(4, TIRED, 2, 16, 2));
        if !fought {
            w.s.fought.remove(&TeamId(0));
        }
        let orders = brain(&w.s, A, AiDifficulty::Hard).orders(&player_view(&w.s, A));
        let keeps_berlin = orders.iter().any(|o| {
            matches!(o, Order::ProposeSettlement { cities, impose: true, .. } if cities.contains(&w.b[3]))
        });
        assert_eq!(keeps_berlin, fought, "A, fought: {fought}");
        // With no deadline yet, B gives up its capital to get a town back unless that ends the game.
        let mut w = last_capitals(war(1, FRESH, 2, 2, 0));
        capture_city(&mut w.s, w.b[3], A, &mut Vec::new());
        w.s.diplomacy.as_mut().unwrap().limited.tolls[0].countdown = None;
        if !fought {
            w.s.fought.remove(&TeamId(0));
        }
        assert_eq!(signs(&w, B, A, &w.b[3..]), !fought, "B, fought: {fought}");
    }
}

/// Points forgotten by the time an offer can be signed don't count against it, on either side.
#[test]
fn an_offer_counts_the_conquests_still_remembered_when_it_takes_effect() {
    // Turn 41's are gone for a signature now, 42's for one next turn, 43's for neither.
    for (turn, then, sent) in [
        (41, (0, 0), "offers 2"),
        (42, (800, 0), "offers 2"),
        (43, (800, 800), "offers 0"),
    ] {
        let mut w = stage(war(2, FRESH, 2, 16, 2));
        w.s.diplomacy.as_mut().unwrap().limited.conquests[0].turn = turn;
        let view = player_view(&w.s, A);
        let conquests = &view.diplomacy.limited.as_ref().unwrap().conquests;
        let points = (conquests.first()).map_or((0, 0), |c| (c.at_signing, c.at_answer));
        assert_eq!(points, then, "turn {turn}");
        assert_eq!(sends(&w, A), sent, "turn {turn}");
    }
    // A Peace that comes unsigned has its own turn: 43's are gone by then, 44's are not.
    for (turn, sent, left) in [
        (42, "offers 2", 800),
        (43, "nothing", 800),
        (44, "offers 0", 1600),
    ] {
        let mut w = stage(war(2, 23, 2, 16, 2));
        w.s.diplomacy.as_mut().unwrap().limited.conquests[0].turn = turn;
        for c in &w.b[..2] {
            let pos = w.s.cities[c].pos;
            spawn_unit(&mut w.s, A, UnitKind::Spearman, pos);
        }
        let view = player_view(&w.s, A);
        let limited = view.diplomacy.limited.as_ref().unwrap();
        let front = &limited.wars[0];
        assert_eq!((front.ends_turn, front.due_turn), (None, Some(62)));
        assert_eq!(front.at_deadline, Some([left - 800, 0]), "turn {turn}");
        assert_eq!(sends(&w, A), sent, "turn {turn}");
        // Nobody signs: A keeps both.
        let mut s = w.s;
        while s.turn < 63 {
            s = resolve_turn(&s, &[].into()).0;
        }
        for c in &w.b[..2] {
            assert_eq!((s.cities[c].owner, s.cities[c].occupied_from), (A, None));
        }
        // The two towns count for what its position now makes of them.
        let conquests = &s.diplomacy.as_ref().unwrap().limited.conquests;
        let kept = conquests.last().unwrap();
        assert_eq!((kept.cities, kept.points), (800, 8 * kept.weight));
        let points = limited_wars::conquest_points(&s, TeamId(0));
        assert_eq!(points, left - 800 + kept.points);
    }
    // The other side's too: B, with A's town in hand, takes a Peace that returns it only while its
    // own old conquests would still be remembered.
    for (turn, sent) in [(42, "offers 1"), (43, "offers 0")] {
        let mut w = stage(war(0, TIRED, 10, 16, 0));
        w.s.diplomacy.as_mut().unwrap().limited.conquests =
            vec![Conquest::plain(TeamId(1), turn, 800)];
        let town = (w.s.cities.values()).find(|c| c.owner == A && !c.original_capital);
        let town = town.unwrap().id;
        capture_city(&mut w.s, town, B, &mut Vec::new());
        // Hard makes no Peace with a runaway, so ask Normal.
        assert_eq!(sends_at(&w, A, AiDifficulty::Normal), sent, "turn {turn}");
    }
}
