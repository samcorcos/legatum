//! `legatum-sim scenario <file>`: the AI baseline for a scenario. The scripted AI plays the
//! scenario seat from the same start state across RNG seeds (run 0 keeps the position's own
//! seed), scoring every run with the core objective scorer. Writes `<id>-baseline.json`
//! (every run, with the seat's raw orders for the first
//! decision turns) and a readable `<id>-baseline.md`.

use crate::clock;
use legatum_core::rng::Rng;
use legatum_core::scenario::{Outcome, ScoreLine, Status};
use legatum_core::{AiDifficulty, GameState, Order, PlayerId, ProductionItem};
use legatum_wasm::scenario::{ActiveScenario, ScenarioFile};
use legatum_wasm::session::{BrainKind, Session};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(clap::Parser, Debug)]
#[command(
    name = "legatum-sim scenario",
    about = "AI baseline for a scenario: the scripted AI plays the seat across seeds"
)]
pub struct Cli {
    /// Use the current-rules marker for a trusted repository position.
    #[arg(long)]
    pub fixture: bool,
    /// Scenario file (scenarios/<id>.json).
    pub file: PathBuf,
    #[arg(long, default_value_t = 50)]
    pub runs: u32,
    /// Difficulty of the AI playing the scenario seat.
    #[arg(long, value_parser = crate::parse_difficulty, default_value = "hard")]
    pub difficulty: AiDifficulty,
    /// Worker threads (keep at most 6 while the user plays).
    #[arg(long, default_value_t = 6)]
    pub threads: usize,
    /// Turns of the window whose orders are recorded and summarized.
    #[arg(long, default_value_t = 5)]
    pub decision_turns: u32,
    #[arg(long, default_value = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/sim-results/scenarios"))]
    pub out: PathBuf,
    /// Also write the summary into the scenario file's `baseline` (used by measurement reports).
    #[arg(long)]
    pub record: bool,
    /// Every AI seat, the scenario seat included, plays with these tuned parameters (a file, or
    /// the JSON itself). Use with `--out DIR`, not `--record`, to compare a gene with the baseline.
    #[arg(long)]
    pub ai_params: Option<PathBuf>,
    /// Give `--ai-params` to the scenario seat only; every other empire keeps the defaults.
    #[arg(long)]
    pub params_seat_only: bool,
    /// Measurement only: tell the seat's Hard brain the card's win condition as a pinned plan
    /// (`scenario_told.rs`), to split "does not know the goal" from "cannot execute it".
    #[arg(long)]
    pub tell_objective: bool,
    /// With `--tell-objective`, tell a hold card as `PlanKind::Hold` on the most threatened city
    /// instead of the quiet plan.
    #[arg(long)]
    pub tell_hold_city: bool,
    /// Write the seat's order trace (each unit's planning passes) for this run to
    /// `<out>/<id>-trace-run<N>.json`.
    #[arg(long)]
    pub trace_run: Option<u32>,
    /// Opt-in search profile for the evaluated scenario seat (`file.seat`, requires
    /// `--difficulty hard`). Accepts the same spec as `legatum-sim --search` (e.g. `live`,
    /// `fast`, `k=0,jt,jtd=3,jta,vf,wp`). Omitted keeps plain `ScriptedBrain`.
    #[arg(long, value_parser = crate::parse_search_spec)]
    pub search: Option<legatum_ai::search::SearchConfig>,
    /// Opt-in search profile for non-seat Hard AI rivals (default: `fast_hard()` when omitted).
    #[arg(long, value_parser = crate::parse_search_spec)]
    pub rival_search: Option<legatum_ai::search::SearchConfig>,
}

/// How the scenario seat is played, beyond its difficulty.
#[derive(Clone, Copy, Default)]
pub struct SeatOptions {
    /// Tuned parameters for every AI seat (or the scenario seat only, with `seat_only`).
    pub params: Option<&'static legatum_ai::AiParams>,
    pub seat_only: bool,
    pub tell_objective: bool,
    pub tell_hold_city: bool,
    pub trace: bool,
    /// Optional search profile for the evaluated scenario seat (`file.seat`, requires Hard).
    pub seat_search: Option<legatum_ai::search::SearchConfig>,
    /// Optional search profile for non-seat Hard AI rivals (`None` = `SearchConfig::fast_hard()`).
    pub rival_search: Option<legatum_ai::search::SearchConfig>,
}

/// A city the seat lost or took.
#[derive(Debug, Serialize)]
pub struct CityChange {
    pub turn: u32,
    pub city: String,
    /// True: the seat took it; false: the seat lost it.
    pub taken: bool,
}

/// One turn of a traced run: each seat order with the passes that set it.
#[derive(Debug, Serialize)]
pub struct TraceTurn {
    pub turn: u32,
    pub orders: Vec<TraceOrder>,
    /// Plan options the planner weighed (domain "plan"), with the selected one marked.
    pub plans: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TraceOrder {
    pub actor: String,
    pub action: String,
    pub passes: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct TurnPoint {
    pub turn: u32,
    pub score: i32,
    pub cities: u32,
    pub combat_units: u32,
}

#[derive(Debug, Serialize)]
pub struct TurnOrders {
    pub turn: u32,
    pub orders: Vec<Order>,
}

#[derive(Debug, Serialize)]
pub struct RunResult {
    pub run: u32,
    pub seed: String,
    pub outcome: Outcome,
    pub score: i32,
    pub reason: String,
    /// The turn being planned when the scenario ended.
    pub ended_turn: u32,
    pub score_lines: Vec<ScoreLine>,
    pub timeline: Vec<TurnPoint>,
    /// The seat's orders on the first decision turns.
    pub decisions: Vec<TurnOrders>,
    /// Production, purchase and research orders over the whole window.
    pub economy: Vec<TurnOrders>,
    /// Diplomatic orders over the whole window.
    pub diplomacy: Vec<TurnOrders>,
    /// The first turn the seat ordered a declaration of war, if any.
    pub first_war_turn: Option<u32>,
    /// Cities the seat lost or took, by turn.
    pub city_changes: Vec<CityChange>,
    /// The seat's plan switches by turn and, with `--tell-objective`, the plan told each turn.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<(u32, String)>,
    /// Search events logged by the evaluated scenario seat when `--search` is set.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub search_events: Vec<legatum_ai::search::SearchEvent>,
    #[serde(skip)]
    pub trace: Vec<TraceTurn>,
    #[cfg(test)]
    #[serde(skip)]
    pub seat_search_profiles: BTreeMap<u8, Option<legatum_ai::search::SearchConfig>>,
}

/// The seed for one baseline run; run 0 keeps the scenario's own.
pub fn run_seed(seed: u64, run: u32) -> u64 {
    if run == 0 {
        seed
    } else {
        Rng::derive(seed, &[0x5CE4_A210, u64::from(run)]).next_u64()
    }
}

fn combat_units(state: &GameState, p: PlayerId) -> u32 {
    state
        .units_of(p)
        .filter(|u| {
            legatum_core::rules::is_military(u.kind) && u.kind != legatum_core::UnitKind::Scout
        })
        .count() as u32
}

fn is_economy(o: &Order) -> bool {
    matches!(
        o,
        Order::SetProduction { .. }
            | Order::SetProductionQueue { .. }
            | Order::BuyItem { .. }
            | Order::SetResearch { .. }
            | Order::SetResearchQueue { .. }
    )
}

/// Maximum scenario window length accepted by `legatum-sim` commands (`scenario-cut`,
/// `scenario-check`, and `scenario`). Well above any realistic match length
/// while keeping `turns_left as i32` non-negative and leaving ample headroom below `i32::MAX`
/// for weighted score terms in `legatum_core::scenario::evaluate`.
pub(crate) const MAX_SCENARIO_TURNS: u32 = 100_000;

/// Reject scenario deadlines that overflow `u32` (`start_turn + turns`) or exceed the safe
/// scored-window cap (`MAX_SCENARIO_TURNS`).
pub(crate) fn validate_deadline(start_turn: u32, turns: u32) -> Result<u32, String> {
    let end_turn = start_turn.checked_add(turns).ok_or_else(|| {
        format!("objective deadline overflows u32 (turn {start_turn} + {turns} turns)")
    })?;
    if turns > MAX_SCENARIO_TURNS {
        return Err(format!(
            "objective window exceeds safe scoring limit ({turns} > {MAX_SCENARIO_TURNS} turns)"
        ));
    }
    Ok(end_turn)
}

/// Defensible worst-case `[lo, hi]` value range for `metric` on any valid state reachable from
/// `start` within `turns` turns, derived from core's map size and state-validation constants.
fn metric_value_bounds(
    start: &GameState,
    seat: PlayerId,
    turns: u32,
    metric: &legatum_core::scenario::Metric,
) -> (i128, i128) {
    use legatum_core::scenario::Metric;
    let map_tiles = i128::from(start.map.len() as u64);
    let max_cities = map_tiles.max(i128::from(start.cities.len() as u64));
    let max_population = max_cities * i128::from(legatum_core::validation::MAX_POPULATION);
    // Any single empire's VP in `legatum_core::scoring::vp_total` sums:
    // - Missions (one of each in its tree)
    // - Held rival original capitals (at most 1 per city on the map)
    let max_vp = legatum_core::missions::Slot::all().count() as i128
        * i128::from(legatum_core::missions::MISSION_VP)
        + max_cities * i128::from(legatum_core::scoring::CAPITAL_VP);

    match metric {
        Metric::ObjectiveMet | Metric::OwnCity(_) => (0, 1),
        Metric::TurnsLeft => (0, i128::from(turns)),
        Metric::StartingCitiesHeld => (0, i128::from(start.cities_of(seat).count() as u64)),
        Metric::Cities
        | Metric::CitiesFounded
        | Metric::CitiesCaptured
        | Metric::RivalCities(_)
        | Metric::RivalCitiesGained(_) => (0, max_cities),
        Metric::RivalCitiesLost(rival) => (0, i128::from(start.cities_of(*rival).count() as u64)),
        Metric::Population => (0, max_population),
        Metric::CombatUnits | Metric::RivalCombatUnits(_) => (0, map_tiles),
        Metric::CityDamage(city_id) => {
            let start_hp = start
                .cities
                .get(city_id)
                .map_or(0, |c| i128::from(c.hp.max(0)));
            (0, start_hp.max(i128::from(legatum_core::data::CITY_HP)))
        }
        Metric::Vp => (0, max_vp),
        Metric::VpGained | Metric::RivalVpGained(_) => (-max_vp, max_vp),
    }
}

/// Validate both the scenario deadline and that the objective's score terms cannot wrap
/// `turns_left as i32` or overflow the `i32` score sum (including intermediate left-to-right
/// running sums) in `legatum_core::scenario::evaluate`.
pub(crate) fn validate_objective_window(
    start: &GameState,
    seat: PlayerId,
    objective: &legatum_core::scenario::Objective,
) -> Result<u32, String> {
    let end_turn = validate_deadline(start.turn, objective.turns)?;
    let min_i32 = i128::from(i32::MIN);
    let max_i32 = i128::from(i32::MAX);
    let mut max_pos: i128 = 0;
    let mut min_neg: i128 = 0;
    for term in &objective.score {
        let w = i128::from(term.weight);
        let (lo, hi) = metric_value_bounds(start, seat, objective.turns, &term.metric);
        let p1 = lo * w;
        let p2 = hi * w;
        let term_min = p1.min(p2);
        let term_max = p1.max(p2);
        if term_min < min_i32 || term_max > max_i32 {
            return Err(format!(
                "objective score term {:?} (weight {}, value bounds {lo}..={hi}) with {} turns overflows i32 scoring",
                term.metric, term.weight, objective.turns
            ));
        }
        if term_max > 0 {
            max_pos = max_pos.saturating_add(term_max);
        }
        if term_min < 0 {
            min_neg = min_neg.saturating_add(term_min);
        }
        if max_pos > max_i32 || min_neg < min_i32 {
            return Err(format!(
                "objective score sum with {} turns can overflow i32 scoring (bounds {min_neg}..={max_pos})",
                objective.turns
            ));
        }
    }
    Ok(end_turn)
}

/// Whether the prepared scenario has at least one non-seat, non-rusher scripted Hard AI rival
/// that `--rival-search` will actually apply to.
fn has_hard_rival_seat(start: &GameState, file: &ScenarioFile) -> bool {
    let rusher = file.rusher.as_ref().map(|r| r.player.0 as usize);
    start.setup.players.iter().enumerate().any(|(i, p)| {
        i != file.seat.0 as usize
            && rusher != Some(i)
            && !p.is_human
            && p.difficulty == AiDifficulty::Hard
            && !p.search
    })
}

/// Play one baseline run: every empire, the seat included, is the scripted AI.
pub fn play(
    file: &ScenarioFile,
    difficulty: AiDifficulty,
    run: u32,
    decision_turns: u32,
    opts: SeatOptions,
) -> Result<RunResult, String> {
    if opts.seat_search.is_some() && difficulty != AiDifficulty::Hard {
        return Err("--search requires --difficulty hard".into());
    }
    if opts.seat_search.is_some_and(|c| c.omniscient)
        || opts.rival_search.is_some_and(|c| c.omniscient)
    {
        return Err("omniscient search is not supported in legatum-sim scenario".into());
    }
    let mut start = file.prepare()?;
    if opts.rival_search.is_some() && !has_hard_rival_seat(&start, file) {
        return Err(
            "--rival-search requires at least one eligible Hard rival seat in this scenario".into(),
        );
    }
    let end_turn = validate_objective_window(&start, file.seat, &file.objective)?;
    start.setup.seed = run_seed(start.setup.seed, run);
    start.setup.players[file.seat.0 as usize].difficulty = difficulty;
    let active = ActiveScenario::new(file.clone(), start.clone());
    let rival_hard_search = opts
        .rival_search
        .unwrap_or_else(legatum_ai::search::SearchConfig::fast_hard);
    let mut session =
        Session::from_state_with_hard_search(start, |_| BrainKind::Scripted, rival_hard_search);
    session.history = None;
    if let Some(params) = opts.params {
        let seats: Vec<_> = session
            .state
            .players
            .iter()
            .filter(|p| !p.is_human && (!opts.seat_only || p.id == file.seat))
            .map(|p| p.id)
            .collect();
        for id in seats {
            let brain = legatum_wasm::session::make_tuned_brain_with_hard_search(
                &session.state,
                id,
                params,
                rival_hard_search,
            );
            session.replace_brain(id, brain);
        }
    }
    let seat = file.seat;
    let told_log: std::sync::Arc<std::sync::Mutex<Vec<(u32, String)>>> = Default::default();
    let trace_slot: Option<crate::scenario_told::TraceSlot> = opts.trace.then(Default::default);
    // The seat plays its own scripted brain inside a wrapper that logs plan switches (and
    // tells the objective or traces orders when asked); the orders are those of the brain alone.
    if session.brain_kind(seat) == Some(BrainKind::Scripted) {
        let faction = session.state.player(seat).faction;
        let seed = legatum_wasm::session::brain_seed(session.state.setup.seed, seat);
        let build_inner = || {
            let mut b = match opts.params {
                Some(params) => {
                    legatum_ai::ScriptedBrain::with_params(faction, seed, seat, difficulty, params)
                }
                None => legatum_ai::ScriptedBrain::with_difficulty(faction, seed, seat, difficulty),
            };
            if let Some(cfg) = opts.seat_search {
                b = b.with_search(cfg);
            }
            b
        };
        let inner = build_inner();
        let search_parity = opts.seat_search.is_some();
        let trace_shadow = (search_parity && trace_slot.is_some()).then(|| Box::new(build_inner()));
        let told = opts.tell_objective.then(|| {
            crate::scenario_told::Told::from_card(
                &file.objective.win,
                &file.objective.keep,
                end_turn,
                opts.tell_hold_city,
            )
        });
        session.replace_brain(
            seat,
            Box::new(crate::scenario_told::SeatBrain {
                inner,
                told,
                log: told_log.clone(),
                seen: 0,
                trace: trace_slot.clone(),
                search_parity,
                trace_shadow,
            }),
        );
    }
    let mut city_changes = Vec::new();
    let mut trace = Vec::new();
    let mut status: Status = active.status(&session.state);
    let mut timeline = vec![TurnPoint {
        turn: status.turn,
        score: status.score,
        cities: session.state.cities_of(seat).count() as u32,
        combat_units: combat_units(&session.state, seat),
    }];
    let (mut decisions, mut economy, mut diplomacy) = (vec![], vec![], vec![]);
    let mut first_war_turn = None;
    let limit = file.objective.turns.saturating_add(1);
    let mut played = 0;
    while status.outcome == Outcome::Playing && played < limit {
        let turn = session.state.turn;
        let mut orders = session.ai_orders();
        if let Some(r) = &file.rusher {
            legatum_wasm::rusher::apply(&mut orders, &session.state, r);
        }
        let mine = orders.get(&seat).cloned().unwrap_or_default();
        if turn < active.start.turn.saturating_add(decision_turns) {
            decisions.push(TurnOrders {
                turn,
                orders: mine.clone(),
            });
        }
        let eco: Vec<Order> = mine.iter().filter(|o| is_economy(o)).cloned().collect();
        if !eco.is_empty() {
            economy.push(TurnOrders { turn, orders: eco });
        }
        let dip: Vec<Order> = mine
            .iter()
            .filter(|o| legatum_core::diplomacy::is_diplomatic(o))
            .cloned()
            .collect();
        if first_war_turn.is_none() && dip.iter().any(|o| matches!(o, Order::DeclareWar { .. })) {
            first_war_turn = Some(turn);
        }
        if !dip.is_empty() {
            diplomacy.push(TurnOrders { turn, orders: dip });
        }
        if let Some(slot) = &trace_slot {
            for (t, executed, tr) in slot.lock().expect("trace").drain(..) {
                let orders = executed
                    .iter()
                    .map(|o| {
                        let (actor, action) = describe(&session.state, o);
                        let passes = legatum_core::rules::units::order_unit(o)
                            .and_then(|u| tr.passes.get(&u.0).cloned())
                            .unwrap_or_default();
                        TraceOrder {
                            actor,
                            action,
                            passes,
                        }
                    })
                    .collect();
                let plans = tr
                    .decisions
                    .iter()
                    .filter(|d| d.domain == "plan")
                    .map(|d| {
                        format!(
                            "{} {} {:?} {}",
                            d.outcome,
                            d.option,
                            d.score,
                            d.gate.as_deref().unwrap_or("")
                        )
                    })
                    .collect();
                trace.push(TraceTurn {
                    turn: t,
                    orders,
                    plans,
                });
            }
        }
        let before: Vec<legatum_core::CityId> =
            session.state.cities_of(seat).map(|c| c.id).collect();
        session.step(&orders);
        let after: Vec<legatum_core::CityId> =
            session.state.cities_of(seat).map(|c| c.id).collect();
        let name = |id: &legatum_core::CityId| {
            session
                .state
                .cities
                .get(id)
                .map_or_else(|| format!("city {}", id.0), |c| c.name.clone())
        };
        for id in before.iter().filter(|id| !after.contains(id)) {
            city_changes.push(CityChange {
                turn,
                city: name(id),
                taken: false,
            });
        }
        for id in after.iter().filter(|id| !before.contains(id)) {
            city_changes.push(CityChange {
                turn,
                city: name(id),
                taken: true,
            });
        }
        played += 1;
        status = active.status(&session.state);
        timeline.push(TurnPoint {
            turn: status.turn,
            score: status.score,
            cities: session.state.cities_of(seat).count() as u32,
            combat_units: combat_units(&session.state, seat),
        });
    }
    let search_events = session
        .brain(seat)
        .map_or_else(Vec::new, |b| b.search_events().to_vec());
    #[cfg(test)]
    let seat_search_profiles = session
        .state
        .players
        .iter()
        .map(|p| {
            (
                p.id.0,
                session
                    .brain(p.id)
                    .and_then(|b| b.plan_profile())
                    .and_then(|pr| pr.search),
            )
        })
        .collect();
    Ok(RunResult {
        run,
        seed: active.start.setup.seed.to_string(),
        outcome: status.outcome,
        score: status.score,
        reason: status.reason,
        ended_turn: status.turn,
        score_lines: status.score_lines,
        timeline,
        decisions,
        economy,
        diplomacy,
        first_war_turn,
        city_changes,
        told: std::mem::take(&mut *told_log.lock().expect("told log")),
        search_events,
        trace,
        #[cfg(test)]
        seat_search_profiles,
    })
}

#[derive(Debug, Serialize)]
pub struct Distribution {
    pub min: i32,
    pub p10: i32,
    pub p25: i32,
    pub median: i32,
    pub p75: i32,
    pub p90: i32,
    pub max: i32,
    /// Mean times 100, rounded down (integer math, like the rest of the sim output).
    pub mean_x100: i64,
}

pub fn distribution(scores: &[i32]) -> Distribution {
    if scores.is_empty() {
        return Distribution {
            min: 0,
            p10: 0,
            p25: 0,
            median: 0,
            p75: 0,
            p90: 0,
            max: 0,
            mean_x100: 0,
        };
    }
    let mut s = scores.to_vec();
    s.sort_unstable();
    let at = |pct: usize| s[((s.len() - 1) * pct + 50) / 100];
    let sum: i128 = s.iter().map(|&x| i128::from(x)).sum();
    let mean_x100 =
        (sum * 100 / s.len() as i128).clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    Distribution {
        min: s[0],
        p10: at(10),
        p25: at(25),
        median: at(50),
        p75: at(75),
        p90: at(90),
        max: s[s.len() - 1],
        mean_x100,
    }
}

/// Plain words for one order, from the state it was given in.
pub fn describe(state: &GameState, order: &Order) -> (String, String) {
    let unit = |id: &legatum_core::UnitId| {
        state.units.get(id).map_or_else(
            || format!("new unit #{}", id.0),
            |u| format!("{:?} #{} at ({},{})", u.kind, id.0, u.pos.q, u.pos.r),
        )
    };
    let city = |id: &legatum_core::CityId| {
        state
            .cities
            .get(id)
            .map_or_else(|| format!("city {}", id.0), |c| c.name.clone())
    };
    let place = |h: &legatum_core::Hex| {
        if let Some(c) = state.city_at(*h) {
            format!("{} ({},{})", c.name, h.q, h.r)
        } else if let Some(u) = state
            .units_at(*h)
            .find(|u| legatum_core::rules::is_military(u.kind))
        {
            format!(
                "{} {:?} ({},{})",
                legatum_core::scenario::empire_name(state, u.owner),
                u.kind,
                h.q,
                h.r
            )
        } else {
            format!("({},{})", h.q, h.r)
        }
    };
    let item = |i: &ProductionItem| match i {
        ProductionItem::Unit { unit } => format!("{unit:?}"),
        ProductionItem::Building { building } => format!("{building:?}"),
        ProductionItem::Wonder { building, tile } => {
            format!("{building:?} at ({},{})", tile.q, tile.r)
        }
        ProductionItem::Project { project } => format!("{project:?} project"),
        ProductionItem::Improvement { improvement, tile } => {
            format!("{improvement:?} at ({},{})", tile.q, tile.r)
        }
    };
    let team = |t: &legatum_core::TeamId| {
        state.players.iter().find(|p| p.team == *t).map_or_else(
            || format!("team {}", t.0),
            |p| legatum_core::scenario::empire_name(state, p.id),
        )
    };
    match order {
        Order::MoveUnit { unit: u, to } | Order::MoveUnitPath { unit: u, to, .. } => {
            (unit(u), format!("move to {}", place(to)))
        }
        Order::RangedAttack { unit: u, target } => (unit(u), format!("shoot {}", place(target))),
        Order::SleepUnit { unit: u, .. } => (unit(u), "sleep".into()),
        Order::SkipUnit { unit: u } => (unit(u), "skip".into()),
        Order::FoundCity { unit: u } => (unit(u), "found a city".into()),
        Order::DisbandUnit { unit: u } => (unit(u), "disband".into()),
        Order::UpgradeUnit { unit: u } => (unit(u), "upgrade".into()),
        Order::UpgradeSiege { unit: u } => (unit(u), "buy Siege".into()),
        Order::RemoveSiege { unit: u } => (unit(u), "remove Siege".into()),
        Order::PromoteUnit { unit: u, perk } => (unit(u), format!("promote {perk:?}")),
        Order::RenameUnit { unit: u, name } => (unit(u), format!("rename to {name}")),
        Order::Pillage { unit: u } => (unit(u), "pillage".into()),
        Order::SetAutomation {
            unit: u,
            automation,
            ..
        } => (unit(u), format!("automate {automation:?}")),
        Order::SetAutoFire {
            unit: u, enabled, ..
        } => (
            unit(u),
            if *enabled {
                "auto-fire"
            } else {
                "stop auto-fire"
            }
            .into(),
        ),
        Order::SetCampaign { city: c, members } => {
            (city(c), format!("campaign with {} units", members.len()))
        }
        Order::CampaignReport { groups } => {
            ("Army".into(), format!("{} campaign reports", groups.len()))
        }
        Order::SetProduction { city: c, item: i } => (city(c), format!("build {}", item(i))),
        Order::SetCityAutomation { city: c, focus, .. } => (
            city(c),
            focus.map_or_else(
                || "stop automatic building".into(),
                |focus| format!("build automatically: {focus:?}"),
            ),
        ),
        Order::Raze { city: c, razing } => {
            (city(c), if *razing { "raze" } else { "stop raze" }.into())
        }
        Order::PursueMission {
            chapter,
            route,
            city: at,
        } => (
            at.as_ref().map(city).unwrap_or_default(),
            format!(
                "{} mission {chapter}.{route}",
                if at.is_some() { "pursue" } else { "stop" }
            ),
        ),
        Order::SetProvinceFocus { province, focus } => {
            (format!("province {province}"), format!("focus {focus:?}"))
        }
        Order::RunByHand { city: c } => (
            c.as_ref().map(city).unwrap_or_default(),
            if c.is_some() {
                "run by hand"
            } else {
                "leave to governors"
            }
            .into(),
        ),
        Order::DeclineForge { city: c } => (city(c), "no Forge".into()),
        Order::SetProductionQueue { city: c, queue } => (
            city(c),
            format!(
                "build {}",
                if queue.is_empty() {
                    "nothing".to_string()
                } else {
                    queue.iter().map(item).collect::<Vec<_>>().join(" → ")
                }
            ),
        ),
        Order::BuyItem { city: c, item: i } => (city(c), format!("buy {}", item(i))),
        Order::BuyTile { city: c, tile } => (city(c), format!("buy the tile at {}", place(tile))),
        Order::BuyCity { city: c } => ("Empire".into(), format!("buy {}", city(c))),
        Order::Action { action } => ("Empire".into(), format!("{action:?}")),
        Order::Coalition { against, join } => (
            "Diplomacy".into(),
            format!(
                "{} the coalition against {}",
                if *join { "join" } else { "leave" },
                team(against)
            ),
        ),
        Order::GiveGold { to, amount } => (
            "Empire".into(),
            format!(
                "give {amount} Gold to {}",
                legatum_core::scenario::empire_name(state, *to)
            ),
        ),
        Order::AirStrike { plane, target } => (
            format!("aircraft {}", plane.0),
            format!("strike {}", place(target)),
        ),
        Order::Rebase { plane, to } => (
            format!("aircraft {}", plane.0),
            format!("rebase to {}", city(to)),
        ),
        Order::AirHeal { plane } => (format!("aircraft {}", plane.0), "heal".into()),
        Order::AirRecon { plane, target } => (
            format!("aircraft {}", plane.0),
            format!("recon {}", place(target)),
        ),
        Order::UpgradeAircraft { plane, .. } => (format!("aircraft {}", plane.0), "upgrade".into()),
        Order::SetResearch { tech } => ("Research".into(), format!("{tech:?}")),
        Order::SetScienceConversion { to } => {
            ("Research".into(), format!("convert Science to {to:?}"))
        }
        Order::SetReserve { kind, keep } => {
            ("Works".into(), format!("leave {keep} {}", kind.name()))
        }
        Order::MarketBuy {
            kind,
            amount,
            max_gold,
        } => (
            "Market".into(),
            format!("buy {amount} {} for at most {max_gold} Gold", kind.name()),
        ),
        Order::MarketSell { kind, amount } => {
            ("Market".into(), format!("sell {amount} {}", kind.name()))
        }
        Order::SetSellAbove { kind, above } => (
            "Market".into(),
            above.map_or_else(
                || format!("stop selling {} every turn", kind.name()),
                |above| format!("sell {} above {above} every turn", kind.name()),
            ),
        ),
        Order::SetResearchGoal { tech } => (
            "Research".into(),
            tech.map_or_else(|| "no goal".into(), |t| format!("goal {t:?}")),
        ),
        Order::SetResearchQueue { techs } => (
            "Research".into(),
            techs
                .first()
                .map_or_else(|| "nothing".into(), |t| format!("{t:?}")),
        ),
        Order::DeclareWar { against, .. } => (
            "Diplomacy".into(),
            format!("declare war on {}", team(against)),
        ),
        Order::ProposeTreaty { to, kind, .. } => (
            "Diplomacy".into(),
            format!("propose {kind:?} to {}", team(to)),
        ),
        Order::ProposeSettlement {
            to,
            cities,
            impose,
            concession,
        } => (
            "Diplomacy".into(),
            format!(
                "{} a Peace that settles {} cities with {}{}",
                if *impose { "impose" } else { "offer" },
                cities.len(),
                team(to),
                concession.map_or("", |_| " for a payment")
            ),
        ),
        Order::RespondToProposal {
            proposal, accept, ..
        } => {
            let offer = state
                .diplomacy
                .as_ref()
                .and_then(|d| d.proposals.iter().find(|p| p.id == *proposal))
                .map_or_else(
                    || "an offer".to_string(),
                    |p| format!("{:?} from {}", p.kind, team(&p.from)),
                );
            (
                "Diplomacy".into(),
                format!("{} {offer}", if *accept { "accept" } else { "decline" }),
            )
        }
        Order::WithdrawProposal { .. } => ("Diplomacy".into(), "withdraw an offer".into()),
        Order::BreakTreaty { with, .. } => (
            "Diplomacy".into(),
            format!("leave the Alliance with {}", team(with)),
        ),
    }
}

/// A decision turn, an actor, and how many runs gave each of its orders.
type DecisionRow = (u32, String, Vec<(String, usize)>);

/// For each decision turn and actor, how often each order was given across runs.
fn decision_table(start: &GameState, runs: &[RunResult], turns: u32) -> Vec<DecisionRow> {
    let mut table: BTreeMap<(u32, String), BTreeMap<String, usize>> = BTreeMap::new();
    for r in runs {
        for t in &r.decisions {
            // Descriptions use the start state: unit ids and cities are shared by every run.
            for o in &t.orders {
                let (actor, action) = describe(start, o);
                *table
                    .entry((t.turn, actor))
                    .or_default()
                    .entry(action)
                    .or_default() += 1;
            }
        }
    }
    table
        .into_iter()
        .filter(|((turn, _), _)| *turn < start.turn.saturating_add(turns))
        .map(|((turn, actor), counts)| {
            let mut counts: Vec<_> = counts.into_iter().collect();
            counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            (turn, actor, counts)
        })
        .collect()
}

pub fn run(cli: &Cli) -> Result<(), String> {
    let text =
        std::fs::read_to_string(&cli.file).map_err(|e| format!("{}: {e}", cli.file.display()))?;
    let file = if cli.fixture {
        ScenarioFile::parse_fixture(&text)?
    } else {
        ScenarioFile::parse(&text)?
    };
    let start = file.prepare()?;
    validate_objective_window(&start, file.seat, &file.objective)?;
    if cli.runs == 0 {
        return Err("--runs must be at least 1".into());
    }
    if cli.search.is_some() && cli.difficulty != AiDifficulty::Hard {
        return Err("--search requires --difficulty hard".into());
    }
    if cli.search.is_some_and(|c| c.omniscient) || cli.rival_search.is_some_and(|c| c.omniscient) {
        return Err("omniscient search is not supported in legatum-sim scenario".into());
    }
    if cli.rival_search.is_some() && !has_hard_rival_seat(&start, &file) {
        return Err(
            "--rival-search requires at least one eligible Hard rival seat in this scenario".into(),
        );
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(cli.threads.max(1))
        .build()
        .map_err(|e| e.to_string())?;
    let params = cli
        .ai_params
        .as_deref()
        .map(crate::load_params)
        .transpose()?;
    if cli.params_seat_only && params.is_none() {
        return Err("--params-seat-only needs --ai-params".into());
    }
    let began = std::time::Instant::now();
    let mut runs: Vec<RunResult> = pool.install(|| {
        (0..cli.runs)
            .into_par_iter()
            .map(|run| {
                let opts = SeatOptions {
                    params,
                    seat_only: cli.params_seat_only,
                    tell_objective: cli.tell_objective,
                    tell_hold_city: cli.tell_hold_city,
                    trace: cli.trace_run == Some(run),
                    seat_search: cli.search,
                    rival_search: cli.rival_search,
                };
                play(&file, cli.difficulty, run, cli.decision_turns, opts)
            })
            .collect::<Result<Vec<_>, String>>()
    })?;
    runs.sort_by_key(|r| r.run);
    if let Some(n) = cli.trace_run
        && let Some(r) = runs.iter().find(|r| r.run == n)
    {
        std::fs::create_dir_all(&cli.out).map_err(|e| e.to_string())?;
        let path = cli.out.join(format!("{}-trace-run{n}.json", file.id));
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&r.trace).expect("trace json"),
        )
        .map_err(|e| e.to_string())?;
    }
    let scores: Vec<i32> = runs.iter().map(|r| r.score).collect();
    let dist = distribution(&scores);
    let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
    for r in &runs {
        *outcomes.entry(format!("{:?}", r.outcome)).or_default() += 1;
    }
    let won = runs.iter().filter(|r| r.outcome == Outcome::Won).count();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for r in &runs {
        *reasons.entry(r.reason.clone()).or_default() += 1;
    }
    let wars: Vec<u32> = runs.iter().filter_map(|r| r.first_war_turn).collect();
    let decisions = decision_table(&start, &runs, cli.decision_turns);
    std::fs::create_dir_all(&cli.out).map_err(|e| e.to_string())?;
    let created_at = clock::timestamp(clock::unix_secs());
    let mut summary = serde_json::json!({
        "format": "legatum-scenario-baseline",
        "version": 1,
        "scenario": {"id": file.id, "revision": file.revision, "title": file.title,
            "seat": file.seat, "faction": file.faction, "state_hash": file.state.hash},
        "difficulty": cli.difficulty,
        "runs": cli.runs,
        "decision_turns": cli.decision_turns,
        "created_at": created_at,
        "engine_commit": legatum_wasm::history::ENGINE_COMMIT,
        "scores": dist,
        "outcomes": outcomes,
        "win_percent": won * 100 / runs.len(),
        "reasons": reasons,
        "first_war": {"runs": wars.len(), "turns": wars},
        "prediction": file.predictions,
        "decision_summary": decisions.iter().map(|(turn, actor, counts)| serde_json::json!({
            "turn": turn, "actor": actor,
            "orders": counts.iter().map(|(a, n)| serde_json::json!({"order": a, "runs": n})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "results": runs,
    });
    if cli.search.is_some() || cli.rival_search.is_some() {
        let rival_effective = cli
            .rival_search
            .unwrap_or_else(legatum_ai::search::SearchConfig::fast_hard);
        let obj = summary.as_object_mut().expect("summary is a JSON object");
        obj.insert(
            "seat_search".into(),
            serde_json::json!(cli.search.map(|c| c.label())),
        );
        obj.insert(
            "rival_search".into(),
            serde_json::json!(rival_effective.label()),
        );
    }
    let json_path = cli.out.join(format!("{}-baseline.json", file.id));
    std::fs::write(
        &json_path,
        serde_json::to_string_pretty(&summary).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    let md = markdown(
        &file,
        cli,
        &runs,
        &dist,
        &outcomes,
        won,
        &reasons,
        &wars,
        &decisions,
        &created_at,
        began.elapsed().as_secs(),
    );
    let md_path = cli.out.join(format!("{}-baseline.md", file.id));
    std::fs::write(&md_path, md).map_err(|e| e.to_string())?;
    let mut turns_taken: Vec<u32> = runs
        .iter()
        .filter(|r| r.outcome == Outcome::Won)
        .map(|r| r.ended_turn.saturating_sub(start.turn))
        .collect();
    turns_taken.sort_unstable();
    let median_turns = turns_taken.get(turns_taken.len() / 2).copied();
    if cli.record {
        let mut updated = ScenarioFile::parse(&text)?;
        updated.baseline = Some(legatum_wasm::scenario::Baseline {
            runs: cli.runs,
            difficulty: cli.difficulty,
            median: dist.median,
            p10: dist.p10,
            p90: dist.p90,
            win_percent: (!file.objective.win.is_empty()).then(|| (won * 100 / runs.len()) as u32),
            median_turns,
            measured_at: created_at.clone(),
        });
        let mut json = serde_json::to_string_pretty(&updated).expect("scenario JSON");
        json.push('\n');
        std::fs::write(&cli.file, json).map_err(|e| e.to_string())?;
    }
    if cli.search.is_some() || cli.rival_search.is_some() {
        let seat_label = cli.search.map_or_else(|| "none".to_string(), |c| c.label());
        let rival_label = cli
            .rival_search
            .unwrap_or_else(legatum_ai::search::SearchConfig::fast_hard)
            .label();
        println!(
            "{}: median {} (p10 {}, p90 {}), won {won}/{} [seat={seat_label}, rival={rival_label}] -> {}",
            file.id,
            dist.median,
            dist.p10,
            dist.p90,
            runs.len(),
            md_path.display()
        );
    } else {
        println!(
            "{}: median {} (p10 {}, p90 {}), won {won}/{} -> {}",
            file.id,
            dist.median,
            dist.p10,
            dist.p90,
            runs.len(),
            md_path.display()
        );
    }
    Ok(())
}

/// A value in hundredths as a decimal, e.g. -125 -> "-1.25". The sign is kept for values between -1 and 0.
fn hundredths(v: i64) -> String {
    let a = v.unsigned_abs();
    format!("{}{}.{:02}", if v < 0 { "-" } else { "" }, a / 100, a % 100)
}

#[allow(clippy::too_many_arguments)]
fn markdown(
    file: &ScenarioFile,
    cli: &Cli,
    runs: &[RunResult],
    dist: &Distribution,
    outcomes: &BTreeMap<String, usize>,
    won: usize,
    reasons: &BTreeMap<String, usize>,
    wars: &[u32],
    decisions: &[DecisionRow],
    created_at: &str,
    seconds: u64,
) -> String {
    let n = runs.len();
    let p = &file.predictions.ai_score;
    let search_meta = if cli.search.is_some() || cli.rival_search.is_some() {
        let seat_label = cli.search.map_or_else(|| "none".to_string(), |c| c.label());
        let rival_label = cli
            .rival_search
            .unwrap_or_else(legatum_ai::search::SearchConfig::fast_hard)
            .label();
        format!(" · seat search `{seat_label}` · rival search `{rival_label}`")
    } else {
        String::new()
    };
    let mut out = format!(
        "# Scenario baseline: {} (`{}` r{})\n\n{} · seat {} ({:?}) · AI difficulty {:?}{search_meta} · {} runs · {} · {}s\n\n",
        file.title,
        file.id,
        file.revision,
        created_at,
        file.seat.0,
        file.faction,
        cli.difficulty,
        n,
        legatum_wasm::history::ENGINE_COMMIT,
        seconds
    );
    out += &format!(
        "**Objective:** {} ({} turns)\n\n",
        file.objective.summary, file.objective.turns
    );
    out += "## Score\n\n| | Predicted | Measured |\n|---|---|---|\n";
    out += &format!("| Median | {} | {} |\n", p.median, dist.median);
    out += &format!(
        "| Range | {} to {} | p10 {} to p90 {} (min {}, max {}) |\n",
        p.low, p.high, dist.p10, dist.p90, dist.min, dist.max
    );
    if file.objective.win.is_empty() {
        out += "| Objective met | n/a (score only) | n/a |\n";
    } else {
        out += &format!(
            "| Objective met | {}% | {}% ({won}/{n}) |\n",
            p.win_percent,
            won * 100 / n
        );
    }
    out += &format!("| Mean | | {} |\n\n", hundredths(dist.mean_x100));
    out += "Outcomes: ";
    out += &outcomes
        .iter()
        .map(|(k, v)| format!("{k} {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    out += "\n\nHow runs ended:\n\n";
    let mut reasons: Vec<_> = reasons.iter().collect();
    reasons.sort_by(|a, b| b.1.cmp(a.1));
    for (r, c) in reasons.iter().take(8) {
        out += &format!(
            "- {c} × {}\n",
            if r.is_empty() { "(still playing)" } else { r }
        );
    }
    out += "\nScore histogram:\n\n```\n";
    let lo = i64::from(dist.min);
    let span = (i64::from(dist.max) - lo).max(1);
    let bins = 10.min(n).max(1) as i64;
    let width = ((span + bins) / bins).max(1);
    let mut counts = vec![0usize; bins as usize];
    for r in runs {
        let bucket = ((i64::from(r.score) - lo).max(0) / width).min(bins - 1);
        counts[bucket as usize] += 1;
    }
    for (i, c) in counts.iter().enumerate() {
        let from = lo + i as i64 * width;
        // An empty bin ends at the bar, without trailing whitespace (git diff --check).
        let line = format!(
            "{:>6} to {:>6} | {}",
            from,
            from + width - 1,
            "#".repeat(*c)
        );
        out += line.trim_end();
        out += "\n";
    }
    out += "```\n\n";
    out += &format!(
        "First war declared by the seat: {} of {n} runs{}\n\n",
        wars.len(),
        if wars.is_empty() {
            String::new()
        } else {
            let mut w = wars.to_vec();
            w.sort_unstable();
            format!(" (median turn {})", w[w.len() / 2])
        }
    );
    out += &format!(
        "## Key decisions, first {} turns\n\nEach line: what the AI ordered, in how many of the {n} runs.\n\n",
        cli.decision_turns
    );
    let mut last_turn = 0;
    for (turn, actor, counts) in decisions {
        if *turn != last_turn {
            out += &format!("\n### Turn {turn}\n\n");
            last_turn = *turn;
        }
        out += &format!(
            "- **{actor}**: {}\n",
            counts
                .iter()
                .take(4)
                .map(|(a, c)| format!("{a} ({c})"))
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
    out += "\n## Predictions (written before any run)\n\n";
    out += &format!(
        "- Good play: {}\n- Predicted AI play: {}\n",
        file.predictions.good_play, file.predictions.ai_play
    );
    out
}

pub fn main(args: Vec<String>) -> Result<(), String> {
    use clap::Parser;
    let cli = Cli::try_parse_from(args).map_err(|e| e.to_string())?;
    run(&cli)
}

#[cfg(test)]
mod tests {
    use super::{AiDifficulty, ScenarioFile, SeatOptions, distribution, hundredths, play};

    #[test]
    fn mean_keeps_its_sign_below_zero() {
        assert_eq!(hundredths(distribution(&[0, -1]).mean_x100), "-0.50");
        assert_eq!(
            hundredths(distribution(&[-1, -1, -1, -2]).mean_x100),
            "-1.25"
        );
        assert_eq!(hundredths(distribution(&[1, 2]).mean_x100), "1.50");
        assert_eq!(hundredths(0), "0.00");
    }

    #[test]
    fn distribution_handles_empty_singleton_and_extreme_i32_scores_without_overflow() {
        let empty = distribution(&[]);
        assert_eq!(
            (empty.min, empty.median, empty.max, empty.mean_x100),
            (0, 0, 0, 0)
        );
        let single = distribution(&[-7]);
        assert_eq!(
            (
                single.min,
                single.p10,
                single.median,
                single.p90,
                single.max,
                single.mean_x100
            ),
            (-7, -7, -7, -7, -7, -700)
        );
        let extreme = distribution(&[i32::MIN, i32::MAX]);
        assert_eq!((extreme.min, extreme.max), (i32::MIN, i32::MAX));
        assert_eq!(extreme.mean_x100, -50);

        // Histogram rendering must handle wide negative-to-positive i32 score ranges without overflow.
        let file =
            ScenarioFile::parse_fixture(include_str!("../../../scenarios/opening-race.json"))
                .unwrap();
        let cli = <super::Cli as clap::Parser>::try_parse_from(["scenario", "x.json"]).unwrap();
        let mk_run = |run, score| super::RunResult {
            run,
            seed: run.to_string(),
            outcome: super::Outcome::Lost,
            score,
            reason: String::new(),
            ended_turn: 10,
            score_lines: vec![],
            timeline: vec![],
            decisions: vec![],
            economy: vec![],
            diplomacy: vec![],
            first_war_turn: None,
            city_changes: vec![],
            told: vec![],
            search_events: vec![],
            trace: vec![],
            seat_search_profiles: Default::default(),
        };
        let runs = vec![mk_run(0, i32::MIN), mk_run(1, i32::MAX)];
        let md = super::markdown(
            &file,
            &cli,
            &runs,
            &extreme,
            &std::collections::BTreeMap::from([("Lost".into(), 2)]),
            0,
            &std::collections::BTreeMap::new(),
            &[],
            &[],
            "2026-12-26T00:00:00Z",
            0,
        );
        assert!(md.contains("Score histogram:") && md.contains('#'));
    }

    /// As `--ai-params` does to every AI seat: the opponents keep the shipped Hard, search included.
    /// In each of these scenarios, opponents without the search play a different game.
    #[test]
    fn an_empty_params_file_changes_nothing() {
        let empty: &'static legatum_ai::AiParams = Box::leak(Box::new(
            serde_json::from_str(r#"{"schema":1,"name":"empty"}"#).unwrap(),
        ));
        for json in [
            include_str!("../../../scenarios/opening-race.json"),
            include_str!("../../../scenarios/runaway-conqueror.json"),
            include_str!("../../../scenarios/rush-defense.json"),
        ] {
            let file = ScenarioFile::parse_fixture(json).unwrap();
            let game = |params| {
                let opts = SeatOptions {
                    params,
                    ..SeatOptions::default()
                };
                let result = play(&file, AiDifficulty::Hard, 0, 99, opts).unwrap();
                serde_json::to_string(&result).unwrap()
            };
            assert!(game(None) == game(Some(empty)), "{}", file.title);
        }
    }

    #[test]
    fn play_rejects_unrepresentable_or_overflowing_scored_deadlines_before_evaluation() {
        use super::{MAX_SCENARIO_TURNS, validate_deadline, validate_objective_window};

        // Exact boundary right inside vs right above MAX_SCENARIO_TURNS.
        assert_eq!(
            validate_deadline(132, MAX_SCENARIO_TURNS),
            Ok(132 + MAX_SCENARIO_TURNS)
        );
        assert!(validate_deadline(132, MAX_SCENARIO_TURNS + 1).is_err());
        assert!(validate_deadline(132, 110_000_000).is_err());
        assert!(validate_deadline(132, 4_294_967_163).is_err());
        assert!(validate_deadline(u32::MAX - 5, 10).is_err());

        // Turn-132 scenario with immediate `cities:1` win + TurnsLeft(20) scoring.
        let mut file = ScenarioFile::parse_fixture(include_str!(
            "../../../scenarios/lab/swiss-hold-biel.json"
        ))
        .unwrap();
        file.objective.win = vec![legatum_core::scenario::Condition::MinCities(1)];
        file.objective.end_on_win = true;
        file.objective.keep.clear();
        file.objective.score = vec![
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::ObjectiveMet,
                weight: 300,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::TurnsLeft,
                weight: 20,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::Cities,
                weight: 50,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::StartingCitiesHeld,
                weight: 100,
            },
        ];

        // Exact safe boundary succeeds cleanly with positive non-wrapped score.
        file.objective.turns = MAX_SCENARIO_TURNS;
        let res = play(&file, AiDifficulty::Normal, 0, 5, SeatOptions::default()).unwrap();
        assert_eq!(res.outcome, super::Outcome::Won);
        assert!(res.score > 2_000_000, "unexpected score {}", res.score);

        // Right above boundary, weighted-TurnsLeft overflow, i32-cast wrap, and u32 overflow all fail cleanly.
        for bad_turns in [MAX_SCENARIO_TURNS + 1, 110_000_000, 4_294_967_163, u32::MAX] {
            file.objective.turns = bad_turns;
            let err = play(&file, AiDifficulty::Normal, 0, 5, SeatOptions::default()).unwrap_err();
            assert!(
                err.contains("limit") || err.contains("overflow"),
                "turns={bad_turns}: {err}"
            );
        }

        // Even within MAX_SCENARIO_TURNS, extreme TurnsLeft weights that would overflow i32 are rejected.
        let start = file.prepare().unwrap();
        file.objective.turns = MAX_SCENARIO_TURNS;
        file.objective.score[1].weight = 30_000;
        let weight_err = validate_objective_window(&start, file.seat, &file.objective).unwrap_err();
        assert!(weight_err.contains("overflows i32"), "{weight_err}");

        // Regression test: empire-wide Population across multiple cities (e.g. 11 cities x pop
        // 1,000 = 11,000) with ObjectiveMet(57_483_648) + Population(190_000) must be rejected
        // rather than overflowing i32 during evaluation.
        file.objective.turns = 1;
        file.objective.score = vec![
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::ObjectiveMet,
                weight: 57_483_648,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::Population,
                weight: 190_000,
            },
        ];
        let pop_err = validate_objective_window(&start, file.seat, &file.objective).unwrap_err();
        assert!(pop_err.contains("overflows i32"), "{pop_err}");

        // Sum overflow across individually valid terms (including left-to-right running sum before
        // a later negative term) must also be rejected.
        file.objective.score = vec![
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::ObjectiveMet,
                weight: 2_147_000_000,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::Population,
                weight: 1,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::Cities,
                weight: -1_000,
            },
        ];
        let sum_err = validate_objective_window(&start, file.seat, &file.objective).unwrap_err();
        assert!(sum_err.contains("overflow i32"), "{sum_err}");

        // Reasonable Population card passes cleanly and evaluates without overflow.
        file.objective.score = vec![
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::ObjectiveMet,
                weight: 300,
            },
            legatum_core::scenario::ScoreTerm {
                metric: legatum_core::scenario::Metric::Population,
                weight: 10,
            },
        ];
        assert!(validate_objective_window(&start, file.seat, &file.objective).is_ok());
        let ok_pop = play(&file, AiDifficulty::Normal, 0, 5, SeatOptions::default()).unwrap();
        assert_eq!(ok_pop.outcome, super::Outcome::Won);
        assert!(
            ok_pop.score > 300,
            "unexpected population score {}",
            ok_pop.score
        );
    }

    #[test]
    fn scenario_cli_parses_search_and_rival_search_flags_and_rejects_invalid() {
        use clap::Parser;
        let default = super::Cli::try_parse_from(["scenario", "x.json"]).unwrap();
        assert_eq!(default.search, None);
        assert_eq!(default.rival_search, None);

        let live = super::Cli::try_parse_from([
            "scenario",
            "x.json",
            "--search",
            "live",
            "--rival-search",
            "fast",
        ])
        .unwrap();
        assert_eq!(
            live.search,
            Some(legatum_ai::search::SearchConfig::live_hard())
        );
        assert_eq!(
            live.rival_search,
            Some(legatum_ai::search::SearchConfig::fast_hard())
        );

        let custom = super::Cli::try_parse_from([
            "scenario",
            "x.json",
            "--search",
            "k=0,jt,jtd=2,vf,wp",
            "--rival-search",
            "live",
        ])
        .unwrap();
        assert_eq!(
            custom.search,
            Some(legatum_ai::search::SearchConfig::parse("k=0,jt,jtd=2,vf,wp").unwrap())
        );
        assert_eq!(
            custom.rival_search,
            Some(legatum_ai::search::SearchConfig::live_hard())
        );

        for flag in ["--search", "--rival-search"] {
            for bad in ["", "  ", ",", "bogus", "jta"] {
                assert!(
                    super::Cli::try_parse_from(["scenario", "x.json", flag, bad]).is_err(),
                    "expected {flag} {bad:?} to fail"
                );
            }
        }

        // Non-Hard --difficulty with --search and omniscient specs are cleanly rejected.
        let file =
            ScenarioFile::parse_fixture(include_str!("../../../scenarios/opening-race.json"))
                .unwrap();
        let non_hard = play(
            &file,
            AiDifficulty::Normal,
            0,
            5,
            SeatOptions {
                seat_search: Some(legatum_ai::search::SearchConfig::live_hard()),
                ..SeatOptions::default()
            },
        )
        .unwrap_err();
        assert!(non_hard.contains("--difficulty hard"), "{non_hard}");

        let omni = legatum_ai::search::SearchConfig::parse("k=1,h=4,d=1,omniscient").unwrap();
        for opts in [
            SeatOptions {
                seat_search: Some(omni),
                ..SeatOptions::default()
            },
            SeatOptions {
                rival_search: Some(omni),
                ..SeatOptions::default()
            },
        ] {
            let err = play(&file, AiDifficulty::Hard, 0, 5, opts).unwrap_err();
            assert!(err.contains("omniscient"), "{err}");
        }

        // Silent no-op --rival-search on a scenario with zero Hard rival seats is rejected.
        let mut normal_rivals = file.clone();
        normal_rivals.difficulty = AiDifficulty::Normal;
        let err = play(
            &normal_rivals,
            AiDifficulty::Hard,
            0,
            5,
            SeatOptions {
                rival_search: Some(legatum_ai::search::SearchConfig::live_hard()),
                ..SeatOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("Hard rival seat"), "{err}");
    }

    #[test]
    fn scenario_seat_search_runs_live_joint_tactics_deterministically_and_preserves_default() {
        // Strictly a train engaged scenario (never held-out).
        let file = ScenarioFile::parse_fixture(include_str!(
            "../../../scenarios/war/war-german-air-early.json"
        ))
        .unwrap();
        let live = legatum_ai::search::SearchConfig::live_hard();
        let jtd3_no_air = legatum_ai::search::SearchConfig::parse("k=0,jt,jtd=3,vf,wp").unwrap();
        let fast = legatum_ai::search::SearchConfig::fast_hard();

        // Default (seat_search: None, rival_search: None): file.seat runs plain ScriptedBrain
        // (zero joint_tactics events), while non-seat Hard rivals run fast_hard().
        let base = play(&file, AiDifficulty::Hard, 0, 5, SeatOptions::default()).unwrap();
        assert!(
            base.search_events.is_empty(),
            "default scenario seat must not emit search events"
        );
        assert_eq!(base.seat_search_profiles.get(&file.seat.0), Some(&None));
        let hard_rivals: Vec<u8> = base
            .seat_search_profiles
            .iter()
            .filter_map(|(&id, cfg)| (id != file.seat.0 && cfg.is_some()).then_some(id))
            .collect();
        assert!(
            !hard_rivals.is_empty(),
            "war scenario should have at least one Hard rival seat"
        );
        for &rival_id in &hard_rivals {
            assert_eq!(base.seat_search_profiles[&rival_id], Some(fast));
        }

        // Default JSON omits `search_events` completely.
        let base_json = serde_json::to_value(&base).unwrap();
        assert!(base_json.get("search_events").is_none());

        // seat_search: Some(live_hard()): file.seat actually runs joint_tactics depth=3
        // (horizon=4, air=true) and is bit-identical across repeated runs AND traced runs.
        let live_opts = SeatOptions {
            seat_search: Some(live),
            ..SeatOptions::default()
        };
        let live_a = play(&file, AiDifficulty::Hard, 0, 12, live_opts).unwrap();
        let live_b = play(&file, AiDifficulty::Hard, 0, 12, live_opts).unwrap();
        assert_eq!(
            serde_json::to_string(&live_a).unwrap(),
            serde_json::to_string(&live_b).unwrap(),
            "scenario play with seat_search: live_hard() must be deterministic"
        );
        let live_traced = play(
            &file,
            AiDifficulty::Hard,
            0,
            12,
            SeatOptions {
                trace: true,
                ..live_opts
            },
        )
        .unwrap();
        assert_eq!(
            serde_json::to_string(&live_a).unwrap(),
            serde_json::to_string(&live_traced).unwrap(),
            "traced and untraced --search live scenario runs must produce identical results/orders"
        );
        assert!(
            !live_traced.trace.is_empty() && live_traced.trace.iter().any(|t| !t.orders.is_empty()),
            "traced --search live run must populate per-turn trace entries"
        );

        assert_eq!(
            live_a.seat_search_profiles.get(&file.seat.0),
            Some(&Some(live))
        );
        for &rival_id in &hard_rivals {
            assert_eq!(live_a.seat_search_profiles[&rival_id], Some(fast));
        }
        let jt_events: Vec<_> = live_a
            .search_events
            .iter()
            .filter(|e| e.trigger == "joint_tactics")
            .collect();
        assert!(
            !jt_events.is_empty(),
            "seat_search: live_hard() must actually fire joint_tactics on engaged train scenario"
        );
        assert!(
            jt_events.iter().all(|e| e.horizon == 4),
            "live_hard() joint_tactics (jtd=3) must run at horizon=4: {:?}",
            jt_events.iter().map(|e| e.horizon).collect::<Vec<_>>()
        );

        // Non-vacuous proof that `jta` (`air=true`) actually executed under `live_hard()`:
        // run `live` (`jtd=3,jta`) vs `k=0,jt,jtd=3,vf,wp` (`jta=false`) on the aircraft-owning
        // seat in `war-german-air-early.json` (which has 4 active Bombers on turn 210) and
        // verify `jta` changes the seat's search events or orders.
        let mut air_file = file.clone();
        let air_start = air_file.stored_state().unwrap();
        let air_city = air_start
            .aircraft
            .first()
            .expect("war-german-air-early must have active aircraft")
            .city;
        let air_owner = air_start.cities[&air_city].owner;
        air_file.seat = air_owner;
        air_file.faction = air_start.player(air_owner).faction;
        air_file.objective.turns = 4;
        let air_live = play(
            &air_file,
            AiDifficulty::Hard,
            0,
            4,
            SeatOptions {
                seat_search: Some(live),
                ..SeatOptions::default()
            },
        )
        .unwrap();
        let air_no_jta = play(
            &air_file,
            AiDifficulty::Hard,
            0,
            4,
            SeatOptions {
                seat_search: Some(jtd3_no_air),
                ..SeatOptions::default()
            },
        )
        .unwrap();
        assert!(
            air_live
                .search_events
                .iter()
                .any(|e| e.trigger == "joint_tactics" && e.horizon == 4),
            "air seat must run joint_tactics at horizon=4"
        );
        assert_ne!(
            serde_json::to_string(&air_live).unwrap(),
            serde_json::to_string(&air_no_jta).unwrap(),
            "live_hard() (jtd=3,jta) must diverge from jtd=3 without jta on the aircraft-owning seat"
        );

        // S1 parity check: `SeatBrain` with `seat_search: Some(live)` matches shipped `Session`
        // `SearchBrain` bit-for-bit on every turn of a non-Aztec/Celt scenario (Germany seat 2).
        {
            let mut start = file.prepare().unwrap();
            start.setup.seed = super::run_seed(start.setup.seed, 0);
            start.setup.players[file.seat.0 as usize].difficulty = AiDifficulty::Hard;
            let mut raw_session = super::Session::from_state_with_hard_search(
                start,
                |_| super::BrainKind::Scripted,
                fast,
            );
            raw_session.history = None;
            let seat = file.seat;
            let raw_seat_brain = legatum_wasm::session::make_brain_with_hard_search(
                super::BrainKind::Scripted,
                &raw_session.state,
                seat,
                live,
            );
            raw_session.replace_brain(seat, raw_seat_brain);
            let mut raw_decisions = Vec::new();
            for _ in 0..live_a.decisions.len() {
                let turn = raw_session.state.turn;
                let mut orders = raw_session.ai_orders();
                if let Some(r) = &file.rusher {
                    legatum_wasm::rusher::apply(&mut orders, &raw_session.state, r);
                }
                raw_decisions.push((turn, orders.get(&seat).cloned().unwrap_or_default()));
                raw_session.step(&orders);
            }
            let seat_decisions: Vec<_> = live_a
                .decisions
                .iter()
                .map(|d| (d.turn, d.orders.clone()))
                .collect();
            assert_eq!(
                seat_decisions, raw_decisions,
                "scenario SeatBrain --search live must match shipped Session SearchBrain bit-for-bit"
            );
        }

        // rival_search: Some(live_hard()) configures non-seat Hard rivals to live_hard().
        let rival_live = play(
            &file,
            AiDifficulty::Hard,
            0,
            5,
            SeatOptions {
                seat_search: None,
                rival_search: Some(live),
                ..SeatOptions::default()
            },
        )
        .unwrap();
        assert_eq!(
            rival_live.seat_search_profiles.get(&file.seat.0),
            Some(&None)
        );
        assert!(rival_live.search_events.is_empty());
        for &rival_id in &hard_rivals {
            assert_eq!(
                rival_live.seat_search_profiles[&rival_id],
                Some(live),
                "rival seat {rival_id} should run live_hard()"
            );
        }

        // CLI run() logs seat_search & rival_search in JSON/markdown when specified and omits
        // them when unset.
        let dir =
            std::env::temp_dir().join(format!("legatum-scenario-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let default_dir = dir.join("default");
        let search_dir = dir.join("search");
        let scenario_path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scenarios/opening-race.json"
        );
        let cli_default = <super::Cli as clap::Parser>::try_parse_from([
            "scenario",
            scenario_path,
            "--fixture",
            "--runs",
            "1",
            "--threads",
            "1",
            "--out",
            default_dir.to_str().unwrap(),
        ])
        .unwrap();
        super::run(&cli_default).unwrap();
        let default_json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(default_dir.join("opening-race-baseline.json")).unwrap(),
        )
        .unwrap();
        assert!(default_json.get("seat_search").is_none());
        assert!(default_json.get("rival_search").is_none());
        let default_md =
            std::fs::read_to_string(default_dir.join("opening-race-baseline.md")).unwrap();
        assert!(!default_md.contains("seat search"));

        let cli_search = <super::Cli as clap::Parser>::try_parse_from([
            "scenario",
            scenario_path,
            "--fixture",
            "--runs",
            "1",
            "--threads",
            "1",
            "--search",
            "live",
            "--rival-search",
            "fast",
            "--out",
            search_dir.to_str().unwrap(),
        ])
        .unwrap();
        super::run(&cli_search).unwrap();
        let search_json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(search_dir.join("opening-race-baseline.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(search_json["seat_search"], live.label());
        assert_eq!(search_json["rival_search"], fast.label());
        let search_md =
            std::fs::read_to_string(search_dir.join("opening-race-baseline.md")).unwrap();
        assert!(
            search_md.contains(&format!(
                "seat search `{}` · rival search `{}`",
                live.label(),
                fast.label()
            )),
            "{search_md}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
