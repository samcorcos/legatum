//! CPU-only 12-arm paired, seat-rotated macro headroom benchmark against 5 Full Shipped Hard AIs
//! (per Fable's Design Review on #2361, Refs #2309).
//!
//! Tests whether constant macro overrides (`Knobs` and macro `DecisionParams` applied to one
//! rotating seat `seed % 6`, wrapped in `SearchBrain::experimental_full()`) have measurable
//! paired win-rate headroom against 5 Full Shipped Hard opponents before investing GPU RL budget.

use clap::Parser;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{AiParams, Brain, KnobValues, ScriptedBrain};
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
use std::time::Instant;

const NUM_PLAYERS: usize = 6;

#[derive(Parser, Debug)]
#[command(about = "12-arm paired macro headroom check vs 5 Full Shipped Hard AIs (#2361)")]
struct Args {
    #[arg(long, default_value_t = 120)]
    games: usize,
    #[arg(long, default_value_t = 910_001)]
    seed: u64,
    #[arg(long, default_value_t = 300)]
    max_turns: u32,
    #[arg(long)]
    threads: Option<usize>,
    /// Comma-separated subset of arm names to run (always includes `control`).
    #[arg(long, default_value = "")]
    arms: String,
}

#[derive(Clone)]
struct MacroArm {
    name: &'static str,
    knobs: Option<KnobValues>,
    configure: fn(&mut AiParams),
}

fn noop(_: &mut AiParams) {}

fn all_arms() -> Vec<MacroArm> {
    vec![
        MacroArm {
            name: "control",
            knobs: None,
            configure: noop,
        },
        MacroArm {
            name: "hyper_expand",
            knobs: Some(KnobValues {
                expansion: 100,
                military: 45,
                science: 85,
                economy: 95,
                aggression: 20,
            }),
            configure: noop,
        },
        MacroArm {
            name: "rush_conquest",
            knobs: Some(KnobValues {
                expansion: 75,
                military: 100,
                science: 65,
                economy: 70,
                aggression: 100,
            }),
            configure: noop,
        },
        MacroArm {
            name: "science_boom",
            knobs: Some(KnobValues {
                expansion: 85,
                military: 55,
                science: 100,
                economy: 100,
                aggression: 20,
            }),
            configure: noop,
        },
        MacroArm {
            name: "military_boom",
            knobs: Some(KnobValues {
                expansion: 90,
                military: 95,
                science: 90,
                economy: 95,
                aggression: 75,
            }),
            configure: noop,
        },
        MacroArm {
            name: "turtle_tech",
            knobs: Some(KnobValues {
                expansion: 70,
                military: 85,
                science: 100,
                economy: 100,
                aggression: 10,
            }),
            configure: noop,
        },
        MacroArm {
            name: "peaceful_expand",
            knobs: Some(KnobValues {
                expansion: 100,
                military: 40,
                science: 100,
                economy: 100,
                aggression: 5,
            }),
            configure: noop,
        },
        MacroArm {
            name: "war_economy",
            knobs: Some(KnobValues {
                expansion: 80,
                military: 100,
                science: 80,
                economy: 100,
                aggression: 90,
            }),
            configure: noop,
        },
        MacroArm {
            name: "settler_surge",
            knobs: None,
            configure: |p| {
                p.decisions.production_settler_percent = 160;
                p.decisions.settler_open_cities = 8;
                p.decisions.surplus_purchase_percent = 250;
            },
        },
        MacroArm {
            name: "siege_press",
            knobs: None,
            configure: |p| {
                p.decisions.war_siege = 260;
                p.decisions.army_war_extra = 4;
                p.decisions.chain_press = 1;
                p.decisions.open_followup = 1;
                p.decisions.surplus_purchase_percent = 250;
            },
        },
        MacroArm {
            name: "econ_hoard_spend",
            knobs: None,
            configure: |p| {
                p.decisions.production_building_percent = 140;
                p.decisions.research_science_percent = 140;
                p.decisions.surplus_purchase_percent = 300;
            },
        },
        MacroArm {
            name: "balanced_human_edge",
            knobs: Some(KnobValues {
                expansion: 95,
                military: 85,
                science: 95,
                economy: 95,
                aggression: 65,
            }),
            configure: |p| {
                p.decisions.production_settler_percent = 140;
                p.decisions.settler_open_cities = 7;
                p.decisions.surplus_purchase_percent = 260;
            },
        },
        MacroArm {
            name: "low_agg_science_spend",
            knobs: Some(KnobValues {
                expansion: 95,
                military: 70,
                science: 100,
                economy: 100,
                aggression: 25,
            }),
            configure: |p| {
                p.decisions.production_settler_percent = 140;
                p.decisions.production_building_percent = 130;
                p.decisions.research_science_percent = 135;
                p.decisions.surplus_purchase_percent = 280;
            },
        },
    ]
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
        deals: false,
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

fn play_seat_game(seed: u64, max_turns: u32, arm: &MacroArm) -> SeatOutcome {
    let mut state = spawn_game(seed, max_turns);
    let cand_seat = (seed as usize) % NUM_PLAYERS;
    let base_params = AiParams::builtin();

    let mut brains: Vec<Box<dyn Brain>> = (0..NUM_PLAYERS)
        .map(|p| {
            let pid = PlayerId(p as u8);
            let faction = state.player(pid).faction;
            let bseed = state
                .setup
                .seed
                .wrapping_add((p as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let sb = if p == cand_seat && arm.name != "control" {
                let mut params = base_params.clone();
                if let Some(kv) = arm.knobs {
                    params.factions.insert(faction, kv);
                }
                (arm.configure)(&mut params);
                ScriptedBrain::with_params(faction, bseed, pid, AiDifficulty::Hard, &params)
            } else {
                ScriptedBrain::with_difficulty(faction, bseed, pid, AiDifficulty::Hard)
            };
            Box::new(SearchBrain::new(sb, SearchConfig::experimental_full())) as Box<dyn Brain>
        })
        .collect();

    while !state.finished && state.turn <= max_turns {
        let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (p, brain) in brains.iter_mut().enumerate() {
            let pid = PlayerId(p as u8);
            if !state.player(pid).alive {
                continue;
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

/// Exact two-sided McNemar binomial p-value for discordant pairs (b, c).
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

fn main() {
    let args = Args::parse();
    if let Some(t) = args.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(t)
            .build_global()
            .ok();
    }

    let filter: Vec<&str> = args
        .arms
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let arms: Vec<MacroArm> = all_arms()
        .into_iter()
        .filter(|a| filter.is_empty() || a.name == "control" || filter.contains(&a.name))
        .collect();

    let seeds: Vec<u64> = (0..args.games as u64).map(|i| args.seed + i).collect();
    println!(
        "Macro Headroom Check vs 5 Full Shipped Hard AIs | games={} | seeds={}..{} | arms={}",
        args.games,
        args.seed,
        args.seed + args.games as u64 - 1,
        arms.len()
    );

    let mut results: Vec<(&'static str, Vec<SeatOutcome>)> = Vec::new();
    for arm in &arms {
        let t0 = Instant::now();
        let outcomes: Vec<SeatOutcome> = seeds
            .par_iter()
            .map(|&s| play_seat_game(s, args.max_turns, arm))
            .collect();
        let wins = outcomes.iter().filter(|o| o.won).count();
        let top2 = outcomes.iter().filter(|o| o.rank <= 2).count();
        let mean_rank = outcomes.iter().map(|o| o.rank as f64).sum::<f64>() / outcomes.len() as f64;
        let vp_share = outcomes.iter().map(|o| o.vp_share).sum::<f64>() / outcomes.len() as f64;
        let (gains, losses, pval) = if let Some((_, ctrl)) = results.first() {
            let mut g = 0;
            let mut l = 0;
            for (o, c) in outcomes.iter().zip(ctrl.iter()) {
                if o.won && !c.won {
                    g += 1;
                } else if !o.won && c.won {
                    l += 1;
                }
            }
            (g, l, mcnemar_p(g, l))
        } else {
            (0, 0, 1.0)
        };
        println!(
            "  {:22} | win={:3}/{:3} ({:5.1}%) | top2={:5.1}% | rank={:.2} | vp={:5.2}% | +{:2}/-{:2} p={:.4} | {:.1}s",
            arm.name,
            wins,
            args.games,
            wins as f64 * 100.0 / args.games as f64,
            top2 as f64 * 100.0 / args.games as f64,
            mean_rank,
            vp_share * 100.0,
            gains,
            losses,
            pval,
            t0.elapsed().as_secs_f64()
        );
        results.push((arm.name, outcomes));
    }
}
