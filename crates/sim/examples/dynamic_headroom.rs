//! Fast CPU headroom diagnostic for dynamic phase-switched macro + active hoard spending
//! + multi-turn SearchBrain lookahead vs 5 Full Shipped Hard AIs (`experimental_full`).
//! Refs #2309 / #2361.

use clap::Parser;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{AiParams, Brain, DecisionParams, Knobs, ScriptedBrain};
use legatum_core::game;
use legatum_core::orders::Order;
use legatum_core::rng::Rng;
use legatum_core::rules;
use legatum_core::scoring;
use legatum_core::state::{AiDifficulty, GameSetup, GameState, PlayerSetup};
use legatum_core::types::{BuildingKind, Faction, PlayerId, ProductionItem, TeamId, UnitKind};
use legatum_core::view::{PlayerView, player_view};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::time::Instant;

const NUM_PLAYERS: usize = 6;

#[derive(Parser, Debug)]
#[command(about = "Dynamic macro + search headroom check vs 5 Full Hard AIs")]
struct Args {
    #[arg(long, default_value_t = 72)]
    games: usize,
    #[arg(long, default_value_t = 910_001)]
    seed: u64,
    #[arg(long, default_value_t = 300)]
    max_turns: u32,
    #[arg(long)]
    threads: Option<usize>,
    #[arg(long, default_value = "")]
    arms: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArmKind {
    Control,
    EconThenCloseout,
    EconPlusHoardBuy,
    SearchPlusPlan,
    SearchPlusDeep,
}

struct ArmSpec {
    name: &'static str,
    kind: ArmKind,
}

fn all_arms() -> Vec<ArmSpec> {
    vec![
        ArmSpec {
            name: "control",
            kind: ArmKind::Control,
        },
        ArmSpec {
            name: "econ_then_closeout",
            kind: ArmKind::EconThenCloseout,
        },
        ArmSpec {
            name: "econ_plus_hoard_buy",
            kind: ArmKind::EconPlusHoardBuy,
        },
        ArmSpec {
            name: "search_plus_plan",
            kind: ArmKind::SearchPlusPlan,
        },
        ArmSpec {
            name: "search_plus_deep",
            kind: ArmKind::SearchPlusDeep,
        },
    ]
}

struct DynamicMacroBrain {
    inner: ScriptedBrain,
    base_decisions: DecisionParams,
    base_knobs: Knobs,
    active_hoard_buy: bool,
}

impl DynamicMacroBrain {
    fn new(faction: Faction, seed: u64, pid: PlayerId, active_hoard_buy: bool) -> Self {
        let base_params = AiParams::builtin();
        let inner = ScriptedBrain::with_difficulty(faction, seed, pid, AiDifficulty::Hard)
            .with_search(SearchConfig::experimental_full());
        let base_decisions = base_params.decisions_for(faction, AiDifficulty::Hard);
        let base_knobs = inner.knobs;
        Self {
            inner,
            base_decisions,
            base_knobs,
            active_hoard_buy,
        }
    }

    fn apply_phase(&mut self, view: &PlayerView) {
        let mut d = self.base_decisions;
        let mut k = self.base_knobs;

        let own_cities = view.cities.iter().filter(|c| c.owner == view.me).count();
        let my_standing = view.standings.iter().find(|s| s.team == view.team);
        let my_vp = my_standing.map_or(0, |s| s.vp);
        let vp_target = my_standing.map_or(20, |s| s.target.max(1));
        let max_rival_vp = view
            .standings
            .iter()
            .filter(|s| s.team != view.team)
            .map(|s| s.vp)
            .max()
            .unwrap_or(0);
        let at_war = view
            .players
            .iter()
            .any(|p| p.id != view.me && p.alive && view.at_war(view.me, p.id));

        let endgame = view.turn >= 140
            || max_rival_vp * 100 >= vp_target * 65
            || my_vp * 100 >= vp_target * 75;
        let early = view.turn < 65 && own_cities < 5 && !at_war;

        if early {
            // Phase 1: Rapid expansion + core economy foundation
            d.production_settler_percent = d.production_settler_percent.max(150);
            d.settler_open_cities = d.settler_open_cities.max(7);
            d.production_building_percent = d.production_building_percent.max(135);
            d.research_science_percent = d.research_science_percent.max(140);
            d.surplus_purchase_percent = d.surplus_purchase_percent.max(280);
            k.expansion = 100;
            k.economy = 100;
            k.science = 95;
            k.aggression = k.aggression.min(25);
        } else if !endgame {
            // Phase 2: Midgame economy/science snowball + hoard conversion
            d.production_building_percent = d.production_building_percent.max(140);
            d.research_science_percent = d.research_science_percent.max(145);
            d.surplus_purchase_percent = d.surplus_purchase_percent.max(300);
            d.air_tech = d.air_tech.max(400);
            k.economy = 100;
            k.science = 100;
        } else {
            // Phase 3: Endgame close-out / VP containment / air+siege press
            d.war_siege = d.war_siege.max(260);
            d.army_war_extra = d.army_war_extra.max(4);
            d.chain_press = 1;
            d.open_followup = 1;
            d.air_tech = d.air_tech.max(400);
            d.surplus_purchase_percent = d.surplus_purchase_percent.max(300);
            d.research_science_percent = d.research_science_percent.max(135);
            k.military = 100;
            k.aggression = k.aggression.max(80);
        }

        self.inner.decisions = d;
        self.inner.knobs = k.clamped();
    }

    fn augment_hoard_spending(&self, view: &PlayerView, orders: &mut Vec<Order>) {
        // Skip factions that have no gold or save for special gold goals (Switzerland / Byzantium).
        if matches!(
            self.inner.faction,
            Faction::Inca | Faction::Switzerland | Faction::Byzantium
        ) {
            return;
        }
        let mut gold = view.economy.gold;
        // Estimate gold already committed by existing orders.
        for o in orders.iter() {
            match o {
                Order::BuyItem { .. } | Order::UpgradeUnit { .. } | Order::BuyTile { .. } => {
                    // Conservatively avoid double-spending when ScriptedBrain already bought.
                    return;
                }
                _ => {}
            }
        }
        // Only intervene when sitting on a genuine surplus (> 450 gold).
        let reserve = 250;
        if gold <= 450 {
            return;
        }
        // 1. Upgrade eligible military units first.
        for u in &view.units {
            if u.owner != view.me || !u.military || u.moves_left == 0 {
                continue;
            }
            if let Some(target_kind) = u.upgrade_to {
                let cost = u.upgrade_cost.unwrap_or(i32::MAX);
                if cost <= gold - reserve && cost < i32::MAX {
                    orders.push(Order::UpgradeUnit { unit: u.id });
                    gold -= cost;
                    let _ = target_kind;
                    if gold <= reserve + 100 {
                        return;
                    }
                }
            }
        }
        // 2. Rush-buy high-ROI buildings (Granary/Workshop/Library/University/ResearchLab) or Bombers.
        let own_cities = view.cities.iter().filter(|c| c.owner == view.me).count();
        for c in &view.cities {
            if c.owner != view.me {
                continue;
            }
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            let preferred: &[ProductionItem] = if view.turn < 70 && own_cities < 5 {
                &[
                    ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::Granary,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::Workshop,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::Library,
                    },
                ]
            } else if view.turn < 140 {
                &[
                    ProductionItem::Building {
                        building: BuildingKind::University,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::ResearchLab,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::Workshop,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::Granary,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::Library,
                    },
                ]
            } else {
                &[
                    ProductionItem::Unit {
                        unit: UnitKind::Bomber,
                    },
                    ProductionItem::Unit {
                        unit: UnitKind::Tank,
                    },
                    ProductionItem::Unit {
                        unit: UnitKind::Artillery,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::ResearchLab,
                    },
                    ProductionItem::Building {
                        building: BuildingKind::University,
                    },
                ]
            };
            for &item in preferred {
                if let Some(opt) = detail
                    .options
                    .iter()
                    .find(|opt| opt.item == item && opt.buy_cost.is_some())
                {
                    let cost = opt.buy_cost.unwrap();
                    if cost <= gold - reserve {
                        orders.push(Order::BuyItem { city: c.id, item });
                        gold -= cost;
                        break;
                    }
                }
            }
            if gold <= reserve + 120 {
                break;
            }
        }
    }
}

impl Brain for DynamicMacroBrain {
    fn plan(&mut self, view: &PlayerView) -> Vec<Order> {
        self.apply_phase(view);
        let mut orders = self.inner.plan(view);
        if self.active_hoard_buy {
            self.augment_hoard_spending(view, &mut orders);
        }
        orders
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

fn play_seat_game(seed: u64, max_turns: u32, kind: ArmKind) -> SeatOutcome {
    let mut state = spawn_game(seed, max_turns);
    let cand_seat = (seed as usize) % NUM_PLAYERS;

    let mut brains: Vec<Box<dyn Brain>> = (0..NUM_PLAYERS)
        .map(|p| {
            let pid = PlayerId(p as u8);
            let faction = state.player(pid).faction;
            let bseed = state
                .setup
                .seed
                .wrapping_add((p as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            if p == cand_seat {
                match kind {
                    ArmKind::Control => {
                        let sb = ScriptedBrain::with_difficulty(
                            faction,
                            bseed,
                            pid,
                            AiDifficulty::Hard,
                        );
                        Box::new(SearchBrain::new(sb, SearchConfig::experimental_full()))
                            as Box<dyn Brain>
                    }
                    ArmKind::EconThenCloseout => {
                        Box::new(DynamicMacroBrain::new(faction, bseed, pid, false))
                            as Box<dyn Brain>
                    }
                    ArmKind::EconPlusHoardBuy => {
                        Box::new(DynamicMacroBrain::new(faction, bseed, pid, true))
                            as Box<dyn Brain>
                    }
                    ArmKind::SearchPlusPlan => {
                        let sb = ScriptedBrain::with_difficulty(
                            faction,
                            bseed,
                            pid,
                            AiDifficulty::Hard,
                        );
                        let cfg = SearchConfig {
                            candidates: 4,
                            horizon: 15,
                            samples: 2,
                            fitted_plan: true,
                            postures: true,
                            fronts: true,
                            holds: true,
                            ..SearchConfig::experimental_full()
                        };
                        Box::new(SearchBrain::new(sb, cfg)) as Box<dyn Brain>
                    }
                    ArmKind::SearchPlusDeep => {
                        let sb = ScriptedBrain::with_difficulty(
                            faction,
                            bseed,
                            pid,
                            AiDifficulty::Hard,
                        );
                        let cfg = SearchConfig {
                            candidates: 5,
                            horizon: 20,
                            samples: 3,
                            fitted_plan: true,
                            postures: true,
                            fronts: true,
                            holds: true,
                            triggers: true,
                            collapse: true,
                            openings: true,
                            opening_horizon: 30,
                            ..SearchConfig::experimental_full()
                        };
                        Box::new(SearchBrain::new(sb, cfg)) as Box<dyn Brain>
                    }
                }
            } else {
                let sb = ScriptedBrain::with_difficulty(faction, bseed, pid, AiDifficulty::Hard);
                Box::new(SearchBrain::new(sb, SearchConfig::experimental_full())) as Box<dyn Brain>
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
    let arms: Vec<ArmSpec> = all_arms()
        .into_iter()
        .filter(|a| filter.is_empty() || a.name == "control" || filter.contains(&a.name))
        .collect();

    let seeds: Vec<u64> = (0..args.games as u64).map(|i| args.seed + i).collect();
    println!(
        "Dynamic Macro + Search Headroom vs 5 Full Hard AIs | games={} | seeds={}..{} | arms={}",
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
            .map(|&s| play_seat_game(s, args.max_turns, arm.kind))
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
