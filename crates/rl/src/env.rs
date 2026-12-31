//! Parallel vectorized 6-player Legatum environment backed by Rayon.
//!
//! Pre-allocates contiguous `f32`/`u8` observation, reward, and done buffers so
//! callers (including Python via the C ABI) read observations with zero copies.
//!
//! # Episode & Action-Cap Semantics
//! - **Auto-reset:** when an environment finishes on a step, `dones[env]` is set to `1`,
//!   `rewards[env * 6 .. (env + 1) * 6]` holds the terminal step's rewards (including win/elimination
//!   bonuses), and the environment immediately resets to a fresh deterministic episode. The
//!   terminal observation is discarded and replaced in-place by the new episode's initial
//!   observation.
//! - **Fixed action caps:** each player's flat action slice controls up to `MAX_CITIES` (16)
//!   cities (sorted by `CityId`) and `MAX_UNITS` (32) units (sorted by `UnitId`). Any city
//!   beyond 16 or unit beyond 32 receives no decoded order from the action vector.

use crate::action::{
    ACTION_DIM, MASK_LEN, MAX_CITIES, MAX_UNITS, PlayerAction, compute_action_masks, decode_orders,
    sample_masked_action,
};
use crate::encoder::{GLOBAL_LEN, MAX_HEIGHT, MAX_WIDTH, SPATIAL_LEN, encode_observation};
use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::data::{MAP_HEIGHT, MAP_WIDTH};
use legatum_core::game;
use legatum_core::orders::Order;
use legatum_core::rules;
use legatum_core::scoring;
use legatum_core::state::{AiDifficulty, GameSetup, GameState, PlayerSetup};
use legatum_core::types::{Faction, PlayerId, TeamId};
use legatum_core::view::ai_view;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Fixed seat count per vectorized environment (6-player FFA).
pub const NUM_PLAYERS: usize = 6;

/// Upper bound on parallel environments per `VectorEnv` instance (guards FFI allocations).
pub const MAX_ENVS: usize = 4096;

/// Minimum non-zero map width supported for 6-player RL environments (prevents excessive mapgen retries).
pub const MIN_WIDTH: i32 = 24;
/// Minimum non-zero map height supported for 6-player RL environments (prevents excessive mapgen retries).
pub const MIN_HEIGHT: i32 = 16;

/// Seat controlled by external neural action buffer (`actions_ptr`).
pub const SEAT_MODE_NEURAL: u8 = 0;
/// Seat controlled by fast scripted Normal AI (`ScriptedBrain`, no search lookahead).
pub const SEAT_MODE_NORMAL_SCRIPTED: u8 = 1;
/// Seat controlled by full shipped Normal AI (`SearchBrain` + `ScriptedBrain`).
pub const SEAT_MODE_NORMAL_FULL: u8 = 2;

/// Build a deterministic 6-player all-AI FFA `GameSetup` for RL rollouts.
pub fn six_player_setup(seed: u64, width: i32, height: i32, turn_limit: Option<u32>) -> GameSetup {
    let w = if width <= 0 {
        MAP_WIDTH
    } else {
        width.min(MAX_WIDTH as i32)
    };
    let h = if height <= 0 {
        MAP_HEIGHT
    } else {
        height.min(MAX_HEIGHT as i32)
    };
    let pool = Faction::ALL;
    let start = (seed as usize) % pool.len();
    let players = (0..NUM_PLAYERS as u8)
        .map(|i| PlayerSetup {
            name: format!("Agent {}", i + 1),
            faction: pool[(start + i as usize) % pool.len()],
            team: TeamId(i),
            is_human: false,
            difficulty: AiDifficulty::Normal,
            search: false,
            experimental: false,
        })
        .collect();
    GameSetup {
        rule_experiments: Default::default(),
        seed,
        width: w,
        height: h,
        players,
        turn_limit,
        legacy_all_war: false,
        barbarians: true,
        ai_alliances: false,
        deals: false,
        industry: false,
    }
}

#[inline]
fn derive_seed(base_seed: u64, env_idx: usize, episode: u64) -> u64 {
    let mut x = base_seed
        .wrapping_add((env_idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .wrapping_add(episode.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn spawn_env(seed: u64, width: i32, height: i32, turn_limit: Option<u32>) -> GameState {
    // `try_new_game` already retries up to 1000 mapgen seeds internally; cap outer retries
    // so constrained dimensions cannot multiply into a long stall before falling back.
    for attempt in 0..2u64 {
        let setup = six_player_setup(seed.wrapping_add(attempt), width, height, turn_limit);
        if let Ok(state) = game::try_new_game(&setup) {
            return state;
        }
    }
    for attempt in 0..2u64 {
        let fallback = six_player_setup(
            seed.wrapping_add(attempt),
            MAP_WIDTH,
            MAP_HEIGHT,
            turn_limit,
        );
        if let Ok(state) = game::try_new_game(&fallback) {
            return state;
        }
    }
    let fallback = six_player_setup(seed, MAP_WIDTH, MAP_HEIGHT, turn_limit);
    game::new_game(&fallback)
}

fn snapshot_vp(state: &GameState) -> [u32; NUM_PLAYERS] {
    let mut out = [0u32; NUM_PLAYERS];
    for (i, slot) in out.iter_mut().enumerate() {
        let pid = PlayerId(i as u8);
        *slot = scoring::team_vp(state, state.team_of(pid));
    }
    out
}

fn snapshot_alive(state: &GameState) -> [bool; NUM_PLAYERS] {
    let mut out = [false; NUM_PLAYERS];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = state.player(PlayerId(i as u8)).alive;
    }
    out
}

fn make_seat_brain(state: &GameState, pid: PlayerId, mode: u8) -> Option<Box<dyn Brain>> {
    let faction = state.player(pid).faction;
    let seed = state
        .setup
        .seed
        .wrapping_add((pid.0 as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    match mode {
        SEAT_MODE_NORMAL_SCRIPTED => Some(Box::new(ScriptedBrain::with_difficulty(
            faction,
            seed,
            pid,
            AiDifficulty::Normal,
        ))),
        SEAT_MODE_NORMAL_FULL => Some(Box::new(SearchBrain::new(
            ScriptedBrain::with_difficulty(faction, seed, pid, AiDifficulty::Normal),
            SearchConfig::experimental_full(),
        ))),
        _ => None,
    }
}

fn build_env_brains(state: &GameState, modes: &[u8]) -> Vec<Option<Box<dyn Brain>>> {
    (0..NUM_PLAYERS)
        .map(|p| make_seat_brain(state, PlayerId(p as u8), modes[p]))
        .collect()
}

fn compute_ranks(state: &GameState, vp: &[u32; NUM_PLAYERS]) -> [u8; NUM_PLAYERS] {
    let mut order: [usize; NUM_PLAYERS] = [0, 1, 2, 3, 4, 5];
    order.sort_by(|&a, &b| {
        let a_win = state.winner == Some(state.team_of(PlayerId(a as u8)));
        let b_win = state.winner == Some(state.team_of(PlayerId(b as u8)));
        b_win
            .cmp(&a_win)
            .then_with(|| vp[b].cmp(&vp[a]))
            .then_with(|| {
                state
                    .player(PlayerId(b as u8))
                    .alive
                    .cmp(&state.player(PlayerId(a as u8)).alive)
            })
            .then_with(|| a.cmp(&b))
    });
    let mut ranks = [6u8; NUM_PLAYERS];
    for (rank_idx, &seat) in order.iter().enumerate() {
        ranks[seat] = (rank_idx + 1) as u8;
    }
    ranks
}

fn write_entity_tiles(
    state: &GameState,
    pid: PlayerId,
    city_out: &mut [i32],
    unit_out: &mut [i32],
) {
    city_out.fill(-1);
    unit_out.fill(-1);
    let Ok(w) = usize::try_from(state.map.width) else {
        return;
    };
    if w == 0 {
        return;
    }
    for (idx, city) in state.cities_of(pid).take(MAX_CITIES).enumerate() {
        if let Some(ti) = state.map.index(city.pos) {
            let x = ti % w;
            let y = ti / w;
            if x < MAX_WIDTH && y < MAX_HEIGHT {
                city_out[idx] = (y * MAX_WIDTH + x) as i32;
            }
        }
    }
    for (idx, unit) in state.units_of(pid).take(MAX_UNITS).enumerate() {
        if let Some(ti) = state.map.index(unit.pos) {
            let x = ti % w;
            let y = ti / w;
            if x < MAX_WIDTH && y < MAX_HEIGHT {
                unit_out[idx] = (y * MAX_WIDTH + x) as i32;
            }
        }
    }
}

fn try_alloc_filled<T: Copy>(len: usize, value: T) -> Result<Vec<T>, &'static str> {
    let byte_len = len
        .checked_mul(std::mem::size_of::<T>())
        .ok_or("buffer byte size overflow")?;
    if byte_len > isize::MAX as usize {
        return Err("buffer exceeds isize::MAX bytes");
    }
    let mut buf = Vec::new();
    buf.try_reserve_exact(len)
        .map_err(|_| "buffer allocation failed")?;
    buf.resize(len, value);
    Ok(buf)
}

#[inline]
fn range_overlaps(a_start: usize, a_len: usize, b_start: usize, b_len: usize) -> bool {
    if a_len == 0 || b_len == 0 {
        return false;
    }
    let a_end = a_start.saturating_add(a_len);
    let b_end = b_start.saturating_add(b_len);
    a_start < b_end && b_start < a_end
}

#[inline]
fn slice_overlaps<T>(slice: &[T], ptr: usize, byte_len: usize) -> bool {
    let Some(slice_bytes) = slice.len().checked_mul(std::mem::size_of::<T>()) else {
        return true;
    };
    range_overlaps(slice.as_ptr() as usize, slice_bytes, ptr, byte_len)
}

/// Parallel vectorized environment managing `N` independent 6-player `GameState`s.
pub struct VectorEnv {
    num_envs: usize,
    width: i32,
    height: i32,
    turn_limit: Option<u32>,
    base_seed: u64,
    envs: Vec<GameState>,
    episodes: Vec<u64>,
    rngs: Vec<u64>,
    prev_vp: Vec<[u32; NUM_PLAYERS]>,
    prev_alive: Vec<[bool; NUM_PLAYERS]>,
    seat_modes: Vec<u8>,
    brains: Vec<Vec<Option<Box<dyn Brain>>>>,
    spatial: Vec<f32>,
    global: Vec<f32>,
    masks: Vec<u8>,
    city_tiles: Vec<i32>,
    unit_tiles: Vec<i32>,
    alive: Vec<u8>,
    rewards: Vec<f32>,
    dones: Vec<u8>,
    last_winners: Vec<u8>,
    last_ranks: Vec<u8>,
    last_turns: Vec<u32>,
}

impl VectorEnv {
    /// Fallibly create `num_envs` parallel 6-player environments with strict bounds and
    /// overflow-checked, fallible reservation (`try_reserve_exact`) for the large flat tensor
    /// and metadata buffers (used by the C ABI so invalid parameters or oversized tensor
    /// buffer reservations return `Err` cleanly). Internal `GameState` and AI brain allocations
    /// during game creation still use standard Rust heap allocation.
    pub fn try_new(
        num_envs: usize,
        seed: u64,
        width: i32,
        height: i32,
        turn_limit: Option<u32>,
    ) -> Result<Self, &'static str> {
        if num_envs == 0 || num_envs > MAX_ENVS {
            return Err("num_envs must be in 1..=MAX_ENVS");
        }
        if width < 0
            || height < 0
            || (width > 0 && width < MIN_WIDTH)
            || (height > 0 && height < MIN_HEIGHT)
            || width > MAX_WIDTH as i32
            || height > MAX_HEIGHT as i32
        {
            return Err("map dimensions must be 0 (default) or within MIN..=MAX");
        }
        let w = if width == 0 { MAP_WIDTH } else { width };
        let h = if height == 0 { MAP_HEIGHT } else { height };

        let total_seats = num_envs
            .checked_mul(NUM_PLAYERS)
            .ok_or("total seats overflow")?;
        let spatial_len = total_seats
            .checked_mul(SPATIAL_LEN)
            .ok_or("spatial buffer length overflow")?;
        let global_len = total_seats
            .checked_mul(GLOBAL_LEN)
            .ok_or("global buffer length overflow")?;
        let masks_len = total_seats
            .checked_mul(MASK_LEN)
            .ok_or("masks buffer length overflow")?;
        let city_tiles_len = total_seats
            .checked_mul(MAX_CITIES)
            .ok_or("city_tiles buffer length overflow")?;
        let unit_tiles_len = total_seats
            .checked_mul(MAX_UNITS)
            .ok_or("unit_tiles buffer length overflow")?;
        let _actions_len = total_seats
            .checked_mul(ACTION_DIM)
            .and_then(|n| n.checked_mul(std::mem::size_of::<i32>()))
            .filter(|&b| b <= isize::MAX as usize)
            .ok_or("actions buffer length overflow")?;

        let spatial = try_alloc_filled(spatial_len, 0.0f32)?;
        let global = try_alloc_filled(global_len, 0.0f32)?;
        let masks = try_alloc_filled(masks_len, 0u8)?;
        let city_tiles = try_alloc_filled(city_tiles_len, -1i32)?;
        let unit_tiles = try_alloc_filled(unit_tiles_len, -1i32)?;
        let alive = try_alloc_filled(total_seats, 1u8)?;
        let rewards = try_alloc_filled(total_seats, 0.0f32)?;
        let dones = try_alloc_filled(num_envs, 0u8)?;
        let last_winners = try_alloc_filled(total_seats, 0u8)?;
        let last_ranks = try_alloc_filled(total_seats, 0u8)?;
        let last_turns = try_alloc_filled(num_envs, 0u32)?;
        let seat_modes = try_alloc_filled(total_seats, SEAT_MODE_NEURAL)?;
        let episodes = try_alloc_filled(num_envs, 0u64)?;

        let envs: Vec<GameState> = (0..num_envs)
            .into_par_iter()
            .map(|i| spawn_env(derive_seed(seed, i, 0), w, h, turn_limit))
            .collect();
        let prev_vp: Vec<[u32; NUM_PLAYERS]> = envs.iter().map(snapshot_vp).collect();
        let prev_alive: Vec<[bool; NUM_PLAYERS]> = envs.iter().map(snapshot_alive).collect();
        let rngs: Vec<u64> = (0..num_envs)
            .map(|i| derive_seed(seed ^ 0x517c_c1b7_2722_0a95, i, 0))
            .collect();
        let brains: Vec<Vec<Option<Box<dyn Brain>>>> = (0..num_envs)
            .map(|_| (0..NUM_PLAYERS).map(|_| None).collect())
            .collect();

        let mut vec_env = Self {
            num_envs,
            width: w,
            height: h,
            turn_limit,
            base_seed: seed,
            envs,
            episodes,
            rngs,
            prev_vp,
            prev_alive,
            seat_modes,
            brains,
            spatial,
            global,
            masks,
            city_tiles,
            unit_tiles,
            alive,
            rewards,
            dones,
            last_winners,
            last_ranks,
            last_turns,
        };
        vec_env.encode_all_observations();
        Ok(vec_env)
    }

    /// Create `num_envs` parallel 6-player environments (clamped to `1..=MAX_ENVS`)
    /// and encode initial observations.
    pub fn new(
        num_envs: usize,
        seed: u64,
        width: i32,
        height: i32,
        turn_limit: Option<u32>,
    ) -> Self {
        let num_envs = num_envs.clamp(1, MAX_ENVS);
        let w = if width <= 0 {
            MAP_WIDTH
        } else {
            width.clamp(MIN_WIDTH, MAX_WIDTH as i32)
        };
        let h = if height <= 0 {
            MAP_HEIGHT
        } else {
            height.clamp(MIN_HEIGHT, MAX_HEIGHT as i32)
        };
        Self::try_new(num_envs, seed, w, h, turn_limit)
            .expect("VectorEnv::new allocation must succeed")
    }

    /// Configure per-seat controller modes (`[num_envs * 6]`):
    /// `0` = neural (`actions_ptr`), `1` = scripted Normal AI, `2` = full SearchBrain Normal AI.
    ///
    /// Note: seats with `mode != SEAT_MODE_NEURAL` skip per-turn spatial/global/mask/tile encoding
    /// in `step()` to avoid wasted work. Any seat switched back to `SEAT_MODE_NEURAL` is
    /// re-encoded immediately so callers always see fresh observations and masks.
    pub fn set_seat_modes(&mut self, modes: &[u8]) -> Result<(), &'static str> {
        if modes.len() != self.expected_seat_modes_len() {
            return Err("seat modes length must equal num_envs * NUM_PLAYERS");
        }
        if modes.iter().any(|&m| m > SEAT_MODE_NORMAL_FULL) {
            return Err("invalid seat mode (expected 0=neural, 1=normal_scripted, 2=normal_full)");
        }
        let mut need_reencode = false;
        for (&prev, &next) in self.seat_modes.iter().zip(modes.iter()) {
            if prev != SEAT_MODE_NEURAL && next == SEAT_MODE_NEURAL {
                need_reencode = true;
                break;
            }
        }
        self.seat_modes.copy_from_slice(modes);
        for env_idx in 0..self.num_envs {
            let m_slice = &self.seat_modes[env_idx * NUM_PLAYERS..(env_idx + 1) * NUM_PLAYERS];
            self.brains[env_idx] = build_env_brains(&self.envs[env_idx], m_slice);
        }
        if need_reencode {
            self.encode_all_observations();
        }
        Ok(())
    }

    /// Reset all environments with a new base seed and re-encode initial observations.
    pub fn reset(&mut self, seed: u64) {
        self.base_seed = seed;
        let w = self.width;
        let h = self.height;
        let turn_limit = self.turn_limit;

        self.envs
            .par_iter_mut()
            .zip(self.episodes.par_iter_mut())
            .zip(self.rngs.par_iter_mut())
            .zip(self.prev_vp.par_iter_mut())
            .zip(self.prev_alive.par_iter_mut())
            .zip(self.dones.par_iter_mut())
            .zip(self.brains.par_iter_mut())
            .zip(self.seat_modes.par_chunks(NUM_PLAYERS))
            .enumerate()
            .for_each(
                |(i, (((((((env, ep), rng), vp), alive), done), env_brains), modes))| {
                    *ep = 0;
                    *rng = derive_seed(seed ^ 0x517c_c1b7_2722_0a95, i, 0);
                    *env = spawn_env(derive_seed(seed, i, 0), w, h, turn_limit);
                    *vp = snapshot_vp(env);
                    *alive = snapshot_alive(env);
                    *done = 0;
                    *env_brains = build_env_brains(env, modes);
                },
            );

        self.rewards.fill(0.0);
        self.last_winners.fill(0);
        self.last_ranks.fill(0);
        self.last_turns.fill(0);
        self.encode_all_observations();
    }

    /// Expected length of the flat `i32` action slice passed to `step(Some(actions))`.
    pub fn expected_actions_len(&self) -> usize {
        self.num_envs * NUM_PLAYERS * ACTION_DIM
    }

    /// Expected length of the flat `u8` seat-mode slice passed to `set_seat_modes(modes)`.
    pub fn expected_seat_modes_len(&self) -> usize {
        self.num_envs * NUM_PLAYERS
    }

    /// True if `[ptr, ptr + byte_len)` overlaps `self` or any internal zero-copy buffer.
    /// Used by the C ABI boundary validation to prevent aliasing UB if callers pass internal
    /// pointers back into mutating FFI entrypoints.
    pub(crate) fn overlaps_any_buffer(&self, ptr: usize, byte_len: usize) -> bool {
        let self_addr = (self as *const Self) as usize;
        range_overlaps(self_addr, std::mem::size_of::<Self>(), ptr, byte_len)
            || slice_overlaps(&self.spatial, ptr, byte_len)
            || slice_overlaps(&self.global, ptr, byte_len)
            || slice_overlaps(&self.masks, ptr, byte_len)
            || slice_overlaps(&self.city_tiles, ptr, byte_len)
            || slice_overlaps(&self.unit_tiles, ptr, byte_len)
            || slice_overlaps(&self.alive, ptr, byte_len)
            || slice_overlaps(&self.rewards, ptr, byte_len)
            || slice_overlaps(&self.dones, ptr, byte_len)
            || slice_overlaps(&self.last_winners, ptr, byte_len)
            || slice_overlaps(&self.last_ranks, ptr, byte_len)
            || slice_overlaps(&self.last_turns, ptr, byte_len)
            || slice_overlaps(&self.seat_modes, ptr, byte_len)
    }

    /// Step all `N` environments by one turn in parallel using Rayon.
    ///
    /// - If `actions` is `Some(slice)`, requires `slice.len() == self.expected_actions_len()`,
    ///   returning `Err` on mismatch without stepping any environment.
    /// - If `actions` is `None`, deterministically samples masked legal random actions per player.
    /// - Finished environments set `dones[env] = 1`, record terminal rewards, and immediately
    ///   auto-reset to a fresh episode (discarding the terminal observation and writing the new
    ///   episode's initial observation into `spatial` / `global`).
    pub fn step(&mut self, actions: Option<&[i32]>) -> Result<(), &'static str> {
        let expected_len = self.expected_actions_len();
        if let Some(slice) = actions
            && slice.len() != expected_len
        {
            return Err("actions slice length must equal num_envs * NUM_PLAYERS * ACTION_DIM");
        }

        let env_action_stride = NUM_PLAYERS * ACTION_DIM;
        let env_spatial_stride = NUM_PLAYERS * SPATIAL_LEN;
        let env_global_stride = NUM_PLAYERS * GLOBAL_LEN;
        let env_mask_stride = NUM_PLAYERS * MASK_LEN;
        let env_city_tile_stride = NUM_PLAYERS * MAX_CITIES;
        let env_unit_tile_stride = NUM_PLAYERS * MAX_UNITS;
        let base_seed = self.base_seed;
        let w = self.width;
        let h = self.height;
        let turn_limit = self.turn_limit;

        self.envs
            .par_iter_mut()
            .zip(self.episodes.par_iter_mut())
            .zip(self.rngs.par_iter_mut())
            .zip(self.prev_vp.par_iter_mut())
            .zip(self.prev_alive.par_iter_mut())
            .zip(self.dones.par_iter_mut())
            .zip(self.brains.par_iter_mut())
            .zip(self.seat_modes.par_chunks(NUM_PLAYERS))
            .zip(self.rewards.par_chunks_mut(NUM_PLAYERS))
            .zip(self.spatial.par_chunks_mut(env_spatial_stride))
            .zip(self.global.par_chunks_mut(env_global_stride))
            .zip(self.masks.par_chunks_mut(env_mask_stride))
            .zip(self.city_tiles.par_chunks_mut(env_city_tile_stride))
            .zip(self.unit_tiles.par_chunks_mut(env_unit_tile_stride))
            .zip(self.alive.par_chunks_mut(NUM_PLAYERS))
            .zip(self.last_winners.par_chunks_mut(NUM_PLAYERS))
            .zip(self.last_ranks.par_chunks_mut(NUM_PLAYERS))
            .zip(self.last_turns.par_iter_mut())
            .enumerate()
            .for_each(
                |(
                    env_idx,
                    (
                        (
                            (
                                (
                                    (
                                        (
                                            (
                                                (
                                                    (
                                                        (
                                                            (
                                                                (
                                                                    (
                                                                        (
                                                                            (
                                                                                ((env, ep), rng),
                                                                                prev_vp,
                                                                            ),
                                                                            prev_alive,
                                                                        ),
                                                                        done,
                                                                    ),
                                                                    env_brains,
                                                                ),
                                                                modes,
                                                            ),
                                                            rew_chunk,
                                                        ),
                                                        sp_chunk,
                                                    ),
                                                    gl_chunk,
                                                ),
                                                mask_chunk,
                                            ),
                                            ct_chunk,
                                        ),
                                        ut_chunk,
                                    ),
                                    alive_chunk,
                                ),
                                win_chunk,
                            ),
                            rank_chunk,
                        ),
                        last_turn,
                    ),
                )| {
                    let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                    for p in 0..NUM_PLAYERS {
                        let pid = PlayerId(p as u8);
                        if !env.player(pid).alive {
                            continue;
                        }
                        if modes[p] != SEAT_MODE_NEURAL
                            && let Some(brain) = env_brains[p].as_mut()
                        {
                            let view = ai_view(env, pid);
                            let ai_orders = brain.plan(&view);
                            if !ai_orders.is_empty() {
                                orders.insert(pid, ai_orders);
                            }
                            continue;
                        }
                        let act = match actions {
                            Some(all_actions) => {
                                let start = env_idx * env_action_stride + p * ACTION_DIM;
                                PlayerAction::from_slice(&all_actions[start..start + ACTION_DIM])
                            }
                            None => {
                                let masks = compute_action_masks(env, pid);
                                sample_masked_action(&masks, rng)
                            }
                        };
                        let decoded = decode_orders(env, pid, &act);
                        if !decoded.is_empty() {
                            orders.insert(pid, decoded);
                        }
                    }

                    let (next_state, _events) = rules::resolve_turn(env, &orders);

                    let new_vp = snapshot_vp(&next_state);
                    let new_alive = snapshot_alive(&next_state);
                    for p in 0..NUM_PLAYERS {
                        let pid = PlayerId(p as u8);
                        let mut r = (new_vp[p] as i64 - prev_vp[p] as i64) as f32;
                        if prev_alive[p] && !new_alive[p] {
                            r -= 1.0;
                        }
                        if next_state.finished && next_state.winner == Some(next_state.team_of(pid))
                        {
                            r += 10.0;
                        }
                        rew_chunk[p] = r;
                    }

                    if next_state.finished {
                        *done = 1;
                        *last_turn = next_state.turn;
                        let ranks = compute_ranks(&next_state, &new_vp);
                        for p in 0..NUM_PLAYERS {
                            let pid = PlayerId(p as u8);
                            win_chunk[p] =
                                u8::from(next_state.winner == Some(next_state.team_of(pid)));
                            rank_chunk[p] = ranks[p];
                        }
                        *ep = ep.wrapping_add(1);
                        let next_seed = derive_seed(base_seed, env_idx, *ep);
                        *env = spawn_env(next_seed, w, h, turn_limit);
                        *prev_vp = snapshot_vp(env);
                        *prev_alive = snapshot_alive(env);
                        *env_brains = build_env_brains(env, modes);
                    } else {
                        *done = 0;
                        *prev_vp = new_vp;
                        *prev_alive = new_alive;
                        *env = next_state;
                    }

                    for p in 0..NUM_PLAYERS {
                        let pid = PlayerId(p as u8);
                        alive_chunk[p] = u8::from(env.player(pid).alive);
                        if modes[p] != SEAT_MODE_NEURAL {
                            // Skip expensive spatial/mask encoding for Normal AI seats.
                            continue;
                        }
                        let sp_off = p * SPATIAL_LEN;
                        let gl_off = p * GLOBAL_LEN;
                        let mk_off = p * MASK_LEN;
                        let ct_off = p * MAX_CITIES;
                        let ut_off = p * MAX_UNITS;
                        encode_observation(
                            env,
                            pid,
                            &mut sp_chunk[sp_off..sp_off + SPATIAL_LEN],
                            &mut gl_chunk[gl_off..gl_off + GLOBAL_LEN],
                        );
                        compute_action_masks(env, pid)
                            .write_flat(&mut mask_chunk[mk_off..mk_off + MASK_LEN]);
                        write_entity_tiles(
                            env,
                            pid,
                            &mut ct_chunk[ct_off..ct_off + MAX_CITIES],
                            &mut ut_chunk[ut_off..ut_off + MAX_UNITS],
                        );
                    }
                },
            );
        Ok(())
    }

    fn encode_all_observations(&mut self) {
        let env_spatial_stride = NUM_PLAYERS * SPATIAL_LEN;
        let env_global_stride = NUM_PLAYERS * GLOBAL_LEN;
        let env_mask_stride = NUM_PLAYERS * MASK_LEN;
        let env_city_tile_stride = NUM_PLAYERS * MAX_CITIES;
        let env_unit_tile_stride = NUM_PLAYERS * MAX_UNITS;

        self.envs
            .par_iter()
            .zip(self.spatial.par_chunks_mut(env_spatial_stride))
            .zip(self.global.par_chunks_mut(env_global_stride))
            .zip(self.masks.par_chunks_mut(env_mask_stride))
            .zip(self.city_tiles.par_chunks_mut(env_city_tile_stride))
            .zip(self.unit_tiles.par_chunks_mut(env_unit_tile_stride))
            .zip(self.alive.par_chunks_mut(NUM_PLAYERS))
            .for_each(
                |(
                    (((((env, sp_chunk), gl_chunk), mask_chunk), ct_chunk), ut_chunk),
                    alive_chunk,
                )| {
                    for (p, alive_slot) in alive_chunk.iter_mut().enumerate().take(NUM_PLAYERS) {
                        let pid = PlayerId(p as u8);
                        *alive_slot = u8::from(env.player(pid).alive);
                        let sp_off = p * SPATIAL_LEN;
                        let gl_off = p * GLOBAL_LEN;
                        let mk_off = p * MASK_LEN;
                        let ct_off = p * MAX_CITIES;
                        let ut_off = p * MAX_UNITS;
                        encode_observation(
                            env,
                            pid,
                            &mut sp_chunk[sp_off..sp_off + SPATIAL_LEN],
                            &mut gl_chunk[gl_off..gl_off + GLOBAL_LEN],
                        );
                        compute_action_masks(env, pid)
                            .write_flat(&mut mask_chunk[mk_off..mk_off + MASK_LEN]);
                        write_entity_tiles(
                            env,
                            pid,
                            &mut ct_chunk[ct_off..ct_off + MAX_CITIES],
                            &mut ut_chunk[ut_off..ut_off + MAX_UNITS],
                        );
                    }
                },
            );
    }

    pub fn num_envs(&self) -> usize {
        self.num_envs
    }

    pub fn num_players(&self) -> usize {
        NUM_PLAYERS
    }

    pub fn width(&self) -> usize {
        self.width as usize
    }

    pub fn height(&self) -> usize {
        self.height as usize
    }

    pub fn spatial_slice(&self) -> &[f32] {
        &self.spatial
    }

    pub fn global_slice(&self) -> &[f32] {
        &self.global
    }

    pub fn rewards_slice(&self) -> &[f32] {
        &self.rewards
    }

    pub fn dones_slice(&self) -> &[u8] {
        &self.dones
    }

    pub fn masks_slice(&self) -> &[u8] {
        &self.masks
    }

    pub fn city_tiles_slice(&self) -> &[i32] {
        &self.city_tiles
    }

    pub fn unit_tiles_slice(&self) -> &[i32] {
        &self.unit_tiles
    }

    pub fn alive_slice(&self) -> &[u8] {
        &self.alive
    }

    pub fn last_winners_slice(&self) -> &[u8] {
        &self.last_winners
    }

    pub fn last_ranks_slice(&self) -> &[u8] {
        &self.last_ranks
    }

    pub fn last_turns_slice(&self) -> &[u32] {
        &self.last_turns
    }

    pub fn env_state(&self, idx: usize) -> &GameState {
        &self.envs[idx]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::PlayerView;
    use std::sync::{Arc, Mutex};

    /// Notes, for each view it plans from, whether the charts' record came with it.
    struct HistorySpy(Arc<Mutex<Vec<bool>>>);

    impl Brain for HistorySpy {
        fn plan(&mut self, view: &PlayerView) -> Vec<Order> {
            self.0.lock().unwrap().push(view.history.is_some());
            Vec::new()
        }
    }

    #[test]
    fn an_opponent_brain_never_gets_the_charts() {
        let mut env = VectorEnv::new(1, 9001, 48, 32, Some(15));
        let mut modes = vec![SEAT_MODE_NEURAL; NUM_PLAYERS];
        modes[1] = SEAT_MODE_NORMAL_SCRIPTED;
        env.set_seat_modes(&modes).unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        env.brains[0][1] = Some(Box::new(HistorySpy(seen.clone())));
        env.step(None).unwrap();
        // The second turn is planned from a game that has a record.
        let next = legatum_core::player_view(env.env_state(0), PlayerId(1));
        assert!(next.history.is_some());
        env.step(None).unwrap();
        assert_eq!(*seen.lock().unwrap(), [false, false]);
    }
}
