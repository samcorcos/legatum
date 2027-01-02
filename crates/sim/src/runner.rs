//! Playing one AI-only game, the determinism re-play, and tape replay.

use crate::stats::{
    DeterminismCheck, Elimination, FinalFacts, GameRecord, PlayerRecord, WonderCompletion,
    WonderStats, classify,
};
use crate::telemetry::{Collector, GameTelemetry};
use legatum_ai::{AiParams, Brain, ScriptedBrain, Strategy};
use legatum_core::{AiDifficulty, Event, GameSetup, GameState, scoring};
use legatum_wasm::panic_message;
use legatum_wasm::session::{BrainKind, Session};
use legatum_wasm::tape::{Tape, TapeTurn};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum BrainMode {
    Scripted,
    Random,
    /// Even seats scripted, odd seats random.
    Mixed,
}

impl BrainMode {
    pub fn brain_for(self, player: legatum_core::PlayerId) -> BrainKind {
        match self {
            BrainMode::Scripted => BrainKind::Scripted,
            BrainMode::Random => BrainKind::Random,
            BrainMode::Mixed if player.0.is_multiple_of(2) => BrainKind::Scripted,
            BrainMode::Mixed => BrainKind::Random,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BrainMode::Scripted => "scripted",
            BrainMode::Random => "random",
            BrainMode::Mixed => "mixed",
        }
    }
}

/// `--training DIR`: every scripted Normal AI seat plays Training mode (its battles searched,
/// `legatum_ai::training`), and each game writes its log to `DIR/game-<seed>.jsonl`, in the
/// same format as the app's.
pub struct TrainingSim {
    pub dir: std::path::PathBuf,
    pub cfg: legatum_ai::training::TrainingConfig,
}

pub static TRAINING: std::sync::OnceLock<TrainingSim> = std::sync::OnceLock::new();

/// Search this turn's battles for every Normal AI seat and log them (Training mode).
fn train_turn(
    s: &legatum_wasm::session::Session,
    orders: &mut BTreeMap<legatum_core::PlayerId, Vec<legatum_core::Order>>,
    tracker: &mut legatum_ai::training::OutcomeTracker,
    out: &mut impl std::io::Write,
) {
    let Some(t) = TRAINING.get() else { return };
    let normal: BTreeMap<_, _> = orders
        .iter()
        .filter(|(id, _)| {
            s.is_ai(**id) && s.state.setup.players[id.0 as usize].difficulty == AiDifficulty::Normal
        })
        .map(|(id, o)| (*id, o.clone()))
        .collect();
    if normal.is_empty() {
        return;
    }
    let result = legatum_ai::training::search_turn(&s.state, normal, &t.cfg, || 0, |_| {});
    tracker.open(&result.records);
    for r in result.records {
        let _ = writeln!(
            out,
            "{}",
            legatum_ai::training::LogLine::Decision(Box::new(r)).json()
        );
    }
    for (id, o) in result.orders {
        orders.insert(id, o);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RunOpts {
    pub lobby: crate::lobby::Config,
    pub rule_experiments: legatum_core::experiments::RuleExperiments,
    /// Barbarian camps (`GameSetup::barbarians`).
    pub barbarians: bool,
    /// Diplomatic deals (`GameSetup::deals`, rules 61).
    pub deals: bool,
    pub safety_cap: Option<u32>,
    pub turn_limit: Option<u32>,
    pub brain: BrainMode,
    pub difficulty_rotation: Option<u8>,
    pub proxy: Option<crate::proxy_benchmark::Config>,
    pub strategies: [Option<Strategy>; 8],
    pub strategy_matchups: bool,
    /// Record per-turn hashes (and the tape).
    pub record: bool,
    pub determinism: bool,
    /// Observer-only counterfactual games; never changes submitted orders or state.
    pub tuning: Tuning,
}

/// Decision parameters for scripted seats (`--ai-params`, `--opponent-params`) and the
/// lobby difficulty outside Proxy runs. Parameters change only how brains decide (pillar 6).
#[derive(Clone, Copy, Debug, Default)]
pub struct Tuning {
    /// Normal seats that play the scripted Normal without the shipped search (`--legacy-normal`).
    pub legacy_normal: [bool; 8],
    pub ignore_missions: [bool; 8],
    /// Every scripted seat, or the non-opponent half when `opponent` is set.
    pub params: Option<&'static AiParams>,
    /// Half the seats, alternating by game: seat s of game i when (s + i) is odd.
    pub opponent: Option<&'static AiParams>,
    /// Difficulty of every seat (non-Proxy lobbies; Proxy runs set their own).
    pub difficulty: Option<AiDifficulty>,
    /// Normal+Search (`--search`): scripted Normal seats decide plan reviews by rollouts.
    pub search: Option<legatum_ai::search::SearchConfig>,
    /// Optional search profile for non-focal scripted seats (`--rival-search`).
    /// `None` keeps `SearchConfig::fast_normal()` (bit-identical default).
    pub rival_search: Option<legatum_ai::search::SearchConfig>,
    /// Optional fitted Phase 2 operation ranker config (`--op-ranker-weights`) applied to Normal
    /// search seats whose `SearchConfig::op_ranker` (`opr`) is enabled.
    pub op_ranker: Option<legatum_ai::op_ranker::OpRankerConfig>,
    /// Only one search seat per game (rotating across eligible scripted seats), against
    /// plain Normal.
    pub search_rotation: bool,
    /// 1v1 schedule over every ordered faction pair (`--duel-matrix`): game i plays cell
    /// (i / 2) mod 64 on seed first + i / 2, side A in seat i mod 2.
    pub duel_matrix: bool,
    /// With `duel_matrix`: side B plays this exploiting opponent (a human-playbook proxy) instead of
    /// plain Normal.
    pub duel_opponent: Option<DuelOpponent>,
}

/// An exploiting opponent for side B of a duel (`--duel-opponent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuelOpponent {
    /// The human-playbook proxy of this version (6, 7, 8 Sparta or 9 Mongols),
    /// playing from its own view only.
    Proxy(u32),
}

impl std::str::FromStr for DuelOpponent {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().strip_prefix("proxy") {
            Some("6") => Ok(Self::Proxy(6)),
            Some("7") => Ok(Self::Proxy(7)),
            Some("8o") => Ok(Self::Proxy(8)),
            Some("8g") => Ok(Self::Proxy(9)),
            _ => Err("choose proxy6, proxy7, proxy8o or proxy8g".into()),
        }
    }
}

/// The duel matrix cell of game `index`: (side A's faction, side B's faction, side A's seat).
pub fn duel_cell(index: usize) -> (legatum_core::Faction, legatum_core::Faction, usize) {
    let all = legatum_core::Faction::ALL;
    let cell = (index / 2) % (all.len() * all.len());
    (all[cell / all.len()], all[cell % all.len()], index % 2)
}

/// Whether `seat` is a scripted seat, of any level, without a strategy bias or proxy override that can run
/// `--search`. Reused by preflight validation (`validate_search_schedule`) and execution
/// (`play_with_brains`).
fn seat_is_search_eligible(
    setup: &GameSetup,
    mode: BrainMode,
    strategies: &[Option<Strategy>; 8],
    proxy_seat: Option<u8>,
    seat: usize,
) -> bool {
    if seat >= setup.players.len() {
        return false;
    }
    let id = legatum_core::PlayerId(seat as u8);
    let is_scripted = proxy_seat != Some(id.0) && mode.brain_for(id) == BrainKind::Scripted;
    is_scripted && strategies[seat].is_none()
}

/// Scripted seats without a strategy bias or proxy override that can run `--search`.
fn eligible_search_seats(
    setup: &GameSetup,
    mode: BrainMode,
    strategies: &[Option<Strategy>; 8],
    proxy_seat: Option<u8>,
) -> Vec<usize> {
    (0..setup.players.len())
        .filter(|&seat| seat_is_search_eligible(setup, mode, strategies, proxy_seat, seat))
        .collect()
}

/// Number of distinct seat/orientation slots in a schedule that can vary seat eligibility.
fn search_schedule_orientations(opts: &RunOpts) -> usize {
    if opts.proxy.is_some_and(|p| p.rotate) {
        opts.lobby.players
    } else if opts.tuning.duel_matrix || opts.lobby.mirror || opts.strategy_matchups {
        2
    } else {
        1
    }
}

struct GamePlan {
    seed: u64,
    opts: RunOpts,
    setup: GameSetup,
    proxy: Option<(u8, u32)>,
    mirrored: bool,
    policies: SeatPolicies,
    rotated_search_seat: Option<usize>,
}

/// Resolve the exact setup, proxy, mirroring, and seat policies for game `index`. Shared between
/// preflight schedule validation (`validate_search_schedule`) and execution
/// (`run_game_archived_with_trace`).
fn resolve_game_plan(index: usize, first_seed: u64, opts: &RunOpts) -> GamePlan {
    let (seed, opts) = scheduled_game(index, first_seed, *opts);
    let policy_index = if opts.lobby.mirror { index / 2 } else { index };
    let mut setup = setup_for_game(seed, policy_index, &opts);
    let proxy = opts
        .proxy
        .map(|p| (p.seat_for(index, opts.lobby.players), p.version))
        .or(match opts.tuning.duel_opponent {
            Some(DuelOpponent::Proxy(version)) if opts.tuning.duel_matrix => {
                Some(((1 - index % 2) as u8, version))
            }
            _ => None,
        });
    let mirrored = opts.lobby.mirror && index % 2 == 1;
    let mut unmirrored_strategies = opts.strategies;
    if mirrored {
        unmirrored_strategies[..opts.lobby.players].reverse();
    }
    let unmirrored_proxy_seat = proxy.map(|(seat, _)| {
        if mirrored && (seat as usize) < opts.lobby.players {
            (opts.lobby.players - 1 - seat as usize) as u8
        } else {
            seat
        }
    });
    let eligible_search = eligible_search_seats(
        &setup,
        opts.brain,
        &unmirrored_strategies,
        unmirrored_proxy_seat,
    );
    let (mut policies, mut rotated_search_seat) = opts
        .tuning
        .seats_with_search(policy_index, &eligible_search);
    if mirrored {
        // Reverse difficulty alongside policies so Normal+search / legacy-normal seats stay paired
        // with their difficulty while map, factions, and start positions remain fixed.
        let n = opts.lobby.players.min(setup.players.len());
        for i in 0..n / 2 {
            let j = n - 1 - i;
            let tmp = setup.players[i].difficulty;
            setup.players[i].difficulty = setup.players[j].difficulty;
            setup.players[j].difficulty = tmp;
        }
        policies.params[..opts.lobby.players].reverse();
        policies.legacy_normal[..opts.lobby.players].reverse();
        policies.ignore_missions[..opts.lobby.players].reverse();
        policies.search[..opts.lobby.players].reverse();
        policies.op_ranker[..opts.lobby.players].reverse();
        rotated_search_seat = rotated_search_seat.map(|seat| {
            if seat < opts.lobby.players {
                opts.lobby.players - 1 - seat
            } else {
                seat
            }
        });
    }
    // The proxy stands in for a human, who has no handicap at any level.
    if let Some((seat, _)) = proxy {
        setup.players[seat as usize].difficulty = AiDifficulty::Normal;
    }
    GamePlan {
        seed,
        opts,
        setup,
        proxy,
        mirrored,
        policies,
        rotated_search_seat,
    }
}

/// Whether `plan` assigns `--rival-search` to `seat` (an eligible scripted seat that is
/// neither the rotated focal `--search` seat nor opted out via `--legacy-normal`).
fn seat_uses_rival_search(plan: &GamePlan, seat: usize) -> bool {
    let proxy_seat = plan.proxy.map(|(s, _)| s);
    seat_is_search_eligible(
        &plan.setup,
        plan.opts.brain,
        &plan.opts.strategies,
        proxy_seat,
        seat,
    ) && !plan.policies.legacy_normal[seat]
        && plan.policies.search[seat].is_none()
        && plan
            .setup
            .players
            .get(seat)
            .is_some_and(|p| !p.is_training())
}

/// Greatest common divisor, used to compute the exact finite period of seat-schedule rotations.
fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn lcm(a: usize, b: usize) -> usize {
    a / gcd(a, b) * b
}

/// Exact period over game indices after which `(mirror, proxy, focal search seat)` repeats.
fn rival_schedule_period(opts: &RunOpts) -> usize {
    let base = search_schedule_orientations(opts);
    if opts.tuning.search_rotation && !opts.tuning.duel_matrix {
        let players = opts.lobby.players.clamp(1, 8);
        let rot = (1..=players).fold(1usize, lcm);
        let mirrored_rot = if opts.lobby.mirror { rot * 2 } else { rot };
        lcm(base, mirrored_rot)
    } else {
        base
    }
}

/// Reject `--search-rotation` schedules that lack an eligible scripted search seat in any
/// scheduled orientation (or where `--duel-matrix` side A is not an eligible scripted seat),
/// and reject `--rival-search` schedules that would never apply to any eligible non-focal,
/// non-legacy scripted seat across the requested `games`, rather than silently dropping
/// search or printing a misleading rival profile header.
pub fn validate_search_schedule(opts: &RunOpts, games: usize) -> Result<(), String> {
    if opts.tuning.rival_search.is_some() {
        if opts.tuning.search.is_some() && !opts.tuning.search_rotation {
            return Err(
                "--rival-search with --search requires --search-rotation (otherwise --search applies to every seat)"
                    .into(),
            );
        }
        let period = rival_schedule_period(opts);
        let check_games = if games == 0 {
            period
        } else {
            games.min(period)
        };
        let has_rival_seat = (0..check_games).any(|index| {
            let plan = resolve_game_plan(index, 0, opts);
            (0..plan.setup.players.len()).any(|seat| seat_uses_rival_search(&plan, seat))
        });
        if !has_rival_seat {
            return Err(
                "--rival-search requires at least one eligible non-focal, non-legacy scripted seat (check --brain, --legacy-normal, --strategies, and --proxy)"
                    .into(),
            );
        }
    }
    if !opts.tuning.search_rotation {
        return Ok(());
    }
    for index in 0..search_schedule_orientations(opts) {
        let plan = resolve_game_plan(index, 0, opts);
        let proxy_seat = plan.proxy.map(|(seat, _)| seat);
        let active_seat = plan.rotated_search_seat.filter(|&seat| {
            seat_is_search_eligible(
                &plan.setup,
                plan.opts.brain,
                &plan.opts.strategies,
                proxy_seat,
                seat,
            )
        });
        if plan.opts.tuning.duel_matrix {
            let side_a = duel_cell(index).2;
            if active_seat != Some(side_a) {
                return Err(format!(
                    "--search-rotation with --duel-matrix requires side A (seat {side_a} on orientation {index}) to be an eligible scripted seat (check --brain and --strategies)"
                ));
            }
        } else if active_seat.is_none() {
            return Err(
                "--search-rotation requires at least one eligible scripted seat in every scheduled orientation (check --brain and --strategies)"
                    .into(),
            );
        }
    }
    Ok(())
}

impl Tuning {
    /// Parameters for each seat of game `index`, plus the chosen rotated search seat (if any).
    /// None means the built-in AI.
    fn seats_with_search(
        &self,
        index: usize,
        eligible_search: &[usize],
    ) -> (SeatPolicies, Option<usize>) {
        let rotated_search_seat = if self.search_rotation {
            if self.duel_matrix {
                let side_a = duel_cell(index).2;
                eligible_search.contains(&side_a).then_some(side_a)
            } else if !eligible_search.is_empty() {
                Some(eligible_search[index % eligible_search.len()])
            } else {
                None
            }
        } else {
            None
        };
        let search: [Option<legatum_ai::search::SearchConfig>; 8] = std::array::from_fn(|seat| {
            self.search
                .filter(|_| !self.search_rotation || rotated_search_seat == Some(seat))
        });
        let policies = SeatPolicies {
            legacy_normal: self.legacy_normal,
            ignore_missions: self.ignore_missions,
            params: std::array::from_fn(|seat| match self.opponent {
                Some(opp) if (seat + index) % 2 == 1 => Some(opp),
                _ => self.params,
            }),
            search,
            rival_search: self.rival_search,
            op_ranker: std::array::from_fn(|seat| {
                self.op_ranker
                    .filter(|_| search[seat].is_some_and(|cfg| cfg.op_ranker))
            }),
        };
        (policies, rotated_search_seat)
    }
}

#[derive(Clone, Copy, Default)]
struct SeatPolicies {
    params: [Option<&'static AiParams>; 8],
    legacy_normal: [bool; 8],
    ignore_missions: [bool; 8],
    search: [Option<legatum_ai::search::SearchConfig>; 8],
    rival_search: Option<legatum_ai::search::SearchConfig>,
    op_ranker: [Option<legatum_ai::op_ranker::OpRankerConfig>; 8],
}

impl Default for RunOpts {
    fn default() -> Self {
        Self {
            lobby: Default::default(),
            rule_experiments: Default::default(),
            barbarians: true,
            deals: false,
            safety_cap: None,
            turn_limit: None,
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            record: false,
            determinism: false,
            tuning: Default::default(),
        }
    }
}

impl RunOpts {
    pub fn safety_cap(&self) -> u32 {
        self.safety_cap
            .unwrap_or(legatum_core::data::EXPECTED_GAME_TURNS * 4)
    }
}

/// Seats in an `--all-factions` census game.
pub const CENSUS_SEATS: usize = 8;
/// Games in one full `--all-factions` cycle: every window in every seat rotation.
pub const CENSUS_CYCLE: usize = CENSUS_SEATS * legatum_core::Faction::ALL.len();

/// The setup game 0 plays, for the run's report.
pub fn first_setup(seed: u64, opts: &RunOpts) -> GameSetup {
    resolve_game_plan(0, seed, opts).setup
}

#[cfg(test)]
pub fn setup_for(seed: u64, opts: &RunOpts) -> GameSetup {
    setup_for_game(seed, 0, opts)
}

fn shuffle_factions(factions: &mut [legatum_core::Faction], seed: u64, stream: u64) {
    let mut rng =
        legatum_core::rng::Rng::derive(seed, &[legatum_core::rng::purpose::SETUP, stream]);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
}

pub(crate) fn setup_for_game(seed: u64, index: usize, opts: &RunOpts) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(opts.lobby.players);
    (setup.width, setup.height) = opts.lobby.map_size.dimensions();
    let mut factions = opts.lobby.factions.unwrap_or_else(|| {
        if opts.lobby.all_factions {
            // One cyclic window of eight per eight games, turned one seat per game. Every
            // cycle gives each faction eight games in each of the eight seat positions.
            let all = legatum_core::Faction::ALL;
            let window = index / CENSUS_SEATS % all.len();
            let mut roster: [legatum_core::Faction; CENSUS_SEATS] =
                std::array::from_fn(|seat| all[(window + seat) % all.len()]);
            roster.rotate_right(index % CENSUS_SEATS);
            std::array::from_fn(|i| roster[i])
        } else if opts.lobby.random_all_factions {
            let mut pool = legatum_core::Faction::ALL;
            shuffle_factions(&mut pool, seed, 9);
            std::array::from_fn(|i| pool[i])
        } else if let Some(pinned) = opts.lobby.include_faction {
            // Pin `pinned` in seat `seed % players` (shard-invariant and evenly balanced over
            // any contiguous multiple-of-players seed range) and draw the remaining seats without
            // replacement from all other factions in `Faction::ALL`.
            let mut pool: Vec<legatum_core::Faction> = legatum_core::Faction::ALL
                .into_iter()
                .filter(|&f| f != pinned)
                .collect();
            shuffle_factions(&mut pool, seed, 9);
            let players = opts.lobby.players.clamp(2, 8);
            let pinned_seat = (seed % players as u64) as usize;
            let mut roster = [pinned; 8];
            let mut next = 0usize;
            for (seat, slot) in roster.iter_mut().enumerate() {
                if seat == pinned_seat {
                    *slot = pinned;
                } else {
                    *slot = pool[next];
                    next += 1;
                }
            }
            roster
        } else {
            // Keep the original nine-faction draw and RNG stream for established order tapes.
            let mut pool: [legatum_core::Faction; 9] = legatum_core::Faction::ALL[..9]
                .try_into()
                .expect("the original nine factions");
            shuffle_factions(&mut pool, seed, 8);
            std::array::from_fn(|i| pool[i])
        }
    });
    if opts.lobby.rotate_factions {
        factions[..opts.lobby.players].rotate_right(index % opts.lobby.players);
    }
    for (seat, (player, faction)) in setup.players.iter_mut().zip(factions).enumerate() {
        player.faction = faction;
        if let Some(offset) = opts.difficulty_rotation {
            player.difficulty = [
                AiDifficulty::VeryEasy,
                AiDifficulty::Easy,
                AiDifficulty::Normal,
            ][(seat + usize::from(offset)) % 3];
        }
    }
    if let Some(difficulty) = opts.tuning.difficulty {
        for player in &mut setup.players {
            player.difficulty = difficulty;
        }
    }
    if let Some(proxy) = opts.proxy {
        proxy.configure(&mut setup, index, opts.lobby.random_all_factions);
    }
    setup.rule_experiments = opts.rule_experiments;
    // Gift, Friends and Abroad require the diplomatic options in the standard lobby.
    setup.deals = opts.deals;
    setup.industry = opts.rule_experiments.industry;
    setup.barbarians = opts.barbarians;
    setup.turn_limit = opts.turn_limit;
    setup
}

/// One full play of a game.
pub struct Played {
    pub seat_records: Vec<crate::seat_record::SeatRecord>,
    pub state: GameState,
    pub tape: Tape,
    pub eliminations: Vec<Elimination>,
    pub brains: Vec<String>,
    pub strategies: [Option<Strategy>; 8],
    /// Turns resolved.
    pub turns: u32,
    pub city_captures: u32,
    pub athenian_city_captures: u32,
    pub athenian_free_techs_granted: u32,
    pub early_war_captures: u32,
    pub workable_claims_before: u32,
    pub workable_claims_after: u32,
    pub team_vp_turn_75: BTreeMap<u8, u32>,
    pub team_vp_turn_100: BTreeMap<u8, u32>,
    pub telemetry: GameTelemetry,
    pub archive: Option<legatum_wasm::history::Recording>,
    pub panic: Option<String>,
    #[cfg(test)]
    pub seat_search_configs: Vec<Option<legatum_ai::search::SearchConfig>>,
}

#[allow(clippy::too_many_arguments)]
fn observe_events(
    state: &GameState,
    turn: u32,
    events: &[Event],
    telemetry: &mut Collector,
    city_captures: &mut u32,
    athenian_city_captures: &mut u32,
    athenian_free_techs_granted: &mut u32,
    early_war_captures: &mut u32,
    eliminations: &mut Vec<Elimination>,
) {
    // World era is the highest era reached by at least half the living empires.
    let mut living_eras: Vec<u8> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| state.era_of(p.id))
        .collect();
    living_eras.sort_unstable();
    telemetry.barbarian_world_era = living_eras
        .get(living_eras.len() / 2)
        .copied()
        .unwrap_or_default();
    for (index, event) in events.iter().enumerate() {
        telemetry.observe_event(turn, event);
        telemetry.alpine.observe(state, event);
        match event {
            Event::CityCaptured { from, .. }
                if !from.is_barbarian()
                    && state.player(*from).faction == legatum_core::Faction::Athens =>
            {
                *athenian_city_captures += 1
            }
            Event::CityRazed {
                from,
                ordered: false,
                ..
            } if !from.is_barbarian()
                && state.player(*from).faction == legatum_core::Faction::Athens =>
            {
                *athenian_city_captures += 1
            }
            Event::AthensCityCaptured { .. } => *athenian_free_techs_granted += 1,
            _ => {}
        }
        if matches!(event, Event::CityCaptured { .. }) {
            *city_captures += 1;
            if turn < 60 {
                *early_war_captures += 1;
            }
        }
        if let Event::PlayerEliminated { player, .. } = event {
            let blow = legatum_core::event_visibility::final_blow(
                &events[..index],
                *player,
                state.setup.legacy_all_war,
            );
            // A partner that destroyed its last city, held by an enemy, did not defeat it.
            let by = blow
                .map(|(_, by)| by)
                .filter(|by| by.is_barbarian() || !state.same_team(*by, *player))
                .map(|by| by.0);
            eliminations.push(Elimination {
                player: player.0,
                turn,
                by,
            });
        }
    }
}

/// Play until victory or the simulation safety cap. A cap stop leaves the core unfinished
/// and is reported as stalled, never as a turn-limit victory.
#[cfg(test)]
pub fn play(setup: &GameSetup, mode: BrainMode, record: bool, safety_cap: u32) -> Played {
    play_with_brains(
        setup,
        mode,
        None,
        record,
        safety_cap,
        [None; 8],
        SeatPolicies::default(),
        None,
    )
}

/// The brain playing a seat: the runner's own when it built one, else the session's.
fn seat_brain<'a>(
    biased: &'a BTreeMap<legatum_core::PlayerId, Box<dyn Brain>>,
    s: &'a Session,
    seat: usize,
) -> Option<&'a dyn Brain> {
    let id = legatum_core::PlayerId(seat as u8);
    biased.get(&id).map(|b| b.as_ref()).or_else(|| s.brain(id))
}

#[allow(clippy::too_many_arguments)]
fn play_with_brains(
    setup: &GameSetup,
    mode: BrainMode,
    proxy: Option<(u8, u32)>,
    record: bool,
    safety_cap: u32,
    mut strategies: [Option<Strategy>; 8],
    policies: SeatPolicies,
    decision_trace: Option<&Path>,
) -> Played {
    let SeatPolicies {
        params,
        legacy_normal,
        ignore_missions,
        search,
        rival_search,
        op_ranker,
    } = policies;
    let default_normal_search =
        rival_search.unwrap_or_else(legatum_ai::search::SearchConfig::fast_normal);
    // A Proxy seat keeps its own policy even if a caller assigns experimental biases.
    if let Some((seat, _)) = proxy {
        strategies[usize::from(seat)] = None;
    }
    let brain_kind = |p: legatum_core::PlayerId| {
        if proxy.is_some_and(|(seat, _)| seat == p.0) {
            BrainKind::Proxy
        } else {
            mode.brain_for(p)
        }
    };
    // Tuned parameters apply to scripted seats only; a strategy bias takes precedence.
    let tuned = |p: legatum_core::PlayerId| {
        params[p.0 as usize]
            .filter(|_| brain_kind(p) == BrainKind::Scripted && strategies[p.0 as usize].is_none())
    };
    let mut s = Session::new_with_normal_search(setup, brain_kind, default_normal_search);
    let custom = decision_trace.is_some()
        || proxy.is_some_and(|(_, version)| matches!(version, 6..=9))
        || legacy_normal.contains(&true)
        || ignore_missions.contains(&true)
        || strategies.iter().any(Option::is_some)
        || search.iter().any(Option::is_some)
        || rival_search.is_some_and(|c| c.omniscient)
        || s.state.players.iter().any(|p| tuned(p.id).is_some());
    // Normal+Search applies to scripted Normal seats, including parameterized ones.
    let proxy_seat = proxy.map(|(seat, _)| seat);
    let search_seat = |p: legatum_core::PlayerId| {
        search[p.0 as usize]
            .filter(|_| seat_is_search_eligible(setup, mode, &strategies, proxy_seat, p.0 as usize))
    };
    let mut biased_brains: BTreeMap<_, Box<dyn Brain>> = if custom {
        s.state
            .players
            .iter()
            .filter(|p| !p.is_human)
            .map(|p| {
                let seed = legatum_wasm::session::brain_seed(setup.seed, p.id);
                let brain: Box<dyn Brain> = match (strategies[p.id.0 as usize], tuned(p.id)) {
                    _ if search_seat(p.id).is_some() => {
                        let base = match tuned(p.id) {
                            Some(params) => ScriptedBrain::with_params(
                                p.faction,
                                seed,
                                p.id,
                                AiDifficulty::Normal,
                                params,
                            ),
                            None => ScriptedBrain::with_difficulty(
                                p.faction,
                                seed,
                                p.id,
                                AiDifficulty::Normal,
                            ),
                        };
                        let mut sb = legatum_ai::search::SearchBrain::new(
                            base,
                            search_seat(p.id).expect("search seat"),
                        );
                        if let Some(cfg) = op_ranker[p.id.0 as usize] {
                            sb = sb.with_op_ranker(cfg);
                        }
                        Box::new(sb)
                    }
                    (Some(strategy), _) => Box::new(ScriptedBrain::with_strategy(
                        p.faction, seed, p.id, strategy,
                    )),
                    // As for seats without a file, these keep the scripted Normal as their base.
                    (None, Some(params)) if legacy_normal[p.id.0 as usize] => {
                        Box::new(ScriptedBrain::with_params(
                            p.faction,
                            seed,
                            p.id,
                            AiDifficulty::Normal,
                            params,
                        ))
                    }
                    (None, Some(params)) => {
                        legatum_wasm::session::make_tuned_brain_with_normal_search(
                            &s.state,
                            p.id,
                            params,
                            default_normal_search,
                        )
                    }
                    // --legacy-normal seats play the scripted Normal, without the shipped search.
                    (None, None)
                        if brain_kind(p.id) == BrainKind::Scripted
                            && legacy_normal[p.id.0 as usize] =>
                    {
                        Box::new(ScriptedBrain::with_difficulty(
                            p.faction,
                            seed,
                            p.id,
                            AiDifficulty::Normal,
                        ))
                    }
                    (None, None) if proxy == Some((p.id.0, 6)) => {
                        Box::new(legatum_ai::HumanPlaybookV6Brain::default())
                    }
                    (None, None) if proxy == Some((p.id.0, 7)) => {
                        Box::new(legatum_ai::HumanPlaybookV7Brain::default())
                    }
                    (None, None) if proxy == Some((p.id.0, 8)) => {
                        Box::new(legatum_ai::HumanSpartaBrain::default())
                    }
                    (None, None) if proxy == Some((p.id.0, 9)) => {
                        Box::new(legatum_ai::HumanMongolsBrain::default())
                    }
                    (None, None) => legatum_wasm::session::make_brain_with_normal_search(
                        brain_kind(p.id),
                        &s.state,
                        p.id,
                        default_normal_search,
                    ),
                };
                (p.id, brain)
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    if !record {
        s.history = None;
    }
    let brains: Vec<String> = s
        .state
        .players
        .iter()
        .map(|p| match (strategies[p.id.0 as usize], tuned(p.id)) {
            _ if search_seat(p.id).is_some() => {
                format!(
                    "scripted+search:{}",
                    search_seat(p.id).expect("seat").label()
                )
            }
            (Some(strategy), _) => format!("scripted:{strategy}"),
            (None, Some(params)) => format!("scripted@{}", params.name),
            (None, None) => s.brain_kind(p.id).map_or("human", |k| k.name()).to_string(),
        })
        .collect();
    let mut tape = Tape {
        version: legatum_wasm::tape::TAPE_VERSION,
        setup: setup.clone(),
        initial_hash: if record { s.state.hash() } else { 0 },
        turns: Vec::new(),
    };
    let mut seat_records = vec![crate::seat_record::SeatRecord::default(); setup.players.len()];
    let mut romans: Vec<_> = s
        .state
        .players
        .iter()
        .filter(|p| p.faction == legatum_core::Faction::Rome)
        .map(|p| (p.id, crate::rome_opening::Observer::default()))
        .collect();
    let mut eliminations = Vec::new();
    let mut played = 0u32;
    let mut city_captures = 0;
    let mut athenian_city_captures = 0;
    let mut athenian_free_techs_granted = 0;
    let mut early_war_captures = 0;
    let mut team_vp_turn_75 = BTreeMap::new();
    let mut team_vp_turn_100 = BTreeMap::new();
    let mut telemetry = Collector::new();
    telemetry.observe_initial(&s.state);
    telemetry.capital_falls.observe_initial(&s.state);
    telemetry.proxy =
        proxy.map(|(seat, version)| crate::proxy_benchmark::Game::new(seat, &s.state, version));
    let mut vp_race = crate::vp_race::Observer::default();
    let mut panic = None;
    let mut workable_claims_before = 0;
    let mut workable_claims_after = 0;
    // Decision time per seat and turn (ms), recorded only in games with a search seat.
    let timed = search.iter().any(Option::is_some);
    let mut decision_ms: Vec<Vec<u32>> = vec![Vec::new(); setup.players.len()];
    // City yields reused across turns by the runner's own view builds (as in `Session`).
    let mut view_cache = legatum_core::ViewCache::default();
    let mut decision_out = decision_trace.map(|path| {
        std::io::BufWriter::new(std::fs::File::create(path).expect("create decision trace"))
    });
    let mut training_out = TRAINING.get().map(|t| {
        std::fs::create_dir_all(&t.dir).expect("create training dir");
        std::io::BufWriter::new(
            std::fs::File::create(t.dir.join(format!("game-{}.jsonl", setup.seed)))
                .expect("create training log"),
        )
    });
    let mut training_tracker = legatum_ai::training::OutcomeTracker::default();
    while !s.state.finished && played < safety_cap {
        let orders = match caught(|| {
            if biased_brains.is_empty() {
                s.ai_orders()
            } else {
                let truth = biased_brains
                    .values()
                    .any(|b| b.wants_true_state())
                    .then(|| std::sync::Arc::new(s.state.clone()));
                // The viewer-independent part of every seat's view, built once per turn.
                let public = legatum_core::public_view(&s.state);
                biased_brains
                    .iter_mut()
                    .filter(|(id, _)| s.state.player(**id).alive)
                    .map(|(id, brain)| {
                        if let Some(truth) = &truth {
                            brain.observe_true_state(truth.clone());
                        }
                        let start = Instant::now();
                        let mut view = legatum_core::player_view_cached(
                            &s.state,
                            *id,
                            &public,
                            legatum_core::ViewDetail::Decisions,
                            &mut view_cache,
                        );
                        if ignore_missions[usize::from(id.0)] {
                            view.missions.clear();
                        }
                        let (orders, diagnosis) = if decision_out.is_some() {
                            brain.orders_with_decision_trace(&view)
                        } else {
                            (brain.orders(&view), None)
                        };
                        if let (Some(out), Some(diagnosis)) = (&mut decision_out, diagnosis) {
                            writeln!(
                                out,
                                "{}",
                                serde_json::json!({
                                    "turn": s.state.turn, "seat": id.0,
                                    "faction": format!("{:?}", s.state.player(*id).faction),
                                    "decisions": diagnosis.decisions,
                                    "passes": diagnosis.passes,
                                    "city_passes": diagnosis.city_passes,
                                })
                            )
                            .expect("write decision trace");
                        }
                        if timed {
                            decision_ms[id.0 as usize].push(start.elapsed().as_millis() as u32);
                        }
                        (*id, orders)
                    })
                    .collect()
            }
        }) {
            Ok(orders) => orders,
            Err(error) => {
                panic = Some(error);
                break;
            }
        };
        let mut orders = orders;
        if let Some(out) = &mut training_out {
            train_turn(&s, &mut orders, &mut training_tracker, out);
        }
        telemetry.observe_decisions(&s.state, &orders);
        if s.state.turn <= 100 {
            for (id, observer) in &mut romans {
                observer.before(&s.state, *id);
            }
        }
        let turn = s.state.turn;
        let events = match caught(|| s.step(&orders)) {
            Ok(events) => events,
            Err(error) => {
                panic = Some(error);
                break;
            }
        };
        if let Some(out) = &mut training_out {
            for o in training_tracker.close(&s.state) {
                let _ = writeln!(out, "{}", legatum_ai::training::LogLine::Outcome(o).json());
            }
        }
        workable_claims_before += events
            .iter()
            .filter_map(|event| match event {
                Event::TilesReassigned { tiles, .. } => Some(tiles.len() as u32),
                _ => None,
            })
            .sum::<u32>();
        workable_claims_after += s
            .state
            .map
            .tiles
            .iter()
            .enumerate()
            .filter(|(i, tile)| {
                let Some(source) = tile.city.and_then(|id| s.state.cities.get(&id)) else {
                    return false;
                };
                let at = s.state.map.hex_at(*i);
                tile.owner == Some(source.owner)
                    && at.distance(source.pos)
                        > legatum_core::capital_supply::reach_of(&s.state, source)
                    && s.state.cities.values().any(|other| {
                        other.owner == source.owner
                            && other.id != source.id
                            && at.distance(other.pos)
                                <= legatum_core::capital_supply::reach_of(&s.state, other)
                    })
            })
            .count() as u32;
        observe_events(
            &s.state,
            turn,
            &events,
            &mut telemetry,
            &mut city_captures,
            &mut athenian_city_captures,
            &mut athenian_free_techs_granted,
            &mut early_war_captures,
            &mut eliminations,
        );
        telemetry.capital_falls.observe(turn, &s.state, &events);
        if let Some(metrics) = &mut telemetry.proxy {
            metrics.observe(turn, &s.state, &events);
        }
        for (seat, metrics) in seat_records.iter_mut().enumerate() {
            metrics.observe(legatum_core::PlayerId(seat as u8), turn, &s.state, &events);
        }
        if turn <= 100 {
            for (id, observer) in &mut romans {
                observer.after(
                    *id,
                    turn,
                    &s.state,
                    &events,
                    &mut seat_records[id.0 as usize],
                );
            }
        }
        played += 1;
        telemetry.observe_alliance_upkeep(&s.last_alliance_upkeep);
        telemetry.observe_resolved_turn(turn, &s.state);
        vp_race.observe_resolved_turn(turn, &s.state);
        if turn == 75 {
            team_vp_turn_75 = s
                .state
                .teams()
                .into_iter()
                .map(|t| (t.0, scoring::team_vp(&s.state, t)))
                .collect();
        }
        if turn == 100 {
            team_vp_turn_100 = s
                .state
                .teams()
                .into_iter()
                .map(|t| (t.0, scoring::team_vp(&s.state, t)))
                .collect();
        }
        if record {
            tape.turns.push(TapeTurn {
                turn,
                orders: s.last_orders().clone(),
                hash: s.state.hash().to_string(),
            });
        }
    }
    #[cfg(test)]
    let mut seat_search_configs = Vec::with_capacity(seat_records.len());
    for (seat, metrics) in seat_records.iter_mut().enumerate() {
        metrics.decision_ms = std::mem::take(&mut decision_ms[seat]);
        let id = legatum_core::PlayerId(seat as u8);
        let brain = seat_brain(&biased_brains, &s, seat);
        #[cfg(test)]
        seat_search_configs.push(brain.and_then(|b| b.plan_profile()).and_then(|p| p.search));
        metrics.finish(id, &s.state);
        if let Some(brain) = brain {
            metrics.strategy_switches = brain.strategy_switches().to_vec();
            metrics.threat_log = brain.threat_log().to_vec();
            metrics.campaign_events = brain.campaign_events().to_vec();
            metrics.plan_events = brain.plan_events().to_vec();
            metrics.blocked_expenses = brain.blocked_expenses();
            metrics.search_events = brain.search_events().to_vec();
        }
    }
    let mut game_telemetry = telemetry.finish(&s.state, eliminations.len());
    if let Some(game) = &mut game_telemetry.missions {
        game.ignored_seats = s
            .state
            .players
            .iter()
            .filter(|p| ignore_missions[usize::from(p.id.0)])
            .map(|p| p.id.0)
            .collect();
    }
    game_telemetry.vp_race = Some(vp_race.finish(&s.state));
    Played {
        seat_records,
        telemetry: game_telemetry,
        state: s.state,
        tape,
        eliminations,
        brains,
        strategies,
        turns: played,
        city_captures,
        athenian_city_captures,
        athenian_free_techs_granted,
        early_war_captures,
        workable_claims_before,
        workable_claims_after,
        team_vp_turn_75,
        team_vp_turn_100,
        archive: s.history,
        panic,
        #[cfg(test)]
        seat_search_configs,
    }
}

/// Build the record from a finished play.
pub fn record(index: usize, p: &Played, wall_ms: u64, keep_hashes: bool) -> GameRecord {
    let st = &p.state;
    let alive_teams: BTreeSet<_> = st
        .players
        .iter()
        .filter(|x| x.alive)
        .map(|x| x.team)
        .collect();
    let outcome = if p.panic.is_some() {
        crate::stats::Outcome::Panic
    } else {
        classify(FinalFacts {
            finished: st.finished,
            winner: st.winner.map(|t| t.0),
            alive_teams: alive_teams.len(),
            winner_hold_complete: crate::stats::winner_hold_complete(st),
            winner_holds_last_capital: crate::stats::winner_holds_last_capital(st),
        })
    };
    let winners: Vec<_> = st
        .players
        .iter()
        .filter(|x| Some(x.team) == st.winner)
        .collect();
    let wonder_stats = WonderStats {
        completions: st
            .history
            .chronicle
            .iter()
            .filter_map(|entry| match entry {
                legatum_core::history::Chronicle::GreatWork {
                    turn,
                    player,
                    building,
                    ..
                } => Some(WonderCompletion {
                    turn: *turn,
                    building: *building,
                    player: player.0,
                    faction: st.player(*player).faction,
                }),
                _ => None,
            })
            .collect(),
    };
    GameRecord {
        index,
        seed: st.setup.seed.to_string(),
        outcome,
        victory_type: outcome.victory_type(),
        mirrored: false,
        winner_team: st.winner.map(|t| t.0),
        never_fought: st
            .teams()
            .into_iter()
            .filter(|t| !legatum_core::scoring::has_fought(st, *t))
            .map(|t| t.0)
            .collect(),
        winner_players: winners.iter().map(|x| x.id.0).collect(),
        winner_factions: winners.iter().map(|x| x.faction).collect(),
        turns: p.turns,
        players: st
            .players
            .iter()
            .map(|x| PlayerRecord {
                opening: p.seat_records[x.id.0 as usize].clone(),
                strategy: p.strategies[x.id.0 as usize],
                archetype: p
                    .telemetry
                    .strategy
                    .as_ref()
                    .and_then(|s| s.empires.get(&x.id.0))
                    .map(legatum_sim::diversity::classify),
                id: x.id.0,
                faction: x.faction,
                team: x.team.0,
                brain: p.brains[x.id.0 as usize].clone(),
                difficulty: st.setup.players[x.id.0 as usize].difficulty,
                alive: x.alive,
                vp: scoring::vp_total(st, x.id),
                cities: st.cities_of(x.id).count() as u32,
                techs: legatum_core::eras::known_count(st.setup.rule_experiments, &x.techs) as u32,
                population: st.cities_of(x.id).map(|c| c.population).sum(),
                gold: Some(x.gold),
            })
            .collect(),
        eliminations: p.eliminations.clone(),
        city_captures: p.city_captures,
        athenian_city_captures: p.athenian_city_captures,
        athenian_free_techs_granted: p.athenian_free_techs_granted,
        early_war_captures: p.early_war_captures,
        wonder_stats: Some(wonder_stats),
        workable_claims_before: p.workable_claims_before,
        workable_claims_after: p.workable_claims_after,
        team_vp_turn_75: p.team_vp_turn_75.clone(),
        team_vp_turn_100: p.team_vp_turn_100.clone(),
        max_era: (p.panic.is_none()).then(|| {
            st.players
                .iter()
                .map(|x| legatum_core::eras::era_of(st, x.id))
                .max()
                .unwrap_or(0)
        }),
        telemetry: Some(p.telemetry.clone()),
        wall_ms,
        hashes: if keep_hashes {
            p.tape.turns.iter().map(|t| t.hash.clone()).collect()
        } else {
            vec![]
        },
        panic: p.panic.clone(),
        determinism: None,
    }
}

/// First divergence between two hash sequences: 0 = initial state, n = after turn n.
pub fn first_divergence(a: &Tape, b: &Tape) -> Option<u32> {
    if a.initial_hash != b.initial_hash {
        return Some(0);
    }
    let n = a.turns.len().max(b.turns.len());
    (0..n)
        .find(|&i| a.turns.get(i).map(|t| &t.hash) != b.turns.get(i).map(|t| &t.hash))
        .map(|i| i as u32 + 1)
}

fn caught<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|p| panic_message(&*p))
}

/// Play game `index` (seed = first_seed + index), catching panics; with determinism, play it
/// a second time and compare. Returns the record and, when recording, the tape.
#[cfg(test)]
pub fn run_game(index: usize, first_seed: u64, opts: &RunOpts) -> (GameRecord, Option<Tape>) {
    let (record, tape, _) = run_game_archived(index, first_seed, opts, None);
    (record, tape)
}

pub fn run_game_archived(
    index: usize,
    first_seed: u64,
    opts: &RunOpts,
    archive: Option<&legatum_archive::Archive>,
) -> (GameRecord, Option<Tape>, Option<String>) {
    run_game_archived_with_trace(index, first_seed, opts, archive, None)
}

pub fn run_game_archived_with_trace(
    index: usize,
    first_seed: u64,
    opts: &RunOpts,
    archive: Option<&legatum_archive::Archive>,
    trace_dir: Option<&Path>,
) -> (GameRecord, Option<Tape>, Option<String>) {
    let GamePlan {
        seed,
        opts,
        setup,
        proxy,
        mirrored,
        policies,
        ..
    } = resolve_game_plan(index, first_seed, opts);
    let start = Instant::now();
    let trace_path = trace_dir.map(|dir| dir.join(format!("game-{index:05}-seed-{seed}.jsonl")));
    let first = caught(|| {
        play_with_brains(
            &setup,
            opts.brain,
            proxy,
            opts.record || opts.determinism,
            opts.safety_cap(),
            opts.strategies,
            policies,
            trace_path.as_deref(),
        )
    });
    let wall_ms = start.elapsed().as_millis() as u64;
    let mut first = match first {
        Ok(p) => p,
        Err(msg) => {
            return (
                GameRecord::panicked(index, seed, msg, wall_ms),
                None,
                archive.map(|_| {
                    "game initialization panicked before a history could be recorded".into()
                }),
            );
        }
    };
    let mut rec = record(index, &first, wall_ms, opts.record);
    rec.mirrored = mirrored;
    if opts.determinism {
        rec.determinism = Some(check_determinism(&setup, &opts, proxy, policies, &first));
    }
    let archive_error = archive.and_then(|store| {
        let history = first.archive.as_mut()?;
        history.stop(if first.panic.is_some() {
            "panic"
        } else {
            "stalled"
        });
        store.write(history).err()
    });
    (rec, opts.record.then_some(first.tape), archive_error)
}

fn check_determinism(
    setup: &GameSetup,
    opts: &RunOpts,
    proxy: Option<(u8, u32)>,
    policies: SeatPolicies,
    first: &Played,
) -> DeterminismCheck {
    let fail = |turn, detail: String| DeterminismCheck {
        ok: false,
        first_divergent_turn: turn,
        detail: Some(detail),
    };
    let second = match caught(|| {
        play_with_brains(
            setup,
            opts.brain,
            proxy,
            true,
            opts.safety_cap(),
            opts.strategies,
            policies,
            None,
        )
    }) {
        Ok(p) => p,
        Err(msg) => return fail(None, format!("second play panicked: {msg}")),
    };
    if first.panic.is_some() || second.panic.is_some() {
        return fail(
            None,
            "a play panicked before completing determinism verification".into(),
        );
    }
    if let Some(t) = first_divergence(&first.tape, &second.tape) {
        return fail(Some(t), "per-turn hashes differ between two plays".into());
    }
    // Save/load must keep the hash.
    let saved = legatum_wasm::json::state_to_json(&first.state);
    match legatum_wasm::json::parse_state(&saved) {
        Ok(loaded) if loaded.hash() == first.state.hash() => DeterminismCheck {
            ok: true,
            first_divergent_turn: None,
            detail: None,
        },
        Ok(_) => fail(None, "save/load changed the final hash".into()),
        Err(e) => fail(None, format!("save/load failed: {e}")),
    }
}

/// Every unordered pair plays on the same map/factions twice, with all seat assignments
/// reversed. Twenty games complete one block (10 pairs x 2 orientations). Same-strategy
/// seats remain opponents on their own teams, as in the ordinary eight-empire lobby.
pub fn scheduled_game(index: usize, first_seed: u64, mut opts: RunOpts) -> (u64, RunOpts) {
    if opts.tuning.duel_matrix {
        let (a, b, seat_a) = duel_cell(index);
        let mut factions = std::array::from_fn::<_, 8, _>(|i| legatum_core::Faction::ALL[i]);
        factions[seat_a] = a;
        factions[1 - seat_a] = b;
        opts.lobby.factions = Some(factions);
        return (first_seed.wrapping_add((index / 2) as u64), opts);
    }
    if opts.lobby.mirror {
        if index % 2 == 1 {
            opts.strategies[..opts.lobby.players].reverse();
        }
        return (first_seed.wrapping_add((index / 2) as u64), opts);
    }
    if !opts.strategy_matchups {
        return (first_seed.wrapping_add(index as u64), opts);
    }
    let pairs: Vec<_> = Strategy::ALL
        .iter()
        .enumerate()
        .flat_map(|(i, a)| Strategy::ALL.iter().skip(i + 1).map(move |b| (*a, *b)))
        .collect();
    let (a, b) = pairs[(index / 2) % pairs.len()];
    for (seat, bias) in opts.strategies.iter_mut().enumerate() {
        *bias = Some(if (seat + index).is_multiple_of(2) {
            a
        } else {
            b
        });
    }
    (first_seed.wrapping_add((index / 2) as u64), opts)
}

/// Replay a tape through the core, uninterrupted and across save/load at every turn boundary.
/// `Ok(turns)` when the initial state and every recorded hash match.
pub fn check_tape(json: &str) -> Result<usize, String> {
    let tape = Tape::from_json(json)?;
    caught(|| legatum_wasm::tape::replay_checked(&tape))??;
    Ok(tape.turns.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_sacked_athenian_city_counts_as_a_capture_and_a_sack_but_a_razed_one_does_not() {
        use super::*;
        use legatum_core::{CityId, Faction, Hex, PlayerId};
        let mut setup = GameSetup::all_ai(1);
        setup.players.truncate(2);
        let mut state = legatum_core::new_game(&setup);
        state.players[0].faction = Faction::Athens;
        let razed = |ordered| Event::CityRazed {
            food: None,
            city: CityId(90),
            from: PlayerId(0),
            by: PlayerId(1),
            at: Hex::new(0, 0),
            original_capital: false,
            sack_gold: None,
            camp: None,
            ordered,
            occupied: false,
            legal: None,
        };
        let count = |events: &[Event]| {
            let mut telemetry = crate::telemetry::Collector::default();
            let (mut captures, mut athenian, mut techs, mut early) = (0, 0, 0, 0);
            let mut eliminations = Vec::new();
            observe_events(
                &state,
                10,
                events,
                &mut telemetry,
                &mut captures,
                &mut athenian,
                &mut techs,
                &mut early,
                &mut eliminations,
            );
            let sacks = telemetry.finish(&state, 0).celts_razes.get(&1).copied();
            (athenian, sacks.unwrap_or(0))
        };
        assert_eq!(count(&[razed(false)]), (1, 1));
        assert_eq!(count(&[razed(true)]), (0, 0));
    }

    /// Each elimination is credited to whoever ended that empire, with a fall of Constantinople in
    /// the same turn.
    #[test]
    fn a_fall_of_constantinople_credits_only_its_own_byzantium() {
        use super::*;
        use legatum_core::{CityId, Hex, PlayerId};
        let mut state = legatum_core::new_game(&GameSetup::all_ai(1));
        let (byz, captor, other, ally) = (PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3));
        let razed = |city, from| Event::CityRazed {
            food: None,
            city: CityId(city),
            from,
            by: PlayerId::BARBARIAN,
            at: Hex::new(0, 0),
            original_capital: false,
            sack_gold: None,
            camp: Some(Hex::new(0, 0)),
            ordered: false,
            occupied: false,
            legal: None,
        };
        let captured = |city, from, to| Event::CityCaptured {
            food: None,
            city: CityId(city),
            from,
            to,
            bounty: None,
        };
        let fell = |cities: &[u32]| Event::CapitalFell {
            player: byz,
            captor,
            capital: CityId(1),
            cities: cities.iter().map(|c| CityId(*c)).collect(),
            camps: true,
        };
        let out = |player| Event::PlayerEliminated { player, rebels: 0 };
        let credits = |state: &GameState, events: &[Event]| -> Vec<_> {
            let mut eliminations = Vec::new();
            observe_events(
                state,
                10,
                events,
                &mut crate::telemetry::Collector::default(),
                &mut 0,
                &mut 0,
                &mut 0,
                &mut 0,
                &mut eliminations,
            );
            eliminations.iter().map(|e| (e.player, e.by)).collect()
        };
        // `captor` only occupied the last city `other` owned, and someone sacks it.
        let sacked = |by| {
            let mut e = razed(9, captor);
            if let Event::CityRazed { by: b, legal, .. } = &mut e {
                (*b, *legal) = (by, Some(other));
            }
            e
        };
        // Another empire loses its last city before the fall scatters a town.
        let events = [
            sacked(ally),
            captured(1, byz, captor),
            fell(&[2]),
            razed(2, byz),
            out(byz),
            out(other),
        ];
        assert_eq!(
            credits(&state, &events),
            [(byz.0, Some(1)), (other.0, Some(3))]
        );
        // With nothing to scatter, a town another army took after the capital is not the blow.
        let events = [
            captured(1, byz, captor),
            captured(2, byz, ally),
            fell(&[]),
            out(byz),
        ];
        assert_eq!(credits(&state, &events), [(byz.0, Some(1))]);
        // Losing a conquest of its own that turn did not end `other`.
        for events in [
            [sacked(ally), captured(1, other, captor), out(other)],
            [captured(1, other, captor), sacked(ally), out(other)],
        ] {
            assert_eq!(credits(&state, &events), [(other.0, Some(3))]);
        }
        // A partner that destroyed it did not defeat it.
        state.player_mut(ally).team = state.player(other).team;
        assert_eq!(
            credits(&state, &[sacked(ally), out(other)]),
            [(other.0, None)]
        );
    }

    #[test]
    fn decision_trace_preserves_normal_order_tape() {
        use super::*;
        let mut opts = standard_opts();
        opts.lobby.players = 2;
        opts.lobby.map_size = crate::lobby::MapSize::Small;
        opts.tuning.difficulty = Some(AiDifficulty::Normal);
        opts.safety_cap = Some(8);
        opts.record = true;
        let dir = std::env::temp_dir().join(format!(
            "legatum-decision-trace-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let (off, off_tape, _) = run_game_archived(0, 91917, &opts, None);
        let (on, on_tape, _) = run_game_archived_with_trace(0, 91917, &opts, None, Some(&dir));
        assert!(off.panic.is_none() && on.panic.is_none());
        assert_eq!(off_tape.unwrap().to_json(), on_tape.unwrap().to_json());
        let path = dir.join("game-00000-seed-91917.jsonl");
        let rows = std::fs::read_to_string(&path).unwrap();
        assert!(rows.lines().any(|line| line.contains("\"decisions\"")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn duel_mirrors_policies_with_fixed_setup_and_replays_both_games() {
        use super::*;
        let named = |name: &str| {
            let mut params = legatum_ai::AiParams::builtin();
            params.name = name.into();
            Some(&*Box::leak(Box::new(params)))
        };
        let mut opts = standard_opts();
        opts.lobby = crate::lobby::Config {
            players: 2,
            map_size: crate::lobby::MapSize::Small,
            mirror: true,
            ..Default::default()
        };
        opts.tuning.params = named("a");
        opts.tuning.opponent = named("b");
        opts.record = true;
        opts.determinism = true;
        opts.safety_cap = Some(30);
        let (a, at) = run_game(0, u64::MAX, &opts);
        let (b, bt) = run_game(1, u64::MAX, &opts);
        let (at, bt) = (at.unwrap(), bt.unwrap());
        assert_eq!(at.setup, bt.setup);
        assert_eq!(at.initial_hash, bt.initial_hash);
        assert_eq!((at.setup.width, at.setup.height), (40, 26));
        assert_eq!(a.players.len(), 2);
        assert_eq!(b.players.len(), 2);
        assert!(!a.mirrored && b.mirrored);
        for (game, expected) in [
            (&a, ["scripted@a", "scripted@b"]),
            (&b, ["scripted@b", "scripted@a"]),
        ] {
            assert_eq!(game.panic, None);
            assert!(game.determinism.as_ref().unwrap().ok);
            assert_eq!(game.outcome, crate::stats::Outcome::Stalled);
            assert_eq!(game.victory_type, None);
            for (seat, brain) in game.players.iter().zip(expected) {
                assert_eq!(seat.brain, brain);
                assert!(!seat.opening.won);
                assert!(seat.opening.cities_at_turns["50"].is_none());
            }
        }
        for tape in [at, bt] {
            assert_eq!(check_tape(&tape.to_json()), Ok(30));
        }
        assert_eq!(scheduled_game(2, u64::MAX, opts).0, 0);
    }

    #[test]
    fn lobby_presets_and_seeded_factions_keep_the_default_setup() {
        use super::*;
        use legatum_core::Faction;
        let mut opts = standard_opts();
        let original = setup_for(193, &opts);
        for players in 2..=8 {
            for size in [
                crate::lobby::MapSize::Small,
                crate::lobby::MapSize::Medium,
                crate::lobby::MapSize::Large,
            ] {
                opts.lobby.players = players;
                opts.lobby.map_size = size;
                let setup = setup_for(193, &opts);
                assert_eq!(setup.players, original.players[..players]);
                assert_eq!((setup.width, setup.height), size.dimensions());
                assert_eq!(setup, setup_for(193, &opts));
            }
        }
        opts.lobby = Default::default();
        assert_eq!(original, setup_for(193, &opts));
        opts.lobby.players = 2;
        opts.lobby.factions = Some([Faction::India; 8]);
        assert!(
            setup_for(193, &opts)
                .players
                .iter()
                .all(|p| p.faction == Faction::India)
        );
    }

    #[test]
    fn a_mirrored_lobby_mirrors_the_ignore_policy_only() {
        let mut opts = standard_opts();
        let base = super::setup_for(3430, &opts);
        opts.tuning.ignore_missions[0] = true;
        assert_eq!(super::setup_for(3430, &opts), base);
        opts.lobby.players = 6;
        opts.lobby.mirror = true;
        opts.deals = true;
        let first = super::resolve_game_plan(0, 3430, &opts);
        let other = super::resolve_game_plan(1, 3430, &opts);
        assert!(first.setup.deals && !first.setup.ai_alliances);
        assert_eq!(first.setup, other.setup);
        assert!(first.policies.ignore_missions[0] && other.policies.ignore_missions[5]);
        assert!(!other.policies.ignore_missions[0]);
    }

    fn standard_opts() -> super::RunOpts {
        super::RunOpts::default()
    }

    #[test]
    fn explicit_rome_roster_rotates_through_every_seat() {
        use legatum_core::Faction;
        let mut opts = standard_opts();
        opts.lobby.factions = Some([
            Faction::Rome,
            Faction::Switzerland,
            Faction::India,
            Faction::Byzantium,
            Faction::Germany,
            Faction::Celts,
            Faction::Mongols,
            Faction::Sparta,
        ]);
        opts.lobby.rotate_factions = true;
        for seat in 0..8 {
            let setup = setup_for_game(42, seat, &opts);
            assert_eq!(setup.players[seat].faction, Faction::Rome);
        }
    }

    #[test]
    fn all_factions_plays_every_faction_equally_in_every_seat_and_leaves_the_default_draw() {
        use super::*;
        use legatum_core::Faction;
        let mut opts = standard_opts();
        opts.lobby.players = CENSUS_SEATS;
        let default_rosters: Vec<_> = (0..CENSUS_CYCLE as u64)
            .map(|seed| setup_for(seed, &opts))
            .collect();
        opts.lobby.all_factions = true;
        let mut seats = std::collections::BTreeMap::new();
        for index in 0..CENSUS_CYCLE {
            let setup = setup_for_game(7 + index as u64, index, &opts);
            assert_eq!(setup, setup_for_game(7 + index as u64, index, &opts));
            let roster: std::collections::BTreeSet<_> =
                setup.players.iter().map(|p| p.faction).collect();
            assert_eq!(roster.len(), CENSUS_SEATS, "eight distinct factions");
            for (seat, player) in setup.players.iter().enumerate() {
                *seats.entry((player.faction, seat)).or_insert(0u32) += 1;
            }
        }
        assert_eq!(seats.len(), Faction::ALL.len() * CENSUS_SEATS);
        assert!(seats.values().all(|&n| n == 8), "{seats:?}");
        opts.lobby.all_factions = false;
        for (seed, before) in default_rosters.iter().enumerate() {
            let setup = setup_for(seed as u64, &opts);
            assert_eq!(&setup, before);
            assert!(
                setup
                    .players
                    .iter()
                    .all(|p| !matches!(p.faction, Faction::Rome | Faction::Egypt))
            );
        }
    }

    #[test]
    fn random_all_factions_is_seeded_and_draws_distinct_seats_from_the_full_pool() {
        use super::*;
        use legatum_core::Faction;
        use std::collections::BTreeSet;
        let mut opts = standard_opts();
        opts.lobby.players = 6;
        opts.lobby.random_all_factions = true;
        let mut seen = BTreeSet::new();
        for (index, seed) in ((1u64 << 32)..).take(60).enumerate() {
            let setup = setup_for_game(seed, index, &opts);
            assert_eq!(setup, setup_for_game(seed, 0, &opts));
            assert_eq!(setup.players.len(), 6);
            let roster: BTreeSet<_> = setup.players.iter().map(|p| p.faction).collect();
            assert_eq!(roster.len(), 6);
            seen.extend(roster);
        }
        assert_eq!(seen, BTreeSet::from(Faction::ALL));

        for players in [2, 8] {
            opts.lobby.players = players;
            let setup = setup_for(42, &opts);
            let roster: BTreeSet<_> = setup.players.iter().map(|p| p.faction).collect();
            assert_eq!(setup.players.len(), players);
            assert_eq!(roster.len(), players);
        }
    }

    #[test]
    fn include_faction_pins_rotating_seat_with_random_full_pool_opponents() {
        use super::*;
        use legatum_core::Faction;
        let mut opts = standard_opts();
        opts.lobby.players = 6;
        let default_before: Vec<_> = (1..=60).map(|s| setup_for(s, &opts)).collect();

        opts.lobby.include_faction = Some(Faction::Rome);
        let mut seat_counts = [0u32; 6];
        let mut seen_opponents = std::collections::BTreeSet::new();
        for (idx, seed) in (1u64..=60).enumerate() {
            let setup = setup_for_game(seed, idx, &opts);
            // Shard-invariant: setup depends on `seed`, not `index`.
            assert_eq!(setup, setup_for_game(seed, 0, &opts));
            assert_eq!(setup.players.len(), 6);
            let rome_seats: Vec<usize> = setup
                .players
                .iter()
                .enumerate()
                .filter_map(|(i, p)| (p.faction == Faction::Rome).then_some(i))
                .collect();
            assert_eq!(rome_seats, vec![(seed % 6) as usize]);
            seat_counts[rome_seats[0]] += 1;
            let unique: std::collections::BTreeSet<_> =
                setup.players.iter().map(|p| p.faction).collect();
            assert_eq!(
                unique.len(),
                6,
                "opponents must be drawn without replacement"
            );
            for f in unique {
                if f != Faction::Rome {
                    seen_opponents.insert(f);
                }
            }
        }
        assert_eq!(
            seat_counts, [10; 6],
            "pinned faction must balance all 6 seats"
        );
        assert_eq!(
            seen_opponents.len(),
            Faction::ALL.len() - 1,
            "every other faction in Faction::ALL must appear across 60 random 6p lobbies"
        );

        // Seeds above 2^32 must take the seat modulus in u64 (4_294_967_296 % 6 == 4, not 0).
        let high_seed = 1u64 << 32;
        let high_setup = setup_for_game(high_seed, 0, &opts);
        let high_rome_seats: Vec<usize> = high_setup
            .players
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.faction == Faction::Rome).then_some(i))
            .collect();
        assert_eq!(high_rome_seats, vec![(high_seed % 6) as usize]);
        assert_eq!(high_rome_seats, vec![4]);

        opts.lobby.include_faction = None;
        for (i, before) in default_before.iter().enumerate() {
            assert_eq!(&setup_for((i + 1) as u64, &opts), before);
        }
    }

    #[test]
    fn twenty_standard_games_have_no_panics_and_at_most_two_stalls() {
        let opts = standard_opts();
        // The twenty games are independent and seeded by index, so they play side by side (this one test was the
        // whole critical path of the gate's test step: about 280 s run one after another). Use a dynamic work queue
        // so two slow or capped games never serialize on the same static-stride worker. The checks below run over
        // the finished records in index order, so a failure reads the same as before.
        let workers = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .clamp(2, 6);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut games: Vec<(usize, super::GameRecord)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    let opts = &opts;
                    let next = &next;
                    scope.spawn(move || {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if i >= 20 {
                                break;
                            }
                            done.push((i, super::run_game(i, 8_120_001, opts).0));
                        }
                        done
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        games.sort_by_key(|(i, _)| *i);
        let mut stalls = Vec::new();
        for (_, r) in games {
            assert_eq!(r.panic, None, "seed {}", r.seed);
            assert!(
                !matches!(r.outcome, crate::stats::Outcome::Panic),
                "seed {}",
                r.seed
            );
            // The Defend hysteresis (2026-09-30) moved seed 8120020 into the known late-game
            // title deadlock (600-turn cap with all eight empires alive; Standard validation
            // shows no more stalls than old Normal). Which seeds hit that deadlock moves with any AI
            // change: projects for every empire (2026-11-22) capped 8120007 and 8120019 here while
            // 400-game all-Normal sims kept the stall count level (3 on master, 3 on the branch).
            // Two capped games in twenty are tolerated; three means a real regression.
            if matches!(r.outcome, crate::stats::Outcome::Stalled) {
                assert!(r.players.iter().all(|p| p.alive), "seed {}", r.seed);
                stalls.push(r.seed.clone());
            }
            for p in &r.players {
                assert!((1..=8).contains(&p.opening.rank));
                assert_eq!(p.opening.won, r.winner_players.contains(&p.id));
                if r.turns >= 25 {
                    assert!(p.opening.cities_at_turns["25"].is_some());
                }
            }
        }
        assert!(stalls.len() <= 2, "stalled seeds: {stalls:?}");
    }

    #[test]
    fn extra_settler_games_repeat_exactly_and_replay_from_their_tape() {
        let mut opts = standard_opts();
        opts.rule_experiments.apply("start-settlers=1").unwrap();
        opts.turn_limit = Some(100);
        assert_repeats_exactly(0, 8_220_001, opts);
    }

    /// Sets the game up and plays it twice, compares the whole recordings (setup, orders and hashes),
    /// then replays one with a save and load at every turn.
    /// `tests/builds_agree.rs` compares the same games between two builds.
    fn assert_repeats_exactly(index: usize, first_seed: u64, mut opts: super::RunOpts) {
        opts.record = true;
        let play = || {
            let (record, tape) = super::run_game(index, first_seed, &opts);
            assert_eq!(record.panic, None);
            (record.turns as usize, tape.unwrap())
        };
        let ((turns, first), (_, second)) = (play(), play());
        assert_eq!(super::first_divergence(&first, &second), None);
        let json = first.to_json();
        assert!(
            json == second.to_json(),
            "game {index}: setup or orders differ"
        );
        assert_eq!(super::check_tape(&json), Ok(turns));
    }

    #[test]
    fn default_ai_games_repeat_exactly_and_replay_from_their_tapes() {
        for index in 0..3 {
            let mut opts = standard_opts();
            opts.brain = super::BrainMode::Mixed;
            opts.turn_limit = Some(80);
            assert_repeats_exactly(index, u64::MAX - 2, opts);
        }
    }

    #[test]
    fn scripted_normal_game_repeats_exactly_and_replays_from_its_tape() {
        let mut opts = standard_opts();
        opts.tuning.difficulty = Some(legatum_core::AiDifficulty::Normal);
        opts.turn_limit = Some(160);
        assert_repeats_exactly(0, 3_200_001, opts);
    }

    #[test]
    fn search_duel_seat_replays_exactly_and_logs_its_searches() {
        let mut opts = standard_opts();
        opts.lobby.players = 2;
        opts.lobby.map_size = crate::lobby::MapSize::Small;
        opts.tuning = super::Tuning {
            difficulty: Some(legatum_core::AiDifficulty::Normal),
            search: Some(legatum_ai::search::SearchConfig::parse("k=2,h=6,d=2,t,p").unwrap()),
            search_rotation: true,
            duel_matrix: true,
            ..Default::default()
        };
        opts.turn_limit = Some(60);
        opts.determinism = true;
        // Game 3 is pair (Switzerland, India) with side A (the search seat) in seat 1.
        let (record, _) = super::run_game(3, 7_100_001, &opts);
        assert_eq!(record.panic, None);
        assert!(
            record.determinism.as_ref().unwrap().ok,
            "{:?}",
            record.determinism
        );
        let seat = record.players.iter().find(|p| p.id == 1).unwrap();
        assert!(seat.brain.starts_with("scripted+search"), "{}", seat.brain);
        assert_eq!(
            (record.players[1].faction, record.players[0].faction),
            (legatum_core::Faction::ALL[0], legatum_core::Faction::ALL[1])
        );
    }

    #[test]
    fn mirrored_search_rotation_reverses_search_seat_on_second_orientation() {
        let mut opts = standard_opts();
        opts.lobby.players = 2;
        opts.lobby.map_size = crate::lobby::MapSize::Small;
        opts.lobby.mirror = true;
        opts.tuning = super::Tuning {
            difficulty: Some(legatum_core::AiDifficulty::Normal),
            search: Some(legatum_ai::search::SearchConfig::parse("k=2,h=4,d=1").unwrap()),
            search_rotation: true,
            ..Default::default()
        };
        opts.safety_cap = Some(2);
        let (a, _) = super::run_game(0, 7777, &opts);
        let (b, _) = super::run_game(1, 7777, &opts);
        assert_eq!(a.panic, None);
        assert_eq!(b.panic, None);
        assert!(!a.mirrored && b.mirrored);
        assert!(a.players[0].brain.starts_with("scripted+search:"));
        assert_eq!(a.players[1].brain, "scripted");
        assert_eq!(b.players[0].brain, "scripted");
        assert!(b.players[1].brain.starts_with("scripted+search:"));
    }

    #[test]
    fn mirrored_difficulty_rotation_keeps_search_paired_with_its_seat() {
        let named = |name: &str| {
            let mut params = legatum_ai::AiParams::builtin();
            params.name = name.into();
            Some(&*Box::leak(Box::new(params)))
        };
        let cand = named("cand");
        let opp = named("opp");
        for (offset, unmirrored_diffs) in [
            (
                1u8,
                [
                    legatum_core::AiDifficulty::Easy,
                    legatum_core::AiDifficulty::Normal,
                ],
            ),
            (
                2u8,
                [
                    legatum_core::AiDifficulty::Normal,
                    legatum_core::AiDifficulty::VeryEasy,
                ],
            ),
        ] {
            let mut opts = standard_opts();
            opts.lobby.players = 2;
            opts.lobby.map_size = crate::lobby::MapSize::Small;
            opts.lobby.mirror = true;
            opts.difficulty_rotation = Some(offset);
            opts.tuning = super::Tuning {
                params: cand,
                opponent: opp,
                search: Some(legatum_ai::search::SearchConfig::parse("k=2,h=4,d=1").unwrap()),
                search_rotation: true,
                ..Default::default()
            };
            opts.record = true;
            opts.safety_cap = Some(1);
            assert!(super::validate_search_schedule(&opts, 4).is_ok());

            // Exercise two full pairs (indices 0, 1 -> seed 552001; indices 2, 3 -> seed 552002).
            for pair in 0..2 {
                let (a, at) = super::run_game(pair * 2, 552001, &opts);
                let (b, bt) = super::run_game(pair * 2 + 1, 552001, &opts);
                assert_eq!(a.seed, (552001 + pair as u64).to_string());
                assert_eq!(b.seed, a.seed);
                assert_eq!(a.panic, None);
                assert_eq!(b.panic, None);
                assert!(!a.mirrored && b.mirrored);
                // Same factions stay on each seat, while (difficulty, search, params) mirror cleanly.
                assert_eq!(a.players[0].faction, b.players[0].faction);
                assert_eq!(a.players[1].faction, b.players[1].faction);
                assert_eq!(a.players[0].difficulty, unmirrored_diffs[0]);
                assert_eq!(a.players[1].difficulty, unmirrored_diffs[1]);
                assert_eq!(b.players[0].difficulty, unmirrored_diffs[1]);
                assert_eq!(b.players[1].difficulty, unmirrored_diffs[0]);

                // The search seat rotates over both levels, one pair at a time.
                let search_seat = pair;
                let mirrored_search_seat = 1 - search_seat;
                assert!(
                    a.players[search_seat].brain.starts_with("scripted+search:"),
                    "offset {offset} pair {pair} unmirrored: {:?}",
                    a.players
                );
                assert!(
                    a.players[1 - search_seat].brain.starts_with("scripted@"),
                    "offset {offset} pair {pair} unmirrored non-search: {:?}",
                    a.players
                );
                assert!(
                    b.players[mirrored_search_seat]
                        .brain
                        .starts_with("scripted+search:"),
                    "offset {offset} pair {pair} mirrored: {:?}",
                    b.players
                );
                assert!(
                    b.players[1 - mirrored_search_seat]
                        .brain
                        .starts_with("scripted@"),
                    "offset {offset} pair {pair} mirrored non-search: {:?}",
                    b.players
                );
                for tape in [at.unwrap(), bt.unwrap()] {
                    assert_eq!(super::check_tape(&tape.to_json()), Ok(1));
                }
            }
        }
    }

    #[test]
    fn search_rotation_takes_any_level_and_rejects_schedules_with_no_scripted_seat() {
        let search = Some(legatum_ai::search::SearchConfig::parse("k=2,h=4,d=1").unwrap());

        // Every level plays the same AI, so [Very Easy, Easy] seats can search too.
        let mut opts = standard_opts();
        opts.lobby.players = 2;
        opts.difficulty_rotation = Some(0);
        opts.tuning = super::Tuning {
            search,
            search_rotation: true,
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&opts, 2).is_ok());

        // Random brain -> no scripted seats -> rejected.
        let mut random = standard_opts();
        random.brain = super::BrainMode::Random;
        random.tuning = super::Tuning {
            difficulty: Some(legatum_core::AiDifficulty::Normal),
            search,
            search_rotation: true,
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&random, 2).is_err());

        // Strategy biases on every seat -> no un-biased scripted seats -> rejected.
        let mut biased = standard_opts();
        biased.strategies = [Some(legatum_ai::Strategy::Rush); 8];
        biased.tuning = super::Tuning {
            difficulty: Some(legatum_core::AiDifficulty::Normal),
            search,
            search_rotation: true,
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&biased, 2).is_err());

        // Duel-matrix + difficulty-rotation 2: side A is Normal in game 0 and Very Easy in game 1, and
        // searches in both.
        for duel_opponent in [None, Some(super::DuelOpponent::Proxy(7))] {
            let mut duel_rot = standard_opts();
            duel_rot.lobby.players = 2;
            duel_rot.difficulty_rotation = Some(2);
            duel_rot.tuning = super::Tuning {
                search,
                search_rotation: true,
                duel_matrix: true,
                duel_opponent,
                ..Default::default()
            };
            assert!(super::validate_search_schedule(&duel_rot, 2).is_ok());
            for game in 0..2 {
                let plan = super::resolve_game_plan(game, 552001, &duel_rot);
                assert_eq!(plan.rotated_search_seat, Some(game));
                assert_eq!(plan.policies.search[1 - game], None);
            }
        }

        // Duel-matrix + mixed brain + Normal: seat 1 is Random -> rejected both with and without proxy.
        for duel_opponent in [None, Some(super::DuelOpponent::Proxy(7))] {
            let mut duel_mixed = standard_opts();
            duel_mixed.lobby.players = 2;
            duel_mixed.brain = super::BrainMode::Mixed;
            duel_mixed.tuning = super::Tuning {
                difficulty: Some(legatum_core::AiDifficulty::Normal),
                search,
                search_rotation: true,
                duel_matrix: true,
                duel_opponent,
                ..Default::default()
            };
            let err = super::validate_search_schedule(&duel_mixed, 2).unwrap_err();
            assert!(
                err.contains("side A") && err.contains("seat 1"),
                "mixed duel_opponent={duel_opponent:?}: {err}"
            );
        }

        // Uniform Normal duel-matrix (both with and without proxy) passes and moves search with side A.
        for duel_opponent in [None, Some(super::DuelOpponent::Proxy(7))] {
            let mut duel_ok = standard_opts();
            duel_ok.lobby.players = 2;
            duel_ok.lobby.map_size = crate::lobby::MapSize::Small;
            duel_ok.safety_cap = Some(1);
            duel_ok.tuning = super::Tuning {
                difficulty: Some(legatum_core::AiDifficulty::Normal),
                search,
                search_rotation: true,
                duel_matrix: true,
                duel_opponent,
                ..Default::default()
            };
            assert!(super::validate_search_schedule(&duel_ok, 2).is_ok());
            let (g0, _) = super::run_game(0, 552001, &duel_ok);
            let (g1, _) = super::run_game(1, 552001, &duel_ok);
            assert_eq!(g0.panic, None);
            assert_eq!(g1.panic, None);
            assert!(g0.players[0].brain.starts_with("scripted+search:"));
            assert!(g1.players[1].brain.starts_with("scripted+search:"));
            let expected_b = if duel_opponent.is_some() {
                "proxy"
            } else {
                "scripted"
            };
            assert_eq!(g0.players[1].brain, expected_b);
            assert_eq!(g1.players[0].brain, expected_b);
        }
    }

    #[test]
    fn duel_opponent_names_a_proxy_version() {
        use super::DuelOpponent;
        assert_eq!("proxy6".parse(), Ok(DuelOpponent::Proxy(6)));
        assert_eq!("proxy7".parse(), Ok(DuelOpponent::Proxy(7)));
        assert_eq!("proxy8o".parse(), Ok(DuelOpponent::Proxy(8)));
        assert_eq!("proxy8g".parse(), Ok(DuelOpponent::Proxy(9)));
        assert!("proxy5".parse::<DuelOpponent>().is_err());
        assert!("proxy4".parse::<DuelOpponent>().is_err());
        assert!("rush".parse::<DuelOpponent>().is_err());
    }

    #[test]
    fn duel_proxy_plays_side_b_and_replays_exactly() {
        let mut opts = standard_opts();
        opts.lobby.players = 2;
        opts.lobby.map_size = crate::lobby::MapSize::Small;
        opts.tuning = super::Tuning {
            difficulty: Some(legatum_core::AiDifficulty::Normal),
            duel_matrix: true,
            duel_opponent: Some(super::DuelOpponent::Proxy(6)),
            ..Default::default()
        };
        opts.turn_limit = Some(60);
        opts.determinism = true;
        // Game 3: side A in seat 1, so the proxy takes seat 0; game 2 the other way round.
        for (index, proxy_seat) in [(3, 0u8), (2, 1u8)] {
            let (record, _) = super::run_game(index, 7_100_001, &opts);
            assert_eq!(record.panic, None);
            assert!(
                record.determinism.as_ref().unwrap().ok,
                "{:?}",
                record.determinism
            );
            for p in &record.players {
                assert_eq!(p.brain == "proxy", p.id == proxy_seat, "{}", p.brain);
            }
            let proxy = record.telemetry.as_ref().unwrap().proxy.as_ref().unwrap();
            assert_eq!(proxy.seat, proxy_seat);
        }
    }

    use super::*;

    #[test]
    fn constructed_resolution_events_are_counted_once_and_separately() {
        use legatum_core::events::Defender;
        use legatum_core::{Breakdown, CityId, Hex, PlayerId, UnitId, UnitKind};
        let battle = |ranged, meeting| Event::Battle {
            attacker: UnitId(0).into(),
            attacker_owner: PlayerId(0),
            attacker_at: None,
            defender: Defender::Unit {
                unit: UnitId(1),
                owner: PlayerId(1),
                unit_kind: UnitKind::Scout,
            },
            at: Hex::new(0, 0),
            attacker_strength: Breakdown::default(),
            defender_strength: Breakdown::default(),
            damage_to_attacker: 0,
            damage_to_defender: 20,
            attacker_roll: 100,
            defender_roll: 100,
            attacker_hp_after: 100,
            defender_hp_after: 80,
            ranged,
            meeting,
            air_strike: false,
            defender_leaving: false,
            support_shared: 0,
            support_reply: 0,
            garrison_loss: 0,
        };
        let events = vec![
            battle(false, false),
            battle(true, false),
            battle(false, true),
            Event::CityCaptured {
                food: None,
                city: CityId(2),
                from: PlayerId(1),
                to: PlayerId(0),
                bounty: None,
            },
            Event::CityCaptured {
                food: None,
                city: CityId(2),
                from: PlayerId(0),
                to: PlayerId(1),
                bounty: None,
            },
            Event::SettlerCaptured {
                unit: UnitId(3),
                from: PlayerId(1),
                to: PlayerId(0),
                at: Hex::new(0, 0),
            },
            Event::PlayerEliminated {
                player: PlayerId(1),
                rebels: 0,
            },
            Event::UnitDestroyed {
                unit: UnitId(1),
                owner: PlayerId(1),
                unit_kind: UnitKind::Scout,
                at: Hex::new(0, 0),
                unit_name: None,
            },
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "attack failed".into(),
            },
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "Ranged attack by unit 1 failed: This unit can't shoot past the mountain"
                    .into(),
            },
        ];
        let (mut metrics, mut cities, mut eliminations) = (Collector::default(), 0, Vec::new());
        let mut early = 0;
        let mut athenian = 0;
        let mut free_techs = 0;
        let state = legatum_core::new_game(&GameSetup::all_ai(1));
        observe_events(
            &state,
            12,
            &events,
            &mut metrics,
            &mut cities,
            &mut athenian,
            &mut free_techs,
            &mut early,
            &mut eliminations,
        );
        assert_eq!(early, 2);
        let metrics = metrics.finish(&state, eliminations.len());
        assert_eq!(metrics.investments[&0].blocked_ranged_attacks, 1);
        assert_eq!(
            (metrics.battles, cities, metrics.settler_captures),
            (3, 2, 1)
        );
        assert_eq!(
            eliminations,
            vec![Elimination {
                player: 1,
                turn: 12,
                // A capture only occupies a city, so it ends nobody.
                by: None,
            }]
        );
        // In an all-war benchmark the capture ends the empire, and the captor is credited.
        let mut all_war = state.clone();
        all_war.setup.legacy_all_war = true;
        let mut credited = Vec::new();
        observe_events(
            &all_war,
            12,
            &events,
            &mut Collector::default(),
            &mut 0,
            &mut 0,
            &mut 0,
            &mut 0,
            &mut credited,
        );
        assert_eq!(credited[0].by, Some(0));
        let mut summary = crate::telemetry::TelemetrySummary::default();
        summary.observe(crate::telemetry::Sample {
            telemetry: Some(&metrics),
            city_captures: cities,
            eliminations: eliminations.len(),
            finished: true,
            winner: None,
            winner_players: &[],
        });
        assert_eq!(summary.events.battles.total, 3);
        assert_eq!(summary.events.city_captures.total, 2);
        assert_eq!(summary.events.settler_captures.total, 1);
        assert_eq!(metrics.elimination_count, 1);
        assert_eq!(summary.events.eliminations.total, 1);
        assert_eq!(summary.events.city_captures.observed_games, 1);
        assert_eq!(summary.events.city_captures.games_with_events, 1);
    }

    fn tape(hashes: &[&str]) -> Tape {
        Tape {
            version: legatum_wasm::tape::TAPE_VERSION,
            setup: GameSetup::all_ai(1),
            initial_hash: 5,
            turns: hashes
                .iter()
                .enumerate()
                .map(|(i, h)| TapeTurn {
                    turn: i as u32 + 1,
                    orders: Default::default(),
                    hash: h.to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn divergence_detection() {
        assert_eq!(
            first_divergence(&tape(&["1", "2"]), &tape(&["1", "2"])),
            None
        );
        assert_eq!(
            first_divergence(&tape(&["1", "2"]), &tape(&["1", "3"])),
            Some(2)
        );
        assert_eq!(first_divergence(&tape(&["1", "2"]), &tape(&["1"])), Some(2));
        let mut b = tape(&["1"]);
        b.initial_hash = 6;
        assert_eq!(first_divergence(&tape(&["1"]), &b), Some(0));
    }

    #[test]
    fn mixed_brains_alternate() {
        use legatum_core::PlayerId;
        assert_eq!(BrainMode::Mixed.brain_for(PlayerId(0)), BrainKind::Scripted);
        assert_eq!(BrainMode::Mixed.brain_for(PlayerId(3)), BrainKind::Random);
        assert_eq!(BrainMode::Random.brain_for(PlayerId(0)), BrainKind::Random);
    }

    #[test]
    fn turn_limit_override() {
        let opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: Some(20),
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: false,
            determinism: false,
            tuning: Tuning::default(),
        };
        assert_eq!(setup_for(9, &opts).turn_limit, Some(20));
        assert_eq!(setup_for(9, &opts).seed, 9);
    }

    #[test]
    fn tournament_balances_every_pair_faction_and_start_with_wrapping_seeds() {
        let opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: None,
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: true,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: false,
            determinism: false,
            tuning: Tuning::default(),
        };
        let mut pairs = BTreeSet::new();
        for i in (0..30).step_by(2) {
            let (seed_a, a) = scheduled_game(i, u64::MAX - 1, opts);
            let (seed_b, b) = scheduled_game(i + 1, u64::MAX - 1, opts);
            assert_eq!(seed_a, seed_b);
            assert_eq!(seed_a, (u64::MAX - 1).wrapping_add((i / 2) as u64));
            assert_eq!(setup_for(seed_a, &a), setup_for(seed_b, &b));
            pairs.insert((a.strategies[0].unwrap(), a.strategies[1].unwrap()));
            for seat in 0..8 {
                assert_ne!(a.strategies[seat], b.strategies[seat]);
                assert_eq!(a.strategies[seat], b.strategies[(seat + 1) % 8]);
            }
        }
        assert_eq!(pairs.len(), 10);
    }

    /// A proxy plays the human's part, so it keeps full strength against easier AI empires.
    #[test]
    fn an_easier_level_never_handicaps_the_proxy() {
        let very_easy = AiDifficulty::VeryEasy;
        for (rotate, mirror) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut opts = standard_opts();
            opts.lobby.players = 6;
            opts.lobby.mirror = mirror;
            opts.proxy = Some(crate::proxy_benchmark::Config {
                seat: 1,
                rotate,
                difficulty: very_easy,
                start: crate::proxy_benchmark::ProxyStart::Peace,
                version: 7,
            });
            for index in 0..12 {
                let plan = super::resolve_game_plan(index, 552001, &opts);
                let proxy = usize::from(plan.proxy.unwrap().0);
                for (seat, p) in plan.setup.players.iter().enumerate() {
                    let want = if seat == proxy {
                        AiDifficulty::Normal
                    } else {
                        very_easy
                    };
                    assert_eq!(p.difficulty, want, "game {index} seat {seat}");
                }
            }
        }
        let mut duel = standard_opts();
        duel.lobby.players = 2;
        duel.tuning = super::Tuning {
            difficulty: Some(very_easy),
            duel_matrix: true,
            duel_opponent: Some(super::DuelOpponent::Proxy(7)),
            ..Default::default()
        };
        for game in 0..2 {
            let players = super::resolve_game_plan(game, 552001, &duel).setup.players;
            assert_eq!(players[game].difficulty, very_easy);
            assert_eq!(players[1 - game].difficulty, AiDifficulty::Normal);
        }
    }

    #[test]
    fn difficulty_rotation_balances_each_faction_and_preserves_starts() {
        let mut opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: None,
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: false,
            determinism: false,
            tuning: Tuning::default(),
        };
        for seed in [930001, 930002, u64::MAX] {
            opts.difficulty_rotation = None;
            let normal = setup_for(seed, &opts);
            assert!(
                normal
                    .players
                    .iter()
                    .all(|p| p.difficulty == AiDifficulty::Normal)
            );
            let mut exposure = BTreeMap::<_, BTreeSet<_>>::new();
            for offset in 0..3 {
                opts.difficulty_rotation = Some(offset);
                let mut rotated = setup_for(seed, &opts);
                assert_eq!(
                    legatum_core::mapgen::generate(&rotated),
                    legatum_core::mapgen::generate(&normal)
                );
                for (seat, p) in rotated.players.iter_mut().enumerate() {
                    assert_eq!(
                        p.difficulty,
                        [
                            AiDifficulty::VeryEasy,
                            AiDifficulty::Easy,
                            AiDifficulty::Normal
                        ][(seat + usize::from(offset)) % 3]
                    );
                    exposure.entry(p.faction).or_default().insert(p.difficulty);
                    p.difficulty = AiDifficulty::Normal;
                }
                assert_eq!(rotated, normal, "only difficulty may change");
            }
            assert_eq!(exposure.len(), 8);
            assert!(exposure.values().all(|ds| ds.len() == 3));
        }
    }

    #[test]
    fn safety_cap_stalls_without_awarding_victory_and_replays_deterministically() {
        let mut opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: None,
            brain: BrainMode::Mixed,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: true,
            determinism: true,
            tuning: Tuning::default(),
        };
        assert_eq!(opts.safety_cap(), 1200);
        let setup = setup_for(1, &opts);
        assert_eq!(setup.turn_limit, None);
        opts.safety_cap = Some(2);
        let (record, tape) = run_game(0, 1, &opts);
        assert_eq!(record.outcome, crate::stats::Outcome::Stalled);
        assert_eq!((record.turns, record.winner_team), (2, None));
        assert!(record.determinism.unwrap().ok);
        let tape = tape.unwrap();
        assert_eq!(check_tape(&tape.to_json()), Ok(2));
        let mut final_state = tape.initial_state();
        for turn in &tape.turns {
            final_state = legatum_core::resolve_turn(&final_state, &turn.orders).0;
        }
        for player in &record.players {
            assert_eq!(
                player.gold,
                Some(final_state.player(legatum_core::PlayerId(player.id)).gold)
            );
        }

        opts.turn_limit = Some(1);
        let (record, _) = run_game(0, 1, &opts);
        assert_eq!(record.turns, 1);
        assert!(matches!(
            record.outcome,
            crate::stats::Outcome::TurnLimit | crate::stats::Outcome::Draw
        ));
    }

    #[test]
    fn empty_params_reproduce_stock_tapes() {
        let empty = Box::leak(Box::new(
            serde_json::from_str::<legatum_ai::AiParams>(r#"{"schema":1,"name":"empty"}"#).unwrap(),
        ));
        let builtin = Box::leak(Box::new(legatum_ai::AiParams::builtin()));
        // A params file never changes which AI a seat plays: the shipped Normal, or the plain
        // scripted one with --legacy-normal.
        for (difficulty, legacy) in [
            (AiDifficulty::VeryEasy, false),
            (AiDifficulty::Easy, false),
            (AiDifficulty::Normal, false),
            (AiDifficulty::Normal, true),
        ] {
            let mut opts = RunOpts {
                lobby: Default::default(),
                rule_experiments: Default::default(),
                barbarians: false,
                deals: false,
                safety_cap: None,
                turn_limit: Some(80),
                brain: BrainMode::Scripted,
                difficulty_rotation: None,
                proxy: None,
                strategies: [None; 8],
                strategy_matchups: false,
                record: true,
                determinism: false,
                tuning: Tuning {
                    difficulty: Some(difficulty),
                    ..Tuning::default()
                },
            };
            opts.tuning.legacy_normal = [legacy; 8];
            let (_, tape) = run_game(0, 720001, &opts);
            let stock = tape.unwrap().to_json();
            // One file for every seat, a different file for each half, and a file for one half.
            for (params, opponent) in [
                (Some(&*empty), None),
                (Some(&*builtin), Some(&*empty)),
                (None, Some(&*empty)),
            ] {
                opts.tuning.params = params;
                opts.tuning.opponent = opponent;
                let (_, tape) = run_game(0, 720001, &opts);
                assert!(
                    stock == tape.unwrap().to_json(),
                    "{difficulty:?}, legacy {legacy}"
                );
            }
        }
    }

    #[test]
    fn decision_genes_change_tapes_without_personality_changes() {
        let mut params = legatum_ai::AiParams::builtin();
        params.decisions.production_settler_percent = 40;
        params.decisions.research_military_percent = 200;
        params.decisions.research_economy_percent = 40;
        params.validate().unwrap();
        let mut opts = RunOpts {
            lobby: Default::default(),
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            safety_cap: None,
            turn_limit: Some(60),
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            record: true,
            determinism: true,
            tuning: Tuning {
                difficulty: Some(AiDifficulty::Normal),
                ..Tuning::default()
            },
        };
        let (_, stock) = run_game(0, 720002, &opts);
        opts.tuning.params = Some(Box::leak(Box::new(params)));
        let (record, tuned) = run_game(0, 720002, &opts);
        assert!(record.determinism.unwrap().ok);
        let tape = tuned.unwrap();
        assert_ne!(stock.unwrap().turns, tape.turns);
        assert_eq!(check_tape(&tape.to_json()), Ok(tape.turns.len()));
    }

    #[test]
    fn tuned_seats_alternate_by_game_and_replay_deterministically() {
        use legatum_ai::{AiParams, KnobValues};
        let knobs = |v| KnobValues {
            expansion: v,
            military: v,
            science: v,
            economy: v,
            aggression: v,
        };
        let params = |name: &str, v| -> &'static AiParams {
            Box::leak(Box::new(AiParams {
                schema: 1,
                name: name.into(),
                factions: legatum_core::Faction::ALL
                    .into_iter()
                    .map(|f| (f, knobs(v)))
                    .collect(),
                ..Default::default()
            }))
        };
        let opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: Some(25),
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: true,
            determinism: true,
            tuning: Tuning {
                params: Some(params("cand", 90)),
                opponent: Some(params("league", 10)),
                difficulty: Some(AiDifficulty::Normal),
                ..Default::default()
            },
        };
        let (rec, tape) = run_game(1, 4242, &opts);
        assert_eq!(rec.panic, None);
        assert!(
            rec.determinism.as_ref().unwrap().ok,
            "{:?}",
            rec.determinism
        );
        for p in &rec.players {
            let want = if (p.id as usize + 1) % 2 == 1 {
                "scripted@league"
            } else {
                "scripted@cand"
            };
            assert_eq!(p.brain, want);
            assert_eq!(p.difficulty, AiDifficulty::Normal);
        }
        let tape = tape.unwrap();
        assert_eq!(check_tape(&tape.to_json()), Ok(tape.turns.len()));
        // Different decisions from the stock AI on the same map: the knobs really reach the brains.
        let stock = RunOpts {
            tuning: Tuning {
                difficulty: Some(AiDifficulty::Normal),
                ..Tuning::default()
            },
            ..opts
        };
        let (_, stock_tape) = run_game(1, 4242, &stock);
        assert_ne!(stock_tape.unwrap().turns, tape.turns);
    }

    #[test]
    fn panics_become_records() {
        // new_game is unimplemented on this branch; after the merge this plays a real game.
        let opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: Some(3),
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: None,
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: true,
            determinism: true,
            tuning: Tuning::default(),
        };
        let (rec, tape) = run_game(2, 10, &opts);
        assert_eq!(rec.seed, "12");
        if rec.outcome == crate::stats::Outcome::Panic {
            assert!(rec.panic.is_some());
            assert!(tape.is_none());
        } else {
            assert!(rec.turns <= 4);
            assert!(rec.determinism.unwrap().ok);
            assert_eq!(tape.unwrap().turns.len(), rec.hashes.len());
        }
    }

    #[test]
    fn short_game_is_deterministic_and_tape_replays() {
        for rule_experiments in [
            Default::default(),
            legatum_core::experiments::RuleExperiments {
                settler_escalation: true,
                city_research: true,
                expansion_coalitions: true,
                no_purchase_under_threat: true,
                frontier_cities: true,
                market_plunder: true,
                wall_masonry: true,
                ..Default::default()
            },
        ] {
            let opts = RunOpts {
                lobby: Default::default(),
                barbarians: false,
                deals: false,
                safety_cap: None,
                turn_limit: Some(30),
                brain: BrainMode::Mixed,
                difficulty_rotation: None,
                proxy: None,
                strategies: [None; 8],
                strategy_matchups: false,
                rule_experiments,
                record: true,
                determinism: true,
                tuning: Tuning::default(),
            };
            let (rec, tape) = run_game(0, 12345, &opts);
            assert_eq!(rec.panic, None);
            assert!(
                rec.determinism.as_ref().unwrap().ok,
                "{:?}",
                rec.determinism
            );
            let tape = tape.unwrap();
            let decoded = Tape::from_json(&tape.to_json()).unwrap();
            assert_eq!(decoded.setup.rule_experiments, rule_experiments);
            assert_eq!(check_tape(&tape.to_json()), Ok(tape.turns.len()));
        }
    }

    /// The tape holds the orders a turn resolved, including the shot `Session::step` adds for an
    /// occupation-locked ranged unit on `AutoFire` (issue #587: game 14 of this lobby diverged
    /// on replay at turn 232 when the tape kept only the brains' orders).
    #[test]
    fn proxy_tape_with_automatic_shots_replays() {
        let opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: None,
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: Some(crate::proxy_benchmark::Config {
                seat: 0,
                rotate: true,
                difficulty: AiDifficulty::Normal,
                start: crate::proxy_benchmark::ProxyStart::Peace,
                version: 7,
            }),
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: true,
            deals: false,
            record: true,
            determinism: false,
            tuning: Tuning::default(),
        };
        let (rec, tape) = run_game(14, 7_100_001, &opts);
        assert_eq!(rec.panic, None);
        assert_eq!(check_tape(&tape.unwrap().to_json()), Ok(rec.turns as usize));
    }

    #[test]
    fn proxy_plays_complete_games_without_panics_or_stalls_and_repeats_hashes() {
        let opts = RunOpts {
            lobby: Default::default(),
            safety_cap: None,
            turn_limit: None,
            brain: BrainMode::Scripted,
            difficulty_rotation: None,
            proxy: Some(crate::proxy_benchmark::Config {
                seat: 0,
                rotate: true,
                difficulty: AiDifficulty::Normal,
                start: crate::proxy_benchmark::ProxyStart::War,
                version: legatum_ai::PROXY_V7_VERSION,
            }),
            strategies: [None; 8],
            strategy_matchups: false,
            rule_experiments: Default::default(),
            barbarians: false,
            deals: false,
            record: true,
            determinism: true,
            tuning: Tuning::default(),
        };
        let (rec, _) = run_game(0, 700_001, &opts);
        assert_eq!(rec.panic, None);
        assert!(!matches!(
            rec.outcome,
            crate::stats::Outcome::Stalled | crate::stats::Outcome::Panic
        ));
        assert!(rec.determinism.as_ref().is_some_and(|d| d.ok));
        let proxy = rec.telemetry.as_ref().unwrap().proxy.as_ref().unwrap();
        assert_eq!(proxy.seat, 0);
        assert_eq!(rec.players.iter().filter(|p| p.brain == "proxy").count(), 1);
        assert_eq!(
            rec.players.iter().filter(|p| p.brain == "scripted").count(),
            7
        );
    }

    #[test]
    fn rival_search_assigns_focal_and_rival_profiles_and_preserves_none_baseline() {
        let focal_cfg = legatum_ai::search::SearchConfig::parse("k=0,jt,jtd=1,vf,wp").unwrap();
        let rival_cfg = legatum_ai::search::SearchConfig::live_normal();
        let fast_cfg = legatum_ai::search::SearchConfig::fast_normal();

        // Guardrail: combining --search and --rival-search without --search-rotation is rejected.
        let mut bad = standard_opts();
        bad.tuning = super::Tuning {
            difficulty: Some(AiDifficulty::Normal),
            search: Some(focal_cfg),
            rival_search: Some(rival_cfg),
            search_rotation: false,
            ..Default::default()
        };
        assert!(
            super::validate_search_schedule(&bad, 2)
                .unwrap_err()
                .contains("--search-rotation")
        );

        // Guardrails: reject silent no-op --rival-search schedules (no eligible non-focal,
        // non-legacy scripted seat).
        for level in [
            AiDifficulty::VeryEasy,
            AiDifficulty::Easy,
            AiDifficulty::Normal,
        ] {
            let mut rival = standard_opts();
            rival.tuning.difficulty = Some(level);
            rival.tuning.rival_search = Some(rival_cfg);
            assert!(super::validate_search_schedule(&rival, 2).is_ok());
        }

        let mut random_rival = standard_opts();
        random_rival.brain = super::BrainMode::Random;
        random_rival.tuning.difficulty = Some(AiDifficulty::Normal);
        random_rival.tuning.rival_search = Some(rival_cfg);
        assert!(super::validate_search_schedule(&random_rival, 2).is_err());

        let mut legacy_all_rival = standard_opts();
        legacy_all_rival.tuning.difficulty = Some(AiDifficulty::Normal);
        legacy_all_rival.tuning.legacy_normal = [true; 8];
        legacy_all_rival.tuning.rival_search = Some(rival_cfg);
        assert!(super::validate_search_schedule(&legacy_all_rival, 2).is_err());

        let mut biased_all_rival = standard_opts();
        biased_all_rival.strategies = [Some(legatum_ai::Strategy::Rush); 8];
        biased_all_rival.tuning.difficulty = Some(AiDifficulty::Normal);
        biased_all_rival.tuning.rival_search = Some(rival_cfg);
        assert!(super::validate_search_schedule(&biased_all_rival, 2).is_err());

        // Regression: 2p Normal + --search fast --search-rotation --legacy-normal 1 --rival-search live.
        // Game 0 seats focal=0, legacy=1 (0 rival seats), while Game 1 rotates focal=1 (taking
        // precedence over legacy_normal[1]) and gives non-legacy seat 0 `--rival-search live`.
        // Thus games=1 is rejected, whereas games=2 is accepted and runs [Some(live), Some(fast)]
        // on game 1. Same schedule-count precision holds for --duel-matrix and --mirror.
        let mut legacy_rot = standard_opts();
        legacy_rot.lobby.players = 2;
        legacy_rot.lobby.map_size = crate::lobby::MapSize::Small;
        legacy_rot.safety_cap = Some(2);
        legacy_rot.tuning = super::Tuning {
            difficulty: Some(AiDifficulty::Normal),
            search: Some(fast_cfg),
            rival_search: Some(rival_cfg),
            search_rotation: true,
            ..Default::default()
        };
        legacy_rot.tuning.legacy_normal[1] = true;
        assert!(
            super::validate_search_schedule(&legacy_rot, 1).is_err(),
            "games=1 has only focal=0 and legacy=1, so --rival-search never applies"
        );
        assert!(
            super::validate_search_schedule(&legacy_rot, 2).is_ok(),
            "games=2 rotates focal to seat 1 in game 1, giving seat 0 --rival-search live"
        );
        let plan_g0 = super::resolve_game_plan(0, 91232, &legacy_rot);
        let played_g0 = super::play_with_brains(
            &plan_g0.setup,
            plan_g0.opts.brain,
            plan_g0.proxy,
            false,
            plan_g0.opts.safety_cap(),
            plan_g0.opts.strategies,
            plan_g0.policies,
            None,
        );
        assert_eq!(played_g0.panic, None);
        assert_eq!(played_g0.seat_search_configs, vec![Some(fast_cfg), None]);
        let plan_g1 = super::resolve_game_plan(1, 91232, &legacy_rot);
        let played_g1 = super::play_with_brains(
            &plan_g1.setup,
            plan_g1.opts.brain,
            plan_g1.proxy,
            false,
            plan_g1.opts.safety_cap(),
            plan_g1.opts.strategies,
            plan_g1.policies,
            None,
        );
        assert_eq!(played_g1.panic, None);
        assert_eq!(
            played_g1.seat_search_configs,
            vec![Some(rival_cfg), Some(fast_cfg)]
        );

        let mut legacy_duel = legacy_rot;
        legacy_duel.tuning.duel_matrix = true;
        assert!(super::validate_search_schedule(&legacy_duel, 1).is_err());
        assert!(super::validate_search_schedule(&legacy_duel, 2).is_ok());

        let mut legacy_mirror = legacy_rot;
        legacy_mirror.lobby.mirror = true;
        // 1 seed mirrored = 2 games (both policy_index 0: focal+legacy) -> rejected.
        // 2 seeds mirrored = 4 games (policy_index 1 on games 2 & 3 has rival seat) -> accepted.
        assert!(super::validate_search_schedule(&legacy_mirror, 2).is_err());
        assert!(super::validate_search_schedule(&legacy_mirror, 4).is_ok());

        // 2p proxy + --search-rotation leaves zero non-focal Normal rival seats -> rejected.
        let mut proxy_2p = standard_opts();
        proxy_2p.lobby.players = 2;
        proxy_2p.proxy = Some(crate::proxy_benchmark::Config {
            seat: 0,
            rotate: false,
            difficulty: AiDifficulty::Normal,
            start: crate::proxy_benchmark::ProxyStart::Peace,
            version: 7,
        });
        proxy_2p.tuning = super::Tuning {
            search: Some(focal_cfg),
            rival_search: Some(rival_cfg),
            search_rotation: true,
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&proxy_2p, 2).is_err());

        // 2p duel-matrix + proxy opponent + --search-rotation also leaves zero rival Normal seats.
        let mut duel_proxy_2p = standard_opts();
        duel_proxy_2p.lobby.players = 2;
        duel_proxy_2p.tuning = super::Tuning {
            difficulty: Some(AiDifficulty::Normal),
            search: Some(focal_cfg),
            rival_search: Some(rival_cfg),
            search_rotation: true,
            duel_matrix: true,
            duel_opponent: Some(super::DuelOpponent::Proxy(7)),
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&duel_proxy_2p, 2).is_err());

        // 4p proxy + --search-rotation + --rival-search leaves 2 rival Normal seats -> accepted,
        // and verifies proxy=None, focal=Some(focal_cfg), rival seats=Some(rival_cfg).
        let mut proxy_4p = proxy_2p;
        proxy_4p.lobby.players = 4;
        proxy_4p.lobby.map_size = crate::lobby::MapSize::Small;
        proxy_4p.safety_cap = Some(2);
        assert!(super::validate_search_schedule(&proxy_4p, 2).is_ok());
        let proxy_4p_plan = super::resolve_game_plan(0, 91233, &proxy_4p);
        let proxy_4p_played = super::play_with_brains(
            &proxy_4p_plan.setup,
            proxy_4p_plan.opts.brain,
            proxy_4p_plan.proxy,
            false,
            proxy_4p_plan.opts.safety_cap(),
            proxy_4p_plan.opts.strategies,
            proxy_4p_plan.policies,
            None,
        );
        assert_eq!(proxy_4p_played.panic, None);
        assert_eq!(proxy_4p_played.brains[0], "proxy");
        assert_eq!(
            proxy_4p_played.seat_search_configs,
            vec![None, Some(focal_cfg), Some(rival_cfg), Some(rival_cfg)]
        );

        // 8p proxy without --search + --rival-search live upgrades all 7 Normal opponents.
        let mut proxy_8p = standard_opts();
        proxy_8p.lobby.map_size = crate::lobby::MapSize::Small;
        proxy_8p.safety_cap = Some(2);
        proxy_8p.proxy = Some(crate::proxy_benchmark::Config {
            seat: 0,
            rotate: false,
            difficulty: AiDifficulty::Normal,
            start: crate::proxy_benchmark::ProxyStart::Peace,
            version: 7,
        });
        proxy_8p.tuning.rival_search = Some(rival_cfg);
        assert!(super::validate_search_schedule(&proxy_8p, 2).is_ok());
        let proxy_8p_plan = super::resolve_game_plan(0, 91233, &proxy_8p);
        let proxy_8p_played = super::play_with_brains(
            &proxy_8p_plan.setup,
            proxy_8p_plan.opts.brain,
            proxy_8p_plan.proxy,
            false,
            proxy_8p_plan.opts.safety_cap(),
            proxy_8p_plan.opts.strategies,
            proxy_8p_plan.policies,
            None,
        );
        assert_eq!(proxy_8p_played.panic, None);
        assert_eq!(proxy_8p_played.brains[0], "proxy");
        assert_eq!(proxy_8p_played.seat_search_configs[0], None);
        assert!(
            proxy_8p_played.seat_search_configs[1..]
                .iter()
                .all(|cfg| *cfg == Some(rival_cfg))
        );

        // 1. Paired --search-rotation + --rival-search live across rotation and mirroring.
        let mut opts = standard_opts();
        opts.lobby.players = 4;
        opts.lobby.map_size = crate::lobby::MapSize::Small;
        opts.lobby.mirror = true;
        opts.safety_cap = Some(2);
        opts.record = true;
        opts.tuning = super::Tuning {
            difficulty: Some(AiDifficulty::Normal),
            search: Some(focal_cfg),
            rival_search: Some(rival_cfg),
            search_rotation: true,
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&opts, 4).is_ok());

        for (index, expected_focal) in [(0usize, 0usize), (1, 3), (2, 1), (3, 2)] {
            let plan = super::resolve_game_plan(index, 91234, &opts);
            let played = super::play_with_brains(
                &plan.setup,
                plan.opts.brain,
                plan.proxy,
                true,
                plan.opts.safety_cap(),
                plan.opts.strategies,
                plan.policies,
                None,
            );
            assert_eq!(played.panic, None);
            assert_eq!(played.seat_search_configs.len(), 4);
            for (seat, cfg) in played.seat_search_configs.iter().enumerate() {
                if seat == expected_focal {
                    assert_eq!(
                        *cfg,
                        Some(focal_cfg),
                        "game {index} focal seat {seat} should get --search"
                    );
                    assert_eq!(
                        played.brains[seat],
                        format!("scripted+search:{}", focal_cfg.label())
                    );
                } else {
                    assert_eq!(
                        *cfg,
                        Some(rival_cfg),
                        "game {index} rival seat {seat} should get --rival-search"
                    );
                    // Non-focal seats keep plain "scripted" label so matrix summarizers still
                    // detect the single rotated focal seat.
                    assert_eq!(played.brains[seat], "scripted");
                }
            }
        }

        // 2. --rival-search alone (custom == false Session path) assigns rival_cfg to every Normal
        // seat, while --legacy-normal opts its seat out to None.
        let mut all_rival = standard_opts();
        all_rival.lobby.players = 3;
        all_rival.lobby.map_size = crate::lobby::MapSize::Small;
        all_rival.safety_cap = Some(2);
        all_rival.tuning = super::Tuning {
            difficulty: Some(AiDifficulty::Normal),
            rival_search: Some(rival_cfg),
            ..Default::default()
        };
        assert!(super::validate_search_schedule(&all_rival, 2).is_ok());
        let plan = super::resolve_game_plan(0, 91235, &all_rival);
        let played = super::play_with_brains(
            &plan.setup,
            plan.opts.brain,
            plan.proxy,
            false,
            plan.opts.safety_cap(),
            plan.opts.strategies,
            plan.policies,
            None,
        );
        assert_eq!(played.panic, None);
        assert_eq!(
            played.seat_search_configs,
            vec![Some(rival_cfg), Some(rival_cfg), Some(rival_cfg)]
        );

        all_rival.tuning.legacy_normal[1] = true;
        let plan_legacy = super::resolve_game_plan(0, 91235, &all_rival);
        let played_legacy = super::play_with_brains(
            &plan_legacy.setup,
            plan_legacy.opts.brain,
            plan_legacy.proxy,
            false,
            plan_legacy.opts.safety_cap(),
            plan_legacy.opts.strategies,
            plan_legacy.policies,
            None,
        );
        assert_eq!(
            played_legacy.seat_search_configs,
            vec![Some(rival_cfg), None, Some(rival_cfg)]
        );

        // 3. rival_search: None keeps fast_normal() on rivals and produces bit-identical hashes to
        // explicit rival_search: Some(fast_normal()), and live rivals replay deterministically.
        let mut base_opts = standard_opts();
        base_opts.lobby.players = 2;
        base_opts.lobby.map_size = crate::lobby::MapSize::Small;
        base_opts.safety_cap = Some(10);
        base_opts.record = true;
        base_opts.determinism = true;
        base_opts.tuning = super::Tuning {
            difficulty: Some(AiDifficulty::Normal),
            search: Some(focal_cfg),
            search_rotation: true,
            rival_search: None,
            ..Default::default()
        };
        let (none_rec, none_tape) = super::run_game(0, 91236, &base_opts);
        assert_eq!(none_rec.panic, None);
        assert!(none_rec.determinism.as_ref().unwrap().ok);

        let mut fast_explicit = base_opts;
        fast_explicit.tuning.rival_search = Some(fast_cfg);
        let (fast_rec, fast_tape) = super::run_game(0, 91236, &fast_explicit);
        assert_eq!(fast_rec.panic, None);
        assert_eq!(none_rec.hashes, fast_rec.hashes);
        assert_eq!(
            none_tape.unwrap().to_json(),
            fast_tape.unwrap().to_json(),
            "rival_search: None must be bit-identical to explicit fast_normal()"
        );

        let mut live_rivals = base_opts;
        live_rivals.tuning.rival_search = Some(rival_cfg);
        let (live_rec, live_tape) = super::run_game(0, 91236, &live_rivals);
        assert_eq!(live_rec.panic, None);
        assert!(live_rec.determinism.as_ref().unwrap().ok);
        assert_eq!(
            super::check_tape(&live_tape.unwrap().to_json()),
            Ok(live_rec.turns as usize)
        );
    }

    fn is_deal_only_order(order: &legatum_core::Order) -> bool {
        match order {
            legatum_core::Order::ProposeTreaty {
                kind,
                gold,
                gold_per_turn,
                food_per_turn,
                resources,
                ..
            } => {
                matches!(
                    kind,
                    legatum_core::diplomacy::TreatyKind::OpenBorders
                        | legatum_core::diplomacy::TreatyKind::Trade
                ) || *gold != 0
                    || *gold_per_turn != 0
                    || *food_per_turn != 0
                    || !resources.is_empty()
            }
            legatum_core::Order::GiveGold { .. } => true,
            _ => false,
        }
    }

    #[test]
    fn deals_flag_defaults_off_and_works_with_peace_proxy() {
        let default_opts = RunOpts::default();
        assert!(!default_opts.deals);
        let default_setup = setup_for(91237, &default_opts);
        assert!(!default_setup.deals);

        // Serialized default GameSetup omits the `deals` field when off.
        let default_setup_json = serde_json::to_value(&default_setup).unwrap();
        assert!(
            default_setup_json.get("deals").is_none(),
            "default GameSetup JSON must omit `deals` when false: {default_setup_json}"
        );

        // `--deals` works alongside a Peace proxy configuration.
        let proxy_deals = RunOpts {
            deals: true,
            proxy: Some(crate::proxy_benchmark::Config {
                seat: 0,
                rotate: true,
                difficulty: AiDifficulty::Normal,
                start: crate::proxy_benchmark::ProxyStart::Peace,
                version: legatum_ai::PROXY_V7_VERSION,
            }),
            ..RunOpts::default()
        };
        let proxy_setup = setup_for_game(91237, 3, &proxy_deals);
        assert!(proxy_setup.deals);
        assert!(!proxy_setup.legacy_all_war);
    }

    #[test]
    fn deals_flag_enables_deal_orders_deterministically_and_diverges() {
        let mut off_opts = RunOpts::default();
        off_opts.lobby.players = 4;
        off_opts.lobby.map_size = crate::lobby::MapSize::Small;
        off_opts.safety_cap = Some(70);
        off_opts.record = true;

        let mut on_opts = off_opts;
        on_opts.deals = true;
        on_opts.determinism = true;

        // Pick the first seed in this window whose AI empires deal within 70 turns (about half do).
        let (rec_off, tape_off, rec_on, tape_on, deal_orders_on) = (91245..91255)
            .find_map(|seed| {
                let (rec_on, tape_on) = run_game(0, seed, &on_opts);
                let tape_on = tape_on.unwrap();
                let deals = tape_on
                    .turns
                    .iter()
                    .flat_map(|t| t.orders.values().flatten())
                    .filter(|o| is_deal_only_order(o))
                    .count();
                if deals == 0 {
                    return None;
                }
                let (rec_off, tape_off) = run_game(0, seed, &off_opts);
                Some((rec_off, tape_off.unwrap(), rec_on, tape_on, deals))
            })
            .expect("at least one seed in 91245..91255 must emit diplomatic deal orders");
        assert_eq!(rec_off.panic, None);
        assert_eq!(rec_on.panic, None);
        assert!(
            rec_on.determinism.as_ref().is_some_and(|d| d.ok),
            "deals=true must replay identically across two runs and save/load: {:?}",
            rec_on.determinism
        );

        assert!(!tape_off.setup.deals);
        assert!(tape_on.setup.deals);
        assert_eq!(
            check_tape(&tape_on.to_json()),
            Ok(tape_on.turns.len()),
            "deals=true order tape must replay cleanly"
        );

        let deal_orders_off = tape_off
            .turns
            .iter()
            .flat_map(|t| t.orders.values().flatten())
            .filter(|o| is_deal_only_order(o))
            .count();
        assert_eq!(
            deal_orders_off, 0,
            "deals=false must emit zero deal-only orders"
        );
        assert!(
            deal_orders_on > 0,
            "deals=true must emit diplomatic deal orders"
        );
        let orders_off: Vec<_> = tape_off.turns.iter().map(|t| &t.orders).collect();
        let orders_on: Vec<_> = tape_on.turns.iter().map(|t| &t.orders).collect();
        assert_ne!(
            orders_off, orders_on,
            "deals=true orders must diverge from deals=false on the same seed"
        );
    }

    #[test]
    fn six_player_random_proxy_matches_ordinary_random_draw_and_rotates_seat_only() {
        let ordinary_opts = RunOpts {
            lobby: crate::lobby::Config {
                players: 6,
                random_all_factions: true,
                ..Default::default()
            },
            barbarians: true,
            ..RunOpts::default()
        };

        for start_seat in 0..6u8 {
            let proxy_opts = RunOpts {
                lobby: crate::lobby::Config {
                    players: 6,
                    random_all_factions: true,
                    ..Default::default()
                },
                barbarians: false,
                proxy: Some(crate::proxy_benchmark::Config {
                    seat: start_seat,
                    rotate: true,
                    difficulty: AiDifficulty::Normal,
                    start: crate::proxy_benchmark::ProxyStart::Peace,
                    version: legatum_ai::PROXY_V7_VERSION,
                }),
                ..RunOpts::default()
            };

            assert_eq!(super::search_schedule_orientations(&proxy_opts), 6);

            let mut seat_counts = [0usize; 6];
            for i in 0..16usize {
                let seed = 1 + i as u64;
                let ordinary = super::setup_for_game(seed, i, &ordinary_opts);
                let plan = super::resolve_game_plan(i, 1, &proxy_opts);

                assert_eq!(plan.seed, seed);
                assert_eq!(plan.setup.players.len(), 6);
                assert_eq!(
                    (plan.setup.width, plan.setup.height),
                    (ordinary.width, ordinary.height)
                );
                let ordinary_factions: Vec<_> =
                    ordinary.players.iter().map(|p| p.faction).collect();
                let proxy_factions: Vec<_> = plan.setup.players.iter().map(|p| p.faction).collect();
                assert_eq!(
                    proxy_factions, ordinary_factions,
                    "seed {seed} start_seat {start_seat}: Proxy lineup must match ordinary random six-seat draw"
                );
                assert_eq!(
                    proxy_factions
                        .iter()
                        .copied()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len(),
                    6
                );
                // Proxy keeps barbarians off while ordinary six-seat games keep them on.
                assert!(ordinary.barbarians);
                assert!(!plan.setup.barbarians);
                assert!(!plan.setup.legacy_all_war);
                assert!(
                    plan.setup
                        .players
                        .iter()
                        .all(|p| p.difficulty == AiDifficulty::Normal)
                );

                let expected_seat = (start_seat + (i % 6) as u8) % 6;
                assert_eq!(
                    plan.proxy,
                    Some((expected_seat, legatum_ai::PROXY_V7_VERSION))
                );
                if i < 12 {
                    seat_counts[usize::from(expected_seat)] += 1;
                }
            }
            assert_eq!(
                seat_counts, [2; 6],
                "12 games from start_seat {start_seat} must cover each of 6 seats twice"
            );
        }

        // Preflight search schedule validation works across all 6 rotating proxy orientations.
        let mut search_proxy = RunOpts {
            lobby: crate::lobby::Config {
                players: 6,
                random_all_factions: true,
                ..Default::default()
            },
            barbarians: false,
            proxy: Some(crate::proxy_benchmark::Config {
                seat: 0,
                rotate: true,
                difficulty: AiDifficulty::Normal,
                start: crate::proxy_benchmark::ProxyStart::Peace,
                version: legatum_ai::PROXY_V7_VERSION,
            }),
            ..RunOpts::default()
        };
        search_proxy.tuning.search = Some(legatum_ai::search::SearchConfig::fast_normal());
        search_proxy.tuning.search_rotation = true;
        search_proxy.tuning.rival_search = Some(legatum_ai::search::SearchConfig::live_normal());
        assert!(super::validate_search_schedule(&search_proxy, 16).is_ok());
    }
}
