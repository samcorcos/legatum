//! C ABI (`extern "C"`) exports for zero-copy Python (`ctypes` / NumPy / PyTorch) bindings.

use crate::action::ACTION_DIM;
use crate::encoder::{GLOBAL_LEN, MAX_HEIGHT, MAX_WIDTH, SPATIAL_CHANNELS};
use crate::env::{NUM_PLAYERS, VectorEnv};
use std::ptr;

/// Allocate a new `VectorEnv` with `num_envs` parallel 6-player games.
///
/// Pass `width = 0` / `height = 0` for the default 48x32 map, and `turn_limit = 0` for no limit.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_vec_new(
    num_envs: usize,
    seed: u64,
    width: i32,
    height: i32,
    turn_limit: u32,
) -> *mut VectorEnv {
    let limit = if turn_limit == 0 {
        None
    } else {
        Some(turn_limit)
    };
    Box::into_raw(Box::new(VectorEnv::new(
        num_envs, seed, width, height, limit,
    )))
}

/// Free a `VectorEnv` allocated by `legatum_vec_new`.
///
/// # Safety
/// `env` must be a valid pointer returned by `legatum_vec_new` (or null), and must not be freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_free(env: *mut VectorEnv) {
    if !env.is_null() {
        // SAFETY: Pointer was created by `Box::into_raw` in `legatum_vec_new`.
        unsafe {
            drop(Box::from_raw(env));
        }
    }
}

/// Reset all environments in `env` with a new base seed.
///
/// # Safety
/// `env` must be a valid non-null pointer to a live `VectorEnv`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_reset(env: *mut VectorEnv, seed: u64) {
    if env.is_null() {
        return;
    }
    // SAFETY: Caller guarantees `env` is a valid, exclusively-accessed `VectorEnv`.
    let vec_env = unsafe { &mut *env };
    vec_env.reset(seed);
}

/// Step all environments in `env` by one turn in parallel.
///
/// If `actions_ptr` is null or `actions_len == 0`, deterministically samples masked legal actions.
/// Otherwise `actions_ptr` must point to `actions_len` contiguous `i32`s (`num_envs * 6 * ACTION_DIM`).
///
/// # Safety
/// `env` must be a valid non-null pointer; if `actions_ptr` is non-null, it must be valid for
/// `actions_len` reads of `i32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_step(
    env: *mut VectorEnv,
    actions_ptr: *const i32,
    actions_len: usize,
) {
    if env.is_null() {
        return;
    }
    // SAFETY: Caller guarantees `env` is a valid, exclusively-accessed `VectorEnv`.
    let vec_env = unsafe { &mut *env };
    if actions_ptr.is_null() || actions_len == 0 {
        vec_env.step(None);
    } else {
        // SAFETY: Caller guarantees `actions_ptr` is valid for `actions_len` `i32` elements.
        let slice = unsafe { std::slice::from_raw_parts(actions_ptr, actions_len) };
        vec_env.step(Some(slice));
    }
}

/// Query tensor and action shapes for `env`. Any output pointer may be null if unneeded.
///
/// # Safety
/// `env` and any non-null output pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_obs_shape(
    env: *const VectorEnv,
    out_num_envs: *mut usize,
    out_num_players: *mut usize,
    out_max_width: *mut usize,
    out_max_height: *mut usize,
    out_spatial_ch: *mut usize,
    out_global_dim: *mut usize,
    out_action_dim: *mut usize,
) {
    if env.is_null() {
        return;
    }
    // SAFETY: Caller guarantees `env` is valid.
    let vec_env = unsafe { &*env };
    unsafe {
        if !out_num_envs.is_null() {
            *out_num_envs = vec_env.num_envs();
        }
        if !out_num_players.is_null() {
            *out_num_players = NUM_PLAYERS;
        }
        if !out_max_width.is_null() {
            *out_max_width = MAX_WIDTH;
        }
        if !out_max_height.is_null() {
            *out_max_height = MAX_HEIGHT;
        }
        if !out_spatial_ch.is_null() {
            *out_spatial_ch = SPATIAL_CHANNELS;
        }
        if !out_global_dim.is_null() {
            *out_global_dim = GLOBAL_LEN;
        }
        if !out_action_dim.is_null() {
            *out_action_dim = ACTION_DIM;
        }
    }
}

/// Zero-copy pointer to flat spatial observations (`[num_envs, 6, 48, 32, 32]` f32).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_spatial_ptr(env: *const VectorEnv) -> *const f32 {
    if env.is_null() {
        return ptr::null();
    }
    // SAFETY: Caller guarantees `env` is valid.
    unsafe { (*env).spatial_slice().as_ptr() }
}

/// Zero-copy pointer to flat global observations (`[num_envs, 6, 192]` f32).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_global_ptr(env: *const VectorEnv) -> *const f32 {
    if env.is_null() {
        return ptr::null();
    }
    // SAFETY: Caller guarantees `env` is valid.
    unsafe { (*env).global_slice().as_ptr() }
}

/// Zero-copy pointer to per-env done flags (`[num_envs]` u8).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_done_ptr(env: *const VectorEnv) -> *const u8 {
    if env.is_null() {
        return ptr::null();
    }
    // SAFETY: Caller guarantees `env` is valid.
    unsafe { (*env).dones_slice().as_ptr() }
}

/// Zero-copy pointer to per-agent rewards (`[num_envs, 6]` f32).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_reward_ptr(env: *const VectorEnv) -> *const f32 {
    if env.is_null() {
        return ptr::null();
    }
    // SAFETY: Caller guarantees `env` is valid.
    unsafe { (*env).rewards_slice().as_ptr() }
}
