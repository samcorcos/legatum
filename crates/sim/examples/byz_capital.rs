//! Paired measurement of Byzantium's capital defence in all-Hard games (Issue #482): whether
//! Constantinople falls, when, what Byzantium keeps near it, and what the empire does meanwhile.
//!
//! Usage:
//!   byz_capital --arm LABEL[:gene=v,...] [--arm ...] [--games N] [--seed S] [--players 6]
//!               [--turns T] [--out FILE]
//!
//! Byzantium sits in the measured seat (`seed mod players`) of every game; the other seats take
//! the rest of the seed's faction shuffle. Only the measured seat takes an arm's genes; every
//! other seat plays the built-in genes. The first `--arm` is the baseline: each later arm's row
//! carries `diverged_turn`, the first turn whose end state differs from the baseline's.
//! `--out` writes one JSON line per game; a game whose turn resolution panics gets
//! `{"arm", "seed", "panicked": true}`.
//!
//! Turn numbers are the turn whose orders were being resolved when the thing happened. All
//! counts read the true state: this is a referee's record, not what any seat could see.

use legatum_ai::{AiParams, Brain, ScriptedBrain};
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, CityId, Event, Faction, GameSetup, GameState, Order, PlayerId, UnitKind, data,
    rules, scoring,
};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

const CHECKPOINTS: [u32; 5] = [50, 100, 150, 200, 250];
/// A hostile army this close to Constantinople counts as near it (the AI's `CAPITAL_REACH`).
const NEAR: i32 = 6;
/// Own military this close to Constantinople counts as its guard.
const GUARD: i32 = 2;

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
        seed: 48201,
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
        a.arms.push(arm("off"));
    }
    a
}

fn setup(args: &Args, game_seed: u64) -> (GameSetup, PlayerId) {
    let mut setup = GameSetup::all_ai(game_seed);
    setup.players.truncate(args.players);
    let mut pool: Vec<Faction> = Faction::ALL.into_iter().collect();
    let mut rng = Rng::derive(game_seed, &[purpose::SETUP, 0x5A5]);
    for i in (1..pool.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        pool.swap(i, j);
    }
    let seat = (game_seed % args.players as u64) as usize;
    let at = pool
        .iter()
        .position(|&f| f == Faction::Byzantium)
        .expect("Byzantium is a faction");
    pool.swap(seat, at);
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.faction = pool[i];
        p.difficulty = AiDifficulty::Hard;
        p.is_human = false;
        p.search = false;
    }
    (setup, PlayerId(seat as u8))
}

fn armed(kind: UnitKind) -> bool {
    rules::is_military(kind) && kind != UnitKind::Scout
}

/// Units of empires at War with `seat` within `NEAR` of the city, and `seat`'s own within `GUARD`.
fn around(state: &GameState, seat: PlayerId, city: CityId) -> (usize, usize) {
    let pos = state.cities[&city].pos;
    let mut hostile = 0;
    let mut guards = 0;
    for u in state.units.values().filter(|u| armed(u.kind)) {
        let d = u.pos.distance(pos);
        if u.owner == seat {
            guards += usize::from(d <= GUARD);
        } else if !u.owner.is_barbarian() && d <= NEAR && state.at_war(seat, u.owner) {
            hostile += 1;
        }
    }
    (hostile, guards)
}

fn holds(state: &GameState, seat: PlayerId, city: CityId) -> bool {
    state.cities.get(&city).is_some_and(|c| c.owner == seat)
}

/// Byzantium's standing in the true state. A dead seat keeps its row with zero counts.
fn standing(state: &GameState, seat: PlayerId, capital: Option<CityId>) -> Value {
    let p = state.player(seat);
    let held = capital.filter(|c| holds(state, seat, *c));
    let (hostile, guards) = held.map_or((0, 0), |c| around(state, seat, c));
    let total_vp: u32 = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| scoring::team_vp(state, p.team))
        .sum();
    json!({
        "alive": p.alive,
        "vp": scoring::team_vp(state, p.team),
        "total_vp": total_vp,
        "cities": state.cities.values().filter(|c| c.owner == seat).count(),
        "founded": state.cities.values().filter(|c| c.founder == seat).count(),
        "army": state.units.values().filter(|u| u.owner == seat && armed(u.kind)).count(),
        "holds_capital": held.is_some(),
        "guards": guards,
        "hostile_near": hostile,
        "walls": held.map_or(0, |c| state.cities[&c].wall_tier()),
        "at_war": state
            .players
            .iter()
            .filter(|o| {
                p.alive && o.alive && !o.id.is_barbarian() && o.id != seat && state.at_war(seat, o.id)
            })
            .count(),
    })
}

struct Game {
    row: Value,
    hashes: Vec<u64>,
}

fn play(args: &Args, params: &AiParams, index: u64) -> Game {
    let game_seed = args.seed + index;
    let (setup, seat) = setup(args, game_seed);
    let mut state = legatum_core::new_game(&setup);
    let master = &args.arms[0].1;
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
                if id == seat { params } else { master },
            )) as Box<dyn Brain>
        })
        .collect();
    let max_turns = if args.turns > 0 {
        args.turns
    } else {
        data::DEFAULT_TURN_LIMIT
    };

    let mut capital: Option<CityId> = None;
    let mut checkpoints = serde_json::Map::new();
    let mut hashes = Vec::new();
    let mut eliminated_turn: Option<u32> = None;
    let mut capital_lost_turn: Option<u32> = None;
    let mut fall: Option<Value> = None;
    let mut walls_built_turn: Option<u32> = None;
    let mut walls_breached_turns: Vec<u32> = Vec::new();
    let mut first_war_turn: Option<u32> = None;
    let mut first_near_turn: Option<u32> = None;
    let mut war_turns = 0u32;
    let mut near_turns = 0u32;
    let mut held_turns = 0u32;
    let mut guard_sum = 0u64;
    let mut near_guard_sum = 0u64;
    let mut cities_lost = 0u32;
    let mut cities_taken = 0u32;

    // A drawn game is finished with no winner; resolving it again never advances the turn.
    while !state.finished && state.turn < max_turns {
        let turn = state.turn;
        if capital.is_none() {
            capital = state
                .cities
                .values()
                .find(|c| c.founder == seat && c.original_capital)
                .map(|c| c.id);
        }
        if CHECKPOINTS.contains(&turn) {
            checkpoints.insert(turn.to_string(), standing(&state, seat, capital));
        }
        if state.player(seat).alive {
            let wars = state.players.iter().any(|o| {
                o.alive && !o.id.is_barbarian() && o.id != seat && state.at_war(seat, o.id)
            });
            if wars {
                war_turns += 1;
                first_war_turn.get_or_insert(turn);
            }
            if let Some(c) = capital.filter(|c| holds(&state, seat, *c)) {
                let (hostile, guards) = around(&state, seat, c);
                held_turns += 1;
                guard_sum += guards as u64;
                if hostile > 0 {
                    near_turns += 1;
                    near_guard_sum += guards as u64;
                    first_near_turn.get_or_insert(turn);
                }
            }
        }
        let mut all_orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (i, brain) in brains.iter_mut().enumerate() {
            let pid = PlayerId(i as u8);
            if state.player(pid).alive {
                let view = legatum_core::player_view(&state, pid);
                all_orders.insert(pid, brain.orders(&view));
            }
        }
        let (next, events) = legatum_core::resolve_turn(&state, &all_orders);
        for e in &events {
            match e {
                Event::CapitalFell {
                    player,
                    captor,
                    cities,
                    ..
                } if *player == seat && fall.is_none() => {
                    fall = Some(json!({
                        "turn": turn,
                        "captor": captor.0,
                        "captor_faction": format!("{:?}", setup.players[captor.0 as usize].faction),
                        "cities": cities.len(),
                    }));
                }
                Event::ProductionCompleted {
                    owner,
                    item:
                        legatum_core::ProductionItem::Building {
                            building: legatum_core::BuildingKind::WallsOfConstantinople,
                        },
                    ..
                } if *owner == seat => {
                    walls_built_turn.get_or_insert(turn);
                }
                Event::WallsBreached { city, .. } if Some(*city) == capital => {
                    walls_breached_turns.push(turn);
                }
                Event::CityCaptured { from, to, .. } => {
                    if *from == seat {
                        cities_lost += 1;
                    } else if *to == seat {
                        cities_taken += 1;
                    }
                }
                _ => {}
            }
        }
        // Captured, razed or otherwise gone: the turn Byzantium stopped holding its first capital.
        if capital_lost_turn.is_none() && capital.is_some_and(|c| !holds(&next, seat, c)) {
            capital_lost_turn = Some(turn);
        }
        if eliminated_turn.is_none() && !next.player(seat).alive {
            eliminated_turn = Some(turn);
        }
        state = next;
        hashes.push(state.hash());
    }

    let row = json!({
        "seed": game_seed,
        "seat": seat.0,
        "factions": setup.players.iter().map(|p| format!("{:?}", p.faction)).collect::<Vec<_>>(),
        "end_turn": state.turn,
        "finished": state.finished,
        "drawn": state.finished && state.winner.is_none(),
        "won": state.winner == Some(state.player(seat).team),
        "eliminated_turn": eliminated_turn,
        "capital_lost_turn": capital_lost_turn,
        "fall": fall,
        "walls_built_turn": walls_built_turn,
        "walls_breached_turns": walls_breached_turns,
        "first_war_turn": first_war_turn,
        "first_near_turn": first_near_turn,
        "war_turns": war_turns,
        "near_turns": near_turns,
        "held_turns": held_turns,
        "guard_sum": guard_sum,
        "near_guard_sum": near_guard_sum,
        "cities_lost": cities_lost,
        "cities_taken": cities_taken,
        "checkpoints": checkpoints,
        "end": standing(&state, seat, capital),
        "state_hash": format!("{:016x}", state.hash()),
    });
    Game { row, hashes }
}

/// The first turn whose end state differs, or `None` when the two games are the same game.
fn diverged_turn(base: &[u64], other: &[u64]) -> Option<u32> {
    let same = base.iter().zip(other).take_while(|(a, b)| a == b).count();
    (same < base.len().max(other.len())).then_some(same as u32 + 1)
}

fn main() {
    let args = parse_args();
    let mut out = args
        .out
        .as_ref()
        .map(|path| std::fs::File::create(path).expect("--out"));
    let mut baseline: Vec<Option<Game>> = Vec::new();
    for (n, (label, params)) in args.arms.iter().enumerate() {
        let played: Vec<Option<Game>> = (0..args.games)
            .into_par_iter()
            .map(|i| catch_unwind(AssertUnwindSafe(|| play(&args, params, i))).ok())
            .collect();
        let mut done = 0;
        let (mut wins, mut lost, mut fell, mut dead, mut diverged) = (0, 0, 0, 0, 0);
        for (i, g) in played.iter().enumerate() {
            let mut row = match g {
                Some(g) => g.row.clone(),
                None => json!({"seed": args.seed + i as u64, "panicked": true}),
            };
            row["arm"] = json!(label);
            if let (Some(g), true) = (g, n > 0) {
                let d = baseline[i]
                    .as_ref()
                    .and_then(|b| diverged_turn(&b.hashes, &g.hashes));
                row["diverged_turn"] = json!(d);
                diverged += usize::from(d.is_some());
            }
            if g.is_some() {
                done += 1;
                wins += usize::from(row["won"] == true);
                lost += usize::from(!row["capital_lost_turn"].is_null());
                fell += usize::from(!row["fall"].is_null());
                dead += usize::from(!row["eliminated_turn"].is_null());
            }
            if let Some(file) = out.as_mut() {
                writeln!(file, "{row}").expect("write");
            }
        }
        println!(
            "ARM {label}: games={done} panicked={} wins={wins} capital_lost={lost} empire_fell={fell} eliminated={dead}{}",
            played.len() - done,
            if n > 0 {
                format!(" diverged_from_baseline={diverged}")
            } else {
                String::new()
            }
        );
        if n == 0 {
            baseline = played;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> Args {
        Args {
            arms: vec![arm("off"), arm("on:byz_capital_existential=1")],
            games: 1,
            seed: 48201,
            players: 4,
            turns: 40,
            out: None,
        }
    }

    #[test]
    fn byzantium_sits_in_the_measured_seat_and_only_once() {
        let a = args();
        for seed in 48201..48241 {
            let (setup, seat) = setup(&a, seed);
            assert_eq!(seat.0 as u64, seed % 4);
            let byz: Vec<usize> = (0..4)
                .filter(|&i| setup.players[i].faction == Faction::Byzantium)
                .collect();
            assert_eq!(byz, vec![seat.0 as usize]);
        }
    }

    #[test]
    fn the_same_arm_repeats_exactly_and_the_row_is_complete() {
        let a = args();
        assert_eq!(a.arms[0].1.decisions.byz_capital_existential, 0);
        assert_eq!(a.arms[1].1.decisions.byz_capital_existential, 1);
        let x = play(&a, &a.arms[1].1, 0);
        let y = play(&a, &a.arms[1].1, 0);
        assert_eq!(x.row, y.row);
        assert_eq!(x.hashes, y.hashes);
        assert_eq!(x.row["end_turn"], 40);
        assert_eq!(
            x.hashes.len(),
            39,
            "one hash per resolved turn, turns 1 to 39"
        );
        assert_eq!(x.row["end"]["holds_capital"], true);
        assert_eq!(x.row["held_turns"], 39);
        assert!(x.row["end"]["cities"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn divergence_is_the_first_differing_turn_including_a_shorter_game() {
        assert_eq!(diverged_turn(&[1, 2, 3], &[1, 2, 3]), None);
        assert_eq!(diverged_turn(&[1, 2, 3], &[1, 9, 3]), Some(2));
        assert_eq!(diverged_turn(&[1, 2, 3], &[1, 2]), Some(3));
        assert_eq!(diverged_turn(&[], &[7]), Some(1));
    }

    #[test]
    fn a_dead_or_capital_less_seat_keeps_a_zeroed_standing() {
        let a = args();
        let (setup, seat) = setup(&a, 48201);
        let mut state = legatum_core::new_game(&setup);
        let before = standing(&state, seat, None);
        assert_eq!(before["alive"], true);
        assert_eq!(before["holds_capital"], false);
        assert_eq!(before["guards"], 0);
        state.player_mut(seat).alive = false;
        state.units.retain(|_, u| u.owner != seat);
        state.cities.retain(|_, c| c.owner != seat);
        let after = standing(&state, seat, None);
        assert_eq!(after["alive"], false);
        assert_eq!(after["army"], 0);
        assert_eq!(after["cities"], 0);
        assert_eq!(after["at_war"], 0);
    }
}
