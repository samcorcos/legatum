//! Phase 2 Counterfactual Opportunity Harness (`G2 / G3` Pipeline, Consensus RFC `#3236`).
//!
//! Samples real branch positions from deterministic 6p self-play seeds (at turns `20,40,60,80,100`)
//! and/or local tape / save JSON files. At each branch position, enumerates all feasible competing
//! candidate operations strictly from the seat's fog-safe `PlayerView`:
//! - `continue` (incumbent shipped Hard `SearchConfig::experimental_full()`, unmodified)
//! - `strike` (`OperationKind::Strike` on top nearest/highest-VP enemy cities within range)
//! - `defend` (`OperationKind::Pin { plan: PlanKind::Hold { city } }` on threatened own cities)
//! - `expand` (`OperationKind::Pin { plan: PlanKind::Economy }`)
//!
//! Extracts a 23-feature fog-safe fixed-point `i32` vector (`1000 = 1.0`, matching
//! `Candidate.terms` / `value_fn.rs`) per `(position, candidate_op)`, then runs paired
//! natural-end (`T500`) simulations in parallel via Rayon (deduplicating the shared `Continue`
//! rollout across all seats at the same `(game, turn, salt)` and flattening all jobs so
//! Hetzner 20-core and GitHub Actions 64-vCPU runners stay saturated).
//!
//! Usage:
//!   cargo run --release -p legatum-sim --example op_opportunity_bench -- \
//!       --games 4 --seeds 4 --out /tmp/op_opportunity.csv
//!   cargo run --release -p legatum-sim --example op_opportunity_bench -- --self-test

use clap::Parser;
use legatum_ai::operation::{Operation, OperationKind, OperationOutcome};
use legatum_ai::plan::PlanKind;
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{Brain, OpponentMemory, ScriptedBrain};
use legatum_core::rng::{Rng, purpose};
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{
    AiDifficulty, CityId, Faction, GameSetup, GameState, Order, PlayerId, TeamId, UnitKind, army,
    data, player_view, player_view_cached, public_view, resolve_turn,
};
use legatum_wasm::session::{BrainKind, OrderMap, Session, brain_seed};
use legatum_wasm::tape::{Tape, parse_hash};
use rayon::prelude::*;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

const FEATURE_NAMES: &[&str] = &[
    "f_op_is_strike",
    "f_op_is_defend",
    "f_op_is_expand",
    "f_op_buy",
    "f_strike_force_ratio",
    "f_strike_dist",
    "f_strike_walls",
    "f_strike_era_gap",
    "f_strike_treasury_ratio",
    "f_strike_active_wars",
    "f_strike_target_vp",
    "f_strike_home_threat",
    "f_strike_at_war",
    "f_strike_target_hp_pct",
    "f_strike_mil_ready",
    "f_strike_target_visible",
    "f_strike_turn_phase",
    "f_defend_home_threat",
    "f_defend_force_ratio",
    "f_defend_city_vp",
    "f_expand_cities_gap",
    "f_expand_home_threat",
    "f_expand_turn_phase",
];

const NUM_FEATURES: usize = FEATURE_NAMES.len();

#[derive(Parser, Debug)]
#[command(
    name = "op_opportunity_bench",
    about = "Phase 2 Counterfactual Opportunity Harness (G2/G3 pipeline)"
)]
struct Cli {
    /// Number of self-play source games to sample (defaults to 4 when no --tape is given, 0 otherwise).
    #[arg(long)]
    games: Option<usize>,

    /// Starting map seed for self-play source games.
    #[arg(long, default_value_t = 9001)]
    start_seed: u64,

    /// Number of paired rollout seeds (salts) per branch position.
    /// Salt 0 uses exact unmodified shipped Hard brain seeds; salts 1..S-1 use shared salted seeds.
    /// G2 split-salt confirmation requires >= 4 total salts (>= 2 discovery + >= 2 confirmation).
    #[arg(long, alias = "salts", default_value_t = 4)]
    seeds: usize,

    /// Number of players in self-play source games (2..=8).
    #[arg(long, default_value_t = 6)]
    players: usize,

    /// Comma-separated branch sample turns (e.g. "20,40,60,80,100").
    #[arg(long, default_value = "20,40,60,80,100")]
    turns: String,

    /// Alive seats to sample: "all", "human" (pre-normalization human tape seats; rejected on self-play or AI-only tapes), or comma-separated seat indices ("0,1").
    #[arg(long, default_value = "all")]
    seats: String,

    /// Maximum number of Strike(target_city) candidates enumerated per branch position.
    #[arg(long, default_value_t = 4)]
    max_strikes: usize,

    /// Maximum number of Defend(threatened_city) candidates enumerated per branch position.
    #[arg(long, default_value_t = 2)]
    max_defends: usize,

    /// Maximum hex distance from own cities/units for a feasible Strike target.
    #[arg(long, default_value_t = 16)]
    strike_range: i32,

    /// Turn budget for injected candidate operations.
    #[arg(long, default_value_t = 24)]
    op_turns: u32,

    /// Roster radius around target city for Strike operations.
    #[arg(long, default_value_t = 18)]
    strike_radius: i32,

    /// Also enumerate bought Strike (`buy: true`) variants alongside standard `buy: false` strikes.
    #[arg(long, default_value_t = false)]
    include_buy_strike: bool,

    /// Also enumerate `Strike::Prepare` (`PrepareStrike`) timing-attack buildup candidates on
    /// peace-time targets. Note: `PrepareStrike` uses `buy: true` (bounded by the Prepare Gold
    /// floor), so pair with `--include-buy-strike` when isolating Prepare buildup vs cold bought
    /// `Strike` (comparing against default `buy: false` cold `Strike` confounds buildup + buys).
    #[arg(long, default_value_t = false)]
    include_prepare_strike: bool,

    /// Natural-end turn cap (default 500, matching standard Legatum turn limit).
    #[arg(long, default_value_t = 500)]
    turn_cap: u32,

    /// Optional local tape / recording / .legatum save JSON files to sample branch positions from.
    #[arg(long)]
    tape: Vec<PathBuf>,

    /// Output path (.csv or .jsonl).
    #[arg(long, default_value = "/tmp/op_opportunity.csv")]
    out: PathBuf,

    /// Output format: "csv" or "jsonl" (auto-detected from --out extension if omitted).
    #[arg(long)]
    format: Option<String>,

    /// Run built-in 6-player parity, tape-warmup, and smoke self-test.
    #[arg(long, default_value_t = false)]
    self_test: bool,
}

#[derive(Clone, Debug)]
enum CandidateSpec {
    Continue,
    Strike {
        against: TeamId,
        target: CityId,
        buy: bool,
    },
    PrepareStrike {
        against: TeamId,
        target: CityId,
        buy: bool,
    },
    Defend {
        city: CityId,
    },
    Expand,
}

impl CandidateSpec {
    fn op_kind(&self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Strike { .. } => "strike",
            Self::PrepareStrike { .. } => "prepare_strike",
            Self::Defend { .. } => "defend",
            Self::Expand => "expand",
        }
    }

    fn target_id(&self) -> i32 {
        match self {
            Self::Continue | Self::Expand => -1,
            Self::Strike { target, .. } | Self::PrepareStrike { target, .. } => target.0 as i32,
            Self::Defend { city } => city.0 as i32,
        }
    }

    fn op_buy(&self) -> u8 {
        match self {
            Self::Strike { buy: true, .. } | Self::PrepareStrike { buy: true, .. } => 1,
            _ => 0,
        }
    }

    fn strike_target(&self) -> Option<CityId> {
        match self {
            Self::Strike { target, .. } | Self::PrepareStrike { target, .. } => Some(*target),
            _ => None,
        }
    }

    fn to_operation(&self, turn: u32, op_turns: u32, strike_radius: i32) -> Option<Operation> {
        match self {
            Self::Continue => None,
            Self::Strike {
                against,
                target,
                buy,
            } => Some(Operation::new(
                OperationKind::Strike {
                    against: *against,
                    target: *target,
                    buy: *buy,
                },
                turn,
                op_turns,
                strike_radius,
            )),
            Self::PrepareStrike {
                against,
                target,
                buy,
            } => Some(Operation::new_prepare(
                *against,
                *target,
                *buy,
                turn,
                op_turns,
                strike_radius,
            )),
            Self::Defend { city } => Some(Operation::new(
                OperationKind::Pin {
                    plan: PlanKind::Hold { city: *city },
                },
                turn,
                op_turns,
                strike_radius,
            )),
            Self::Expand => Some(Operation::new(
                OperationKind::Pin {
                    plan: PlanKind::Economy,
                },
                turn,
                op_turns,
                strike_radius,
            )),
        }
    }
}

#[derive(Clone, Debug)]
struct CandidateWithFeatures {
    spec: CandidateSpec,
    features: [i32; NUM_FEATURES],
}

#[derive(Clone)]
struct BranchPosition {
    game_id: String,
    map_seed: u64,
    source_kind: &'static str,
    turn: u32,
    seat: PlayerId,
    seat_team: TeamId,
    faction: Faction,
    state: GameState,
    memories: BTreeMap<PlayerId, OpponentMemory>,
    candidates: Vec<CandidateWithFeatures>,
}

#[derive(Clone, Copy)]
enum RolloutJob {
    SharedContinue {
        rep_pos_idx: usize,
        group_idx: usize,
        salt_idx: usize,
    },
    Candidate {
        pos_idx: usize,
        salt_idx: usize,
        cand_idx: usize,
    },
}

#[derive(Clone, Debug)]
struct ContinueOutcome {
    winner: Option<TeamId>,
    finished: bool,
    end_turn: u32,
}

#[derive(Clone, Debug)]
struct RolloutOutcome {
    won: bool,
    finished: bool,
    end_turn: u32,
    t20_captured: bool,
    t20_retained: bool,
    op_took: bool,
    op_outcome: &'static str,
}

enum JobOutcome {
    SharedContinue(ContinueOutcome),
    Candidate(RolloutOutcome),
}

struct OutputRow {
    game_id: String,
    map_seed: u64,
    source_kind: &'static str,
    turn: u32,
    seat: u8,
    faction: String,
    op_kind: &'static str,
    target_id: i32,
    op_buy: u8,
    salts: usize,
    features: [i32; NUM_FEATURES],
    incumbent_won: f64,
    cand_won: f64,
    delta_win: f64,
    disc_delta_win: f64,
    conf_delta_win: Option<f64>,
    finished_rate: f64,
    t20_captured: f64,
    t20_retained: f64,
    incumbent_end_turn: f64,
    cand_end_turn: f64,
    op_took: f64,
    op_outcome: String,
}

impl Serialize for OutputRow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(22 + NUM_FEATURES))?;
        map.serialize_entry("game_id", &self.game_id)?;
        map.serialize_entry("map_seed", &self.map_seed)?;
        map.serialize_entry("source_kind", &self.source_kind)?;
        map.serialize_entry("turn", &self.turn)?;
        map.serialize_entry("seat", &self.seat)?;
        map.serialize_entry("faction", &self.faction)?;
        map.serialize_entry("op_kind", &self.op_kind)?;
        map.serialize_entry("target_id", &self.target_id)?;
        map.serialize_entry("op_buy", &self.op_buy)?;
        map.serialize_entry("salts", &self.salts)?;
        for (&name, &val) in FEATURE_NAMES.iter().zip(self.features.iter()) {
            map.serialize_entry(name, &val)?;
        }
        map.serialize_entry("incumbent_won", &self.incumbent_won)?;
        map.serialize_entry("cand_won", &self.cand_won)?;
        map.serialize_entry("delta_win", &self.delta_win)?;
        map.serialize_entry("disc_delta_win", &self.disc_delta_win)?;
        map.serialize_entry("conf_delta_win", &self.conf_delta_win)?;
        map.serialize_entry("finished_rate", &self.finished_rate)?;
        map.serialize_entry("t20_captured", &self.t20_captured)?;
        map.serialize_entry("t20_retained", &self.t20_retained)?;
        map.serialize_entry("incumbent_end_turn", &self.incumbent_end_turn)?;
        map.serialize_entry("cand_end_turn", &self.cand_end_turn)?;
        map.serialize_entry("op_took", &self.op_took)?;
        map.serialize_entry("op_outcome", &self.op_outcome)?;
        map.end()
    }
}

fn setup_selfplay(seed: u64, players: usize) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(players.clamp(2, Faction::ALL.len()));
    let mut factions = Faction::ALL;
    let mut rng = Rng::derive(seed, &[purpose::SETUP, 8]);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
    for (player, faction) in setup.players.iter_mut().zip(factions) {
        player.faction = faction;
        player.difficulty = AiDifficulty::Hard;
        player.search = false;
        player.is_human = false;
    }
    setup
}

fn parse_turns(spec: &str) -> Result<Vec<u32>, String> {
    let mut turns = Vec::new();
    for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let t: u32 = part
            .parse()
            .map_err(|e| format!("invalid turn '{part}': {e}"))?;
        if t == 0 {
            return Err("sample turns must be >= 1".to_string());
        }
        turns.push(t);
    }
    turns.sort_unstable();
    turns.dedup();
    if turns.is_empty() {
        return Err("at least one sample turn is required".to_string());
    }
    Ok(turns)
}

#[derive(Clone, Debug)]
enum SeatFilter {
    All,
    Human,
    List(Vec<u8>),
}

fn parse_seat_filter(spec: &str) -> Result<SeatFilter, String> {
    let trimmed = spec.trim();
    if trimmed.eq_ignore_ascii_case("all") {
        return Ok(SeatFilter::All);
    }
    if trimmed.eq_ignore_ascii_case("human") {
        return Ok(SeatFilter::Human);
    }
    let mut ids = Vec::new();
    for part in trimmed.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let id: u8 = part
            .parse()
            .map_err(|e| format!("invalid seat '{part}': {e}"))?;
        ids.push(id);
    }
    if ids.is_empty() {
        return Err("seat filter cannot be empty".to_string());
    }
    Ok(SeatFilter::List(ids))
}

fn seat_selected(filter: &SeatFilter, pid: PlayerId, human_seats: &[PlayerId]) -> bool {
    match filter {
        SeatFilter::All => true,
        SeatFilter::Human => human_seats.contains(&pid),
        SeatFilter::List(ids) => ids.contains(&pid.0),
    }
}

fn human_seat_ids(state: &GameState) -> Vec<PlayerId> {
    state
        .players
        .iter()
        .filter(|p| p.is_human)
        .map(|p| p.id)
        .collect()
}

fn is_land_combat(u: &UnitView) -> bool {
    u.military && u.kind != UnitKind::Scout && !data::is_aircraft(u.kind)
}

/// Standing unit power on the canonical `strength^2 / 20` scale (`legatum_core::army::combat_value`),
/// matching public `PlayerSummary::army` so local forces and public army scores compare on one scale.
fn unit_combat_power(u: &UnitView) -> i32 {
    army::combat_value(u.strength, u.ranged, u.hp, u.level, u.unsupplied.is_some()).max(1)
}

/// City defensive power on the same `strength^2 / 20` scale (`legatum_core::army::full_health_value`).
fn city_defense_power(city: &CityView) -> i32 {
    let eff_strength = city.strength.max(10)
        + if city.walls && !city.walls_breached {
            15
        } else {
            0
        };
    let full = army::full_health_value(eff_strength);
    ((i64::from(full) * i64::from(city.hp.max(0))) / i64::from(city.max_hp.max(1))) as i32
}

fn city_strategic_vp_value(view: &PlayerView, city: &CityView) -> i32 {
    let mut val = city.population * 60;
    if city.is_capital {
        val += 400;
    }
    if city.original_capital {
        val += 300;
    }
    val += (city.great_works.len() as i32) * 250;
    if view.colonias.iter().any(|g| g.city == city.id)
        || view.royal_tombs.iter().any(|g| g.city == city.id)
    {
        val += 500;
    }
    if view.courier_halls.iter().any(|h| h.city == city.id)
        || view.imperial_diwans.iter().any(|d| d.city == city.id)
    {
        val += 250;
    }
    val.clamp(0, 2000)
}

fn city_wall_score(city: &CityView) -> i32 {
    let mut w = if city.walls && !city.walls_breached {
        let level_part = i32::from(city.walls_level.max(1)) * 500;
        level_part.min(1000)
    } else if city.walls_building {
        250
    } else {
        0
    };
    if city.citadel || city.star_fort || city.constantinople_walls {
        w += 500;
    }
    w.clamp(0, 1500)
}

fn compute_home_threat(view: &PlayerView) -> i32 {
    let mut threat_raw = 0i32;
    for own_city in view.cities.iter().filter(|c| c.owner == view.me) {
        for u in view.units.iter().filter(|u| {
            !u.owner.is_barbarian() && !view.same_team(view.me, u.owner) && is_land_combat(u)
        }) {
            let dist = u.pos.distance(own_city.pos);
            if dist <= 6 {
                let war_mult = if view.at_war(view.me, u.owner) { 2 } else { 1 };
                let prox = (7 - dist).max(1);
                threat_raw += (unit_combat_power(u) * prox * war_mult) / 4;
            }
        }
        if own_city.hp < own_city.max_hp {
            threat_raw += ((own_city.max_hp - own_city.hp) * 4).min(400);
        }
    }
    (threat_raw * 10).clamp(0, 2000)
}

/// Exact war/declaration legality matching `crates/ai/src/opportunity.rs::legal_declaration`.
fn can_declare_or_at_war(view: &PlayerView, target_team: TeamId) -> bool {
    if view.teams_at_war(view.team, target_team) {
        return true;
    }
    view.diplomacy.actions.iter().any(|a| {
        a.order
            == Order::DeclareWar {
                against: target_team,
                breach: false,
            }
            && a.blocked_reason.is_none()
    })
}

#[derive(Clone, Copy, Debug)]
struct EnumConfig {
    max_strikes: usize,
    max_defends: usize,
    strike_range: i32,
    strike_radius: i32,
    include_buy_strike: bool,
    include_prepare_strike: bool,
}

/// Enumerate all feasible competing operations strictly from `PlayerView` (zero hidden state).
fn enumerate_candidates(view: &PlayerView, cfg: EnumConfig) -> Vec<CandidateWithFeatures> {
    let mut specs = vec![CandidateSpec::Continue];

    let own_cities: Vec<&CityView> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let own_mil: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && is_land_combat(u))
        .collect();

    // 1. Feasible Strike(target_city) candidates: known non-barbarian enemy/neighbor cities in range.
    let mut strike_ranked: Vec<(i32, i32, CityId, TeamId)> = Vec::new();
    for city in view.cities.iter() {
        if city.owner.is_barbarian() || view.same_team(view.me, city.owner) {
            continue;
        }
        let target_team = view.team_of(city.owner);
        if !can_declare_or_at_war(view, target_team) {
            continue;
        }
        let dist_city = own_cities
            .iter()
            .map(|oc| oc.pos.distance(city.pos))
            .min()
            .unwrap_or(99);
        let dist_unit = own_mil
            .iter()
            .map(|u| u.pos.distance(city.pos))
            .min()
            .unwrap_or(99);
        let dist = dist_city.min(dist_unit);
        if dist > cfg.strike_range {
            continue;
        }
        let ready_units = own_mil
            .iter()
            .filter(|u| u.pos.distance(city.pos) <= cfg.strike_radius)
            .count();
        if ready_units == 0 {
            continue;
        }
        let vp_val = city_strategic_vp_value(view, city);
        let at_war = view.at_war(view.me, city.owner);
        let priority = vp_val / 5 - dist * 20
            + if city.visible { 60 } else { 0 }
            + if at_war { 90 } else { 0 }
            - if city.walls && !city.walls_breached {
                40
            } else {
                0
            };
        strike_ranked.push((-priority, dist, city.id, target_team));
    }
    strike_ranked.sort_unstable();
    for (_, _, target, against) in strike_ranked.into_iter().take(cfg.max_strikes) {
        specs.push(CandidateSpec::Strike {
            against,
            target,
            buy: false,
        });
        if cfg.include_buy_strike && view.economy.gold >= 120 {
            specs.push(CandidateSpec::Strike {
                against,
                target,
                buy: true,
            });
        }
        // `PrepareStrike` uses `buy: true` (bounded by the Prepare Gold floor). Pair with
        // `--include-buy-strike` when isolating Prepare buildup vs cold bought `Strike`.
        if cfg.include_prepare_strike && !view.teams_at_war(view.team, against) {
            specs.push(CandidateSpec::PrepareStrike {
                against,
                target,
                buy: true,
            });
        }
    }

    // 2. Feasible Defend(threatened_city) candidates: own cities with nearby hostile military or active war threat.
    let mut defend_ranked: Vec<(i32, CityId)> = Vec::new();
    for city in &own_cities {
        let mut threat = 0i32;
        for u in view.units.iter().filter(|u| {
            !u.owner.is_barbarian() && !view.same_team(view.me, u.owner) && is_land_combat(u)
        }) {
            let d = u.pos.distance(city.pos);
            let at_war = view.at_war(view.me, u.owner);
            if d <= 7 && (at_war || d <= 5) {
                threat += (8 - d) * (if at_war { 3 } else { 1 }) * unit_combat_power(u).max(5);
            }
        }
        if city.hp < city.max_hp {
            threat += (city.max_hp - city.hp) * 5;
        }
        let war_neighbor_close = view.cities.iter().any(|ec| {
            !ec.owner.is_barbarian()
                && view.at_war(view.me, ec.owner)
                && ec.pos.distance(city.pos) <= 10
        });
        if war_neighbor_close {
            threat += 100;
        }
        if threat > 0 {
            let priority = threat + if city.is_capital { 150 } else { 0 };
            defend_ranked.push((-priority, city.id));
        }
    }
    defend_ranked.sort_unstable();
    for (_, city) in defend_ranked.into_iter().take(cfg.max_defends) {
        specs.push(CandidateSpec::Defend { city });
    }

    // 3. Expand (`PlanKind::Economy` / growth & founding focus) is always a feasible alternative.
    specs.push(CandidateSpec::Expand);

    specs
        .into_iter()
        .map(|spec| {
            let features = extract_features(view, &spec, cfg.strike_radius);
            CandidateWithFeatures { spec, features }
        })
        .collect()
}

/// Extract 23 strictly fog-safe fixed-point `i32` features (`1000 = 1.0`) from `PlayerView`.
///
/// `Continue` is the all-zero reference baseline (matching `plan.rs`'s `Candidate.terms`
/// convention where the reference plan scores 0), and state-context terms are conditioned on
/// operation family so every feature carries non-zero within-window ranking contrast.
fn extract_features(
    view: &PlayerView,
    spec: &CandidateSpec,
    strike_radius: i32,
) -> [i32; NUM_FEATURES] {
    if matches!(spec, CandidateSpec::Continue) {
        return [0; NUM_FEATURES];
    }

    let me = view.me;
    let mut own_era = 1i32;
    let mut own_cities_pub = 0i32;
    let mut own_gold = view.economy.gold.max(0);
    let mut active_wars = 0i32;
    let mut best_other_cities = 0i32;

    for p in view.players.iter().filter(|p| p.alive) {
        if p.id == me {
            own_era = i32::from(p.era.max(1));
            own_cities_pub = p.cities as i32;
            own_gold = p.gold.max(0);
        } else {
            best_other_cities = best_other_cities.max(p.cities as i32);
            if view.at_war(me, p.id) {
                active_wars += 1;
            }
        }
    }

    let cities_gap_leader = ((own_cities_pub - best_other_cities) * 100).clamp(-1000, 1000);
    let turn_phase = ((i64::from(view.turn) * 1000) / 200).clamp(0, 1500) as i32;
    let active_wars_feat = (active_wars * 250).clamp(0, 1000);
    let home_threat = compute_home_threat(view);

    let own_cities: Vec<&CityView> = view.cities.iter().filter(|c| c.owner == me).collect();
    let own_mil: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| u.owner == me && is_land_combat(u))
        .collect();

    let mut out = [0i32; NUM_FEATURES];

    match spec {
        CandidateSpec::Continue => {}
        CandidateSpec::Strike { target, buy, .. }
        | CandidateSpec::PrepareStrike { target, buy, .. } => {
            out[0] = 1000; // f_op_is_strike
            out[3] = if *buy { 1000 } else { 0 }; // f_op_buy
            out[9] = active_wars_feat; // f_strike_active_wars
            out[11] = home_threat; // f_strike_home_threat
            out[16] = turn_phase; // f_strike_turn_phase
            if let Some(city) = view.cities.iter().find(|c| c.id == *target) {
                let target_owner = view.players.iter().find(|p| p.id == city.owner);
                let target_era = target_owner.map_or(1, |p| i32::from(p.era.max(1)));
                let target_gold = target_owner.map_or(0, |p| p.gold.max(0));
                let target_pub_army = target_owner.map_or(1, |p| p.army.max(1));

                let local_own_units: Vec<&&UnitView> = own_mil
                    .iter()
                    .filter(|u| u.pos.distance(city.pos) <= strike_radius)
                    .collect();
                let local_own_power: i32 =
                    local_own_units.iter().map(|u| unit_combat_power(u)).sum();
                let vis_def_power: i32 = view
                    .units
                    .iter()
                    .filter(|u| {
                        view.same_team(u.owner, city.owner)
                            && is_land_combat(u)
                            && u.pos.distance(city.pos) <= 5
                    })
                    .map(unit_combat_power)
                    .sum();
                let city_def = city_defense_power(city);
                let est_def = (vis_def_power + city_def).max(target_pub_army / 3).max(10);
                out[4] = ((i64::from(local_own_power) * 1000) / i64::from(est_def)).clamp(0, 3000)
                    as i32;

                let dist_city = own_cities
                    .iter()
                    .map(|oc| oc.pos.distance(city.pos))
                    .min()
                    .unwrap_or(25);
                let dist_unit = own_mil
                    .iter()
                    .map(|u| u.pos.distance(city.pos))
                    .min()
                    .unwrap_or(25);
                out[5] = (dist_city.min(dist_unit) * 100).clamp(0, 2500);
                out[6] = city_wall_score(city);
                out[7] = ((own_era - target_era) * 333).clamp(-1000, 1000);
                out[8] = ((i64::from(own_gold) * 1000) / i64::from(target_gold + 100))
                    .clamp(0, 2000) as i32;
                out[10] = city_strategic_vp_value(view, city);
                out[12] = if view.at_war(me, city.owner) { 1000 } else { 0 };
                out[13] = ((i64::from(city.hp.max(0)) * 1000) / i64::from(city.max_hp.max(1)))
                    .clamp(0, 1000) as i32;
                out[14] = ((local_own_units.len() as i32) * 150).clamp(0, 2000);
                out[15] = if city.visible { 1000 } else { 0 };
            }
        }
        CandidateSpec::Defend { city: city_id } => {
            out[1] = 1000; // f_op_is_defend
            out[17] = home_threat; // f_defend_home_threat
            if let Some(city) = view.cities.iter().find(|c| c.id == *city_id) {
                let local_own_power: i32 = own_mil
                    .iter()
                    .filter(|u| u.pos.distance(city.pos) <= 6)
                    .map(|u| unit_combat_power(u))
                    .sum();
                let hostile_power: i32 = view
                    .units
                    .iter()
                    .filter(|u| {
                        !u.owner.is_barbarian()
                            && !view.same_team(me, u.owner)
                            && is_land_combat(u)
                            && u.pos.distance(city.pos) <= 7
                    })
                    .map(unit_combat_power)
                    .sum();
                out[18] = ((i64::from(local_own_power + city_defense_power(city)) * 1000)
                    / i64::from(hostile_power.max(10)))
                .clamp(0, 3000) as i32;
                out[19] = city_strategic_vp_value(view, city);
            }
        }
        CandidateSpec::Expand => {
            out[2] = 1000; // f_op_is_expand
            out[20] = cities_gap_leader; // f_expand_cities_gap
            out[21] = home_threat; // f_expand_home_threat
            out[22] = turn_phase; // f_expand_turn_phase
        }
    }

    out
}

fn seat_seed_for_salt(map_seed: u64, player: PlayerId, salt_idx: usize) -> u64 {
    if salt_idx == 0 {
        brain_seed(map_seed, player)
    } else {
        Rng::derive(
            map_seed,
            &[
                purpose::AI,
                0xC00F_0001,
                salt_idx as u64,
                u64::from(player.0),
            ],
        )
        .next_u64()
    }
}

fn outcome_label(outcome: OperationOutcome) -> &'static str {
    match outcome {
        OperationOutcome::Running => "running",
        OperationOutcome::Captured => "captured",
        OperationOutcome::Expired => "expired",
        OperationOutcome::TargetGone => "target_gone",
        OperationOutcome::TargetTaken => "target_taken",
        OperationOutcome::Peace => "peace",
        OperationOutcome::RosterLost => "roster_lost",
        OperationOutcome::DeclarationBlocked => "declaration_blocked",
        OperationOutcome::PlanEnded => "plan_ended",
    }
}

fn build_paired_session(
    pos: &BranchPosition,
    salt_idx: usize,
    spec: &CandidateSpec,
    op_turns: u32,
    strike_radius: i32,
) -> Session {
    let mut session = Session::from_state(pos.state.clone(), |_| BrainKind::Scripted);
    session.history = None;

    for player in &pos.state.players {
        if player.is_human {
            continue;
        }
        let pid = player.id;
        let seed = seat_seed_for_salt(pos.state.setup.seed, pid, salt_idx);
        let mut base =
            ScriptedBrain::with_difficulty(player.faction, seed, pid, AiDifficulty::Hard);
        if let Some(mem) = pos.memories.get(&pid) {
            base.restore_opponent_memory(mem.clone());
        }
        if pid == pos.seat
            && let Some(op) = spec.to_operation(pos.turn, op_turns, strike_radius)
        {
            base.set_operation(op);
        }
        let brain = SearchBrain::new(base, SearchConfig::experimental_full());
        session.replace_brain(pid, Box::new(brain));
    }

    session
}

/// Run the shared unmodified `Continue` rollout once for all seats at `(game, turn, salt)`.
fn run_continue_rollout(pos: &BranchPosition, salt_idx: usize, turn_cap: u32) -> ContinueOutcome {
    let mut session = build_paired_session(pos, salt_idx, &CandidateSpec::Continue, 0, 0);
    while !session.state.finished && session.state.turn <= turn_cap {
        let orders = session.ai_orders();
        session.step(&orders);
    }
    ContinueOutcome {
        winner: session.state.winner,
        finished: session.state.finished,
        end_turn: session.state.turn,
    }
}

/// Run one seat-specific candidate rollout and record exact telemetry for the injected operation.
fn run_candidate_rollout(
    pos: &BranchPosition,
    salt_idx: usize,
    spec: &CandidateSpec,
    op_turns: u32,
    strike_radius: i32,
    turn_cap: u32,
) -> RolloutOutcome {
    let mut session = build_paired_session(pos, salt_idx, spec, op_turns, strike_radius);
    let expected_op_kind = spec
        .to_operation(pos.turn, op_turns, strike_radius)
        .map(|op| op.kind);
    let target_city = spec.strike_target();
    let t20_deadline = pos.turn.saturating_add(20);
    let mut t20_captured = false;
    let mut t20_retained = false;
    let mut checked_t20 = false;

    let mut op_took = false;
    let mut op_outcome: &'static str = "none";
    let mut op_seen = false;
    let mut op_locked = expected_op_kind.is_none();

    while !session.state.finished && session.state.turn <= turn_cap {
        let orders = session.ai_orders();

        // Capture telemetry strictly for our injected operation (`start_turn == pos.turn` and
        // matching `kind`) right after `ai_orders()` updates `campaigns.operation`, locking in
        // its final outcome once it ends so a later `start_second_front` can never overwrite it.
        if !op_locked && let Some(expected_kind) = &expected_op_kind {
            let cur_op = session
                .brain(pos.seat)
                .and_then(|b| b.opponent_memory())
                .and_then(|m| m.campaigns.operation);
            match cur_op {
                Some(op) if op.start_turn == pos.turn && op.kind == *expected_kind => {
                    op_seen = true;
                    op_took = op.log.took;
                    op_outcome = outcome_label(op.outcome);
                    if !op.running() {
                        op_locked = true;
                    }
                }
                _ if op_seen => {
                    op_locked = true;
                }
                _ => {}
            }
        }

        session.step(&orders);

        if let Some(cid) = target_city {
            let owned = session
                .state
                .cities
                .get(&cid)
                .is_some_and(|c| session.state.team_of(c.owner) == pos.seat_team);
            if session.state.turn <= t20_deadline && owned {
                t20_captured = true;
            }
            if !checked_t20 && (session.state.turn >= t20_deadline || session.state.finished) {
                checked_t20 = true;
                t20_retained = owned;
            }
        }
    }

    if let Some(cid) = target_city
        && !checked_t20
    {
        t20_retained = session
            .state
            .cities
            .get(&cid)
            .is_some_and(|c| session.state.team_of(c.owner) == pos.seat_team);
    }

    RolloutOutcome {
        won: session.state.winner == Some(pos.seat_team),
        finished: session.state.finished,
        end_turn: session.state.turn,
        t20_captured,
        t20_retained,
        op_took,
        op_outcome,
    }
}

fn collect_selfplay_positions(
    seed: u64,
    players: usize,
    sample_turns: &[u32],
    seat_filter: &SeatFilter,
    enum_cfg: EnumConfig,
) -> Result<Vec<BranchPosition>, String> {
    if matches!(seat_filter, SeatFilter::Human) {
        return Err(
            "--seats human cannot be used with self-play games because self-play has zero human seats"
                .to_string(),
        );
    }
    let setup = setup_selfplay(seed, players);
    let max_turn = *sample_turns.last().unwrap_or(&100);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    session.history = None;

    let mut positions = Vec::new();
    let game_id = format!("selfplay_{seed}");

    while !session.state.finished && session.state.turn <= max_turn {
        if sample_turns.contains(&session.state.turn) {
            let memories: BTreeMap<PlayerId, OpponentMemory> = session
                .state
                .players
                .iter()
                .filter_map(|p| {
                    session
                        .brain(p.id)
                        .and_then(|b| b.opponent_memory())
                        .map(|m| (p.id, m))
                })
                .collect();

            for p in session.state.players.iter().filter(|p| p.alive) {
                if !seat_selected(seat_filter, p.id, &[]) {
                    continue;
                }
                let view = player_view(&session.state, p.id);
                let candidates = enumerate_candidates(&view, enum_cfg);
                if candidates.len() <= 1 {
                    continue;
                }
                positions.push(BranchPosition {
                    game_id: game_id.clone(),
                    map_seed: seed,
                    source_kind: "selfplay",
                    turn: session.state.turn,
                    seat: p.id,
                    seat_team: p.team,
                    faction: p.faction,
                    state: session.state.clone(),
                    memories: memories.clone(),
                    candidates,
                });
            }
        }
        let orders = session.ai_orders();
        session.step(&orders);
    }

    Ok(positions)
}

fn load_tape_flexible(path: &Path) -> Result<Tape, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if let Ok(tape) = Tape::from_json(&raw) {
        return Ok(tape);
    }
    let val: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse JSON {}: {e}", path.display()))?;
    if let Some(tape_val) = val.get("tape") {
        return Tape::from_json(&tape_val.to_string());
    }
    if let Some(game_str) = val.get("game").and_then(Value::as_str) {
        let game_val: Value = serde_json::from_str(game_str)
            .map_err(|e| format!("failed to parse save game JSON {}: {e}", path.display()))?;
        if let Some(tape_val) = game_val.pointer("/archive/tape") {
            return Tape::from_json(&tape_val.to_string());
        }
    }
    Err(format!(
        "unrecognized tape/save JSON format in {}",
        path.display()
    ))
}

fn normalize_all_hard(state: &mut GameState) {
    for p in &mut state.players {
        p.is_human = false;
    }
    for sp in &mut state.setup.players {
        sp.is_human = false;
        sp.difficulty = AiDifficulty::Hard;
        sp.search = false;
    }
}

struct TapeSampleCtx<'a> {
    game_id: &'a str,
    map_seed: u64,
    human_seats: &'a [PlayerId],
    seat_filter: &'a SeatFilter,
    enum_cfg: EnumConfig,
}

fn push_tape_turn_positions(
    positions: &mut Vec<BranchPosition>,
    state: &GameState,
    brains: &BTreeMap<PlayerId, (Box<dyn Brain>, legatum_core::ViewCache)>,
    ctx: &TapeSampleCtx<'_>,
) {
    let memories: BTreeMap<PlayerId, OpponentMemory> = brains
        .iter()
        .filter_map(|(&pid, (brain, _))| brain.opponent_memory().map(|m| (pid, m)))
        .collect();
    let mut branch_state = state.clone();
    normalize_all_hard(&mut branch_state);

    for p in branch_state.players.iter().filter(|p| p.alive) {
        if !seat_selected(ctx.seat_filter, p.id, ctx.human_seats) {
            continue;
        }
        let view = player_view(&branch_state, p.id);
        let candidates = enumerate_candidates(&view, ctx.enum_cfg);
        if candidates.len() <= 1 {
            continue;
        }
        positions.push(BranchPosition {
            game_id: ctx.game_id.to_string(),
            map_seed: ctx.map_seed,
            source_kind: "tape",
            turn: branch_state.turn,
            seat: p.id,
            seat_team: p.team,
            faction: p.faction,
            state: branch_state.clone(),
            memories: memories.clone(),
            candidates,
        });
    }
}

/// Replay a tape while verifying `initial_hash` and every `turn.hash`, warming up each seat's
/// `OpponentMemory` on every pre-branch turn so resumed rollouts match an uninterrupted `Session`.
fn collect_tape_positions(
    path: &Path,
    game_id: String,
    sample_turns: &[u32],
    seat_filter: &SeatFilter,
    enum_cfg: EnumConfig,
) -> Result<Vec<BranchPosition>, String> {
    let tape = load_tape_flexible(path)?;
    let map_seed = tape.setup.seed;
    let max_turn = *sample_turns.last().unwrap_or(&100);

    let mut state = tape.initial_state();
    let actual_initial_hash = state.hash();
    if actual_initial_hash != tape.initial_hash {
        return Err(format!(
            "tape {} initial_hash mismatch: expected {}, got {actual_initial_hash}",
            path.display(),
            tape.initial_hash
        ));
    }

    let human_seats = human_seat_ids(&state);
    if matches!(seat_filter, SeatFilter::Human) && human_seats.is_empty() {
        return Err(format!(
            "tape {} has zero human seats; cannot use --seats human on an AI-only tape",
            path.display()
        ));
    }

    let sample_ctx = TapeSampleCtx {
        game_id: &game_id,
        map_seed,
        human_seats: &human_seats,
        seat_filter,
        enum_cfg,
    };

    let mut brains: BTreeMap<PlayerId, (Box<dyn Brain>, legatum_core::ViewCache)> = state
        .players
        .iter()
        .map(|p| {
            let base = ScriptedBrain::with_difficulty(
                p.faction,
                brain_seed(map_seed, p.id),
                p.id,
                AiDifficulty::Hard,
            );
            let brain: Box<dyn Brain> =
                Box::new(SearchBrain::new(base, SearchConfig::experimental_full()));
            (p.id, (brain, legatum_core::ViewCache::default()))
        })
        .collect();

    let mut positions = Vec::new();

    for (idx, turn_entry) in tape.turns.iter().enumerate() {
        if turn_entry.turn != state.turn {
            return Err(format!(
                "tape {} turn sequence mismatch at index {idx}: state is turn {}, tape has turn {}",
                path.display(),
                state.turn,
                turn_entry.turn
            ));
        }

        if !state.finished && state.turn <= max_turn {
            if sample_turns.contains(&state.turn) {
                push_tape_turn_positions(&mut positions, &state, &brains, &sample_ctx);
            }
            // Warm up OpponentMemory on turns strictly before the final sample turn,
            // matching `Session::plan_seats` (`ViewDetail::Decisions` + `ViewCache`).
            if state.turn < max_turn {
                let public = public_view(&state);
                for p in state.players.iter().filter(|p| p.alive) {
                    if let Some((brain, cache)) = brains.get_mut(&p.id) {
                        let view = player_view_cached(
                            &state,
                            p.id,
                            &public,
                            legatum_core::ViewDetail::Decisions,
                            cache,
                        );
                        let _ = brain.orders(&view);
                    }
                }
            }
        }

        let expected_hash = parse_hash(&turn_entry.hash).map_err(|e| {
            format!(
                "tape {} turn {} invalid hash: {e}",
                path.display(),
                turn_entry.turn
            )
        })?;
        let (next, _) = resolve_turn(&state, &turn_entry.orders);
        let actual_hash = next.hash();
        if actual_hash != expected_hash {
            return Err(format!(
                "tape {} turn {} hash mismatch: expected {expected_hash}, got {actual_hash}",
                path.display(),
                turn_entry.turn
            ));
        }
        state = next;
    }

    // Handle a sample turn that falls right after the final replayed turn of the tape.
    if !state.finished && state.turn <= max_turn && sample_turns.contains(&state.turn) {
        push_tape_turn_positions(&mut positions, &state, &brains, &sample_ctx);
    }

    Ok(positions)
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_csv(path: &Path, rows: &[OutputRow]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let file = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(file);
    write!(
        w,
        "game_id,map_seed,source_kind,turn,seat,faction,op_kind,target_id,op_buy,salts"
    )
    .map_err(|e| e.to_string())?;
    for name in FEATURE_NAMES {
        write!(w, ",{name}").map_err(|e| e.to_string())?;
    }
    writeln!(
        w,
        ",incumbent_won,cand_won,delta_win,disc_delta_win,conf_delta_win,finished_rate,t20_captured,t20_retained,incumbent_end_turn,cand_end_turn,op_took,op_outcome"
    )
    .map_err(|e| e.to_string())?;

    for r in rows {
        let conf_str = r
            .conf_delta_win
            .map_or_else(String::new, |v| format!("{v:.6}"));
        write!(
            w,
            "{},{},{},{},{},{},{},{},{},{}",
            csv_escape(&r.game_id),
            r.map_seed,
            r.source_kind,
            r.turn,
            r.seat,
            r.faction,
            r.op_kind,
            r.target_id,
            r.op_buy,
            r.salts,
        )
        .map_err(|e| e.to_string())?;
        for &val in &r.features {
            write!(w, ",{val}").map_err(|e| e.to_string())?;
        }
        writeln!(
            w,
            ",{:.6},{:.6},{:.6},{:.6},{},{:.6},{:.6},{:.6},{:.2},{:.2},{:.6},{}",
            r.incumbent_won,
            r.cand_won,
            r.delta_win,
            r.disc_delta_win,
            conf_str,
            r.finished_rate,
            r.t20_captured,
            r.t20_retained,
            r.incumbent_end_turn,
            r.cand_end_turn,
            r.op_took,
            csv_escape(&r.op_outcome),
        )
        .map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

fn write_jsonl(path: &Path, rows: &[OutputRow]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let file = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(file);
    for r in rows {
        let line = serde_json::to_string(r).map_err(|e| e.to_string())?;
        writeln!(w, "{line}").map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

fn majority_outcome(counts: &BTreeMap<&'static str, usize>) -> &'static str {
    counts
        .iter()
        .max_by(|(la, ca), (lb, cb)| ca.cmp(cb).then_with(|| lb.cmp(la)))
        .map_or("none", |(&label, _)| label)
}

fn evaluate_positions(
    positions: &[BranchPosition],
    salts: usize,
    op_turns: u32,
    strike_radius: i32,
    turn_cap: u32,
) -> Vec<OutputRow> {
    let t0 = Instant::now();

    // Deduplicate `Continue` rollouts across all seats sharing `(game_id, map_seed, turn, state_hash)`.
    let mut continue_groups: BTreeMap<(String, u64, u32, u64), usize> = BTreeMap::new();
    let mut continue_reps: Vec<usize> = Vec::new();
    let mut pos_continue_group: Vec<usize> = Vec::with_capacity(positions.len());

    for (pos_idx, pos) in positions.iter().enumerate() {
        assert!(
            matches!(
                pos.candidates.first().map(|c| &c.spec),
                Some(CandidateSpec::Continue)
            ),
            "every BranchPosition must have CandidateSpec::Continue at index 0"
        );
        let key = (
            pos.game_id.clone(),
            pos.map_seed,
            pos.turn,
            pos.state.hash(),
        );
        let group_idx = *continue_groups.entry(key).or_insert_with(|| {
            let idx = continue_reps.len();
            continue_reps.push(pos_idx);
            idx
        });
        pos_continue_group.push(group_idx);
    }

    let mut jobs = Vec::new();
    for (group_idx, &rep_pos_idx) in continue_reps.iter().enumerate() {
        for salt_idx in 0..salts {
            jobs.push(RolloutJob::SharedContinue {
                rep_pos_idx,
                group_idx,
                salt_idx,
            });
        }
    }
    for (pos_idx, pos) in positions.iter().enumerate() {
        for salt_idx in 0..salts {
            for cand_idx in 1..pos.candidates.len() {
                jobs.push(RolloutJob::Candidate {
                    pos_idx,
                    salt_idx,
                    cand_idx,
                });
            }
        }
    }

    let total_jobs = jobs.len();
    let saved_continue = positions.len().saturating_sub(continue_reps.len()) * salts;
    if saved_continue > 0 {
        eprintln!(
            "op_opportunity_bench: deduplicated Continue rollouts across seats ({total_jobs} jobs, saved {saved_continue} redundant rollouts)"
        );
    }

    let done = AtomicUsize::new(0);
    let progress_step = (total_jobs / 10).max(1);

    let outcomes: Vec<JobOutcome> = jobs
        .par_iter()
        .map(|&job| {
            let res = match job {
                RolloutJob::SharedContinue {
                    rep_pos_idx,
                    salt_idx,
                    ..
                } => JobOutcome::SharedContinue(run_continue_rollout(
                    &positions[rep_pos_idx],
                    salt_idx,
                    turn_cap,
                )),
                RolloutJob::Candidate {
                    pos_idx,
                    salt_idx,
                    cand_idx,
                } => {
                    let pos = &positions[pos_idx];
                    let cand = &pos.candidates[cand_idx];
                    JobOutcome::Candidate(run_candidate_rollout(
                        pos,
                        salt_idx,
                        &cand.spec,
                        op_turns,
                        strike_radius,
                        turn_cap,
                    ))
                }
            };
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(progress_step) || n == total_jobs {
                eprintln!(
                    "op_opportunity_bench: {n}/{total_jobs} rollouts ({:.1}s, {:.2} rollouts/s)",
                    t0.elapsed().as_secs_f64(),
                    n as f64 / t0.elapsed().as_secs_f64().max(1e-6)
                );
            }
            res
        })
        .collect();

    let mut total_finished = 0usize;
    let mut continue_lookup: BTreeMap<(usize, usize), &ContinueOutcome> = BTreeMap::new();
    let mut cand_lookup: BTreeMap<(usize, usize, usize), &RolloutOutcome> = BTreeMap::new();
    for (job, out) in jobs.iter().zip(outcomes.iter()) {
        match (job, out) {
            (
                RolloutJob::SharedContinue {
                    group_idx,
                    salt_idx,
                    ..
                },
                JobOutcome::SharedContinue(co),
            ) => {
                if co.finished {
                    total_finished += 1;
                }
                continue_lookup.insert((*group_idx, *salt_idx), co);
            }
            (
                RolloutJob::Candidate {
                    pos_idx,
                    salt_idx,
                    cand_idx,
                },
                JobOutcome::Candidate(ro),
            ) => {
                if ro.finished {
                    total_finished += 1;
                }
                cand_lookup.insert((*pos_idx, *salt_idx, *cand_idx), ro);
            }
            _ => unreachable!("mismatched job and outcome variant"),
        }
    }

    eprintln!(
        "op_opportunity_bench: {total_finished}/{total_jobs} rollouts reached natural game end (<= T{turn_cap})"
    );

    let mut rows = Vec::new();
    for (pos_idx, pos) in positions.iter().enumerate() {
        let group_idx = pos_continue_group[pos_idx];
        for (cand_idx, cand) in pos.candidates.iter().enumerate() {
            let mut inc_wins = 0usize;
            let mut cand_wins = 0usize;
            let mut disc_delta_sum = 0.0f64;
            let mut disc_count = 0usize;
            let mut conf_delta_sum = 0.0f64;
            let mut conf_count = 0usize;
            let mut finished_sum = 0usize;
            let mut t20_cap_sum = 0usize;
            let mut t20_ret_sum = 0usize;
            let mut inc_end_sum = 0u64;
            let mut cand_end_sum = 0u64;
            let mut op_took_sum = 0usize;
            let mut outcome_counts: BTreeMap<&'static str, usize> = BTreeMap::new();

            for salt_idx in 0..salts {
                let inc = continue_lookup[&(group_idx, salt_idx)];
                let iw = usize::from(inc.winner == Some(pos.seat_team));
                let (cw, cur_finished, cur_end_turn, cur_t20_cap, cur_t20_ret, cur_took, cur_out) =
                    if cand_idx == 0 {
                        (iw, inc.finished, inc.end_turn, false, false, false, "none")
                    } else {
                        let cur = cand_lookup[&(pos_idx, salt_idx, cand_idx)];
                        (
                            usize::from(cur.won),
                            cur.finished,
                            cur.end_turn,
                            cur.t20_captured,
                            cur.t20_retained,
                            cur.op_took,
                            cur.op_outcome,
                        )
                    };

                inc_wins += iw;
                cand_wins += cw;
                let dw = cw as f64 - iw as f64;
                if salts < 2 || salt_idx % 2 == 0 {
                    disc_delta_sum += dw;
                    disc_count += 1;
                } else {
                    conf_delta_sum += dw;
                    conf_count += 1;
                }
                finished_sum += usize::from(inc.finished && cur_finished);
                t20_cap_sum += usize::from(cur_t20_cap);
                t20_ret_sum += usize::from(cur_t20_ret);
                inc_end_sum += u64::from(inc.end_turn);
                cand_end_sum += u64::from(cur_end_turn);
                op_took_sum += usize::from(cur_took);
                *outcome_counts.entry(cur_out).or_insert(0) += 1;
            }

            let denom = salts.max(1) as f64;
            let incumbent_won = inc_wins as f64 / denom;
            let cand_won = cand_wins as f64 / denom;
            let delta_win = cand_won - incumbent_won;
            let disc_delta_win = if disc_count > 0 {
                disc_delta_sum / disc_count as f64
            } else {
                0.0
            };
            let conf_delta_win = (conf_count > 0).then(|| conf_delta_sum / conf_count as f64);

            rows.push(OutputRow {
                game_id: pos.game_id.clone(),
                map_seed: pos.map_seed,
                source_kind: pos.source_kind,
                turn: pos.turn,
                seat: pos.seat.0,
                faction: format!("{:?}", pos.faction),
                op_kind: cand.spec.op_kind(),
                target_id: cand.spec.target_id(),
                op_buy: cand.spec.op_buy(),
                salts,
                features: cand.features,
                incumbent_won,
                cand_won,
                delta_win,
                disc_delta_win,
                conf_delta_win,
                finished_rate: finished_sum as f64 / denom,
                t20_captured: t20_cap_sum as f64 / denom,
                t20_retained: t20_ret_sum as f64 / denom,
                incumbent_end_turn: inc_end_sum as f64 / denom,
                cand_end_turn: cand_end_sum as f64 / denom,
                op_took: op_took_sum as f64 / denom,
                op_outcome: majority_outcome(&outcome_counts).to_string(),
            });
        }
    }

    rows
}

fn assign_tape_game_ids(paths: &[PathBuf]) -> Vec<String> {
    let stems: Vec<String> = paths
        .iter()
        .map(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("tape")
                .to_string()
        })
        .collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for s in &stems {
        *counts.entry(s.clone()).or_insert(0) += 1;
    }
    stems
        .into_iter()
        .enumerate()
        .map(|(idx, stem)| {
            if counts[&stem] > 1 {
                format!("{stem}_{idx}")
            } else {
                stem
            }
        })
        .collect()
}

fn record_test_tape(seed: u64, players: usize, human_indices: &[usize], turns: u32) -> Tape {
    let mut setup = setup_selfplay(seed, players);
    for &idx in human_indices {
        setup.players[idx].is_human = true;
    }
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    while !session.state.finished && session.state.turn <= turns {
        let orders = session.ai_orders();
        session.step(&orders);
    }
    session
        .history
        .as_ref()
        .expect("Session records history by default")
        .tape
        .clone()
}

fn verify_human_seat_filtering(enum_cfg: EnumConfig) -> Result<(), String> {
    // Direct seat_selected checks: 0, 1, and multiple humans.
    for pid in 0..6u8 {
        if seat_selected(&SeatFilter::Human, PlayerId(pid), &[]) {
            return Err(format!(
                "SeatFilter::Human unexpectedly selected seat {pid} when human_seats is empty"
            ));
        }
    }
    for pid in 0..6u8 {
        let selected = seat_selected(&SeatFilter::Human, PlayerId(pid), &[PlayerId(2)]);
        if selected != (pid == 2) {
            return Err(format!(
                "SeatFilter::Human single-human mismatch on seat {pid}: got {selected}"
            ));
        }
    }
    for pid in 0..6u8 {
        let selected = seat_selected(
            &SeatFilter::Human,
            PlayerId(pid),
            &[PlayerId(1), PlayerId(4)],
        );
        if selected != (pid == 1 || pid == 4) {
            return Err(format!(
                "SeatFilter::Human multi-human mismatch on seat {pid}: got {selected}"
            ));
        }
    }

    // Self-play with SeatFilter::Human must be rejected.
    if collect_selfplay_positions(9001, 6, &[1], &SeatFilter::Human, enum_cfg).is_ok() {
        return Err("self-play with --seats human was not rejected".into());
    }

    let tmp_dir = std::env::temp_dir().join(format!(
        "op_opp_human_seats_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("mkdir temp dir: {e}"))?;

    let result = (|| -> Result<(), String> {
        // 0 humans (AI-only tape) -> rejected.
        let ai_only_tape = record_test_tape(9010, 6, &[], 2);
        let ai_only_path = tmp_dir.join("ai_only.tape.json");
        std::fs::write(&ai_only_path, ai_only_tape.to_json()).map_err(|e| e.to_string())?;
        if collect_tape_positions(
            &ai_only_path,
            "ai_only".to_string(),
            &[1],
            &SeatFilter::Human,
            enum_cfg,
        )
        .is_ok()
        {
            return Err("AI-only tape with --seats human was not rejected".into());
        }

        // 1 human (non-zero seat 2) -> exact match on PlayerId(2) only.
        let one_human_tape = record_test_tape(9011, 6, &[2], 2);
        let one_human_path = tmp_dir.join("one_human.tape.json");
        std::fs::write(&one_human_path, one_human_tape.to_json()).map_err(|e| e.to_string())?;
        let one_pos = collect_tape_positions(
            &one_human_path,
            "one_human".to_string(),
            &[1],
            &SeatFilter::Human,
            enum_cfg,
        )?;
        let one_seats: Vec<PlayerId> = one_pos.iter().map(|p| p.seat).collect();
        if one_seats != vec![PlayerId(2)] {
            return Err(format!(
                "1-human tape expected [PlayerId(2)], got {one_seats:?}"
            ));
        }

        // Multiple humans (seats 1 and 4) -> all human seats selected, zero AI seats.
        let multi_human_tape = record_test_tape(9012, 6, &[1, 4], 2);
        let multi_human_path = tmp_dir.join("multi_human.tape.json");
        std::fs::write(&multi_human_path, multi_human_tape.to_json()).map_err(|e| e.to_string())?;
        let multi_pos = collect_tape_positions(
            &multi_human_path,
            "multi_human".to_string(),
            &[1],
            &SeatFilter::Human,
            enum_cfg,
        )?;
        let multi_seats: Vec<PlayerId> = multi_pos.iter().map(|p| p.seat).collect();
        if multi_seats != vec![PlayerId(1), PlayerId(4)] {
            return Err(format!(
                "multi-human tape expected [PlayerId(1), PlayerId(4)], got {multi_seats:?}"
            ));
        }

        Ok(())
    })();

    let _ = std::fs::remove_dir_all(&tmp_dir);
    result
}

/// Built-in 6-player self-test verifying:
/// 1. Exact uninterrupted 6-player `Session` parity on `Continue` (`salt=0`):
///    matching per-turn `OrderMap`s across all 6 seats, matching `OpponentMemory` for all 6 seats,
///    and bit-for-bit identical final `GameState::hash()`.
/// 2. Tape replay parity: `initial_hash` and every `turn.hash` verified, corrupted hashes fail
///    loudly, and warmed-up `OpponentMemory` matches uninterrupted `Session` bit-for-bit.
/// 3. Deduplicated shared `Continue` across multiple seats + paired natural-end smoke with
///    `Continue delta_win == 0.0` and `finished_rate` emitted.
fn run_self_test() -> Result<(), String> {
    eprintln!("=== op_opportunity_bench --self-test (6-player parity + tape warmup + smoke) ===");
    let seed = 9001u64;
    let branch_turn = 20u32;
    let check_until = 45u32;

    // 1. Run uninterrupted 6-player control Session with recording enabled to `check_until`.
    let setup = setup_selfplay(seed, 6);
    let mut control = Session::new(&setup, |_| BrainKind::Scripted);

    let mut snap_state: Option<GameState> = None;
    let mut snap_memories: BTreeMap<PlayerId, OpponentMemory> = BTreeMap::new();
    let mut control_orders_after: Vec<(u32, OrderMap)> = Vec::new();

    while !control.state.finished && control.state.turn <= check_until {
        if control.state.turn == branch_turn {
            snap_state = Some(control.state.clone());
            for p in &control.state.players {
                if let Some(m) = control.brain(p.id).and_then(|b| b.opponent_memory()) {
                    snap_memories.insert(p.id, m);
                }
            }
        }
        let cur_turn = control.state.turn;
        let orders = control.ai_orders();
        if cur_turn >= branch_turn {
            control_orders_after.push((cur_turn, orders.clone()));
        }
        control.step(&orders);
    }
    let control_hash = control.state.hash();
    let control_turn = control.state.turn;
    let control_winner = control.state.winner;
    let control_end_memories: BTreeMap<PlayerId, OpponentMemory> = control
        .state
        .players
        .iter()
        .filter_map(|p| {
            control
                .brain(p.id)
                .and_then(|b| b.opponent_memory())
                .map(|m| (p.id, m))
        })
        .collect();
    let recorded_tape = control
        .history
        .as_ref()
        .ok_or("control Session missing recording")?
        .tape
        .clone();

    let state = snap_state.ok_or("6p control game ended before branch_turn")?;
    let enum_cfg = EnumConfig {
        max_strikes: 2,
        max_defends: 1,
        strike_range: 16,
        strike_radius: 18,
        include_buy_strike: false,
        include_prepare_strike: false,
    };

    let mut test_positions = Vec::new();
    for seat_id in 0..2u8 {
        let seat = PlayerId(seat_id);
        if !state.player(seat).alive {
            continue;
        }
        let view = player_view(&state, seat);
        let candidates = enumerate_candidates(&view, enum_cfg);
        if candidates.is_empty() {
            return Err("expected at least Continue candidate".into());
        }
        test_positions.push(BranchPosition {
            game_id: format!("selftest_{seed}"),
            map_seed: seed,
            source_kind: "selfplay",
            turn: branch_turn,
            seat,
            seat_team: state.player(seat).team,
            faction: state.player(seat).faction,
            state: state.clone(),
            memories: snap_memories.clone(),
            candidates,
        });
    }
    if test_positions.is_empty() {
        return Err("no alive seats at branch_turn".into());
    }

    // Replay Continue arm with salt 0 to `check_until`: verify orders, OpponentMemory, and hash.
    let mut resumed = build_paired_session(&test_positions[0], 0, &CandidateSpec::Continue, 20, 18);
    let mut step_idx = 0usize;
    while !resumed.state.finished && resumed.state.turn <= check_until {
        let cur_turn = resumed.state.turn;
        let orders = resumed.ai_orders();
        let (exp_turn, exp_orders) = control_orders_after
            .get(step_idx)
            .ok_or_else(|| format!("resumed ran past control step count at turn {cur_turn}"))?;
        if cur_turn != *exp_turn || orders != *exp_orders {
            return Err(format!(
                "6p Continue orders mismatch at turn {cur_turn} (expected turn {exp_turn})"
            ));
        }
        resumed.step(&orders);
        step_idx += 1;
    }
    if step_idx != control_orders_after.len() {
        return Err(format!(
            "6p Continue step count mismatch: resumed {step_idx} vs control {}",
            control_orders_after.len()
        ));
    }
    let resumed_hash = resumed.state.hash();
    if resumed_hash != control_hash
        || resumed.state.turn != control_turn
        || resumed.state.winner != control_winner
    {
        return Err(format!(
            "6p Continue hash mismatch! control=(turn={control_turn}, winner={control_winner:?}, hash={control_hash}) vs resumed=(turn={}, winner={:?}, hash={resumed_hash})",
            resumed.state.turn, resumed.state.winner
        ));
    }
    for (pid, exp_mem) in &control_end_memories {
        let got_mem = resumed
            .brain(*pid)
            .and_then(|b| b.opponent_memory())
            .ok_or_else(|| format!("missing resumed OpponentMemory for seat {}", pid.0))?;
        if got_mem != *exp_mem {
            return Err(format!(
                "6p Continue OpponentMemory mismatch for seat {} at turn {check_until}",
                pid.0
            ));
        }
    }
    eprintln!(
        "  [PASS] 6p uninterrupted Session parity: {} turns matched orders + OpponentMemory (6 seats) + hash={control_hash}",
        control_orders_after.len()
    );

    // 2. Verify tape replay hash validation + OpponentMemory warmup parity on the 6p tape.
    let tmp_dir = std::env::temp_dir().join(format!("op_opp_selftest_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("mkdir temp dir: {e}"))?;
    let tape_path = tmp_dir.join("selftest_6p.tape.json");
    std::fs::write(&tape_path, recorded_tape.to_json())
        .map_err(|e| format!("write temp tape: {e}"))?;

    let tape_positions = collect_tape_positions(
        &tape_path,
        "selftest_tape".to_string(),
        &[branch_turn],
        &SeatFilter::List(vec![0]),
        enum_cfg,
    )?;
    if tape_positions.len() != 1 {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "expected 1 tape position at turn {branch_turn}, got {}",
            tape_positions.len()
        ));
    }
    for (pid, exp_mem) in &snap_memories {
        let got_mem = tape_positions[0]
            .memories
            .get(pid)
            .ok_or_else(|| format!("missing warmed OpponentMemory for seat {}", pid.0))?;
        if got_mem != exp_mem {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "6p tape warmup OpponentMemory mismatch for seat {} at turn {branch_turn}",
                pid.0
            ));
        }
    }

    // Corrupted initial_hash and corrupted turn.hash must both fail loudly.
    let mut bad_init = recorded_tape.clone();
    bad_init.initial_hash ^= 1;
    let bad_init_path = tmp_dir.join("bad_init.tape.json");
    std::fs::write(&bad_init_path, bad_init.to_json()).map_err(|e| e.to_string())?;
    if collect_tape_positions(
        &bad_init_path,
        "bad_init".to_string(),
        &[branch_turn],
        &SeatFilter::All,
        enum_cfg,
    )
    .is_ok()
    {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err("corrupted initial_hash was not rejected".into());
    }

    let mut bad_turn = recorded_tape;
    if let Some(last) = bad_turn.turns.last_mut() {
        last.hash = "0".to_string();
    }
    let bad_turn_path = tmp_dir.join("bad_turn.tape.json");
    std::fs::write(&bad_turn_path, bad_turn.to_json()).map_err(|e| e.to_string())?;
    if collect_tape_positions(
        &bad_turn_path,
        "bad_turn".to_string(),
        &[branch_turn],
        &SeatFilter::All,
        enum_cfg,
    )
    .is_ok()
    {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err("corrupted turn.hash was not rejected".into());
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
    eprintln!(
        "  [PASS] 6p tape replay parity: OpponentMemory warmup matched all 6 seats + corrupted hashes rejected"
    );

    // 2b. Verify SeatFilter::Human rejects 0-human inputs (self-play & AI-only tape) and selects
    // exact pre-normalization human seat IDs for 1-human and multi-human tapes.
    verify_human_seat_filtering(enum_cfg)?;
    eprintln!(
        "  [PASS] SeatFilter::Human filtering: 0 humans rejected (self-play + AI-only tape), 1 human & multi-human exact match"
    );

    // 3. Run paired natural-end smoke across 2 seats (verifies deduplicated Continue + finished_rate).
    let rows = evaluate_positions(&test_positions, 2, 20, 18, 500);
    let continue_rows: Vec<&OutputRow> = rows.iter().filter(|r| r.op_kind == "continue").collect();
    if continue_rows.len() != test_positions.len() {
        return Err(format!(
            "expected {} continue rows, got {}",
            test_positions.len(),
            continue_rows.len()
        ));
    }
    for r in &continue_rows {
        if r.delta_win.abs() > 1e-12 || (r.cand_won - r.incumbent_won).abs() > 1e-12 {
            return Err(format!(
                "Continue row had non-zero delta_win: {}",
                r.delta_win
            ));
        }
        if let Some(conf) = r.conf_delta_win
            && conf.abs() > 1e-12
        {
            return Err(format!("Continue row had non-zero conf_delta_win: {conf}"));
        }
    }
    if continue_rows.len() == 2
        && (continue_rows[0].incumbent_end_turn - continue_rows[1].incumbent_end_turn).abs() > 1e-9
    {
        return Err("deduplicated Continue end_turn diverged across seats".into());
    }
    eprintln!(
        "  [PASS] Paired natural-end smoke: {} rows across {} seats, deduplicated Continue verified",
        rows.len(),
        test_positions.len()
    );
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    if cli.self_test {
        if let Err(e) = run_self_test() {
            eprintln!("SELF-TEST FAILED: {e}");
            std::process::exit(1);
        }
        return;
    }

    let sample_turns = parse_turns(&cli.turns).unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        std::process::exit(2);
    });
    let seat_filter = parse_seat_filter(&cli.seats).unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        std::process::exit(2);
    });
    let salts = cli.seeds.max(1);
    let num_games = cli.games.unwrap_or(if cli.tape.is_empty() { 4 } else { 0 });
    if matches!(seat_filter, SeatFilter::Human) && num_games > 0 {
        eprintln!(
            "Error: --seats human cannot be used with self-play games (--games {num_games}) because self-play has zero human seats; pass --tape with human seat(s) and --games 0 (or use --seats all / --seats 0,1)."
        );
        std::process::exit(2);
    }
    let enum_cfg = EnumConfig {
        max_strikes: cli.max_strikes,
        max_defends: cli.max_defends,
        strike_range: cli.strike_range,
        strike_radius: cli.strike_radius,
        include_buy_strike: cli.include_buy_strike,
        include_prepare_strike: cli.include_prepare_strike,
    };

    let t0 = Instant::now();
    eprintln!(
        "op_opportunity_bench: games={num_games}, tapes={}, salts={salts}, players={}, turns={sample_turns:?}, turn_cap={}, threads={}",
        cli.tape.len(),
        cli.players,
        cli.turn_cap,
        rayon::current_num_threads()
    );

    // Phase A: collect branch positions in parallel across self-play seeds + optional local tapes.
    let selfplay_seeds: Vec<u64> = (0..num_games).map(|i| cli.start_seed + i as u64).collect();
    let selfplay_results: Result<Vec<Vec<BranchPosition>>, String> = selfplay_seeds
        .par_iter()
        .map(|&seed| {
            collect_selfplay_positions(seed, cli.players, &sample_turns, &seat_filter, enum_cfg)
        })
        .collect();
    let mut positions: Vec<BranchPosition> = match selfplay_results {
        Ok(batches) => batches.into_iter().flatten().collect(),
        Err(e) => {
            eprintln!("Error collecting self-play positions: {e}");
            std::process::exit(2);
        }
    };

    let tape_game_ids = assign_tape_game_ids(&cli.tape);
    for (tape_path, game_id) in cli.tape.iter().zip(tape_game_ids) {
        match collect_tape_positions(tape_path, game_id, &sample_turns, &seat_filter, enum_cfg) {
            Ok(mut tape_pos) => positions.append(&mut tape_pos),
            Err(e) => {
                eprintln!("Error loading tape {}: {e}", tape_path.display());
                std::process::exit(1);
            }
        }
    }

    // Deterministic canonical ordering across parallel collection.
    positions.sort_by(|a, b| (&a.game_id, a.turn, a.seat.0).cmp(&(&b.game_id, b.turn, b.seat.0)));

    let total_cands: usize = positions.iter().map(|p| p.candidates.len()).sum();
    eprintln!(
        "Collected {} branch positions ({total_cands} candidate rows, {salts} salts) in {:.1}s",
        positions.len(),
        t0.elapsed().as_secs_f64()
    );

    if positions.is_empty() {
        eprintln!("No branch positions matched filters.");
        std::process::exit(1);
    }

    // Phase B: evaluate all deduplicated Continue + candidate rollouts in parallel.
    let rows = evaluate_positions(
        &positions,
        salts,
        cli.op_turns,
        cli.strike_radius,
        cli.turn_cap,
    );

    for r in rows.iter().filter(|r| r.op_kind == "continue") {
        assert!(
            r.delta_win.abs() < 1e-12,
            "Continue arm invariant violated: delta_win={}",
            r.delta_win
        );
    }

    let use_jsonl = match cli.format.as_deref() {
        Some(f) if f.eq_ignore_ascii_case("jsonl") => true,
        Some(f) if f.eq_ignore_ascii_case("csv") => false,
        Some(other) => {
            eprintln!("Unknown --format '{other}' (expected csv or jsonl)");
            std::process::exit(2);
        }
        None => cli
            .out
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("jsonl") || e.eq_ignore_ascii_case("ndjson")),
    };

    let write_res = if use_jsonl {
        write_jsonl(&cli.out, &rows)
    } else {
        write_csv(&cli.out, &rows)
    };
    if let Err(e) = write_res {
        eprintln!("Failed to write output: {e}");
        std::process::exit(1);
    }

    eprintln!(
        "Wrote {} rows ({} windows) to {} in {:.1}s",
        rows.len(),
        positions.len(),
        cli.out.display(),
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seat_filter_human_zero_one_and_multiple_humans() {
        let enum_cfg = EnumConfig {
            max_strikes: 2,
            max_defends: 1,
            strike_range: 16,
            strike_radius: 18,
            include_buy_strike: false,
        };
        verify_human_seat_filtering(enum_cfg)
            .expect("SeatFilter::Human zero/one/multi-human verification failed");
    }
}
