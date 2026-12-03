//! Science containment: what does the opt-in gene `science_containment` (#599) change when one
//! Hard empire plays it in a game that has Athens as a rival?
//!
//! science_containment --arm LABEL[:gene=v,...] [--arm ...] [--games N] [--seed S] [--players 6]
//!                     [--turns T] [--out FILE]
//!
//! Every arm plays the same seeds. Game `i` uses seed `S + i`. The observed seat is
//! `seed % players` and only that seat plays the arm's genes; every other seat plays the built-in
//! Hard AI. One rival seat (a seeded draw) is Athens; the other seats, the observed one included,
//! are a seeded draw from every other faction, so Sparta is a rival in some games and not others.
//!
//! One JSON line per game and arm. All fields are read from the full game state and the resolved
//! events after the brains have chosen their orders; nothing here is a brain input.
//!
//! - `science_at`, `cities_at`: every seat's Science per turn and city count at the start of
//!   turns 60, 100 and 150 (absent when the game ended earlier; 0 for a dead empire).
//! - `wars`: `[turn, kind, other seat, fronts]` for each change in the seat's wars. `kind` is
//!   `declared` (the seat's team is a declarer, mutual declarations included), `declared_on`,
//!   `joined` (an Alliance carried the seat in), `joined_against` or `peace`. `fronts` is the
//!   number of rival teams with a living empire at War with the seat at the start of that turn.
//! - `front_turns`: turns the living seat started on 0, 1, 2 and 3 or more fronts.
//! - `athens_war_turns`: turns the living seat started at War with a living Athens.
//! - `founded`, `lost`, `captured`: the turn of each city the seat founded, each capture of a
//!   city from the seat, and `[turn, previous owner's seat]` for each city the seat captured.
//!   A city that changes hands twice is two captures.
//!
//! Method and results: docs/sim-results/ai-quality/science-containment/README.md.

use legatum_ai::{AiParams, Brain, ScriptedBrain};
use legatum_core::economy::player_income;
use legatum_core::rng::{Rng, purpose};
use legatum_core::{AiDifficulty, Event, Faction, GameSetup, GameState, PlayerId, TeamId, scoring};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;

const CHECKPOINTS: [u32; 3] = [60, 100, 150];

struct Args {
    arms: Vec<(String, AiParams)>,
    games: u64,
    seed: u64,
    players: usize,
    turns: u32,
    out: Option<String>,
}

fn arm(spec: &str) -> (String, AiParams) {
    let (label, genes) = spec.split_once(':').unwrap_or((spec, ""));
    let mut value = serde_json::to_value(AiParams::builtin()).expect("params json");
    for kv in genes.split(',').filter(|s| !s.is_empty()) {
        let (k, v) = kv
            .split_once('=')
            .unwrap_or_else(|| panic!("gene {kv}: want name=value"));
        let decisions = value["decisions"]
            .as_object_mut()
            .expect("decisions object");
        assert!(decisions.contains_key(k), "unknown gene {k}");
        decisions.insert(
            k.into(),
            json!(v.parse::<i64>().expect("integer gene value")),
        );
    }
    let mut p: AiParams = serde_json::from_value(value).expect("params");
    p.name = label.into();
    p.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
    (label.into(), p)
}

fn parse_args() -> Args {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        arms: Vec::new(),
        games: 64,
        seed: 1,
        players: 6,
        turns: 700,
        out: None,
    };
    while let Some(flag) = it.next() {
        let mut value = || it.next().unwrap_or_else(|| panic!("{flag} takes a value"));
        match flag.as_str() {
            "--arm" => a.arms.push(arm(&value())),
            "--games" => a.games = value().parse().expect("--games"),
            "--seed" => a.seed = value().parse().expect("--seed"),
            "--players" => a.players = value().parse().expect("--players"),
            "--turns" => a.turns = value().parse().expect("--turns"),
            "--out" => a.out = Some(value()),
            other => panic!("unknown argument {other}"),
        }
    }
    assert!(!a.arms.is_empty(), "at least one --arm");
    assert!((3..=8).contains(&a.players), "--players 3..=8");
    a
}

/// The lobby for a seed: the observed seat, Athens's seat (always a rival) and every faction.
fn setup(game_seed: u64, players: usize) -> (GameSetup, usize, usize) {
    let mut setup = GameSetup::all_ai(game_seed);
    setup.players.truncate(players);
    let seat = (game_seed % players as u64) as usize;
    let mut pool: Vec<Faction> = Faction::ALL
        .into_iter()
        .filter(|f| *f != Faction::Athens)
        .collect();
    let mut rng = Rng::derive(game_seed, &[purpose::SETUP, 0x599]);
    for i in (1..pool.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        pool.swap(i, j);
    }
    let athens = (seat + 1 + rng.range(0, players as i64 - 2) as usize) % players;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.faction = if i == athens {
            Faction::Athens
        } else {
            pool[i]
        };
        p.difficulty = AiDifficulty::Hard;
        p.is_human = false;
        p.search = false;
    }
    (setup, seat, athens)
}

/// How a war event between teams `a` and `b` reads for `me`, or `None` when `me` is not in it.
/// `joiner` is the team an Alliance carried in (`Event::WarJoined`), absent for a declaration.
fn war_kind(
    a: TeamId,
    b: TeamId,
    declarers: &[TeamId],
    joiner: Option<TeamId>,
    me: TeamId,
) -> Option<(&'static str, TeamId)> {
    let other = if a == me {
        b
    } else if b == me {
        a
    } else {
        return None;
    };
    Some((
        match joiner {
            Some(team) if team == me => "joined",
            Some(_) => "joined_against",
            None if declarers.contains(&me) => "declared",
            None => "declared_on",
        },
        other,
    ))
}

/// Rival teams with a living empire at War with `seat`.
fn fronts(state: &GameState, seat: PlayerId) -> usize {
    let mine = state.team_of(seat);
    let mut teams: Vec<TeamId> = state
        .players
        .iter()
        .filter(|p| p.alive && !p.id.is_barbarian() && p.team != mine)
        .filter(|p| state.teams_at_war(p.team, mine))
        .map(|p| p.team)
        .collect();
    teams.sort_unstable();
    teams.dedup();
    teams.len()
}

fn seat_of(state: &GameState, team: TeamId) -> Option<u8> {
    state
        .players
        .iter()
        .find(|p| p.team == team && !p.id.is_barbarian())
        .map(|p| p.id.0)
}

fn play(args: &Args, params: &AiParams, index: u64) -> Value {
    let game_seed = args.seed + index;
    let (setup, seat_index, athens_index) = setup(game_seed, args.players);
    let seat = PlayerId(seat_index as u8);
    let athens = PlayerId(athens_index as u8);
    let mut state = legatum_core::new_game(&setup);
    let master = AiParams::builtin();
    let mut brains: Vec<Box<dyn Brain>> = setup
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let id = PlayerId(i as u8);
            let brain: Box<dyn Brain> = Box::new(ScriptedBrain::with_params(
                p.faction,
                legatum_wasm::session::brain_seed(game_seed, id),
                id,
                AiDifficulty::Hard,
                if id == seat { params } else { &master },
            ));
            brain
        })
        .collect();
    let my_team = state.player(seat).team;
    let athens_team = state.player(athens).team;
    let mut science_at = BTreeMap::new();
    let mut cities_at = BTreeMap::new();
    let mut wars: Vec<Value> = Vec::new();
    let mut front_turns = [0u32; 4];
    let mut athens_war_turns = 0u32;
    let (mut founded, mut lost) = (Vec::<u32>::new(), Vec::<u32>::new());
    let mut captured: Vec<(u32, u8)> = Vec::new();
    while !state.finished && state.turn <= args.turns {
        let turn = state.turn;
        if CHECKPOINTS.contains(&turn) {
            let per_seat = |f: &dyn Fn(PlayerId) -> i64| -> Vec<i64> {
                (0..args.players)
                    .map(|i| {
                        let id = PlayerId(i as u8);
                        if state.player(id).alive { f(id) } else { 0 }
                    })
                    .collect()
            };
            science_at.insert(
                turn,
                per_seat(&|id| i64::from(player_income(&state, id).science.total)),
            );
            cities_at.insert(turn, per_seat(&|id| state.cities_of(id).count() as i64));
        }
        let now = fronts(&state, seat);
        if state.player(seat).alive {
            front_turns[now.min(3)] += 1;
            if state.player(athens).alive && state.teams_at_war(my_team, athens_team) {
                athens_war_turns += 1;
            }
        }
        let orders: BTreeMap<_, _> = state
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| {
                let view = legatum_core::player_view(&state, p.id);
                (p.id, brains[p.id.0 as usize].orders(&view))
            })
            .collect();
        let (next, events) = legatum_core::resolve_turn(&state, &orders);
        for event in &events {
            let (relation, joiner, peace) = match event {
                Event::WarDeclared { relation } => (relation, None, false),
                Event::WarJoined { relation, team, .. } => (relation, Some(*team), false),
                Event::PeaceEstablished { relation } => (relation, None, true),
                Event::CityFounded { owner, .. } if *owner == seat => {
                    founded.push(turn);
                    continue;
                }
                Event::CityCaptured { from, to, .. } => {
                    if *from == seat {
                        lost.push(turn);
                    }
                    if *to == seat {
                        captured.push((turn, from.0));
                    }
                    continue;
                }
                _ => continue,
            };
            if let Some((kind, other)) =
                war_kind(relation.a, relation.b, &relation.declarers, joiner, my_team)
            {
                let kind = if peace { "peace" } else { kind };
                wars.push(json!([turn, kind, seat_of(&state, other), now]));
            }
        }
        state = next;
    }
    let total_vp: i64 = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| scoring::vp_total(&state, p.id) as i64)
        .sum();
    let my_vp = scoring::vp_total(&state, seat) as i64;
    json!({
        "seed": game_seed,
        "seat": seat_index,
        "athens_seat": athens_index,
        "factions": setup.players.iter().map(|p| format!("{:?}", p.faction)).collect::<Vec<_>>(),
        "finished": state.finished,
        "end_turn": state.turn,
        "winners": state.players.iter().filter(|p| state.finished && Some(p.team) == state.winner).map(|p| p.id.0).collect::<Vec<_>>(),
        "won": state.finished && state.winner == Some(my_team),
        "alive": state.player(seat).alive,
        "vp": my_vp,
        "vp_share": if total_vp > 0 { my_vp as f64 / total_vp as f64 } else { 0.0 },
        "cities_end": state.cities_of(seat).count(),
        "athens_alive": state.player(athens).alive,
        "athens_vp": scoring::vp_total(&state, athens),
        "athens_cities_end": state.cities_of(athens).count(),
        "science_at": science_at,
        "cities_at": cities_at,
        "wars": wars,
        "front_turns": front_turns,
        "athens_war_turns": athens_war_turns,
        "founded": founded,
        "lost": lost,
        "captured": captured,
    })
}

fn main() {
    let args = parse_args();
    if let Some(path) = &args.out {
        assert!(
            !std::path::Path::new(path).exists(),
            "{path} exists: write each run to a new file"
        );
    }
    let out: std::sync::Mutex<Box<dyn Write + Send>> = std::sync::Mutex::new(match &args.out {
        Some(path) => Box::new(std::fs::File::create(path).expect("create --out")),
        None => Box::new(std::io::stdout()),
    });
    let jobs: Vec<(usize, u64)> = (0..args.arms.len())
        .flat_map(|a| (0..args.games).map(move |i| (a, i)))
        .collect();
    let rows: Vec<(usize, Value)> = jobs
        .par_iter()
        .map(|&(a, i)| {
            let mut row = play(&args, &args.arms[a].1, i);
            row["arm"] = json!(args.arms[a].0);
            let mut out = out.lock().expect("output lock");
            writeln!(out, "{row}").expect("write");
            out.flush().expect("flush");
            (a, row)
        })
        .collect();
    for (a, (label, _)) in args.arms.iter().enumerate() {
        let games: Vec<&Value> = rows.iter().filter(|r| r.0 == a).map(|r| &r.1).collect();
        let n = games.len().max(1) as f64;
        let declared: usize = games
            .iter()
            .map(|g| {
                let wars = g["wars"].as_array().expect("wars");
                wars.iter().filter(|w| w[1] == json!("declared")).count()
            })
            .sum();
        eprintln!(
            "{label}: n={} win {:.1}% vp_share {:.3} wars declared {:.2}",
            games.len(),
            100.0 * games.iter().filter(|g| g["won"] == json!(true)).count() as f64 / n,
            games
                .iter()
                .map(|g| g["vp_share"].as_f64().unwrap_or(0.0))
                .sum::<f64>()
                / n,
            declared as f64 / n,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn athens_is_always_a_rival_and_the_lobby_is_a_function_of_the_seed() {
        for seed in 0..400u64 {
            let (lobby, seat, athens) = setup(seed, 6);
            assert_ne!(seat, athens, "seed {seed}");
            assert_eq!(seat, (seed % 6) as usize);
            let factions: Vec<Faction> = lobby.players.iter().map(|p| p.faction).collect();
            assert_eq!(factions.len(), 6);
            assert_eq!(factions[athens], Faction::Athens);
            let mut unique = factions.clone();
            unique.sort_by_key(|f| format!("{f:?}"));
            unique.dedup();
            assert_eq!(unique.len(), 6, "seed {seed}: a faction repeats");
            let (again, ..) = setup(seed, 6);
            let same: Vec<Faction> = again.players.iter().map(|p| p.faction).collect();
            assert_eq!(factions, same);
        }
    }

    #[test]
    fn athens_takes_every_rival_seat_over_many_seeds() {
        let mut offsets = [0u32; 6];
        for seed in 0..600u64 {
            let (_, seat, athens) = setup(seed, 6);
            offsets[(athens + 6 - seat) % 6] += 1;
        }
        assert_eq!(offsets[0], 0);
        assert!(offsets[1..].iter().all(|n| *n > 60), "{offsets:?}");
    }

    #[test]
    fn war_events_are_named_from_the_seat_side() {
        let (me, a, b) = (TeamId(0), TeamId(1), TeamId(2));
        assert_eq!(war_kind(me, a, &[me], None, me), Some(("declared", a)));
        assert_eq!(war_kind(a, me, &[me], None, me), Some(("declared", a)));
        assert_eq!(war_kind(a, me, &[a], None, me), Some(("declared_on", a)));
        // A mutual declaration has both teams as declarers: the seat chose it too.
        assert_eq!(war_kind(me, a, &[a, me], None, me), Some(("declared", a)));
        assert_eq!(war_kind(me, b, &[a], Some(me), me), Some(("joined", b)));
        assert_eq!(
            war_kind(b, me, &[a], Some(b), me),
            Some(("joined_against", b))
        );
        assert_eq!(war_kind(a, b, &[a], None, me), None);
    }

    #[test]
    fn a_short_game_reports_checkpoints_and_consistent_front_turns() {
        let args = Args {
            arms: Vec::new(),
            games: 1,
            seed: 7,
            players: 6,
            turns: 61,
            out: None,
        };
        let row = play(&args, &AiParams::builtin(), 0);
        assert_eq!(row["seed"], 7);
        assert_eq!(
            row["factions"][row["athens_seat"].as_u64().unwrap() as usize],
            "Athens"
        );
        assert_eq!(row["science_at"]["60"].as_array().unwrap().len(), 6);
        assert!(row["science_at"].get("100").is_none());
        let turns: u64 = row["front_turns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap())
            .sum();
        assert!(turns <= 61);
        if row["alive"] == json!(true) {
            assert_eq!(turns, row["end_turn"].as_u64().unwrap() - 1);
        }
        assert_eq!(
            row,
            play(&args, &AiParams::builtin(), 0),
            "same seed, same row"
        );
    }
}
