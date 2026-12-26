//! Phase 2 Runtime Operation Ranker (`RFC #3236`, Gates G2/G3).
//!
//! Single source of truth for:
//! 1. **Fog-safe candidate enumeration** (`enumerate_candidates`) strictly from `PlayerView`
//!    (`Continue` / `Strike(target)` / `Defend(city)` / `Expand`).
//! 2. **Fog-safe 23-feature fixed-point `i32` extraction** (`extract_features`, `1000 = 1.0`,
//!    `Continue` = all-zero baseline), matching `tools/sim/fit_op_ranker.py` and
//!    `tools/sim/train_op_ranker_nn.py` in exact order so there is zero train/serve skew.
//! 3. **Readable `i32` additive operation scorer** (`score_candidate`) using deterministic `i64`
//!    accumulators (`bias + sum(w_i * f_i) / 1000`, in basis points where `100 bps = 1.00 pp`)
//!    with full per-feature attributed terms matching `plan.rs::Candidate.terms` (Pillars 5 & 6).
//! 4. **Opt-in operation selector** (`choose_ranked_operation`), defaulting to
//!    `OpRankerWeights::ZERO` (zero shipped Hard drift until fitted weights clear Gate G3).

use crate::campaign::CampaignMemory;
use crate::operation::{Operation, OperationKind};
use crate::opportunity::legal_declaration;
use crate::params::DecisionParams;
use crate::plan::PlanKind;
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{CityId, TeamId, UnitKind, army, data};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Number of canonical fog-safe fixed-point features shared by training and runtime.
pub const NUM_FEATURES: usize = 23;

/// Fixed-point feature scale (`1000 = 1.0`).
pub const FEAT_SCALE: i64 = 1000;

/// Default turn budget for ranker-selected operations (matches `op_opportunity_bench`).
pub const DEFAULT_OP_TURNS: u32 = 24;

/// Default roster radius around a Strike target (matches `op_opportunity_bench`).
pub const DEFAULT_STRIKE_RADIUS: i32 = 18;

/// Default maximum hex distance from own cities/units for a feasible Strike target.
pub const DEFAULT_STRIKE_RANGE: i32 = 16;

/// Default maximum Strike candidates enumerated per decision window.
pub const DEFAULT_MAX_STRIKES: usize = 4;

/// Default maximum Defend candidates enumerated per decision window.
pub const DEFAULT_MAX_DEFENDS: usize = 2;

/// Canonical 23 fog-safe feature names in exact index order (matches `op_opportunity_bench.rs`,
/// `tools/sim/fit_op_ranker.py::DEFAULT_FEATURE_NAMES`, and
/// `tools/sim/train_op_ranker_nn.py::ALLOWED_FEATURES`).
pub const FEATURE_NAMES: [&str; NUM_FEATURES] = [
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

/// Operation family indexed by the readable additive operation ranker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankerOpFamily {
    Continue,
    Strike,
    Defend,
    Expand,
}

/// Candidate operation specification enumerated from `PlayerView`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op_kind", rename_all = "snake_case")]
pub enum CandidateSpec {
    Continue,
    Strike {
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
    pub fn family(&self) -> RankerOpFamily {
        match self {
            Self::Continue => RankerOpFamily::Continue,
            Self::Strike { .. } => RankerOpFamily::Strike,
            Self::Defend { .. } => RankerOpFamily::Defend,
            Self::Expand => RankerOpFamily::Expand,
        }
    }

    pub fn op_kind(&self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Strike { .. } => "strike",
            Self::Defend { .. } => "defend",
            Self::Expand => "expand",
        }
    }

    pub fn target_id(&self) -> i32 {
        match self {
            Self::Continue | Self::Expand => -1,
            Self::Strike { target, .. } => target.0 as i32,
            Self::Defend { city } => city.0 as i32,
        }
    }

    pub fn op_buy(&self) -> u8 {
        match self {
            Self::Strike { buy: true, .. } => 1,
            _ => 0,
        }
    }

    pub fn strike_target(&self) -> Option<CityId> {
        match self {
            Self::Strike { target, .. } => Some(*target),
            _ => None,
        }
    }

    /// Materialize this candidate as a committed [`Operation`] starting at `turn`.
    /// Returns `None` for [`CandidateSpec::Continue`] (the incumbent baseline).
    pub fn to_operation(&self, turn: u32, op_turns: u32, strike_radius: i32) -> Option<Operation> {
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

/// Configuration for fog-safe candidate enumeration (shared with `op_opportunity_bench`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumConfig {
    pub max_strikes: usize,
    pub max_defends: usize,
    pub strike_range: i32,
    pub strike_radius: i32,
    pub include_buy_strike: bool,
}

impl Default for EnumConfig {
    fn default() -> Self {
        Self {
            max_strikes: DEFAULT_MAX_STRIKES,
            max_defends: DEFAULT_MAX_DEFENDS,
            strike_range: DEFAULT_STRIKE_RANGE,
            strike_radius: DEFAULT_STRIKE_RADIUS,
            include_buy_strike: false,
        }
    }
}

/// One enumerated candidate paired with its canonical fog-safe feature vector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateWithFeatures {
    pub spec: CandidateSpec,
    pub features: [i32; NUM_FEATURES],
}

/// Per-operation-family additive integer weights (in basis points; `100 bps = 1.00 pp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpFamilyWeights {
    /// Intercept in basis points added after `sum(w_i * f_i) / FEAT_SCALE`.
    #[serde(default)]
    pub bias: i32,
    /// Fixed-point feature weights aligned 1:1 with [`FEATURE_NAMES`].
    pub weights: [i32; NUM_FEATURES],
}

impl OpFamilyWeights {
    pub const ZERO: Self = Self {
        bias: 0,
        weights: [0; NUM_FEATURES],
    };

    pub const fn new(bias: i32, weights: [i32; NUM_FEATURES]) -> Self {
        Self { bias, weights }
    }

    pub const fn from_weights(weights: [i32; NUM_FEATURES]) -> Self {
        Self { bias: 0, weights }
    }

    pub fn is_zero(&self) -> bool {
        self.bias == 0 && self.weights.iter().all(|&w| w == 0)
    }
}

impl Default for OpFamilyWeights {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Readable `i32` additive weights for all three non-baseline operation families.
///
/// `OpRankerWeights::ZERO` (the shipped default) is a complete no-op (`Continue` always wins),
/// preserving 100% bit-identical shipped Hard behavior until fitted weights pass Gate G3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpRankerWeights {
    pub strike: OpFamilyWeights,
    pub defend: OpFamilyWeights,
    pub expand: OpFamilyWeights,
}

impl Default for OpRankerWeights {
    fn default() -> Self {
        Self::ZERO
    }
}

impl OpRankerWeights {
    /// Disabled / zero-weight ranker (guarantees zero shipped Hard drift).
    pub const ZERO: Self = Self {
        strike: OpFamilyWeights::ZERO,
        defend: OpFamilyWeights::ZERO,
        expand: OpFamilyWeights::ZERO,
    };

    /// Built-in runtime weights (`ZERO` until fitted Phase 2 weights pass Gate G3).
    pub const BUILTIN: Self = Self::ZERO;

    /// Construct per-family weights from a shared 23-element fixed-point vector emitted by
    /// `tools/sim/fit_op_ranker.py` or `tools/sim/train_op_ranker_nn.py` (with zero explicit
    /// biases because `f_op_is_strike`/`f_op_is_defend`/`f_op_is_expand` already carry them).
    pub const fn from_shared_weights(weights: [i32; NUM_FEATURES]) -> Self {
        let fw = OpFamilyWeights::from_weights(weights);
        Self {
            strike: fw,
            defend: fw,
            expand: fw,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.strike.is_zero() && self.defend.is_zero() && self.expand.is_zero()
    }

    pub fn family_weights(&self, family: RankerOpFamily) -> Option<&OpFamilyWeights> {
        match family {
            RankerOpFamily::Continue => None,
            RankerOpFamily::Strike => Some(&self.strike),
            RankerOpFamily::Defend => Some(&self.defend),
            RankerOpFamily::Expand => Some(&self.expand),
        }
    }

    /// Parse and validate `OpRankerWeights` from JSON.
    ///
    /// Supports all three canonical schema layouts with strict feature-name & scale checks:
    /// 1. Per-family object: `{"strike": {"bias": ..., "weights": [...]}, "defend": ..., "expand": ...}`
    /// 2. `train_op_ranker_nn.py` distilled readable JSON: `{"feature_names": [...], "feat_scale": 1000, "weights": [...]}`
    /// 3. `fit_op_ranker.py --json-out` report JSON: `{"feature_names": [...], "full_fit": {"weights_i32": [...]}}`
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let root: Value =
            serde_json::from_str(raw).map_err(|e| format!("invalid op_ranker JSON: {e}"))?;
        let obj = root
            .as_object()
            .ok_or_else(|| "op_ranker JSON root must be an object".to_string())?;

        if let Some(names_val) = obj.get("feature_names") {
            validate_feature_names(names_val)?;
        }
        if let Some(scale_val) = obj.get("feat_scale") {
            let scale = parse_exact_i64(scale_val, "feat_scale")?;
            if scale != FEAT_SCALE {
                return Err(format!(
                    "unsupported feat_scale {scale} (expected {FEAT_SCALE})"
                ));
            }
        }

        if obj.contains_key("strike") || obj.contains_key("defend") || obj.contains_key("expand") {
            let strike = match obj.get("strike") {
                Some(v) => parse_family_weights(v, "strike")?,
                None => OpFamilyWeights::ZERO,
            };
            let defend = match obj.get("defend") {
                Some(v) => parse_family_weights(v, "defend")?,
                None => OpFamilyWeights::ZERO,
            };
            let expand = match obj.get("expand") {
                Some(v) => parse_family_weights(v, "expand")?,
                None => OpFamilyWeights::ZERO,
            };
            return Ok(Self {
                strike,
                defend,
                expand,
            });
        }

        if let Some(weights_val) = obj.get("weights") {
            let weights = parse_weights_array(weights_val, "weights")?;
            return Ok(Self::from_shared_weights(weights));
        }

        if let Some(full_fit) = obj.get("full_fit").and_then(Value::as_object)
            && let Some(weights_val) = full_fit.get("weights_i32")
        {
            let weights = parse_weights_array(weights_val, "full_fit.weights_i32")?;
            return Ok(Self::from_shared_weights(weights));
        }

        Err(
            "op_ranker JSON must contain per-family keys ('strike'/'defend'/'expand'), \
             top-level 'weights', or 'full_fit.weights_i32'"
                .to_string(),
        )
    }
}

/// Opt-in runtime configuration for the operation ranker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpRankerConfig {
    pub weights: OpRankerWeights,
    /// Minimum score advantage in basis points (`100 bps = 1.00 pp`) required over `Continue` (0).
    /// When `<= 0`, any candidate with strictly positive score (`> 0`) beats `Continue`.
    pub min_margin_bps: i32,
    /// Turn budget assigned to newly committed operations.
    pub op_turns: u32,
    /// Candidate enumerator configuration (defaults match `op_opportunity_bench`).
    pub enum_cfg: EnumConfig,
}

impl Default for OpRankerConfig {
    fn default() -> Self {
        Self::builtin()
    }
}

impl OpRankerConfig {
    pub const fn new(weights: OpRankerWeights, min_margin_bps: i32) -> Self {
        Self {
            weights,
            min_margin_bps,
            op_turns: DEFAULT_OP_TURNS,
            enum_cfg: EnumConfig {
                max_strikes: DEFAULT_MAX_STRIKES,
                max_defends: DEFAULT_MAX_DEFENDS,
                strike_range: DEFAULT_STRIKE_RANGE,
                strike_radius: DEFAULT_STRIKE_RADIUS,
                include_buy_strike: false,
            },
        }
    }

    pub const fn builtin() -> Self {
        Self::new(OpRankerWeights::BUILTIN, 0)
    }
}

/// One scored candidate with full per-feature attribution (Pillars 5 & 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedCandidate {
    pub spec: CandidateSpec,
    pub features: [i32; NUM_FEATURES],
    pub score_bps: i32,
    pub terms: Vec<(&'static str, i32)>,
}

fn parse_exact_i64(val: &Value, label: &str) -> Result<i64, String> {
    val.as_i64()
        .ok_or_else(|| format!("{label} must be an exact integer (got {val})"))
}

fn parse_exact_i32(val: &Value, label: &str) -> Result<i32, String> {
    let v = parse_exact_i64(val, label)?;
    i32::try_from(v).map_err(|_| format!("{label} overflows i32: {v}"))
}

fn validate_feature_names(val: &Value) -> Result<(), String> {
    let arr = val
        .as_array()
        .ok_or_else(|| "feature_names must be a JSON array of strings".to_string())?;
    if arr.len() != NUM_FEATURES {
        return Err(format!(
            "feature_names length mismatch: expected {NUM_FEATURES}, got {}",
            arr.len()
        ));
    }
    for (idx, (got, &expected)) in arr.iter().zip(FEATURE_NAMES.iter()).enumerate() {
        let s = got
            .as_str()
            .ok_or_else(|| format!("feature_names[{idx}] must be a string"))?;
        if s != expected {
            return Err(format!(
                "feature_names[{idx}] mismatch: expected '{expected}', got '{s}'"
            ));
        }
    }
    Ok(())
}

fn parse_weights_array(val: &Value, label: &str) -> Result<[i32; NUM_FEATURES], String> {
    let arr = val
        .as_array()
        .ok_or_else(|| format!("{label} must be a JSON array of {NUM_FEATURES} integers"))?;
    if arr.len() != NUM_FEATURES {
        return Err(format!(
            "{label} length mismatch: expected {NUM_FEATURES}, got {}",
            arr.len()
        ));
    }
    let mut out = [0i32; NUM_FEATURES];
    for (idx, item) in arr.iter().enumerate() {
        out[idx] = parse_exact_i32(item, &format!("{label}[{idx}]"))?;
    }
    Ok(out)
}

fn parse_family_weights(val: &Value, family: &str) -> Result<OpFamilyWeights, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| format!("{family} weights must be a JSON object"))?;
    let bias = match obj.get("bias") {
        Some(v) => parse_exact_i32(v, &format!("{family}.bias"))?,
        None => 0,
    };
    let weights_val = obj
        .get("weights")
        .ok_or_else(|| format!("{family} weights object missing 'weights' array"))?;
    let weights = parse_weights_array(weights_val, &format!("{family}.weights"))?;
    Ok(OpFamilyWeights { bias, weights })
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

fn can_declare_or_at_war(view: &PlayerView, target_team: TeamId) -> bool {
    view.teams_at_war(view.team, target_team) || legal_declaration(view, target_team)
}

/// Enumerate all feasible competing operations strictly from `PlayerView` (zero hidden state).
///
/// Shared directly between `op_opportunity_bench` (offline data generation) and runtime scoring
/// to guarantee zero candidate-set skew.
pub fn enumerate_candidates(view: &PlayerView, cfg: EnumConfig) -> Vec<CandidateWithFeatures> {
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
pub fn extract_features(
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
        CandidateSpec::Strike { target, buy, .. } => {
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

/// Score one candidate in basis points (`100 bps = 1.00 pp`) using exact deterministic `i64`
/// sum-then-divide arithmetic (`bias + sum(w_i * f_i) / 1000`) matching `fit_op_ranker.py`,
/// alongside per-feature attributed terms matching `plan.rs::Candidate.terms`.
pub fn score_candidate(
    kind: RankerOpFamily,
    features: &[i32; NUM_FEATURES],
    weights: &OpRankerWeights,
) -> (i32, Vec<(&'static str, i32)>) {
    let Some(fw) = weights.family_weights(kind) else {
        return (0, Vec::new());
    };
    if fw.is_zero() {
        return (0, Vec::new());
    }

    let mut acc = 0i64;
    let mut terms = Vec::new();
    if fw.bias != 0 {
        terms.push(("bias", fw.bias));
    }

    for ((&name, &f), &w) in FEATURE_NAMES
        .iter()
        .zip(features.iter())
        .zip(fw.weights.iter())
    {
        let prod = i64::from(w) * i64::from(f);
        acc += prod;
        let term = (prod / FEAT_SCALE).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        if term != 0 {
            terms.push((name, term));
        }
    }

    let total = (i64::from(fw.bias) + acc / FEAT_SCALE)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    (total, terms)
}

/// Enumerate and score every feasible candidate operation from `view` in canonical order.
pub fn rank_candidates(
    view: &PlayerView,
    cfg: EnumConfig,
    weights: &OpRankerWeights,
) -> Vec<RankedCandidate> {
    enumerate_candidates(view, cfg)
        .into_iter()
        .map(|cand| {
            let (score_bps, terms) = score_candidate(cand.spec.family(), &cand.features, weights);
            RankedCandidate {
                spec: cand.spec,
                features: cand.features,
                score_bps,
                terms,
            }
        })
        .collect()
}

/// Select an opt-in committed [`Operation`] from `view` using `weights` and `min_margin_bps`.
///
/// Uses the exact same candidate enumerator and feature extractor as `op_opportunity_bench`,
/// returning `None` (keep incumbent `Continue`) when:
/// - `weights.is_zero()`,
/// - an operation is already running in `memory`, or
/// - no non-`Continue` candidate strictly beats `Continue` (`score_bps > 0`) by at least
///   `min_margin_bps` (ties prefer incumbent `Continue`, matching `fit_op_ranker.py`).
pub fn choose_ranked_operation(
    view: &PlayerView,
    memory: &CampaignMemory,
    params: &DecisionParams,
    weights: &OpRankerWeights,
    min_margin_bps: i32,
) -> Option<Operation> {
    choose_ranked_operation_with_config(
        view,
        memory,
        params,
        &OpRankerConfig::new(*weights, min_margin_bps),
    )
}

/// Configurable variant of [`choose_ranked_operation`] accepting an [`OpRankerConfig`].
pub fn choose_ranked_operation_with_config(
    view: &PlayerView,
    memory: &CampaignMemory,
    _params: &DecisionParams,
    config: &OpRankerConfig,
) -> Option<Operation> {
    if config.weights.is_zero() {
        return None;
    }
    if memory.operation.as_ref().is_some_and(Operation::running) {
        return None;
    }

    let ranked = rank_candidates(view, config.enum_cfg, &config.weights);
    let mut best_idx = 0usize;
    let mut best_score = 0i32;

    for (idx, cand) in ranked.iter().enumerate() {
        if matches!(cand.spec, CandidateSpec::Continue) {
            continue;
        }
        if cand.score_bps > best_score {
            best_score = cand.score_bps;
            best_idx = idx;
        }
    }

    if best_idx == 0 {
        return None;
    }
    if best_score <= 0 || best_score < config.min_margin_bps {
        return None;
    }

    ranked[best_idx]
        .spec
        .to_operation(view.turn, config.op_turns, config.enum_cfg.strike_radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{SearchBrain, SearchConfig};
    use crate::{Brain, ScriptedBrain};
    use legatum_core::game::spawn_unit;
    use legatum_core::rng::{Rng, purpose};
    use legatum_core::{
        AiDifficulty, Faction, GameSetup, GameState, PlayerId, Terrain, new_game, player_view,
        resolve_turn,
    };

    fn test_setup(seed: u64, players: usize) -> GameSetup {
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

    fn advance_game(seed: u64, players: usize, turns: u32) -> GameState {
        let setup = test_setup(seed, players);
        let mut state = new_game(&setup);
        let mut brains: Vec<(PlayerId, Box<dyn Brain>)> = state
            .players
            .iter()
            .map(|p| {
                let s = Rng::derive(seed, &[purpose::AI, u64::from(p.id.0)]).next_u64();
                let base = ScriptedBrain::with_difficulty(p.faction, s, p.id, AiDifficulty::Hard);
                (
                    p.id,
                    Box::new(SearchBrain::new(base, SearchConfig::experimental_full()))
                        as Box<dyn Brain>,
                )
            })
            .collect();

        while !state.finished && state.turn < turns {
            let mut orders = std::collections::BTreeMap::new();
            for (pid, brain) in &mut brains {
                if !state.player(*pid).alive {
                    continue;
                }
                let view = player_view(&state, *pid);
                orders.insert(*pid, brain.orders(&view));
            }
            state = resolve_turn(&state, &orders).0;
        }
        state
    }

    #[test]
    fn feature_names_match_canonical_23_schema() {
        assert_eq!(NUM_FEATURES, 23);
        assert_eq!(
            FEATURE_NAMES,
            [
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
            ]
        );
    }

    #[test]
    fn integer_arithmetic_matches_fit_op_ranker_formula() {
        // Verify exact i64 sum-then-divide truncation toward zero (including negative sums,
        // mixed signs, and i32-overflowing intermediate products) plus exact term attribution.
        let features: [i32; NUM_FEATURES] = [
            1000, 0, 0, 1000, 1375, 400, 500, -333, 1250, 250, 760, 420, 1000, 650, 600, 1000, 500,
            0, 0, 0, 0, 0, 0,
        ];
        let shared_w: [i32; NUM_FEATURES] = [
            120, -45, 30, -80, 215, -175, -90, 140, 55, -110, 85, -130, 95, -60, 75, 40, -25, 110,
            -65, 90, -50, -70, 35,
        ];
        let weights = OpRankerWeights::from_shared_weights(shared_w);

        // Reference Python `fit_op_ranker.py::score_candidate_i32` integer formula:
        let expected_acc: i64 = features
            .iter()
            .zip(shared_w.iter())
            .map(|(&f, &w)| i64::from(w) * i64::from(f))
            .sum();
        let expected_score = (expected_acc / 1000) as i32;

        let (score, terms) = score_candidate(RankerOpFamily::Strike, &features, &weights);
        assert_eq!(score, expected_score);
        assert!(
            terms
                .iter()
                .all(|(name, v)| *v != 0 && FEATURE_NAMES.contains(name))
        );
        // Verify exact per-feature truncated contributions.
        for (&name, (&f, &w)) in FEATURE_NAMES
            .iter()
            .zip(features.iter().zip(shared_w.iter()))
        {
            let expected_term = (i64::from(w) * i64::from(f) / 1000) as i32;
            let got = terms.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
            if expected_term == 0 {
                assert_eq!(got, None, "unexpected zero term for {name}");
            } else {
                assert_eq!(got, Some(expected_term), "term mismatch for {name}");
            }
        }

        // Negative truncation toward zero + explicit bias.
        let mut neg_weights = OpRankerWeights::ZERO;
        neg_weights.defend = OpFamilyWeights::new(-17, {
            let mut w = [0; NUM_FEATURES];
            w[1] = -3; // -3 * 1000 = -3000
            w[17] = -1; // -1 * 750 = -750 -> sum = -3750 -> -3750 / 1000 = -3 (toward zero, NOT -4)
            w
        });
        let mut def_feats = [0i32; NUM_FEATURES];
        def_feats[1] = 1000;
        def_feats[17] = 750;
        let (def_score, def_terms) =
            score_candidate(RankerOpFamily::Defend, &def_feats, &neg_weights);
        assert_eq!(def_score, -17 + (-3750i64 / 1000) as i32);
        assert_eq!(def_score, -20);
        assert_eq!(def_terms, vec![("bias", -17), ("f_op_is_defend", -3)]);

        // i64 accumulator prevents i32 overflow on large weights * features.
        let mut big_weights = OpRankerWeights::ZERO;
        big_weights.expand = OpFamilyWeights::new(25, {
            let mut w = [0; NUM_FEATURES];
            w[2] = 2_000_000; // 2_000_000 * 1000 = 2_000_000_000
            w[20] = 2_000_000; // + 2_000_000_000 = 4_000_000_000 (> i32::MAX), / 1000 = 4_000_000
            w
        });
        let mut exp_feats = [0i32; NUM_FEATURES];
        exp_feats[2] = 1000;
        exp_feats[20] = 1000;
        let (big_score, _) = score_candidate(RankerOpFamily::Expand, &exp_feats, &big_weights);
        assert_eq!(big_score, 4_000_025);

        // Continue baseline always scores 0 with empty terms regardless of weights.
        let (cont_score, cont_terms) =
            score_candidate(RankerOpFamily::Continue, &features, &weights);
        assert_eq!(cont_score, 0);
        assert!(cont_terms.is_empty());
    }

    #[test]
    fn json_loader_parses_all_three_formats_and_validates_schema() {
        let mut w_vec = [0i32; NUM_FEATURES];
        for (i, slot) in w_vec.iter_mut().enumerate() {
            *slot = (i as i32 - 11) * 17;
        }
        let names_json = serde_json::to_string(&FEATURE_NAMES).unwrap();
        let weights_json = serde_json::to_string(&w_vec).unwrap();

        // 1. `train_op_ranker_nn.py` readable export format.
        let readable_json = format!(
            r#"{{"mode":"distilled_from_neural","feat_scale":1000,"score_scale":10000,"feature_names":{names_json},"weights":{weights_json}}}"#
        );
        let parsed_readable = OpRankerWeights::from_json(&readable_json).unwrap();
        assert_eq!(parsed_readable, OpRankerWeights::from_shared_weights(w_vec));

        // 2. `fit_op_ranker.py --json-out` full report format.
        let report_json = format!(
            r#"{{"n_windows":42,"feature_names":{names_json},"full_fit":{{"weights_i32":{weights_json}}}}}"#
        );
        let parsed_report = OpRankerWeights::from_json(&report_json).unwrap();
        assert_eq!(parsed_report, OpRankerWeights::from_shared_weights(w_vec));

        // 3. Structured per-family format with explicit per-family biases.
        let family_json = format!(
            r#"{{"feature_names":{names_json},"feat_scale":1000,"strike":{{"bias":35,"weights":{weights_json}}},"defend":{{"bias":-12,"weights":{weights_json}}},"expand":{{"bias":5,"weights":{weights_json}}}}}"#
        );
        let parsed_family = OpRankerWeights::from_json(&family_json).unwrap();
        assert_eq!(parsed_family.strike.bias, 35);
        assert_eq!(parsed_family.defend.bias, -12);
        assert_eq!(parsed_family.expand.bias, 5);
        assert_eq!(parsed_family.strike.weights, w_vec);

        // Schema violations must fail loudly.
        let mut bad_names = FEATURE_NAMES;
        bad_names.swap(0, 1);
        let bad_names_json = format!(
            r#"{{"feature_names":{},"weights":{weights_json}}}"#,
            serde_json::to_string(&bad_names).unwrap()
        );
        assert!(OpRankerWeights::from_json(&bad_names_json).is_err());

        let bad_scale_json = format!(r#"{{"feat_scale":100,"weights":{weights_json}}}"#);
        assert!(OpRankerWeights::from_json(&bad_scale_json).is_err());

        let bad_len_json = r#"{"weights":[1,2,3]}"#;
        assert!(OpRankerWeights::from_json(bad_len_json).is_err());

        let float_weight_json = format!(
            r#"{{"weights":[1.5,{}]}}"#,
            vec!["0"; NUM_FEATURES - 1].join(",")
        );
        assert!(OpRankerWeights::from_json(&float_weight_json).is_err());
    }

    #[test]
    fn fog_safety_hidden_mutations_do_not_change_features_or_choice() {
        let state = advance_game(9001, 6, 15);
        let me = PlayerId(0);
        let base_view = player_view(&state, me);

        // Construct a mutated GameState changing ONLY tiles/units strictly hidden from `me`.
        let mut mutated = state.clone();
        let mut mutated_tiles = 0usize;
        let mut spawned_hidden = 0usize;
        let enemy = state
            .players
            .iter()
            .find(|p| p.alive && !state.same_team(me, p.id))
            .map(|p| p.id)
            .expect("alive enemy");

        for idx in 0..mutated.map.tiles.len() {
            if !base_view.tiles[idx].explored && !base_view.tiles[idx].visible {
                let hex = mutated.map.hex_at(idx);
                let terrain = {
                    let t = &mut mutated.map.tiles[idx];
                    if t.terrain == Terrain::Plains {
                        t.terrain = Terrain::Forest;
                        mutated_tiles += 1;
                    } else if t.terrain == Terrain::Grassland {
                        t.terrain = Terrain::Hills;
                        mutated_tiles += 1;
                    }
                    t.terrain
                };
                // Spawn hidden rival units on unexplored land tiles far from `me`.
                let has_unit = mutated.units.values().any(|u| u.pos == hex);
                let has_city = mutated.cities.values().any(|c| c.pos == hex);
                if spawned_hidden < 5
                    && !has_unit
                    && !has_city
                    && terrain.is_land()
                    && !matches!(terrain, Terrain::Mountains)
                {
                    spawn_unit(&mut mutated, enemy, UnitKind::Spearman, hex);
                    spawned_hidden += 1;
                }
            }
        }
        assert!(mutated_tiles > 0, "expected hidden tiles to mutate");
        assert!(spawned_hidden > 0, "expected hidden units to spawn");

        let mut mutated_view = player_view(&mutated, me);
        // Public scoreboard `army` reflects total unit count; hold public summary equal to isolate
        // hidden-map / fogged-tile visibility while confirming zero hidden-tile leakage.
        mutated_view.players = base_view.players.clone();

        let weights = OpRankerWeights::from_shared_weights([
            180, 140, 90, 20, 150, -80, -60, 70, 40, -50, 95, -45, 65, -30, 55, 35, 25, 130, -40,
            85, -60, -35, 30,
        ]);

        let cands_a = enumerate_candidates(&base_view, EnumConfig::default());
        let cands_b = enumerate_candidates(&mutated_view, EnumConfig::default());
        assert_eq!(cands_a, cands_b);

        let mem = CampaignMemory::default();
        let params = DecisionParams::default();
        let op_a = choose_ranked_operation(&base_view, &mem, &params, &weights, 10);
        let op_b = choose_ranked_operation(&mutated_view, &mem, &params, &weights, 10);
        assert_eq!(op_a, op_b);
    }

    #[test]
    fn determinism_and_margin_tie_breaking() {
        let state = advance_game(9001, 6, 20);
        let view = player_view(&state, PlayerId(0));
        let weights = OpRankerWeights::from_shared_weights([
            150, 120, 80, 0, 120, -60, -40, 50, 30, -40, 70, -30, 60, -20, 40, 30, 20, 90, -25, 60,
            -40, -20, 15,
        ]);
        let mem = CampaignMemory::default();
        let params = DecisionParams::default();

        let ranked_1 = rank_candidates(&view, EnumConfig::default(), &weights);
        let ranked_2 = rank_candidates(&view, EnumConfig::default(), &weights);
        assert_eq!(ranked_1, ranked_2);
        assert!(matches!(ranked_1[0].spec, CandidateSpec::Continue));
        assert_eq!(ranked_1[0].features, [0; NUM_FEATURES]);
        assert_eq!(ranked_1[0].score_bps, 0);
        assert!(ranked_1[0].terms.is_empty());

        let op_1 = choose_ranked_operation(&view, &mem, &params, &weights, 0);
        let op_2 = choose_ranked_operation(&view, &mem, &params, &weights, 0);
        assert_eq!(op_1, op_2);
        assert!(
            op_1.is_some(),
            "expected positive-scoring operation to be selected"
        );

        // Margin above every candidate's score returns None (incumbent Continue wins).
        let max_score = ranked_1.iter().map(|c| c.score_bps).max().unwrap_or(0);
        assert_eq!(
            choose_ranked_operation(&view, &mem, &params, &weights, max_score + 1),
            None
        );

        // Already-running operation blocks starting another one.
        let busy_mem = CampaignMemory {
            operation: op_1,
            ..Default::default()
        };
        assert_eq!(
            choose_ranked_operation(&view, &busy_mem, &params, &weights, 0),
            None
        );
    }

    #[test]
    fn zero_weight_and_default_hard_are_bit_identical() {
        let setup = test_setup(9001, 6);
        let run = |mode: u8| -> (u64, Vec<crate::OpponentMemory>) {
            let mut state = new_game(&setup);
            let mut brains: Vec<(PlayerId, Box<dyn Brain>)> = state
                .players
                .iter()
                .map(|p| {
                    let s = Rng::derive(setup.seed, &[purpose::AI, u64::from(p.id.0)]).next_u64();
                    let mut base =
                        ScriptedBrain::with_difficulty(p.faction, s, p.id, AiDifficulty::Hard);
                    let mut cfg = SearchConfig::experimental_full();
                    match mode {
                        0 => {} // Shipped Hard default
                        1 => {
                            base = base.with_op_ranker(OpRankerWeights::ZERO, 0);
                        }
                        2 => {
                            cfg = SearchConfig::parse("k=0,jt,vf,wp,opr").unwrap();
                        }
                        _ => unreachable!(),
                    }
                    (
                        p.id,
                        Box::new(SearchBrain::new(base, cfg)) as Box<dyn Brain>,
                    )
                })
                .collect();

            while !state.finished && state.turn < 15 {
                let mut orders = std::collections::BTreeMap::new();
                for (pid, brain) in &mut brains {
                    if !state.player(*pid).alive {
                        continue;
                    }
                    let view = player_view(&state, *pid);
                    orders.insert(*pid, brain.orders(&view));
                }
                state = resolve_turn(&state, &orders).0;
            }
            let mems = brains
                .iter()
                .filter_map(|(_, b)| b.opponent_memory())
                .collect();
            (state.hash(), mems)
        };

        let baseline = run(0);
        assert_eq!(
            baseline,
            run(1),
            "OpRankerWeights::ZERO drifted from shipped Hard"
        );
        assert_eq!(
            baseline,
            run(2),
            "SearchConfig `opr` with builtin ZERO weights drifted from shipped Hard"
        );
    }

    #[test]
    fn opt_in_nonzero_weights_commit_operation_in_planner() {
        let state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let view = player_view(&state, pid);
        let mut weights = OpRankerWeights::ZERO;
        weights.expand = OpFamilyWeights::new(250, [0; NUM_FEATURES]);

        let mut brain = SearchBrain::new(
            ScriptedBrain::with_difficulty(state.player(pid).faction, 42, pid, AiDifficulty::Hard)
                .with_op_ranker(weights, 100),
            SearchConfig::experimental_full(),
        );
        let _ = brain.orders(&view);
        let op = brain
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("opt-in op_ranker should commit Expand operation");
        assert_eq!(
            op.kind,
            OperationKind::Pin {
                plan: PlanKind::Economy
            }
        );
        assert!(op.log.took);
    }
}
