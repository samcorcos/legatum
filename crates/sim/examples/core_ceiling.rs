//! Spike 1: Raw `crates/core` simulation ceiling benchmark.
//!
//! Measures the exact apples-to-apples throughput gap between:
//!   1. Full 6-player Standard Normal AI (`Session`: AI + PlayerView + resolve_turn)
//!   2. `PlayerView` (`ViewDetail::Decisions`) materialization for all 6 seats
//!   3. Pure `legatum_core::resolve_turn` replaying the exact same real-game order tapes
//!      (100% realistic late-game board density, zero AI, zero PlayerView), single-thread
//!      and multi-thread, plus with `GameHistory` stripped
//!   4. `GameState::clone()` micro-benchmark at early / mid / late game
//!
//! Usage:
//!   cargo run --release -p legatum-sim --example core_ceiling -- [games=4] [seed=7000001]
use legatum_core::orders::Order;
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, Faction, GameSetup, GameState, PlayerId, ViewCache, ViewDetail, new_game,
    player_view_cached, public_view, resolve_turn,
};
use legatum_wasm::session::{BrainKind, Session};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::time::Instant;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

const PLAYERS: usize = 6;

fn setup_6p(seed: u64) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(PLAYERS);
    let mut factions = Faction::ALL;
    let mut rng = Rng::derive(seed, &[purpose::SETUP, 8]);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
    for (player, faction) in setup.players.iter_mut().zip(factions) {
        player.faction = faction;
        player.difficulty = AiDifficulty::Normal;
    }
    setup
}

struct RecordedGame {
    setup: GameSetup,
    turns: Vec<BTreeMap<PlayerId, Vec<Order>>>,
    final_hash: u64,
}

fn record_normal_game(seed: u64) -> (RecordedGame, f64) {
    let setup = setup_6p(seed);
    let cap = legatum_core::data::EXPECTED_GAME_TURNS * 4;
    let t0 = Instant::now();
    let mut session = Session::new_with_normal_search(
        &setup,
        |_| BrainKind::Scripted,
        legatum_ai::search::SearchConfig::fast_normal(),
    );
    session.history = None;
    let mut turns = Vec::with_capacity(300);
    while !session.state.finished && (turns.len() as u32) < cap {
        let orders = session.ai_orders();
        session.step(&orders);
        turns.push(orders);
    }
    let dt = t0.elapsed().as_secs_f64();
    let final_hash = session.state.hash();
    (
        RecordedGame {
            setup,
            turns,
            final_hash,
        },
        dt,
    )
}

struct ReplayStats {
    elapsed_s: f64,
    turns: u64,
    hash_ok: bool,
    bucket_ns: [u128; 3],
    bucket_turns: [u64; 3],
}

fn replay_core(games: &[RecordedGame], strip_history: bool, with_views: bool) -> ReplayStats {
    let mut total_turns = 0u64;
    let mut hash_ok = true;
    let mut bucket_ns = [0u128; 3];
    let mut bucket_turns = [0u64; 3];
    let t0 = Instant::now();
    for g in games {
        let mut state = new_game(&g.setup);
        let mut cache = ViewCache::default();
        for (i, orders) in g.turns.iter().enumerate() {
            let turn_start = Instant::now();
            if with_views {
                let shared = public_view(&state);
                for p in &state.players {
                    if p.alive {
                        let _v = player_view_cached(
                            &state,
                            p.id,
                            &shared,
                            ViewDetail::Decisions,
                            &mut cache,
                        );
                    }
                }
            }
            let (mut next, _events) = resolve_turn(&state, orders);
            if strip_history {
                next.history = Default::default();
            }
            state = next;
            let dt_ns = turn_start.elapsed().as_nanos();
            let b = if i < 50 {
                0
            } else if i < 150 {
                1
            } else {
                2
            };
            bucket_ns[b] += dt_ns;
            bucket_turns[b] += 1;
            total_turns += 1;
        }
        if !strip_history && state.hash() != g.final_hash {
            hash_ok = false;
        }
    }
    ReplayStats {
        elapsed_s: t0.elapsed().as_secs_f64(),
        turns: total_turns,
        hash_ok,
        bucket_ns,
        bucket_turns,
    }
}

fn measure_clones(game: &RecordedGame) {
    let checkpoints = [50usize, 150, 220];
    let mut state = new_game(&game.setup);
    println!(
        "\n=== GameState::clone() micro-benchmark (seed {}) ===",
        game.setup.seed
    );
    for (i, orders) in game.turns.iter().enumerate() {
        let (next, _) = resolve_turn(&state, orders);
        state = next;
        let turn = i + 1;
        if checkpoints.contains(&turn) {
            let units = state.units.len();
            let cities = state.cities.len();
            let iters = 200;
            let t0 = Instant::now();
            let mut acc = 0usize;
            for _ in 0..iters {
                let c = state.clone();
                acc ^= c.units.len();
            }
            let with_hist_us = t0.elapsed().as_secs_f64() * 1e6 / (iters as f64);

            let mut no_hist: GameState = state.clone();
            no_hist.history = Default::default();
            let t1 = Instant::now();
            for _ in 0..iters {
                let c = no_hist.clone();
                acc ^= c.units.len();
            }
            let no_hist_us = t1.elapsed().as_secs_f64() * 1e6 / (iters as f64);
            std::hint::black_box(acc);
            println!(
                "  T{:3} ({:3} units, {:2} cities): clone with history = {:7.1} us | without history = {:7.1} us",
                turn, units, cities, with_hist_us, no_hist_us
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n_games: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let seed_start: u64 = args
        .get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(7_000_001);
    let n_cpus = rayon::current_num_threads();

    println!(
        "=== Spike 1: crates/core Ceiling Benchmark ({}p Standard, {} games, {} threads) ===",
        PLAYERS, n_games, n_cpus
    );

    // 1. Record real Normal AI games (single-threaded for clean per-core baseline)
    let mut recorded = Vec::with_capacity(n_games);
    let mut normal_total_s = 0.0;
    let mut normal_total_turns = 0u64;
    for i in 0..n_games {
        let seed = seed_start + i as u64;
        let (g, dt) = record_normal_game(seed);
        println!(
            "  recorded seed {}: {} turns in {:.2}s ({:.2} ms/turn)",
            seed,
            g.turns.len(),
            dt,
            dt * 1000.0 / (g.turns.len().max(1) as f64)
        );
        normal_total_s += dt;
        normal_total_turns += g.turns.len() as u64;
        recorded.push(g);
    }
    let avg_turns = normal_total_turns as f64 / n_games as f64;
    let normal_ms_per_turn = normal_total_s * 1000.0 / normal_total_turns as f64;
    let normal_games_per_s_1t = n_games as f64 / normal_total_s;

    println!(
        "\n=== Summary (1 thread, avg {:.1} turns/game) ===",
        avg_turns
    );
    println!(
        "  Baseline Normal AI (AI + View + Core): {:7.3} games/s | {:7.1} turns/s | {:6.2} ms/turn | 1.0x",
        normal_games_per_s_1t,
        normal_total_turns as f64 / normal_total_s,
        normal_ms_per_turn
    );

    // 2. View + Core replay (no AI)
    let view_core = replay_core(&recorded, false, true);
    let vc_ms = view_core.elapsed_s * 1000.0 / view_core.turns as f64;
    println!(
        "  View(Decisions) + Core (no AI):      {:7.3} games/s | {:7.1} turns/s | {:6.2} ms/turn | {:.1}x (hash_ok={})",
        n_games as f64 / view_core.elapsed_s,
        view_core.turns as f64 / view_core.elapsed_s,
        vc_ms,
        normal_total_s / view_core.elapsed_s,
        view_core.hash_ok
    );

    // 3. Pure Core replay (no AI, no PlayerView)
    let core_only = replay_core(&recorded, false, false);
    let core_ms = core_only.elapsed_s * 1000.0 / core_only.turns as f64;
    println!(
        "  Pure Core resolve_turn (1 thread):   {:7.3} games/s | {:7.1} turns/s | {:6.2} ms/turn | {:.1}x (hash_ok={})",
        n_games as f64 / core_only.elapsed_s,
        core_only.turns as f64 / core_only.elapsed_s,
        core_ms,
        normal_total_s / core_only.elapsed_s,
        core_only.hash_ok
    );

    // 4. Pure Core replay with GameHistory stripped
    let core_no_hist = replay_core(&recorded, true, false);
    let cnh_ms = core_no_hist.elapsed_s * 1000.0 / core_no_hist.turns as f64;
    println!(
        "  Pure Core (no GameHistory, 1t):      {:7.3} games/s | {:7.1} turns/s | {:6.2} ms/turn | {:.1}x",
        n_games as f64 / core_no_hist.elapsed_s,
        core_no_hist.turns as f64 / core_no_hist.elapsed_s,
        cnh_ms,
        normal_total_s / core_no_hist.elapsed_s
    );

    // Turn-bucket breakdown for pure core
    println!("\n=== Pure Core resolve_turn by game phase (1 thread, no history) ===");
    let labels = ["T1-50  ", "T51-150", "T151+  "];
    for (b, label) in labels.iter().enumerate() {
        if core_no_hist.bucket_turns[b] > 0 {
            let ms =
                (core_no_hist.bucket_ns[b] as f64) / 1e6 / (core_no_hist.bucket_turns[b] as f64);
            println!(
                "  {}: {:6.3} ms/turn ({:7.1} turns/s) across {} turns",
                label,
                ms,
                1000.0 / ms,
                core_no_hist.bucket_turns[b]
            );
        }
    }

    // 5. Multi-threaded scaling (all cores, 8x games per core)
    let par_games = n_cpus * 8;
    let t_par = Instant::now();
    let par_turns: u64 = (0..par_games)
        .into_par_iter()
        .map(|idx| {
            let g = &recorded[idx % recorded.len()];
            let mut state = new_game(&g.setup);
            for orders in &g.turns {
                let (mut next, _) = resolve_turn(&state, orders);
                next.history = Default::default();
                state = next;
            }
            std::hint::black_box(state.turn as u64)
        })
        .sum();
    let par_s = t_par.elapsed().as_secs_f64();
    println!(
        "\n=== Multi-threaded Pure Core ({} threads, {} games, no history) ===",
        n_cpus, par_games
    );
    println!(
        "  {:7.2} games/s | {:8.1} turns/s | {:.2}x scaling over 1t | {:.1}x vs 1t Normal AI",
        par_games as f64 / par_s,
        par_turns as f64 / par_s,
        (par_games as f64 / par_s) / (n_games as f64 / core_no_hist.elapsed_s),
        (par_games as f64 / par_s) / normal_games_per_s_1t
    );

    // 6. GameState::clone() micro-benchmark
    measure_clones(&recorded[0]);
}
