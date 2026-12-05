//! Paired observation of Hard's Scout sentry duty (gene `sentry`) on public seeds (issue #524).
//!
//! Every seat is Hard on the built-in genes; only the measured seat takes the arm's genes.
//! Output only: no planner feedback. One JSON line per game on stdout or in `--out`; a game
//! whose turn resolution panics gets `{"arm", "seed", "panicked": true}` instead.
//!
//! Usage:
//!   scout_sentry --arm LABEL[:gene=v,...] [--arm ...] [--games N] [--seed S]
//!                [--players 6] [--turns T] [--out FILE]

use legatum_ai::{AiParams, Brain, ScriptedBrain};
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, Event, Faction, GameSetup, GameState, Order, PlayerId, UnitId, UnitKind, data,
    scoring,
};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

const CHECKPOINTS: [u32; 5] = [40, 80, 120, 160, 200];
/// A Scout given `SkipUnit` on at least this many consecutive turns is a "parked" Scout.
const PARKED_STREAK: u32 = 10;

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
        games: 32,
        seed: 52401,
        players: 6,
        turns: 0,
        out: None,
    };
    while let Some(flag) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--arm" => a.arms.push(arm(&v())),
            "--games" => a.games = v().parse().expect("--games"),
            "--seed" => a.seed = v().parse().expect("--seed"),
            "--players" => a.players = v().parse().expect("--players"),
            "--turns" => a.turns = v().parse().expect("--turns"),
            "--out" => a.out = Some(v()),
            other => panic!("unknown argument {other}"),
        }
    }
    if a.arms.is_empty() {
        a.arms.push(arm("base"));
    }
    a
}

/// Factions shuffled by the game seed; the measured seat rotates with it.
fn setup(players: usize, game_seed: u64) -> (GameSetup, PlayerId) {
    let mut setup = GameSetup::all_ai(game_seed);
    setup.players.truncate(players);
    let mut pool: Vec<Faction> = Faction::ALL.into_iter().collect();
    let mut rng = Rng::derive(game_seed, &[purpose::SETUP, 0x5A5]);
    for i in (1..pool.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        pool.swap(i, j);
    }
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.faction = pool[i];
        p.difficulty = AiDifficulty::Hard;
        p.is_human = false;
        p.search = false;
    }
    (setup, PlayerId((game_seed % players as u64) as u8))
}

/// Per-game Scout bookkeeping for the measured seat, from its own orders and units.
#[derive(Default)]
struct ScoutLog {
    seen: BTreeSet<UnitId>,
    streak: BTreeMap<UnitId, u32>,
    unit_turns: u32,
    skip_turns: u32,
    parked_turns: u32,
    longest_streak: u32,
}

impl ScoutLog {
    /// `scouts`: the seat's living Scouts this planning turn; `skipped`: those ordered to skip.
    fn record(&mut self, scouts: &BTreeSet<UnitId>, skipped: &BTreeSet<UnitId>) {
        self.streak.retain(|id, _| scouts.contains(id));
        for id in scouts {
            self.seen.insert(*id);
            self.unit_turns += 1;
            let run = self.streak.entry(*id).or_insert(0);
            if skipped.contains(id) {
                *run += 1;
                self.skip_turns += 1;
                // The whole run counts as parked from the turn it reaches the threshold.
                if *run == PARKED_STREAK {
                    self.parked_turns += PARKED_STREAK;
                } else if *run > PARKED_STREAK {
                    self.parked_turns += 1;
                }
                self.longest_streak = self.longest_streak.max(*run);
            } else {
                *run = 0;
            }
        }
    }
}

/// What the seat's own view knows at a checkpoint, with the true counts beside it.
fn knowledge(state: &GameState, seat: PlayerId) -> Value {
    let view = legatum_core::player_view(state, seat);
    let explored = view.tiles.iter().filter(|t| t.explored).count();
    let rivals: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.alive && !p.id.is_barbarian() && p.team != state.player(seat).team)
        .map(|p| p.id)
        .collect();
    let known = |p: PlayerId| view.cities.iter().filter(|c| c.owner == p).count();
    let real = |p: PlayerId| state.cities.values().filter(|c| c.owner == p).count();
    json!({
        "alive": state.player(seat).alive,
        "explored_pct": explored as f64 * 100.0 / view.tiles.len() as f64,
        "rivals": rivals.len(),
        "rivals_with_known_city": rivals.iter().filter(|p| known(**p) > 0).count(),
        "rival_cities_known": rivals.iter().map(|p| known(*p)).sum::<usize>(),
        "rival_cities_real": rivals.iter().map(|p| real(*p)).sum::<usize>(),
        "own_cities": real(seat),
    })
}

/// A drawn game is finished with no winner, and `resolve_turn` returns a finished game
/// unchanged, so the loop must stop on `finished`, not on the winner.
fn still_playing(state: &GameState, max_turns: u32) -> bool {
    !state.finished && state.turn < max_turns
}

fn play(args: &Args, label: &str, params: &AiParams, index: u64) -> Value {
    let game_seed = args.seed + index;
    let (setup, seat) = setup(args.players, game_seed);
    let mut state = legatum_core::new_game(&setup);
    let builtin = AiParams::builtin();
    let mut brains: Vec<Box<dyn Brain>> = setup
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let id = PlayerId(i as u8);
            let seed = Rng::derive(game_seed, &[purpose::AI, id.0 as u64]).next_u64();
            Box::new(ScriptedBrain::with_params(
                p.faction,
                seed,
                id,
                AiDifficulty::Hard,
                if id == seat { params } else { &builtin },
            )) as Box<dyn Brain>
        })
        .collect();
    let max_turns = if args.turns > 0 {
        args.turns
    } else {
        data::DEFAULT_TURN_LIMIT
    };

    let mut scouts = ScoutLog::default();
    let mut first_known: BTreeMap<u8, u32> = BTreeMap::new();
    let mut checkpoints = serde_json::Map::new();
    let (mut lost, mut taken, mut eliminated_turn) = (0u32, 0u32, None);
    while still_playing(&state, max_turns) {
        if CHECKPOINTS.contains(&state.turn) {
            checkpoints.insert(state.turn.to_string(), knowledge(&state, seat));
        }
        let mut all_orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (i, brain) in brains.iter_mut().enumerate() {
            let pid = PlayerId(i as u8);
            if !state.player(pid).alive {
                continue;
            }
            let view = legatum_core::player_view(&state, pid);
            let orders = brain.orders(&view);
            if pid == seat {
                for c in view.cities.iter().filter(|c| c.owner != seat) {
                    first_known.entry(c.owner.0).or_insert(state.turn);
                }
                let mine: BTreeSet<UnitId> = view
                    .units
                    .iter()
                    .filter(|u| u.owner == seat && u.kind == UnitKind::Scout)
                    .map(|u| u.id)
                    .collect();
                let skipped: BTreeSet<UnitId> = orders
                    .iter()
                    .filter_map(|o| match *o {
                        Order::SkipUnit { unit } if mine.contains(&unit) => Some(unit),
                        _ => None,
                    })
                    .collect();
                scouts.record(&mine, &skipped);
            }
            all_orders.insert(pid, orders);
        }
        let (next, events) = legatum_core::resolve_turn(&state, &all_orders);
        for e in &events {
            if let Event::CityCaptured { from, to, .. } = *e {
                lost += u32::from(from == seat);
                taken += u32::from(to == seat);
            }
        }
        if eliminated_turn.is_none() && !next.player(seat).alive {
            eliminated_turn = Some(next.turn);
        }
        state = next;
    }

    let team = state.player(seat).team;
    let total_vp: i64 = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| scoring::team_vp(&state, p.team) as i64)
        .sum();
    let rival_first_known: BTreeMap<String, u32> = first_known
        .iter()
        .filter(|(p, _)| !PlayerId(**p).is_barbarian() && state.player(PlayerId(**p)).team != team)
        .map(|(p, t)| (p.to_string(), *t))
        .collect();
    json!({
        "arm": label,
        "seed": game_seed,
        "seat": seat.0,
        "faction": format!("{:?}", setup.players[seat.0 as usize].faction),
        "end_turn": state.turn,
        "finished": state.finished,
        "drawn": state.finished && state.winner.is_none(),
        "won": state.winner == Some(team),
        "vp": scoring::team_vp(&state, team),
        "total_vp": total_vp,
        "end_cities": state.cities.values().filter(|c| c.owner == seat).count(),
        "cities_lost": lost,
        "cities_taken": taken,
        "eliminated_turn": eliminated_turn,
        "scouts_owned": scouts.seen.len(),
        "scout_turns": scouts.unit_turns,
        "scout_skip_turns": scouts.skip_turns,
        "scout_parked_turns": scouts.parked_turns,
        "longest_skip_streak": scouts.longest_streak,
        "rival_first_known": rival_first_known,
        "checkpoints": checkpoints,
        "state_hash": format!("{:016x}", state.hash()),
    })
}

fn main() {
    let args = parse_args();
    let mut out: Box<dyn Write> = match &args.out {
        Some(path) => Box::new(std::fs::File::create(path).expect("--out")),
        None => Box::new(std::io::stdout()),
    };
    for (label, params) in &args.arms {
        let rows: Vec<Value> = (0..args.games)
            .into_par_iter()
            .map(|i| {
                // A resolver panic is a finding, not a reason to lose the other games: the
                // seed gets a row saying so and its pair is left out of the analysis.
                catch_unwind(AssertUnwindSafe(|| play(&args, label, params, i))).unwrap_or_else(
                    |_| json!({"arm": label, "seed": args.seed + i, "panicked": true}),
                )
            })
            .collect();
        let wins = rows.iter().filter(|r| r["won"] == true).count();
        let panics = rows.iter().filter(|r| r["panicked"] == true).count();
        eprintln!("arm {label}: {wins}/{} wins, {panics} panicked", rows.len());
        for r in rows {
            writeln!(out, "{r}").expect("write");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(xs: &[u32]) -> BTreeSet<UnitId> {
        xs.iter().map(|x| UnitId(*x)).collect()
    }

    #[test]
    fn a_run_counts_as_parked_from_its_first_turn_once_it_reaches_the_threshold() {
        let mut log = ScoutLog::default();
        for _ in 0..PARKED_STREAK - 1 {
            log.record(&ids(&[1]), &ids(&[1]));
        }
        assert_eq!(log.parked_turns, 0, "a shorter run is not parked");
        log.record(&ids(&[1]), &ids(&[1]));
        log.record(&ids(&[1]), &ids(&[1]));
        assert_eq!(log.parked_turns, PARKED_STREAK + 1);
        assert_eq!(log.longest_streak, PARKED_STREAK + 1);
        assert_eq!((log.unit_turns, log.skip_turns), (11, 11));
    }

    #[test]
    fn a_drawn_game_stops_the_loop() {
        let mut state = legatum_core::new_game(&setup(6, 52401).0);
        assert!(still_playing(&state, data::DEFAULT_TURN_LIMIT));
        state.finished = true;
        assert!(state.winner.is_none(), "a draw has no winner");
        let (next, _) = legatum_core::resolve_turn(&state, &BTreeMap::new());
        assert_eq!(next.turn, state.turn, "a finished game never advances");
        assert!(!still_playing(&state, data::DEFAULT_TURN_LIMIT));
    }

    #[test]
    fn a_move_ends_the_run_and_a_vanished_scout_stops_counting() {
        let mut log = ScoutLog::default();
        log.record(&ids(&[1, 2]), &ids(&[1]));
        log.record(&ids(&[1, 2]), &ids(&[]));
        log.record(&ids(&[1, 2]), &ids(&[1]));
        assert_eq!(
            log.longest_streak, 1,
            "the move between two skips ends the run"
        );
        log.record(&ids(&[2]), &ids(&[]));
        log.record(&ids(&[2]), &ids(&[]));
        assert_eq!(log.seen.len(), 2);
        assert_eq!((log.unit_turns, log.skip_turns), (8, 2));
    }

    #[test]
    fn only_the_measured_seat_takes_the_arm_and_the_same_arm_repeats_exactly() {
        let args = Args {
            arms: vec![arm("on"), arm("off:sentry=0")],
            games: 1,
            seed: 52401,
            players: 4,
            turns: 30,
            out: None,
        };
        assert_eq!(args.arms[1].1.decisions.sentry, 0);
        let a = play(&args, "on", &args.arms[0].1, 0);
        let b = play(&args, "on", &args.arms[0].1, 0);
        assert_eq!(a, b);
        assert_eq!(a["end_turn"], 30);
        assert_eq!(a["seat"], 52401 % 4);
        assert!(
            a["scout_turns"].as_u64().unwrap() > 0,
            "every empire starts with a Scout"
        );
    }
}
