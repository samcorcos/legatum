//! Offline self-play feature extractor for Layer 3 Calibrated Position Value Function (`#765`).
//!
//! Plays 6-player all-Normal games in parallel on disjoint training seeds (e.g. `2001..2500`),
//! sampling every alive seat's `PlayerView` at turns `[20, 40, 60, 80, 100, 120, 150, 180]`,
//! extracting `PositionFeatures::extract(&view)`, and writing CSV rows:
//!     seed,turn,seat,won,f0,f1,...,f17
//!
//! Usage:
//!   cargo run --release -p legatum-sim --example value_fn_data -- \
//!       --games 350 --seed 2001 --out /tmp/value_fn_train.csv

use legatum_ai::search::value_fn::{FEATURE_NAMES, NUM_FEATURES, PositionFeatures};
use legatum_core::{AiDifficulty, Faction, GameSetup, TeamId};
use legatum_wasm::session::{BrainKind, Session};
use rayon::prelude::*;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const SAMPLE_TURNS: &[u32] = &[20, 40, 60, 80, 100, 120, 150, 180];

struct SampleRow {
    seed: u64,
    turn: u32,
    seat: u32,
    team: TeamId,
    values: [i32; NUM_FEATURES],
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn play_one(seed: u64, players: usize, cap: u32) -> (bool, Vec<(SampleRow, bool)>) {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(players);
    (setup.width, setup.height) = (48, 32);
    let mut factions = Faction::ALL;
    let mut rng = legatum_core::rng::Rng::derive(seed, &[legatum_core::rng::purpose::SETUP, 8]);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
    for (player, faction) in setup.players.iter_mut().zip(factions) {
        player.faction = faction;
        player.difficulty = AiDifficulty::Normal;
    }
    let mut s = Session::new_with_normal_search(
        &setup,
        |_| BrainKind::Scripted,
        legatum_ai::search::SearchConfig::fast_normal(),
    );
    let mut samples = Vec::new();
    while !s.state.finished && s.state.turn <= cap {
        if SAMPLE_TURNS.contains(&s.state.turn) {
            for p in s.state.players.iter().filter(|p| p.alive) {
                let view = legatum_core::ai_view(&s.state, p.id);
                let feats = PositionFeatures::extract(&view);
                samples.push(SampleRow {
                    seed,
                    turn: s.state.turn,
                    seat: u32::from(p.id.0),
                    team: p.team,
                    values: feats.values,
                });
            }
        }
        let orders = s.ai_orders();
        s.step(&orders);
    }
    let Some(winner) = s.state.winner else {
        return (false, Vec::new());
    };
    let labelled = samples
        .into_iter()
        .map(|row| {
            let won = row.team == winner;
            (row, won)
        })
        .collect();
    (true, labelled)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let games: usize = arg(&args, "--games")
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let start_seed: u64 = arg(&args, "--seed")
        .and_then(|s| s.parse().ok())
        .unwrap_or(2001);
    let players: usize = arg(&args, "--players")
        .and_then(|s| s.parse().ok())
        .unwrap_or(6);
    let cap: u32 = arg(&args, "--turn-cap")
        .and_then(|s| s.parse().ok())
        .unwrap_or(450);
    let out_path = arg(&args, "--out").unwrap_or_else(|| "/tmp/value_fn_train.csv".to_string());

    let t0 = Instant::now();
    let done = AtomicUsize::new(0);
    let seeds: Vec<u64> = (0..games).map(|i| start_seed + i as u64).collect();
    let results: Vec<(bool, Vec<(SampleRow, bool)>)> = seeds
        .par_iter()
        .map(|&seed| {
            let r = play_one(seed, players, cap);
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(50) || n == games {
                eprintln!(
                    "value_fn_data: {n}/{games} games ({:.1}s)",
                    t0.elapsed().as_secs_f64()
                );
            }
            r
        })
        .collect();

    let mut file =
        std::io::BufWriter::new(std::fs::File::create(&out_path).expect("create output CSV"));
    write!(file, "seed,turn,seat,won").unwrap();
    for name in FEATURE_NAMES {
        write!(file, ",{name}").unwrap();
    }
    writeln!(file).unwrap();

    let mut finished = 0usize;
    let mut total_rows = 0usize;
    for (ok, rows) in results {
        if ok {
            finished += 1;
        }
        for (row, won) in rows {
            total_rows += 1;
            write!(
                file,
                "{},{},{},{}",
                row.seed,
                row.turn,
                row.seat,
                u8::from(won)
            )
            .unwrap();
            for v in row.values {
                write!(file, ",{v}").unwrap();
            }
            writeln!(file).unwrap();
        }
    }
    file.flush().unwrap();
    eprintln!(
        "Wrote {total_rows} rows from {finished}/{games} finished games to {out_path} in {:.1}s",
        t0.elapsed().as_secs_f64()
    );
}
