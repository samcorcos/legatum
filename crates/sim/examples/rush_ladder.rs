//! Rush ladder: does a Hard AI change help one empire survive an early conqueror?
//!
//! rush_ladder --arm LABEL[:gene=v,gene=v...] [--arm ...] [--games N] [--seed S] [--mode duel|rush]
//!             [--players 6] [--turns T] [--war-turn W] [--storm K] [--out FILE]
//!             [--decision-trace DIR --trace-window START:END] [--assembly-trace 1]
//!
//! Every arm plays the same seeds. Game `i` uses seed `S + i`: factions are a seeded draw from every
//! faction, the observed seat is `seed % players`, and only that seat plays the arm's genes (every
//! other seat plays the built-in Hard AI), so arms are paired game for game ("one new AI against
//! five baseline AIs, rotated seats").
//!
//! - `duel`: an ordinary Hard game; the seat's result (win, VP share, survival, cities) is the score.
//! - `rush`: the rival whose capital starts nearest the seat also plays the scripted rusher
//!   (`legatum_wasm::rusher`): it declares war on the seat from turn W and storms its nearest city
//!   once K units stand within two tiles. The score is how often the seat keeps its capital and
//!   its cities, and whether other empires join the war on the rusher.
//!   `--rusher N` makes seat N the rusher instead; with `--tape`, `--observe N` watches seat N
//!   instead of the recorded human (the recorded-rush gate: the human's seat rushes the AI seat
//!   it took in the recording, from the recorded war turn; `tools/ai-quality/rush_replays.py`).
//!
//! Prints one JSON line per game and arm (to `--out` when given) and a summary per arm on stderr.
//! `late_city_assaults` records planning-view warning and subsequent city losses; definitions
//! and paired-analysis limits: docs/sim-results/ai-quality/visible-assaults/README.md.
//! `--report-from N` sets the first turn whose assaults are reported (default 120).
//! `wars` records the seat's fronts (living rival teams at War with it) at the start of each
//! turn and every war and Peace that began for it (`rush_ladder/wars.rs`).
//! `--assembly-trace 1` adds `assembly_capture` to each row: how far every seat's waiting
//! operations got towards the safe target capture of gene `operation_assembly_capture`, and
//! every empire's faction and final cities, VP and survival, and the captures and final owner of
//! every city a waiting operation found at 0 HP (docs/sim-results/ai-quality/operation-assembly-capture/).
//! Decision traces are optional separate JSONL files (inclusive window) with the measured
//! planning view/orders and separately labeled omniscient post-hoc events. Use fresh output
//! and trace paths: resumed result rows are skipped, not replayed to create missing traces.

use legatum_ai::{AiParams, Brain, ScriptedBrain, assembly_trace};
use legatum_core::rng::{Rng, purpose};
use legatum_core::rules::is_military;
use legatum_core::{AiDifficulty, Event, Faction, GameSetup, PlayerId, UnitKind, scoring};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;

#[path = "rush_ladder/decision_trace.rs"]
mod decision_trace;
#[path = "rush_ladder/visibility.rs"]
mod visibility;
#[path = "rush_ladder/wars.rs"]
mod wars;

const ARMY_AT: [u32; 7] = [10, 20, 30, 40, 50, 60, 75];

struct Args {
    arms: Vec<(String, AiParams)>,
    /// Per arm: rule experiments (`x.name=value` in `--arm`), applied from the handover turn
    /// (or from turn 1 without one). Rules, not genes: every seat plays under them.
    exps: Vec<serde_json::Map<String, Value>>,
    games: u64,
    seed: u64,
    players: usize,
    turns: u32,
    rush: bool,
    war_turn: u32,
    storm: u32,
    out: Option<String>,
    /// Every seat plays the arm's genes (for genes that change how neighbours react).
    all: bool,
    /// Add `assembly_capture` to each row: every seat's waiting-operation funnel
    /// (`legatum_ai::assembly_trace`) and the final cities and VP of every empire.
    assembly_trace: bool,
    /// Play on a recorded game's map and lobby: the human seat becomes Hard and is observed;
    /// `--games` salts the AI brain seeds.
    tape: Option<legatum_core::GameSetup>,
    /// With `--tape`: replay the recorded orders (the human's and the AIs') for every turn
    /// before this one, then let the brains play on. Measures how the AI handles a real
    /// runaway position. The brains still see every replayed turn, so their memory of it holds.
    handover: u32,
    /// First turn whose city assaults `late_city_assaults` reports (default 120).
    report_from: u32,
    recorded: Vec<legatum_wasm::tape::TapeTurn>,
    /// With `--tape`: observe this seat instead of the recorded human's.
    observe: Option<usize>,
    /// With `--mode rush`: this seat is the rusher instead of the nearest rival.
    rusher: Option<usize>,
    decision_trace: Option<decision_trace::Config>,
}

fn arm(spec: &str) -> (String, AiParams, serde_json::Map<String, Value>) {
    let (label, genes) = spec.split_once(':').unwrap_or((spec, ""));
    let mut p = AiParams::builtin();
    let mut exps = serde_json::Map::new();
    for kv in genes.split(',').filter(|s| !s.is_empty()) {
        let (k, v) = kv
            .split_once('=')
            .unwrap_or_else(|| panic!("gene {kv}: want name=value"));
        if let Some(name) = k.strip_prefix("x.") {
            let parsed: Value = serde_json::from_str(v).unwrap_or(json!(v));
            exps.insert(
                name.into(),
                if v == "1" && name_is_flag(name) {
                    json!(true)
                } else {
                    parsed
                },
            );
            continue;
        }
        let parsed = v.parse::<i32>().expect("integer gene value");
        assert!(p.set_decision_override(k, parsed), "unknown gene {k}");
    }
    p.name = label.into();
    p.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
    experiments(&exps);
    (label.into(), p, exps)
}

/// A boolean experiment (as opposed to a number): `x.city_research=1` means true.
/// True when the experiment field takes a boolean: `x.flag=1` then means `true`, while numeric
/// fields such as `city_upkeep_free` keep the number (defaults skip every field when serialized,
/// so probe by deserializing a `true`).
fn name_is_flag(name: &str) -> bool {
    serde_json::from_value::<legatum_core::experiments::RuleExperiments>(json!({ name: true }))
        .is_ok()
}

fn experiments(
    exps: &serde_json::Map<String, Value>,
) -> legatum_core::experiments::RuleExperiments {
    serde_json::from_value(Value::Object(exps.clone()))
        .unwrap_or_else(|e| panic!("rule experiments {exps:?}: {e}"))
}

fn parse_args() -> Args {
    let mut it = std::env::args().skip(1);
    let (mut trace_directory, mut trace_window) = (None, None);
    let mut a = Args {
        arms: Vec::new(),
        exps: Vec::new(),
        games: 64,
        seed: 1,
        players: 6,
        turns: 0,
        rush: false,
        war_turn: 12,
        storm: 3,
        out: None,
        all: false,
        assembly_trace: false,
        tape: None,
        handover: 0,
        report_from: 120,
        recorded: Vec::new(),
        observe: None,
        rusher: None,
        decision_trace: None,
    };
    while let Some(flag) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--arm" => {
                let (label, params, exps) = arm(&v());
                a.arms.push((label, params));
                a.exps.push(exps);
            }
            "--games" => a.games = v().parse().expect("--games"),
            "--seed" => a.seed = v().parse().expect("--seed"),
            "--players" => a.players = v().parse().expect("--players"),
            "--turns" => a.turns = v().parse().expect("--turns"),
            "--mode" => a.rush = v() == "rush",
            "--war-turn" => a.war_turn = v().parse().expect("--war-turn"),
            "--storm" => a.storm = v().parse().expect("--storm"),
            "--out" => a.out = Some(v()),
            "--decision-trace" => trace_directory = Some(v()),
            "--trace-window" => trace_window = Some(v()),
            "--all" => a.all = v() == "1",
            "--assembly-trace" => a.assembly_trace = v() == "1",
            "--handover" => a.handover = v().parse().expect("--handover"),
            "--observe" => a.observe = Some(v().parse().expect("--observe")),
            "--rusher" => a.rusher = Some(v().parse().expect("--rusher")),
            "--report-from" => a.report_from = v().parse().expect("--report-from"),
            "--tape" => {
                let text = std::fs::read_to_string(v()).expect("read --tape");
                let tape = legatum_wasm::tape::Tape::from_json(&text).expect("tape");
                a.tape = Some(tape.setup);
                a.recorded = tape.turns;
            }
            other => panic!("unknown argument {other}"),
        }
    }
    if a.arms.is_empty() {
        let (label, params, exps) = arm("base");
        a.arms.push((label, params));
        a.exps.push(exps);
    }
    a.decision_trace = match (trace_directory, trace_window) {
        (Some(directory), Some(window)) => Some(decision_trace::Config::new(directory, &window)),
        (None, None) => None,
        _ => panic!("--decision-trace DIR and --trace-window START:END require each other"),
    };
    assert!((3..=8).contains(&a.players));
    a
}

fn setup(args: &Args, game_seed: u64) -> (GameSetup, usize) {
    if let Some(recorded) = &args.tape {
        let mut setup = recorded.clone();
        let seat = args
            .observe
            .unwrap_or_else(|| setup.players.iter().position(|p| p.is_human).unwrap_or(0));
        for p in setup.players.iter_mut() {
            p.difficulty = AiDifficulty::Hard;
            p.is_human = false;
            p.search = false;
        }
        return (setup, seat);
    }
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
    (setup, (game_seed % args.players as u64) as usize)
}

/// The arm's experiments over the game's own: fields the arm set win.
fn merge(
    game: legatum_core::experiments::RuleExperiments,
    arm: &legatum_core::experiments::RuleExperiments,
) -> legatum_core::experiments::RuleExperiments {
    let mut g = serde_json::to_value(game).expect("experiments json");
    let a = serde_json::to_value(*arm).expect("experiments json");
    let d =
        serde_json::to_value(legatum_core::experiments::RuleExperiments::default()).expect("json");
    if let (Some(g), Some(a)) = (g.as_object_mut(), a.as_object()) {
        for (k, v) in a {
            if d.get(k) != Some(v) {
                g.insert(k.clone(), v.clone());
            }
        }
    }
    serde_json::from_value(g).expect("experiments")
}

fn army(state: &legatum_core::GameState, p: PlayerId) -> usize {
    state
        .units_of(p)
        .filter(|u| is_military(u.kind) && u.kind != UnitKind::Scout)
        .count()
}

fn play(
    args: &Args,
    params: &AiParams,
    exps: &legatum_core::experiments::RuleExperiments,
    index: u64,
    arm_index: usize,
) -> Value {
    let game_seed = args.seed + index;
    if args.assembly_trace {
        assembly_trace::enable();
    }
    let mut decision_log = args
        .decision_trace
        .as_ref()
        .map(|c| c.open(arm_index, game_seed));
    let (setup, seat_index) = setup(args, game_seed);
    let seat = PlayerId(seat_index as u8);
    let mut state = legatum_core::new_game(&setup);
    let reseed = args.tape.is_some() && index > 0;
    if reseed && args.handover == 0 {
        // Same map and lobby, fresh dice per salt (as `hill_suite` does).
        state.dice_seed = Some(setup.seed ^ index.wrapping_mul(0xD1CE_0000_9E37_79B9));
    }
    let mut mismatches = 0u32;
    if args.handover == 0 {
        state.setup.rule_experiments = merge(state.setup.rule_experiments, exps);
    }
    let master = AiParams::builtin();
    let mut brains: Vec<Box<dyn Brain>> = setup
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let id = PlayerId(i as u8);
            let seed = if args.tape.is_some() {
                legatum_wasm::session::brain_seed(setup.seed, id)
                    ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            } else {
                legatum_wasm::session::brain_seed(game_seed, id)
            };
            let brain: Box<dyn Brain> = Box::new(ScriptedBrain::with_params(
                p.faction,
                seed,
                id,
                AiDifficulty::Hard,
                if id == seat || args.all {
                    params
                } else {
                    &master
                },
            ));
            brain
        })
        .collect();
    // The rusher: the rival whose capital starts nearest the seat.
    let home = state
        .capital_of(seat)
        .map(|c| c.pos)
        .or_else(|| state.units_of(seat).next().map(|u| u.pos));
    let rusher = if args.rush {
        let near = args
            .rusher
            .or_else(|| {
                (0..setup.players.len())
                    .filter(|&i| i != seat_index)
                    .min_by_key(|&i| {
                        let p = PlayerId(i as u8);
                        let pos = state
                            .capital_of(p)
                            .map(|c| c.pos)
                            .or_else(|| state.units_of(p).next().map(|u| u.pos));
                        match (home, pos) {
                            (Some(a), Some(b)) => a.distance(b),
                            _ => i32::MAX,
                        }
                    })
            })
            .expect("a rival");
        Some(legatum_wasm::rusher::Rusher {
            player: PlayerId(near as u8),
            wars: vec![legatum_wasm::rusher::RusherWar {
                against: seat,
                turn: args.war_turn,
            }],
            storm: args.storm,
            target: Some(seat),
        })
    } else {
        None
    };
    let my_team = state.player(seat).team;
    let mut army_at = BTreeMap::new();
    let mut cities_at = BTreeMap::new();
    let (mut lost, mut captured) = (0u32, 0u32);
    let (mut capital_lost, mut first_lost) = (None::<u32>, None::<u32>);
    let mut first_war_on_me = None::<u32>;
    // Wars declared on the rusher by empires other than the seat, and when.
    let mut joined: BTreeMap<u8, u32> = BTreeMap::new();
    let mut rusher_captures = 0u32;
    // Every capture of an original capital from its holder: (captor seat, turn).
    let mut capital_takes: Vec<(u8, u32)> = Vec::new();
    // With `--assembly-trace`: every city capture as (turn, city, from, to).
    let mut city_captures: Vec<(u32, u32, u8, u8)> = Vec::new();
    // After a handover: how the rivals fight the seat (attacks each way, city hits, losses,
    // rival units pressing the seat's cities, army sizes every 10 turns).
    let mut front: BTreeMap<&str, i64> = BTreeMap::new();
    let mut armies: Vec<(u32, usize, usize)> = Vec::new();
    let limit = if args.turns > 0 { args.turns } else { 700 };
    let mut my_capital = None;
    let trace = std::env::var("RL_TRACE").is_ok();
    let mut builds: Vec<String> = Vec::new();
    let mut last_item: BTreeMap<legatum_core::CityId, String> = BTreeMap::new();
    let mut visibility = visibility::Visibility::default();
    let mut wars = wars::Wars::default();
    // Early-rush diagnostics: when the seat died and to whom, when it first had Walls, and the
    // rush-capable rivals in the game (by faction).
    let mut eliminated: Option<(u32, Option<u8>)> = None;
    let mut first_walls = None::<u32>;
    let mut last_taker = None::<u8>;
    let rush_rivals: Vec<String> = setup
        .players
        .iter()
        .enumerate()
        .filter(|(i, p)| *i != seat_index && legatum_ai::opponents::rush_capable(p.faction))
        .map(|(i, p)| {
            let d = state
                .capital_of(PlayerId(i as u8))
                .zip(state.capital_of(seat))
                .map_or(-1, |(a, b)| a.pos.distance(b.pos));
            format!("{:?}@{d}", p.faction)
        })
        .collect();
    while !state.finished && state.turn <= limit {
        if first_walls.is_none() && state.cities_of(seat).any(|c| c.walls_level > 0) {
            first_walls = Some(state.turn);
        }
        if eliminated.is_none() && !state.player(seat).alive {
            eliminated = Some((state.turn, last_taker));
        }
        if my_capital.is_none() {
            my_capital = state.capital_of(seat).map(|c| c.id);
        }
        if let Some(id) = my_capital
            && capital_lost.is_none()
            && state.cities.get(&id).is_none_or(|c| c.owner != seat)
        {
            capital_lost = Some(state.turn);
        }
        if ARMY_AT.contains(&state.turn) {
            army_at.insert(state.turn, army(&state, seat));
            cities_at.insert(state.turn, state.cities_of(seat).count());
        }
        if state.turn == 100 {
            cities_at.insert(100, state.cities_of(seat).count());
        }
        if trace && state.turn <= 60 {
            for c in state.cities_of(seat) {
                let item = format!("{:?}", c.producing);
                if last_item.get(&c.id) != Some(&item) {
                    builds.push(format!(
                        "T{} {}: {}",
                        state.turn,
                        c.name,
                        item.replace("Some(", "").replace(")", "")
                    ));
                    last_item.insert(c.id, item);
                }
            }
        }
        let tracing = args
            .decision_trace
            .as_ref()
            .is_some_and(|c| c.contains(state.turn));
        let mut planning_view = None;
        let mut brain_orders = None;
        let mut orders: BTreeMap<_, _> = state
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| {
                let view = legatum_core::player_view(&state, p.id);
                if p.id == seat {
                    visibility.observe(&view);
                }
                let chosen = brains[p.id.0 as usize].orders(&view);
                if tracing && p.id == seat {
                    planning_view = Some(serde_json::to_value(&view).expect("planning view"));
                    brain_orders = Some(chosen.clone());
                }
                (p.id, chosen)
            })
            .collect();
        if let Some(r) = &rusher {
            legatum_wasm::rusher::apply(&mut orders, &state, r);
        }
        let replaying = state.turn < args.handover;
        let recorded = if replaying {
            args.recorded.iter().find(|t| t.turn == state.turn)
        } else {
            None
        };
        if let Some(t) = recorded {
            orders = t.orders.clone();
        }
        let turn = state.turn;
        let (next, events) = legatum_core::resolve_turn(&state, &orders);
        if tracing && let Some(out) = &mut decision_log {
            decision_trace::write(
                out,
                &json!({
                    "version": 1, "seed": game_seed, "arm": args.arms[arm_index].0,
                    "seat": seat_index, "turn": turn, "planning_view": planning_view,
                    "brain_orders": brain_orders, "submitted_orders": orders.get(&seat),
                    // Omniscient events are diagnostic output only, never brain inputs.
                    "post_hoc_events": events,
                }),
            );
        }
        visibility.resolve(
            &state,
            &next,
            &events,
            seat,
            args.handover.max(args.report_from),
        );
        let before = state;
        state = next;
        wars.resolve(&before, &events, seat);
        if args.handover > 0 && turn >= args.handover {
            let seat_cities: Vec<_> = before.cities_of(seat).map(|c| c.pos).collect();
            let pressing = before
                .units
                .values()
                .filter(|u| u.owner != seat && !u.owner.is_barbarian() && is_military(u.kind))
                .filter(|u| before.teams_at_war(before.team_of(u.owner), my_team))
                .filter(|u| seat_cities.iter().any(|c| c.distance(u.pos) <= 3))
                .count();
            *front.entry("pressing_unit_turns").or_default() += pressing as i64;
            if (turn - args.handover).is_multiple_of(10) {
                let rivals: usize = before
                    .players
                    .iter()
                    .filter(|p| p.alive && p.id != seat && !p.id.is_barbarian())
                    .filter(|p| before.teams_at_war(p.team, my_team))
                    .map(|p| army(&before, p.id))
                    .sum();
                armies.push((turn, army(&before, seat), rivals));
            }
            for event in &events {
                match event {
                    Event::Battle {
                        attacker_owner, at, ..
                    } => {
                        let defender_seat = before
                            .cities
                            .values()
                            .any(|c| c.pos == *at && c.owner == seat)
                            || before
                                .units
                                .values()
                                .any(|u| u.pos == *at && u.owner == seat);
                        let city = before.cities.values().any(|c| c.pos == *at);
                        if *attacker_owner == seat {
                            *front.entry("seat_attacks").or_default() += 1;
                        } else if defender_seat && !attacker_owner.is_barbarian() {
                            *front.entry("rival_attacks").or_default() += 1;
                            if city {
                                *front.entry("rival_city_hits").or_default() += 1;
                            }
                        }
                    }
                    Event::UnitDestroyed { owner, .. } => {
                        if *owner == seat {
                            *front.entry("seat_units_lost").or_default() += 1;
                        } else if !owner.is_barbarian() {
                            *front.entry("rival_units_lost").or_default() += 1;
                        }
                    }
                    Event::PeaceEstablished { .. } => {
                        *front.entry("peaces").or_default() += 1;
                    }
                    _ => {}
                }
            }
        }
        if let Some(t) = recorded
            && state.hash().to_string() != t.hash
        {
            mismatches += 1;
        }
        if args.handover > 0 && state.turn == args.handover {
            state.setup.rule_experiments = merge(state.setup.rule_experiments, exps);
        }
        if reseed && args.handover > 0 && state.turn == args.handover {
            state.dice_seed = Some(setup.seed ^ index.wrapping_mul(0xD1CE_0000_9E37_79B9));
        }
        for event in &events {
            match event {
                Event::WarDeclared { relation } => {
                    if (relation.a == my_team || relation.b == my_team)
                        && !relation.declarers.contains(&my_team)
                    {
                        first_war_on_me.get_or_insert(turn);
                    }
                    if let Some(r) = &rusher {
                        let rt = before.team_of(r.player);
                        if relation.a == rt || relation.b == rt {
                            for d in &relation.declarers {
                                if *d != rt && *d != my_team {
                                    joined.entry(d.0).or_insert(turn);
                                }
                            }
                        }
                    }
                }
                Event::CityRazed { .. } if visibility::sacked_from(event, seat) => {
                    lost += 1;
                    first_lost.get_or_insert(turn);
                }
                Event::CityCaptured { from, to, city, .. } => {
                    if args.assembly_trace {
                        city_captures.push((turn, city.0, from.0, to.0));
                    }
                    if before
                        .cities
                        .get(city)
                        .is_some_and(|c| c.original_capital && c.owner == *from)
                        && before.team_of(*from) != before.team_of(*to)
                    {
                        capital_takes.push((to.0, turn));
                    }
                    if *from == seat {
                        last_taker = Some(to.0);
                        lost += 1;
                        first_lost.get_or_insert(turn);
                    }
                    if *to == seat {
                        captured += 1;
                    }
                    if rusher.as_ref().is_some_and(|r| *to == r.player) {
                        rusher_captures += 1;
                    }
                }
                _ => {}
            }
        }
    }
    let total_vp: i64 = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| scoring::vp_total(&state, p.id) as i64)
        .sum();
    let my_vp = scoring::vp_total(&state, seat) as i64;
    let won = state.finished && state.winner == Some(my_team);
    let mut row = json!({
        "seed": game_seed,
        "seat": seat_index,
        "faction": format!("{:?}", setup.players[seat_index].faction),
        "rusher": rusher.as_ref().map(|r| format!("{:?}", setup.players[r.player.0 as usize].faction)),
        "won": won,
        "finished": state.finished,
        "end_turn": state.turn,
        "alive": state.player(seat).alive,
        "vp": my_vp,
        "vp_share": if total_vp > 0 { my_vp as f64 / total_vp as f64 } else { 0.0 },
        "cities_end": state.cities_of(seat).count(),
        "cities_at": cities_at,
        "army_at": army_at,
        "lost": lost,
        "captured": captured,
        "first_lost": first_lost,
        "capital_lost": capital_lost,
        "first_war_on_me": first_war_on_me,
        "joined": joined.len(),
        "first_join": joined.values().min(),
        "rusher_captures": rusher_captures,
        "builds": builds,
        "mismatches": mismatches,
        "front": front,
        "armies": armies,
        "capital_takes": capital_takes,
        "late_city_assaults": visibility.report(state.turn),
        "wars": wars.report(),
        "eliminated_turn": eliminated.map(|e| e.0),
        "eliminated_by": eliminated.and_then(|e| e.1).map(|p| format!("{:?}", setup.players[p as usize].faction)),
        "first_walls": first_walls,
        "rush_rivals": rush_rivals,
        "winners": state.players.iter().filter(|p| state.finished && Some(p.team) == state.winner).map(|p| p.id.0).collect::<Vec<_>>(),
    });
    if args.assembly_trace {
        let funnel = assembly_trace::take();
        row["assembly_capture"] = json!({
            "stages": funnel.stages,
            "attacking": funnel.attacking,
            "zero_hp": funnel.zero_hp.iter().map(|z| json!([z.turn, z.player.0, z.target.0, z.stage])).collect::<Vec<_>>(),
            "factions": setup.players.iter().map(|p| format!("{:?}", p.faction)).collect::<Vec<_>>(),
            "captures": city_captures,
            // Final owner of every city a waiting operation found at 0 HP (null: razed or gone).
            "target_owner_end": funnel.zero_hp.iter().map(|z| z.target).collect::<std::collections::BTreeSet<_>>().into_iter()
                .map(|c| json!([c.0, state.cities.get(&c).map(|x| x.owner.0)])).collect::<Vec<_>>(),
            "standings": state.players.iter().filter(|p| !p.id.is_barbarian()).map(|p| json!([
                state.cities_of(p.id).count(),
                scoring::vp_total(&state, p.id),
                p.alive,
            ])).collect::<Vec<_>>(),
        });
    }
    row
}

fn main() {
    let args = parse_args();
    let jobs: Vec<(usize, u64)> = (0..args.arms.len())
        .flat_map(|a| (0..args.games).map(move |i| (a, i)))
        .collect();
    // Each game's line is written as soon as it finishes, so an interrupted run keeps its games;
    // with `--out`, games already in the file are skipped (resume).
    let done: std::collections::BTreeSet<(String, u64)> = args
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
    let fresh: Vec<(usize, Value)> = jobs
        .par_iter()
        .filter(|&&(a, i)| !done.contains(&(args.arms[a].0.clone(), args.seed + i)))
        .map(|&(a, i)| {
            let mut row = play(&args, &args.arms[a].1, &experiments(&args.exps[a]), i, a);
            row["arm"] = json!(args.arms[a].0);
            let mut out = out.lock().expect("output lock");
            writeln!(out, "{row}").expect("write");
            out.flush().expect("flush");
            (a, row)
        })
        .collect();
    let mut rows = fresh;
    if let Some(path) = &args.out {
        rows = std::fs::read_to_string(path)
            .expect("read --out")
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|g| {
                let a = args
                    .arms
                    .iter()
                    .position(|(label, _)| g["arm"] == json!(label))?;
                Some((a, g))
            })
            .collect();
    }
    for (a, (label, _)) in args.arms.iter().enumerate() {
        let games: Vec<&Value> = rows.iter().filter(|r| r.0 == a).map(|r| &r.1).collect();
        let n = games.len().max(1) as f64;
        let count = |f: &dyn Fn(&Value) -> bool| games.iter().filter(|g| f(g)).count() as f64 / n;
        let mean = |f: &dyn Fn(&Value) -> f64| games.iter().map(|g| f(g)).sum::<f64>() / n;
        eprintln!(
            "{label}: n={} win {:.1}% alive {:.1}% vp_share {:.3} capital_lost {:.1}% lost {:.2} army T10/T20/T40 {:.2}/{:.2}/{:.2} joined {:.2}",
            games.len(),
            100.0 * count(&|g| g["won"] == json!(true)),
            100.0 * count(&|g| g["alive"] == json!(true)),
            mean(&|g| g["vp_share"].as_f64().unwrap_or(0.0)),
            100.0 * count(&|g| !g["capital_lost"].is_null()),
            mean(&|g| g["lost"].as_f64().unwrap_or(0.0)),
            mean(&|g| g["army_at"]["10"].as_f64().unwrap_or(0.0)),
            mean(&|g| g["army_at"]["20"].as_f64().unwrap_or(0.0)),
            mean(&|g| g["army_at"]["40"].as_f64().unwrap_or(0.0)),
            mean(&|g| g["joined"].as_f64().unwrap_or(0.0)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_preserves_equal_default_override_for_hard_sparta() {
        let (label, params, _) = arm("sparta-override:army_hard_extra=2,sparta_march_min_hp=20");
        assert_eq!(label, "sparta-override");
        let brain = ScriptedBrain::with_params(
            Faction::Sparta,
            1,
            PlayerId(0),
            AiDifficulty::Hard,
            &params,
        );
        let d = brain.decisions.for_faction(Faction::Sparta);
        assert_eq!(d.army_hard_extra, 2);
        assert_eq!(d.sparta_march_min_hp, 20);
        assert_eq!(d.recover_hp, 20);
        // Unspecified Hard Sparta overrides still apply.
        assert_eq!(d.sparta_conquest_bundle, 0);
        assert_eq!(d.sparta_force_campaign, 0);
    }
}
