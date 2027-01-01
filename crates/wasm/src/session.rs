//! The game loop shared by the headless runner and the WASM API: a state plus one AI brain per
//! AI-controlled player. Both targets run exactly this code, so native and WASM play the same
//! game from the same setup and orders.

use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::rng::{Rng, purpose};
use legatum_core::{
    AiDifficulty, Event, GameSetup, GameState, Order, PlayerId, new_game, try_new_game,
};
use std::cell::Cell;
use std::collections::BTreeMap;

pub type OrderMap = BTreeMap<PlayerId, Vec<Order>>;

/// The seed for one player's brain: derived from the game seed and the player id only.
pub fn brain_seed(game_seed: u64, player: PlayerId) -> u64 {
    Rng::derive(game_seed, &[purpose::AI, player.0 as u64]).next_u64()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BrainKind {
    Scripted,
    Random,
    Proxy,
}

impl BrainKind {
    pub fn name(self) -> &'static str {
        match self {
            BrainKind::Scripted => "scripted",
            BrainKind::Random => "random",
            BrainKind::Proxy => "proxy",
        }
    }
}

/// Build a Normal AI seat wrapped in `SearchBrain` with the given `SearchConfig`.
fn normal_with_search(
    base: ScriptedBrain,
    config: legatum_ai::search::SearchConfig,
) -> Box<dyn Brain> {
    Box::new(legatum_ai::search::SearchBrain::new(base, config))
}

/// Whether `player` is a non-training scripted AI seat eligible for `SearchConfig` overrides.
fn is_normal_search_seat(state: &GameState, player: PlayerId, kind: BrainKind) -> bool {
    kind == BrainKind::Scripted
        && state
            .setup
            .players
            .get(player.0 as usize)
            .is_some_and(|p| !p.is_human && !p.is_training())
}

fn player_faction(state: &GameState, player: PlayerId) -> legatum_core::Faction {
    if player.is_barbarian() {
        state.player(player).faction
    } else {
        state
            .players
            .get(player.0 as usize)
            .map_or_else(|| state.player(PlayerId::BARBARIAN).faction, |p| p.faction)
    }
}

/// Every scripted seat plays the Normal AI, wrapped in `SearchBrain` with `normal_search`. An easier
/// level only handicaps the empire (`legatum_core::handicap`), never the brain.
pub fn make_brain_with_normal_search(
    kind: BrainKind,
    state: &GameState,
    player: PlayerId,
    normal_search: legatum_ai::search::SearchConfig,
) -> Box<dyn Brain> {
    let seed = brain_seed(state.setup.seed, player);
    let faction = player_faction(state, player);
    match kind {
        BrainKind::Scripted => {
            let base = ScriptedBrain::with_difficulty(faction, seed, player, AiDifficulty::Normal);
            let setup = state.setup.players.get(player.0 as usize);
            // Training keeps plain Normal here; its battle study runs beside the brain.
            if setup.is_some_and(|p| p.is_training()) {
                Box::new(base)
            } else {
                normal_with_search(base, normal_search)
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        BrainKind::Random => Box::new(legatum_ai::RandomBrain::new(seed, player)),
        #[cfg(not(target_arch = "wasm32"))]
        BrainKind::Proxy => Box::new(legatum_ai::HumanPlaybookV7Brain::default()),
        #[cfg(target_arch = "wasm32")]
        BrainKind::Random | BrainKind::Proxy => {
            unreachable!("non-scripted AI brains are native-only")
        }
    }
}

/// The AI's judgement for a human's own seat, to suggest terms worth most to it.
pub(crate) fn advising_brain(state: &GameState, player: PlayerId) -> ScriptedBrain {
    let seed = brain_seed(state.setup.seed, player);
    let faction = player_faction(state, player);
    ScriptedBrain::with_difficulty(faction, seed, player, AiDifficulty::Normal)
}

/// Every scripted seat plays Normal with the live Normal search
/// (`SearchConfig::live_normal()`). Headless simulators (`legatum-sim`) pass
/// `SearchConfig::fast_normal()` explicitly via `make_brain_with_normal_search`.
pub fn make_brain(kind: BrainKind, state: &GameState, player: PlayerId) -> Box<dyn Brain> {
    make_brain_with_normal_search(
        kind,
        state,
        player,
        legatum_ai::search::SearchConfig::live_normal(),
    )
}

/// The brain `make_brain_with_normal_search` gives a scripted seat, with tuned parameters
/// (`--ai-params`) as its base: an empty file changes nothing.
#[cfg(not(target_arch = "wasm32"))]
pub fn make_tuned_brain_with_normal_search(
    state: &GameState,
    player: PlayerId,
    params: &legatum_ai::AiParams,
    normal_search: legatum_ai::search::SearchConfig,
) -> Box<dyn Brain> {
    let setup = state.setup.players.get(player.0 as usize);
    let training = setup.is_some_and(|p| p.is_training());
    let base = ScriptedBrain::with_params(
        player_faction(state, player),
        brain_seed(state.setup.seed, player),
        player,
        AiDifficulty::Normal,
        params,
    );
    if training {
        Box::new(base)
    } else {
        normal_with_search(base, normal_search)
    }
}

/// The brain `make_brain` gives a scripted seat, with tuned parameters (`--ai-params`) as its
/// base: an empty file changes nothing.
#[cfg(not(target_arch = "wasm32"))]
pub fn make_tuned_brain(
    state: &GameState,
    player: PlayerId,
    params: &legatum_ai::AiParams,
) -> Box<dyn Brain> {
    make_tuned_brain_with_normal_search(
        state,
        player,
        params,
        legatum_ai::search::SearchConfig::live_normal(),
    )
}

/// Milliseconds on a monotonic clock, for per-seat planning times (`seat-timing` builds only;
/// zero otherwise). WASM reads `performance.now()`, which `Instant` cannot.
fn clock_ms() -> f64 {
    #[cfg(all(feature = "seat-timing", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;
        let performance = js_sys::Reflect::get(&js_sys::global(), &"performance".into());
        if let Ok(p) = performance
            && let Ok(f) = js_sys::Reflect::get(&p, &"now".into())
            && let Ok(v) = f.unchecked_into::<js_sys::Function>().call0(&p)
        {
            return v.as_f64().unwrap_or(0.0);
        }
        0.0
    }
    #[cfg(all(feature = "seat-timing", not(target_arch = "wasm32")))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0
    }
    #[cfg(not(feature = "seat-timing"))]
    {
        0.0
    }
}

/// Explicit lifecycle of pre-planned AI orders and optional incremental battle search for the
/// current planning turn.
///
/// Replaces independent `planned` / `pending` / `training_run` options so partial plans, complete
/// plans, and active battle searches are mutually exclusive and `step()` /
/// `continue_after_victory()` reset all three together.
enum AiPlanState {
    Idle,
    /// Some alive AI seats have been planned for `basis.turn` via `plan_ahead`; remaining seats
    /// will be planned on subsequent `plan_ahead` calls or when full orders are requested.
    Partial {
        basis: PlanBasis,
        orders: OrderMap,
    },
    /// Every alive AI seat's orders have been planned for `basis.turn` (including any applied
    /// training search results).
    Ready {
        basis: PlanBasis,
        orders: OrderMap,
    },
    /// Training mode: every alive AI seat's base orders are ready for `basis.turn` and an
    /// incremental battle search (`TrainingRun`) is actively running for the training seats.
    Searching {
        basis: PlanBasis,
        orders: OrderMap,
        run: Box<legatum_ai::training::TrainingRun>,
    },
}

impl AiPlanState {
    fn basis_for_turn(&self, current_turn: u32) -> Option<&PlanBasis> {
        match self {
            Self::Partial { basis, .. }
            | Self::Ready { basis, .. }
            | Self::Searching { basis, .. }
                if basis.turn == current_turn =>
            {
                Some(basis)
            }
            _ => None,
        }
    }

    fn is_for_turn(&self, current_turn: u32) -> bool {
        self.basis_for_turn(current_turn).is_some()
    }
}

pub struct Session {
    pub state: GameState,
    pub history: Option<crate::history::Recording>,
    brains: BTreeMap<PlayerId, (BrainKind, Box<dyn Brain>)>,
    /// Each AI seat's city yields, reused across its view builds (never changes a view).
    view_caches: BTreeMap<PlayerId, legatum_core::ViewCache>,
    /// The hash of the current state, filled by a recorded step or on demand by Game::hash.
    cached_hash: Cell<Option<u64>>,
    /// The orders the last `step` resolved (`last_orders`).
    last_orders: OrderMap,
    /// Gold each empire was charged for its Alliances in the last `step` (only those charged).
    pub last_alliance_upkeep: BTreeMap<PlayerId, i32>,
    /// Each AI seat's planning time in ms (view plus brain) in the last `ai_orders`, and whether
    /// it ran a search. Filled only with the `seat-timing` feature (measurement builds).
    pub last_seat_ms: Vec<(PlayerId, f64, bool)>,
    /// Pre-planned AI orders, pre-plan basis, and any in-progress training search for the current
    /// turn.
    ai_plan: AiPlanState,
    /// Searched engagements waiting for their realised outcome.
    pub outcomes: legatum_ai::training::OutcomeTracker,
    /// Online: the Normal brain playing a human seat while its player is away (`stand_in_orders`).
    /// Never saved; the seat stays human in the setup and the save.
    stand_ins: BTreeMap<PlayerId, Box<dyn Brain>>,
    /// Optional opt-in `SearchConfig` override for non-training Normal AI seats (used by real-WASM
    /// challenger latency benchmarking and explicit headless `fast_normal()` sessions; `None` =
    /// default live Normal `SearchConfig::live_normal()`).
    normal_search_override: Option<legatum_ai::search::SearchConfig>,
}

/// Pre-plan basis for a turn: exact state hash, per-seat brain profiles, and pre-plan
/// `OpponentMemory` commitment state captured before any seat plans that turn.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PlanBasis {
    turn: u32,
    state_hash: u64,
    /// `None` if any AI seat's brain returns `plan_profile() == None` (refused by `adopt_planned`).
    profiles: Option<BTreeMap<PlayerId, (BrainKind, legatum_ai::BrainProfile)>>,
    /// Exact pre-plan `OpponentMemory` per AI seat (supplied by `plan_source`).
    memories: BTreeMap<PlayerId, Option<legatum_ai::OpponentMemory>>,
    /// Canonical persisted bytes of each seat's pre-plan `OpponentMemory` (ignores `#[serde(skip)]`
    /// runtime-only fields so `PlanSource` and `from_save_json` planners compare identically while
    /// catching every change to assessments, campaigns, operations, win_plan, or adaptation).
    canonical_memories: BTreeMap<PlayerId, Option<Vec<u8>>>,
}

fn canonical_memory_bytes(memory: &legatum_ai::OpponentMemory) -> Vec<u8> {
    serde_json::to_vec(memory).expect("OpponentMemory serializes")
}

/// A session's state and AI memory, sent to another thread to plan the turn (`Session::plan_source`).
pub struct PlanSource {
    state: GameState,
    memories: BTreeMap<PlayerId, legatum_ai::OpponentMemory>,
    kinds: BTreeMap<PlayerId, BrainKind>,
    normal_search: Option<legatum_ai::search::SearchConfig>,
}

/// War and treaties stay with the absent player, who would come back bound by them: the
/// stand-in builds, researches, moves and defends only.
fn stand_in_may_order(order: &Order) -> bool {
    !matches!(
        order,
        Order::DeclareWar { .. }
            | Order::BreakTreaty { .. }
            | Order::ProposeTreaty { .. }
            | Order::ProposeSettlement { .. }
            | Order::Coalition { .. }
            | Order::RespondToProposal { .. }
            | Order::WithdrawProposal { .. }
    )
}

impl Session {
    /// A new game. `brain_for` picks the brain of each non-human player (by id).
    pub fn new(setup: &GameSetup, brain_for: impl Fn(PlayerId) -> BrainKind) -> Self {
        Self::from_state(new_game(setup), brain_for)
    }

    /// A new game whose non-training scripted Normal seats use `normal_search` (e.g.
    /// `SearchConfig::fast_normal()` for headless `legatum-sim` batches and CI tape pins).
    pub fn new_with_normal_search(
        setup: &GameSetup,
        brain_for: impl Fn(PlayerId) -> BrainKind,
        normal_search: legatum_ai::search::SearchConfig,
    ) -> Self {
        Self::from_state_with_normal_search(new_game(setup), brain_for, normal_search)
    }

    pub fn try_new(
        setup: &GameSetup,
        brain_for: impl Fn(PlayerId) -> BrainKind,
    ) -> Result<Self, String> {
        Ok(Self::from_state(try_new_game(setup)?, brain_for))
    }

    /// Create fresh brains for a raw state. Use `from_save_json` to resume AI memory.
    pub fn from_state(state: GameState, brain_for: impl Fn(PlayerId) -> BrainKind) -> Self {
        Self::from_state_with_config(state, brain_for, None)
    }

    /// Create fresh brains for a raw state with an explicit `SearchConfig` for non-training
    /// scripted Normal seats (e.g. `SearchConfig::fast_normal()` for headless scenario/sim runners).
    pub fn from_state_with_normal_search(
        state: GameState,
        brain_for: impl Fn(PlayerId) -> BrainKind,
        normal_search: legatum_ai::search::SearchConfig,
    ) -> Self {
        Self::from_state_with_config(state, brain_for, Some(normal_search))
    }

    fn from_state_with_config(
        state: GameState,
        brain_for: impl Fn(PlayerId) -> BrainKind,
        normal_search_override: Option<legatum_ai::search::SearchConfig>,
    ) -> Self {
        let normal_search =
            normal_search_override.unwrap_or_else(legatum_ai::search::SearchConfig::live_normal);
        let brains = state
            .players
            .iter()
            .filter(|p| !p.is_human)
            .map(|p| {
                let kind = brain_for(p.id);
                (
                    p.id,
                    (
                        kind,
                        make_brain_with_normal_search(kind, &state, p.id, normal_search),
                    ),
                )
            })
            .collect();
        let history = crate::history::Recording::new(&state);
        let initial_hash = history.tape.initial_hash;
        Self {
            state,
            brains,
            history: Some(history),
            view_caches: BTreeMap::new(),
            cached_hash: Cell::new(Some(initial_hash)),
            last_orders: OrderMap::new(),
            last_alliance_upkeep: BTreeMap::new(),
            last_seat_ms: Vec::new(),
            ai_plan: AiPlanState::Idle,
            outcomes: Default::default(),
            stand_ins: BTreeMap::new(),
            normal_search_override,
        }
    }

    /// Override the `SearchConfig` used by every non-training scripted AI seat (opt-in for
    /// real-WASM challenger benchmarking). Leaves training, human, and stand-in seats
    /// on their existing brain kinds, restores every AI seat's pre-plan `OpponentMemory` snapshot
    /// (never leaking partial-turn post-plan memory into `save_json` / `plan_source`), and resets
    /// `ai_plan` to `Idle` so subsequent `plan_ahead` / `adopt_planned` calls observe the updated
    /// `live_profiles()`. Not persisted by `save_json` / `from_save_json` (a reloaded save always
    /// runs `SearchConfig::live_normal()` — even if overridden to `fast_normal()` before saving — and
    /// safely refuses mismatched `adopt_planned`).
    pub fn set_normal_search_config(&mut self, config: legatum_ai::search::SearchConfig) {
        let mut pre_plan = self.pre_plan_memories();
        self.normal_search_override = Some(config);
        for (&player, (kind, brain)) in &mut self.brains {
            if !is_normal_search_seat(&self.state, player, *kind) {
                if let Some(mem) = pre_plan.remove(&player) {
                    brain.restore_opponent_memory(mem);
                }
                continue;
            }
            let base = ScriptedBrain::with_difficulty(
                player_faction(&self.state, player),
                brain_seed(self.state.setup.seed, player),
                player,
                AiDifficulty::Normal,
            );
            let mut next = normal_with_search(base, config);
            if let Some(mem) = pre_plan.remove(&player) {
                next.restore_opponent_memory(mem);
            }
            *brain = next;
        }
        self.ai_plan = AiPlanState::Idle;
    }

    /// Parse a `SearchConfig` spec string (same syntax as `legatum-sim --search`, e.g. `"fast"`,
    /// `"live"`, or `"k=0,jt,jtd=3,jta,vf,wp"`) and apply it to every non-training AI seat.
    /// Rejects empty, malformed, or diagnostic-only (`omniscient`) specs without mutating state,
    /// returning the canonical `SearchConfig::label()` on success. Not persisted by `save_json` /
    /// `from_save_json` (a reloaded save always runs `SearchConfig::live_normal()` — even if
    /// overridden to `fast_normal()` before saving — and safely refuses mismatched `adopt_planned`).
    pub fn set_hard_search_spec(&mut self, spec: &str) -> Result<String, String> {
        let trimmed = spec.trim();
        if !trimmed.split(',').any(|part| !part.trim().is_empty()) {
            return Err("search spec must not be empty".into());
        }
        let config = legatum_ai::search::SearchConfig::parse(trimmed)?;
        if config.omniscient {
            return Err("omniscient search is diagnostic-only and not supported in WASM".into());
        }
        let label = config.label();
        self.set_normal_search_config(config);
        Ok(label)
    }

    /// Swap the brain of an AI seat (the simulator plays scenarios with tuned parameters).
    /// Drops any unconsumed preplanned orders for the current turn so the new brain plans fresh.
    pub fn replace_brain(&mut self, player: PlayerId, brain: Box<dyn Brain>) {
        if let Some((_, b)) = self.brains.get_mut(&player) {
            *b = brain;
            self.ai_plan = AiPlanState::Idle;
        }
    }

    pub fn brain_kind(&self, player: PlayerId) -> Option<BrainKind> {
        self.brains.get(&player).map(|(k, _)| *k)
    }

    pub fn brain(&self, player: PlayerId) -> Option<&dyn Brain> {
        self.brains.get(&player).map(|(_, b)| b.as_ref())
    }

    pub fn is_ai(&self, player: PlayerId) -> bool {
        self.brains.contains_key(&player)
    }

    pub fn state_hash(&self) -> u64 {
        if let Some(hash) = self.cached_hash.get() {
            return hash;
        }
        let hash = self.state.hash();
        self.cached_hash.set(Some(hash));
        hash
    }

    pub fn invalidate_state_hash(&self) {
        self.cached_hash.set(None);
    }

    /// Training mode (the lobby's "Training" level, saved as `search` on a Normal seat): a Normal
    /// AI whose battles are searched (`legatum_ai::training`). The seat itself plays plain Normal.
    pub fn is_training_seat(&self, player: PlayerId) -> bool {
        self.is_ai(player)
            && self.state.player(player).alive
            && self
                .state
                .setup
                .players
                .get(player.0 as usize)
                .is_some_and(|p| p.is_training() && !p.is_human)
    }

    pub fn has_training(&self) -> bool {
        self.state
            .players
            .iter()
            .any(|p| self.is_training_seat(p.id))
    }

    /// Online: this turn's orders for an absent human seat, planned by Normal from the seat's own
    /// view. The brain is kept between turns so its memory lasts the whole absence.
    pub fn stand_in_orders(&mut self, player: PlayerId) -> Vec<Order> {
        let state = &self.state;
        if (player.0 as usize) >= state.players.len() || !state.player(player).alive {
            return Vec::new();
        }
        let brain = self.stand_ins.entry(player).or_insert_with(|| {
            Box::new(ScriptedBrain::with_difficulty(
                state.player(player).faction,
                brain_seed(state.setup.seed, player) ^ 0x5354_414e_445f_494e,
                player,
                AiDifficulty::Normal,
            ))
        });
        let view = legatum_core::ai_view(state, player);
        let mut orders = brain.orders(&view);
        orders.retain(stand_in_may_order);
        if state.setup.rule_experiments.campaigns {
            // The war goal goes on commanding its army.
            if state.player(player).war_goal.is_some() {
                let army = legatum_core::war_goals::army(&view);
                orders.retain(|o| {
                    legatum_core::rules::units::order_unit(o).is_none_or(|id| !army.contains(&id))
                });
            }
            orders.retain(|o| {
                legatum_core::rules::units::order_unit(o).is_none_or(|id| {
                    !state
                        .player(player)
                        .campaigns
                        .iter()
                        .any(|g| g.stopped.is_none() && g.members.contains(&id))
                })
            });
        }
        orders
    }

    /// The player is back: the next absence starts a fresh stand-in.
    #[cfg(test)]
    pub(crate) fn has_stand_in(&self, player: PlayerId) -> bool {
        self.stand_ins.contains_key(&player)
    }

    pub fn end_stand_in(&mut self, player: PlayerId) {
        self.stand_ins.remove(&player);
    }

    fn live_profiles(&self) -> Option<BTreeMap<PlayerId, (BrainKind, legatum_ai::BrainProfile)>> {
        self.brains
            .iter()
            .map(|(id, (kind, brain))| Some((*id, (*kind, brain.plan_profile()?))))
            .collect()
    }

    fn capture_plan_basis(&self) -> PlanBasis {
        let mut memories = BTreeMap::new();
        let mut canonical_memories = BTreeMap::new();
        for (id, (_, brain)) in &self.brains {
            let mem = brain.opponent_memory();
            let canonical = mem.as_ref().map(canonical_memory_bytes);
            memories.insert(*id, mem);
            canonical_memories.insert(*id, canonical);
        }
        PlanBasis {
            turn: self.state.turn,
            state_hash: self.state_hash(),
            profiles: self.live_profiles(),
            memories,
            canonical_memories,
        }
    }

    fn current_plan_basis(&self) -> PlanBasis {
        self.ai_plan
            .basis_for_turn(self.state.turn)
            .cloned()
            .unwrap_or_else(|| self.capture_plan_basis())
    }

    fn compute_ready_plan(&mut self) -> (PlanBasis, OrderMap) {
        let turn = self.state.turn;
        // Seats planned ahead keep their orders and original pre-plan basis; the rest are
        // planned now.
        let (basis, mut orders) = match std::mem::replace(&mut self.ai_plan, AiPlanState::Idle) {
            AiPlanState::Partial { basis, orders } if basis.turn == turn => (basis, orders),
            AiPlanState::Ready { basis, orders } | AiPlanState::Searching { basis, orders, .. }
                if basis.turn == turn =>
            {
                return (basis, orders);
            }
            _ => (self.capture_plan_basis(), OrderMap::new()),
        };
        let rest = self.plan_seats(&orders, usize::MAX);
        orders.extend(rest);
        (basis, orders)
    }

    fn ensure_ready_orders_mut(&mut self) -> &mut OrderMap {
        let turn = self.state.turn;
        if !matches!(
            &self.ai_plan,
            AiPlanState::Ready { basis, .. } | AiPlanState::Searching { basis, .. }
                if basis.turn == turn
        ) {
            let (basis, orders) = self.compute_ready_plan();
            self.ai_plan = AiPlanState::Ready { basis, orders };
        }
        match &mut self.ai_plan {
            AiPlanState::Ready { orders, .. } | AiPlanState::Searching { orders, .. } => orders,
            AiPlanState::Idle | AiPlanState::Partial { .. } => unreachable!(),
        }
    }

    /// This turn's AI orders, computed once and kept until the turn resolves.
    pub fn pending_ai_orders(&mut self) -> &OrderMap {
        self.ensure_ready_orders_mut()
    }

    /// Plan one more AI seat's orders for this turn, ahead of End Turn, and return how many
    /// seats are still to plan. A seat decides from the state at the start of the turn, which
    /// nothing changes until the turn resolves, so its orders are the ones End Turn would
    /// have computed; End Turn then only resolves. The app calls this while the human plans.
    pub fn plan_ahead(&mut self) -> usize {
        let turn = self.state.turn;
        if self.state.finished {
            return 0;
        }
        let (basis, mut orders) = match std::mem::replace(&mut self.ai_plan, AiPlanState::Idle) {
            AiPlanState::Ready { basis, orders } if basis.turn == turn => {
                self.ai_plan = AiPlanState::Ready { basis, orders };
                return 0;
            }
            AiPlanState::Searching { basis, orders, run } if basis.turn == turn => {
                self.ai_plan = AiPlanState::Searching { basis, orders, run };
                return 0;
            }
            AiPlanState::Partial { basis, orders } if basis.turn == turn => (basis, orders),
            _ => (self.capture_plan_basis(), OrderMap::new()),
        };
        let next = self.plan_seats(&orders, 1);
        orders.extend(next);
        let left = self
            .brains
            .keys()
            .filter(|id| self.state.player(**id).alive && !orders.contains_key(id))
            .count();
        self.ai_plan = if left == 0 {
            AiPlanState::Ready { basis, orders }
        } else {
            AiPlanState::Partial { basis, orders }
        };
        left
    }

    /// Each AI seat's pre-plan `OpponentMemory` for the current turn: the snapshot captured before
    /// any seat planned if planning is in progress or ready, otherwise each brain's live memory.
    /// Shared by `plan_source()` and `save_json()` so a save taken during partial planning carries
    /// the same pre-plan basis as `plan_source()`.
    fn pre_plan_memories(&self) -> BTreeMap<PlayerId, legatum_ai::OpponentMemory> {
        if let Some(basis) = self.ai_plan.basis_for_turn(self.state.turn) {
            basis
                .memories
                .iter()
                .filter_map(|(id, memory)| memory.as_ref().map(|m| (*id, m.clone())))
                .collect()
        } else {
            self.brains
                .iter()
                .filter_map(|(id, (_, brain))| brain.opponent_memory().map(|m| (*id, m)))
                .collect()
        }
    }

    /// What a planner needs to plan this turn's AI orders on another thread: the state and each
    /// brain's saved memory, the same two things a save gives `from_save_json` (no JSON, no archive).
    pub fn plan_source(&self) -> PlanSource {
        PlanSource {
            state: self.state.clone(),
            memories: self.pre_plan_memories(),
            kinds: self
                .brains
                .iter()
                .map(|(id, (kind, _))| (*id, *kind))
                .collect(),
            normal_search: self.normal_search_override,
        }
    }

    /// A session with every AI seat planned for the turn of `source`, for `adopt_planned`.
    pub fn planned_from(source: PlanSource) -> Session {
        let kinds = source.kinds;
        let mut session = Self::from_state_with_config(
            source.state,
            |id| kinds.get(&id).copied().unwrap_or(BrainKind::Scripted),
            source.normal_search,
        );
        session.history = None;
        for (id, memory) in source.memories {
            if let Some((_, brain)) = session.brains.get_mut(&id) {
                brain.restore_opponent_memory(memory);
            }
        }
        session.plan_all_seats();
        session
    }

    /// Take this turn's AI orders, and the brains that planned them, from `planner`: a session
    /// rebuilt from this one's state and brain memory (`planned_from`, or a save loaded with
    /// `from_save_json`) whose seats are all planned. A reloaded brain plans what the original
    /// would and ends with the same memory
    /// (`scripted_opponent_memory_survives_every_turn_save_load_and_assessment_cadence`), so the
    /// game played is the one End Turn would have played.
    ///
    /// Refused (`false`, leaving `self` unchanged) if `planner` does not match this session's
    /// exact turn, state hash & state, per-seat `BrainKind` + `BrainProfile` (`SearchConfig`,
    /// difficulty, model/parameter revision), or pre-plan `OpponentMemory` commitment state; if
    /// any AI seat returns `plan_profile() == None` (e.g. stateful proxy or random brains); if
    /// any alive AI seat is missing orders; if this turn is already fully planned here; or in
    /// training mode.
    pub fn adopt_planned(&mut self, mut planner: Session) -> bool {
        let turn = self.state.turn;
        let AiPlanState::Ready {
            basis: planner_basis,
            orders,
        } = std::mem::replace(&mut planner.ai_plan, AiPlanState::Idle)
        else {
            return false;
        };
        if planner_basis.turn != turn
            || self.has_training()
            || matches!(
                &self.ai_plan,
                AiPlanState::Ready { basis, .. } | AiPlanState::Searching { basis, .. }
                    if basis.turn == turn
            )
        {
            return false;
        }
        let expected = self.current_plan_basis();
        let (Some(expected_profiles), Some(planner_profiles), Some(planner_live_profiles)) = (
            expected.profiles.as_ref(),
            planner_basis.profiles.as_ref(),
            planner.live_profiles(),
        ) else {
            return false;
        };
        if planner_basis.state_hash != expected.state_hash
            || planner_profiles != expected_profiles
            || planner_basis.canonical_memories != expected.canonical_memories
            || &planner_live_profiles != expected_profiles
            || planner.state != self.state
            || self
                .brains
                .keys()
                .any(|id| self.state.player(*id).alive && !orders.contains_key(id))
        {
            return false;
        }
        self.brains = planner.brains;
        self.view_caches = planner.view_caches;
        self.ai_plan = AiPlanState::Ready {
            basis: planner_basis,
            orders,
        };
        true
    }

    /// Plan every alive AI seat's orders for this turn now, all at once (End Turn's planning),
    /// keeping them for `take_ai_orders` or `adopt_planned`.
    pub fn plan_all_seats(&mut self) {
        if !self.state.finished {
            self.ensure_ready_orders_mut();
        }
    }

    /// Normal's orders this turn for every training seat: what the battle search starts from.
    pub fn training_normal_orders(&mut self) -> BTreeMap<PlayerId, Vec<Order>> {
        let orders = self.pending_ai_orders().clone();
        orders
            .into_iter()
            .filter(|(id, _)| self.is_training_seat(*id))
            .collect()
    }

    /// Training mode: compute this turn's AI orders and start an incremental battle search for
    /// training seats. Idempotent within a turn; returns `None` when no training seat is active
    /// or the game is finished.
    pub fn begin_training_run(
        &mut self,
        cap_ms: u64,
    ) -> Option<legatum_ai::training::TrainingProgress> {
        if !self.has_training() || self.state.finished {
            return None;
        }
        let turn = self.state.turn;
        if let AiPlanState::Searching { basis, run, .. } = &self.ai_plan
            && basis.turn == turn
        {
            return Some(run.progress());
        }
        let (basis, orders) = self.compute_ready_plan();
        let normal: BTreeMap<PlayerId, Vec<Order>> = orders
            .iter()
            .filter(|(id, _)| self.is_training_seat(**id))
            .map(|(id, o)| (*id, o.clone()))
            .collect();
        let cfg = legatum_ai::training::TrainingConfig {
            cap_ms,
            ..Default::default()
        };
        let run = Box::new(legatum_ai::training::TrainingRun::new(
            &self.state,
            normal,
            &cfg,
        ));
        let progress = run.progress();
        self.ai_plan = AiPlanState::Searching { basis, orders, run };
        Some(progress)
    }

    /// Run up to `max_rollouts` rollouts on this turn's active training search.
    pub fn step_training_run(
        &mut self,
        max_rollouts: usize,
        elapsed_ms: u64,
    ) -> Option<legatum_ai::training::TrainingProgress> {
        let turn = self.state.turn;
        let AiPlanState::Searching { basis, run, .. } = &mut self.ai_plan else {
            return None;
        };
        if basis.turn != turn {
            return None;
        }
        run.step(max_rollouts, elapsed_ms);
        Some(run.progress())
    }

    /// Finish this turn's active training search, apply the searched orders to the ready plan,
    /// and return the training result (or `None` if no search is active for this turn).
    pub fn finish_training_run(
        &mut self,
        elapsed_ms: u64,
    ) -> Result<Option<legatum_ai::training::TrainingResult>, String> {
        let turn = self.state.turn;
        match std::mem::replace(&mut self.ai_plan, AiPlanState::Idle) {
            AiPlanState::Searching { basis, orders, run } if basis.turn == turn => {
                let result = run.finish(elapsed_ms);
                self.ai_plan = AiPlanState::Ready { basis, orders };
                self.apply_training(&result)?;
                Ok(Some(result))
            }
            other => {
                if other.is_for_turn(turn) {
                    self.ai_plan = other;
                }
                Ok(None)
            }
        }
    }

    /// Play the searched orders for this turn's training seats, and start tracking the
    /// searched engagements' outcomes. A result for another turn is refused.
    pub fn apply_training(
        &mut self,
        result: &legatum_ai::training::TrainingResult,
    ) -> Result<(), String> {
        let turn = self.state.turn;
        if result.turn != turn {
            return Err(format!(
                "training result for turn {}, game is on turn {turn}",
                result.turn
            ));
        }
        let seats: Vec<PlayerId> = result
            .orders
            .keys()
            .copied()
            .filter(|id| self.is_training_seat(*id))
            .collect();
        let (basis, mut orders) = self.compute_ready_plan();
        for id in seats {
            orders.insert(id, result.orders[&id].clone());
        }
        self.ai_plan = AiPlanState::Ready { basis, orders };
        self.outcomes.open(&result.records);
        Ok(())
    }

    /// The AI orders to resolve this turn with: the pending ones (training) or fresh ones.
    pub fn take_ai_orders(&mut self) -> OrderMap {
        self.compute_ready_plan().1
    }

    /// Orders for every alive AI player, each computed from that player's own view.
    pub fn ai_orders(&mut self) -> OrderMap {
        self.plan_seats(&OrderMap::new(), usize::MAX)
    }

    /// Orders for up to `limit` alive AI seats that `done` has no orders for, in seat order.
    fn plan_seats(&mut self, done: &OrderMap, limit: usize) -> OrderMap {
        let state = &self.state;
        let mut caches = std::mem::take(&mut self.view_caches);
        // Each alive AI seat with its brain and view cache, in seat order.
        let mut seats: Vec<_> = self
            .brains
            .iter_mut()
            .filter(|(id, _)| state.player(**id).alive && !done.contains_key(id))
            .take(limit)
            .map(|(id, (_, brain))| (*id, brain, caches.remove(id).unwrap_or_default()))
            .collect();
        if seats.is_empty() {
            self.view_caches = caches;
            return OrderMap::new();
        }
        // Shared by every seat's view of this state.
        let public = legatum_core::public_view(state);
        let plan =
            |(id, brain, cache): &mut (PlayerId, &mut Box<dyn Brain>, legatum_core::ViewCache)| {
                let start = clock_ms();
                // AI seats' views are never shown: build only what decisions read.
                let view = legatum_core::player_view_cached(
                    state,
                    *id,
                    &public,
                    legatum_core::ViewDetail::Decisions,
                    cache,
                );
                let searches = brain.search_events().len();
                let orders = brain.orders(&view);

                let timing = (
                    clock_ms() - start,
                    cfg!(feature = "seat-timing") && brain.search_events().len() > searches,
                );
                (*id, orders, timing)
            };
        // Each seat decides from its own view and its own brain, so seats can plan at once;
        // orders are still gathered by seat id. Native only, and only outside a rayon worker:
        // batch simulations already run one game per core.
        #[cfg(not(target_arch = "wasm32"))]
        let orders: Vec<_> = if seats.len() > 1 && rayon::current_thread_index().is_none() {
            use rayon::prelude::*;
            seats.par_iter_mut().map(plan).collect()
        } else {
            seats.iter_mut().map(plan).collect()
        };
        #[cfg(target_arch = "wasm32")]
        let orders: Vec<_> = seats.iter_mut().map(plan).collect();
        for (id, _, cache) in seats {
            caches.insert(id, cache);
        }
        self.view_caches = caches;
        if cfg!(feature = "seat-timing") {
            // Seats planned ahead were timed in earlier calls this turn.
            if done.is_empty() {
                self.last_seat_ms.clear();
            }
            self.last_seat_ms.extend(
                orders
                    .iter()
                    .map(|(id, _, (ms, searched))| (*id, *ms, *searched)),
            );
        }
        orders.into_iter().map(|(id, o, _)| (id, o)).collect()
    }

    /// Resolve one turn with the given orders. Returns the turn report.
    pub fn step(&mut self, orders: &OrderMap) -> Vec<Event> {
        let turn = self.state.turn;
        let mut effective = orders.clone();
        for player in self.state.players.iter().filter(|p| p.alive) {
            let unit_ids: Vec<_> = self
                .state
                .units
                .values()
                .filter(|u| {
                    u.owner == player.id
                        && u.standing_order == Some(legatum_core::StandingOrder::AutoFire)
                })
                .map(|u| u.id)
                .collect();
            let toggles: Vec<_> = effective
                .get(&player.id)
                .into_iter()
                .flatten()
                .filter_map(|o| match o {
                    Order::SetAutoFire {
                        unit,
                        enabled: true,
                        ..
                    } => Some(*unit),
                    _ => None,
                })
                .collect();
            if unit_ids.is_empty() && toggles.is_empty() {
                continue;
            }
            let view = legatum_core::player_view(&self.state, player.id);
            let os = effective.entry(player.id).or_default();
            for id in unit_ids {
                if os
                    .iter()
                    .any(|o| legatum_core::rules::units::order_unit(o) == Some(id))
                {
                    continue;
                }
                let u = &self.state.units[&id];
                if legatum_core::rules::occupation::lock(&self.state, u).is_some()
                    || !self
                        .state
                        .cities
                        .values()
                        .any(|c| c.owner == player.id && c.pos == u.pos)
                {
                    os.push(Order::SetAutoFire {
                        unit: id,
                        enabled: false,
                        target: None,
                    });
                    continue;
                }
                if let Some(target) = legatum_ai::automatic_garrison_target(&view, id) {
                    os.push(Order::RangedAttack { unit: id, target });
                }
            }
            for order in os {
                if let Order::SetAutoFire {
                    unit,
                    enabled: true,
                    target,
                } = order
                {
                    *target = legatum_ai::automatic_garrison_target(&view, *unit);
                }
            }
        }
        if self.state.setup.rule_experiments.campaigns {
            for p in self.state.players.iter().filter(|p| p.alive) {
                if p.campaigns.is_empty()
                    && !effective.get(&p.id).is_some_and(|os| {
                        os.iter().any(|o| {
                            matches!(o, Order::SetCampaign { .. } | Order::CampaignReport { .. })
                        })
                    })
                {
                    continue;
                }
                let os = effective.entry(p.id).or_default();
                os.retain(|o| !matches!(o, Order::CampaignReport { .. }));
                let view = legatum_core::player_view(&self.state, p.id);
                crate::campaigns::expand(&view, os);
            }
        }
        for os in effective.values_mut() {
            os.retain(|o| !matches!(o, Order::WarGoalReport { .. }));
        }
        if self.state.setup.rule_experiments.campaigns {
            for p in self.state.players.iter().filter(|p| p.alive) {
                let os = effective.entry(p.id).or_default();
                if p.war_goal.is_none() && !os.iter().any(|o| matches!(o, Order::SetWarGoal { .. }))
                {
                    continue;
                }
                let view = legatum_core::player_view(&self.state, p.id);
                crate::war_goals::expand(&view, os);
            }
        }
        let (next, events, alliance_upkeep) =
            legatum_core::rules::resolve_turn_with_upkeep(&self.state, &effective);
        self.state = next;
        self.last_alliance_upkeep = alliance_upkeep;
        self.ai_plan = AiPlanState::Idle;
        self.invalidate_state_hash();
        if let Some(history) = &mut self.history {
            let hash = self.state.hash();
            self.cached_hash.set(Some(hash));
            history.observe_with_hash(turn, &effective, &self.state, hash);
        }
        self.last_orders = effective;
        events
    }

    /// The orders the last `step` resolved: the given orders plus the shot of each unit on
    /// `AutoFire`. A recording of the game must hold these to replay.
    pub fn last_orders(&self) -> &OrderMap {
        &self.last_orders
    }

    /// Resume a won single-player game after victory ("One more turn").
    pub fn continue_after_victory(&mut self) -> Result<(), String> {
        self.state.continue_after_victory()?;
        self.invalidate_state_hash();
        self.ai_plan = AiPlanState::Idle;
        Ok(())
    }

    /// End the game now, at the players' request ("End game"). Its archive closes as abandoned, so
    /// nobody counts it as a draw.
    pub fn end_early(&mut self) -> Result<(), String> {
        self.state.end_early()?;
        self.invalidate_state_hash();
        self.ai_plan = AiPlanState::Idle;
        if let Some(history) = &mut self.history {
            history.stop("abandoned");
        }
        Ok(())
    }

    pub fn save_json(&self) -> String {
        let mut value = crate::json::state_to_value(&self.state);
        if let Some(history) = &self.history {
            value["archive"] = serde_json::to_value(history).expect("archive JSON");
        }
        let memories = self.pre_plan_memories();
        if !memories.is_empty() {
            value["ai_opponent_memory"] =
                serde_json::to_value(memories).expect("AI opponent memory JSON");
        }
        value.to_string()
    }

    pub fn from_save_json(
        save: &str,
        brain_for: impl Fn(PlayerId) -> BrainKind,
    ) -> Result<Self, String> {
        crate::json::check_json_size(save)?;
        let mut value: serde_json::Value = serde_json::from_str(save).map_err(|e| e.to_string())?;
        // Take the session's own fields off the tree; the rest is the engine state, decoded from
        // this same tree rather than by parsing the text a second time.
        let (archive, opponent_memory) = match value.as_object_mut() {
            Some(fields) => (
                fields.remove("archive"),
                fields.remove("ai_opponent_memory"),
            ),
            None => (None, None),
        };
        let state = crate::json::state_from_value(value, true)?;
        let archive = archive
            .map(|v| {
                let recording: crate::history::Recording =
                    serde_json::from_value(v).map_err(|e| format!("invalid saved archive: {e}"))?;
                recording.validate()?;
                Ok::<_, String>(recording)
            })
            .transpose()?;
        let mut session = Self::from_state(state, brain_for);
        // Brains with no assessment history learn from their next view.
        if let Some(value) = opponent_memory {
            let memories: BTreeMap<PlayerId, legatum_ai::OpponentMemory> =
                serde_json::from_value(value)
                    .map_err(|e| format!("invalid saved AI opponent memory: {e}"))?;
            for (id, memory) in memories {
                if let Some((_, brain)) = session.brains.get_mut(&id) {
                    brain.restore_opponent_memory(memory);
                }
            }
        }
        if let Some(history) = archive.filter(|h| h.compatible().is_ok()) {
            let hash = history
                .tape
                .turns
                .last()
                .map(|t| t.hash.clone())
                .unwrap_or_else(|| history.tape.initial_hash.to_string());
            // A post-victory continued game freezes its archive at the victory turn, so later
            // continued turns advance the state hash past the finalized archive's last turn.
            let frozen_at_victory =
                session.state.continued_after_victory && history.metadata.finished_at.is_some();
            // Ending a game early changes the state after its last recorded turn: check that turn's.
            let recorded = if session.state.ended_early() {
                let mut state = session.state.clone();
                state.finished = false;
                state.hash()
            } else {
                session.state.hash()
            };
            if (!frozen_at_victory && hash != recorded.to_string())
                || history.tape.setup != session.state.setup
            {
                return Err("saved archive does not match game state".into());
            }
            session.history = Some(history);
        }
        Ok(session)
    }
}

/// Save before the first battle search instead of assuming a war is still active on turn 60.
/// Seat zero becomes human in the host replay, so another seat must be fighting.
#[cfg(test)]
pub(crate) fn live_normal_battle() -> Session {
    let mut setup = GameSetup::all_ai(7_100_012);
    setup.players.truncate(4);
    setup.width = 40;
    setup.height = 26;
    for p in &mut setup.players {
        p.difficulty = AiDifficulty::Normal;
    }
    let mut warmup = Session::new_with_normal_search(
        &setup,
        |_| BrainKind::Scripted,
        legatum_ai::search::SearchConfig::fast_normal(),
    );
    warmup.history = None;
    for _ in 0..60 {
        warmup.plan_all_seats();
        if warmup.brains.iter().any(|(id, (_, brain))| {
            *id != PlayerId(0)
                && brain
                    .search_events()
                    .iter()
                    .any(|e| e.trigger == "joint_tactics")
        }) {
            return warmup;
        }
        let orders = warmup.take_ai_orders();
        warmup.step(&orders);
    }
    panic!("no battle search for a non-host seat in the first 60 turns");
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::resolve_turn;
    use std::sync::{Arc, Mutex};

    /// Notes, for each view it is handed, whether the charts' record came with it.
    struct HistorySpy(Arc<Mutex<Vec<bool>>>);

    impl Brain for HistorySpy {
        fn plan(&mut self, view: &legatum_core::PlayerView) -> Vec<Order> {
            self.0.lock().unwrap().push(view.history.is_some());
            Vec::new()
        }
        fn suggest_deal_gold_with_food(
            &self,
            view: &legatum_core::PlayerView,
            _: legatum_core::TeamId,
            _: legatum_core::diplomacy::TreatyKind,
            _: i32,
            _: &[legatum_core::diplomacy::ResourceTerm],
            _: i32,
            _: i32,
            _: i32,
        ) -> legatum_ai::DealSuggestion {
            self.0.lock().unwrap().push(view.history.is_some());
            legatum_ai::DealSuggestion::Unavailable
        }
    }

    #[test]
    fn players_get_the_charts_and_no_brain_does() {
        let mut setup = GameSetup::standard(
            7,
            [
                legatum_core::Faction::Athens,
                legatum_core::Faction::Byzantium,
            ],
        );
        setup.deals = true;
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        let (me, ai) = (PlayerId(0), PlayerId(2));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let spy = || Box::new(HistorySpy(seen.clone()));
        session.state = legatum_core::resolve_turn(&session.state, &OrderMap::new()).0;
        let mut full = legatum_core::player_view(&session.state, me);
        assert!(full.history.take().is_some());
        // The record is gone, and so is what the seat could not know about empires it has not
        // met (`view::unmet`). A brain reads everything else as before.
        legatum_core::hide_unmet(&mut full);
        assert_eq!(legatum_core::ai_view(&session.state, me), full);

        // An AI seat's turn, a deal it prices for a player, and an absent player's stand-in.
        session.brains.get_mut(&ai).unwrap().1 = spy();
        session.stand_ins.insert(me, spy());
        session.plan_seats(&OrderMap::new(), 1);
        crate::suggest_deal_with_resources(
            &session,
            me,
            ai,
            legatum_core::diplomacy::TreatyKind::OpenBorders,
            0,
            &[],
            0,
        );
        session.stand_in_orders(me);
        assert_eq!(*seen.lock().unwrap(), [false; 3]);
    }

    #[test]
    fn a_stand_in_never_orders_war_or_treaties() {
        let team = legatum_core::TeamId(1);
        assert!(!stand_in_may_order(&Order::DeclareWar {
            against: team,
            breach: false,
        }));
        assert!(!stand_in_may_order(&Order::RespondToProposal {
            proposal: legatum_core::diplomacy::ProposalId(1),
            accept: true,
            explanation: None,
        }));
        assert!(stand_in_may_order(&Order::SetResearch {
            tech: legatum_core::TechId::Masonry,
        }));
        // Whatever Normal plans for an absent seat, none of it is diplomacy.
        let setup = GameSetup::standard(
            51,
            [legatum_core::Faction::Athens, legatum_core::Faction::India],
        );
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        for _ in 0..20 {
            let mut orders = session.ai_orders();
            let stood = session.stand_in_orders(PlayerId(1));
            assert!(!stood.is_empty() && stood.iter().all(stand_in_may_order));
            orders.insert(PlayerId(1), stood);
            session.step(&orders);
        }
    }

    #[test]
    fn saved_auto_fire_uses_the_ai_target_and_holds_without_orders() {
        use legatum_core::{Faction, UnitKind};
        check_saved_auto_fire(Faction::Athens, UnitKind::Archer);
        check_saved_auto_fire(Faction::Mongols, UnitKind::Cataphract);
    }

    fn check_saved_auto_fire(faction: legatum_core::Faction, kind: legatum_core::UnitKind) {
        let setup = GameSetup::standard(51, [faction, legatum_core::Faction::India]);
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        let me = PlayerId(0);
        let city_pos = session
            .state
            .cities
            .values()
            .find(|c| c.owner == me)
            .unwrap()
            .pos;
        let bow = legatum_core::game::spawn_unit(&mut session.state, me, kind, city_pos);
        let mut session = Session::from_state(session.state, |_| BrainKind::Scripted);
        session.step(&OrderMap::from([(
            me,
            vec![Order::SetAutoFire {
                unit: bow,
                enabled: true,
                target: None,
            }],
        )]));
        assert_eq!(
            session.state.units[&bow].standing_order,
            Some(legatum_core::StandingOrder::AutoFire)
        );
        assert!(!session.state.units[&bow].needs_orders);

        let mut state = session.state;
        let target = city_pos
            .neighbors()
            .into_iter()
            .find(|h| state.map.get(*h).is_some() && !state.units.values().any(|u| u.pos == *h))
            .unwrap();
        state.map.get_mut(target).unwrap().terrain = legatum_core::Terrain::Grassland;
        let enemy = PlayerId(2);
        legatum_core::game::spawn_unit(&mut state, enemy, legatum_core::UnitKind::Spearman, target);
        let mine = state.team_of(me);
        let theirs = state.team_of(enemy);
        state
            .diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| (r.a == mine && r.b == theirs) || (r.a == theirs && r.b == mine))
            .unwrap()
            .state = legatum_core::diplomacy::RelationState::War;
        let before = state.clone();
        let mut session = Session::from_state(state, |_| BrainKind::Scripted);
        let events = session.step(&OrderMap::new());
        let shots = |events: &[Event]| {
            events
                .iter()
                .filter(|e| {
                    matches!(e, Event::Battle { attacker, ranged: true, .. } if attacker.unit() == Some(bow))
                })
                .count()
        };
        assert_eq!(shots(&events), 1);
        assert!(
            session.last_orders()[&me]
                .iter()
                .any(|o| matches!(o, Order::RangedAttack { unit, .. } if *unit == bow))
        );
        assert_eq!(
            resolve_turn(&before, session.last_orders()).0.hash(),
            session.state.hash()
        );
        assert_ne!(
            resolve_turn(&before, &OrderMap::new()).0.hash(),
            session.state.hash()
        );
        assert_eq!(session.state.units[&bow].pos, city_pos);
        assert_eq!(
            session.state.units[&bow].standing_order,
            Some(legatum_core::StandingOrder::AutoFire)
        );
        assert!(!session.state.units[&bow].needs_orders);

        let events = session.step(&OrderMap::from([(
            me,
            vec![Order::SetAutoFire {
                unit: bow,
                enabled: false,
                target: None,
            }],
        )]));
        assert_eq!(shots(&events), 0);
        assert_eq!(session.state.units[&bow].standing_order, None);
    }

    /// A 1v1 on a small map: seat 0 plain Normal, seat 1 Normal (+Search when `search`). The seed is
    /// one where the search seat searches early; AI changes can move that, so this seed was
    /// rechecked after the 2026-12-30 mission trees.
    fn duel_setup(search: bool) -> GameSetup {
        let mut setup = GameSetup::all_ai(7_100_024);
        setup.players.truncate(2);
        (setup.width, setup.height) = (40, 26);
        for p in &mut setup.players {
            p.difficulty = AiDifficulty::Normal;
        }
        setup.players[1].search = search;
        // Without camps the two empires meet and fight by T171; with Modern-era raiders
        // (rules 80) this seed's only war no longer happens within 400 turns.
        setup.barbarians = false;
        setup
    }

    fn play(session: &mut Session, turns: u32) {
        for _ in 0..turns {
            let orders = session.ai_orders();
            session.step(&orders);
        }
    }

    #[test]
    fn search_flag_is_omitted_when_off_and_round_trips_when_on() {
        let plain = duel_setup(false);
        assert!(
            !serde_json::to_string(&plain).unwrap().contains("search"),
            "an off flag must leave saves and hashes unchanged"
        );
        let json = serde_json::to_string(&duel_setup(true)).unwrap();
        assert!(json.contains("\"search\":true"));
        let back: GameSetup = serde_json::from_str(&json).unwrap();
        assert_eq!(back, duel_setup(true));
        // A setup from before the flag existed reads as off.
        let old: GameSetup = serde_json::from_str(&serde_json::to_string(&plain).unwrap()).unwrap();
        assert!(old.players.iter().all(|p| !p.search));
    }

    #[test]
    fn normal_seat_plays_the_search_stack_and_replays_exactly() {
        let setup = duel_setup(false);
        let run = |setup: &GameSetup| {
            let mut s = Session::new(setup, |_| BrainKind::Scripted);
            play(&mut s, 40);
            s.state.hash()
        };
        let normal_hash = run(&setup);
        assert_eq!(
            normal_hash,
            run(&setup),
            "default Normal (search stack) must replay deterministically"
        );
        // Plain ScriptedBrain without the search stack should diverge from default Normal.
        let mut plain_state = legatum_core::new_game(&setup);
        let mut plain_brains: BTreeMap<_, Box<dyn Brain>> = plain_state
            .players
            .iter()
            .map(|p| {
                let seed = brain_seed(setup.seed, p.id);
                let b: Box<dyn Brain> = Box::new(ScriptedBrain::with_difficulty(
                    p.faction,
                    seed,
                    p.id,
                    setup.players[p.id.0 as usize].difficulty,
                ));
                (p.id, b)
            })
            .collect();
        for _ in 0..40 {
            let orders: OrderMap = plain_brains
                .iter_mut()
                .map(|(&pid, b)| {
                    let view = legatum_core::player_view(&plain_state, pid);
                    (pid, b.orders(&view))
                })
                .collect();
            plain_state = legatum_core::resolve_turn(&plain_state, &orders).0;
        }
        assert_ne!(
            normal_hash,
            plain_state.hash(),
            "default Normal must run the search stack, not plain ScriptedBrain"
        );
    }

    #[test]
    fn a_training_seat_plays_normal_with_its_battles_searched_and_replays_exactly() {
        use legatum_ai::training::{TrainingConfig, search_turn};
        let cfg = TrainingConfig {
            rollouts: 4,
            screen: 2,
            horizon: 3,
            max_passes: 1,
            max_battles: 1,
            cap_ms: 0,
            ..TrainingConfig::default()
        };
        let mut a = Session::new(&duel_setup(true), |_| BrainKind::Scripted);
        let mut b = Session::new(&duel_setup(true), |_| BrainKind::Scripted);
        assert!(a.is_training_seat(PlayerId(1)));
        assert!(!a.is_training_seat(PlayerId(0)));
        // The flagged seat is plain Normal: its unsearched orders match a plain Normal game's.
        let mut plain = Session::new(&duel_setup(false), |_| BrainKind::Scripted);
        assert_eq!(a.pending_ai_orders().clone(), plain.ai_orders());
        let turn = |s: &mut Session| {
            let normal = s.training_normal_orders();
            let r = search_turn(&s.state, normal, &cfg, || 0, |_| {});
            s.apply_training(&r).unwrap();
            let orders = s.take_ai_orders();
            s.step(&orders);
            (orders, r.records.len())
        };
        let mut searched = 0;
        let mut after = 0;
        while !a.state.finished && a.state.turn < 400 && after < 5 {
            let (oa, n) = turn(&mut a);
            let (ob, _) = turn(&mut b);
            assert_eq!(oa, ob, "turn {}", a.state.turn);
            assert_eq!(a.state.hash(), b.state.hash());
            searched += n;
            if searched > 0 {
                after += 1;
            }
        }
        assert!(
            searched > 0,
            "the training seat must have fought within 400 turns"
        );
    }

    fn neighboring_normal_session() -> Session {
        use legatum_core::{
            Faction, Hex, Terrain, UnitKind, game, rules::cities::found_city, state::Map,
        };
        let mut setup = GameSetup::all_ai(5400001);
        setup.players.truncate(2);
        setup.width = 20;
        setup.height = 14;
        setup.barbarians = false;
        setup.players[0].faction = Faction::Mongols;
        setup.players[1].faction = Faction::Sparta;
        for player in &mut setup.players {
            player.difficulty = AiDifficulty::Normal;
        }
        let mut state = game::blank_game(&setup, Map::new(20, 14, Terrain::Plains));
        for (seat, position) in [(0, Hex::new(3, 5)), (1, Hex::new(8, 5))] {
            let settler = game::spawn_unit(&mut state, PlayerId(seat), UnitKind::Settler, position);
            found_city(&mut state, settler, &mut Vec::new()).unwrap();
        }
        game::spawn_unit(&mut state, PlayerId(0), UnitKind::Scout, Hex::new(5, 5));
        game::spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, Hex::new(6, 5));
        // A hand-built state records contact only when a turn resolves; these two already see each other.
        if let Some(d) = &mut state.diplomacy {
            d.meet(legatum_core::TeamId(0), legatum_core::TeamId(1));
        }
        let mut session = Session::from_state(state, |_| BrainKind::Scripted);
        // Hand-built state has no generated-map archive; this tests the actual session save path.
        session.history = None;
        session
    }

    #[test]
    fn scripted_opponent_memory_survives_every_turn_save_load_and_assessment_cadence() {
        let mut uninterrupted = neighboring_normal_session();
        let mut resumed =
            Session::from_save_json(&uninterrupted.save_json(), |_| BrainKind::Scripted).unwrap();
        resumed.history = None;
        let mut saw_cached_assessment = false;
        let mut saw_refreshed_assessment = false;
        for _ in 0..12 {
            let turn = uninterrupted.state.turn;
            let expected = uninterrupted.ai_orders();
            // Save before planning, then restore before every decision including first contact.
            resumed =
                Session::from_save_json(&resumed.save_json(), |_| BrainKind::Scripted).unwrap();
            resumed.history = None;
            let actual = resumed.ai_orders();
            assert_eq!(expected, actual, "orders after reload on turn {turn}");
            for player in &uninterrupted.state.players {
                let memory = uninterrupted.brain(player.id).unwrap().opponent_memory();
                assert_eq!(memory, resumed.brain(player.id).unwrap().opponent_memory());
                let memory = memory.unwrap();
                for rival in memory.assessments.rivals.values() {
                    saw_cached_assessment |= rival.assessed_turn < turn;
                    saw_refreshed_assessment |= rival.assessed_turn > rival.first_contact_turn;
                }
            }
            let me = uninterrupted
                .brain(PlayerId(0))
                .unwrap()
                .opponent_memory()
                .unwrap();
            assert!(
                !me.assessments.rivals.is_empty(),
                "fixture must make actual contact"
            );
            assert!(
                !me.switches.is_empty(),
                "fixture must exercise persisted adaptation"
            );
            // A second reload after planning also retains the exact snapshot and orders.
            let mut after_plan =
                Session::from_save_json(&resumed.save_json(), |_| BrainKind::Scripted).unwrap();
            assert_eq!(after_plan.ai_orders(), actual);
            uninterrupted.step(&expected);
            resumed.step(&actual);
            assert_eq!(uninterrupted.state.hash(), resumed.state.hash());
        }
        assert!(saw_cached_assessment, "must cross turns between refreshes");
        assert!(
            saw_refreshed_assessment,
            "must cross assessment refresh cadence"
        );
    }

    #[test]
    fn legacy_save_without_opponent_memory_loads_and_invalid_memory_is_rejected() {
        let mut session = neighboring_normal_session();
        session.ai_orders();
        let mut value: serde_json::Value = serde_json::from_str(&session.save_json()).unwrap();
        assert!(
            value
                .as_object_mut()
                .unwrap()
                .remove("ai_opponent_memory")
                .is_some()
        );
        let legacy = Session::from_save_json(&value.to_string(), |_| BrainKind::Scripted).unwrap();
        assert_eq!(legacy.state.hash(), session.state.hash());
        assert!(
            legacy
                .brain(PlayerId(0))
                .unwrap()
                .opponent_memory()
                .unwrap()
                .assessments
                .rivals
                .is_empty()
        );
        value["ai_opponent_memory"] = serde_json::json!({"0": "invalid"});
        let result = Session::from_save_json(&value.to_string(), |_| BrainKind::Scripted);
        assert!(matches!(result, Err(error) if error.contains("invalid saved AI opponent memory")));
    }

    #[test]
    fn save_round_trips_to_identical_text_and_state_hash() {
        let mut session = scripted_game(5, 8);
        session.ai_orders();
        let saved = session.save_json();
        // The text the save path wrote before it reused the state's JSON tree.
        let mut before: serde_json::Value =
            serde_json::from_str(&crate::json::state_to_json(&session.state)).unwrap();
        before["archive"] = serde_json::to_value(session.history.as_ref().unwrap()).unwrap();
        let memories: BTreeMap<_, _> = session
            .brains
            .iter()
            .filter_map(|(id, (_, brain))| brain.opponent_memory().map(|m| (*id, m)))
            .collect();
        assert!(!memories.is_empty(), "fixture must save opponent memory");
        before["ai_opponent_memory"] = serde_json::to_value(memories).unwrap();
        assert_eq!(saved, before.to_string());
        let loaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert_eq!(loaded.state, session.state);
        assert_eq!(loaded.state.hash(), session.state.hash());
        assert_eq!(loaded.history, session.history);
        assert_eq!(loaded.save_json(), saved);
    }

    fn scripted_game(seed: u64, turns: u32) -> Session {
        let mut session = Session::new(&GameSetup::all_ai(seed), |_| BrainKind::Scripted);
        play(&mut session, turns);
        session
    }

    #[test]
    fn planning_ai_seats_ahead_a_seat_at_a_time_plays_the_same_game() {
        let mut plain = scripted_game(7_100_021, 0);
        let mut ahead = scripted_game(7_100_021, 0);
        let seats = ahead.brains.len();
        assert!(seats > 2, "the test needs several AI seats");
        for turn in 0..25 {
            // Plan some seats ahead, all of them, or none: End Turn must not care which.
            let steps = match turn % 3 {
                0 => seats + 2,
                1 => 2,
                _ => 0,
            };
            let mut left = seats;
            for _ in 0..steps {
                let now = ahead.plan_ahead();
                assert!(now <= left, "a step never adds seats to plan");
                left = now;
            }
            if steps > seats {
                assert_eq!(left, 0);
            }
            let want = plain.ai_orders();
            let got = ahead.take_ai_orders();
            assert_eq!(got, want, "turn {turn}");
            plain.step(&want);
            ahead.step(&got);
            assert_eq!(ahead.state_hash(), plain.state_hash(), "turn {turn}");
        }
    }

    #[test]
    fn adopting_a_turn_planned_from_the_save_plays_the_same_game() {
        fn sendable<T: Send>(_: &T) {}
        let mut plain = scripted_game(7_100_022, 0);
        // Loaded from the same save, so the archive's game id and start time match too.
        let mut adopted =
            Session::from_save_json(&plain.save_json(), |_| BrainKind::Scripted).unwrap();
        for turn in 0..12 {
            // Odd turns plan from a save, even turns from the state and memory handed over.
            let planner = if turn % 2 == 1 {
                let mut planner =
                    Session::from_save_json(&adopted.save_json(), |_| BrainKind::Scripted).unwrap();
                planner.plan_all_seats();
                planner
            } else {
                let source = adopted.plan_source();
                sendable(&source);
                std::thread::spawn(move || Session::planned_from(source))
                    .join()
                    .unwrap()
            };
            sendable(&planner);
            assert!(adopted.adopt_planned(planner), "turn {turn}");
            let want = plain.ai_orders();
            let got = adopted.take_ai_orders();
            assert_eq!(got, want, "turn {turn}");
            plain.step(&want);
            adopted.step(&got);
            assert_eq!(adopted.save_json(), plain.save_json(), "turn {turn}");
        }
        // A plan from another state is refused.
        let mut stale =
            Session::from_save_json(&plain.save_json(), |_| BrainKind::Scripted).unwrap();
        stale.plan_all_seats();
        let orders = plain.ai_orders();
        plain.step(&orders);
        assert!(!plain.adopt_planned(stale));
    }

    #[test]
    fn game_history_has_one_entry_per_turn_survives_saves_and_is_deterministic() {
        use legatum_core::history::Chronicle;
        let session = scripted_game(31, 60);
        let h = &session.state.history;
        assert_eq!(session.state.turn, 61);
        assert_eq!(h.first_turn, 1);
        assert_eq!(h.empires.len(), session.state.players.len());
        for e in &h.empires {
            for len in [
                e.vp.len(),
                e.cities.len(),
                e.population.len(),
                e.science.len(),
                e.gold.len(),
                e.army.len(),
                e.techs.len(),
                e.era.len(),
                e.production.len(),
                e.territory.len(),
            ] {
                assert_eq!(len, 60);
            }
        }
        for p in &session.state.players {
            let founded = h
                .chronicle
                .iter()
                .any(|c| matches!(c, Chronicle::Founded { player, .. } if *player == p.id));
            assert!(
                founded || !p.alive,
                "{} is alive and never founded a city",
                p.name
            );
        }
        // The history agrees with the telemetry the archive recorded for the same turns.
        let recording = session.history.as_ref().unwrap();
        for (i, frame) in recording.telemetry.iter().skip(1).enumerate() {
            for (e, p) in h.empires.iter().zip(&frame.players) {
                assert_eq!(
                    (e.vp[i], e.cities[i], e.gold[i], e.techs[i]),
                    (p.vp, p.cities, p.gold, p.techs)
                );
            }
        }
        // Saving and loading keeps the history and the state exactly.
        let resumed =
            Session::from_save_json(&session.save_json(), |_| BrainKind::Scripted).unwrap();
        assert_eq!(resumed.state.history, session.state.history);
        assert_eq!(resumed.state.hash(), session.state.hash());
        // A compatible archive is kept as it was (its tape hashes include the history), not rebuilt.
        assert_eq!(
            resumed.history.as_ref().unwrap().metadata.game_id,
            recording.metadata.game_id
        );
        // The same seed gives the same history.
        assert_eq!(scripted_game(31, 60).state.history, session.state.history);
    }

    #[test]
    fn brain_seeds_differ_per_player_and_game() {
        let a = brain_seed(1, PlayerId(0));
        assert_eq!(a, brain_seed(1, PlayerId(0)));
        assert_ne!(a, brain_seed(1, PlayerId(1)));
        assert_ne!(a, brain_seed(2, PlayerId(0)));
    }

    #[test]
    fn adopt_planned_rejects_profile_revision_and_memory_mismatches_without_mutating() {
        let mut live = neighboring_normal_session();
        // Advance a few turns so OpponentMemory has live assessments, switches, and commitments.
        play(&mut live, 6);
        let seat0 = PlayerId(0);
        let original_save = live.save_json();
        let original_mem = live.brain(seat0).unwrap().opponent_memory().unwrap();
        assert!(
            !original_mem.assessments.rivals.is_empty(),
            "fixture must carry populated OpponentMemory"
        );

        // 1. SearchConfig / profile mismatch (in_app search and fast_normal vs live_normal).
        let mut diff_profile = Session::planned_from(live.plan_source());
        let mut alt_planner =
            Session::from_save_json(&live.save_json(), |_| BrainKind::Scripted).unwrap();
        let seed0 = brain_seed(live.state.setup.seed, seat0);
        let mut live_brain = ScriptedBrain::with_difficulty(
            live.state.player(seat0).faction,
            seed0,
            seat0,
            AiDifficulty::Normal,
        );
        live_brain.restore_opponent_memory(original_mem.clone());
        alt_planner.replace_brain(
            seat0,
            Box::new(legatum_ai::search::SearchBrain::new(
                live_brain,
                legatum_ai::search::SearchConfig::in_app(live.state.players.len()),
            )),
        );
        alt_planner.plan_all_seats();
        assert!(!live.adopt_planned(alt_planner));
        assert_eq!(live.save_json(), original_save);

        // 1b. Asymmetric compute budget mismatch: Fast Normal (`jtd=0`) and non-air `jtd=3`
        //     planners must both be rejected by a Live Normal (`jtd=3 + jta`) live session without
        //     mutating state.
        let mut fast_planner =
            Session::from_save_json(&live.save_json(), |_| BrainKind::Scripted).unwrap();
        fast_planner.set_normal_search_config(legatum_ai::search::SearchConfig::fast_normal());
        fast_planner.plan_all_seats();
        assert!(!live.adopt_planned(fast_planner));
        assert_eq!(live.save_json(), original_save);

        let mut no_air_planner =
            Session::from_save_json(&live.save_json(), |_| BrainKind::Scripted).unwrap();
        no_air_planner
            .set_hard_search_spec("k=0,jt,jtd=3,vf,wp")
            .unwrap();
        no_air_planner.plan_all_seats();
        assert!(!live.adopt_planned(no_air_planner));
        assert_eq!(live.save_json(), original_save);

        // 2. Stateful brains returning `plan_profile() == None` (e.g. Proxy / HumanPlaybookV7Brain)
        //    must always be refused by `adopt_planned` without mutating the live session.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut proxy_live = Session::from_state(live.state.clone(), |id| {
                if id == seat0 {
                    BrainKind::Proxy
                } else {
                    BrainKind::Scripted
                }
            });
            assert!(proxy_live.brain(seat0).unwrap().plan_profile().is_none());
            let proxy_save_before = proxy_live.save_json();
            let proxy_planner = Session::planned_from(proxy_live.plan_source());
            assert!(!proxy_live.adopt_planned(proxy_planner));
            assert_eq!(proxy_live.save_json(), proxy_save_before);
        }

        // 3. Model / parameter revision mismatch (altered DecisionParams fingerprint).
        let mut bad_params =
            Session::from_save_json(&live.save_json(), |_| BrainKind::Scripted).unwrap();
        let mut tuned = ScriptedBrain::with_difficulty(
            live.state.player(seat0).faction,
            seed0,
            seat0,
            AiDifficulty::Normal,
        );
        tuned.restore_opponent_memory(original_mem.clone());
        tuned.decisions.attack_ratio_percent += 5;
        bad_params.replace_brain(
            seat0,
            Box::new(legatum_ai::search::SearchBrain::new(
                tuned,
                legatum_ai::search::SearchConfig::live_normal(),
            )),
        );
        bad_params.plan_all_seats();
        assert!(!live.adopt_planned(bad_params));
        assert_eq!(live.save_json(), original_save);

        // 4. OpponentMemory commitment mismatch (planner started from empty/legacy memory).
        let mut bad_memory = Session::from_state(live.state.clone(), |_| BrainKind::Scripted);
        bad_memory.history = None;
        bad_memory.plan_all_seats();
        assert!(!live.adopt_planned(bad_memory));
        assert_eq!(live.save_json(), original_save);

        // 5. OpponentMemory commitment state mismatch (altered campaign plan commitment).
        let mut mutated_mem_planner =
            Session::from_save_json(&live.save_json(), |_| BrainKind::Scripted).unwrap();
        let mut altered_mem = original_mem.clone();
        altered_mem.campaigns.plan.blocked_expenses =
            altered_mem.campaigns.plan.blocked_expenses.wrapping_add(1);
        mutated_mem_planner
            .brains
            .get_mut(&seat0)
            .unwrap()
            .1
            .restore_opponent_memory(altered_mem);
        mutated_mem_planner.plan_all_seats();
        assert!(!live.adopt_planned(mutated_mem_planner));
        assert_eq!(live.save_json(), original_save);

        // 6. Missing alive seat orders in planner.ai_plan.
        let mut incomplete = Session::planned_from(live.plan_source());
        match &mut incomplete.ai_plan {
            AiPlanState::Ready { orders, .. } => {
                orders.remove(&seat0);
            }
            _ => panic!("planned_from must leave planner Ready"),
        }
        assert!(!live.adopt_planned(incomplete));
        assert_eq!(live.save_json(), original_save);

        // 7. A valid matching planner is still accepted after all rejections above.
        diff_profile.history = None;
        assert!(live.adopt_planned(diff_profile));
        let mut control = Session::from_save_json(&original_save, |_| BrainKind::Scripted).unwrap();
        assert_eq!(live.take_ai_orders(), control.ai_orders());
    }

    #[test]
    fn independent_determinism_across_sync_incremental_partial_and_reload() {
        let mut sync = scripted_game(7_100_029, 0);
        let initial_save = sync.save_json();
        let mut inc_adopt =
            Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
        let mut partial_early =
            Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
        let mut reloaded = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();

        let seat_ids: Vec<PlayerId> = sync.brains.keys().copied().collect();
        assert!(seat_ids.len() >= 4, "need multi-seat game");

        for turn in 0..16 {
            // (a) Synchronous resolution control.
            let sync_orders = sync.ai_orders();

            // (b) Alternating full incremental plan_ahead and off-thread plan_source + adopt_planned.
            let inc_orders = if turn % 2 == 0 {
                let mut left = seat_ids.len();
                while left > 0 {
                    left = inc_adopt.plan_ahead();
                }
                inc_adopt.take_ai_orders()
            } else {
                let source = inc_adopt.plan_source();
                let planner = std::thread::spawn(move || Session::planned_from(source))
                    .join()
                    .unwrap();
                assert!(inc_adopt.adopt_planned(planner), "turn {turn}");
                inc_adopt.take_ai_orders()
            };

            // (c) Partial planning (1..k seats) followed by early End Turn.
            for _ in 0..((turn % (seat_ids.len() - 1)) + 1) {
                partial_early.plan_ahead();
            }
            let partial_orders = partial_early.take_ai_orders();

            // (d) Reload from saved state (alternating pre-plan save and mid-partial-plan save).
            if turn % 2 == 1 {
                reloaded.plan_ahead();
            }
            reloaded =
                Session::from_save_json(&reloaded.save_json(), |_| BrainKind::Scripted).unwrap();
            let reload_orders = reloaded.take_ai_orders();

            // Verify exact OrderMap parity across all 4 execution paths.
            assert_eq!(inc_orders, sync_orders, "inc_adopt orders turn {turn}");
            assert_eq!(partial_orders, sync_orders, "partial orders turn {turn}");
            assert_eq!(reload_orders, sync_orders, "reload orders turn {turn}");

            // Verify exact OpponentMemory parity across every AI seat before stepping.
            for &id in &seat_ids {
                let want_mem = sync
                    .brain(id)
                    .unwrap()
                    .opponent_memory()
                    .map(|m| canonical_memory_bytes(&m));
                for (label, session) in [
                    ("inc_adopt", &inc_adopt),
                    ("partial_early", &partial_early),
                    ("reloaded", &reloaded),
                ] {
                    let got_mem = session
                        .brain(id)
                        .unwrap()
                        .opponent_memory()
                        .map(|m| canonical_memory_bytes(&m));
                    assert_eq!(
                        got_mem, want_mem,
                        "{label} OpponentMemory mismatch for seat {id:?} on turn {turn}"
                    );
                }
            }

            // Step all 4 sessions and verify post-turn state hash identity.
            sync.step(&sync_orders);
            inc_adopt.step(&inc_orders);
            partial_early.step(&partial_orders);
            reloaded.step(&reload_orders);

            let want_hash = sync.state_hash();
            assert_eq!(inc_adopt.state_hash(), want_hash, "inc hash turn {turn}");
            assert_eq!(
                partial_early.state_hash(),
                want_hash,
                "partial hash turn {turn}"
            );
            assert_eq!(reloaded.state_hash(), want_hash, "reload hash turn {turn}");
        }
    }

    #[test]
    fn save_during_partial_planning_can_be_adopted_back_and_matches_sync() {
        let mut sync = scripted_game(7_100_029, 0);
        let mut live = Session::from_save_json(&sync.save_json(), |_| BrainKind::Scripted).unwrap();
        let seat_ids: Vec<PlayerId> = sync.brains.keys().copied().collect();
        assert!(seat_ids.len() >= 2, "need multi-seat game");

        for turn in 0..8 {
            let pre_plan_save = live.save_json();
            let remaining = live.plan_ahead();
            assert!(
                remaining > 0,
                "single plan_ahead on multi-seat game must leave Partial state on turn {turn}"
            );
            assert!(matches!(&live.ai_plan, AiPlanState::Partial { .. }));

            // A save taken mid-partial-planning preserves the pre-plan OpponentMemory snapshot,
            // so a background planner loaded from it adopts cleanly back into `live`.
            let mid_plan_save = live.save_json();
            assert_eq!(
                mid_plan_save, pre_plan_save,
                "save_json during Partial planning must match pre-plan save on turn {turn}"
            );

            let mut planner =
                Session::from_save_json(&mid_plan_save, |_| BrainKind::Scripted).unwrap();
            planner.plan_all_seats();
            assert!(
                live.adopt_planned(planner),
                "adopt_planned must accept a planner loaded from a partial-plan save on turn {turn}"
            );

            let sync_orders = sync.ai_orders();
            let live_orders = live.take_ai_orders();
            assert_eq!(live_orders, sync_orders, "orders mismatch on turn {turn}");

            for &id in &seat_ids {
                let want_mem = sync
                    .brain(id)
                    .unwrap()
                    .opponent_memory()
                    .map(|m| canonical_memory_bytes(&m));
                let got_mem = live
                    .brain(id)
                    .unwrap()
                    .opponent_memory()
                    .map(|m| canonical_memory_bytes(&m));
                assert_eq!(
                    got_mem, want_mem,
                    "OpponentMemory mismatch for seat {id:?} on turn {turn}"
                );
            }

            sync.step(&sync_orders);
            live.step(&live_orders);
            assert_eq!(
                live.state_hash(),
                sync.state_hash(),
                "post-step hash mismatch on turn {turn}"
            );
        }
    }

    #[test]
    fn ai_plan_state_transitions_and_resets_on_step_and_continue_after_victory() {
        // Multi-AI game to exercise Idle -> Partial -> Ready -> Idle and step() reset.
        let mut session = scripted_game(7_100_023, 0);
        assert!(matches!(session.ai_plan, AiPlanState::Idle));

        let remaining = session.plan_ahead();
        assert!(remaining > 0);
        assert!(matches!(
            &session.ai_plan,
            AiPlanState::Partial { basis, .. } if basis.turn == 1
        ));

        // Stepping directly while Partial clears the stale plan back to Idle.
        session.step(&OrderMap::new());
        assert!(matches!(session.ai_plan, AiPlanState::Idle));

        // Planning all seats transitions Partial -> Ready; take_ai_orders returns to Idle.
        while session.plan_ahead() > 0 {}
        assert!(matches!(
            &session.ai_plan,
            AiPlanState::Ready { basis, .. } if basis.turn == 2
        ));
        assert_eq!(session.plan_ahead(), 0, "plan_ahead is a no-op when Ready");
        let orders = session.take_ai_orders();
        assert!(matches!(session.ai_plan, AiPlanState::Idle));
        session.step(&orders);

        // Training session: Idle -> Searching -> Ready -> Idle, plus reset on step() and
        // continue_after_victory() so stale TrainingRuns can never survive either transition.
        let mut setup = duel_setup(true);
        setup.players[0].is_human = true;
        let mut training = Session::new(&setup, |_| BrainKind::Scripted);
        assert!(training.step_training_run(1, 0).is_none());
        assert!(training.finish_training_run(0).unwrap().is_none());

        let first = training.begin_training_run(10).expect("training active");
        assert!(matches!(
            &training.ai_plan,
            AiPlanState::Searching { basis, .. } if basis.turn == 1
        ));
        // Idempotent within the same turn, and plan_ahead does not disturb Searching.
        let second = training.begin_training_run(10).expect("idempotent");
        assert_eq!(first.rollouts, second.rollouts);
        assert_eq!(training.plan_ahead(), 0);
        assert!(training.step_training_run(1, 1).is_some());

        // Finishing moves Searching -> Ready and preserves the ready plan if finish is called again.
        let finished = training.finish_training_run(2).unwrap();
        assert!(finished.is_some());
        assert!(matches!(
            &training.ai_plan,
            AiPlanState::Ready { basis, .. } if basis.turn == 1
        ));
        assert!(training.finish_training_run(3).unwrap().is_none());
        assert!(matches!(
            &training.ai_plan,
            AiPlanState::Ready { basis, .. } if basis.turn == 1
        ));

        // step() clears an active Searching run cleanly back to Idle.
        assert!(training.begin_training_run(10).is_some());
        assert!(matches!(
            &training.ai_plan,
            AiPlanState::Searching { basis, .. } if basis.turn == 1
        ));
        training.step(&OrderMap::new());
        assert!(matches!(training.ai_plan, AiPlanState::Idle));
        assert!(training.step_training_run(1, 0).is_none());

        // continue_after_victory() also clears an active Searching run back to Idle.
        assert!(training.begin_training_run(10).is_some());
        assert!(matches!(
            &training.ai_plan,
            AiPlanState::Searching { basis, .. } if basis.turn == 2
        ));
        let human_team = training.state.team_of(PlayerId(0));
        training.state.finished = true;
        training.state.winner = Some(human_team);
        training.continue_after_victory().unwrap();
        assert!(matches!(training.ai_plan, AiPlanState::Idle));
        assert!(training.step_training_run(1, 0).is_none());
    }

    #[test]
    fn every_level_runs_the_same_search_and_only_training_goes_without() {
        let mut setup = GameSetup::all_ai(7_100_041);
        setup.players.truncate(5);
        setup.players[0].is_human = true;
        setup.players[0].difficulty = AiDifficulty::Normal;
        setup.players[1].difficulty = AiDifficulty::VeryEasy;
        // Only Normal has Training: the flag on an easier seat must not cost it the search.
        setup.players[1].search = true;
        setup.players[2].difficulty = AiDifficulty::Easy;
        setup.players[3].difficulty = AiDifficulty::Normal;
        setup.players[3].search = false;
        setup.players[4].difficulty = AiDifficulty::Normal;
        setup.players[4].search = true;

        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        let profile = |s: &Session, seat| s.brain(PlayerId(seat)).unwrap().plan_profile().unwrap();
        // The three levels think alike, whoever builds the brain.
        let assert_levels_search = |s: &Session, want| {
            for seat in [1, 2, 3] {
                assert_eq!(profile(s, seat).search, Some(want), "seat {seat}");
            }
        };
        let training_before = profile(&session, 4);
        assert_eq!(training_before.search, None);
        assert_levels_search(&session, legatum_ai::search::SearchConfig::live_normal());
        for seat in 1..5 {
            let tuned = make_tuned_brain(
                &session.state,
                PlayerId(seat),
                &legatum_ai::AiParams::builtin(),
            );
            assert_eq!(
                tuned.plan_profile().unwrap().search,
                profile(&session, seat).search
            );
        }
        let mut all_normal = setup.clone();
        for p in &mut all_normal.players {
            (p.difficulty, p.search) = (AiDifficulty::Normal, false);
        }
        let all_normal = Session::new(&all_normal, |_| BrainKind::Scripted);
        for seat in [1, 2, 3] {
            assert_eq!(profile(&session, seat), profile(&all_normal, seat));
        }

        let spec = "fast";
        let expected_cfg = legatum_ai::search::SearchConfig::fast_normal();
        let label = session.set_hard_search_spec(spec).unwrap();
        assert_eq!(label, expected_cfg.label());
        assert_levels_search(&session, expected_cfg);
        assert_eq!(profile(&session, 4), training_before);
        assert!(!session.is_ai(PlayerId(0)));

        let live_label = session.set_hard_search_spec("live").unwrap();
        assert_eq!(
            live_label,
            legatum_ai::search::SearchConfig::live_normal().label()
        );
        assert_levels_search(&session, legatum_ai::search::SearchConfig::live_normal());

        let op_spec = "k=3,h=8,d=1,r=3,z,jt,jtd=2,vf,wp,rc=full";
        let op_cfg = legatum_ai::search::SearchConfig::parse(op_spec).unwrap();
        let op_label = session.set_hard_search_spec(op_spec).unwrap();
        assert_eq!(op_label, op_cfg.label());
        assert_levels_search(&session, op_cfg);
    }

    #[test]
    fn set_normal_search_spec_rejects_invalid_specs_without_mutating_state_or_ai_plan() {
        let mut setup = GameSetup::all_ai(7_100_042);
        setup.players.truncate(4);
        for p in &mut setup.players {
            p.difficulty = AiDifficulty::Normal;
        }
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        let remaining = session.plan_ahead();
        assert!(remaining > 0);
        assert!(matches!(session.ai_plan, AiPlanState::Partial { .. }));
        let profiles_before = session.live_profiles().unwrap();
        let hash_before = session.state_hash();

        for bad in [
            "",
            "   ",
            ",,, ",
            "bogus=1",
            "jtd=2",
            "rc=invalid",
            "k=abc",
            "omniscient",
            "k=0,jt,omniscient",
        ] {
            let err = session
                .set_hard_search_spec(bad)
                .expect_err(&format!("spec {bad:?} must be rejected"));
            assert!(!err.is_empty());
            assert!(
                matches!(session.ai_plan, AiPlanState::Partial { .. }),
                "rejected spec {bad:?} must not clear Partial ai_plan"
            );
            assert_eq!(session.live_profiles().unwrap(), profiles_before);
            assert_eq!(session.state_hash(), hash_before);
            assert_eq!(session.normal_search_override, None);
        }

        let spec = "k=0,jt,jtd=1,vf,wp";
        session.set_hard_search_spec(spec).unwrap();
        assert!(matches!(session.ai_plan, AiPlanState::Idle));
        let expected_cfg = legatum_ai::search::SearchConfig::parse(spec).unwrap();
        assert_eq!(session.normal_search_override, Some(expected_cfg));
        for (_, (_, profile)) in session.live_profiles().unwrap() {
            assert_eq!(profile.search, Some(expected_cfg));
        }
    }

    #[test]
    fn set_normal_search_spec_preserves_determinism_with_plan_ahead_and_adopt_planned() {
        let mut setup = GameSetup::all_ai(7_100_043);
        setup.players.truncate(4);
        setup.width = 40;
        setup.height = 26;
        for p in &mut setup.players {
            p.difficulty = AiDifficulty::Normal;
        }
        let spec = "k=0,jt,jtd=1,vf,wp";

        let mut sync = Session::new(&setup, |_| BrainKind::Scripted);
        let mut ahead = Session::new(&setup, |_| BrainKind::Scripted);
        let mut adopted = Session::new(&setup, |_| BrainKind::Scripted);
        sync.set_hard_search_spec(spec).unwrap();
        ahead.set_hard_search_spec(spec).unwrap();
        adopted.set_hard_search_spec(spec).unwrap();

        // A planner built with default Live Normal (`jtd=3 + jta`) must be rejected by `adopt_planned`
        // because `live_profiles()` reflects the challenger `SearchConfig` (`jtd=1`).
        let mut default_planner = Session::new(&setup, |_| BrainKind::Scripted);
        default_planner.plan_all_seats();
        assert!(!adopted.adopt_planned(default_planner));

        for turn in 0..8 {
            let sync_orders = sync.ai_orders();

            while ahead.plan_ahead() > 0 {}
            let ahead_orders = ahead.take_ai_orders();

            let source = adopted.plan_source();
            let planner = Session::planned_from(source);
            assert!(
                adopted.adopt_planned(planner),
                "challenger planner from plan_source must adopt cleanly on turn {turn}"
            );
            let adopted_orders = adopted.take_ai_orders();

            assert_eq!(ahead_orders, sync_orders, "plan_ahead orders turn {turn}");
            assert_eq!(
                adopted_orders, sync_orders,
                "adopt_planned orders turn {turn}"
            );

            sync.step(&sync_orders);
            ahead.step(&ahead_orders);
            adopted.step(&adopted_orders);

            assert_eq!(
                ahead.state_hash(),
                sync.state_hash(),
                "ahead hash turn {turn}"
            );
            assert_eq!(
                adopted.state_hash(),
                sync.state_hash(),
                "adopted hash turn {turn}"
            );
        }
    }

    #[test]
    fn set_normal_search_spec_after_partial_plan_ahead_preserves_pre_plan_memory() {
        let mut session = neighboring_normal_session();
        let pre_plan_save = session.save_json();
        let pre_plan_mem0 = session
            .brain(PlayerId(0))
            .unwrap()
            .opponent_memory()
            .unwrap();
        assert!(pre_plan_mem0.assessments.rivals.is_empty());

        let remaining = session.plan_ahead();
        assert_eq!(remaining, 1);
        assert!(matches!(session.ai_plan, AiPlanState::Partial { .. }));
        // Seat 0 has planned for this turn, so its live OpponentMemory has already mutated.
        let post_plan_mem0 = session
            .brain(PlayerId(0))
            .unwrap()
            .opponent_memory()
            .unwrap();
        assert_ne!(
            post_plan_mem0, pre_plan_mem0,
            "fixture must mutate seat 0 OpponentMemory during partial plan_ahead"
        );

        let spec = "k=0,jt,jtd=1,vf,wp";
        session.set_hard_search_spec(spec).unwrap();
        assert!(matches!(session.ai_plan, AiPlanState::Idle));
        assert_eq!(
            session
                .brain(PlayerId(0))
                .unwrap()
                .opponent_memory()
                .unwrap(),
            pre_plan_mem0,
            "set_hard_search_spec must restore pre-plan OpponentMemory, not leak post-plan state"
        );
        assert_eq!(
            session.save_json(),
            pre_plan_save,
            "save_json after mid-turn override must match pre-plan save"
        );

        // Fresh challenger session from the exact same pre-plan state must plan identically.
        let mut control = neighboring_normal_session();
        control.set_hard_search_spec(spec).unwrap();
        let got_orders = session.ai_orders();
        let want_orders = control.ai_orders();
        assert_eq!(got_orders, want_orders);
        session.step(&got_orders);
        control.step(&want_orders);
        assert_eq!(session.state_hash(), control.state_hash());

        // Mixed lobby (Training seat 0 + Normal seat 1): partial `plan_ahead()` plans Training
        // seat 0 first, mutating its `OpponentMemory`; `set_hard_search_spec` skips that seat but
        // must still restore its pre-plan memory when resetting `ai_plan` to `Idle`.
        let mut mixed_state = neighboring_normal_session().state;
        mixed_state.setup.players[0].search = true;
        let mut mixed = Session::from_state(mixed_state, |_| BrainKind::Scripted);
        mixed.history = None;
        let mixed_pre_save = mixed.save_json();
        let b0 = mixed.brain(PlayerId(0)).unwrap();
        let mixed_pre_mem0 = b0.opponent_memory().unwrap();
        let mixed_profile0 = b0.plan_profile().unwrap();
        assert_eq!(mixed_profile0.search, None);

        assert_eq!(mixed.plan_ahead(), 1);
        assert!(matches!(mixed.ai_plan, AiPlanState::Partial { .. }));
        let b0 = mixed.brain(PlayerId(0)).unwrap();
        assert_ne!(
            b0.opponent_memory().unwrap(),
            mixed_pre_mem0,
            "mixed fixture must mutate Training seat 0 OpponentMemory during partial plan_ahead"
        );

        mixed.set_hard_search_spec(spec).unwrap();
        assert!(matches!(mixed.ai_plan, AiPlanState::Idle));
        let b0 = mixed.brain(PlayerId(0)).unwrap();
        assert_eq!(b0.plan_profile().unwrap(), mixed_profile0);
        assert_eq!(
            b0.opponent_memory().unwrap(),
            mixed_pre_mem0,
            "set_hard_search_spec must restore Training seat 0 pre-plan memory on Idle reset"
        );
        assert_eq!(mixed.save_json(), mixed_pre_save);
    }

    #[test]
    fn live_normal_determinism_across_sync_partial_worker_and_mid_plan_save_reload() {
        // Explicit all-Normal (`SearchConfig::live_normal()`, `jtd=3 + jta`) 4-path session determinism
        // check on a warmed-up mid-war position with active tactical theaters (Path 5, online
        // `Host::plan_ahead`, is tested in `crate::host::tests`).
        assert_eq!(
            legatum_ai::search::SearchConfig::live_normal().joint_tactics_depth,
            3
        );
        assert!(legatum_ai::search::SearchConfig::live_normal().joint_tactics_air);
        let initial_save = crate::session::live_normal_battle().save_json();

        let mut sync = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
        for p in &sync.state.players {
            assert_eq!(
                sync.brain(p.id).unwrap().plan_profile().unwrap().search,
                Some(legatum_ai::search::SearchConfig::live_normal())
            );
        }
        let mut partial = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
        let mut worker = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
        let mut mid_save = Session::from_save_json(&initial_save, |_| BrainKind::Scripted).unwrap();
        let seat_ids: Vec<PlayerId> = sync.brains.keys().copied().collect();

        for turn in 0..6 {
            // Path 1: synchronous resolution.
            let sync_orders = sync.ai_orders();

            // Path 2: partial `plan_ahead` followed by `take_ai_orders`.
            for _ in 0..((turn % (seat_ids.len() - 1)) + 1) {
                partial.plan_ahead();
            }
            let partial_orders = partial.take_ai_orders();

            // Path 3: off-thread `plan_source` -> `planned_from` -> `adopt_planned`.
            let source = worker.plan_source();
            let planner = std::thread::spawn(move || Session::planned_from(source))
                .join()
                .unwrap();
            assert!(worker.adopt_planned(planner), "worker adopt turn {turn}");
            let worker_orders = worker.take_ai_orders();

            // Path 4: mid-plan `save_json` -> `from_save_json` -> `plan_all_seats` -> `adopt_planned`.
            assert!(mid_save.plan_ahead() > 0);
            let mut reloaded_planner =
                Session::from_save_json(&mid_save.save_json(), |_| BrainKind::Scripted).unwrap();
            assert_eq!(
                reloaded_planner
                    .brain(seat_ids[0])
                    .unwrap()
                    .plan_profile()
                    .unwrap()
                    .search,
                Some(legatum_ai::search::SearchConfig::live_normal())
            );
            reloaded_planner.plan_all_seats();
            assert!(
                mid_save.adopt_planned(reloaded_planner),
                "mid-plan save adopt turn {turn}"
            );
            let mid_save_orders = mid_save.take_ai_orders();

            assert_eq!(partial_orders, sync_orders, "partial orders turn {turn}");
            assert_eq!(worker_orders, sync_orders, "worker orders turn {turn}");
            assert_eq!(mid_save_orders, sync_orders, "mid-save orders turn {turn}");

            for &id in &seat_ids {
                let want_mem = sync
                    .brain(id)
                    .unwrap()
                    .opponent_memory()
                    .map(|m| canonical_memory_bytes(&m));
                for (label, session) in [
                    ("partial", &partial),
                    ("worker", &worker),
                    ("mid_save", &mid_save),
                ] {
                    let got_mem = session
                        .brain(id)
                        .unwrap()
                        .opponent_memory()
                        .map(|m| canonical_memory_bytes(&m));
                    assert_eq!(
                        got_mem, want_mem,
                        "{label} OpponentMemory mismatch for seat {id:?} on turn {turn}"
                    );
                }
            }

            sync.step(&sync_orders);
            partial.step(&partial_orders);
            worker.step(&worker_orders);
            mid_save.step(&mid_save_orders);

            let want_hash = sync.state_hash();
            assert_eq!(partial.state_hash(), want_hash, "partial hash turn {turn}");
            assert_eq!(worker.state_hash(), want_hash, "worker hash turn {turn}");
            assert_eq!(
                mid_save.state_hash(),
                want_hash,
                "mid-save hash turn {turn}"
            );
        }

        // Non-vacuity lock: verify Live Normal (`jtd=3 + jta`, 4-turn horizon) actually ran
        // `joint_tactics` across active combat theaters during the tested turns.
        let jt_events: usize = seat_ids
            .iter()
            .map(|&id| {
                sync.brain(id)
                    .unwrap()
                    .search_events()
                    .iter()
                    .filter(|e| e.trigger == "joint_tactics" && e.horizon == 4)
                    .count()
            })
            .sum();
        assert!(
            jt_events > 0,
            "Live Normal 4-path determinism test must exercise active jtd=3+jta joint_tactics theaters (got 0)"
        );
        eprintln!("live_normal session 4-path active jtd=3+jta joint_tactics events: {jt_events}");
    }
}
