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
use legatum_core::view::player_view;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Fixed seat count per vectorized environment (6-player FFA).
pub const NUM_PLAYERS: usize = 6;

/// Upper bound on parallel environments per `VectorEnv` instance (guards FFI allocations).
pub const MAX_ENVS: usize = 4096;

/// Seat controlled by external neural action buffer (`actions_ptr`).
pub const SEAT_MODE_NEURAL: u8 = 0;
/// Seat controlled by fast scripted Hard AI (`ScriptedBrain`, no search lookahead).
pub const SEAT_MODE_HARD_SCRIPTED: u8 = 1;
/// Seat controlled by full shipped Hard AI (`SearchBrain` + `ScriptedBrain`).
pub const SEAT_MODE_HARD_FULL: u8 = 2;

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
        blitz: false,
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
    // Retry deterministic offset seeds if mapgen rejects an unusually constrained seed.
    for attempt in 0..16u64 {
        let setup = six_player_setup(seed.wrapping_add(attempt), width, height, turn_limit);
        if let Ok(state) = game::try_new_game(&setup) {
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
        SEAT_MODE_HARD_SCRIPTED => Some(Box::new(ScriptedBrain::with_difficulty(
            faction,
            seed,
            pid,
            AiDifficulty::Hard,
        ))),
        SEAT_MODE_HARD_FULL => Some(Box::new(SearchBrain::new(
            ScriptedBrain::with_difficulty(faction, seed, pid, AiDifficulty::Hard),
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
    let w = state.map.width as usize;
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
            width.min(MAX_WIDTH as i32)
        };
        let h = if height <= 0 {
            MAP_HEIGHT
        } else {
            height.min(MAX_HEIGHT as i32)
        };

        let envs: Vec<GameState> = (0..num_envs)
            .into_par_iter()
            .map(|i| spawn_env(derive_seed(seed, i, 0), w, h, turn_limit))
            .collect();
        let prev_vp: Vec<[u32; NUM_PLAYERS]> = envs.iter().map(snapshot_vp).collect();
        let prev_alive: Vec<[bool; NUM_PLAYERS]> = envs.iter().map(snapshot_alive).collect();
        let rngs: Vec<u64> = (0..num_envs)
            .map(|i| derive_seed(seed ^ 0x517c_c1b7_2722_0a95, i, 0))
            .collect();

        let seat_modes = vec![SEAT_MODE_NEURAL; num_envs * NUM_PLAYERS];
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
            episodes: vec![0; num_envs],
            rngs,
            prev_vp,
            prev_alive,
            seat_modes,
            brains,
            spatial: vec![0.0; num_envs * NUM_PLAYERS * SPATIAL_LEN],
            global: vec![0.0; num_envs * NUM_PLAYERS * GLOBAL_LEN],
            masks: vec![0; num_envs * NUM_PLAYERS * MASK_LEN],
            city_tiles: vec![-1; num_envs * NUM_PLAYERS * MAX_CITIES],
            unit_tiles: vec![-1; num_envs * NUM_PLAYERS * MAX_UNITS],
            alive: vec![1; num_envs * NUM_PLAYERS],
            rewards: vec![0.0; num_envs * NUM_PLAYERS],
            dones: vec![0; num_envs],
            last_winners: vec![0; num_envs * NUM_PLAYERS],
            last_ranks: vec![0; num_envs * NUM_PLAYERS],
            last_turns: vec![0; num_envs],
        };
        vec_env.encode_all_observations();
        vec_env
    }

    /// Configure per-seat controller modes (`[num_envs * 6]`):
    /// `0` = neural (`actions_ptr`), `1` = scripted Hard AI, `2` = full SearchBrain Hard AI.
    ///
    /// Note: seats with `mode != SEAT_MODE_NEURAL` skip per-turn spatial/global/mask/tile encoding
    /// in `step()` to avoid wasted work, so their slice entries remain stale after stepping.
    pub fn set_seat_modes(&mut self, modes: &[u8]) -> Result<(), &'static str> {
        if modes.len() != self.num_envs * NUM_PLAYERS {
            return Err("seat modes length must equal num_envs * NUM_PLAYERS");
        }
        if modes.iter().any(|&m| m > SEAT_MODE_HARD_FULL) {
            return Err("invalid seat mode (expected 0=neural, 1=hard_scripted, 2=hard_full)");
        }
        self.seat_modes.copy_from_slice(modes);
        for env_idx in 0..self.num_envs {
            let m_slice = &self.seat_modes[env_idx * NUM_PLAYERS..(env_idx + 1) * NUM_PLAYERS];
            self.brains[env_idx] = build_env_brains(&self.envs[env_idx], m_slice);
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
                            let view = player_view(env, pid);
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
                            // Skip expensive spatial/mask encoding for Hard AI seats.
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
