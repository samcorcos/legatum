//! Search over the engine, step 1: rollouts for the big decisions (Hard+Search, opt-in).
//!
//! At each plan review point (`plan.rs::choose_plan`) the plan layer still enumerates and prices
//! its candidates analytically. Search takes the top K of them (plus the plan already running),
//! builds D game states from this seat's own `PlayerView` (`determinize`, never the hidden
//! state), and plays each candidate H turns forward on the real engine: every seat runs the
//! scripted Hard brain, this seat with the candidate's plan forced. Each rollout is scored by
//! the calibrated win-chance estimate at the horizon (`winchance.rs`), averaged over the D
//! samples, and the best candidate becomes the plan. The D samples are shared by every
//! candidate (common random numbers), and everything is seeded, so a game replays exactly.
//!
//! An omniscient mode starts the rollouts from the true state instead. It reads hidden state
//! and exists only as a flagged diagnostic upper bound: no shipped seat may use it.

mod determinize;
pub mod joint_tactics;
pub mod value_fn;
pub mod win_plan;

pub use determinize::{Prior, prior_map};
pub use determinize::{calibrate_economy, chance_in, determinize};

use crate::Brain;
use crate::ScriptedBrain;
use crate::plan::PlanKind;
use legatum_core::rng::Rng;
use legatum_core::{AiDifficulty, GameState, PlayerId, PlayerView};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// RNG stream for rollout seeds.
const STREAM: u64 = 0x5EA4_C402;
/// Rollouts "to the end" stop here at the latest (Standard turns past the start).
const END_CAP: u32 = 400;

/// Explicit non-recursive continuation policy used inside lookahead rollouts.
///
/// Rollout continuations NEVER recurse: outer plan/posture/stance/trigger rollouts are always
/// stripped inside [`RolloutContinuation::continuation_search_config`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RolloutContinuation {
    /// Legacy default: plain scripted Hard inside rollouts, preserving only `fitted_plan` weights
    /// when set on the outer config (`jt`/`vf`/`wp` off) and plain Hard rivals.
    #[default]
    LegacyPlain,
    /// Non-recursive macro continuation: preserves outer `fitted_plan`, `value_fn`, and `win_plan`
    /// refinements inside rollouts (both for the searching seat and non-proxy scripted rivals)
    /// while keeping nested rollouts and `joint_tactics` off.
    MacroRefined,
    /// Full non-recursive fast-stack continuation: preserves outer `fitted_plan`, `value_fn`,
    /// `win_plan`, and bounded `joint_tactics` inside rollouts while strictly forbidding nested
    /// plan/posture/stance/trigger rollouts.
    FullNonRecursive,
}

impl RolloutContinuation {
    pub(crate) fn is_default(&self) -> bool {
        matches!(self, Self::LegacyPlain)
    }

    /// Build the strictly non-recursive `SearchConfig` used by rollout copies (and by non-proxy
    /// scripted rivals when non-legacy). Returns `None` when plain `ScriptedBrain` suffices.
    pub fn continuation_search_config(self, outer: SearchConfig) -> Option<SearchConfig> {
        let base = SearchConfig {
            candidates: 0,
            postures: false,
            triggers: false,
            stances: false,
            composites: 0,
            collapse: false,
            omniscient: false,
            op_ranker: false,
            joint_tactics_air: false,
            rollout_continuation: Self::LegacyPlain,
            ..outer
        };
        match self {
            Self::LegacyPlain => outer.fitted_plan.then_some(SearchConfig {
                joint_tactics: false,
                joint_tactics_max_turn: None,
                joint_tactics_budget: 0,
                value_fn: false,
                win_plan: false,
                ..base
            }),
            Self::MacroRefined => (outer.fitted_plan || outer.value_fn || outer.win_plan)
                .then_some(SearchConfig {
                    joint_tactics: false,
                    joint_tactics_max_turn: None,
                    joint_tactics_budget: 0,
                    ..base
                }),
            Self::FullNonRecursive => {
                (outer.fitted_plan || outer.value_fn || outer.win_plan || outer.joint_tactics)
                    .then_some(base)
            }
        }
    }

    /// Non-recursive continuation config applied to non-proxy scripted rivals in rollouts.
    /// `LegacyPlain` returns `None` so legacy rollouts remain 100% bit-identical.
    pub(crate) fn rival_search_config(self, outer: SearchConfig) -> Option<SearchConfig> {
        match self {
            Self::LegacyPlain => None,
            Self::MacroRefined | Self::FullNonRecursive => self.continuation_search_config(outer),
        }
    }
}

/// How hard a Hard+Search seat looks ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchConfig {
    /// Candidates rolled out (K): the top analytic ones, plus the running plan.
    pub candidates: u8,
    /// Turns each plan rollout plays (H), in Standard turns; 0 = to the
    /// end of the game.
    pub horizon: u32,
    /// Determinization samples per candidate (D).
    pub samples: u8,
    /// Diagnostic upper bound only: roll out from the true state (reads hidden state).
    pub omniscient: bool,
    /// Rival policies sampled in rollouts, cycled by sample: 1 = scripted Hard only; 2 adds a
    /// Turtle-biased opponent.
    #[serde(default = "one")]
    pub opponents: u8,
    /// Information triggers reopen the plan between reviews: a rival met, enemy military
    /// closing on our cities, a rival losing cities, a new war.
    #[serde(default)]
    pub triggers: bool,
    /// Determinized rival cities get economy buildings up to their public economy title.
    #[serde(default)]
    pub economy: bool,
    /// After each search (and at review points with a single plan), roll out the knob
    /// postures (Military, Expand, Economy, or the personality) under the chosen plan.
    #[serde(default)]
    pub postures: bool,
    /// `w`: the plan layer prices its candidates with the win-chance weights fitted for this
    /// player count (`WEIGHTS_DUEL` in 1v1). With `k=0` this is plain Hard plus the weights.
    #[serde(default)]
    pub fitted_plan: bool,
    /// `g`: Hold plans (garrison the most threatened city) join the searched candidates.
    #[serde(default)]
    pub holds: bool,
    /// `f`: every enemy city a campaign could open on (soonest three) is searched.
    #[serde(default)]
    pub fronts: bool,
    /// `s`: tactical stance search on engaged turns (Aggressive / default / Cautious),
    /// scored by `material` after `stance_horizon` Standard turns (`sh=`, default 4).
    #[serde(default)]
    pub stances: bool,
    #[serde(default)]
    pub stance_horizon: u32,
    /// `z`: the first plan's review is delayed by the seat number (modulo the review interval),
    /// so several search seats don't all search on the same turn (the app, pillar 7).
    #[serde(default)]
    pub stagger: bool,
    /// `r=`: the policy every seat plays inside rollouts (never in the real game).
    /// 0 = scripted Hard; 1 = Hard without prospective war planners or strike forecasts;
    /// 2 = level 1, and rivals re-plan only every other turn (orders persist between);
    /// 3 = rivals every third turn; 4 = rivals every third turn and this seat every other
    /// turn after the decision turn.
    #[serde(default)]
    pub rollout_policy: u8,
    /// `a=`: this many of the D samples (the last ones) model every rival as the human-playbook
    /// proxy (Proxy v6) instead of scripted Hard: an opponent that masses and attacks.
    #[serde(default)]
    pub proxy_rivals: u8,
    /// `c=`: search this many (plan, posture) candidates together instead of plans alone:
    /// every plan with the current posture first, then each plan with Military, Expand,
    /// Economy, Ranged and Melee in turn, until the count is reached.
    #[serde(default)]
    pub composites: u8,
    /// `y`: a win chance a third below the last search's reopens the plan decision.
    #[serde(default)]
    pub collapse: bool,
    /// `jt`: Layer 2 Joint-Army Tactical Search (Portfolio Greedy Search + coordinate descent
    /// on PlayerView-only local tactical arenas across all active combat theaters).
    #[serde(default)]
    pub joint_tactics: bool,
    /// `jtb=`: Stage 1+2 search rollout budget per turn for `joint_tactics` (0 = default 140,
    /// split across up to 2 theaters with a floor of 24/theater; Stage 3 confirmation runs up to
    /// 12 paired out-of-sample rollouts = 24 evals per theater on top when a candidate beats Hard).
    #[serde(default)]
    pub joint_tactics_budget: u16,
    /// `jtd=`: opt-in deeper tactical search profile for `joint_tactics` (0 = shipped default:
    /// 2-turn horizon, 2 theaters, 7 units/theater, bit-identical to `experimental_full()`;
    /// 1 = 3-turn horizon, 3 theaters, 10 units/theater, coordinated all-in siege & spillover
    /// focus-fire restarts, richer move portfolios, and 3-policy foe modeling;
    /// 2 = 4-turn horizon, 3 theaters, 12 units/theater, 600-sample budget;
    /// 3 = LiveTactical v2: 4-turn horizon, 3 theaters, 14 units/theater, 960-sample budget,
    /// 4-policy adversarial foe modeling incl. city-rush/anti-siege, risk-aware minimax scoring,
    /// spillover v2 continuation, city-supporter & siege-killer/combined-siege restarts,
    /// top-2 basin beam descent, and bounded pair-swap coordination polish).
    #[serde(default)]
    pub joint_tactics_depth: u8,
    /// `jta`: Tactical v3 lightweight air-aware `joint_tactics::Arena` (own aircraft in
    /// strike/guard range, visible enemy `air_sightings`, `has_air_defence`, bounded 5-policy
    /// theater air knob + enemy air response in 4-mode rollouts). Defaults to `false` in
    /// `SearchConfig::default()` / `fast_hard()` (`jtd=0`, bit-identical headless sims/pins)
    /// and `true` in human-facing `SearchConfig::live_hard()` (`jtd=3,jta`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub joint_tactics_air: bool,
    /// `jtu=N` runs deep tactics through turn N, then uses ordinary joint tactics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint_tactics_max_turn: Option<u32>,
    /// `vf`: Layer 3 Calibrated Position Value Function (tactical leaf calibration + fast
    /// O(cities*K) macro production scoring, strictly PlayerView-only).
    #[serde(default)]
    pub value_fn: bool,
    /// `wp`: Layer 1 Strategic Win-Plan & Macro Lookahead (explicit win-path commitment,
    /// value-guided tech queue, surplus gold upgrades/buys, and diplomacy restraint).
    #[serde(default)]
    pub win_plan: bool,
    /// `rc=`: explicit non-recursive rollout continuation policy (`plain` [default], `macro`,
    /// `full`). Controls whether rollout seats keep `vf`/`wp` (and optionally `jt`) while
    /// strictly disabling nested lookahead rollouts.
    #[serde(default, skip_serializing_if = "RolloutContinuation::is_default")]
    pub rollout_continuation: RolloutContinuation,
    /// `opr`: opt-in Phase 2 readable `i32` additive operation ranker (`crates/ai/src/op_ranker.rs`).
    /// Uses `OpRankerWeights::BUILTIN` (currently `ZERO` until fitted weights pass Gate G3)
    /// unless external JSON weights are attached (e.g. `legatum-sim --op-ranker-weights PATH`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub op_ranker: bool,
}

fn one() -> u8 {
    1
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            candidates: 3,
            horizon: 20,
            // 4 determinizations: +1.6 points over 2 in 1,024 paired 1v1 games (2026-10-06).
            samples: 4,
            omniscient: false,
            opponents: 1,
            triggers: false,
            economy: false,
            postures: false,
            fitted_plan: false,
            holds: false,
            fronts: false,
            stances: false,
            stance_horizon: 4,
            stagger: false,
            rollout_policy: 0,
            proxy_rivals: 0,
            composites: 0,
            collapse: false,
            joint_tactics: false,
            joint_tactics_budget: 0,
            joint_tactics_depth: 0,
            joint_tactics_air: false,
            joint_tactics_max_turn: None,
            value_fn: false,
            win_plan: false,
            rollout_continuation: RolloutContinuation::LegacyPlain,
            op_ranker: false,
        }
    }
}

impl SearchConfig {
    /// Change the tactical profile on a copy, keeping the brain and its plans intact.
    pub(crate) fn tactics_at(mut self, turn: u32) -> Self {
        if self.joint_tactics_max_turn.is_some_and(|last| turn > last) {
            self.joint_tactics_depth = 0;
            self.joint_tactics_budget = 0;
            self.joint_tactics_air = false;
            self.joint_tactics_max_turn = None;
        }
        self
    }

    /// Opt-in Hard (experimental) Layer 2 config: pure Joint-Army Tactical Search on contested
    /// fronts (no macro plan rollouts), strictly PlayerView-only and budgeted for WASM.
    pub fn experimental_tactics() -> Self {
        Self {
            candidates: 0,
            joint_tactics: true,
            ..Self::default()
        }
    }

    /// Opt-in Hard (experimental) full stack (Layer 1 + Layer 2 + Layer 3): Strategic Win-Plan,
    /// Joint-Army Tactical Search, and Calibrated Position Value Function.
    pub fn experimental_full() -> Self {
        Self {
            candidates: 0,
            joint_tactics: true,
            value_fn: true,
            win_plan: true,
            ..Self::default()
        }
    }

    /// Default Layer 2 tactical search depth (`jtd`) for `SearchConfig::live_hard()`.
    pub const LIVE_HARD_JOINT_TACTICS_DEPTH: u8 = 3;

    /// Whether `SearchConfig::live_hard()` enables Tactical v3 air-aware search (`jta`).
    pub const LIVE_HARD_JOINT_TACTICS_AIR: bool = true;

    /// Fast Hard profile (`jtd=0`, `jta=false`, bit-identical to `experimental_full()`) for
    /// headless simulations (`legatum-sim`), CI tape pins, and training sweeps under the
    /// Asymmetric Compute Budget (RFC #3236 / PR #3264).
    pub fn fast_hard() -> Self {
        Self::experimental_full()
    }

    /// Live Hard default for human-facing games (browser WASM `Session`, online `Host`, native
    /// desktop/iOS client): deeper air-aware fixed-rollout tactical search (`jtd=3,jta`:
    /// LiveTactical v2 + Tactical v3 air-aware `joint_tactics::Arena`) on top of `fast_hard()`.
    pub fn live_hard() -> Self {
        Self {
            joint_tactics_depth: Self::LIVE_HARD_JOINT_TACTICS_DEPTH,
            joint_tactics_air: Self::LIVE_HARD_JOINT_TACTICS_AIR,
            ..Self::experimental_full()
        }
    }

    /// The Hard+Search difficulty in the app, whose engine runs on one thread (WASM): the plan
    /// layer priced by the win-chance weights fitted for this player count, and a budget that
    /// keeps a search turn near a second (pillar 7). The budget depends on the player count
    /// only, never on the platform, so native and WASM play the same game.
    ///   - 2 players: the confirmed 1v1 config, k3 h20 d4.
    ///   - 3-4 players: k3 h20 d2.
    ///   - 5-8 players: k3 h10 d2.
    ///
    /// Several search seats' first reviews are staggered, so they don't all search on one turn.
    /// Measured on one native thread (`examples/app_search_time.rs`, CPU ms of a turn's planning,
    /// max): 1v1 870, 4 players 810, 6 players 710, 8 players 690; the WASM build runs about
    /// 1.4x slower. Without `z`, 8 players at k3 h10 d2 reached 2,600 ms (6 seats searching on
    /// one turn), and at the 1v1 budget 8,800 ms.
    pub fn in_app(players: usize) -> Self {
        Self {
            fitted_plan: true,
            stagger: true,
            horizon: if players <= 4 { 20 } else { 10 },
            samples: if players <= 2 { 4 } else { 2 },
            ..Self::default()
        }
    }

    /// Parse `k=3,h=20,d=2,v=2,t,e,p,w,g,omniscient` (`k=0`: no plan rollouts) (any subset;
    /// unknown keys are errors). Supports leading preset shorthands `fast` (`SearchConfig::fast_hard()`)
    /// and `live` (`SearchConfig::live_hard()`), optionally followed by overrides (e.g. `live,opr`).
    /// `h=end` rolls to the end of the game.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut c = Self::default();
        for (idx, part) in spec
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .enumerate()
        {
            let (key, value) = part.split_once('=').unwrap_or((part, ""));
            let num = || {
                if value == "end" {
                    Ok(0)
                } else {
                    value.parse::<u32>().map_err(|e| format!("{part}: {e}"))
                }
            };
            match key {
                "fast" | "live" => {
                    if part.contains('=') {
                        return Err(format!("preset '{key}' takes no value"));
                    }
                    if idx != 0 {
                        return Err(format!("preset '{key}' must be the first token"));
                    }
                    c = if key == "live" {
                        Self::live_hard()
                    } else {
                        Self::fast_hard()
                    };
                }
                "k" => c.candidates = num()?.min(16) as u8,
                "h" => c.horizon = num()?.min(END_CAP),
                "d" => c.samples = num()?.clamp(1, 16) as u8,
                "v" => c.opponents = num()?.clamp(1, 2) as u8,
                "t" => c.triggers = true,
                "e" => c.economy = true,
                "p" => c.postures = true,
                "w" => c.fitted_plan = true,
                "g" => c.holds = true,
                "f" => c.fronts = true,
                "s" => c.stances = true,
                "sh" => c.stance_horizon = num()?.clamp(1, 40),
                "z" => c.stagger = true,
                "r" => c.rollout_policy = num()?.min(4) as u8,
                "a" => c.proxy_rivals = num()?.min(16) as u8,
                "c" => c.composites = num()?.min(64) as u8,
                "y" => c.collapse = true,
                "jt" => c.joint_tactics = true,
                "jtb" => c.joint_tactics_budget = num()?.min(u16::MAX as u32) as u16,
                "jtd" => c.joint_tactics_depth = num()?.min(3) as u8,
                "jta" => c.joint_tactics_air = true,
                "jtu" => c.joint_tactics_max_turn = Some(num()?),
                "vf" => c.value_fn = true,
                "wp" => c.win_plan = true,
                "opr" => c.op_ranker = true,
                "rc" => {
                    c.rollout_continuation = match value {
                        "plain" | "0" => RolloutContinuation::LegacyPlain,
                        "macro" | "1" => RolloutContinuation::MacroRefined,
                        "full" | "2" => RolloutContinuation::FullNonRecursive,
                        _ => {
                            return Err(format!(
                                "unknown rollout continuation '{part}' (expected rc=plain|macro|full)"
                            ));
                        }
                    };
                }
                "omniscient" => c.omniscient = true,
                _ => {
                    return Err(format!(
                        "unknown search option '{part}' (fast, live, k, h, d, v, t, e, p, w, g, f, s, sh, z, r, a, c, y, jt, jtb, jtd, jta, jtu, vf, wp, opr, rc, omniscient)"
                    ));
                }
            }
        }
        if let Some(last) = c.joint_tactics_max_turn
            && (last == 0 || !c.joint_tactics || c.joint_tactics_depth == 0)
        {
            return Err("jtu requires a positive turn, jt and jtd>=1".to_string());
        }
        if c.joint_tactics_depth > 0 && !c.joint_tactics {
            return Err("jtd requires jt".to_string());
        }
        if c.joint_tactics_air && (!c.joint_tactics || c.joint_tactics_depth == 0) {
            return Err("jta requires jt and jtd>=1".to_string());
        }
        Ok(c)
    }

    pub fn label(&self) -> String {
        let h = |x: u32| {
            if x == 0 {
                "end".to_string()
            } else {
                x.to_string()
            }
        };
        let mut s = format!("k{}h{}d{}", self.candidates, h(self.horizon), self.samples);
        if self.opponents > 1 {
            s += &format!("-v{}", self.opponents);
        }
        if self.triggers {
            s += "-t";
        }
        if self.economy {
            s += "-e";
        }
        if self.postures {
            s += "-p";
        }
        if self.fitted_plan {
            s += "-w";
        }
        if self.holds {
            s += "-g";
        }
        if self.fronts {
            s += "-f";
        }
        if self.stances {
            s += &format!("-s{}", self.stance_horizon);
        }
        if self.stagger {
            s += "-z";
        }
        if self.rollout_policy > 0 {
            s += &format!("-r{}", self.rollout_policy);
        }
        if self.proxy_rivals > 0 {
            s += &format!("-a{}", self.proxy_rivals);
        }
        if self.composites > 0 {
            s += &format!("-c{}", self.composites);
        }
        if self.collapse {
            s += "-y";
        }
        if self.joint_tactics {
            s += "-jt";
            if self.joint_tactics_depth > 0 {
                s += &format!("d{}", self.joint_tactics_depth);
                if self.joint_tactics_budget > 0 {
                    s += &format!("-jtb{}", self.joint_tactics_budget);
                }
            } else if self.joint_tactics_budget > 0 {
                s += &format!("{}", self.joint_tactics_budget);
            }
            if self.joint_tactics_air {
                s += "-jta";
            }
            if let Some(last) = self.joint_tactics_max_turn {
                s += &format!("-jtu{last}");
            }
        }
        if self.value_fn {
            s += "-vf";
        }
        if self.win_plan {
            s += "-wp";
        }
        if self.op_ranker {
            s += "-opr";
        }
        match self.rollout_continuation {
            RolloutContinuation::LegacyPlain => {}
            RolloutContinuation::MacroRefined => s += "-rcmacro",
            RolloutContinuation::FullNonRecursive => s += "-rcfull",
        }
        if self.omniscient {
            s += "-omniscient";
        }
        s
    }

    /// Rollout length in turns (`to_end` caps at END_CAP).
    fn turns(horizon: u32) -> u32 {
        let h = if horizon == 0 { END_CAP } else { horizon };
        h.max(1)
    }
}

/// One search: what was rolled out and what it found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchEvent {
    pub turn: u32,
    /// Win chance now (0..=10,000), from the seat's own view.
    pub chance: i32,
    pub options: Vec<SearchOption>,
    /// Index into `options` of the plan chosen.
    pub chosen: usize,
    /// Index of the analytic favourite (what plain Hard would have picked).
    pub analytic: usize,
    pub omniscient: bool,
    /// Why the search ran: start, ended:<reason>, review, challenger, signal:<what>.
    #[serde(default)]
    pub trigger: String,
    /// Rollout length in turns.
    #[serde(default)]
    pub horizon: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchOption {
    pub kind: PlanKind,
    /// For a posture search: the posture rolled out under the plan `kind`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<String>,
    /// The plan layer's analytic value (hundredths of a point of win chance).
    pub value: i32,
    /// Mean win chance at the horizon over the samples.
    pub mean: i32,
    pub samples: Vec<i32>,
    /// Worth beyond the rollout horizon added to `mean` when choosing: a containment war's
    /// leader's race (gene `search_race`). Zero for every other option.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub beyond: i32,
}

fn is_zero(x: &i32) -> bool {
    *x == 0
}

/// What a planning pass needs to search: the configuration, the brain to copy into rollouts
/// and, for the diagnostic only, the true state.
#[derive(Clone, Copy)]
pub(crate) struct SearchHook<'a> {
    pub config: SearchConfig,
    pub brain: &'a ScriptedBrain,
    pub oracle: Option<&'a GameState>,
}

/// A plan a rollout seat keeps until it ends on its own or the horizon passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ForcedPlan {
    pub kind: PlanKind,
    pub until: u32,
}

/// The D starting states (determinized, or the truth for the diagnostic) and their seeds.
fn starts(
    config: &SearchConfig,
    brain: &ScriptedBrain,
    oracle: Option<&GameState>,
    view: &PlayerView,
) -> Vec<(GameState, u64, u8)> {
    let d = config.samples.max(1) as u64;
    let indices: Vec<u64> = (0..d).collect();
    map_jobs(&indices, |i| {
        let seed = Rng::derive(
            brain.seed,
            &[STREAM, view.turn as u64, view.me.0 as u64, *i],
        )
        .next_u64();
        let state = match oracle {
            Some(truth) => {
                let mut s = truth.clone();
                s.setup.seed = seed;
                s
            }
            None => {
                let mut s = determinize::determinize_with(
                    view,
                    &brain.prior_map(view, *i),
                    seed,
                    brain.decisions.fog_army_forward_percent,
                    brain.opponents.threats.top().map(|t| t.rival),
                );
                if config.economy {
                    calibrate_economy(&mut s, view);
                }
                s
            }
        };
        // Low bits: the rival variant; high bits: the rollout policy level (`rival_brain`).
        (
            state,
            seed,
            if *i + config.proxy_rivals as u64 >= d {
                PROXY_RIVAL
            } else {
                (*i % config.opponents.max(1) as u64) as u8
            } | (config.rollout_policy << 4),
        )
    })
}

impl SearchHook<'_> {
    /// Horizon win chance per sample for each candidate plan, in order.
    pub(crate) fn evaluate(&self, view: &PlayerView, pool: &[PlanKind]) -> (Vec<Vec<i32>>, u32) {
        let horizon = SearchConfig::turns(self.config.horizon);
        let starts = starts(&self.config, self.brain, self.oracle, view);
        let rival_search = self
            .config
            .rollout_continuation
            .rival_search_config(self.config);
        let jobs: Vec<(usize, usize)> = (0..pool.len())
            .flat_map(|k| (0..starts.len()).map(move |s| (k, s)))
            .collect();
        let results = map_jobs(&jobs, |(k, s)| {
            let mut brain = self.brain.rollout_copy_with(self.config.rollout_policy);
            brain.campaigns.plan.forced = Some(ForcedPlan {
                kind: pool[*k].clone(),
                until: view.turn + horizon,
            });
            let (state, seed, variant) = &starts[*s];
            rollout_relative(
                state.clone(),
                view.me,
                rollout_seat(brain, self.config.rollout_policy, view.turn),
                horizon,
                *seed,
                *variant,
                rival_search,
                self.brain.decisions,
            )
        });
        let mut out = vec![Vec::new(); pool.len()];
        for ((k, _), r) in jobs.iter().zip(results) {
            out[*k].push(r);
        }
        (out, horizon)
    }
}

impl SearchHook<'_> {
    /// Horizon win chance per sample for each posture under one forced plan.
    /// Horizon win chance per sample for each (plan, posture) candidate, in order.
    pub(crate) fn evaluate_composites(
        &self,
        view: &PlayerView,
        pool: &[(PlanKind, Option<crate::plan::Posture>)],
    ) -> (Vec<Vec<i32>>, u32) {
        let horizon = SearchConfig::turns(self.config.horizon);
        let starts = starts(&self.config, self.brain, self.oracle, view);
        let rival_search = self
            .config
            .rollout_continuation
            .rival_search_config(self.config);
        let jobs: Vec<(usize, usize)> = (0..pool.len())
            .flat_map(|k| (0..starts.len()).map(move |s| (k, s)))
            .collect();
        let results = map_jobs(&jobs, |(k, s)| {
            let mut brain = self.brain.rollout_copy_with(self.config.rollout_policy);
            brain.campaigns.plan.forced = Some(ForcedPlan {
                kind: pool[*k].0.clone(),
                until: view.turn + horizon,
            });
            brain.campaigns.plan.posture = pool[*k].1;
            let (state, seed, variant) = &starts[*s];
            rollout_relative(
                state.clone(),
                view.me,
                rollout_seat(brain, self.config.rollout_policy, view.turn),
                horizon,
                *seed,
                *variant,
                rival_search,
                self.brain.decisions,
            )
        });
        let mut out = vec![Vec::new(); pool.len()];
        for ((k, _), r) in jobs.iter().zip(results) {
            out[*k].push(r);
        }
        (out, horizon)
    }

    pub(crate) fn evaluate_postures(
        &self,
        view: &PlayerView,
        plan: &PlanKind,
        postures: &[Option<crate::plan::Posture>],
    ) -> (Vec<Vec<i32>>, u32) {
        let horizon = SearchConfig::turns(self.config.horizon);
        let starts = starts(&self.config, self.brain, self.oracle, view);
        let rival_search = self
            .config
            .rollout_continuation
            .rival_search_config(self.config);
        let jobs: Vec<(usize, usize)> = (0..postures.len())
            .flat_map(|k| (0..starts.len()).map(move |s| (k, s)))
            .collect();
        let results = map_jobs(&jobs, |(k, s)| {
            let mut brain = self.brain.rollout_copy_with(self.config.rollout_policy);
            brain.campaigns.plan.forced = Some(ForcedPlan {
                kind: plan.clone(),
                until: view.turn + horizon,
            });
            brain.campaigns.plan.posture = postures[*k];
            let (state, seed, variant) = &starts[*s];
            rollout_relative(
                state.clone(),
                view.me,
                rollout_seat(brain, self.config.rollout_policy, view.turn),
                horizon,
                *seed,
                *variant,
                rival_search,
                self.brain.decisions,
            )
        });
        let mut out = vec![Vec::new(); postures.len()];
        for ((k, _), r) in jobs.iter().zip(results) {
            out[*k].push(r);
        }
        (out, horizon)
    }
}

/// A rival seat's policy in a rollout: variant 0 is scripted Hard; 1 is Hard with the Turtle bias.
/// Rival variant: the human-playbook proxy (Proxy v6), starting fresh from the rollout's view.
const PROXY_RIVAL: u8 = 4;

fn rival_brain(
    faction: legatum_core::Faction,
    seed: u64,
    id: PlayerId,
    variant: u8,
    start: u32,
    rival_search: Option<SearchConfig>,
) -> Box<dyn Brain> {
    let fast = variant >> 4;
    let hard = || {
        let mut b = ScriptedBrain::with_difficulty(faction, seed, id, AiDifficulty::Hard);
        b.fast = fast;
        b.search = rival_search;
        b
    };
    let brain: Box<dyn Brain> = match variant & 0xF {
        PROXY_RIVAL => Box::new(crate::HumanPlaybookV6Brain::default()),
        1 => {
            let mut b = ScriptedBrain::with_strategy(faction, seed, id, crate::Strategy::Turtle);
            b.difficulty = AiDifficulty::Hard;
            b.fast = fast;
            b.search = rival_search;
            Box::new(b)
        }
        _ => Box::new(hard()),
    };
    match fast {
        0 | 1 => brain,
        2 => Box::new(Lazy::new(brain, 2, start)),
        _ => Box::new(Lazy::new(brain, 3, start)),
    }
}

/// A rollout seat that plans only every `every` turns from `start`; between, it submits no
/// orders (the rollout skips its view), so units keep their routes, cities their builds and
/// research its queue.
pub(crate) struct Lazy {
    inner: Box<dyn Brain>,
    every: u32,
    start: u32,
}

impl Lazy {
    pub(crate) fn new(inner: Box<dyn Brain>, every: u32, start: u32) -> Self {
        Self {
            inner,
            every,
            start,
        }
    }
}

impl Brain for Lazy {
    fn rests(&self, turn: u32) -> bool {
        !(turn.saturating_sub(self.start)).is_multiple_of(self.every)
    }
    fn plan(&mut self, view: &PlayerView) -> Vec<legatum_core::Order> {
        if self.rests(view.turn) {
            Vec::new()
        } else {
            self.inner.plan(view)
        }
    }
}

/// The seat's own brain in a rollout at policy level `fast`: level 4 plans every other turn.
pub fn rollout_seat(brain: ScriptedBrain, fast: u8, start: u32) -> Box<dyn Brain> {
    if fast >= 4 {
        Box::new(Lazy::new(Box::new(brain), 2, start))
    } else {
        Box::new(brain)
    }
}

thread_local! {
    /// This thread's city yields cache for rollout views. `ViewCache` compares every input of
    /// a cached result by value, so one cache serves every seat, turn and rollout (and any
    /// state) without going stale; it never changes a view, only how often yields are computed.
    static ROLLOUT_VIEWS: std::cell::RefCell<legatum_core::ViewCache> =
        std::cell::RefCell::new(legatum_core::ViewCache::default());
}

/// Run `f` with this thread's rollout view cache (a fresh one if a rollout is already using it).
pub(crate) fn with_rollout_views<R>(f: impl FnOnce(&mut legatum_core::ViewCache) -> R) -> R {
    let mut cache = ROLLOUT_VIEWS.with(|c| c.take());
    let result = f(&mut cache);
    ROLLOUT_VIEWS.with(|c| *c.borrow_mut() = cache);
    result
}

/// Play `horizon` turns: this seat with `seat`, every other seat its rival policy
/// (`variant`, see `rival_brain`). Returns the seat's win chance at the end.
pub fn rollout(
    state: GameState,
    me: PlayerId,
    seat: Box<dyn Brain>,
    horizon: u32,
    seed: u64,
    variant: u8,
) -> i32 {
    rollout_with(state, me, seat, horizon, seed, variant, chance_in)
}

#[allow(clippy::too_many_arguments)]
fn rollout_relative(
    state: GameState,
    me: PlayerId,
    seat: Box<dyn Brain>,
    horizon: u32,
    seed: u64,
    variant: u8,
    rival_search: Option<SearchConfig>,
    decisions: crate::DecisionParams,
) -> i32 {
    rollout_with_continuation(
        state,
        me,
        seat,
        horizon,
        seed,
        variant,
        rival_search,
        move |state, me| determinize::chance_in_with(state, me, &decisions),
    )
}

/// `rollout`, scored by `eval` at the end.
pub fn rollout_with(
    state: GameState,
    me: PlayerId,
    seat: Box<dyn Brain>,
    horizon: u32,
    seed: u64,
    variant: u8,
    eval: impl Fn(&GameState, PlayerId) -> i32,
) -> i32 {
    rollout_with_continuation(state, me, seat, horizon, seed, variant, None, eval)
}

#[allow(clippy::too_many_arguments)]
fn rollout_with_continuation(
    mut state: GameState,
    me: PlayerId,
    seat: Box<dyn Brain>,
    horizon: u32,
    seed: u64,
    variant: u8,
    rival_search: Option<SearchConfig>,
    eval: impl Fn(&GameState, PlayerId) -> i32,
) -> i32 {
    let start = state.turn;
    let mut brains: BTreeMap<PlayerId, Box<dyn Brain>> = state
        .players
        .iter()
        .filter(|p| p.alive && p.id != me)
        .map(|p| {
            let s = Rng::derive(seed, &[STREAM, p.id.0 as u64]).next_u64();
            (
                p.id,
                rival_brain(p.faction, s, p.id, variant, start, rival_search),
            )
        })
        .collect();
    brains.insert(me, seat);
    let end = state.turn + horizon;
    with_rollout_views(|cache| {
        while !state.finished && state.turn < end {
            // Viewer-independent parts once per state; decision-only views (what AI seats read).
            let public = legatum_core::public_view(&state);
            let orders: BTreeMap<PlayerId, Vec<legatum_core::Order>> = brains
                .iter_mut()
                .filter(|(id, _)| state.player(**id).alive)
                .map(|(id, b)| {
                    if b.rests(state.turn) {
                        return (*id, Vec::new());
                    }
                    let view = legatum_core::player_view_cached(
                        &state,
                        *id,
                        &public,
                        legatum_core::ViewDetail::Decisions,
                        cache,
                    );
                    let o = b.orders(&view);

                    (*id, o)
                })
                .collect();
            state = legatum_core::resolve_turn(&state, &orders).0;
        }
    });
    eval(&state, me)
}

/// Short-horizon combat score for tactical search: our military strength, cities and city HP
/// minus the same for every team at war with us (a lost game is far below any material).
pub fn material(state: &GameState, me: PlayerId) -> i32 {
    material_weighted(state, me, 200, 1)
}

/// Material with `city` points per city and `hp_x2` half-points per city HP.
fn material_weighted(state: &GameState, me: PlayerId, city: i32, hp_x2: i32) -> i32 {
    let team = state.team_of(me);
    if state.finished {
        return if state.winner == Some(team) {
            1_000_000
        } else {
            -1_000_000
        };
    }
    let side = |p: PlayerId| -> i32 {
        let faction = state.player(p).faction;
        let handicap = legatum_core::handicap::of(state, p).strength;
        let army: i32 = state
            .units
            .values()
            .filter(|u| u.owner == p)
            .map(|u| {
                let s = legatum_core::data::unit_stats_for(faction, u.kind);
                if s.military {
                    legatum_core::handicap::cut_strength(handicap, s.strength.max(s.ranged)) * u.hp
                        / 100
                } else {
                    0
                }
            })
            .sum();
        let cities: i32 = state
            .cities_of(p)
            .map(|c| city + c.hp * hp_x2 / 2 + 20 * c.population)
            .sum();
        army + cities
    };
    let ours: i32 = state.team_members(team).into_iter().map(side).sum();
    let theirs: i32 = state
        .players
        .iter()
        .filter(|p| p.alive && p.team != team && state.teams_at_war(team, p.team))
        .map(|p| side(p.id))
        .sum();
    ours - theirs
}

/// How aggressively the seat fights this turn (Hard+Search tactics, `SearchConfig::stances`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// Attack at worse odds: threshold x0.8, accepted loss chance +20.
    Aggressive,
    /// Attack only at better odds: threshold x1.25, accepted loss chance -15.
    Cautious,
}

impl Stance {
    pub const ALL: [Stance; 2] = [Stance::Aggressive, Stance::Cautious];

    pub fn threshold(stance: Option<Self>, base: i32) -> i32 {
        match stance {
            Some(Self::Aggressive) => base * 4 / 5,
            Some(Self::Cautious) => base * 5 / 4,
            None => base,
        }
    }

    pub fn max_loss(stance: Option<Self>, base: i32) -> i32 {
        match stance {
            Some(Self::Aggressive) => base + 20,
            Some(Self::Cautious) => base - 15,
            None => base,
        }
    }
}

impl SearchHook<'_> {
    /// Material after a short horizon for each stance, the running plan kept.
    pub(crate) fn evaluate_stances(
        &self,
        view: &PlayerView,
        stances: &[Option<Stance>],
        plan: Option<&PlanKind>,
    ) -> (Vec<Vec<i32>>, u32) {
        let horizon = SearchConfig::turns(self.config.stance_horizon.max(1));
        let starts = starts(&self.config, self.brain, self.oracle, view);
        let rival_search = self
            .config
            .rollout_continuation
            .rival_search_config(self.config);
        let jobs: Vec<(usize, usize)> = (0..stances.len())
            .flat_map(|k| (0..starts.len()).map(move |s| (k, s)))
            .collect();
        let results = map_jobs(&jobs, |(k, s)| {
            let mut brain = self.brain.rollout_copy_with(self.config.rollout_policy);
            if let Some(kind) = plan {
                brain.campaigns.plan.forced = Some(ForcedPlan {
                    kind: kind.clone(),
                    until: view.turn + horizon,
                });
            }
            brain.campaigns.plan.stance = stances[*k];
            let (state, seed, variant) = &starts[*s];
            rollout_with_continuation(
                state.clone(),
                view.me,
                rollout_seat(brain, self.config.rollout_policy, view.turn),
                horizon,
                *seed,
                *variant,
                rival_search,
                material,
            )
        });
        let mut out = vec![Vec::new(); stances.len()];
        for ((k, _), r) in jobs.iter().zip(results) {
            out[*k].push(r);
        }
        (out, horizon)
    }
}

/// Hard+Search: wraps a scripted Hard brain with the configured search options (win plan,
/// joint tactics, value function, and plan-layer lookahead at review points).
pub struct SearchBrain {
    inner: Box<ScriptedBrain>,
    config: SearchConfig,
    log: Vec<SearchEvent>,
    /// Plan-layer events already copied into `log`.
    copied: usize,
}

impl SearchBrain {
    pub fn new(hard: ScriptedBrain, config: SearchConfig) -> Self {
        Self {
            inner: Box::new(hard.with_search(config)),
            config,
            log: Vec::new(),
            copied: 0,
        }
    }

    /// Attach an explicit opt-in operation ranker configuration to this search brain.
    pub fn with_op_ranker(mut self, config: crate::op_ranker::OpRankerConfig) -> Self {
        self.inner.op_ranker = Some(config);
        self
    }
}

impl Brain for SearchBrain {
    fn plan_profile(&self) -> Option<crate::BrainProfile> {
        self.inner.plan_profile()
    }

    fn goal_action_context(&self) -> (crate::DecisionParams, bool) {
        let h = self.inner.as_ref();
        if h.difficulty == AiDifficulty::Hard
            && matches!(
                h.faction,
                legatum_core::Faction::Aztecs | legatum_core::Faction::Celts
            )
        {
            (h.planner_decisions(), true)
        } else {
            (crate::DecisionParams::default(), false)
        }
    }

    fn protected_units(
        &self,
        view: &PlayerView,
    ) -> std::collections::BTreeSet<legatum_core::UnitId> {
        self.inner.protected_units(view)
    }

    fn add_air_orders(&self, view: &PlayerView, orders: &mut Vec<legatum_core::Order>) {
        self.inner.add_air_orders(view, orders);
    }

    fn finish_orders(
        &mut self,
        view: &PlayerView,
        affordable: &PlayerView,
        orders: &mut Vec<legatum_core::Order>,
    ) {
        self.inner.finish_orders(view, affordable, orders);
    }

    fn opponent_memory(&self) -> Option<crate::OpponentMemory> {
        self.inner.opponent_memory()
    }
    fn restore_opponent_memory(&mut self, memory: crate::OpponentMemory) {
        self.inner.restore_opponent_memory(memory);
    }
    fn strategy_switches(&self) -> &[crate::opponents::StrategySwitch] {
        self.inner.strategy_switches()
    }
    fn threat_log(&self) -> &[crate::threat::ThreatEvent] {
        self.inner.threat_log()
    }
    fn campaign_events(&self) -> &[crate::campaign::CampaignEvent] {
        self.inner.campaign_events()
    }
    fn plan_events(&self) -> &[crate::plan::PlanEvent] {
        self.inner.plan_events()
    }
    fn war_diagnosis(&self, view: &PlayerView) -> Vec<String> {
        self.inner.war_diagnosis(view)
    }
    fn blocked_expenses(&self) -> u32 {
        self.inner.blocked_expenses()
    }
    fn search_events(&self) -> &[SearchEvent] {
        &self.log
    }
    fn wants_true_state(&self) -> bool {
        self.config.omniscient
    }
    fn observe_true_state(&mut self, state: std::sync::Arc<GameState>) {
        self.inner.observe_true_state(state);
    }
    fn suggest_deal_gold(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        self.inner.suggest_deal_gold(
            view,
            from_team,
            kind,
            gold_per_turn,
            max_payer_gold,
            max_receiver_gold,
        )
    }
    fn suggest_deal_gold_with_resources(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        self.inner.suggest_deal_gold_with_resources(
            view,
            from_team,
            kind,
            gold_per_turn,
            resources,
            max_payer_gold,
            max_receiver_gold,
        )
    }

    fn would_settle(
        &self,
        view: &PlayerView,
        offer: &legatum_core::diplomacy::PeaceProposal,
    ) -> Option<bool> {
        self.inner.would_settle(view, offer)
    }

    fn payment_limits(
        &self,
        view: &PlayerView,
        offer: &legatum_core::diplomacy::PeaceProposal,
        recipient: PlayerId,
        terms: &[Option<crate::payment::Goods>],
    ) -> Option<Vec<crate::payment::GoldLimit>> {
        self.inner.payment_limits(view, offer, recipient, terms)
    }

    /// Quote a deal including Food per turn, signed like Gold per turn.
    #[allow(clippy::too_many_arguments)]
    fn suggest_deal_gold_with_food(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        food_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        self.inner.suggest_deal_gold_with_food(
            view,
            from_team,
            kind,
            gold_per_turn,
            resources,
            food_per_turn,
            max_payer_gold,
            max_receiver_gold,
        )
    }
    fn plan(&mut self, view: &PlayerView) -> Vec<legatum_core::Order> {
        let orders = self.inner.plan(view);
        let events = &self.inner.search_log;
        if events.len() > self.copied {
            let new = events[self.copied..].to_vec();
            self.copied = events.len();
            self.log.extend(new);
        }
        orders
    }
    fn orders_with_decision_trace(
        &mut self,
        view: &PlayerView,
    ) -> (Vec<legatum_core::Order>, Option<crate::OrderTrace>) {
        let (orders, trace) = self.inner.orders_with_decision_trace(view);
        let events = &self.inner.search_log;
        if events.len() > self.copied {
            let new = events[self.copied..].to_vec();
            self.copied = events.len();
            self.log.extend(new);
        }
        (orders, trace)
    }
}

/// Rollouts run on their own pool (all cores, or `LEGATUM_ROLLOUT_THREADS`), so a search
/// waiting on its rollouts never steals unrelated work (a whole simulator game) from the
/// caller's pool; decision times then measure the decision.
#[cfg(feature = "parallel-search")]
fn rollout_pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let threads = std::env::var("LEGATUM_ROLLOUT_THREADS")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()));
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("rollout-{i}"))
            .build()
            .expect("rollout pool")
    })
}

/// Run independent jobs, in parallel where the build allows, keeping input order.
#[cfg(feature = "parallel-search")]
pub(crate) fn map_jobs<T: Sync, R: Send>(jobs: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use rayon::prelude::*;
    let run = || rollout_pool().install(|| jobs.par_iter().map(&f).collect());
    if rayon::current_thread_index().is_none() {
        return run();
    }
    // A rayon worker waiting on another pool keeps stealing its own pool's jobs (here whole
    // simulator games, nested on its stack until it overflows). Wait from a plain thread,
    // whose join blocks without stealing.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn_scoped(scope, run)
            .expect("rollout dispatcher")
            .join()
            .expect("rollouts")
    })
}

#[cfg(not(feature = "parallel-search"))]
pub(crate) fn map_jobs<T: Sync, R: Send>(jobs: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    jobs.iter().map(f).collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod cutoff_tests;
