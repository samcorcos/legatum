//! C ABI (`extern "C"`) exports for zero-copy Python (`ctypes` / NumPy / PyTorch) bindings.
//!
//! Every exported function is wrapped in `std::panic::catch_unwind` so Rust panics
//! never unwind across the FFI boundary.

use crate::action::{ACTION_DIM, MASK_LEN};
use crate::encoder::{GLOBAL_LEN, MAX_HEIGHT, MAX_WIDTH, SPATIAL_CHANNELS};
use crate::env::{MAX_ENVS, NUM_PLAYERS, VectorEnv};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

/// Allocate a new `VectorEnv` with `num_envs` parallel 6-player games.
///
/// Returns null if `num_envs == 0` or `num_envs > MAX_ENVS` (4096), or if initialization panics.
/// Pass `width = 0` / `height = 0` for the default 48x32 map, and `turn_limit = 0` for no limit.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_vec_new(
    num_envs: usize,
    seed: u64,
    width: i32,
    height: i32,
    turn_limit: u32,
) -> *mut VectorEnv {
    if num_envs == 0 || num_envs > MAX_ENVS {
        return ptr::null_mut();
    }
    let limit = if turn_limit == 0 {
        None
    } else {
        Some(turn_limit)
    };
    catch_unwind(AssertUnwindSafe(|| {
        Box::into_raw(Box::new(VectorEnv::new(
            num_envs, seed, width, height, limit,
        )))
    }))
    .unwrap_or(ptr::null_mut())
}

/// Free a `VectorEnv` allocated by `legatum_vec_new`.
///
/// # Safety
/// `env` must be a valid pointer returned by `legatum_vec_new` (or null), and must not be freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_free(env: *mut VectorEnv) {
    if env.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Pointer was created by `Box::into_raw` in `legatum_vec_new`.
        unsafe {
            drop(Box::from_raw(env));
        }
    }));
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
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is a valid, exclusively-accessed `VectorEnv`.
        let vec_env = unsafe { &mut *env };
        vec_env.reset(seed);
    }));
}

/// Step all environments in `env` by one turn in parallel.
///
/// Returns `0` on success, `-1` on invalid arguments (null `env`, non-null `actions_ptr` with
/// `actions_len != num_envs * 6 * ACTION_DIM`, or null `actions_ptr` with `actions_len != 0`)
/// or if a panic is caught.
///
/// When `actions_ptr` is null and `actions_len == 0`, deterministically samples masked legal actions.
///
/// # Safety
/// `env` must be a valid non-null pointer; if `actions_ptr` is non-null, it must be valid for
/// `actions_len` reads of `i32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_step(
    env: *mut VectorEnv,
    actions_ptr: *const i32,
    actions_len: usize,
) -> i32 {
    if env.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is a valid, exclusively-accessed `VectorEnv`.
        let vec_env = unsafe { &mut *env };
        if actions_ptr.is_null() {
            if actions_len != 0 {
                return -1;
            }
            if vec_env.step(None).is_ok() { 0 } else { -1 }
        } else {
            if actions_len != vec_env.expected_actions_len() {
                return -1;
            }
            // SAFETY: Caller guarantees `actions_ptr` is valid for `actions_len` `i32` elements.
            let slice = unsafe { std::slice::from_raw_parts(actions_ptr, actions_len) };
            if vec_env.step(Some(slice)).is_ok() {
                0
            } else {
                -1
            }
        }
    }))
    .unwrap_or(-1)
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
    let _ = catch_unwind(AssertUnwindSafe(|| {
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
    }));
}

/// Zero-copy pointer to flat spatial observations (`[num_envs, 6, 32, 48, 32]` f32).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_spatial_ptr(env: *const VectorEnv) -> *const f32 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        unsafe { (*env).spatial_slice().as_ptr() }
    }))
    .unwrap_or(ptr::null())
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
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        unsafe { (*env).global_slice().as_ptr() }
    }))
    .unwrap_or(ptr::null())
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
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        unsafe { (*env).dones_slice().as_ptr() }
    }))
    .unwrap_or(ptr::null())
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
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        unsafe { (*env).rewards_slice().as_ptr() }
    }))
    .unwrap_or(ptr::null())
}

/// Flat legality mask length per player (`MASK_LEN = 526`).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_vec_mask_len() -> usize {
    MASK_LEN
}

/// Zero-copy pointer to flat per-seat legality masks (`[num_envs, 6, 526]` u8).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_masks_ptr(env: *const VectorEnv) -> *const u8 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).masks_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to per-seat city flat tile indices (`[num_envs, 6, 16]` i32, `-1` if empty).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_city_tiles_ptr(env: *const VectorEnv) -> *const i32 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).city_tiles_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to per-seat unit flat tile indices (`[num_envs, 6, 32]` i32, `-1` if empty).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_unit_tiles_ptr(env: *const VectorEnv) -> *const i32 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).unit_tiles_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to per-seat alive flags (`[num_envs, 6]` u8).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_alive_ptr(env: *const VectorEnv) -> *const u8 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).alive_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to last completed episode's per-seat winner flags (`[num_envs, 6]` u8).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_last_winners_ptr(env: *const VectorEnv) -> *const u8 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).last_winners_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to last completed episode's per-seat VP ranks (`[num_envs, 6]` u8, 1..=6).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_last_ranks_ptr(env: *const VectorEnv) -> *const u8 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).last_ranks_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to last completed episode's turn count (`[num_envs]` u32).
///
/// # Safety
/// `env` must be valid. Pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_last_turns_ptr(env: *const VectorEnv) -> *const u32 {
    if env.is_null() {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).last_turns_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Configure per-seat controller modes (`[num_envs * 6]` u8: 0=neural, 1=hard_scripted, 2=hard_full).
///
/// Returns `0` on success, `-1` on invalid arguments or panic.
///
/// # Safety
/// `env` must be valid and `modes_ptr` must be valid for `modes_len` reads of `u8`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_set_seat_modes(
    env: *mut VectorEnv,
    modes_ptr: *const u8,
    modes_len: usize,
) -> i32 {
    if env.is_null() || modes_ptr.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let vec_env = unsafe { &mut *env };
        let modes = unsafe { std::slice::from_raw_parts(modes_ptr, modes_len) };
        if vec_env.set_seat_modes(modes).is_ok() {
            0
        } else {
            -1
        }
    }))
    .unwrap_or(-1)
}
