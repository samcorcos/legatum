//! VP hold ladder: what happens to a victory hold when Hard AI genes change?
//!
//! vp_hold_ladder --arm LABEL[:gene=v,gene=v...] [--arm ...] [--games N] [--seed S]
//!                [--players 6] [--turns T] [--scope all|seat] [--out FILE]
//!
//! Every arm plays the same seeds. Game `i` uses seed `S + i`: factions are a seeded draw from
//! every faction (the same draw as `rush_ladder`), every empire is Hard. With `--scope all`
//! (default) every seat plays the arm's genes; with `--scope seat` only seat `seed % players`
//! does and the rest play the built-in Hard AI.
//!
//! One JSON line per game and arm (appended to `--out` when given; games already there are
//! skipped). `holds` lists every victory hold in order (`VictoryHoldStarted`): the holder, the
//! turn it started, how it ended (`won`, `broken` or `open` at the turn cap) and what the other
//! empires did while it ran. These are omniscient post-game counts, never brain inputs.
//! Definitions: docs/sim-results/ai-quality/vp-hold-contain-coalition/README.md.

use legatum_ai::{AiParams, Brain, ScriptedBrain};
use legatum_core::diplomacy::allied_teams;
use legatum_core::rng::{Rng, purpose};
use legatum_core::{AiDifficulty, Event, Faction, GameSetup, GameState, PlayerId, TeamId, scoring};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

struct Args {
    arms: Vec<(String, AiParams)>,
    games: u64,
    seed: u64,
    players: usize,
    turns: u32,
    all: bool,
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
    let mut a = Args {
        arms: Vec::new(),
        games: 8,
        seed: 1,
        players: 6,
        turns: 700,
        all: true,
        out: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| panic!("{flag}: missing value"));
        match flag.as_str() {
            "--arm" => a.arms.push(arm(&v())),
            "--games" => a.games = v().parse().expect("--games"),
            "--seed" => a.seed = v().parse().expect("--seed"),
            "--players" => a.players = v().parse().expect("--players"),
            "--turns" => a.turns = v().parse().expect("--turns"),
            "--scope" => {
                a.all = match v().as_str() {
                    "all" => true,
                    "seat" => false,
                    other => panic!("--scope {other}: want all or seat"),
                }
            }
            "--out" => a.out = Some(v()),
            other => panic!("unknown argument {other}"),
        }
    }
    assert!(!a.arms.is_empty(), "at least one --arm");
    a
}

fn setup(args: &Args, game_seed: u64) -> GameSetup {
    let mut setup = GameSetup::all_ai(game_seed);
    setup.players.truncate(args.players);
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
    setup
}

fn living_teams(state: &GameState) -> BTreeSet<TeamId> {
    state
        .players
        .iter()
        .filter(|p| p.alive && !p.id.is_barbarian())
        .map(|p| p.team)
        .collect()
}

/// Living rival teams at War with `holder`.
fn enemies(state: &GameState, holder: TeamId) -> BTreeSet<TeamId> {
    living_teams(state)
        .into_iter()
        .filter(|t| *t != holder && state.teams_at_war(*t, holder))
        .collect()
}

/// Alliances between two living teams, neither of them `holder`.
fn rival_alliances(state: &GameState, holder: TeamId) -> BTreeSet<(TeamId, TeamId)> {
    let teams = living_teams(state);
    let mut out = BTreeSet::new();
    for a in &teams {
        for b in allied_teams(state, *a) {
            if *a < b && *a != holder && b != holder && teams.contains(&b) {
                out.insert((*a, b));
            }
        }
    }
    out
}

fn cities_of_team(state: &GameState, team: TeamId) -> usize {
    state
        .cities
        .values()
        .filter(|c| state.team_of(c.owner) == team)
        .count()
}

/// One victory hold, from `VictoryHoldStarted` to its end.
struct Hold {
    team: TeamId,
    start: u32,
    vp: u32,
    target: u32,
    rivals: usize,
    enemies_start: BTreeSet<TeamId>,
    enemies_ever: BTreeSet<TeamId>,
    /// Rival teams that declared or joined a war on the holder while the hold ran.
    new_enemies: BTreeSet<TeamId>,
    alliances_start: BTreeSet<(TeamId, TeamId)>,
    alliances_ever: BTreeSet<(TeamId, TeamId)>,
    /// Sum over the hold's turns of living rival teams at War with the holder.
    enemy_turns: u32,
    cities_start: usize,
    cities_lost: u32,
    end: Option<(u32, &'static str, u32)>,
}

impl Hold {
    fn json(&self) -> Value {
        let (end_turn, outcome, turns_held) = self.end.unwrap_or((0, "open", 0));
        json!({
            "team": self.team.0,
            "start": self.start,
            "vp": self.vp,
            "target": self.target,
            "rivals": self.rivals,
            "enemies_start": self.enemies_start.len(),
            "enemies_ever": self.enemies_ever.len(),
            "new_enemies": self.new_enemies.len(),
            "rival_alliances_start": self.alliances_start.len(),
            "rival_alliances_new": self.alliances_ever.difference(&self.alliances_start).count(),
            "enemy_turns": self.enemy_turns,
            "cities_start": self.cities_start,
            "cities_lost": self.cities_lost,
            "outcome": outcome,
            "end_turn": end_turn,
            "turns_held": turns_held,
        })
    }
}

fn play(args: &Args, params: &AiParams, index: u64) -> Value {
    let game_seed = args.seed + index;
    let setup = setup(args, game_seed);
    let seat = PlayerId((game_seed % args.players as u64) as u8);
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
                if args.all || id == seat {
                    params
                } else {
                    &master
                },
            ));
            brain
        })
        .collect();
    let mut holds: Vec<Hold> = Vec::new();
    // The state hash at the end of the turn the first hold started: equal across arms when the
    // genes under test act only during a rival's hold.
    let mut first_hold_hash = None::<String>;
    while !state.finished && state.turn <= args.turns {
        let orders: BTreeMap<_, _> = state
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| {
                let view = legatum_core::player_view(&state, p.id);
                (p.id, brains[p.id.0 as usize].orders(&view))
            })
            .collect();
        let turn = state.turn;
        let (next, events) = legatum_core::resolve_turn(&state, &orders);
        let before = state;
        state = next;
        for h in holds.iter_mut().filter(|h| h.end.is_none()) {
            let now = enemies(&before, h.team);
            h.enemy_turns += now.len() as u32;
            h.enemies_ever.extend(now);
            h.alliances_ever.extend(rival_alliances(&before, h.team));
        }
        for event in &events {
            match event {
                Event::VictoryHoldStarted {
                    team, vp, target, ..
                } => {
                    let enemies_start = enemies(&state, *team);
                    let alliances_start = rival_alliances(&state, *team);
                    holds.push(Hold {
                        team: *team,
                        start: turn,
                        vp: *vp,
                        target: *target,
                        rivals: living_teams(&state).len().saturating_sub(1),
                        enemies_ever: enemies_start.clone(),
                        enemies_start,
                        new_enemies: BTreeSet::new(),
                        alliances_ever: alliances_start.clone(),
                        alliances_start,
                        enemy_turns: 0,
                        cities_start: cities_of_team(&state, *team),
                        cities_lost: 0,
                        end: None,
                    });
                    first_hold_hash.get_or_insert_with(|| state.hash().to_string());
                }
                Event::VictoryHoldBroken {
                    team, turns_held, ..
                } => {
                    if let Some(h) = holds
                        .iter_mut()
                        .rev()
                        .find(|h| h.team == *team && h.end.is_none())
                    {
                        h.end = Some((turn, "broken", *turns_held));
                    }
                }
                Event::GameWon { team, .. } => {
                    if let Some(h) = holds
                        .iter_mut()
                        .rev()
                        .find(|h| h.team == *team && h.end.is_none())
                    {
                        h.end = Some((turn, "won", turn.saturating_sub(h.start)));
                    }
                }
                Event::WarDeclared { relation } | Event::WarJoined { relation, .. } => {
                    for h in holds
                        .iter_mut()
                        .filter(|h| h.end.is_none() && h.start < turn)
                    {
                        if relation.a == h.team || relation.b == h.team {
                            let other = if relation.a == h.team {
                                relation.b
                            } else {
                                relation.a
                            };
                            if relation.declarers.contains(&other)
                                || matches!(event, Event::WarJoined { .. })
                            {
                                h.new_enemies.insert(other);
                            }
                        }
                    }
                }
                Event::CityCaptured { from, to, .. } => {
                    let (from, to) = (before.team_of(*from), before.team_of(*to));
                    for h in holds
                        .iter_mut()
                        .filter(|h| h.end.is_none() && h.start < turn)
                    {
                        if from == h.team && to != h.team {
                            h.cities_lost += 1;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let vp: Vec<u32> = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| scoring::vp_total(&state, p.id))
        .collect();
    let total: u32 = vp.iter().sum();
    let winner = state.winner.filter(|_| state.finished);
    json!({
        "seed": game_seed,
        "scope": if args.all { "all" } else { "seat" },
        "seat": seat.0,
        "factions": setup.players.iter().map(|p| format!("{:?}", p.faction)).collect::<Vec<_>>(),
        "teams": state.players.iter().filter(|p| !p.id.is_barbarian()).map(|p| p.team.0).collect::<Vec<_>>(),
        "finished": state.finished,
        "end_turn": state.turn,
        "winner_team": winner.map(|t| t.0),
        "seat_won": winner == Some(state.player(seat).team),
        "seat_alive": state.player(seat).alive,
        "seat_vp_share": if total > 0 { vp[seat.0 as usize] as f64 / total as f64 } else { 0.0 },
        "vp": vp,
        "alive": state.players.iter().filter(|p| !p.id.is_barbarian()).map(|p| p.alive).collect::<Vec<_>>(),
        "first_hold_hash": first_hold_hash,
        "holds": holds.iter().map(Hold::json).collect::<Vec<_>>(),
    })
}

fn main() {
    let args = parse_args();
    let done: BTreeSet<(String, u64)> = args
        .out
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|text| {
            text.lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .filter_map(|g| Some((g["arm"].as_str()?.to_string(), g["seed"].as_u64()?)))
                .collect()
        })
        .unwrap_or_default();
    let out: std::sync::Mutex<Box<dyn Write + Send>> = std::sync::Mutex::new(match &args.out {
        Some(path) => Box::new(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .expect("open --out"),
        ),
        None => Box::new(std::io::stdout()),
    });
    let jobs: Vec<(usize, u64)> = (0..args.games)
        .flat_map(|i| (0..args.arms.len()).map(move |a| (a, i)))
        .filter(|&(a, i)| !done.contains(&(args.arms[a].0.clone(), args.seed + i)))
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
        let first: Vec<&Value> = games
            .iter()
            .filter_map(|g| g["holds"].as_array()?.first())
            .collect();
        let broken = first.iter().filter(|h| h["outcome"] == "broken").count();
        eprintln!(
            "{label}: n={} finished {} with a hold {} first hold broken {}",
            games.len(),
            games
                .iter()
                .filter(|g| g["finished"] == json!(true))
                .count(),
            first.len(),
            broken,
        );
    }
}
