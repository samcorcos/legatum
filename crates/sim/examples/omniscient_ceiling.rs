//! Fable's CPU-only Omniscient Ceiling Diagnostic (#2425, Refs #2309 / #2361).
//!
//! Runs paired, seat-rotated 6-player Standard games (`deals: true`, matching the app)
//! with 1 candidate seat (`seed % 6`) against 5 Full Shipped Hard AIs (`experimental_full()`):
//! - A0: `experimental_full()` (Control)
//! - A1: A0 with AI seed offset by +1 (RNG noise floor)
//! - A3: `k=8,h=40,d=2,p,jt,vf,wp,omniscient` (Omniscient plan+posture ceiling; diagnostic only)
//!
//! Reports exact paired flips (+gains / -losses vs A0), two-sided McNemar p-value,
//! and 95% paired win-rate difference CI.

use clap::Parser;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::game;
use legatum_core::orders::Order;
use legatum_core::rng::Rng;
use legatum_core::rules;
use legatum_core::scoring;
use legatum_core::state::{AiDifficulty, GameSetup, GameState, PlayerSetup};
use legatum_core::types::{Faction, PlayerId, TeamId};
use legatum_core::view::player_view;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

const NUM_PLAYERS: usize = 6;

#[derive(Parser, Debug)]
#[command(about = "Fable's CPU-only A0/A1/A3 omniscient ceiling diagnostic (#2425)")]
struct Args {
    #[arg(long, default_value_t = 192)]
    games: usize,
    #[arg(long, default_value_t = 950_001)]
    seed: u64,
    #[arg(long, default_value_t = 300)]
    max_turns: u32,
    #[arg(long, default_value = "k=8,h=40,d=2,p,jt,vf,wp,omniscient")]
    a3_spec: String,
    #[arg(long, default_value_t = 16)]
    threads: usize,
}

#[derive(Clone, Copy)]
enum Arm {
    A0Control,
    A1NoiseFloor,
    A3Omniscient,
}

fn build_setup(seed: u64, max_turns: u32) -> GameSetup {
    let mut factions: Vec<Faction> = Faction::ALL.to_vec();
    let mut rng = Rng::new(seed ^ 0xA5A5_5A5A_1234_5678);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
    let players = (0..NUM_PLAYERS as u8)
        .map(|i| PlayerSetup {
            name: format!("Hard {}", i + 1),
            faction: factions[i as usize],
            team: TeamId(i),
            is_human: false,
            difficulty: AiDifficulty::Hard,
            search: false,
            experimental: false,
        })
        .collect();
    GameSetup {
        rule_experiments: Default::default(),
        seed,
        width: 48,
        height: 32,
        players,
        turn_limit: Some(max_turns),
        legacy_all_war: false,
        barbarians: true,
        ai_alliances: false,
        deals: true,
        blitz: false,
    }
}

fn spawn_game(seed: u64, max_turns: u32) -> GameState {
    for attempt in 0..16u64 {
        let setup = build_setup(seed.wrapping_add(attempt), max_turns);
        if let Ok(st) = game::try_new_game(&setup) {
            return st;
        }
    }
    game::new_game(&build_setup(seed, max_turns))
}

#[derive(Clone, Copy)]
struct SeatOutcome {
    won: bool,
    rank: u8,
    vp_share: f64,
}

fn play_game(seed: u64, max_turns: u32, arm: Arm, a3_cfg: SearchConfig) -> SeatOutcome {
    let mut state = spawn_game(seed, max_turns);
    let cand_seat = (seed as usize) % NUM_PLAYERS;

    let mut brains: Vec<Box<dyn Brain>> = (0..NUM_PLAYERS)
        .map(|p| {
            let pid = PlayerId(p as u8);
            let faction = state.player(pid).faction;
            let mut bseed = state
                .setup
                .seed
                .wrapping_add((p as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let cfg = if p == cand_seat {
                match arm {
                    Arm::A0Control => SearchConfig::experimental_full(),
                    Arm::A1NoiseFloor => {
                        bseed = bseed.wrapping_add(1);
                        SearchConfig::experimental_full()
                    }
                    Arm::A3Omniscient => a3_cfg,
                }
            } else {
                SearchConfig::experimental_full()
            };
            let sb = ScriptedBrain::with_difficulty(faction, bseed, pid, AiDifficulty::Hard);
            Box::new(SearchBrain::new(sb, cfg)) as Box<dyn Brain>
        })
        .collect();

    while !state.finished && state.turn <= max_turns {
        let needs_oracle = brains.iter().any(|b| b.wants_true_state());
        let shared_state = if needs_oracle {
            Some(Arc::new(state.clone()))
        } else {
            None
        };
        let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (p, brain) in brains.iter_mut().enumerate() {
            let pid = PlayerId(p as u8);
            if !state.player(pid).alive {
                continue;
            }
            if brain.wants_true_state()
                && let Some(ref arc_st) = shared_state
            {
                brain.observe_true_state(Arc::clone(arc_st));
            }
            let view = player_view(&state, pid);
            let o = brain.plan(&view);
            if !o.is_empty() {
                orders.insert(pid, o);
            }
        }
        let (next, _) = rules::resolve_turn(&state, &orders);
        state = next;
    }

    let vps: [u32; NUM_PLAYERS] =
        std::array::from_fn(|p| scoring::team_vp(&state, state.team_of(PlayerId(p as u8))));
    let total_vp: u32 = vps.iter().sum::<u32>().max(1);
    let cand_pid = PlayerId(cand_seat as u8);
    let won = state.winner == Some(state.team_of(cand_pid));

    let mut order: [usize; NUM_PLAYERS] = [0, 1, 2, 3, 4, 5];
    order.sort_by(|&a, &b| {
        let aw = state.winner == Some(state.team_of(PlayerId(a as u8)));
        let bw = state.winner == Some(state.team_of(PlayerId(b as u8)));
        bw.cmp(&aw)
            .then_with(|| vps[b].cmp(&vps[a]))
            .then_with(|| a.cmp(&b))
    });
    let rank = (order.iter().position(|&s| s == cand_seat).unwrap_or(5) + 1) as u8;
    SeatOutcome {
        won,
        rank,
        vp_share: (vps[cand_seat] as f64) / (total_vp as f64),
    }
}

fn mcnemar_p(gains: usize, losses: usize) -> f64 {
    let n = gains + losses;
    if n == 0 {
        return 1.0;
    }
    let k = gains.min(losses);
    let mut sum = 0.0f64;
    let mut log_binom = 0.0f64;
    let n_ln2 = (n as f64) * std::f64::consts::LN_2;
    for i in 0..=k {
        if i > 0 {
            log_binom += ((n - i + 1) as f64).ln() - (i as f64).ln();
        }
        sum += (log_binom - n_ln2).exp();
    }
    (2.0 * sum).min(1.0)
}

fn paired_delta_ci95(gains: usize, losses: usize, total: usize) -> (f64, f64, f64) {
    let n = total as f64;
    let d = (gains as f64 - losses as f64) / n;
    let p_sum = (gains + losses) as f64 / n;
    let se = ((p_sum - d * d).max(0.0) / n).sqrt();
    (d, d - 1.96 * se, d + 1.96 * se)
}

fn main() {
    let args = Args::parse();
    rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads)
        .build_global()
        .ok();

    let a3_cfg = SearchConfig::parse(&args.a3_spec).expect("valid a3_spec");
    let seeds: Vec<u64> = (0..args.games as u64).map(|i| args.seed + i).collect();

    println!(
        "Omniscient Ceiling Diagnostic (#2425) | games={} | seeds={}..{} | deals=true | a3={}",
        args.games,
        args.seed,
        args.seed + args.games as u64 - 1,
        args.a3_spec
    );

    let arms = [
        ("A0_control", Arm::A0Control),
        ("A1_noise_floor", Arm::A1NoiseFloor),
        ("A3_omniscient", Arm::A3Omniscient),
    ];

    let mut ctrl: Option<Vec<SeatOutcome>> = None;
    for (name, arm) in arms {
        let t0 = Instant::now();
        let outcomes: Vec<SeatOutcome> = seeds
            .par_iter()
            .map(|&s| play_game(s, args.max_turns, arm, a3_cfg))
            .collect();
        let wins = outcomes.iter().filter(|o| o.won).count();
        let top2 = outcomes.iter().filter(|o| o.rank <= 2).count();
        let mean_rank = outcomes.iter().map(|o| o.rank as f64).sum::<f64>() / outcomes.len() as f64;
        let vp_share = outcomes.iter().map(|o| o.vp_share).sum::<f64>() / outcomes.len() as f64;

        if let Some(ref c) = ctrl {
            let mut g = 0;
            let mut l = 0;
            for (o, co) in outcomes.iter().zip(c.iter()) {
                if o.won && !co.won {
                    g += 1;
                } else if !o.won && co.won {
                    l += 1;
                }
            }
            let pval = mcnemar_p(g, l);
            let (d, lo, hi) = paired_delta_ci95(g, l, args.games);
            println!(
                "  {:16} | win={:3}/{:3} ({:5.1}%) | top2={:5.1}% | rank={:.2} | vp={:5.2}% | +{:2}/-{:2} Δ={:+5.1}pp [{:+5.1}, {:+5.1}] p={:.4} | {:.1}s",
                name,
                wins,
                args.games,
                wins as f64 * 100.0 / args.games as f64,
                top2 as f64 * 100.0 / args.games as f64,
                mean_rank,
                vp_share * 100.0,
                g,
                l,
                d * 100.0,
                lo * 100.0,
                hi * 100.0,
                pval,
                t0.elapsed().as_secs_f64()
            );
        } else {
            println!(
                "  {:16} | win={:3}/{:3} ({:5.1}%) | top2={:5.1}% | rank={:.2} | vp={:5.2}% | control | {:.1}s",
                name,
                wins,
                args.games,
                wins as f64 * 100.0 / args.games as f64,
                top2 as f64 * 100.0 / args.games as f64,
                mean_rank,
                vp_share * 100.0,
                t0.elapsed().as_secs_f64()
            );
            ctrl = Some(outcomes);
        }
    }
}
