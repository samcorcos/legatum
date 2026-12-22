//! Fast OpenAI-ES ceiling check for a state-conditioned neural/linear Macro Meta-Controller
//! mapping 18 PlayerView-only PositionFeatures (+ bias) -> 12 continuous DecisionParams/Knobs
//! every turn, evaluated against 5 Full Shipped Hard AIs (`SearchConfig::experimental_full`).
//! Refs #2309 / #2361.

use clap::Parser;
use legatum_ai::search::value_fn::{NUM_FEATURES, PositionFeatures};
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{AiParams, Brain, DecisionParams, Knobs, ScriptedBrain};
use legatum_core::game;
use legatum_core::orders::Order;
use legatum_core::rng::Rng;
use legatum_core::rules;
use legatum_core::scoring;
use legatum_core::state::{AiDifficulty, GameSetup, GameState, PlayerSetup};
use legatum_core::types::{Faction, PlayerId, TeamId};
use legatum_core::view::{PlayerView, player_view};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::time::Instant;

const NUM_PLAYERS: usize = 6;
const IN_DIM: usize = NUM_FEATURES + 1; // 18 PositionFeatures + 1 bias
const OUT_DIM: usize = 12;
const WEIGHT_COUNT: usize = IN_DIM * OUT_DIM;

#[derive(Parser, Debug)]
#[command(about = "OpenAI-ES ceiling test for state-conditioned Macro Meta-Controller")]
struct Args {
    #[arg(long, default_value_t = 25)]
    gens: usize,
    #[arg(long, default_value_t = 16)]
    pop: usize,
    #[arg(long, default_value_t = 18)]
    train_games: usize,
    #[arg(long, default_value_t = 72)]
    eval_games: usize,
    #[arg(long, default_value_t = 300)]
    max_turns: u32,
    #[arg(long, default_value_t = 0.25)]
    sigma: f64,
    #[arg(long, default_value_t = 0.15)]
    lr: f64,
    #[arg(long, default_value_t = 16)]
    threads: usize,
}

fn fast_full_cfg() -> SearchConfig {
    SearchConfig {
        candidates: 0,
        joint_tactics: false,
        value_fn: true,
        win_plan: true,
        ..SearchConfig::default()
    }
}

struct MetaControllerBrain {
    inner: ScriptedBrain,
    base_decisions: DecisionParams,
    base_knobs: Knobs,
    weights: [f64; WEIGHT_COUNT],
}

impl MetaControllerBrain {
    fn new(
        faction: Faction,
        seed: u64,
        pid: PlayerId,
        weights: [f64; WEIGHT_COUNT],
        full_tactics: bool,
    ) -> Self {
        let cfg = if full_tactics {
            SearchConfig::experimental_full()
        } else {
            fast_full_cfg()
        };
        let inner =
            ScriptedBrain::with_difficulty(faction, seed, pid, AiDifficulty::Hard).with_search(cfg);
        let base_decisions = AiParams::builtin().decisions_for(faction, AiDifficulty::Hard);
        let base_knobs = inner.knobs;
        Self {
            inner,
            base_decisions,
            base_knobs,
            weights,
        }
    }

    fn apply_policy(&mut self, view: &PlayerView) {
        let feats = PositionFeatures::extract(view);
        let mut x = [0.0f64; IN_DIM];
        for i in 0..NUM_FEATURES {
            x[i] = (feats.values[i] as f64 / 1000.0).clamp(-2.0, 2.0);
        }
        x[NUM_FEATURES] = 1.0;

        let mut u = [0.0f64; OUT_DIM];
        for o in 0..OUT_DIM {
            let mut s = 0.0;
            let row = o * IN_DIM;
            for i in 0..IN_DIM {
                s += self.weights[row + i] * x[i];
            }
            u[o] = s.tanh(); // in [-1, 1]; 0 = exact stock Hard AI!
        }

        let mut d = self.base_decisions;
        let mut k = self.base_knobs;

        // Residual multiplicative/additive offsets around stock Hard AI (0.0 => exact stock)
        d.production_settler_percent =
            ((d.production_settler_percent as f64) * (1.0 + 0.7 * u[0])).round() as i32;
        d.production_settler_percent = d.production_settler_percent.clamp(50, 220);

        d.settler_open_cities = (d.settler_open_cities + (3.0 * u[1]).round() as i32).clamp(2, 10);

        d.production_building_percent =
            ((d.production_building_percent as f64) * (1.0 + 0.6 * u[2])).round() as i32;
        d.production_building_percent = d.production_building_percent.clamp(60, 200);

        d.production_military_percent =
            ((d.production_military_percent as f64) * (1.0 + 0.6 * u[3])).round() as i32;
        d.production_military_percent = d.production_military_percent.clamp(60, 200);

        d.research_science_percent =
            ((d.research_science_percent as f64) * (1.0 + 0.6 * u[4])).round() as i32;
        d.research_science_percent = d.research_science_percent.clamp(60, 200);

        d.research_economy_percent =
            ((d.research_economy_percent as f64) * (1.0 + 0.6 * u[5])).round() as i32;
        d.research_economy_percent = d.research_economy_percent.clamp(60, 200);

        d.surplus_purchase_percent =
            ((d.surplus_purchase_percent as f64) * (1.0 + 1.0 * u[6])).round() as i32;
        d.surplus_purchase_percent = d.surplus_purchase_percent.clamp(60, 400);

        d.war_siege = ((d.war_siege as f64) * (1.0 + 0.6 * u[7])).round() as i32;
        d.war_siege = d.war_siege.clamp(80, 320);

        d.army_war_extra = (d.army_war_extra + (3.0 * u[8]).round() as i32).clamp(0, 7);

        d.walls_near_enemy_bonus =
            ((d.walls_near_enemy_bonus as f64) * (1.0 + 0.8 * u[9])).round() as i32;
        d.walls_near_enemy_bonus = d.walls_near_enemy_bonus.clamp(40, 400);

        d.unit_preservation = ((d.unit_preservation as f64) * (1.0 + 0.4 * u[10])).round() as i32;
        d.unit_preservation = d.unit_preservation.clamp(70, 170);

        k.aggression = (k.aggression + (50.0 * u[11]).round() as i32).clamp(0, 100);

        self.inner.decisions = d;
        self.inner.knobs = k.clamped();
    }
}

impl Brain for MetaControllerBrain {
    fn plan(&mut self, view: &PlayerView) -> Vec<Order> {
        self.apply_policy(view);
        self.inner.plan(view)
    }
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

fn play_one(
    seed: u64,
    max_turns: u32,
    weights: &[f64; WEIGHT_COUNT],
    full_tactics: bool,
) -> SeatOutcome {
    let mut state = spawn_game(seed, max_turns);
    let cand_seat = (seed as usize) % NUM_PLAYERS;
    let opp_cfg = if full_tactics {
        SearchConfig::experimental_full()
    } else {
        fast_full_cfg()
    };

    let mut brains: Vec<Box<dyn Brain>> = (0..NUM_PLAYERS)
        .map(|p| {
            let pid = PlayerId(p as u8);
            let faction = state.player(pid).faction;
            let bseed = state
                .setup
                .seed
                .wrapping_add((p as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            if p == cand_seat {
                Box::new(MetaControllerBrain::new(
                    faction,
                    bseed,
                    pid,
                    *weights,
                    full_tactics,
                )) as Box<dyn Brain>
            } else {
                let sb = ScriptedBrain::with_difficulty(faction, bseed, pid, AiDifficulty::Hard);
                Box::new(SearchBrain::new(sb, opp_cfg)) as Box<dyn Brain>
            }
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

fn eval_weights(
    weights: &[f64; WEIGHT_COUNT],
    seeds: &[u64],
    max_turns: u32,
    full_tactics: bool,
) -> (f64, usize, usize, f64, f64) {
    let outcomes: Vec<SeatOutcome> = seeds
        .par_iter()
        .map(|&s| play_one(s, max_turns, weights, full_tactics))
        .collect();
    let n = outcomes.len() as f64;
    let wins = outcomes.iter().filter(|o| o.won).count();
    let top2 = outcomes.iter().filter(|o| o.rank <= 2).count();
    let mean_rank = outcomes.iter().map(|o| o.rank as f64).sum::<f64>() / n;
    let vp_share = outcomes.iter().map(|o| o.vp_share).sum::<f64>() / n;
    let fitness = (wins as f64 / n) * 3.0
        + (top2 as f64 / n) * 0.8
        - (mean_rank - 3.5) * 0.4
        + vp_share * 2.0;
    (fitness, wins, top2, mean_rank, vp_share)
}

fn randn(rng: &mut Rng) -> f64 {
    // Box-Muller using deterministic integer Rng
    let u1 = ((rng.next_u64() >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 1.0);
    let u2 = ((rng.next_u64() >> 11) as f64) / ((1u64 << 53) as f64);
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

fn main() {
    let args = Args::parse();
    rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads)
        .build_global()
        .ok();

    let mut mean = [0.0f64; WEIGHT_COUNT];
    let mut best_eval_weights = mean;
    let mut best_eval_wins = 0usize;
    let eval_seeds: Vec<u64> = (0..args.eval_games as u64).map(|i| 920_001 + i).collect();

    println!(
        "OpenAI-ES Macro Meta-Controller Ceiling Check | gens={} pop={} train_g={} eval_g={} sigma={} lr={}",
        args.gens, args.pop, args.train_games, args.eval_games, args.sigma, args.lr
    );

    let t0 = Instant::now();
    let (_, w0, t20, r0, vp0) = eval_weights(&mean, &eval_seeds, args.max_turns, true);
    best_eval_wins = w0;
    println!(
        "  [held-out FULL @ gen 00] win={:2}/{} ({:5.1}%) top2={:5.1}% rank={:.2} vp={:5.2}% ({:.1}s)",
        w0,
        args.eval_games,
        w0 as f64 * 100.0 / args.eval_games as f64,
        t20 as f64 * 100.0 / args.eval_games as f64,
        r0,
        vp0 * 100.0,
        t0.elapsed().as_secs_f64()
    );

    let mut rng = Rng::new(2026_1221_0001);
    let half_pop = (args.pop / 2).max(1);

    for g in 1..=args.gens {
        let g_t0 = Instant::now();
        let seed_base = 700_001 + (g as u64) * 100;
        let train_seeds: Vec<u64> = (0..args.train_games as u64)
            .map(|i| seed_base + i)
            .collect();

        // Antithetic perturbations
        let mut eps_list: Vec<[f64; WEIGHT_COUNT]> = Vec::with_capacity(half_pop);
        for _ in 0..half_pop {
            let mut eps = [0.0f64; WEIGHT_COUNT];
            for e in &mut eps {
                *e = randn(&mut rng);
            }
            eps_list.push(eps);
        }

        let mut grad = [0.0f64; WEIGHT_COUNT];
        let mut best_fit = f64::NEG_INFINITY;
        let mut best_w = 0usize;
        let mut mean_w_sum = 0.0f64;

        for eps in &eps_list {
            let mut w_pos = mean;
            let mut w_neg = mean;
            for i in 0..WEIGHT_COUNT {
                w_pos[i] += args.sigma * eps[i];
                w_neg[i] -= args.sigma * eps[i];
            }
            let (f_pos, wp, _, _, _) = eval_weights(&w_pos, &train_seeds, args.max_turns, false);
            let (f_neg, wn, _, _, _) = eval_weights(&w_neg, &train_seeds, args.max_turns, false);
            let diff = f_pos - f_neg;
            for i in 0..WEIGHT_COUNT {
                grad[i] += diff * eps[i];
            }
            mean_w_sum += (wp + wn) as f64 / (2.0 * args.train_games as f64);
            if f_pos > best_fit {
                best_fit = f_pos;
                best_w = wp;
            }
            if f_neg > best_fit {
                best_fit = f_neg;
                best_w = wn;
            }
        }

        let scale = args.lr / (2.0 * half_pop as f64 * args.sigma);
        let mut norm_sq = 0.0;
        for i in 0..WEIGHT_COUNT {
            mean[i] += scale * grad[i];
            mean[i] *= 0.995; // gentle L2 weight decay
            norm_sq += mean[i] * mean[i];
        }

        println!(
            "  gen {:02}/{} ({:4.1}s) | pop_wr={:5.1}% best_wr={:2}/{} ({:5.1}%) |w|={:.2}",
            g,
            args.gens,
            g_t0.elapsed().as_secs_f64(),
            mean_w_sum * 100.0 / half_pop as f64,
            best_w,
            args.train_games,
            best_w as f64 * 100.0 / args.train_games as f64,
            norm_sq.sqrt()
        );

        if g % 5 == 0 || g == args.gens {
            let et0 = Instant::now();
            let (_, we, t2e, re, vpe) = eval_weights(&mean, &eval_seeds, args.max_turns, true);
            if we > best_eval_wins {
                best_eval_wins = we;
                best_eval_weights = mean;
            }
            println!(
                "  [held-out FULL @ gen {:02}] win={:2}/{} ({:5.1}%) top2={:5.1}% rank={:.2} vp={:5.2}% ({:.1}s)",
                g,
                we,
                args.eval_games,
                we as f64 * 100.0 / args.eval_games as f64,
                t2e as f64 * 100.0 / args.eval_games as f64,
                re,
                vpe * 100.0,
                et0.elapsed().as_secs_f64()
            );
        }
    }

    // Untouched 102-game confirmation on completely disjoint seeds 930001..930102
    let confirm_seeds: Vec<u64> = (0..102u64).map(|i| 930_001 + i).collect();
    let ct0 = Instant::now();
    let (_, cw0, ct20, cr0, cvp0) = eval_weights(&[0.0; WEIGHT_COUNT], &confirm_seeds, args.max_turns, true);
    println!(
        "  [CONFIRM 102g CONTROL ] win={:2}/102 ({:5.1}%) top2={:5.1}% rank={:.2} vp={:5.2}% ({:.1}s)",
        cw0,
        cw0 as f64 * 100.0 / 102.0,
        ct20 as f64 * 100.0 / 102.0,
        cr0,
        cvp0 * 100.0,
        ct0.elapsed().as_secs_f64()
    );
    let ct1 = Instant::now();
    let (_, cwb, ct2b, crb, cvpb) = eval_weights(&best_eval_weights, &confirm_seeds, args.max_turns, true);
    println!(
        "  [CONFIRM 102g BEST ES ] win={:2}/102 ({:5.1}%) top2={:5.1}% rank={:.2} vp={:5.2}% ({:.1}s)",
        cwb,
        cwb as f64 * 100.0 / 102.0,
        ct2b as f64 * 100.0 / 102.0,
        crb,
        cvpb * 100.0,
        ct1.elapsed().as_secs_f64()
    );
}
