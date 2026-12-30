//! Hill-climb suite cell: one recorded position of the designer's game, played on with this
//! engine's Hard in every AI seat, many paired runs, one JSON line per run.
//!
//!   hill_suite --tape TAPE.json --states STATES.jsonl --out RUNS.jsonl --branch 51 --end 81
//!              --mode tape|hybrid|hard|storm|quiet [--seat 0] [--salts 48] [--victim 3]
//!              [--war-turn 61] [--storm 3] [--report 60] [--arms control,NAME=PARAMS.json]
//!              [--threads N] [--hybrid-defend on|off] [--accept-rules 49|50|51|52|53|54]
//!
//!   hill_suite --game tools/sim/fixtures/human-games/rome-1.json --out RUNS.jsonl --end 60
//!              --mode hybrid|storm|hard|quiet|tape [--salts 64] [--salt-start 0] [--seat-arm on]
//!   hill_suite --tape TAPE.json --states STATES.jsonl --seat 0 --end 101 --id NAME --extract OUT.json
//!
//! `--game` reads a checked-in recorded human game (format `legatum-human-game`, see
//! `tools/sim/human_replay.py`) in place of `--tape` and `--states`: the position at turn 1 and,
//! per turn, only the human seat's orders and its own units and cities in the recording. It
//! branches at turn 1, the seat is the recorded human seat, and `--end` stays within the
//! recording. `--extract` writes such a file from a hash-verified recording (`--end` is the first
//! turn left out). `--salt-start` shifts the salts (disjoint ranges measure run-to-run noise).
//! An arm is `NAME=PARAMS.json` or `NAME=@gene:value+gene:value` (shipped params with those
//! decision genes set for every faction).
//! `--seat-arm on` gives an AI-played seat (hard, storm, quiet) the arm's params too.
//! `--air-guard NAME[=CAP]` gives the named arm's other seats the test-only competent air defence
//! overlay (`legatum_sim::air_guard`, #2195): Air Power research, Biplane upgrades, Fighters held
//! on guard at the front. Off unless named. `NAME=CAP:LETTERS` keeps only the listed behaviours
//! (`r` research, `u` upgrades, `b` Gold buys, `p` production, `g` hold on guard, `m` rebase to
//! the front, `o` Oil held back), to measure which of them does the work.
//! `--rival-difficulty easy|normal|hard` (default hard) sets the difficulty of every seat but the
//! recorded one, to measure what a player meets below Hard.
//! `--seat-no-strike NAME,...` drops the seat's `AirStrike` orders in the named arms (hybrid mode), to
//! measure what the seat wins without its Bombers: the floor under any air defence (#2219).
//!
//! `--states` is `audit_states` output (every recorded hash checked). `--accept-rules 49` reads states
//! written by a rules-49 engine through `legatum_wasm::json::upgrade_value_from_49`, and
//! `--accept-rules 50`, `51`, `52`, `53` or `54` reads rules-50 to rules-54 states through `upgrade_value_from_50`
//! (the identity: rules 51 to 55 change no field but 54's defaulted goal fields; 52's renamed identifiers load through aliases). Sim only; see them for what changes. Without the flag a state carrying a
//! rules-49-only field is refused. Every seat's Hard brain
//! shadows the recorded game up to `--branch` so it has its real opponent memory. From the branch
//! the designer's seat is played by:
//! - `tape`: his recorded orders for each turn (orders that no longer apply fail; each failure the
//!   engine reports for his seat is counted as a misfire);
//! - `hybrid`: a stand-in for him once the game drifts. His recorded orders, translated to the
//!   live game and checked with the core's validator before resolving. Unit, city and proposal
//!   ids are global counters and drift as soon as any seat plays differently, so recorded ids are
//!   mapped to live ones every turn from the recorded states: cities by tile, units by kind and
//!   nearest position (then any armed unit for an armed one), kept once paired; proposals by
//!   sender and kind. Orders the validator refused in the recording too are dropped (he lost them
//!   for real). A broken route keeps its destination, a production queue keeps the items that
//!   still apply, research puts the techs he knew by then first, a FoundCity becomes a plan to
//!   found on his tile. Other refused orders hand their unit or city to shipped Hard for the turn
//!   (warm memory, his own view; never an upgrade, disband or founding of a unit he still
//!   commands), as do live units and cities with no recorded counterpart; the seat's aircraft always
//!   go to Hard, since they have no recorded pairing and stand on no tile. Paired units with no
//!   order are steered to where his recorded unit was heading. With `--hybrid-defend on` (the
//!   default) a war the recording never had is defended: threatened cities and his home units
//!   near them play Hard. His declarations and treaties stand whenever valid. Counted per run in
//!   `hybrid`: kept, dropped (missing counterpart, refused now, refused then), rerouted,
//!   salvaged, research steered, Hard orders, steered, unit-turns / city-turns handed to Hard and
//!   defence turns;
//! - `hard`: shipped Hard (warm memory);
//! - `storm`: shipped Hard with the scripted rusher on top (declares on `--victim` from
//!   `--war-turn`, every unit marches on the victim's nearest city, attacks with `--storm` units
//!   within two tiles);
//! - `quiet`: shipped Hard with every war declaration removed (the neutral control: nobody in his
//!   seat attacks).
//!
//! Every other seat is Hard with the arm's params (`control` = shipped Hard). Salt 0 keeps the
//! recorded brain seeds and dice; salt s > 0 salts every AI brain seed and reseeds the dice, the
//! same way in every arm and mode, so arms are paired run for run.
//!
//! Each line: mode, arm, salt, end turn, winner team and win turn (the last turn resolved), the
//! seat's captures ([turn, from, city, name]), losses ([turn, to, city, name], plus "razed" when
//! sacked), misfires, cities and VP at the end, its cities at the start of every 25th turn, every seat's cities, `air` ([seat strikes landed, seat strikes intercepted, AI strikes landed, AI strikes
//! intercepted, AI aircraft at most, AI aircraft at the end]), cities founded since the
//! branch, Science per turn and VP at `--report`, and the hybrid counters.
//!
//! Traces (stderr): `HILL_TRACE=<salt>:<arm>:<city name>` prints that city each turn (holder, HP, build, units
//! within 3 tiles, its holder's city and purchase orders) and every purchase with the planning pass that ordered
//! it; `HILL_ONLY_SALT=<s>` plays only that salt. `--science-trace <salt>:<arm>:<observer seat>` prints
//! that AI seat's public research evidence and shipped threat read each turn. Training cells only.
use legatum_ai::{AiParams, Brain, OpponentMemory, ScriptedBrain};
use legatum_core::economy::player_income;
use legatum_core::kind_set::KindSet;
use legatum_core::orders::Action;
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, BuildingKind, Event, Faction, GameState, Hex, Order, PlayerId, PlayerView,
    ProductionItem, TechId, UnitId, UnitKind, ai_view, data, player_view, resolve_turn,
    validate_orders,
};
use legatum_wasm::tape::Tape;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeatArm {
    /// `seat` uses shipped Hard (or frozen hybrid); all other AI seats use the arm's params.
    Off,
    /// `seat` (when AI-played) and all other AI seats use the arm's params.
    On,
    /// `seat` (when AI-played) uses the arm's params; all other AI seats use shipped Hard.
    Only,
}

impl SeatArm {
    fn parse(s: &str) -> Self {
        match s {
            "off" => Self::Off,
            "on" => Self::On,
            "only" => Self::Only,
            other => panic!("--seat-arm takes off, on, or only (got {other})"),
        }
    }

    fn seat_uses_arm(self, seat_ai: bool) -> bool {
        seat_ai && matches!(self, Self::On | Self::Only)
    }

    fn others_use_arm(self) -> bool {
        matches!(self, Self::Off | Self::On)
    }
}

struct Args {
    /// A checked-in recorded human game (`--game`), in place of `--tape` and `--states`.
    game: String,
    /// Write the window as a checked-in recorded game (`--extract OUT.json --id NAME`).
    extract: String,
    id: String,
    tape: String,
    states: String,
    out: String,
    seat: PlayerId,
    branch: u32,
    end: u32,
    salts: u64,
    /// First salt (`--salt-start`), so two disjoint salt ranges can measure run-to-run noise.
    salt_start: u64,
    /// `--seat-arm off|on|only`: which seats receive the arm's params vs shipped Hard.
    seat_arm: SeatArm,
    mode: String,
    victim: Option<PlayerId>,
    war_turn: Option<u32>,
    storm: u32,
    report: Option<u32>,
    arms: Vec<(String, Option<AiParams>)>,
    hybrid_defend: bool,
    /// The difficulty the seats other than the recorded one play at (`--rival-difficulty`).
    rival_difficulty: AiDifficulty,
    /// Read older recorded states through the upgrade (`--accept-rules 49`, `50`, `51`, `52`, `53` or `54`).
    accept: Option<u32>,
    science_trace: Option<(u64, String, PlayerId)>,
    /// `--air-guard NAME[=CAP],...`: arms whose non-seat players get the test-only competent
    /// air defence overlay (`legatum_sim::air_guard`, #2195); CAP limits a defender's guard
    /// aircraft (0 or omitted: its guard bases' hangars). Default: no arm, nothing changes.
    air_guard: BTreeMap<String, (usize, legatum_sim::air_guard::Parts)>,
    /// `--seat-no-strike NAME,...`: arms in which the seat's aircraft never strike (its air
    /// strike orders are dropped). Measures what the seat wins without its Bombers (#2219).
    seat_no_strike: BTreeSet<String>,
}

fn parse_args() -> Args {
    let mut a = Args {
        game: String::new(),
        extract: String::new(),
        id: String::new(),
        tape: String::new(),
        states: String::new(),
        out: String::new(),
        seat: PlayerId(0),
        branch: 0,
        end: 0,
        salts: 48,
        salt_start: 0,
        seat_arm: SeatArm::Off,
        rival_difficulty: AiDifficulty::Hard,
        mode: "tape".into(),
        victim: None,
        war_turn: None,
        storm: 3,
        report: None,
        arms: vec![("control".into(), None)],
        hybrid_defend: true,
        accept: None,
        science_trace: None,
        air_guard: BTreeMap::new(),
        seat_no_strike: BTreeSet::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let v = it.next().expect("option needs a value");
        match flag.as_str() {
            "--game" => a.game = v,
            "--extract" => a.extract = v,
            "--id" => a.id = v,
            "--tape" => a.tape = v,
            "--states" => a.states = v,
            "--out" => a.out = v,
            "--seat" => a.seat = PlayerId(v.parse().unwrap()),
            "--branch" => a.branch = v.parse().unwrap(),
            "--end" => a.end = v.parse().unwrap(),
            "--salts" => a.salts = v.parse().unwrap(),
            "--salt-start" => a.salt_start = v.parse().unwrap(),
            "--seat-arm" => a.seat_arm = SeatArm::parse(&v),
            "--mode" => a.mode = v,
            "--victim" => a.victim = Some(PlayerId(v.parse().unwrap())),
            "--war-turn" => a.war_turn = Some(v.parse().unwrap()),
            "--storm" => a.storm = v.parse().unwrap(),
            "--report" => a.report = Some(v.parse().unwrap()),
            "--hybrid-defend" => a.hybrid_defend = v == "on",
            "--rival-difficulty" => {
                a.rival_difficulty = match v.as_str() {
                    "easy" => AiDifficulty::Easy,
                    "normal" => AiDifficulty::Normal,
                    "hard" => AiDifficulty::Hard,
                    other => panic!("--rival-difficulty easy|normal|hard, not {other}"),
                }
            }
            "--science-trace" => {
                let fields: Vec<_> = v.split(':').collect();
                let [salt, arm, observer] = fields.as_slice() else {
                    panic!("--science-trace takes <salt>:<arm>:<observer seat>");
                };
                a.science_trace = Some((
                    salt.parse().expect("science trace salt"),
                    arm.to_string(),
                    PlayerId(observer.parse().expect("science trace observer seat")),
                ));
            }
            "--accept-rules" => {
                assert!(
                    v == "49" || v == "50" || v == "51" || v == "52" || v == "53" || v == "54",
                    "--accept-rules takes 49, 50, 51, 52, 53 or 54 (the older rules versions with an upgrade)"
                );
                a.accept = Some(v.parse().unwrap());
            }
            "--threads" => {
                rayon::ThreadPoolBuilder::new()
                    .num_threads(v.parse().unwrap())
                    .build_global()
                    .unwrap();
            }
            "--seat-no-strike" => a.seat_no_strike = v.split(',').map(str::to_string).collect(),
            "--air-guard" => {
                a.air_guard = v
                    .split(',')
                    .map(|s| match s.split_once('=') {
                        None => (s.to_string(), (0, legatum_sim::air_guard::Parts::ALL)),
                        Some((name, v)) => {
                            let (cap, parts) = match v.split_once(':') {
                                None => (v, legatum_sim::air_guard::Parts::ALL),
                                Some((cap, letters)) => {
                                    (cap, legatum_sim::air_guard::Parts::parse(letters))
                                }
                            };
                            (name.to_string(), (cap.parse().expect("cap"), parts))
                        }
                    })
                    .collect()
            }
            "--arms" => {
                a.arms = v
                    .split(',')
                    .map(|s| match s.split_once('=') {
                        None => (s.to_string(), None),
                        Some((name, genes)) if genes.starts_with('@') => {
                            let mut p = AiParams::builtin();
                            p.name = name.to_string();
                            for g in genes[1..].split('+') {
                                let (gene, value) = g.split_once(':').expect("gene:value");
                                assert!(
                                    p.set_decision_override(gene, value.parse().expect("value")),
                                    "no decision gene {gene}"
                                );
                            }
                            p.validate().expect("legal params");
                            (name.to_string(), Some(p))
                        }
                        Some((name, path)) => {
                            let p: AiParams = serde_json::from_str(
                                &std::fs::read_to_string(path).expect("read params"),
                            )
                            .expect("params json");
                            p.validate().expect("legal params");
                            (name.to_string(), Some(p))
                        }
                    })
                    .collect()
            }
            other => panic!("unknown option {other}"),
        }
    }
    if a.game.is_empty() {
        assert!(
            !a.tape.is_empty() && !a.states.is_empty(),
            "--tape and --states, or --game"
        );
    } else {
        assert!(
            a.tape.is_empty() && a.states.is_empty(),
            "--game replaces --tape and --states"
        );
    }
    if a.extract.is_empty() {
        assert!(!a.out.is_empty(), "--out");
    } else {
        assert!(
            a.game.is_empty() && !a.id.is_empty(),
            "--extract reads --tape and --states and needs --id"
        );
    }
    assert!(
        a.end == 0 && !a.game.is_empty() || a.end > a.branch,
        "--end must be after --branch"
    );
    assert!(
        ["tape", "hybrid", "hard", "storm", "quiet"].contains(&a.mode.as_str()),
        "unknown mode"
    );
    if a.seat_arm == SeatArm::Only {
        assert!(
            a.mode != "tape" && a.mode != "hybrid",
            "--seat-arm only requires an AI-played seat (hard, storm, quiet)"
        );
    }
    if a.mode == "storm" {
        assert!(a.victim.is_some(), "--mode storm needs --victim");
    }
    for name in a.air_guard.keys() {
        assert!(
            a.arms.iter().any(|(arm, _)| arm == name),
            "--air-guard names an arm --arms does not list: {name}"
        );
    }
    for name in &a.seat_no_strike {
        assert!(
            a.arms.iter().any(|(arm, _)| arm == name),
            "--seat-no-strike names an arm --arms does not list: {name}"
        );
    }
    if let Some((salt, arm, observer)) = &a.science_trace {
        assert!(*salt < a.salts, "science trace salt exceeds run count");
        assert!(
            a.arms.iter().any(|(name, _)| name == arm),
            "unknown science trace arm"
        );
        assert!(
            *observer != a.seat || a.mode != "tape",
            "the taped seat has no AI brain in tape mode"
        );
    }
    a
}

fn salted(seed: u64, salt: u64) -> u64 {
    if salt == 0 {
        seed
    } else {
        Rng::derive(seed, &[purpose::AI, 0x5a17, salt]).next_u64()
    }
}

fn brain(state: &GameState, p: PlayerId, params: Option<&AiParams>, salt: u64) -> ScriptedBrain {
    brain_at(state, p, params, salt, AiDifficulty::Hard)
}

fn brain_at(
    state: &GameState,
    p: PlayerId,
    params: Option<&AiParams>,
    salt: u64,
    difficulty: AiDifficulty,
) -> ScriptedBrain {
    let seed = salted(legatum_wasm::session::brain_seed(state.setup.seed, p), salt);
    let faction = state.player(p).faction;
    match params {
        Some(pr) => ScriptedBrain::with_params(faction, seed, p, difficulty, pr),
        None => ScriptedBrain::with_difficulty(faction, seed, p, difficulty),
    }
}

struct Snapshot {
    state: GameState,
    memory: BTreeMap<PlayerId, OpponentMemory>,
    /// His recorded orders by turn.
    orders: BTreeMap<u32, Vec<Order>>,
    /// Hybrid only: his seat in the recorded game at the start of each turn, branch..=end.
    recorded: BTreeMap<u32, Recorded>,
}

#[derive(Serialize, Deserialize)]
struct RecUnit {
    id: u32,
    kind: UnitKind,
    pos: Hex,
    goto: Option<Hex>,
}

/// His units and cities at the start of a recorded turn.
#[derive(Default, Serialize, Deserialize)]
struct Recorded {
    units: Vec<RecUnit>,
    cities: Vec<(u32, Hex)>,
    /// Indices of his orders this turn that the validator refused in the recorded game too:
    /// he lost them for real, so the hybrid seat drops them instead of handing them to Hard.
    refused_then: BTreeSet<usize>,
    techs: KindSet<TechId>,
    /// Teams his team was at war with in the recording, now or within `WAR_LOOKAHEAD` turns.
    wars: BTreeSet<legatum_core::TeamId>,
    /// Open proposals in the recorded game: id -> (from team, kind).
    proposals: BTreeMap<u32, (legatum_core::TeamId, legatum_core::diplomacy::TreatyKind)>,
}

/// The longest list built from `items` (in order, several passes so prerequisites listed later
/// still land first) that the validator accepts as `make(list)`. Salvages a research or
/// production queue whose whole is refused because one item no longer applies.
fn salvage<T: Clone + PartialEq>(
    state: &GameState,
    seat: PlayerId,
    items: &[T],
    make: impl Fn(Vec<T>) -> Order,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    loop {
        let before = out.len();
        for it in items {
            if out.contains(it) {
                continue;
            }
            let mut tryl = out.clone();
            tryl.push(it.clone());
            if validate_orders(state, seat, &[make(tryl.clone())]).is_empty() {
                out = tryl;
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

fn recorded_seat(state: &GameState, seat: PlayerId, his: &[Order]) -> Recorded {
    Recorded {
        refused_then: validate_orders(state, seat, his)
            .into_iter()
            .map(|e| e.index)
            .collect(),
        techs: state.player(seat).techs.clone(),
        wars: state
            .players
            .iter()
            .filter(|p| p.id != seat && state.at_war(seat, p.id))
            .map(|p| state.team_of(p.id))
            .collect(),
        proposals: state
            .diplomacy
            .iter()
            .flat_map(|d| d.proposals.iter())
            .map(|p| (p.id.0, (p.from, p.kind)))
            .collect(),
        units: state
            .units
            .values()
            .filter(|u| u.owner == seat)
            .map(|u| RecUnit {
                id: u.id.0,
                kind: u.kind,
                pos: u.pos,
                goto: u.goto,
            })
            .collect(),
        cities: state
            .cities
            .values()
            .filter(|c| c.owner == seat)
            .map(|c| (c.id.0, c.pos))
            .collect(),
    }
}

fn warm(tape: &Tape, args: &Args) -> Snapshot {
    let reader = std::io::BufReader::new(std::fs::File::open(&args.states).expect("states file"));
    let mut lines = reader.lines();
    let mut read = |expect: &str| -> GameState {
        let line = lines.next().expect("states file too short").unwrap();
        let hash = legatum_core::state::fnv1a(line.as_bytes());
        assert_eq!(hash.to_string(), expect, "recorded state hash");
        recorded_state(&line, args.accept)
    };
    let mut state = read(&tape.initial_hash.to_string());
    let mut brains: BTreeMap<PlayerId, ScriptedBrain> = state
        .players
        .iter()
        .map(|p| (p.id, brain(&state, p.id, None, 0)))
        .collect();
    let mut snap: Option<Snapshot> = None;
    for t in &tape.turns {
        if let Some(s) = &mut snap {
            // Hybrid: keep reading the recorded game to the window end (his seat only).
            if t.turn > args.end {
                break;
            }
            s.recorded.insert(
                t.turn,
                recorded_seat(
                    &state,
                    args.seat,
                    t.orders.get(&args.seat).map(Vec::as_slice).unwrap_or(&[]),
                ),
            );
            state = read(&t.hash);
            continue;
        }
        if t.turn == args.branch {
            let mut s = Snapshot {
                memory: brains
                    .iter()
                    .filter_map(|(id, b)| b.opponent_memory().map(|m| (*id, m)))
                    .collect(),
                state: state.clone(),
                orders: his_orders(tape, args.seat),
                recorded: BTreeMap::new(),
            };
            if args.mode != "hybrid" {
                return s;
            }
            s.recorded.insert(
                t.turn,
                recorded_seat(
                    &state,
                    args.seat,
                    t.orders.get(&args.seat).map(Vec::as_slice).unwrap_or(&[]),
                ),
            );
            snap = Some(s);
            state = read(&t.hash);
            continue;
        }
        for p in state.players.iter().filter(|p| p.alive) {
            let _ = brains
                .get_mut(&p.id)
                .unwrap()
                .orders(&ai_view(&state, p.id));
        }
        state = read(&t.hash);
    }
    snap.unwrap_or_else(|| panic!("branch turn {} is not on the tape", args.branch))
}

fn his_orders(tape: &Tape, seat: PlayerId) -> BTreeMap<u32, Vec<Order>> {
    tape.turns
        .iter()
        .map(|t| (t.turn, t.orders.get(&seat).cloned().unwrap_or_default()))
        .collect()
}

/// A war he declares within the next few turns is his plan, not a surprise to defend against.
fn look_ahead_wars(recorded: &mut BTreeMap<u32, Recorded>) {
    let turns: Vec<u32> = recorded.keys().copied().collect();
    for t in turns {
        let soon: BTreeSet<_> = recorded
            .range(t..=t + WAR_LOOKAHEAD)
            .flat_map(|(_, r)| r.wars.iter().copied())
            .collect();
        recorded.get_mut(&t).unwrap().wars = soon;
    }
}

/// A recorded human game checked into the repository (`tools/sim/fixtures/human-games/`): the
/// position at the first recorded turn on this engine's format, then per turn only the human
/// seat's orders and where his own units and cities stood in the recording (what the hybrid seat
/// needs to translate them). No other seat's orders, no names beyond the anonymised seat labels.
#[derive(Serialize, Deserialize)]
struct GameFixture {
    format: String,
    version: u32,
    id: String,
    seat: u8,
    /// What happened in the recording, for the gate's report (see `recorded_facts`).
    recorded: Value,
    state: legatum_wasm::scenario::EncodedState,
    turns: Vec<FixtureTurn>,
}

#[derive(Serialize, Deserialize)]
struct FixtureTurn {
    turn: u32,
    orders: Vec<Order>,
    seat: Recorded,
}

const GAME_FORMAT: &str = "legatum-human-game";

fn load_game(args: &mut Args) -> Snapshot {
    let mut file: Value =
        serde_json::from_str(&std::fs::read_to_string(&args.game).expect("read game"))
            .expect("recorded game json");
    // An older recording may hold actions that left the game (paying an Age card).
    for turn in file["turns"].as_array_mut().expect("recorded turns") {
        let orders = turn["orders"].as_array_mut().expect("recorded orders");
        orders.retain(|o| !legatum_wasm::tape::removed_action(o));
    }
    let file: GameFixture = serde_json::from_value(file).expect("recorded game json");
    assert_eq!(file.format, GAME_FORMAT, "not a recorded human game");
    assert_eq!(file.version, 1, "unsupported recorded game version");
    // Read like `rehash_scenarios` does: a rules bump after the cut does not refuse the
    // position (it carries no rules of its own); a state-format change still fails here.
    let state =
        legatum_wasm::scenario::decode_state_unchecked(&file.state).expect("recorded game state");
    args.seat = PlayerId(file.seat);
    let first = file.turns.first().expect("recorded turns").turn;
    let last = file.turns.last().unwrap().turn;
    assert_eq!(state.turn, first, "state is the first recorded turn");
    if args.branch == 0 {
        args.branch = first;
    }
    if args.end == 0 {
        args.end = last + 1;
    }
    assert_eq!(
        args.branch, first,
        "a recorded game branches at its first turn"
    );
    if args.mode == "tape" {
        assert!(
            args.end <= last + 1,
            "--end {} is past the recording (T{last})",
            args.end
        );
    }
    let memory = state
        .players
        .iter()
        .filter_map(|p| {
            brain(&state, p.id, None, 0)
                .opponent_memory()
                .map(|m| (p.id, m))
        })
        .collect();
    let mut orders = BTreeMap::new();
    let mut recorded = BTreeMap::new();
    for t in file.turns {
        orders.insert(t.turn, t.orders);
        recorded.insert(t.turn, t.seat);
    }
    look_ahead_wars(&mut recorded);
    Snapshot {
        state,
        memory,
        orders,
        recorded,
    }
}

/// The recording's own facts in his seat: cities at each checkpoint turn, and his first war and
/// first capture (with the victim) inside the window.
fn recorded_facts(states: &[GameState], seat: PlayerId) -> Value {
    let mut cities = BTreeMap::new();
    let mut first_capture: Option<(u32, u8)> = None;
    let mut war: BTreeMap<u8, u32> = BTreeMap::new();
    for w in states.windows(2) {
        let (before, after) = (&w[0], &w[1]);
        for p in &before.players {
            if p.id != seat && before.at_war(seat, p.id) {
                war.entry(p.id.0).or_insert(before.turn);
            }
        }
        if first_capture.is_none() {
            for c in after.cities.values().filter(|c| c.owner == seat) {
                if let Some(old) = before.cities.get(&c.id)
                    && old.owner != seat
                {
                    first_capture = Some((before.turn, old.owner.0));
                }
            }
        }
    }
    for s in states {
        if s.turn.is_multiple_of(25) {
            cities.insert(s.turn.to_string(), s.cities_of(seat).count());
        }
    }
    let victim = first_capture.map(|(_, v)| v);
    json!({
        "faction": states[0].player(seat).faction,
        "turns": [states[0].turn, states.last().unwrap().turn - 1],
        "cities": cities,
        "first_capture": first_capture.map(|(t, _)| t),
        "victim": victim,
        "victim_faction": victim.map(|v| states[0].player(PlayerId(v)).faction),
        "war_on_victim": victim.and_then(|v| war.get(&v)),
        "victim_eliminated": victim.and_then(|v| {
            states.iter().find(|s| !s.player(PlayerId(v)).alive).map(|s| s.turn - 1)
        }),
    })
}

/// `--extract`: write turns `--branch`..`--end` of a hash-verified recording as a checked-in game.
fn extract(tape: &Tape, args: &Args) {
    let branch = args.branch.max(1);
    let reader = std::io::BufReader::new(std::fs::File::open(&args.states).expect("states file"));
    let mut lines = reader.lines();
    let mut read = |expect: &str| -> GameState {
        let line = lines.next().expect("states file too short").unwrap();
        let hash = legatum_core::state::fnv1a(line.as_bytes());
        assert_eq!(hash.to_string(), expect, "recorded state hash");
        recorded_state(&line, args.accept)
    };
    let mut cur = read(&tape.initial_hash.to_string());
    let mut states = Vec::new();
    if cur.turn >= branch {
        states.push(cur.clone());
    }
    let mut turns = Vec::new();
    for t in &tape.turns {
        if t.turn >= args.end {
            break;
        }
        if t.turn >= branch {
            let his = t.orders.get(&args.seat).cloned().unwrap_or_default();
            turns.push(FixtureTurn {
                turn: t.turn,
                seat: recorded_seat(&cur, args.seat, &his),
                orders: his,
            });
        }
        cur = read(&t.hash);
        if cur.turn >= branch {
            states.push(cur.clone());
        }
    }
    assert!(
        !states.is_empty() && states[0].turn == branch,
        "extracted game must start at branch turn T{branch}"
    );
    // Anonymise player labels so checked-in fixtures never leak names or identifiers.
    let mut initial = states[0].clone();
    for p in &mut initial.players {
        p.name = if p.id == args.seat {
            format!("Player {}", p.id.0 + 1)
        } else {
            format!("AI {}", p.id.0 + 1)
        };
    }
    for (i, p) in initial.setup.players.iter_mut().enumerate() {
        p.name = if i == args.seat.0 as usize {
            format!("Player {}", i + 1)
        } else {
            format!("AI {}", i + 1)
        };
    }
    let file = GameFixture {
        format: GAME_FORMAT.into(),
        version: 1,
        id: args.id.clone(),
        seat: args.seat.0,
        recorded: recorded_facts(&states, args.seat),
        state: legatum_wasm::scenario::encode_state(&initial),
        turns,
    };
    let mut out = serde_json::to_string(&file).unwrap();
    out.push('\n');
    std::fs::write(&args.extract, out).expect("write recorded game");
    eprintln!(
        "hill_suite: wrote {} turns of seat {} -> {}",
        file.turns.len(),
        args.seat.0,
        args.extract
    );
}

fn recorded_state(line: &str, accept: Option<u32>) -> GameState {
    if let Some(version) = accept {
        let value: Value = serde_json::from_str(line).expect("recorded state json");
        return if version == 49 {
            legatum_wasm::json::upgrade_value_from_49(value).expect("rules-49 state upgrade")
        } else {
            legatum_wasm::json::upgrade_value_from_50(value).expect("rules-50 state upgrade")
        };
    }
    assert!(
        !line.contains("\"capitals_taken\""),
        "a rules-49 recorded state (it carries capitals_taken): pass --accept-rules 49"
    );
    match serde_json::from_str(line) {
        Ok(state) => state,
        Err(error) if error.to_string().contains("unknown variant `extra`") => {
            // Check the original line's hash first, then omit only retired supply users.
            let mut value: Value = serde_json::from_str(line).expect("recorded state json");
            if let Some(players) = value.get_mut("players").and_then(Value::as_array_mut) {
                for player in players {
                    if let Some(supply) = player.get_mut("supply").and_then(Value::as_array_mut) {
                        supply.retain(|record| {
                            record.pointer("/user/kind").and_then(Value::as_str) != Some("extra")
                        });
                    }
                }
            }
            serde_json::from_value(value).expect("recorded state without retired supply")
        }
        Err(error) => panic!("recorded state json: {error}"),
    }
}

fn report_line(state: &GameState, founded: &[u32]) -> Value {
    json!({
        "turn": state.turn,
        "cities": state.players.iter().map(|p| state.cities_of(p.id).count()).collect::<Vec<_>>(),
        "founded": founded,
        "science": state.players.iter().map(|p| if p.alive { player_income(state, p.id).science.total } else { 0 }).collect::<Vec<_>>(),
        "vp": state.players.iter().map(|p| legatum_core::scoring::vp_total(state, p.id)).collect::<Vec<_>>(),
    })
}

/// Keep realized Science and the size of the city base side by side. The nominal Lyceum edge
/// includes slots that may already be contributing to realized Science and cannot be added to it.
fn science_trace_line(view: &PlayerView, memory: &OpponentMemory, orders: &[Order]) -> Value {
    let off = view.rule_experiments.faction_rules_off;
    let library = data::building_stats(BuildingKind::Library);
    let lyceum = data::building_stats_for_rules(off, Faction::Athens, BuildingKind::Library);
    let lyceum_edge = i64::from(lyceum.yields.science - library.yields.science);
    let rivals: Vec<_> = view
        .players
        .iter()
        .filter(|p| p.alive && p.team != view.team)
        .map(|p| {
            let assessment = memory.assessments.rivals.get(&p.id);
            json!({
                "player": p.id,
                "faction": p.faction,
                "team": p.team,
                "science": p.science,
                "advancement": p.advancement,
                "cities": p.cities,
                "economy": p.economy,
                "vp": p.vp,
                "power_lead_percent": p.lead_percent,
                "nominal_lyceum_city_base_edge": if p.faction == Faction::Athens {
                    lyceum_edge * i64::from(p.cities)
                } else { 0 },
                "public_army": p.army,
                "known_land_distance": assessment.and_then(|a| a.nearest_distance),
                "assessed_turn": assessment.map(|a| a.assessed_turn),
                "shipped_threat": memory.assessments.threats.scores.get(&p.id),
                "at_war": view.teams_at_war(view.team, p.team),
            })
        })
        .collect();
    let declarations: Vec<_> = orders
        .iter()
        .filter(|o| matches!(o, Order::DeclareWar { .. }))
        .collect();
    json!({
        "turn": view.turn,
        "observer": view.me,
        "observer_science": view.economy.science_per_turn.total,
        "lyceum_production_cost": lyceum.cost,
        "rivals": rivals,
        "plan": memory.campaigns.plan.active,
        "planned_declarations": declarations,
    })
}

/// A war in the recording counts as his from this many turns before he was in it.
const WAR_LOOKAHEAD: u32 = 3;

/// Recorded units pair with live units of the same kind at most this many tiles apart.
const PAIR_RADIUS: i32 = 8;

#[derive(PartialEq)]
enum Scope {
    Unit(u32),
    City(u32),
    Research,
    Respond,
    Other,
}

fn scope(o: &Order) -> Scope {
    if let Some(u) = legatum_core::rules::units::order_unit(o) {
        return Scope::Unit(u.0);
    }
    match o {
        Order::AirStrike { plane, .. }
        | Order::Rebase { plane, .. }
        | Order::AirRecon { plane, .. }
        | Order::AirHeal { plane }
        | Order::UpgradeAircraft { plane, .. } => Scope::Unit(plane.0),
        Order::Action {
            action: Action::RetireVeteran { unit },
        } => Scope::Unit(unit.0),
        Order::Raze { city, .. }
        | Order::SetProduction { city, .. }
        | Order::SetCityAutomation { city, .. }
        | Order::SetProductionQueue { city, .. }
        | Order::BuyItem { city, .. }
        | Order::BuyTile { city, .. } => Scope::City(city.0),
        Order::SetResearch { .. }
        | Order::SetResearchQueue { .. }
        | Order::SetResearchGoal { .. }
        | Order::SetScienceConversion { .. }
        | Order::Action {
            action: Action::ChooseFreeTechs { .. },
        } => Scope::Research,
        Order::RespondToProposal { .. } => Scope::Respond,
        _ => Scope::Other,
    }
}

/// His recorded order with recorded unit and city ids replaced by their live counterparts;
/// None when one of them has no counterpart.
fn translate(
    o: &Order,
    units: &BTreeMap<u32, u32>,
    cities: &BTreeMap<u32, u32>,
    proposals: &BTreeMap<u32, u32>,
) -> Option<Order> {
    let mut v = serde_json::to_value(o).ok()?;
    let rebase = matches!(o, Order::Rebase { .. });
    let obj = v.as_object_mut()?;
    let remap =
        |obj: &mut serde_json::Map<String, Value>, key: &str, map: &BTreeMap<u32, u32>| match obj
            .get(key)
            .and_then(Value::as_u64)
        {
            None => Some(()),
            Some(n) => {
                let live = *map.get(&(n as u32))?;
                obj.insert(key.into(), json!(live));
                Some(())
            }
        };
    remap(obj, "unit", units)?;
    remap(obj, "plane", units)?;
    remap(obj, "city", cities)?;
    remap(obj, "proposal", proposals)?;
    if rebase {
        remap(obj, "to", cities)?;
    }
    if let Some(Value::Object(act)) = obj.get_mut("action") {
        remap(act, "unit", units)?;
    }
    serde_json::from_value(v).ok()
}

/// The hybrid seat: his translated orders where valid, shipped Hard where not.
#[derive(Default)]
struct Hybrid {
    /// Recorded unit id -> live unit id, kept while both exist.
    units: BTreeMap<u32, u32>,
    /// Live settler -> the tile his recorded settler founded on.
    settle: BTreeMap<u32, Hex>,
    kept: u32,
    dropped_missing: u32,
    dropped_invalid: u32,
    dropped_then: u32,
    rerouted: u32,
    salvaged: u32,
    research_steered: u32,
    defence_turns: u32,
    defence_overrides: u32,
    hard_orders: u32,
    steered: u32,
    handed_unit_turns: u32,
    handed_city_turns: u32,
    handed_units: BTreeSet<u32>,
    handed_cities: BTreeSet<u32>,
    reasons: BTreeMap<String, u32>,
    /// `HYBRID_TRACE=<salt>` prints that run's refused and untranslatable orders.
    trace: bool,
    /// `--hybrid-defend` (default on): defend against wars the recording never had.
    defend: bool,
}

impl Hybrid {
    fn pair_units(&mut self, rec: &Recorded, state: &GameState, seat: PlayerId) {
        let by_id: BTreeMap<u32, &RecUnit> = rec.units.iter().map(|u| (u.id, u)).collect();
        self.units.retain(|r, l| {
            by_id.contains_key(r)
                && state
                    .units
                    .get(&UnitId(*l))
                    .is_some_and(|u| u.owner == seat)
        });
        let mut used: BTreeSet<u32> = self.units.values().copied().collect();
        // Same kind first; then any armed unit stands in for an armed one (his Cataphract is
        // a Horseman here when Iron Working came later).
        let armed = legatum_core::rules::is_military;
        for same_kind in [true, false] {
            let mut cand: Vec<(i32, bool, u32, u32)> = Vec::new();
            for r in rec.units.iter().filter(|r| !self.units.contains_key(&r.id)) {
                for u in state.units.values() {
                    if u.owner != seat || used.contains(&u.id.0) {
                        continue;
                    }
                    let fits = if same_kind {
                        u.kind == r.kind
                    } else {
                        armed(u.kind) && armed(r.kind)
                    };
                    let d = u.pos.distance(r.pos);
                    if fits && d <= PAIR_RADIUS {
                        cand.push((d, u.id.0 != r.id, r.id, u.id.0));
                    }
                }
            }
            cand.sort();
            for (_, _, r, l) in cand {
                if self.units.contains_key(&r) || used.contains(&l) {
                    continue;
                }
                self.units.insert(r, l);
                used.insert(l);
            }
        }
    }

    fn orders(
        &mut self,
        state: &GameState,
        seat: PlayerId,
        rec: Option<&Recorded>,
        his: &[Order],
        hard: Vec<Order>,
    ) -> Vec<Order> {
        let mut cities: BTreeMap<u32, u32> = BTreeMap::new();
        // An open proposal in the recording answers to the live one from the same team and of
        // the same kind (proposal ids are global counters too).
        let mut proposals: BTreeMap<u32, u32> = BTreeMap::new();
        if let (Some(rec), Some(d)) = (rec, &state.diplomacy) {
            for (rid, (from, kind)) in &rec.proposals {
                if let Some(p) = d.proposals.iter().find(|p| {
                    p.from == *from && p.kind == *kind && !proposals.values().any(|v| *v == p.id.0)
                }) {
                    proposals.insert(*rid, p.id.0);
                }
            }
        }
        if let Some(rec) = rec {
            self.pair_units(rec, state, seat);
            for (rid, pos) in &rec.cities {
                if let Some(c) = state
                    .cities
                    .values()
                    .find(|c| c.owner == seat && c.pos == *pos)
                {
                    cities.insert(*rid, c.id.0);
                }
            }
        }
        if self.trace
            && let Some(rec) = rec
        {
            let me = state.player(seat);
            eprintln!(
                "T{} techs {}/{} researching {:?} queue {:?} cities {}/{} units {}/{} paired {} gold {}",
                state.turn,
                me.techs.len(),
                rec.techs.len(),
                me.researching,
                me.research_queue,
                state.cities_of(seat).count(),
                rec.cities.len(),
                state.units.values().filter(|u| u.owner == seat).count(),
                rec.units.len(),
                self.units.len(),
                me.gold
            );
        }
        let refused_then = rec.map(|r| &r.refused_then);
        // His city sites: a FoundCity becomes a plan to found on the tile his settler stood on,
        // carried out by its live counterpart (or the nearest free live Settler) when it gets
        // there.
        self.settle.retain(|l, _| {
            state
                .units
                .get(&UnitId(*l))
                .is_some_and(|u| u.owner == seat)
        });
        if let Some(rec) = rec {
            for o in his {
                let Order::FoundCity { unit } = o else {
                    continue;
                };
                let Some(site) = rec.units.iter().find(|u| u.id == unit.0).map(|u| u.pos) else {
                    continue;
                };
                if self.settle.values().any(|p| *p == site) {
                    continue;
                }
                let live = self.units.get(&unit.0).copied().or_else(|| {
                    state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner == seat
                                && u.kind == UnitKind::Settler
                                && !self.settle.contains_key(&u.id.0)
                                && !self.units.values().any(|l| *l == u.id.0)
                        })
                        .min_by_key(|u| (u.pos.distance(site), u.id))
                        .map(|u| u.id.0)
                });
                if let Some(l) = live {
                    self.settle.insert(l, site);
                }
            }
        }
        let mut translated: Vec<Order> = his
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                if refused_then.is_some_and(|r| r.contains(&i)) {
                    self.dropped_then += 1;
                    return None;
                }
                if matches!(o, Order::FoundCity { .. }) {
                    return None;
                }
                let t = translate(o, &self.units, &cities, &proposals);
                if t.is_none() {
                    if self.trace {
                        eprintln!("T{} no counterpart {:?}", state.turn, o);
                    }
                    self.dropped_missing += 1;
                }
                t
            })
            .collect();
        // A confirmed route drawn from where his unit stood in the recording breaks once the
        // live unit stands elsewhere: keep the destination and let the core find the way.
        let mut rerouted = 0;
        for e in validate_orders(state, seat, &translated) {
            match &translated[e.index] {
                Order::MoveUnitPath { unit, to, .. } => {
                    translated[e.index] = Order::MoveUnit {
                        unit: *unit,
                        to: *to,
                    };
                    rerouted += 1;
                }
                Order::SetAutomation {
                    unit,
                    automation,
                    path,
                    stop_reason,
                } if !path.is_empty() => {
                    translated[e.index] = Order::SetAutomation {
                        unit: *unit,
                        automation: *automation,
                        path: Vec::new(),
                        stop_reason: *stop_reason,
                    };
                    rerouted += 1;
                }
                _ => {}
            }
        }
        // A production queue refused for one item keeps the items that still apply.
        for e in validate_orders(state, seat, &translated) {
            if let Order::SetProductionQueue { city, queue } = &translated[e.index] {
                let city = *city;
                let q = salvage(state, seat, queue, |queue| Order::SetProductionQueue {
                    city,
                    queue,
                });
                if !q.is_empty() {
                    translated[e.index] = Order::SetProductionQueue { city, queue: q };
                    self.salvaged += 1;
                }
            }
        }
        // Research follows his plan: techs he knew by now in the recording come first, then his
        // queue (this turn's order, else the live plan), each kept only if it applies now.
        if let Some(rec) = rec {
            let me = state.player(seat);
            let ordered: Option<Vec<TechId>> = translated.iter().rev().find_map(|o| match o {
                Order::SetResearchQueue { techs } => Some(techs.clone()),
                Order::SetResearch { tech } => Some(vec![*tech]),
                _ => None,
            });
            let ordered_ok = ordered.as_ref().is_some_and(|q| {
                validate_orders(state, seat, &[Order::SetResearchQueue { techs: q.clone() }])
                    .is_empty()
            });
            let missing: Vec<TechId> = rec
                .techs
                .iter()
                .filter(|t| !me.techs.contains(t))
                .copied()
                .collect();
            if !missing.is_empty() || (ordered.is_some() && !ordered_ok) {
                let mut want = missing;
                want.extend(ordered.unwrap_or_else(|| me.research_queue.clone()));
                let q = salvage(state, seat, &want, |techs| Order::SetResearchQueue {
                    techs,
                });
                translated.retain(|o| {
                    !matches!(
                        o,
                        Order::SetResearchQueue { .. } | Order::SetResearch { .. }
                    )
                });
                if !q.is_empty() && q != me.research_queue {
                    translated.push(Order::SetResearchQueue { techs: q });
                    self.research_steered += 1;
                }
            }
        }
        let bad: BTreeMap<usize, String> = validate_orders(state, seat, &translated)
            .into_iter()
            .map(|e| (e.index, e.message))
            .collect();
        let mut kept = Vec::new();
        let mut invalid = Vec::new();
        for (i, o) in translated.into_iter().enumerate() {
            match bad.get(&i) {
                Some(why) => {
                    if self.trace {
                        eprintln!("T{} refused {:?}: {why}", state.turn, o);
                    }
                    self.dropped_invalid += 1;
                    let key: String = why.chars().take(48).collect();
                    *self.reasons.entry(key).or_default() += 1;
                    invalid.push(scope(&o));
                }
                None => kept.push(o),
            }
        }
        // He defends against a war the recording never had (an AI declared on him here): a city
        // with such an enemy's armed unit within 3 tiles plays Hard while the threat lasts, with
        // his armed units within 5 tiles of it that were home in the recording too. (Enemies of
        // his recorded wars, and his armies passing by, are left to his plan: taking them over
        // cost Bibracte in M72.)
        let mut defend_units: BTreeSet<u32> = BTreeSet::new();
        let mut defend_cities: BTreeSet<u32> = BTreeSet::new();
        let mut defend_at: Vec<Hex> = Vec::new();
        if let Some(rec) = rec.filter(|_| self.defend) {
            let rec_of: BTreeMap<u32, u32> = self.units.iter().map(|(r, l)| (*l, *r)).collect();
            let new_enemy = |p: PlayerId| {
                p != seat
                    && !p.is_barbarian()
                    && state.at_war(seat, p)
                    && !rec.wars.contains(&state.team_of(p))
            };
            for c in state.cities.values().filter(|c| c.owner == seat) {
                let threat = state.units.values().any(|u| {
                    new_enemy(u.owner)
                        && legatum_core::rules::is_military(u.kind)
                        && u.pos.distance(c.pos) <= 3
                });
                if threat {
                    defend_cities.insert(c.id.0);
                    defend_at.push(c.pos);
                    defend_units.extend(
                        state
                            .units
                            .values()
                            .filter(|u| {
                                // Not his units bound elsewhere: one paired to a recorded unit
                                // away from this city then keeps his orders.
                                let home = rec_of.get(&u.id.0).is_none_or(|r| {
                                    rec.units
                                        .iter()
                                        .find(|x| x.id == *r)
                                        .is_some_and(|x| x.pos.distance(c.pos) <= 5)
                                });
                                u.owner == seat
                                    && legatum_core::rules::is_military(u.kind)
                                    && u.pos.distance(c.pos) <= 5
                                    && home
                            })
                            .map(|u| u.id.0),
                    );
                }
            }
        }
        if !defend_units.is_empty() || !defend_cities.is_empty() {
            let before = kept.len();
            kept.retain(|o| match scope(o) {
                Scope::Unit(u) => !defend_units.contains(&u),
                Scope::City(c) => !defend_cities.contains(&c),
                _ => true,
            });
            self.defence_overrides += (before - kept.len()) as u32;
            self.defence_turns += 1;
            for u in &defend_units {
                self.settle.remove(u);
            }
        }
        let kept_scopes: Vec<Scope> = kept.iter().map(scope).collect();
        let mapped_units: BTreeSet<u32> = self.units.values().copied().collect();
        let mapped_cities: BTreeSet<u32> = cities.values().copied().collect();
        let mut handed_units: BTreeSet<u32> = state
            .units
            .values()
            .filter(|u| u.owner == seat && !mapped_units.contains(&u.id.0))
            .map(|u| u.id.0)
            .collect();
        // Aircraft have no recorded pairing (ids drift and they stand on no tile): Hard flies
        // his planes, striking every turn as he did.
        handed_units.extend(
            state
                .aircraft
                .iter()
                .filter(|a| state.cities.get(&a.city).is_some_and(|c| c.owner == seat))
                .map(|a| a.id.0),
        );
        let mut handed_cities: BTreeSet<u32> = state
            .cities
            .values()
            .filter(|c| c.owner == seat && !mapped_cities.contains(&c.id.0))
            .map(|c| c.id.0)
            .collect();
        // Settle plans: found on the site, else walk there; a site that no longer takes a city
        // ends the plan and the settler goes to Hard.
        let mut settle_orders = Vec::new();
        let plans: Vec<(u32, Hex)> = self.settle.iter().map(|(l, p)| (*l, *p)).collect();
        for (l, site) in plans {
            let u = &state.units[&UnitId(l)];
            let o = if u.pos == site {
                Order::FoundCity { unit: UnitId(l) }
            } else {
                Order::MoveUnit {
                    unit: UnitId(l),
                    to: site,
                }
            };
            if validate_orders(state, seat, std::slice::from_ref(&o)).is_empty() {
                handed_units.remove(&l);
                settle_orders.push(o);
            } else {
                self.settle.remove(&l);
                handed_units.insert(l);
            }
        }
        handed_units.extend(defend_units.iter().copied());
        handed_cities.extend(defend_cities.iter().copied());
        for s in &invalid {
            match s {
                Scope::Unit(u) if !kept_scopes.contains(&Scope::Unit(*u)) => {
                    handed_units.insert(*u);
                }
                Scope::City(c) if !kept_scopes.contains(&Scope::City(*c)) => {
                    handed_cities.insert(*c);
                }
                _ => {}
            }
        }
        // Hard picks research when his order was refused, or when his plan ran out before the
        // recording gave the next one (research must never sit idle).
        let idle = state.player(seat).researching.is_none()
            && !kept.iter().any(|o| {
                matches!(o, Order::SetResearchQueue { techs } if !techs.is_empty())
                    || matches!(o, Order::SetResearch { .. })
            });
        let research = (invalid.contains(&Scope::Research) || idle)
            && !kept.iter().any(|o| {
                matches!(o, Order::SetResearchQueue { techs } if !techs.is_empty())
                    || matches!(o, Order::SetResearch { .. })
            });
        let respond = invalid.contains(&Scope::Respond);
        let answered: Vec<_> = kept
            .iter()
            .filter_map(|o| match o {
                Order::RespondToProposal { proposal, .. } => Some(*proposal),
                _ => None,
            })
            .collect();
        // Paired units he gave no order this turn go where his recorded unit was heading.
        let mut steer = Vec::new();
        if let Some(rec) = rec {
            let by_id: BTreeMap<u32, &RecUnit> = rec.units.iter().map(|u| (u.id, u)).collect();
            for (r, l) in &self.units {
                if kept_scopes.contains(&Scope::Unit(*l))
                    || handed_units.contains(l)
                    || self.settle.contains_key(l)
                {
                    continue;
                }
                let (ru, lu) = (by_id[r], &state.units[&UnitId(*l)]);
                if lu.attack_target.is_some() {
                    continue;
                }
                let to = match ru.goto {
                    Some(g) if lu.goto != Some(g) && lu.pos != g => Some(g),
                    None if lu.goto.is_none()
                        && lu.standing_order.is_none()
                        && lu.automation.is_none()
                        && lu.pos.distance(ru.pos) >= 2 =>
                    {
                        Some(ru.pos)
                    }
                    _ => None,
                };
                if let Some(to) = to {
                    steer.push(Order::MoveUnit {
                        unit: UnitId(*l),
                        to,
                    });
                }
            }
        }
        let extra: Vec<Order> = hard
            .into_iter()
            .filter(|o| match scope(o) {
                // A unit he still commands keeps its kind and stays in his army: Hard only
                // fights or moves it for the turn his order fails.
                // A defender stays by the threatened cities.
                Scope::Unit(u)
                    if defend_units.contains(&u)
                        && matches!(o, Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }
                            if !defend_at.iter().any(|c| c.distance(*to) <= 5)) =>
                {
                    false
                }
                Scope::Unit(u) if mapped_units.contains(&u) => {
                    handed_units.contains(&u)
                        && !matches!(
                            o,
                            Order::UpgradeUnit { .. }
                                | Order::UpgradeSiege { .. }
                                | Order::UpgradeAircraft { .. }
                                | Order::DisbandUnit { .. }
                                | Order::FoundCity { .. }
                                | Order::Action { .. }
                        )
                }
                Scope::Unit(u) => handed_units.contains(&u),
                Scope::City(c) => handed_cities.contains(&c),
                Scope::Research => research,
                Scope::Respond => {
                    respond
                        && matches!(o, Order::RespondToProposal { proposal, .. } if !answered.contains(proposal))
                }
                Scope::Other => false,
            })
            .collect();
        self.handed_unit_turns += handed_units.len() as u32;
        self.handed_city_turns += handed_cities.len() as u32;
        self.handed_units.extend(handed_units);
        self.handed_cities.extend(handed_cities);
        let n_kept = kept.len();
        let mut merged: Vec<(u8, Order)> = kept
            .into_iter()
            .map(|o| (0, o))
            .chain(settle_orders.into_iter().chain(steer).map(|o| (1, o)))
            .chain(extra.into_iter().map(|o| (2, o)))
            .collect();
        // Added orders yield to his: drop any the validator refuses, then check again (dropping
        // frees gold and supply, so this settles).
        for _ in 0..4 {
            let list: Vec<Order> = merged.iter().map(|(_, o)| o.clone()).collect();
            let bad: BTreeSet<usize> = validate_orders(state, seat, &list)
                .into_iter()
                .map(|e| e.index)
                .filter(|i| *i >= n_kept)
                .collect();
            if bad.is_empty() {
                break;
            }
            merged = merged
                .into_iter()
                .enumerate()
                .filter(|(i, _)| !bad.contains(i))
                .map(|(_, x)| x)
                .collect();
        }
        if self.trace {
            for (k, o) in &merged {
                if *k > 0 {
                    eprintln!("T{} added({k}) {:?}", state.turn, o);
                }
            }
            if rerouted > 0 {
                eprintln!("T{} rerouted {rerouted}", state.turn);
            }
        }
        self.kept += n_kept as u32;
        self.rerouted += rerouted;
        self.steered += merged.iter().filter(|(k, _)| *k == 1).count() as u32;
        self.hard_orders += merged.iter().filter(|(k, _)| *k == 2).count() as u32;
        merged.into_iter().map(|(_, o)| o).collect()
    }

    fn report(&self) -> Value {
        let mut reasons: Vec<(&String, &u32)> = self.reasons.iter().collect();
        reasons.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        json!({"kept": self.kept, "dropped_missing": self.dropped_missing,
            "dropped_invalid": self.dropped_invalid, "dropped_then": self.dropped_then,
            "rerouted": self.rerouted, "salvaged": self.salvaged,
            "research_steered": self.research_steered,
            "defence_turns": self.defence_turns, "defence_overrides": self.defence_overrides, "hard_orders": self.hard_orders,
            "steered": self.steered, "handed_unit_turns": self.handed_unit_turns,
            "handed_city_turns": self.handed_city_turns, "handed_units": self.handed_units.len(),
            "handed_cities": self.handed_cities.len(),
            "invalid_reasons": reasons.into_iter().take(6).map(|(r, n)| json!([r, n])).collect::<Vec<_>>()})
    }
}

#[derive(Default)]
struct AirBuildCounts {
    seat_bombers: u32,
    seat_fighters: u32,
    seat_first_bomber_turn: Option<u32>,
    ai_bombers: u32,
    ai_fighters: u32,
    ai_air_defence: u32,
    seat_air_upgraded: u32,
    ai_air_upgraded: u32,
}

impl AirBuildCounts {
    /// Count new aircraft/Air Defence builds from `ProductionCompleted` alone: `BuyItem` emits
    /// `ItemBought` and then calls `complete_item`, which also emits `ProductionCompleted`.
    fn record_event(&mut self, event: &Event, seat: PlayerId, turn: u32) {
        match event {
            Event::ProductionCompleted { owner, item, .. } => match item {
                ProductionItem::Unit { unit } if data::is_bomber(*unit) => {
                    if *owner == seat {
                        self.seat_bombers += 1;
                        self.seat_first_bomber_turn.get_or_insert(turn);
                    } else {
                        self.ai_bombers += 1;
                    }
                }
                ProductionItem::Unit { unit } if data::is_fighter(*unit) => {
                    if *owner == seat {
                        self.seat_fighters += 1;
                    } else {
                        self.ai_fighters += 1;
                    }
                }
                ProductionItem::Building {
                    building: BuildingKind::AirDefence,
                } if *owner != seat => {
                    self.ai_air_defence += 1;
                }
                _ => {}
            },
            Event::UnitUpgraded { owner, to, .. } if data::is_aircraft(*to) => {
                if *owner == seat {
                    self.seat_air_upgraded += 1;
                    if data::is_bomber(*to) {
                        self.seat_first_bomber_turn.get_or_insert(turn);
                    }
                } else {
                    self.ai_air_upgraded += 1;
                }
            }
            _ => {}
        }
    }
}

/// The contested-air measurements (#2195): what the bomber seat ordered and lost, and what the
/// other seats held against it.
#[derive(Default)]
struct AirContest {
    /// The first turn played on which the seat knew Air Power.
    seat_air_power_turn: Option<u32>,
    seat_strikes_ordered: u32,
    /// The most Bombers the seat based at once.
    seat_bombers_max: u32,
    /// The most Bombers the seat based at once within 30 turns of learning Air Power.
    seat_bombers_30t: u32,
    /// Bombers the seat lost in all, and those of them lost with a city that fell that turn
    /// (the rest were shot down).
    seat_bombers_lost: u32,
    seat_bombers_lost_with_city: u32,
    seat_cities: BTreeMap<legatum_core::CityId, Hex>,
    /// Damage in the duels that met the seat's strikes: to its aircraft, and to the interceptor.
    seat_duel_damage_taken: i64,
    seat_duel_damage_dealt: i64,
    ai_fighters_lost: u32,
    /// True Fighters (not Biplanes) in the other seats' hangars: most at once, at the end, and
    /// summed over the turns since the seat knew Air Power.
    ai_fighters_max: u32,
    ai_fighters_end: u32,
    ai_fighter_turns: u32,
    air_turns: u32,
    /// Oil supplied to, and left spare by, the other living seats, summed over those turns.
    ai_oil_supplied: i64,
    ai_oil_spare: i64,
    ai_player_turns: u32,
    /// Per other seat, the first turn played on which it knew Air Power.
    ai_air_power_turn: BTreeMap<u8, u32>,
}

impl AirContest {
    fn before(&mut self, state: &GameState, seat: PlayerId, seat_orders: &[Order]) {
        if self.seat_air_power_turn.is_none()
            && state.player(seat).techs.contains(&TechId::AirPower)
        {
            self.seat_air_power_turn = Some(state.turn);
        }
        for p in state.players.iter().filter(|p| p.alive && p.id != seat) {
            if p.techs.contains(&TechId::AirPower) {
                self.ai_air_power_turn.entry(p.id.0).or_insert(state.turn);
            }
        }
        self.seat_cities = state.cities_of(seat).map(|c| (c.id, c.pos)).collect();
        self.seat_strikes_ordered += seat_orders
            .iter()
            .filter(|o| matches!(o, Order::AirStrike { .. }))
            .count() as u32;
    }

    fn after(&mut self, next: &GameState, seat: PlayerId, events: &[Event]) {
        for e in events {
            if let Event::Battle {
                attacker_owner,
                air_strike: true,
                ranged: false,
                damage_to_attacker,
                damage_to_defender,
                ..
            } = e
                && *attacker_owner == seat
            {
                self.seat_duel_damage_taken += i64::from(*damage_to_attacker);
                self.seat_duel_damage_dealt += i64::from(*damage_to_defender);
            }
            if let Event::UnitDestroyed {
                owner,
                unit_kind,
                at,
                ..
            } = e
            {
                if *owner == seat && data::is_bomber(*unit_kind) {
                    self.seat_bombers_lost += 1;
                    let fell = self.seat_cities.iter().any(|(id, pos)| {
                        pos == at && next.cities.get(id).is_none_or(|c| c.owner != seat)
                    });
                    self.seat_bombers_lost_with_city += u32::from(fell);
                } else if *owner != seat
                    && data::is_fighter(*unit_kind)
                    && *unit_kind != UnitKind::Biplane
                {
                    self.ai_fighters_lost += 1;
                }
            }
        }
        let bombers = next
            .aircraft
            .iter()
            .filter(|a| data::is_bomber(a.kind))
            .filter(|a| next.cities.get(&a.city).is_some_and(|c| c.owner == seat))
            .count() as u32;
        self.seat_bombers_max = self.seat_bombers_max.max(bombers);
        if self
            .seat_air_power_turn
            .is_some_and(|t| next.turn <= t.saturating_add(30))
        {
            self.seat_bombers_30t = self.seat_bombers_30t.max(bombers);
        }
        let fighters = legatum_sim::air_guard::defender_fighters(next, seat);
        self.ai_fighters_max = self.ai_fighters_max.max(fighters);
        self.ai_fighters_end = fighters;
        if self.seat_air_power_turn.is_none() {
            return;
        }
        self.ai_fighter_turns += fighters;
        self.air_turns += 1;
        for p in next.players.iter().filter(|p| p.alive && p.id != seat) {
            let oil = legatum_core::Resource::Oil;
            self.ai_oil_supplied += i64::from(legatum_core::resources::supplied(next, p.id, oil));
            self.ai_oil_spare += i64::from(legatum_core::resources::spare(next, p.id, oil, None));
            self.ai_player_turns += 1;
        }
    }

    fn report(&self, captures: &[Value]) -> Value {
        let since = self.seat_air_power_turn;
        let captured_after = since.map(|t| {
            captures
                .iter()
                .filter(|c| c[0].as_u64().is_some_and(|turn| turn >= u64::from(t)))
                .count()
        });
        json!({"seat_air_power_turn": since,
            "seat_strikes_ordered": self.seat_strikes_ordered,
            "seat_bombers_max": self.seat_bombers_max,
            "seat_bombers_30t": self.seat_bombers_30t,
            "seat_bombers_lost": self.seat_bombers_lost,
            "seat_bombers_lost_with_city": self.seat_bombers_lost_with_city,
            "seat_duel_damage_taken": self.seat_duel_damage_taken,
            "seat_duel_damage_dealt": self.seat_duel_damage_dealt,
            "seat_captures_after_air_power": captured_after,
            "ai_fighters_lost": self.ai_fighters_lost,
            "ai_fighters_max": self.ai_fighters_max,
            "ai_fighters_end": self.ai_fighters_end,
            "ai_fighter_turns": self.ai_fighter_turns,
            "air_turns": self.air_turns,
            "ai_oil_supplied": self.ai_oil_supplied,
            "ai_oil_spare": self.ai_oil_spare,
            "ai_player_turns": self.ai_player_turns,
            "ai_air_power_turn": self.ai_air_power_turn})
    }
}

/// One `HILL_OIL` line: where the seat's Oil is this turn, before its orders resolve.
fn oil_trace_line(state: &GameState, seat: PlayerId, orders: &[Order]) -> Value {
    use legatum_core::resources::{self, SupplyUser};
    let oil = legatum_core::Resource::Oil;
    let player = state.player(seat);
    let mut held: BTreeMap<String, u32> = BTreeMap::new();
    for (user, r) in resources::current_users(state, seat) {
        if r != oil {
            continue;
        }
        let name = match user {
            SupplyUser::Building { building, .. } => format!("{building:?}"),
            SupplyUser::Siege { .. } => "Siege".to_string(),
            SupplyUser::Unit { unit } | SupplyUser::Machines { unit } => state
                .units
                .get(&unit)
                .map(|u| format!("{:?}", u.kind))
                .or_else(|| {
                    state
                        .aircraft
                        .iter()
                        .find(|a| a.id == unit)
                        .map(|a| format!("{:?}", a.kind))
                })
                .unwrap_or_default(),
        };
        *held.entry(name).or_default() += 1;
    }
    let mut building: BTreeMap<String, u32> = BTreeMap::new();
    for (_, item) in resources::reserved(state, seat, oil, None) {
        let name = match item {
            ProductionItem::Unit { unit } => format!("{unit:?}"),
            ProductionItem::Building { building } => format!("{building:?}"),
            other => format!("{other:?}"),
        };
        *building.entry(name).or_default() += 1;
    }
    let deposits: Vec<_> = resources::deposits(state, seat)
        .into_iter()
        .filter(|d| d.resource == oil)
        .collect();
    // Oil the seat can see on tiles it does not own, within 3 tiles of one of its cities.
    let near_unowned = state
        .map
        .tiles
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            t.resource == Some(oil)
                && t.owner != Some(seat)
                && resources::known_to(state.setup.rule_experiments, oil, &player.techs)
                && state
                    .cities_of(seat)
                    .any(|c| c.pos.distance(state.map.hex_at(*i)) <= 3)
        })
        .map(|(i, t)| {
            let h = state.map.hex_at(i);
            // For a free tile: the Gold price from the cheapest city that may buy it now.
            let price = state
                .cities_of(seat)
                .filter(|c| legatum_core::rules::cities::buy_candidates(state, c).contains(&h))
                .map(|c| legatum_core::rules::cities::tile_price(c, h))
                .min();
            format!(
                "{},{}:{}{}",
                h.q,
                h.r,
                t.owner.map_or("free".into(), |o| format!("p{}", o.0)),
                price.map_or(String::new(), |p| format!(":{p}g"))
            )
        })
        .collect::<Vec<_>>();
    let wells = state
        .cities_of(seat)
        .filter(|c| {
            matches!(c.producing, Some(ProductionItem::Improvement { improvement, .. })
                if format!("{improvement:?}").contains("Oil"))
        })
        .count();
    let asks: Vec<String> = orders
        .iter()
        .filter_map(|o| match o {
            Order::SetProduction { item, .. }
                if resources::item_need_for(player, *item) == Some(oil)
                    || format!("{item:?}").contains("Oil") =>
            {
                Some(format!("build {item:?}"))
            }
            Order::BuyItem { item, .. }
                if resources::item_need_for(player, *item) == Some(oil)
                    || format!("{item:?}").contains("Oil") =>
            {
                Some(format!("buy {item:?}"))
            }
            Order::UpgradeUnit { unit, .. } => state
                .units
                .get(unit)
                .filter(|u| resources::upgrade_need(u.kind) == Some(oil))
                .map(|u| format!("upgrade {:?}", u.kind)),
            Order::DisbandUnit { unit } => state
                .units
                .get(unit)
                .filter(|u| resources::unit_need(u.kind) == Some(oil))
                .map(|u| format!("disband {:?}", u.kind)),
            _ => None,
        })
        .collect();
    let knows = |t: TechId| player.techs.contains(&t);
    json!({
        "t": state.turn,
        "cities": state.cities_of(seat).count(),
        "gold": player.gold,
        "techs": [knows(TechId::Combustion), knows(TechId::Flight), knows(TechId::AirPower)],
        "researching": player.researching,
        "supplied": resources::supplied(state, seat, oil),
        "lease": resources::net_resource_transfer(state, seat, oil),
        "in_use": resources::in_use(state, seat, oil),
        "spare": resources::spare(state, seat, oil, None),
        "held": held,
        "building": building,
        "deposits": deposits.len(),
        "unimproved": deposits.iter().filter(|d| !d.mined).map(|d| format!("{},{}", d.at.q, d.at.r)).collect::<Vec<_>>(),
        "blocked": deposits.iter().filter(|d| d.blocked).count(),
        "wells_under_way": wells,
        "near_unowned": near_unowned,
        "orders": asks,
        "army": state.units_of(seat).filter(|u| legatum_core::rules::is_military(u.kind)).count(),
    })
}

fn play(snap: &Snapshot, args: &Args, arm: &(String, Option<AiParams>), salt: u64) -> Value {
    let mut state = snap.state.clone();
    let seat = args.seat;
    if std::env::var("HILL_TRACE").is_ok() {
        legatum_ai::buy_trace::enable();
    }
    if salt != 0 {
        state.dice_seed = Some(salted(state.setup.seed, salt ^ 0xD1CE));
    }
    let hybrid = args.mode == "hybrid";
    let seat_ai = args.mode != "tape" && !hybrid;
    let mut hy = Hybrid {
        trace: std::env::var("HYBRID_TRACE").is_ok_and(|v| v == salt.to_string()),
        defend: args.hybrid_defend,
        ..Hybrid::default()
    };
    if seat_ai {
        state.players[seat.0 as usize].is_human = false;
        if let Some(p) = state.setup.players.get_mut(seat.0 as usize) {
            p.is_human = false;
            p.difficulty = AiDifficulty::Hard;
        }
    }
    let mut guard = args.air_guard.get(&arm.0).map(|(cap, parts)| {
        let mut g = legatum_sim::air_guard::AirGuard::new(*cap);
        g.parts = *parts;
        g
    });
    let mut contest = AirContest::default();
    let rusher = (args.mode == "storm").then(|| legatum_wasm::rusher::Rusher {
        player: seat,
        wars: vec![legatum_wasm::rusher::RusherWar {
            against: args.victim.unwrap(),
            turn: args.war_turn.unwrap_or(args.branch),
        }],
        storm: args.storm,
        target: args.victim,
    });
    let mut brains: BTreeMap<PlayerId, ScriptedBrain> = state
        .players
        .iter()
        .filter(|p| p.alive && (p.id != seat || seat_ai || hybrid))
        .map(|p| {
            let use_arm = if p.id == seat {
                args.seat_arm.seat_uses_arm(seat_ai)
            } else {
                args.seat_arm.others_use_arm()
            };
            let params = if use_arm { arm.1.as_ref() } else { None };
            let difficulty = if p.id == seat {
                AiDifficulty::Hard
            } else {
                args.rival_difficulty
            };
            let mut b = brain_at(&state, p.id, params, salt, difficulty);
            if let Some(m) = snap.memory.get(&p.id) {
                b.restore_opponent_memory(m.clone());
            }
            (p.id, b)
        })
        .collect();
    let seat_policy = if args.mode == "tape" {
        "tape"
    } else if hybrid {
        "hybrid+shipped_air"
    } else if args.seat_arm.seat_uses_arm(seat_ai) && arm.1.is_some() {
        "arm"
    } else {
        "shipped"
    };
    let other_policy = if args.seat_arm.others_use_arm() && arm.1.is_some() {
        "arm"
    } else {
        "shipped"
    };
    let recorded = &snap.orders;
    let n = state.players.len();
    let mut founded = vec![0u32; n];
    let mut captures: Vec<Value> = Vec::new();
    let mut losses: Vec<Value> = Vec::new();
    let mut misfires = 0u32;
    let mut misfire_turns: BTreeMap<u32, u32> = BTreeMap::new();
    let mut seat_orders = 0u32;
    let mut report: Option<Value> = None;
    let mut wars: Vec<Value> = Vec::new();
    // Air war counters: [seat strikes landed, seat strikes intercepted, AI strikes landed,
    // AI strikes intercepted, AI aircraft at most at once, AI aircraft at the end].
    let mut air = [0u32; 6];
    let mut air_builds = AirBuildCounts {
        seat_first_bomber_turn: state
            .aircraft
            .iter()
            .any(|a| {
                data::is_bomber(a.kind)
                    && state.cities.get(&a.city).is_some_and(|c| c.owner == seat)
            })
            .then_some(state.turn),
        ..AirBuildCounts::default()
    };
    let science_observer = args
        .science_trace
        .as_ref()
        .and_then(|(s, name, observer)| (*s == salt && *name == arm.0).then_some(*observer));
    if let Some(observer) = science_observer {
        assert!(
            brains.contains_key(&observer),
            "science trace observer has no living AI brain at branch"
        );
    }
    let mut seat_cities_at: BTreeMap<u32, usize> = BTreeMap::new();
    while !state.finished && state.turn <= args.end {
        let turn = state.turn;
        if turn.is_multiple_of(25) {
            seat_cities_at.insert(turn, state.cities_of(seat).count());
        }
        if args.report == Some(turn) {
            report = Some(report_line(&state, &founded));
        }
        // Screen (env HS_TECH): every AI gets his technologies each turn (tech-parity arm).
        if std::env::var("HS_TECH").is_ok() {
            let his: Vec<_> = state.player(seat).techs.iter().copied().collect();
            let ai_ids: Vec<PlayerId> = state
                .players
                .iter()
                .filter(|p| p.alive && p.id != seat)
                .map(|p| p.id)
                .collect();
            let mut ev = Vec::new();
            for id in &ai_ids {
                for t in &his {
                    if !state.player(*id).techs.contains(t) {
                        legatum_core::eras::learn(&mut state, *id, *t, &mut ev);
                    }
                }
            }
        }
        // Diagnosis (env HS_VP=salt): every seat's VP by source and cities, each turn.
        if std::env::var("HS_VP").is_ok_and(|v| v == salt.to_string()) {
            for p in state.players.iter().filter(|p| p.alive) {
                let cities: Vec<_> = state.cities_of(p.id).map(|c| c.name.clone()).collect();
                eprintln!(
                    "HSV s{salt} T{turn} P{} vp={:?} cities={:?}",
                    p.id.0,
                    legatum_core::scoring::vp(&state, p.id),
                    cities
                );
            }
        }
        let mut orders = legatum_wasm::session::OrderMap::new();
        let mut hard_seat = Vec::new();
        for (id, b) in brains.iter_mut() {
            if !state.player(*id).alive {
                continue;
            }
            let view = ai_view(&state, *id);
            let mut o = b.orders(&view);
            if science_observer == Some(*id) {
                let memory = b.opponent_memory().expect("scripted brain memory");
                eprintln!("HILL_SCIENCE {}", science_trace_line(&view, &memory, &o));
            }
            if *id == seat && args.mode == "quiet" {
                o.retain(|x| !matches!(x, Order::DeclareWar { .. }));
            }
            if *id == seat && hybrid {
                hard_seat = o;
                continue;
            }
            if *id != seat
                && let Some(g) = guard.as_mut()
            {
                o = g.orders(&state, seat, *id, o);
            }
            orders.insert(*id, o);
        }
        if state.player(seat).alive && !seat_ai {
            let o = recorded.get(&turn).cloned().unwrap_or_default();
            seat_orders += o.len() as u32;
            let mut o = if hybrid {
                hy.orders(&state, seat, snap.recorded.get(&turn), &o, hard_seat)
            } else {
                o
            };
            if args.seat_no_strike.contains(&arm.0) {
                o.retain(|x| !matches!(x, Order::AirStrike { .. }));
            }
            orders.insert(seat, o);
        }
        if let Some(r) = &rusher {
            legatum_wasm::rusher::apply(&mut orders, &state, r);
        }
        // `HILL_TRACE=<salt>:<arm>:<city name>`: that city each turn (holder, HP, build, garrison
        // nearby, the holder's orders for it and its Gold) on stderr.
        if let Ok(spec) = std::env::var("HILL_TRACE") {
            let mut it = spec.splitn(3, ':');
            let (ts, ta, tc) = (
                it.next().unwrap_or(""),
                it.next().unwrap_or(""),
                it.next().unwrap_or(""),
            );
            if ts == salt.to_string()
                && ta == arm.0
                && let Some(c) = state.cities.values().find(|c| c.name == tc)
            {
                let near: Vec<_> = state
                    .units
                    .values()
                    .filter(|u| u.pos.distance(c.pos) <= 3)
                    .map(|u| {
                        format!(
                            "p{}:{:?}@{}hp{}",
                            u.owner.0,
                            u.kind,
                            u.pos.distance(c.pos),
                            u.hp
                        )
                    })
                    .collect();
                let mine: Vec<_> = orders
                    .get(&c.owner)
                    .map(|v| {
                        v.iter()
                            .filter(|o| {
                                scope(o) == Scope::City(c.id.0)
                                    || matches!(
                                        o,
                                        Order::BuyItem { .. } | Order::UpgradeUnit { .. }
                                    )
                            })
                            .map(|o| format!("{o:?}"))
                            .collect()
                    })
                    .unwrap_or_default();
                eprintln!(
                    "TRACE T{turn} {} owner p{} hp {} pop {} producing {:?} stored {} queue {:?} gold {} walls {} | near {:?} | orders {:?}",
                    c.name,
                    c.owner.0,
                    c.hp,
                    c.population,
                    c.producing,
                    c.production_stored,
                    c.production_queue,
                    state.player(c.owner).gold,
                    c.buildings
                        .iter()
                        .any(|b| format!("{b:?}").contains("Wall")),
                    near,
                    mine
                );
            }
        }
        if std::env::var("HILL_TRACE").is_ok() {
            for t in legatum_ai::buy_trace::take() {
                eprintln!(
                    "BUY T{turn} p{} city {} {:?} pass {}",
                    t.player.0,
                    state.cities.get(&t.city).map_or("?", |c| c.name.as_str()),
                    t.item,
                    t.pass
                );
            }
        }
        // `HILL_OIL=<salt>:<arm>`: the seat's Oil each turn (supply, what holds it, deposits,
        // air techs, and this turn's orders that take or add Oil) on stderr.
        if std::env::var("HILL_OIL").is_ok_and(|v| v == format!("{salt}:{}", arm.0)) {
            eprintln!(
                "HILL_OIL {}",
                oil_trace_line(&state, seat, orders.get(&seat).map_or(&[], Vec::as_slice))
            );
        }
        contest.before(&state, seat, orders.get(&seat).map_or(&[], Vec::as_slice));
        let (next, events) = resolve_turn(&state, &orders);
        contest.after(&next, seat, &events);
        let name = |c: &legatum_core::CityId| next.cities.get(c).map(|c| c.name.clone());
        let ai_planes = next
            .aircraft
            .iter()
            .filter(|a| next.cities.get(&a.city).is_some_and(|c| c.owner != seat))
            .count() as u32;
        air[4] = air[4].max(ai_planes);
        air[5] = ai_planes;
        for e in &events {
            if let Event::Battle {
                attacker_owner,
                air_strike: true,
                ranged,
                ..
            } = e
            {
                let i = usize::from(*attacker_owner != seat) * 2 + usize::from(!*ranged);
                air[i] += 1;
            }
            air_builds.record_event(e, seat, turn);
            match e {
                Event::CityCaptured { city, from, to, .. } if *to == seat => {
                    captures.push(json!([turn, from.0, city.0, name(city)]));
                }
                Event::CityCaptured { city, from, to, .. } if *from == seat => {
                    losses.push(json!([turn, to.0, city.0, name(city)]));
                }
                // A Celtic sack (or an ordered Raze) burns the city without a capture.
                Event::CityRazed { city, from, by, .. } if *from == seat && *by != seat => {
                    let n = state.cities.get(city).map(|c| c.name.clone());
                    losses.push(json!([turn, by.0, city.0, n, "razed"]));
                }
                Event::CityFounded { owner, .. } => founded[owner.0 as usize] += 1,
                Event::OrderFailed { player, .. } if *player == seat && !seat_ai => {
                    misfires += 1;
                    *misfire_turns.entry(turn).or_default() += 1;
                }
                Event::WarDeclared { relation }
                    if relation.declarers.contains(&state.team_of(seat)) =>
                {
                    wars.push(json!([turn, relation.a.0, relation.b.0]));
                }
                _ => {}
            }
        }
        state = next;
    }
    if report.is_none() && args.report.is_some_and(|r| r >= state.turn) {
        report = Some(report_line(&state, &founded));
    }
    let seat_team = state.team_of(seat);
    json!({"mode": args.mode, "branch": args.branch, "arm": arm.0, "salt": salt,
        "end": state.turn, "finished": state.finished,
        "winner": state.winner.map(|t| t.0), "seat_won": state.winner == Some(seat_team),
        "win_turn": if state.finished { Some(state.turn - 1) } else { None },
        "captures": captures, "losses": losses, "seat_wars": wars,
        "misfires": misfires, "seat_orders": seat_orders,
        "misfire_first": misfire_turns.keys().next(),
        "seat_cities": state.cities_of(seat).count(),
        "seat_cities_at": seat_cities_at,
        "seat_vp": legatum_core::scoring::vp_total(&state, seat),
        "cities": state.players.iter().map(|p| state.cities_of(p.id).count()).collect::<Vec<_>>(),
        "city_owner": state.cities.values().map(|c| (c.id.0, c.owner.0)).collect::<BTreeMap<_, _>>(),
        "founded": founded,
        "air": air,
        "air_detail": {
            "seat_bombers_built": air_builds.seat_bombers,
            "seat_fighters_built": air_builds.seat_fighters,
            "seat_first_bomber_turn": air_builds.seat_first_bomber_turn,
            "ai_bombers_built": air_builds.ai_bombers,
            "ai_fighters_built": air_builds.ai_fighters,
            "ai_air_defence_built": air_builds.ai_air_defence,
            "seat_air_upgraded": air_builds.seat_air_upgraded,
            "ai_air_upgraded": air_builds.ai_air_upgraded,
        },
        "air_contest": contest.report(&captures),
        "air_guard": guard.map(|g| json!(g.stats)),
        "seat_policy": seat_policy,
        "other_policy": other_policy,
        "hybrid": hybrid.then(|| hy.report()),
        "report": report})
}

fn main() {
    let mut args = parse_args();
    let snap = if args.game.is_empty() {
        let tape = Tape::from_json(&std::fs::read_to_string(&args.tape).expect("read tape"))
            .expect("tape");
        if !args.extract.is_empty() {
            extract(&tape, &args);
            return;
        }
        let mut snap = warm(&tape, &args);
        look_ahead_wars(&mut snap.recorded);
        snap
    } else {
        load_game(&mut args)
    };
    eprintln!("hill_suite: warmed to T{} ({})", snap.state.turn, args.mode);
    let jobs: Vec<(usize, u64)> = (0..args.arms.len())
        .flat_map(|a| (args.salt_start..args.salt_start + args.salts).map(move |s| (a, s)))
        // `HILL_ONLY_SALT=<s>`: play just that salt (traces).
        .filter(|&(_, s)| std::env::var("HILL_ONLY_SALT").map_or(true, |v| v == s.to_string()))
        .collect();
    let rows: Vec<Value> = jobs
        .par_iter()
        .map(|&(a, s)| play(&snap, &args, &args.arms[a], s))
        .collect();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args.out).unwrap());
    for r in &rows {
        writeln!(out, "{r}").unwrap();
    }
    eprintln!("hill_suite: {} runs -> {}", rows.len(), args.out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_ai::threat::RivalThreat;
    use legatum_core::{GameSetup, experiments::FactionRule};

    fn science_view() -> PlayerView {
        let mut setup = GameSetup::all_ai(4);
        setup.players.truncate(3);
        setup.players[1].faction = Faction::Athens;
        setup.players[2].faction = Faction::Sparta;
        player_view(&legatum_core::new_game(&setup), PlayerId(0))
    }

    #[test]
    fn science_trace_keeps_realized_income_and_city_capacity_separate() {
        let mut view = science_view();
        let memory = OpponentMemory::default();
        view.players[1].cities = 7;
        view.players[1].science = 16;
        let wide = science_trace_line(&view, &memory, &[]);
        assert_eq!(
            wide["observer_science"],
            view.economy.science_per_turn.total
        );
        assert_eq!(wide["rivals"][0]["vp"], 0);
        assert_eq!(wide["rivals"][0]["science"], 16);
        assert_eq!(wide["rivals"][0]["nominal_lyceum_city_base_edge"], 14);
        assert!(wide["rivals"][0]["known_land_distance"].is_null());

        view.players[1].cities = 2;
        view.players[1].science = 65;
        let tall = science_trace_line(&view, &memory, &[]);
        assert_eq!(tall["rivals"][0]["science"], 65);
        assert_eq!(tall["rivals"][0]["nominal_lyceum_city_base_edge"], 4);

        view.players[1].cities = 1;
        view.players[1].science = 2;
        let weak = science_trace_line(&view, &memory, &[]);
        assert_eq!(weak["rivals"][0]["science"], 2);
        assert_eq!(weak["rivals"][0]["nominal_lyceum_city_base_edge"], 2);

        view.rule_experiments
            .faction_rules_off
            .insert(FactionRule::AthensLyceum);
        let ablated = science_trace_line(&view, &memory, &[]);
        assert_eq!(ablated["rivals"][0]["science"], 2);
        assert_eq!(ablated["rivals"][0]["nominal_lyceum_city_base_edge"], 0);
    }

    #[test]
    fn science_trace_reports_existing_military_danger_without_reclassifying_athens() {
        let mut view = science_view();
        view.players[1].science = 70;
        view.players[1].cities = 6;
        let mut memory = OpponentMemory::default();
        memory.assessments.threats.scores.insert(
            PlayerId(2),
            RivalThreat {
                rival: PlayerId(2),
                score: 81,
                eliminations: 0,
                recent_captures: 0,
                captures: 0,
                wars_declared: 1,
                cities: 1,
                city_growth: 0,
                near_army: 64,
                near_army_trend: 20,
                proximity: 100,
                busy_elsewhere: false,
                race: 0,
            },
        );
        let row = science_trace_line(&view, &memory, &[]);
        assert!(row["rivals"][0]["shipped_threat"].is_null());
        assert_eq!(row["rivals"][1]["nominal_lyceum_city_base_edge"], 0);
        assert_eq!(row["rivals"][1]["shipped_threat"]["near_army"], 64);
        assert_eq!(row["rivals"][1]["shipped_threat"]["wars_declared"], 1);
        assert_eq!(row["planned_declarations"], json!([]));

        // The same public record does not turn into a route or target when no rival map
        // observations are supplied. The only spatial read is the existing brain assessment.
        view.cities.retain(|c| c.owner == view.me);
        view.units.retain(|u| u.owner == view.me);
        assert_eq!(science_trace_line(&view, &memory, &[]), row);
    }

    #[test]
    fn recorded_state_drops_only_retired_extra_supply() {
        let state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(1));
        let mut historical = serde_json::to_value(&state).unwrap();
        historical["players"][0]["supply"] = json!([
            {"user": {"kind": "unit", "unit": 1}, "resource": "Iron", "since": 1},
            {"user": {"kind": "extra", "unit": 1}, "resource": "Oil", "since": 1}
        ]);
        let loaded = recorded_state(&historical.to_string(), None);
        let mut expected = historical;
        expected["players"][0]["supply"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert_eq!(serde_json::to_value(loaded).unwrap(), expected);
    }

    #[test]
    fn seat_arm_modes_isolate_bomber_seat_and_defenders() {
        assert!(!SeatArm::Off.seat_uses_arm(true));
        assert!(!SeatArm::Off.seat_uses_arm(false));
        assert!(SeatArm::Off.others_use_arm());

        assert!(SeatArm::On.seat_uses_arm(true));
        assert!(!SeatArm::On.seat_uses_arm(false));
        assert!(SeatArm::On.others_use_arm());

        assert!(SeatArm::Only.seat_uses_arm(true));
        assert!(!SeatArm::Only.seat_uses_arm(false));
        assert!(!SeatArm::Only.others_use_arm());
    }

    #[test]
    fn purchased_fighter_emitting_both_bought_and_completed_counts_once() {
        let mut counts = AirBuildCounts::default();
        let fighter = ProductionItem::Unit {
            unit: UnitKind::Fighter,
        };
        let city = legatum_core::CityId(1);
        let ai = PlayerId(2);
        let seat = PlayerId(0);
        // Buying an aircraft emits ItemBought followed by ProductionCompleted.
        counts.record_event(
            &Event::ItemBought {
                city,
                owner: ai,
                item: fighter,
                gold: 600,
            },
            seat,
            160,
        );
        counts.record_event(
            &Event::ProductionCompleted {
                city,
                owner: ai,
                item: fighter,
            },
            seat,
            160,
        );
        assert_eq!(counts.ai_fighters, 1);
        assert_eq!(counts.ai_air_upgraded, 0);
    }
}
