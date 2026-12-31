//! Phase 2 Runtime Operation Ranker (`RFC #3236`, Gates G2/G3).
//!
//! Single source of truth for:
//! 1. **Fog-safe candidate enumeration** (`enumerate_candidates`) strictly from `PlayerView`
//!    (`Continue` / `Strike(target)` / `Defend(city)` / `Expand`).
//! 2. **Fog-safe 23-feature fixed-point `i32` extraction** (`extract_features`, `1000 = 1.0`,
//!    `Continue` = all-zero baseline), matching `tools/sim/fit_op_ranker.py` and
//!    `tools/sim/train_op_ranker_nn.py` in exact order for **zero feature/enumerator skew**.
//!    Note: `op_opportunity_bench.rs` evaluates **one-shot** counterfactual interventions, while
//!    runtime runs a **recurring** policy gated by [`DEFAULT_OP_COOLDOWN`]; recurring cadence is
//!    validated in full-game paired simulations at Gate G3.
//! 3. **Readable additive operation scorer** (`score_candidate`) using deterministic `i128`
//!    sum-then-divide accumulation (`bias + trunc_div(sum(w_i * f_i), 1000)`) returning exact
//!    unclamped `i64` scores and per-feature terms with explicit [`ScoreUnit`] validation
//!    (`BasisPoints` vs `LogOddsMilli`) and exact additive attribution (including `"rounding"`
//!    when truncation remainders sum across terms, so displayed terms always sum identically to
//!    the total score for every valid `i32` weight/feature vector under Pillars 5 & 6).
//! 4. **Opt-in operation selector** (`choose_ranked_operation`), defaulting to
//!    `OpRankerWeights::BUILTIN == OpRankerWeights::ZERO` (zero shipped Normal drift until fitted
//!    weights clear Gate G3).

use crate::campaign::CampaignMemory;
use crate::operation::{Operation, OperationAttribution, OperationKind};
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

/// Default cooldown (in turns) after any finished or aborted operation before the runtime
/// ranker may commit another operation (matches `runaway.rs::FRONT_COOLDOWN`).
pub const DEFAULT_OP_COOLDOWN: u32 = 5;

fn default_op_cooldown() -> u32 {
    DEFAULT_OP_COOLDOWN
}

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
            Self::Defend { city } => {
                let mut op = Operation::new(
                    OperationKind::Defend {
                        city: *city,
                        reserve: 0,
                    },
                    turn,
                    op_turns,
                    strike_radius.min(crate::defend_op::DEFEND_AUTO_RADIUS),
                );
                // Ensure both `op_opportunity_bench` counterfactual rollouts and runtime
                // `op_ranker` execute the exact same dynamic `Defend` lifecycle (threat-cleared
                // release, half-HP pivot, and capped roster).
                op.dynamic_defend = true;
                Some(op)
            }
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

/// Score unit for [`OpRankerWeights`], preventing silent confusion between calibrated
/// win-rate deltas (`train_op_ranker_nn.py`) and pairwise logistic log-odds (`fit_op_ranker.py`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreUnit {
    /// Calibrated expected `delta_win` in basis points (`100 bps = 1.00 pp`).
    #[default]
    #[serde(rename = "bps")]
    BasisPoints,
    /// Pairwise logistic ranking log-odds scaled by `1000` (`fit_op_ranker.py`).
    #[serde(rename = "log_odds_milli")]
    LogOddsMilli,
}

impl ScoreUnit {
    /// Short display label used in logs, traces, and `Candidate.terms`.
    /// `"bps"` is emitted ONLY for [`ScoreUnit::BasisPoints`].
    pub const fn label(self) -> &'static str {
        match self {
            Self::BasisPoints => "bps",
            Self::LogOddsMilli => "log-odds",
        }
    }

    fn from_json_str(raw: &str) -> Result<Self, String> {
        match raw {
            "bps" => Ok(Self::BasisPoints),
            "log_odds_milli" => Ok(Self::LogOddsMilli),
            other => Err(format!(
                "unknown score_unit '{other}' (expected 'bps' or 'log_odds_milli')"
            )),
        }
    }
}

/// Per-operation-family additive integer weights (in the enclosing [`OpRankerWeights::score_unit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpFamilyWeights {
    /// Intercept added after `trunc_div(sum(w_i * f_i), FEAT_SCALE)`.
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

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

/// Readable `i32` additive weights for all operation families, plus optional shared `continue_bias`.
///
/// `OpRankerWeights::BUILTIN == OpRankerWeights::ZERO` (the shipped default) is a complete no-op
/// (`Continue` always wins), preserving 100% bit-identical shipped Normal behavior until fitted
/// weights pass Gate G3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpRankerWeights {
    pub score_unit: ScoreUnit,
    /// Shared intercept applied to `Continue` (all-zero feature vector), matching Python
    /// `train_op_ranker_nn.py::eval_readable_i64` and `fit_op_ranker.py::score_candidate_i32`.
    /// Defaults to `0` for per-family JSON where `strike`/`defend`/`expand` biases are offsets
    /// relative to `Continue`.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub continue_bias: i32,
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
    /// Disabled / zero-weight ranker (guarantees zero shipped Normal drift).
    pub const ZERO: Self = Self {
        score_unit: ScoreUnit::BasisPoints,
        continue_bias: 0,
        strike: OpFamilyWeights::ZERO,
        defend: OpFamilyWeights::ZERO,
        expand: OpFamilyWeights::ZERO,
    };

    /// Built-in runtime weights (`BUILTIN == ZERO` until fitted Phase 2 weights pass Gate G3).
    pub const BUILTIN: Self = Self::ZERO;

    /// Construct per-family `BasisPoints` weights from a shared 23-element fixed-point vector
    /// (with zero explicit biases because `f_op_is_strike`/`f_op_is_defend`/`f_op_is_expand`
    /// already carry them).
    pub const fn from_shared_weights(weights: [i32; NUM_FEATURES]) -> Self {
        Self::from_shared_weights_with_unit(weights, ScoreUnit::BasisPoints)
    }

    /// Construct per-family weights with an explicit [`ScoreUnit`] from a shared 23-element vector.
    pub const fn from_shared_weights_with_unit(
        weights: [i32; NUM_FEATURES],
        score_unit: ScoreUnit,
    ) -> Self {
        Self::from_shared_weights_with_bias_and_unit(0, weights, score_unit)
    }

    /// Construct weights with a shared intercept `bias` applied uniformly to every candidate
    /// (including `Continue`, matching Python `eval_readable_i64` / `score_candidate_i32`) and
    /// an explicit [`ScoreUnit`] from a shared 23-element fixed-point vector.
    pub const fn from_shared_weights_with_bias_and_unit(
        bias: i32,
        weights: [i32; NUM_FEATURES],
        score_unit: ScoreUnit,
    ) -> Self {
        let fw = OpFamilyWeights::new(bias, weights);
        Self {
            score_unit,
            continue_bias: bias,
            strike: fw,
            defend: fw,
            expand: fw,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.continue_bias == 0
            && self.strike.is_zero()
            && self.defend.is_zero()
            && self.expand.is_zero()
    }

    pub fn family_weights(&self, family: RankerOpFamily) -> Option<&OpFamilyWeights> {
        match family {
            RankerOpFamily::Continue => None,
            RankerOpFamily::Strike => Some(&self.strike),
            RankerOpFamily::Defend => Some(&self.defend),
            RankerOpFamily::Expand => Some(&self.expand),
        }
    }

    /// Parse and strictly validate `OpRankerWeights` from JSON.
    ///
    /// Supports all three canonical schema layouts with strict schema & unit validation:
    /// 1. Direct per-family object: requires explicit `"score_unit"` (`"bps"` or
    ///    `"log_odds_milli"`), allows only canonical keys (`score_unit`, `feature_names`,
    ///    `feat_scale`, `strike`, `defend`, `expand`), and rejects unknown/misspelled keys.
    /// 2. `train_op_ranker_nn.py` readable export (`"weights"`): requires `"feature_names"` and
    ///    `"feat_scale" == 1000`; infers `ScoreUnit::BasisPoints` if `"score_unit"` is omitted.
    /// 3. `fit_op_ranker.py --json-out` report (`"full_fit.weights_i32"`): requires
    ///    `"feature_names"` and `"feat_scale" == 1000`; infers `ScoreUnit::LogOddsMilli` if
    ///    `"score_unit"` is omitted and rejects `"bps"`.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let root: Value =
            serde_json::from_str(raw).map_err(|e| format!("invalid op_ranker JSON: {e}"))?;
        let obj = root
            .as_object()
            .ok_or_else(|| "op_ranker JSON root must be an object".to_string())?;

        let has_family =
            obj.contains_key("strike") || obj.contains_key("defend") || obj.contains_key("expand");
        let has_weights = obj.contains_key("weights");
        let has_full_fit = obj
            .get("full_fit")
            .and_then(Value::as_object)
            .is_some_and(|ff| ff.contains_key("weights_i32"));

        if has_family {
            const ALLOWED_FAMILY_ROOT_KEYS: &[&str] = &[
                "score_unit",
                "feature_names",
                "feat_scale",
                "continue_bias",
                "strike",
                "defend",
                "expand",
            ];
            for key in obj.keys() {
                if !ALLOWED_FAMILY_ROOT_KEYS.contains(&key.as_str()) {
                    return Err(format!(
                        "unknown or unexpected top-level key '{key}' in per-family op_ranker JSON"
                    ));
                }
            }
            if let Some(names_val) = obj.get("feature_names") {
                validate_feature_names(names_val)?;
            }
            if let Some(scale_val) = obj.get("feat_scale") {
                validate_feat_scale(scale_val)?;
            }
            let score_unit = match obj.get("score_unit") {
                Some(v) => parse_score_unit(v)?,
                None => {
                    return Err(
                        "direct per-family op_ranker JSON must specify explicit 'score_unit' \
                         ('bps' or 'log_odds_milli')"
                            .to_string(),
                    );
                }
            };
            let continue_bias = match obj.get("continue_bias") {
                Some(v) => parse_exact_i32(v, "continue_bias")?,
                None => 0,
            };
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
                score_unit,
                continue_bias,
                strike,
                defend,
                expand,
            });
        }

        if has_weights && has_full_fit {
            return Err(
                "ambiguous op_ranker JSON: cannot contain both top-level 'weights' and \
                 'full_fit.weights_i32'"
                    .to_string(),
            );
        }

        if let Some(weights_val) = obj.get("weights") {
            let names_val = obj.get("feature_names").ok_or_else(|| {
                "readable weights JSON missing required 'feature_names'".to_string()
            })?;
            validate_feature_names(names_val)?;
            let scale_val = obj
                .get("feat_scale")
                .ok_or_else(|| "readable weights JSON missing required 'feat_scale'".to_string())?;
            validate_feat_scale(scale_val)?;
            let score_unit = match obj.get("score_unit") {
                Some(v) => parse_score_unit(v)?,
                None => ScoreUnit::BasisPoints,
            };
            let bias = match obj.get("bias") {
                Some(v) => parse_exact_i32(v, "bias")?,
                None => 0,
            };
            let weights = parse_weights_array(weights_val, "weights")?;
            return Ok(Self::from_shared_weights_with_bias_and_unit(
                bias, weights, score_unit,
            ));
        }

        if let Some(full_fit) = obj.get("full_fit").and_then(Value::as_object)
            && let Some(weights_val) = full_fit.get("weights_i32")
        {
            let names_val = obj.get("feature_names").ok_or_else(|| {
                "fit_op_ranker report JSON missing required 'feature_names'".to_string()
            })?;
            validate_feature_names(names_val)?;
            let scale_val = obj.get("feat_scale").ok_or_else(|| {
                "fit_op_ranker report JSON missing required 'feat_scale'".to_string()
            })?;
            validate_feat_scale(scale_val)?;
            let score_unit = match obj.get("score_unit") {
                Some(v) => {
                    let u = parse_score_unit(v)?;
                    if u != ScoreUnit::LogOddsMilli {
                        return Err(format!(
                            "fit_op_ranker report JSON exports log-odds weights ('log_odds_milli'), \
                             not '{}'",
                            u.label()
                        ));
                    }
                    u
                }
                None => ScoreUnit::LogOddsMilli,
            };
            let bias = match (obj.get("bias"), full_fit.get("bias")) {
                (Some(_), Some(_)) => {
                    return Err(
                        "ambiguous fit_op_ranker report JSON: cannot specify both top-level 'bias' \
                         and 'full_fit.bias'"
                            .to_string(),
                    );
                }
                (Some(v), None) => parse_exact_i32(v, "bias")?,
                (None, Some(v)) => parse_exact_i32(v, "full_fit.bias")?,
                (None, None) => 0,
            };
            let weights = parse_weights_array(weights_val, "full_fit.weights_i32")?;
            return Ok(Self::from_shared_weights_with_bias_and_unit(
                bias, weights, score_unit,
            ));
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
    /// Minimum score advantage required over `Continue` (0), expressed in `weights.score_unit`
    /// (`bps` for [`ScoreUnit::BasisPoints`], milli-log-odds for [`ScoreUnit::LogOddsMilli`]).
    /// When `<= 0`, any candidate with strictly positive score (`> 0`) beats `Continue`.
    pub min_margin: i64,
    /// Turn budget assigned to newly committed operations.
    pub op_turns: u32,
    /// Cooldown (in turns) after any finished or aborted operation before the ranker may start
    /// another operation (default [`DEFAULT_OP_COOLDOWN`] = 5).
    #[serde(default = "default_op_cooldown")]
    pub cooldown_turns: u32,
    /// Candidate enumerator configuration (defaults match `op_opportunity_bench`).
    pub enum_cfg: EnumConfig,
}

impl Default for OpRankerConfig {
    fn default() -> Self {
        Self::builtin()
    }
}

impl OpRankerConfig {
    pub const fn new(weights: OpRankerWeights, min_margin: i64) -> Self {
        Self {
            weights,
            min_margin,
            op_turns: DEFAULT_OP_TURNS,
            cooldown_turns: DEFAULT_OP_COOLDOWN,
            enum_cfg: EnumConfig {
                max_strikes: DEFAULT_MAX_STRIKES,
                max_defends: DEFAULT_MAX_DEFENDS,
                strike_range: DEFAULT_STRIKE_RANGE,
                strike_radius: DEFAULT_STRIKE_RADIUS,
                include_buy_strike: false,
            },
        }
    }

    /// Checked constructor enforcing `weights.score_unit == ScoreUnit::BasisPoints` when a caller
    /// specifies a margin in basis points (`100 bps = 1.00 pp`). Refuses `LogOddsMilli` weights.
    pub fn new_bps(weights: OpRankerWeights, min_margin_bps: i64) -> Result<Self, String> {
        if weights.score_unit != ScoreUnit::BasisPoints {
            return Err(format!(
                "cannot apply a basis-points margin ({min_margin_bps} bps) to '{}' weights; \
                 use OpRankerConfig::new with a margin in {} units",
                weights.score_unit.label(),
                weights.score_unit.label()
            ));
        }
        Ok(Self::new(weights, min_margin_bps))
    }

    pub const fn builtin() -> Self {
        Self::new(OpRankerWeights::BUILTIN, 0)
    }
}

/// One scored candidate with full exact `i64` per-feature attribution (Pillars 5 & 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedCandidate {
    pub spec: CandidateSpec,
    pub features: [i32; NUM_FEATURES],
    /// Exact `i64` score in `score_unit` (`BasisPoints` or `LogOddsMilli`).
    pub score: i64,
    pub score_unit: ScoreUnit,
    /// Exact additive attribution terms summing identically to `score` (including `"rounding"`
    /// whenever sum-then-divide differs from the sum of truncated per-feature terms).
    pub terms: Vec<(&'static str, i64)>,
}

impl RankedCandidate {
    /// Format score with its explicit unit (`bps` ONLY for `BasisPoints`, `log-odds` for `LogOddsMilli`).
    pub fn format_score(&self) -> String {
        format!("{:+} {}", self.score, self.score_unit.label())
    }

    /// Compact Pillar 5 label for `decision_trace` (candidate spec + score unit + top terms).
    pub fn format_trace_label(&self) -> String {
        let mut sorted = self.terms.clone();
        sorted.sort_by(|a, b| {
            b.1.unsigned_abs()
                .cmp(&a.1.unsigned_abs())
                .then_with(|| a.0.cmp(b.0))
        });
        let top: Vec<String> = sorted
            .into_iter()
            .take(4)
            .map(|(k, v)| format!("{k}={v:+}"))
            .collect();
        if top.is_empty() {
            format!("{:?} ({})", self.spec, self.format_score())
        } else {
            format!(
                "{:?} ({}; {})",
                self.spec,
                self.format_score(),
                top.join(", ")
            )
        }
    }

    /// Convert to serializable [`OperationAttribution`] stored on a committed [`Operation`].
    pub fn to_attribution(&self) -> OperationAttribution {
        OperationAttribution {
            score: self.score,
            score_unit: self.score_unit,
            terms: self
                .terms
                .iter()
                .map(|(k, v)| ((*k).to_string(), *v))
                .collect(),
        }
    }
}

fn parse_exact_i64(val: &Value, label: &str) -> Result<i64, String> {
    val.as_i64()
        .ok_or_else(|| format!("{label} must be an exact integer (got {val})"))
}

fn parse_exact_i32(val: &Value, label: &str) -> Result<i32, String> {
    let v = parse_exact_i64(val, label)?;
    i32::try_from(v).map_err(|_| format!("{label} overflows i32: {v}"))
}

fn parse_score_unit(val: &Value) -> Result<ScoreUnit, String> {
    let s = val
        .as_str()
        .ok_or_else(|| format!("score_unit must be a string (got {val})"))?;
    ScoreUnit::from_json_str(s)
}

fn validate_feat_scale(val: &Value) -> Result<(), String> {
    let scale = parse_exact_i64(val, "feat_scale")?;
    if scale != FEAT_SCALE {
        return Err(format!(
            "unsupported feat_scale {scale} (expected {FEAT_SCALE})"
        ));
    }
    Ok(())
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
    for key in obj.keys() {
        if key != "bias" && key != "weights" {
            return Err(format!("unknown key '{key}' in {family} weights object"));
        }
    }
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
    army::combat_value(u.strength, u.ranged, u.hp, u.level, u.handicap).max(1)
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
    val += crate::missions::held_points(view, city) * 250;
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

    // 2. Feasible Defend(threatened_city) candidates: own cities passing the cheap `PlayerView`
    //    `defend_has_viable_foes_view` filter (so `op_opportunity_bench` skips empty cities),
    //    while runtime `start_ranked_operation` additionally applies `Planner::defend_survives_review`
    //    to veto unreachable/pivot-ineligible cities without committing or burning cooldown.
    let mut defend_ranked: Vec<(i32, CityId)> = Vec::new();
    for city in &own_cities {
        if !crate::defend_op::defend_has_viable_foes_view(
            view,
            city,
            crate::defend_op::DEFEND_RANKER_KEEP_RADIUS,
        ) {
            continue;
        }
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

/// Score one candidate in `weights.score_unit` using exact deterministic sum-then-divide
/// arithmetic (`bias + trunc_div(sum(w_i * f_i), 1000)`) matching `fit_op_ranker.py` and
/// `train_op_ranker_nn.py`, alongside exact `i64` additive per-feature terms.
///
/// Accumulates `w_i * f_i` in `i128` and returns exact `i64` score and terms with ZERO clamping,
/// so `terms.iter().map(|(_, v)| *v).sum::<i64>() == score` holds mathematically for every
/// valid `i32` bias, weight vector, and feature vector (Pillar 5).
pub fn score_candidate(
    kind: RankerOpFamily,
    features: &[i32; NUM_FEATURES],
    weights: &OpRankerWeights,
) -> (i64, Vec<(&'static str, i64)>) {
    if matches!(kind, RankerOpFamily::Continue) {
        let bias = i64::from(weights.continue_bias);
        return if bias != 0 {
            (bias, vec![("bias", bias)])
        } else {
            (0, Vec::new())
        };
    }
    let Some(fw) = weights.family_weights(kind) else {
        return (0, Vec::new());
    };
    if fw.is_zero() {
        return (0, Vec::new());
    }

    let mut acc = 0i128;
    let mut terms = Vec::new();
    let mut terms_sum = 0i64;
    if fw.bias != 0 {
        let bias = i64::from(fw.bias);
        terms.push(("bias", bias));
        terms_sum += bias;
    }

    let scale = i128::from(FEAT_SCALE);
    for ((&name, &f), &w) in FEATURE_NAMES
        .iter()
        .zip(features.iter())
        .zip(fw.weights.iter())
    {
        let prod = i128::from(w) * i128::from(f);
        acc += prod;
        let term = (prod / scale) as i64;
        if term != 0 {
            terms.push((name, term));
            terms_sum += term;
        }
    }

    let total = i64::from(fw.bias) + (acc / scale) as i64;
    let rem = total - terms_sum;
    if rem != 0 {
        terms.push(("rounding", rem));
    }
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
            let (score, terms) = score_candidate(cand.spec.family(), &cand.features, weights);
            RankedCandidate {
                spec: cand.spec,
                features: cand.features,
                score,
                score_unit: weights.score_unit,
                terms,
            }
        })
        .collect()
}

/// Select an opt-in committed [`Operation`] from `view` using `weights` and `min_margin`
/// (in `weights.score_unit` units).
///
/// Uses the exact same candidate enumerator and feature extractor as `op_opportunity_bench`
/// (zero feature/enumerator skew), with recurring runtime cooldown (`DEFAULT_OP_COOLDOWN`).
/// Returns `None` (keep incumbent `Continue`) when:
/// - `weights.is_zero()`,
/// - an operation is already running in `memory`,
/// - a previous operation ended within `cooldown_turns`, or
/// - no non-`Continue` candidate strictly beats `Continue` (`score > 0`) by at least
///   `min_margin` (ties prefer incumbent `Continue`, matching `fit_op_ranker.py`).
pub fn choose_ranked_operation(
    view: &PlayerView,
    memory: &CampaignMemory,
    params: &DecisionParams,
    weights: &OpRankerWeights,
    min_margin: i64,
) -> Option<Operation> {
    choose_ranked_operation_with_config(
        view,
        memory,
        params,
        &OpRankerConfig::new(*weights, min_margin),
    )
}

/// Configurable variant of [`choose_ranked_operation`] accepting an [`OpRankerConfig`].
pub fn choose_ranked_operation_with_config(
    view: &PlayerView,
    memory: &CampaignMemory,
    params: &DecisionParams,
    config: &OpRankerConfig,
) -> Option<Operation> {
    choose_ranked_operation_detailed(view, memory, params, config, |_| None)
        .0
        .map(|(_, op)| op)
}

/// Evaluate candidates and optionally materialize the winning [`Operation`] (with Pillar 5
/// attribution attached), returning both the chosen `(CandidateSpec, Operation)` and the full
/// ranked candidate list for `decision_trace`.
///
/// `veto_reason` vetoes any candidate that would immediately abort in `review_operation` (such as
/// `Expand` when `home_endangered`, or `Defend` when `!defend_survives_review`) so the planner
/// picks the next-best legal candidate without committing-then-aborting or burning `cooldown_turns`.
pub(crate) fn choose_ranked_operation_detailed<F>(
    view: &PlayerView,
    memory: &CampaignMemory,
    _params: &DecisionParams,
    config: &OpRankerConfig,
    mut veto_reason: F,
) -> (Option<(CandidateSpec, Operation)>, Vec<RankedCandidate>)
where
    F: FnMut(&CandidateSpec) -> Option<&'static str>,
{
    if config.weights.is_zero() {
        return (None, Vec::new());
    }
    if let Some(op) = &memory.operation {
        if op.running() {
            return (None, Vec::new());
        }
        if op
            .log
            .end_turn
            .is_some_and(|t| view.turn < t.saturating_add(config.cooldown_turns))
        {
            return (None, Vec::new());
        }
    }

    let ranked = rank_candidates(view, config.enum_cfg, &config.weights);
    let continue_score = i64::from(config.weights.continue_bias);
    let mut best_idx = 0usize;
    let mut best_score = continue_score;

    for (idx, cand) in ranked.iter().enumerate() {
        if matches!(cand.spec, CandidateSpec::Continue) {
            continue;
        }
        if veto_reason(&cand.spec).is_some() {
            continue;
        }
        if cand.score > best_score {
            best_score = cand.score;
            best_idx = idx;
        }
    }

    let advantage = i128::from(best_score) - i128::from(continue_score);
    if best_idx == 0 || advantage <= 0 || advantage < i128::from(config.min_margin) {
        return (None, ranked);
    }

    let winner = &ranked[best_idx];
    let chosen = winner
        .spec
        .to_operation(view.turn, config.op_turns, config.enum_cfg.strike_radius)
        .map(|mut op| {
            op.ranker_attribution = Some(winner.to_attribution());
            (winner.spec.clone(), op)
        });
    (chosen, ranked)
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
            player.difficulty = AiDifficulty::Normal;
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
                let base = ScriptedBrain::with_difficulty(p.faction, s, p.id, AiDifficulty::Normal);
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
    fn shared_cross_language_golden_vectors() {
        // Shared cross-language golden vectors matching Python:
        // - `tools/sim/test_fit_op_ranker.py::test_shared_cross_language_golden_vectors`
        // - `tools/sim/test_train_op_ranker_nn.py::test_shared_cross_language_golden_vectors`
        // Verifies exact i64 sum-then-divide truncation toward zero AND Pillar 5 additive sum
        // invariant (`terms.iter().map(|(_, v)| i64::from(*v)).sum::<i64>() == i64::from(score)`).
        let check_sum = |score: i64, terms: &[(&'static str, i64)]| {
            let sum: i64 = terms.iter().map(|(_, v)| *v).sum();
            assert_eq!(sum, score, "terms {terms:?} must sum to {score}");
        };

        // 1. Opus edge case 1: ten 999s with +1 -> +9, terms = [("rounding", 9)].
        let mut f1 = [0i32; NUM_FEATURES];
        let mut w1 = [0i32; NUM_FEATURES];
        for i in 0..10 {
            f1[i] = 999;
            w1[i] = 1;
        }
        let weights1 = OpRankerWeights::from_shared_weights(w1);
        let (s1, t1) = score_candidate(RankerOpFamily::Strike, &f1, &weights1);
        assert_eq!(s1, 9);
        assert_eq!(t1, vec![("rounding", 9)]);
        check_sum(s1, &t1);

        // 2. Opus edge case 2: ten 999s with -1 -> -9, terms = [("rounding", -9)].
        let mut w2 = [0i32; NUM_FEATURES];
        for slot in w2.iter_mut().take(10) {
            *slot = -1;
        }
        let weights2 = OpRankerWeights::from_shared_weights(w2);
        let (s2, t2) = score_candidate(RankerOpFamily::Strike, &f1, &weights2);
        assert_eq!(s2, -9);
        assert_eq!(t2, vec![("rounding", -9)]);
        check_sum(s2, &t2);

        // 3. Opus edge case 3: Expand [1000, 1999, 501] with [-2, 1, 2] -> +1 with ("rounding", 1).
        let mut f3 = [0i32; NUM_FEATURES];
        let mut w3 = [0i32; NUM_FEATURES];
        f3[2] = 1000;
        f3[20] = 1999;
        f3[21] = 501;
        w3[2] = -2;
        w3[20] = 1;
        w3[21] = 2;
        let weights3 = OpRankerWeights::from_shared_weights(w3);
        let (s3, t3) = score_candidate(RankerOpFamily::Expand, &f3, &weights3);
        assert_eq!(s3, 1);
        assert_eq!(
            t3,
            vec![
                ("f_op_is_expand", -2),
                ("f_expand_cities_gap", 1),
                ("f_expand_home_threat", 1),
                ("rounding", 1),
            ]
        );
        check_sum(s3, &t3);

        // 4. Negative truncation toward zero + explicit bias: -17 + (-3750 / 1000) = -20.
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
        assert_eq!(def_score, -20);
        assert_eq!(def_terms, vec![("bias", -17), ("f_op_is_defend", -3)]);
        check_sum(def_score, &def_terms);

        // 5. Full 23-feature mixed-sign Strike vector -> 353755 / 1000 = 353, rounding = -1.
        let features: [i32; NUM_FEATURES] = [
            1000, 0, 0, 1000, 1375, 400, 500, -333, 1250, 250, 760, 420, 1000, 650, 600, 1000, 500,
            0, 0, 0, 0, 0, 0,
        ];
        let shared_w: [i32; NUM_FEATURES] = [
            120, -45, 30, -80, 215, -175, -90, 140, 55, -110, 85, -130, 95, -60, 75, 40, -25, 110,
            -65, 90, -50, -70, 35,
        ];
        let weights = OpRankerWeights::from_shared_weights(shared_w);
        let (score, terms) = score_candidate(RankerOpFamily::Strike, &features, &weights);
        assert_eq!(score, 353);
        assert_eq!(terms.last().copied(), Some(("rounding", -1)));
        check_sum(score, &terms);
        for (&name, (&f, &w)) in FEATURE_NAMES
            .iter()
            .zip(features.iter().zip(shared_w.iter()))
        {
            let expected_term = i64::from(w) * i64::from(f) / 1000;
            let got = terms.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
            if expected_term == 0 {
                assert_eq!(got, None, "unexpected zero term for {name}");
            } else {
                assert_eq!(got, Some(expected_term), "term mismatch for {name}");
            }
        }

        // 6. i64 accumulator prevents i32 overflow on large weights * features.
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
        let (big_score, big_terms) =
            score_candidate(RankerOpFamily::Expand, &exp_feats, &big_weights);
        assert_eq!(big_score, 4_000_025);
        assert_eq!(
            big_terms,
            vec![
                ("bias", 25),
                ("f_op_is_expand", 2_000_000),
                ("f_expand_cities_gap", 2_000_000),
            ]
        );
        check_sum(big_score, &big_terms);

        // 7. Exact i64 boundary vector (turn-200 Expand with i32::MAX bias and weights):
        // 2_147_483_647 + (2_147_483_647 * 1000 + 2_147_483_647 * 1000) / 1000 = 6_442_450_941.
        // Verifies zero clamping mismatch and exact Python parity + no false ties above i32::MAX.
        let mut boundary_w = OpRankerWeights::ZERO;
        boundary_w.expand = OpFamilyWeights::new(i32::MAX, {
            let mut w = [0; NUM_FEATURES];
            w[2] = i32::MAX;
            w[22] = i32::MAX;
            w
        });
        let mut boundary_f = [0i32; NUM_FEATURES];
        boundary_f[2] = 1000;
        boundary_f[22] = 1000;
        let (b_score, b_terms) = score_candidate(RankerOpFamily::Expand, &boundary_f, &boundary_w);
        assert_eq!(b_score, 6_442_450_941);
        assert_eq!(
            b_terms,
            vec![
                ("bias", 2_147_483_647),
                ("f_op_is_expand", 2_147_483_647),
                ("f_expand_turn_phase", 2_147_483_647),
            ]
        );
        check_sum(b_score, &b_terms);

        // Distinct scores above i32::MAX remain strictly ordered (never collapsed to i32::MAX).
        let mut lower_boundary_f = boundary_f;
        lower_boundary_f[22] = 500;
        let (lower_b_score, lower_b_terms) =
            score_candidate(RankerOpFamily::Expand, &lower_boundary_f, &boundary_w);
        assert_eq!(lower_b_score, 5_368_709_117);
        assert!(b_score > lower_b_score);
        check_sum(lower_b_score, &lower_b_terms);

        // Extreme i128 accumulation with all 23 features at i32::MAX * 999 preserves exact sum invariant.
        let extreme_w = OpRankerWeights::from_shared_weights_with_bias_and_unit(
            i32::MAX,
            [i32::MAX; NUM_FEATURES],
            ScoreUnit::BasisPoints,
        );
        let (ext_score, ext_terms) =
            score_candidate(RankerOpFamily::Strike, &[999; NUM_FEATURES], &extreme_w);
        check_sum(ext_score, &ext_terms);

        // Continue baseline always scores 0 with empty terms regardless of weights.
        let (cont_score, cont_terms) =
            score_candidate(RankerOpFamily::Continue, &features, &weights);
        assert_eq!(cont_score, 0);
        assert!(cont_terms.is_empty());
    }

    #[test]
    fn json_loader_parses_all_three_formats_validates_schema_and_score_unit() {
        let mut w_vec = [0i32; NUM_FEATURES];
        for (i, slot) in w_vec.iter_mut().enumerate() {
            *slot = (i as i32 - 11) * 17;
        }
        let names_json = serde_json::to_string(&FEATURE_NAMES).unwrap();
        let weights_json = serde_json::to_string(&w_vec).unwrap();

        // 1. `train_op_ranker_nn.py` readable export format -> infers BasisPoints and honors
        // optional top-level `bias` identically to `train_op_ranker_nn.py::eval_readable_i64`.
        let readable_json = format!(
            r#"{{"mode":"distilled_from_neural","feat_scale":1000,"score_scale":10000,"feature_names":{names_json},"weights":{weights_json}}}"#
        );
        let parsed_readable = OpRankerWeights::from_json(&readable_json).unwrap();
        assert_eq!(parsed_readable.score_unit, ScoreUnit::BasisPoints);
        assert_eq!(
            parsed_readable,
            OpRankerWeights::from_shared_weights_with_unit(w_vec, ScoreUnit::BasisPoints)
        );

        let readable_with_bias = format!(
            r#"{{"mode":"distilled_from_neural","feat_scale":1000,"bias":-17,"feature_names":{names_json},"weights":{weights_json}}}"#
        );
        let parsed_with_bias = OpRankerWeights::from_json(&readable_with_bias).unwrap();
        assert_eq!(
            parsed_with_bias,
            OpRankerWeights::from_shared_weights_with_bias_and_unit(
                -17,
                w_vec,
                ScoreUnit::BasisPoints
            )
        );
        assert_eq!(parsed_with_bias.continue_bias, -17);
        assert_eq!(parsed_with_bias.strike.bias, -17);
        assert_eq!(parsed_with_bias.defend.bias, -17);
        assert_eq!(parsed_with_bias.expand.bias, -17);
        let rt_bias_json = serde_json::to_string(&parsed_with_bias).unwrap();
        assert_eq!(
            OpRankerWeights::from_json(&rt_bias_json).unwrap(),
            parsed_with_bias
        );

        // Boundary top-level `bias = i32::MAX` parses cleanly and reproduces exact 6_442_450_941.
        let mut bw = [0i32; NUM_FEATURES];
        bw[2] = i32::MAX;
        bw[22] = i32::MAX;
        let boundary_readable = format!(
            r#"{{"feat_scale":1000,"bias":2147483647,"feature_names":{names_json},"weights":{}}}"#,
            serde_json::to_string(&bw).unwrap()
        );
        let parsed_boundary = OpRankerWeights::from_json(&boundary_readable).unwrap();
        let mut bf = [0i32; NUM_FEATURES];
        bf[2] = 1000;
        bf[22] = 1000;
        let (bs, bt) = score_candidate(RankerOpFamily::Expand, &bf, &parsed_boundary);
        assert_eq!(bs, 6_442_450_941);
        assert_eq!(bt.iter().map(|(_, v)| *v).sum::<i64>(), 6_442_450_941);

        // Invalid non-integer or out-of-i32 top-level `bias` -> rejected loudly.
        let bad_bias_float = format!(
            r#"{{"feat_scale":1000,"bias":1.5,"feature_names":{names_json},"weights":{weights_json}}}"#
        );
        assert!(OpRankerWeights::from_json(&bad_bias_float).is_err());
        let bad_bias_overflow = format!(
            r#"{{"feat_scale":1000,"bias":2147483648,"feature_names":{names_json},"weights":{weights_json}}}"#
        );
        assert!(OpRankerWeights::from_json(&bad_bias_overflow).is_err());

        // 2. `fit_op_ranker.py --json-out` full report format -> infers LogOddsMilli,
        // honors optional `bias` / `full_fit.bias`, and rejects ambiguous duplicate bias.
        let report_json = format!(
            r#"{{"n_windows":42,"feat_scale":1000,"feature_names":{names_json},"full_fit":{{"weights_i32":{weights_json}}}}}"#
        );
        let parsed_report = OpRankerWeights::from_json(&report_json).unwrap();
        assert_eq!(parsed_report.score_unit, ScoreUnit::LogOddsMilli);
        assert_eq!(
            parsed_report,
            OpRankerWeights::from_shared_weights_with_unit(w_vec, ScoreUnit::LogOddsMilli)
        );
        let report_with_bias = format!(
            r#"{{"n_windows":42,"feat_scale":1000,"feature_names":{names_json},"full_fit":{{"bias":12,"weights_i32":{weights_json}}}}}"#
        );
        assert_eq!(
            OpRankerWeights::from_json(&report_with_bias).unwrap(),
            OpRankerWeights::from_shared_weights_with_bias_and_unit(
                12,
                w_vec,
                ScoreUnit::LogOddsMilli
            )
        );
        let report_dup_bias = format!(
            r#"{{"n_windows":42,"feat_scale":1000,"bias":5,"feature_names":{names_json},"full_fit":{{"bias":12,"weights_i32":{weights_json}}}}}"#
        );
        assert!(OpRankerWeights::from_json(&report_dup_bias).is_err());
        // `new_bps` must refuse LogOddsMilli weights to prevent silent bps/log-odds confusion.
        assert!(OpRankerConfig::new_bps(parsed_report, 50).is_err());
        assert!(OpRankerConfig::new_bps(parsed_readable, 50).is_ok());

        // Display labels emit "bps" ONLY for BasisPoints, and "log-odds" for LogOddsMilli.
        assert_eq!(ScoreUnit::BasisPoints.label(), "bps");
        assert_eq!(ScoreUnit::LogOddsMilli.label(), "log-odds");
        let rc_bps = RankedCandidate {
            spec: CandidateSpec::Expand,
            features: [0; NUM_FEATURES],
            score: 120,
            score_unit: ScoreUnit::BasisPoints,
            terms: vec![("bias", 120)],
        };
        let rc_lo = RankedCandidate {
            score_unit: ScoreUnit::LogOddsMilli,
            ..rc_bps.clone()
        };
        assert_eq!(rc_bps.format_score(), "+120 bps");
        assert_eq!(rc_lo.format_score(), "+120 log-odds");
        assert!(!rc_lo.format_trace_label().contains("bps"));
        assert!(rc_lo.format_trace_label().contains("log-odds"));

        // 3. Structured per-family format requires explicit score_unit and round-trips serde.
        let family_json = format!(
            r#"{{"score_unit":"bps","feature_names":{names_json},"feat_scale":1000,"strike":{{"bias":35,"weights":{weights_json}}},"defend":{{"bias":-12,"weights":{weights_json}}},"expand":{{"bias":5,"weights":{weights_json}}}}}"#
        );
        let parsed_family = OpRankerWeights::from_json(&family_json).unwrap();
        assert_eq!(parsed_family.score_unit, ScoreUnit::BasisPoints);
        assert_eq!(parsed_family.strike.bias, 35);
        assert_eq!(parsed_family.defend.bias, -12);
        assert_eq!(parsed_family.expand.bias, 5);
        assert_eq!(parsed_family.strike.weights, w_vec);
        let rt_json = serde_json::to_string(&parsed_family).unwrap();
        assert_eq!(OpRankerWeights::from_json(&rt_json).unwrap(), parsed_family);

        // Missing explicit score_unit on per-family JSON -> rejected.
        let missing_unit_family = format!(
            r#"{{"feature_names":{names_json},"feat_scale":1000,"strike":{{"bias":10,"weights":{weights_json}}}}}"#
        );
        assert!(OpRankerWeights::from_json(&missing_unit_family).is_err());

        // Conflicting score_unit ("bps") on fit_op_ranker report JSON -> rejected.
        let bad_report_unit = format!(
            r#"{{"score_unit":"bps","feat_scale":1000,"feature_names":{names_json},"full_fit":{{"weights_i32":{weights_json}}}}}"#
        );
        assert!(OpRankerWeights::from_json(&bad_report_unit).is_err());

        // Missing `feature_names` or `feat_scale` on BOTH tool formats -> rejected.
        let readable_missing_names = format!(r#"{{"feat_scale":1000,"weights":{weights_json}}}"#);
        assert!(OpRankerWeights::from_json(&readable_missing_names).is_err());
        let readable_missing_scale =
            format!(r#"{{"feature_names":{names_json},"weights":{weights_json}}}"#);
        assert!(OpRankerWeights::from_json(&readable_missing_scale).is_err());
        let report_missing_names =
            format!(r#"{{"feat_scale":1000,"full_fit":{{"weights_i32":{weights_json}}}}}"#);
        assert!(OpRankerWeights::from_json(&report_missing_names).is_err());
        let report_missing_scale = format!(
            r#"{{"feature_names":{names_json},"full_fit":{{"weights_i32":{weights_json}}}}}"#
        );
        assert!(OpRankerWeights::from_json(&report_missing_scale).is_err());

        // Unknown / misspelled family keys -> rejected (never silently ignored).
        let typo_family_json = format!(
            r#"{{"score_unit":"bps","strike":{{"bias":10,"weights":{weights_json}}},"defnd":{{"bias":5,"weights":{weights_json}}}}}"#
        );
        assert!(OpRankerWeights::from_json(&typo_family_json).is_err());
        let typo_inner_key_json = format!(
            r#"{{"score_unit":"bps","strike":{{"bias":10,"weigths":{weights_json},"weights":{weights_json}}}}}"#
        );
        assert!(OpRankerWeights::from_json(&typo_inner_key_json).is_err());

        // Schema violations must fail loudly.
        let mut bad_names = FEATURE_NAMES;
        bad_names.swap(0, 1);
        let bad_names_json = format!(
            r#"{{"feat_scale":1000,"feature_names":{},"weights":{weights_json}}}"#,
            serde_json::to_string(&bad_names).unwrap()
        );
        assert!(OpRankerWeights::from_json(&bad_names_json).is_err());

        let bad_scale_json = format!(
            r#"{{"feat_scale":100,"feature_names":{names_json},"weights":{weights_json}}}"#
        );
        assert!(OpRankerWeights::from_json(&bad_scale_json).is_err());

        let bad_len_json =
            format!(r#"{{"feat_scale":1000,"feature_names":{names_json},"weights":[1,2,3]}}"#);
        assert!(OpRankerWeights::from_json(&bad_len_json).is_err());

        let float_weight_json = format!(
            r#"{{"feat_scale":1000,"feature_names":{names_json},"weights":[1.5,{}]}}"#,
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
    fn determinism_margin_tie_breaking_and_cooldown() {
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
        assert_eq!(ranked_1[0].score, 0);
        assert!(ranked_1[0].terms.is_empty());

        let op_1 = choose_ranked_operation(&view, &mem, &params, &weights, 0);
        let op_2 = choose_ranked_operation(&view, &mem, &params, &weights, 0);
        assert_eq!(op_1, op_2);
        assert!(
            op_1.is_some(),
            "expected positive-scoring operation to be selected"
        );

        // Margin above every candidate's score returns None (incumbent Continue wins).
        let max_score = ranked_1.iter().map(|c| c.score).max().unwrap_or(0);
        assert_eq!(
            choose_ranked_operation(&view, &mem, &params, &weights, max_score + 1),
            None
        );

        // Already-running operation blocks starting another one.
        let busy_mem = CampaignMemory {
            operation: op_1.clone(),
            ..Default::default()
        };
        assert_eq!(
            choose_ranked_operation(&view, &busy_mem, &params, &weights, 0),
            None
        );

        // Cooldown blocks immediate re-triggering after any finished/aborted op (e.g., RosterLost,
        // DeclarationBlocked, Expired, PlanEnded) for `DEFAULT_OP_COOLDOWN` (5) turns.
        for outcome in [
            crate::operation::OperationOutcome::RosterLost,
            crate::operation::OperationOutcome::DeclarationBlocked,
            crate::operation::OperationOutcome::Expired,
            crate::operation::OperationOutcome::PlanEnded,
        ] {
            let mut ended = op_1.clone().unwrap();
            ended.outcome = outcome;
            ended.log.end_turn = Some(view.turn.saturating_sub(DEFAULT_OP_COOLDOWN - 1));
            let cooling_mem = CampaignMemory {
                operation: Some(ended.clone()),
                ..Default::default()
            };
            assert_eq!(
                choose_ranked_operation(&view, &cooling_mem, &params, &weights, 0),
                None,
                "cooldown must block re-triggering after {outcome:?}"
            );

            // Once `turn >= end_turn + DEFAULT_OP_COOLDOWN`, a new ranked op may start again.
            ended.log.end_turn = Some(view.turn.saturating_sub(DEFAULT_OP_COOLDOWN));
            let ready_mem = CampaignMemory {
                operation: Some(ended),
                ..Default::default()
            };
            assert!(
                choose_ranked_operation(&view, &ready_mem, &params, &weights, 0).is_some(),
                "ranker must resume after cooldown elapses following {outcome:?}"
            );
        }
    }

    #[test]
    fn expand_operation_aborts_immediately_when_home_endangered() {
        let mut state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let enemy = state
            .players
            .iter()
            .find(|p| p.alive && !state.same_team(pid, p.id))
            .map(|p| p.id)
            .expect("alive enemy");
        let own_team = state.team_of(pid);
        let enemy_team = state.team_of(enemy);
        for rel in &mut state.diplomacy.as_mut().expect("diplomacy").relations {
            if rel.between(own_team, enemy_team) {
                rel.state = legatum_core::diplomacy::RelationState::War;
            }
        }
        // Place hostile army directly adjacent to a damaged capital so `endangered()` is true.
        let cap_id = state.cities_of(pid).next().expect("own city").id;
        let cap_pos = state.cities.get(&cap_id).expect("cap").pos;
        state.cities.get_mut(&cap_id).expect("cap").hp = 80;
        let mut spawned = 0usize;
        for h in cap_pos.neighbors() {
            if state
                .map
                .get(h)
                .is_some_and(|t| t.terrain.is_land() && !matches!(t.terrain, Terrain::Mountains))
                && !state.units.values().any(|u| u.pos == h)
                && !state.cities.values().any(|c| c.pos == h)
            {
                spawn_unit(&mut state, enemy, UnitKind::Spearman, h);
                spawned += 1;
                if spawned >= 4 {
                    break;
                }
            }
        }
        assert!(spawned >= 2, "expected hostile siege force next to capital");

        let view = player_view(&state, pid);
        let mut weights = OpRankerWeights::ZERO;
        weights.expand = OpFamilyWeights::new(400, [0; NUM_FEATURES]);

        // (a) Pre-seeded running Expand still aborts immediately in review_operation when endangered.
        let mut preseeded = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 0);
        preseeded.set_operation(Operation::new(
            OperationKind::Pin {
                plan: PlanKind::Economy,
            },
            view.turn.saturating_sub(2),
            DEFAULT_OP_TURNS,
            DEFAULT_STRIKE_RADIUS,
        ));
        let _ = preseeded.orders(&view);
        let op = preseeded
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("operation record preserved");
        assert_eq!(op.outcome, crate::operation::OperationOutcome::PlanEnded);
        assert_eq!(op.log.end_turn, Some(view.turn));

        // (b) Fresh brain starting with NO running operation + positive Expand bias through full
        // traced order path (`order_diagnosis`): Expand is vetoed during candidate selection
        // (`outcome = "refused"`, `gate = "home_endangered"`), NOT reported `"executed"`,
        // Continue wins at 0, and NO operation / 5-turn cooldown is burned.
        let mut fresh = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 0);
        let (_, trace) = fresh.order_diagnosis(&view);
        assert_eq!(
            fresh.opponent_memory().and_then(|m| m.campaigns.operation),
            None,
            "vetoed Expand must NOT commit-then-abort or burn the 5-turn cooldown"
        );
        let op_rows: Vec<_> = trace
            .decisions
            .iter()
            .filter(|d| d.domain == "op_ranker")
            .collect();
        let expand_row = op_rows
            .iter()
            .find(|d| d.option.starts_with("Expand"))
            .expect("Expand row present in trace");
        assert_eq!(expand_row.outcome, "refused");
        assert_eq!(expand_row.gate.as_deref(), Some("home_endangered"));
        assert_eq!(expand_row.score, Some(400));
        assert_eq!(expand_row.winner_score, Some(0));
        let continue_row = op_rows
            .iter()
            .find(|d| d.option.starts_with("Continue"))
            .expect("Continue row present in trace");
        assert_eq!(continue_row.outcome, "executed");
        assert_eq!(continue_row.score, Some(0));
        assert_eq!(continue_row.winner_score, Some(0));

        // (c) When Defend also scores positively under home danger, Expand is vetoed and Defend
        // (next-best legal candidate) is selected and executed cleanly.
        let mut with_defend = weights;
        with_defend.defend = OpFamilyWeights::new(150, [0; NUM_FEATURES]);
        let mut fresh_def = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(with_defend, 0);
        let (_, def_trace) = fresh_def.order_diagnosis(&view);
        let chosen_op = fresh_def
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("Defend should be committed when Expand is vetoed");
        assert!(matches!(
            chosen_op.kind,
            OperationKind::Defend { reserve: 0, .. }
        ));
        assert!(chosen_op.running());
        assert_eq!(chosen_op.radius, crate::defend_op::DEFEND_AUTO_RADIUS);
        let def_rows: Vec<_> = def_trace
            .decisions
            .iter()
            .filter(|d| d.domain == "op_ranker")
            .collect();
        let def_expand = def_rows
            .iter()
            .find(|d| d.option.starts_with("Expand"))
            .expect("Expand row");
        assert_eq!(def_expand.outcome, "refused");
        assert_eq!(def_expand.gate.as_deref(), Some("home_endangered"));
        let def_winner = def_rows
            .iter()
            .find(|d| d.option.starts_with("Defend"))
            .expect("Defend row");
        assert_eq!(def_winner.outcome, "executed");
        assert_eq!(def_winner.score, Some(150));
        assert_eq!(def_winner.winner_score, Some(150));
    }

    #[test]
    fn aborted_operation_in_review_never_reconciles_as_executed() {
        let state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let view = player_view(&state, pid);
        let mut weights = OpRankerWeights::ZERO;
        weights.expand = OpFamilyWeights::new(250, [0; NUM_FEATURES]);

        // End-to-end traced path: op_turns = 0 causes `review_operation` to immediately end the
        // newly committed Expand with `Expired`. `decision_trace::reconcile` must report `aborted`,
        // NEVER `executed`.
        let mut cfg = OpRankerConfig::new(weights, 0);
        cfg.op_turns = 0;
        let mut brain = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker_config(cfg);
        let (_, trace) = brain.order_diagnosis(&view);
        let op = brain
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("ended operation preserved");
        assert_eq!(op.outcome, crate::operation::OperationOutcome::Expired);
        let expand_row = trace
            .decisions
            .iter()
            .find(|d| d.domain == "op_ranker" && d.option.starts_with("Expand"))
            .expect("Expand row in trace");
        assert_eq!(expand_row.outcome, "aborted");
        assert!(
            expand_row
                .displaced_by
                .as_deref()
                .is_some_and(|s| s.contains("Expired")),
            "expected Expired reason in displaced_by: {expand_row:?}"
        );

        // Direct `reconcile` unit check: a selected op_ranker row whose operation ended with
        // `PlanEnded` during review must reconcile to `aborted`, never `executed`.
        let mut row = crate::DecisionOption::new("op_ranker", "Expand (+250 bps)", "selected");
        row.selected_op = Some(OperationKind::Pin {
            plan: PlanKind::Economy,
        });
        let mut ended_op = Operation::new(
            OperationKind::Pin {
                plan: PlanKind::Economy,
            },
            view.turn,
            DEFAULT_OP_TURNS,
            DEFAULT_STRIKE_RADIUS,
        );
        ended_op.outcome = crate::operation::OperationOutcome::PlanEnded;
        ended_op.log.end_turn = Some(view.turn);
        let mut rows = vec![row];
        crate::decision_trace::reconcile(
            &mut rows,
            &view,
            &[],
            &[],
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &crate::decision_trace::PlanResolution::default(),
            Some(&ended_op),
        );
        assert_eq!(rows[0].outcome, "aborted");
        assert!(
            rows[0]
                .displaced_by
                .as_deref()
                .is_some_and(|s| s.contains("PlanEnded")),
            "expected PlanEnded reason in displaced_by: {:?}",
            rows[0]
        );
    }

    #[test]
    fn below_margin_selects_continue_and_records_threshold_in_trace() {
        let state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let view = player_view(&state, pid);
        let mut weights = OpRankerWeights::ZERO;
        weights.expand = OpFamilyWeights::new(5, [0; NUM_FEATURES]);

        // Candidate scores +5 bps, strictly below min_margin = 10 bps -> Continue wins at 0.
        let mut brain = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 10);
        let (_, trace) = brain.order_diagnosis(&view);
        assert_eq!(
            brain.opponent_memory().and_then(|m| m.campaigns.operation),
            None,
            "below-margin candidate must not commit an operation"
        );
        let op_rows: Vec<_> = trace
            .decisions
            .iter()
            .filter(|d| d.domain == "op_ranker")
            .collect();
        let continue_row = op_rows
            .iter()
            .find(|d| d.option.starts_with("Continue"))
            .expect("Continue row present");
        assert_eq!(continue_row.outcome, "executed");
        assert_eq!(continue_row.score, Some(0));
        assert_eq!(continue_row.winner_score, Some(0));
        assert_eq!(continue_row.runner_up_score, Some(5));

        let expand_row = op_rows
            .iter()
            .find(|d| d.option.starts_with("Expand"))
            .expect("Expand row present");
        assert_eq!(expand_row.outcome, "refused");
        assert_eq!(expand_row.score, Some(5));
        assert_eq!(
            expand_row.winner_score,
            Some(0),
            "trace must NOT call rejected +5 candidate the winner: {expand_row:?}"
        );
        assert!(
            expand_row
                .gate
                .as_deref()
                .is_some_and(|g| g.starts_with("below_margin") && g.contains("10")),
            "expected below_margin threshold explanation in gate: {expand_row:?}"
        );
    }

    #[test]
    fn shared_bias_scores_continue_consistently_with_python_and_preserves_winner() {
        let state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let view = player_view(&state, pid);
        let names_json = serde_json::to_string(&FEATURE_NAMES).unwrap();

        // Case 1 (ChatGPT exact repro): safe position with Continue + Expand, min_margin = 0,
        // canonical readable JSON with bias = 10, w[2] = -5, all other weights 0.
        // Both Python (`eval_readable_i64` / `score_candidate_i32`) and Rust score
        // Continue = 10, Expand = 5, and BOTH pick Continue (never Expand).
        let mut w_neg = [0i32; NUM_FEATURES];
        w_neg[2] = -5;
        let json_neg = format!(
            r#"{{"feat_scale":1000,"bias":10,"feature_names":{names_json},"weights":{}}}"#,
            serde_json::to_string(&w_neg).unwrap()
        );
        let weights_neg = OpRankerWeights::from_json(&json_neg).unwrap();
        assert_eq!(weights_neg.continue_bias, 10);
        let (cont_s, cont_t) =
            score_candidate(RankerOpFamily::Continue, &[0; NUM_FEATURES], &weights_neg);
        assert_eq!(cont_s, 10);
        assert_eq!(cont_t, vec![("bias", 10)]);

        let ranked_neg = rank_candidates(&view, EnumConfig::default(), &weights_neg);
        assert_eq!(ranked_neg[0].spec, CandidateSpec::Continue);
        assert_eq!(ranked_neg[0].score, 10);
        let exp_neg = ranked_neg
            .iter()
            .find(|c| matches!(c.spec, CandidateSpec::Expand))
            .expect("Expand candidate");
        assert_eq!(exp_neg.score, 5);
        assert_eq!(exp_neg.terms, vec![("bias", 10), ("f_op_is_expand", -5)]);

        let mut brain_neg = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights_neg, 0);
        let (_, trace_neg) = brain_neg.order_diagnosis(&view);
        assert_eq!(
            brain_neg
                .opponent_memory()
                .and_then(|m| m.campaigns.operation),
            None,
            "shared bias=10 with w[2]=-5 must keep Continue (10 > 5), never commit Expand"
        );
        let cont_row = trace_neg
            .decisions
            .iter()
            .find(|d| d.domain == "op_ranker" && d.option.starts_with("Continue"))
            .expect("Continue trace row");
        assert_eq!(cont_row.outcome, "executed");
        assert_eq!(cont_row.score, Some(10));
        assert_eq!(cont_row.winner_score, Some(10));

        // Case 2: bias = 10, w[2] = +5, min_margin = 5 -> Expand (15) - Continue (10) = 5 >= 5 -> Expand wins.
        let mut w_pass = [0i32; NUM_FEATURES];
        w_pass[2] = 5;
        let json_pass = format!(
            r#"{{"feat_scale":1000,"bias":10,"feature_names":{names_json},"weights":{}}}"#,
            serde_json::to_string(&w_pass).unwrap()
        );
        let weights_pass = OpRankerWeights::from_json(&json_pass).unwrap();
        let mut brain_pass = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights_pass, 5);
        let (_, trace_pass) = brain_pass.order_diagnosis(&view);
        let op_pass = brain_pass
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("Expand (15) must beat Continue (10) at min_margin = 5");
        assert_eq!(
            op_pass.kind,
            OperationKind::Pin {
                plan: PlanKind::Economy
            }
        );
        assert_eq!(op_pass.ranker_attribution.as_ref().unwrap().score, 15);
        let exp_pass_row = trace_pass
            .decisions
            .iter()
            .find(|d| d.domain == "op_ranker" && d.option.starts_with("Expand"))
            .expect("Expand row");
        assert_eq!(exp_pass_row.outcome, "executed");
        assert_eq!(exp_pass_row.score, Some(15));
        assert_eq!(exp_pass_row.winner_score, Some(15));

        // Case 3: bias = 10, w[2] = +4, min_margin = 5 -> Expand (14) - Continue (10) = 4 < 5
        // -> below_margin, picks Continue with winner_score = Some(10).
        let mut w_below = [0i32; NUM_FEATURES];
        w_below[2] = 4;
        let json_below = format!(
            r#"{{"feat_scale":1000,"bias":10,"feature_names":{names_json},"weights":{}}}"#,
            serde_json::to_string(&w_below).unwrap()
        );
        let weights_below = OpRankerWeights::from_json(&json_below).unwrap();
        let mut brain_below = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights_below, 5);
        let (_, trace_below) = brain_below.order_diagnosis(&view);
        assert_eq!(
            brain_below
                .opponent_memory()
                .and_then(|m| m.campaigns.operation),
            None,
            "Expand (14) - Continue (10) = 4 < min_margin 5 must keep Continue"
        );
        let cont_below = trace_below
            .decisions
            .iter()
            .find(|d| d.domain == "op_ranker" && d.option.starts_with("Continue"))
            .expect("Continue row");
        assert_eq!(cont_below.outcome, "executed");
        assert_eq!(cont_below.score, Some(10));
        assert_eq!(cont_below.winner_score, Some(10));
        assert_eq!(cont_below.runner_up_score, Some(14));
        let exp_below = trace_below
            .decisions
            .iter()
            .find(|d| d.domain == "op_ranker" && d.option.starts_with("Expand"))
            .expect("Expand row");
        assert_eq!(exp_below.outcome, "refused");
        assert_eq!(exp_below.score, Some(14));
        assert_eq!(exp_below.winner_score, Some(10));
        assert!(
            exp_below
                .gate
                .as_deref()
                .is_some_and(|g| g.starts_with("below_margin") && g.contains("5")),
            "expected below_margin gate: {exp_below:?}"
        );
    }

    #[test]
    fn diagnostic_and_quote_copy_preserve_op_ranker_while_rollout_copy_drops_it() {
        let mut weights = OpRankerWeights::ZERO;
        weights.expand = OpFamilyWeights::new(250, [0; NUM_FEATURES]);
        let cfg = OpRankerConfig::new(weights, 50);

        let brain =
            ScriptedBrain::with_difficulty(Faction::Rome, 42, PlayerId(0), AiDifficulty::Normal)
                .with_search(SearchConfig::experimental_full())
                .with_op_ranker_config(cfg);

        // `rollout_copy` drops `op_ranker` to keep lookahead rollouts non-recursive.
        let rollout = brain.rollout_copy();
        assert_eq!(rollout.op_ranker, None);

        // `quote_copy` preserves `op_ranker` so diplomacy quotes match the live brain.
        let quote = brain.quote_copy();
        assert_eq!(quote.op_ranker, Some(cfg));

        // `production_diagnosis` runs via `diagnostic_copy` and must match live `orders()` identically.
        let state = advance_game(9001, 6, 15);
        let view = player_view(&state, PlayerId(0));
        let (diag_orders, _) = brain.production_diagnosis(&view);
        let mut live =
            ScriptedBrain::with_difficulty(Faction::Rome, 42, PlayerId(0), AiDifficulty::Normal)
                .with_search(SearchConfig::experimental_full())
                .with_op_ranker_config(cfg);
        let (live_orders, trace) = live.order_diagnosis(&view);
        assert_eq!(diag_orders, live_orders);
        // Verify decision_trace recorded `op_ranker` candidates cleanly.
        let op_rows: Vec<_> = trace
            .decisions
            .iter()
            .filter(|d| d.domain == "op_ranker")
            .collect();
        assert!(
            !op_rows.is_empty(),
            "expected op_ranker rows in decision_trace"
        );
        assert!(
            op_rows.iter().any(|d| d.outcome == "executed"),
            "selected op_ranker candidate must reconcile to executed: {op_rows:?}"
        );
    }

    #[test]
    fn zero_weight_and_default_normal_are_bit_identical() {
        let setup = test_setup(9001, 6);
        let run = |mode: u8| -> (u64, Vec<crate::OpponentMemory>) {
            let mut state = new_game(&setup);
            let mut brains: Vec<(PlayerId, Box<dyn Brain>)> = state
                .players
                .iter()
                .map(|p| {
                    let s = Rng::derive(setup.seed, &[purpose::AI, u64::from(p.id.0)]).next_u64();
                    let mut base =
                        ScriptedBrain::with_difficulty(p.faction, s, p.id, AiDifficulty::Normal);
                    let mut cfg = SearchConfig::experimental_full();
                    match mode {
                        0 => {} // Shipped Normal default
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
            "OpRankerWeights::ZERO drifted from shipped Normal"
        );
        assert_eq!(
            baseline,
            run(2),
            "SearchConfig `opr` with builtin ZERO weights drifted from shipped Normal"
        );
    }

    #[test]
    fn opt_in_nonzero_weights_commit_operation_with_pillar5_attribution() {
        let state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let view = player_view(&state, pid);
        let mut weights = OpRankerWeights::ZERO;
        let mut exp_w = [0i32; NUM_FEATURES];
        exp_w[2] = 200; // f_op_is_expand (1000) -> +200 bps
        weights.expand = OpFamilyWeights::new(50, exp_w);

        let mut brain = SearchBrain::new(
            ScriptedBrain::with_difficulty(
                state.player(pid).faction,
                42,
                pid,
                AiDifficulty::Normal,
            )
            .with_op_ranker(weights, 100),
            SearchConfig::experimental_full(),
        );
        let _ = brain.orders(&view);
        let mem = brain.opponent_memory().expect("opponent memory");
        let op = mem
            .campaigns
            .operation
            .expect("opt-in op_ranker should commit Expand operation");
        assert_eq!(
            op.kind,
            OperationKind::Pin {
                plan: PlanKind::Economy
            }
        );
        assert!(op.log.took);
        let attr = op
            .ranker_attribution
            .expect("ranked operation should carry Pillar 5 attribution");
        assert_eq!(attr.score, 250);
        assert_eq!(attr.score_unit, ScoreUnit::BasisPoints);
        // Active plan terms must carry real attributed terms, never discarded to "committed operation: 0".
        let active_plan = mem.campaigns.plan.active.expect("active plan");
        assert_eq!(active_plan.value, 250);
        assert!(
            active_plan
                .terms
                .iter()
                .any(|(k, v)| k == "op_ranker[bps]: f_op_is_expand" && *v == 200),
            "expected attributed feature term in active plan: {:?}",
            active_plan.terms
        );
        assert!(
            !active_plan
                .terms
                .iter()
                .any(|(k, _)| k == "committed operation"),
            "should not discard attribution to generic placeholder: {:?}",
            active_plan.terms
        );
        let term_sum: i32 = active_plan.terms.iter().map(|(_, v)| *v).sum();
        assert_eq!(term_sum, active_plan.value);
    }

    #[test]
    fn defend_candidate_materializes_real_defend_operation_with_capped_radius() {
        let city = CityId(7);
        let op = CandidateSpec::Defend { city }
            .to_operation(42, DEFAULT_OP_TURNS, DEFAULT_STRIKE_RADIUS)
            .expect("Defend candidate must materialize an Operation");
        assert_eq!(op.kind, OperationKind::Defend { city, reserve: 0 });
        assert_eq!(op.start_turn, 42);
        assert_eq!(op.until, 42 + DEFAULT_OP_TURNS);
        assert_eq!(op.radius, crate::defend_op::DEFEND_AUTO_RADIUS);
        assert!(!op.auto);
        assert!(op.dynamic_defend);
        assert!(op.is_dynamic_defend());

        // Smaller explicit caller radius is respected rather than widened.
        let small = CandidateSpec::Defend { city }
            .to_operation(42, 12, 4)
            .expect("Defend candidate with small radius");
        assert_eq!(small.radius, 4);
    }

    #[test]
    fn ranker_defend_releases_when_threat_clears() {
        let mut state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let enemy = state
            .players
            .iter()
            .find(|p| p.alive && !state.same_team(pid, p.id))
            .map(|p| p.id)
            .expect("alive enemy");
        let own_team = state.team_of(pid);
        let enemy_team = state.team_of(enemy);
        for rel in &mut state.diplomacy.as_mut().expect("diplomacy").relations {
            if rel.between(own_team, enemy_team) {
                rel.state = legatum_core::diplomacy::RelationState::War;
            }
        }
        let cap_id = state.cities_of(pid).next().expect("own city").id;
        let cap_pos = state.cities.get(&cap_id).expect("cap").pos;
        let mut spawned_ids = Vec::new();
        for h in cap_pos.neighbors() {
            if state
                .map
                .get(h)
                .is_some_and(|t| t.terrain.is_land() && !matches!(t.terrain, Terrain::Mountains))
                && !state.units.values().any(|u| u.pos == h)
                && !state.cities.values().any(|c| c.pos == h)
            {
                spawned_ids.push(spawn_unit(&mut state, enemy, UnitKind::Spearman, h));
                if spawned_ids.len() >= 2 {
                    break;
                }
            }
        }
        assert!(!spawned_ids.is_empty(), "expected adjacent enemy unit");

        let mut weights = OpRankerWeights::ZERO;
        weights.defend = OpFamilyWeights::new(250, [0; NUM_FEATURES]);
        let mut brain = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 0);

        // Turn T: threat present -> ranker commits real OperationKind::Defend.
        let threatened_view = player_view(&state, pid);
        let _ = brain.orders(&threatened_view);
        let started_op = brain
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("ranker should start Defend while threatened");
        assert!(matches!(
            started_op.kind,
            OperationKind::Defend { city, .. } if city == cap_id
        ));
        assert!(started_op.running());
        assert!(started_op.is_dynamic_defend());

        // Turn T+1: threat eliminated -> ranker Defend must release immediately (`PlanEnded`),
        // not stay locked for 24 turns with zero enemies around.
        state.turn += 1;
        let war_enemies: std::collections::BTreeSet<PlayerId> = state
            .players
            .iter()
            .filter(|p| state.at_war(pid, p.id))
            .map(|p| p.id)
            .collect();
        state.units.retain(|_, u| !war_enemies.contains(&u.owner));
        let cleared_view = player_view(&state, pid);
        let _ = brain.orders(&cleared_view);
        let ended_op = brain
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("ended Defend record preserved");
        assert_eq!(
            ended_op.outcome,
            crate::operation::OperationOutcome::PlanEnded,
            "ranker Defend must release once threat clears: {ended_op:?}"
        );
    }

    #[test]
    fn unviable_defend_damaged_or_war_neighbor_without_foes_never_commits_or_burns_cooldown() {
        let mut state = advance_game(9001, 6, 15);
        let pid = PlayerId(0);
        let enemy = state
            .players
            .iter()
            .find(|p| p.alive && !state.same_team(pid, p.id))
            .map(|p| p.id)
            .expect("alive enemy");
        let own_team = state.team_of(pid);
        let enemy_team = state.team_of(enemy);
        for rel in &mut state.diplomacy.as_mut().expect("diplomacy").relations {
            if rel.between(own_team, enemy_team) {
                rel.state = legatum_core::diplomacy::RelationState::War;
            }
        }
        // Remove all at-war enemy units so NO visible hostile combat units threaten our capital.
        let war_enemies: std::collections::BTreeSet<PlayerId> = state
            .players
            .iter()
            .filter(|p| state.at_war(pid, p.id))
            .map(|p| p.id)
            .collect();
        state.units.retain(|_, u| !war_enemies.contains(&u.owner));

        let cap_id = state.cities_of(pid).next().expect("own city").id;
        let cap_pos = state.cities.get(&cap_id).expect("cap").pos;

        let mut weights = OpRankerWeights::ZERO;
        weights.defend = OpFamilyWeights::new(400, [0; NUM_FEATURES]);

        // Case (a): Damaged own city with zero visible foes -> must NOT enumerate/commit Defend
        // and must leave NO ended operation or 5-turn cooldown.
        let mut damaged_state = state.clone();
        damaged_state.cities.get_mut(&cap_id).expect("cap").hp = 90;
        let damaged_view = player_view(&damaged_state, pid);
        assert!(
            !enumerate_candidates(&damaged_view, EnumConfig::default())
                .iter()
                .any(|c| matches!(c.spec, CandidateSpec::Defend { .. })),
            "damaged city with zero visible foes must not enumerate unviable Defend"
        );
        let mut brain_dmg = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 0);
        let _ = brain_dmg.orders(&damaged_view);
        assert_eq!(
            brain_dmg
                .opponent_memory()
                .and_then(|m| m.campaigns.operation),
            None,
            "damaged city with no foes must leave no ended operation or burned cooldown"
        );

        // Case (b): Nearby at-war enemy city (within <= 10 hexes) with zero visible foes ->
        // must NOT commit Defend and must leave NO ended operation or burned cooldown.
        let mut near_city_state = state.clone();
        let moved_ec_pos = {
            let ec_id = near_city_state
                .cities
                .values()
                .find(|c| c.owner == enemy)
                .expect("enemy city exists")
                .id;
            let spot = cap_pos
                .within_iter(6)
                .find(|h| {
                    h.distance(cap_pos) == 6
                        && near_city_state.map.get(*h).is_some()
                        && !near_city_state.cities.values().any(|c| c.pos == *h)
                })
                .expect("valid tile at distance 6 from capital");
            near_city_state.cities.get_mut(&ec_id).expect("ec").pos = spot;
            if let Some(idx) = near_city_state.map.index(spot) {
                near_city_state.player_mut(pid).explored.set(idx);
            }
            spot
        };
        let near_view = player_view(&near_city_state, pid);
        assert!(
            near_view
                .cities
                .iter()
                .any(|c| c.owner == enemy && c.pos == moved_ec_pos),
            "moved nearby enemy city must be present in near_view"
        );
        assert!(
            !enumerate_candidates(&near_view, EnumConfig::default())
                .iter()
                .any(|c| matches!(c.spec, CandidateSpec::Defend { .. })),
            "nearby war enemy city with zero visible foes must not enumerate unviable Defend"
        );
        let mut brain_near = ScriptedBrain::with_difficulty(
            state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 0);
        let _ = brain_near.orders(&near_view);
        assert_eq!(
            brain_near
                .opponent_memory()
                .and_then(|m| m.campaigns.operation),
            None,
            "nearby enemy city with no foes must leave no ended operation or burned cooldown"
        );

        // Case (c): Even if an enemy unit is visible within 7 tiles on an unreachable island
        // (passes the cheap PlayerView `defend_has_viable_foes_view` filter, fails
        // `Planner::defend_survives_review` reachability), `start_ranked_operation` vetoes it
        // cleanly (`defend_not_viable`) without committing or burning cooldown.
        let mut island_state = state;
        let spot = cap_pos
            .within_iter(2)
            .find(|h| {
                h.distance(cap_pos) == 2
                    && island_state.map.get(*h).is_some()
                    && !island_state.cities.values().any(|c| c.pos == *h)
                    && !island_state.units.values().any(|u| u.pos == *h)
                    && h.neighbors().iter().all(|nb| {
                        *nb != cap_pos
                            && !island_state.cities.values().any(|c| c.pos == *nb)
                            && !island_state.units.values().any(|u| u.pos == *nb)
                    })
            })
            .expect("distance-2 tile free of cities/units for unreachable island test");
        island_state.map.get_mut(spot).expect("spot").terrain = Terrain::Plains;
        for nb in spot.neighbors() {
            if let Some(t) = island_state.map.get_mut(nb) {
                t.terrain = Terrain::Ocean;
            }
        }
        spawn_unit(&mut island_state, enemy, UnitKind::Spearman, spot);
        legatum_core::visibility::update_explored(&mut island_state);
        let island_view = player_view(&island_state, pid);
        assert!(
            island_view
                .units
                .iter()
                .any(|u| u.owner == enemy && u.pos == spot),
            "island foe must be visible in island_view"
        );
        assert!(
            enumerate_candidates(&island_view, EnumConfig::default())
                .iter()
                .any(|c| matches!(c.spec, CandidateSpec::Defend { city } if city == cap_id)),
            "visible island foe within radius 7 must pass cheap enumerate_candidates filter"
        );
        let mut brain_isl = ScriptedBrain::with_difficulty(
            island_state.player(pid).faction,
            42,
            pid,
            AiDifficulty::Normal,
        )
        .with_op_ranker(weights, 0);
        let (_, trace_isl) = brain_isl.order_diagnosis(&island_view);
        assert_eq!(
            brain_isl
                .opponent_memory()
                .and_then(|m| m.campaigns.operation),
            None,
            "unreachable foe must be vetoed at selection without burning cooldown"
        );
        let vetoed_def = trace_isl
            .decisions
            .iter()
            .find(|d| d.domain == "op_ranker" && d.option.starts_with("Defend"))
            .expect("vetoed Defend trace row must be recorded");
        assert_eq!(vetoed_def.outcome, "refused");
        assert_eq!(vetoed_def.gate.as_deref(), Some("defend_not_viable"));
    }
}
