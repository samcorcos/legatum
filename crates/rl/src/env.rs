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
    ACTION_DIM, PlayerAction, compute_action_masks, decode_orders, sample_masked_action,
};
use crate::encoder::{GLOBAL_LEN, MAX_HEIGHT, MAX_WIDTH, SPATIAL_LEN, encode_observation};
use legatum_core::data::{MAP_HEIGHT, MAP_WIDTH};
use legatum_core::game;
use legatum_core::orders::Order;
use legatum_core::rules;
use legatum_core::scoring;
use legatum_core::state::{AiDifficulty, GameSetup, GameState, PlayerSetup};
use legatum_core::types::{Faction, PlayerId, TeamId};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Fixed seat count per vectorized environment (6-player FFA).
pub const NUM_PLAYERS: usize = 6;

/// Upper bound on parallel environments per `VectorEnv` instance (guards FFI allocations).
pub const MAX_ENVS: usize = 4096;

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
    spatial: Vec<f32>,
    global: Vec<f32>,
    rewards: Vec<f32>,
    dones: Vec<u8>,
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
            spatial: vec![0.0; num_envs * NUM_PLAYERS * SPATIAL_LEN],
            global: vec![0.0; num_envs * NUM_PLAYERS * GLOBAL_LEN],
            rewards: vec![0.0; num_envs * NUM_PLAYERS],
            dones: vec![0; num_envs],
        };
        vec_env.encode_all_observations();
        vec_env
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
            .enumerate()
            .for_each(|(i, (((((env, ep), rng), vp), alive), done))| {
                *ep = 0;
                *rng = derive_seed(seed ^ 0x517c_c1b7_2722_0a95, i, 0);
                *env = spawn_env(derive_seed(seed, i, 0), w, h, turn_limit);
                *vp = snapshot_vp(env);
                *alive = snapshot_alive(env);
                *done = 0;
            });

        self.rewards.fill(0.0);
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
            .zip(self.rewards.par_chunks_mut(NUM_PLAYERS))
            .zip(self.spatial.par_chunks_mut(env_spatial_stride))
            .zip(self.global.par_chunks_mut(env_global_stride))
            .enumerate()
            .for_each(
                |(
                    env_idx,
                    (
                        (((((((env, ep), rng), prev_vp), prev_alive), done), rew_chunk), sp_chunk),
                        gl_chunk,
                    ),
                )| {
                    let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                    for p in 0..NUM_PLAYERS {
                        let pid = PlayerId(p as u8);
                        if !env.player(pid).alive {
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
                        *ep = ep.wrapping_add(1);
                        let next_seed = derive_seed(base_seed, env_idx, *ep);
                        *env = spawn_env(next_seed, w, h, turn_limit);
                        *prev_vp = snapshot_vp(env);
                        *prev_alive = snapshot_alive(env);
                    } else {
                        *done = 0;
                        *prev_vp = new_vp;
                        *prev_alive = new_alive;
                        *env = next_state;
                    }

                    for p in 0..NUM_PLAYERS {
                        let sp_off = p * SPATIAL_LEN;
                        let gl_off = p * GLOBAL_LEN;
                        encode_observation(
                            env,
                            PlayerId(p as u8),
                            &mut sp_chunk[sp_off..sp_off + SPATIAL_LEN],
                            &mut gl_chunk[gl_off..gl_off + GLOBAL_LEN],
                        );
                    }
                },
            );
        Ok(())
    }

    fn encode_all_observations(&mut self) {
        let env_spatial_stride = NUM_PLAYERS * SPATIAL_LEN;
        let env_global_stride = NUM_PLAYERS * GLOBAL_LEN;

        self.envs
            .par_iter()
            .zip(self.spatial.par_chunks_mut(env_spatial_stride))
            .zip(self.global.par_chunks_mut(env_global_stride))
            .for_each(|((env, sp_chunk), gl_chunk)| {
                for p in 0..NUM_PLAYERS {
                    let sp_off = p * SPATIAL_LEN;
                    let gl_off = p * GLOBAL_LEN;
                    encode_observation(
                        env,
                        PlayerId(p as u8),
                        &mut sp_chunk[sp_off..sp_off + SPATIAL_LEN],
                        &mut gl_chunk[gl_off..gl_off + GLOBAL_LEN],
                    );
                }
            });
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

    pub fn env_state(&self, idx: usize) -> &GameState {
        &self.envs[idx]
    }
}
