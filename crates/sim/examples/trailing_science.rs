//! Paired measurement and diagnostics for trailing-AI science, Library/University adoption,
//! era lag behind the leader, and late-game score spread (Issue #367).
//!
//! Usage:
//!   trailing_science --arm LABEL[:gene=v,...] [--arm ...] [--games N] [--seed S]
//!                    [--players 6] [--turns T] [--all-seats] [--diagnose] [--out FILE]
//!
//! The first `--arm` is the baseline every other seat plays. Without `--all-seats` only the
//! measured seat (`seed mod players`) takes an arm's genes; with it every seat does.
//! `--out` writes one JSON line per game with every seat's standing at each checkpoint and at
//! the end; a game whose turn resolution panics gets `{"arm", "seed", "panicked": true}`.

use legatum_ai::{AiParams, Brain, ScriptedBrain};
use legatum_core::data::{self, has_building};
use legatum_core::economy::player_income;
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, BuildingKind, Faction, GameSetup, GameState, Order, PlayerId, ProductionItem,
    scoring,
};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

const CHECKPOINTS: [u32; 6] = [50, 75, 100, 125, 150, 175];

struct Args {
    arms: Vec<(String, AiParams)>,
    games: u64,
    seed: u64,
    players: usize,
    turns: u32,
    all_seats: bool,
    diagnose: bool,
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
        seed: 7401,
        players: 6,
        turns: 0,
        all_seats: false,
        diagnose: false,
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
            "--all-seats" => a.all_seats = true,
            "--diagnose" => a.diagnose = true,
            "--out" => a.out = Some(v()),
            other => panic!("unknown argument {other}"),
        }
    }
    if a.arms.is_empty() {
        a.arms.push(arm("base"));
    }
    a
}

fn setup(args: &Args, game_seed: u64) -> (GameSetup, usize) {
    let mut setup = GameSetup::all_ai(game_seed);
    setup.players.truncate(args.players);
    let mut pool: Vec<Faction> = Faction::ALL.into_iter().collect();
    let mut rng = Rng::derive(game_seed, &[purpose::SETUP, 0x5A5]);
    for i in (1..pool.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        pool.swap(i, j);
    }
    let seat = (game_seed % args.players as u64) as usize;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.faction = pool[i];
        p.difficulty = AiDifficulty::Hard;
        p.is_human = false;
        p.search = false;
    }
    (setup, seat)
}

#[derive(Clone, Default)]
struct Snapshot {
    trailing_seats: u32,
    trailing_science: f64,
    trailing_era_gap: f64,
    trailing_cities: u32,
    trailing_libs: u32,
    trailing_unis: u32,
    trailing_labs: u32,
    vp_spread_mean: f64,
    vp_gap_top2: f64,
    seat_science: f64,
    seat_era_gap: f64,
    seat_cities: u32,
    seat_libs: u32,
    seat_unis: u32,
    seat_alive: bool,
}

#[derive(Clone, Default)]
struct GameResult {
    seed: u64,
    end_turn: u32,
    seat_won: bool,
    seat_vp_share: f64,
    end_vp_spread: f64,
    end_vp_gap_top2: f64,
    checkpoints: BTreeMap<u32, Snapshot>,
    end_snap: Snapshot,
    lib_beaten_by: BTreeMap<String, u32>,
    uni_beaten_by: BTreeMap<String, u32>,
    row: Value,
}

/// Every seat's standing in the true state, in seat order: the per-game record behind `--out`.
/// An eliminated seat stays in the list with `alive: false` and its cities at 0.
fn standings(state: &GameState) -> Value {
    let seats: Vec<Value> = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| {
            let has = |kind| {
                state
                    .cities
                    .values()
                    .filter(|c| c.owner == p.id && has_building(&c.buildings, kind))
                    .count()
            };
            json!({
                "alive": p.alive,
                "vp": scoring::team_vp(state, p.team),
                "era": legatum_core::eras::era_of(state, p.id),
                "science": if p.alive { player_income(state, p.id).science.total } else { 0 },
                "techs": p.techs.len(),
                "cities": state.cities.values().filter(|c| c.owner == p.id).count(),
                "libraries": has(BuildingKind::Library),
                "universities": has(BuildingKind::University),
                "labs": has(BuildingKind::ResearchLab),
            })
        })
        .collect();
    Value::Array(seats)
}

fn snapshot(state: &GameState, seat: PlayerId) -> Snapshot {
    let mut alive: Vec<(PlayerId, u32, u8, i32)> = state
        .players
        .iter()
        .filter(|p| p.alive && !p.id.is_barbarian())
        .map(|p| {
            let vp = scoring::team_vp(state, p.team);
            let era = legatum_core::eras::era_of(state, p.id);
            let sci = player_income(state, p.id).science.total;
            (p.id, vp, era, sci)
        })
        .collect();
    if alive.is_empty() {
        return Snapshot::default();
    }
    alive.sort_by_key(|&(_, vp, era, sci)| {
        (
            std::cmp::Reverse(vp),
            std::cmp::Reverse(era),
            std::cmp::Reverse(sci),
        )
    });
    let leader_vp = alive[0].1;
    let leader_era = alive.iter().map(|x| x.2).max().unwrap_or(0);
    let runner_up_vp = alive.get(1).map_or(leader_vp, |x| x.1);

    let trailing: Vec<_> = alive
        .iter()
        .copied()
        .filter(|&(_, vp, era, _)| vp < leader_vp || era < leader_era)
        .collect();
    let mut snap = Snapshot {
        vp_gap_top2: (leader_vp as f64) - (runner_up_vp as f64),
        ..Snapshot::default()
    };
    if !trailing.is_empty() {
        snap.trailing_seats = trailing.len() as u32;
        snap.trailing_science =
            trailing.iter().map(|x| x.3 as f64).sum::<f64>() / trailing.len() as f64;
        snap.trailing_era_gap = trailing
            .iter()
            .map(|x| (leader_era as f64 - x.2 as f64).max(0.0))
            .sum::<f64>()
            / trailing.len() as f64;
        let mean_trailing_vp =
            trailing.iter().map(|x| x.1 as f64).sum::<f64>() / trailing.len() as f64;
        snap.vp_spread_mean = (leader_vp as f64) - mean_trailing_vp;
        for &(pid, _, _, _) in &trailing {
            for c in state.cities.values().filter(|c| c.owner == pid) {
                snap.trailing_cities += 1;
                if has_building(&c.buildings, BuildingKind::Library) {
                    snap.trailing_libs += 1;
                }
                if has_building(&c.buildings, BuildingKind::University) {
                    snap.trailing_unis += 1;
                }
                if has_building(&c.buildings, BuildingKind::ResearchLab) {
                    snap.trailing_labs += 1;
                }
            }
        }
    }
    if let Some(&(_, _, s_era, s_sci)) = alive.iter().find(|x| x.0 == seat) {
        snap.seat_alive = true;
        snap.seat_science = s_sci as f64;
        snap.seat_era_gap = (leader_era as f64 - s_era as f64).max(0.0);
        for c in state.cities.values().filter(|c| c.owner == seat) {
            snap.seat_cities += 1;
            if has_building(&c.buildings, BuildingKind::Library) {
                snap.seat_libs += 1;
            }
            if has_building(&c.buildings, BuildingKind::University) {
                snap.seat_unis += 1;
            }
        }
    }
    snap
}

fn item_label(item: ProductionItem) -> String {
    match item {
        ProductionItem::Unit { unit } => {
            if unit == legatum_core::UnitKind::Settler {
                "Settler".into()
            } else if unit == legatum_core::UnitKind::Scout {
                "Scout".into()
            } else {
                "MilitaryUnit".into()
            }
        }
        ProductionItem::Building { building } => format!("B:{building:?}"),
        ProductionItem::Wonder { building, .. } => format!("W:{building:?}"),
        ProductionItem::Improvement { .. } => "Improvement".into(),
        ProductionItem::Project { project } => format!("P:{project:?}"),
    }
}

fn play(args: &Args, params: &AiParams, index: u64) -> GameResult {
    let game_seed = args.seed + index;
    let (setup, seat_index) = setup(args, game_seed);
    let seat = PlayerId(seat_index as u8);
    let mut state = legatum_core::new_game(&setup);
    let master = &args.arms[0].1;
    let mut brains: Vec<Box<dyn Brain>> = setup
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let id = PlayerId(i as u8);
            let seed = Rng::derive(game_seed, &[purpose::AI, id.0 as u64]).next_u64();
            let brain: Box<dyn Brain> = Box::new(ScriptedBrain::with_params(
                p.faction,
                seed,
                id,
                AiDifficulty::Hard,
                if args.all_seats || id == seat {
                    params
                } else {
                    master
                },
            ));
            brain
        })
        .collect();

    let mut res = GameResult {
        seed: game_seed,
        ..GameResult::default()
    };
    let max_turns = if args.turns > 0 {
        args.turns
    } else {
        data::DEFAULT_TURN_LIMIT
    };
    let mut checkpoint_rows = serde_json::Map::new();
    let mut eliminated_turn: Option<u32> = None;

    // A drawn game is finished with no winner; resolving it again never advances the turn.
    while !state.finished && state.turn < max_turns {
        if CHECKPOINTS.contains(&state.turn) {
            res.checkpoints.insert(state.turn, snapshot(&state, seat));
            checkpoint_rows.insert(state.turn.to_string(), standings(&state));
        }
        let mut all_orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (i, brain) in brains.iter_mut().enumerate() {
            let pid = PlayerId(i as u8);
            if !state.player(pid).alive {
                continue;
            }
            let view = legatum_core::player_view(&state, pid);
            let orders = brain.orders(&view);
            if args.diagnose
                && state.turn >= 60
                && state.turn <= 180
                && state.turn.is_multiple_of(5)
            {
                let my_pub = view.players.iter().find(|p| p.id == pid);
                let max_vp = view
                    .players
                    .iter()
                    .filter(|p| p.alive)
                    .map(|p| p.vp)
                    .max()
                    .unwrap_or(0);
                let max_era = view
                    .players
                    .iter()
                    .filter(|p| p.alive)
                    .map(|p| p.era)
                    .max()
                    .unwrap_or(0);
                let is_trailing = my_pub.is_some_and(|m| m.vp < max_vp || m.era < max_era);
                if is_trailing {
                    for c in view.cities.iter().filter(|c| c.owner == pid) {
                        let Some(d) = &c.detail else { continue };
                        let has_lib_opt = d.options.iter().any(|o| {
                            o.item
                                == ProductionItem::Building {
                                    building: BuildingKind::Library,
                                }
                        });
                        let has_uni_opt = d.options.iter().any(|o| {
                            o.item
                                == ProductionItem::Building {
                                    building: BuildingKind::University,
                                }
                        });
                        if !has_lib_opt && !has_uni_opt {
                            continue;
                        }
                        let chosen = orders
                            .iter()
                            .find_map(|o| match *o {
                                Order::SetProduction { city, item } if city == c.id => Some(item),
                                _ => None,
                            })
                            .or(d.producing);
                        if let Some(item) = chosen {
                            if has_lib_opt
                                && item
                                    != (ProductionItem::Building {
                                        building: BuildingKind::Library,
                                    })
                            {
                                *res.lib_beaten_by.entry(item_label(item)).or_default() += 1;
                            }
                            if has_uni_opt
                                && item
                                    != (ProductionItem::Building {
                                        building: BuildingKind::University,
                                    })
                            {
                                *res.uni_beaten_by.entry(item_label(item)).or_default() += 1;
                            }
                        }
                    }
                }
            }
            all_orders.insert(pid, orders);
        }
        let (next, _events) = legatum_core::resolve_turn(&state, &all_orders);
        if eliminated_turn.is_none() && !next.player(seat).alive {
            eliminated_turn = Some(next.turn);
        }
        state = next;
    }

    res.end_turn = state.turn;
    let my_team = state.player(seat).team;
    res.seat_won = state.winner == Some(my_team);
    let my_vp = scoring::team_vp(&state, my_team) as f64;
    let total_vp: f64 = state
        .players
        .iter()
        .filter(|p| !p.id.is_barbarian())
        .map(|p| scoring::team_vp(&state, p.team) as f64)
        .sum();
    res.seat_vp_share = if total_vp > 0.0 {
        my_vp / total_vp
    } else {
        0.0
    };
    res.end_snap = snapshot(&state, seat);
    res.end_vp_spread = res.end_snap.vp_spread_mean;
    res.end_vp_gap_top2 = res.end_snap.vp_gap_top2;
    res.row = json!({
        "seed": game_seed,
        "seat": seat.0,
        "all_seats": args.all_seats,
        "factions": setup.players.iter().map(|p| format!("{:?}", p.faction)).collect::<Vec<_>>(),
        "end_turn": state.turn,
        "finished": state.finished,
        "drawn": state.finished && state.winner.is_none(),
        "won": res.seat_won,
        "winner_seats": state
            .players
            .iter()
            .filter(|p| !p.id.is_barbarian() && state.winner == Some(p.team))
            .map(|p| p.id.0)
            .collect::<Vec<_>>(),
        "eliminated_turn": eliminated_turn,
        "checkpoints": checkpoint_rows,
        "end": standings(&state),
        "state_hash": format!("{:016x}", state.hash()),
    });
    res
}

fn mean(xs: impl Iterator<Item = f64>) -> f64 {
    let mut sum = 0.0;
    let mut n = 0usize;
    for x in xs {
        sum += x;
        n += 1;
    }
    if n == 0 { 0.0 } else { sum / n as f64 }
}

fn summarize(label: &str, results: &[GameResult], diagnose: bool) {
    let n = results.len() as f64;
    let wins = results.iter().filter(|r| r.seat_won).count();
    let vp_share = mean(results.iter().map(|r| r.seat_vp_share));
    let end_turn = mean(results.iter().map(|r| r.end_turn as f64));
    let end_spread = mean(results.iter().map(|r| r.end_vp_spread));
    let end_top2 = mean(results.iter().map(|r| r.end_vp_gap_top2));
    println!("=== ARM {label} (n={}) ===", results.len());
    println!(
        "  seat: wins={wins}/{} ({:.1}%) vp_share={:.4} end_turn={:.1} end_vp_spread={:.2} end_top2_gap={:.2}",
        results.len(),
        wins as f64 * 100.0 / n,
        vp_share,
        end_turn,
        end_spread,
        end_top2,
    );
    println!(
        "  (checkpoint averages are conditional descriptive means over running games / surviving seats, not paired same-seat means)"
    );
    for &cp in &CHECKPOINTS {
        let snaps: Vec<&Snapshot> = results
            .iter()
            .filter_map(|r| r.checkpoints.get(&cp))
            .collect();
        if snaps.is_empty() {
            continue;
        }
        let running_games = snaps.len();
        let total_games = results.len();
        let tr_games = snaps.iter().filter(|s| s.trailing_seats > 0).count();
        let tr_seats: u32 = snaps.iter().map(|s| s.trailing_seats).sum();
        let seat_alive_n = snaps.iter().filter(|s| s.seat_alive).count();
        let tr_sci = mean(
            snaps
                .iter()
                .filter(|s| s.trailing_seats > 0)
                .map(|s| s.trailing_science),
        );
        let tr_gap = mean(
            snaps
                .iter()
                .filter(|s| s.trailing_seats > 0)
                .map(|s| s.trailing_era_gap),
        );
        let tr_cities: u32 = snaps.iter().map(|s| s.trailing_cities).sum();
        let tr_libs: u32 = snaps.iter().map(|s| s.trailing_libs).sum();
        let tr_unis: u32 = snaps.iter().map(|s| s.trailing_unis).sum();
        let spread = mean(
            snaps
                .iter()
                .filter(|s| s.trailing_seats > 0)
                .map(|s| s.vp_spread_mean),
        );
        let seat_sci = mean(
            snaps
                .iter()
                .filter(|s| s.seat_alive)
                .map(|s| s.seat_science),
        );
        let seat_cities: u32 = snaps.iter().map(|s| s.seat_cities).sum();
        let seat_libs: u32 = snaps.iter().map(|s| s.seat_libs).sum();
        let seat_unis: u32 = snaps.iter().map(|s| s.seat_unis).sum();
        println!(
            "  T{cp:>3} (g={running_games:>2}/{total_games:<2} tr_g={tr_games:>2} tr_seats={tr_seats:>3} seat_alive={seat_alive_n:>2}/{running_games:<2}): trail_sci={tr_sci:5.1} trail_era_gap={tr_gap:.2} trail_lib={:4.1}% trail_uni={:4.1}% vp_spread={spread:.2} | seat_sci={seat_sci:5.1} seat_lib={:4.1}% seat_uni={:4.1}%",
            if tr_cities > 0 {
                tr_libs as f64 * 100.0 / tr_cities as f64
            } else {
                0.0
            },
            if tr_cities > 0 {
                tr_unis as f64 * 100.0 / tr_cities as f64
            } else {
                0.0
            },
            if seat_cities > 0 {
                seat_libs as f64 * 100.0 / seat_cities as f64
            } else {
                0.0
            },
            if seat_cities > 0 {
                seat_unis as f64 * 100.0 / seat_cities as f64
            } else {
                0.0
            },
        );
    }
    if diagnose {
        let mut lib_tot: BTreeMap<String, u32> = BTreeMap::new();
        let mut uni_tot: BTreeMap<String, u32> = BTreeMap::new();
        for r in results {
            for (k, v) in &r.lib_beaten_by {
                *lib_tot.entry(k.clone()).or_default() += v;
            }
            for (k, v) in &r.uni_beaten_by {
                *uni_tot.entry(k.clone()).or_default() += v;
            }
        }
        let mut lib_vec: Vec<_> = lib_tot.into_iter().collect();
        lib_vec.sort_by_key(|&(_, v)| std::cmp::Reverse(v));
        let mut uni_vec: Vec<_> = uni_tot.into_iter().collect();
        uni_vec.sort_by_key(|&(_, v)| std::cmp::Reverse(v));
        println!(
            "  [diagnose] Library beaten by (top 8): {:?}",
            &lib_vec[..lib_vec.len().min(8)]
        );
        println!(
            "  [diagnose] University beaten by (top 8): {:?}",
            &uni_vec[..uni_vec.len().min(8)]
        );
    }
}

fn main() {
    let args = parse_args();
    let mut out = args
        .out
        .as_ref()
        .map(|path| std::fs::File::create(path).expect("--out"));
    let mut all_results: Vec<(String, Vec<GameResult>)> = Vec::new();
    for (label, params) in &args.arms {
        // A resolver panic is a finding, not a reason to lose the other games: the seed gets a
        // marked row, and its game is left out of this arm's printed summary.
        let played: Vec<Option<GameResult>> = (0..args.games)
            .into_par_iter()
            .map(|i| catch_unwind(AssertUnwindSafe(|| play(&args, params, i))).ok())
            .collect();
        if let Some(file) = out.as_mut() {
            for (i, r) in played.iter().enumerate() {
                let mut row = match r {
                    Some(r) => r.row.clone(),
                    None => json!({"seed": args.seed + i as u64, "panicked": true}),
                };
                row["arm"] = json!(label);
                writeln!(file, "{row}").expect("write");
            }
        }
        let panics = played.iter().filter(|r| r.is_none()).count();
        if panics > 0 {
            println!("=== ARM {label}: {panics} game(s) panicked and are not summarized ===");
        }
        let results: Vec<GameResult> = played.into_iter().flatten().collect();
        summarize(label, &results, args.diagnose);
        all_results.push((label.clone(), results));
    }
    if all_results.len() >= 2 {
        let (base_label, base) = &all_results[0];
        for (cand_label, cand) in &all_results[1..] {
            let mut win_better = 0u32;
            let mut win_worse = 0u32;
            let mut share_diffs = Vec::new();
            let mut spread_diffs = Vec::new();
            let cand_by_seed: BTreeMap<u64, &GameResult> =
                cand.iter().map(|r| (r.seed, r)).collect();
            for b in base {
                let Some(c) = cand_by_seed.get(&b.seed) else {
                    continue;
                };
                if c.seat_won && !b.seat_won {
                    win_better += 1;
                } else if b.seat_won && !c.seat_won {
                    win_worse += 1;
                }
                share_diffs.push(c.seat_vp_share - b.seat_vp_share);
                spread_diffs.push(c.end_vp_spread - b.end_vp_spread);
            }
            let d_share = mean(share_diffs.iter().copied());
            let d_spread = mean(spread_diffs.iter().copied());
            println!(
                "=== PAIRED {cand_label} vs {base_label}: wins +{win_better}/-{win_worse} (net {:+}), d_vp_share={d_share:+.4}, d_end_vp_spread={d_spread:+.2} ===",
                win_better as i32 - win_worse as i32
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(all_seats: bool) -> Args {
        Args {
            arms: vec![arm("off"), arm("on:trailing_science_focus=1")],
            games: 1,
            seed: 7401,
            players: 4,
            turns: 60,
            all_seats,
            diagnose: false,
            out: None,
        }
    }

    #[test]
    fn the_same_arm_repeats_exactly_and_the_row_lists_every_seat() {
        let a = args(false);
        assert_eq!(a.arms[0].1.decisions.trailing_science_focus, 0);
        assert_eq!(a.arms[1].1.decisions.trailing_science_focus, 1);
        let x = play(&a, &a.arms[1].1, 0).row;
        let y = play(&a, &a.arms[1].1, 0).row;
        assert_eq!(x, y);
        assert_eq!(x["end_turn"], 60);
        assert_eq!(x["seat"], 7401 % 4);
        assert_eq!(x["end"].as_array().unwrap().len(), 4);
        let at_50 = x["checkpoints"]["50"].as_array().unwrap();
        assert_eq!(at_50.len(), 4);
        assert!(at_50.iter().all(|s| s["techs"].as_u64().unwrap() > 0));
    }

    #[test]
    fn standings_keep_an_eliminated_seat_listed() {
        let a = args(false);
        let (setup, _) = setup(&a, 7401);
        let mut state = legatum_core::new_game(&setup);
        let victim = PlayerId(1);
        let before = standings(&state);
        assert_eq!(before[1]["alive"], true);
        state.player_mut(victim).alive = false;
        state.player_mut(PlayerId(0)).techs.clear();
        let after = standings(&state);
        assert_eq!(
            after.as_array().unwrap().len(),
            4,
            "the dead seat stays listed"
        );
        assert_eq!(after[1]["alive"], false);
        assert_eq!(after[1]["science"], 0);
        assert_eq!(
            after[0]["techs"], 0,
            "standings read the state they are given"
        );
    }
}
