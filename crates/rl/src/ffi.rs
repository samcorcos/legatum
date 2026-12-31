//! C ABI (`extern "C"`) exports for zero-copy Python (`ctypes` / NumPy / PyTorch) bindings.
//!
//! # FFI Safety Contract
//! - Every exported function wraps its body in `std::panic::catch_unwind` so Rust panics
//!   never unwind across the FFI boundary.
//! - All handle-taking entrypoints other than `legatum_vec_free` require a live, non-dangling
//!   handle returned by `legatum_vec_new`, exclusive access during mutating calls (`reset`,
//!   `step`, `set_seat_modes`, `free`) with no concurrent access from other threads, and valid
//!   caller-owned storage for any non-null input or output pointers (`actions_ptr`, `modes_ptr`,
//!   `out_*`).
//! - `LIVE_HANDLES` tracks allocated handle addresses solely for `legatum_vec_free` (making
//!   null, unknown, or repeated frees safe no-ops); other entrypoints check null/alignment and
//!   internal-buffer overlap only and rely on the caller to keep handles live and properly
//!   synchronized.

use crate::action::{ACTION_DIM, MASK_LEN};
use crate::encoder::{GLOBAL_LEN, MAX_HEIGHT, MAX_WIDTH, SPATIAL_CHANNELS};
use crate::env::{MAX_ENVS, MIN_HEIGHT, MIN_WIDTH, NUM_PLAYERS, VectorEnv};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::{Mutex, OnceLock};

static LIVE_HANDLES: OnceLock<Mutex<BTreeSet<usize>>> = OnceLock::new();

fn live_handles() -> &'static Mutex<BTreeSet<usize>> {
    LIVE_HANDLES.get_or_init(|| Mutex::new(BTreeSet::new()))
}

fn register_handle(ptr: *mut VectorEnv) {
    let mut guard = live_handles()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.insert(ptr as usize);
}

fn unregister_handle(ptr: *mut VectorEnv) -> bool {
    let mut guard = live_handles()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.remove(&(ptr as usize))
}

#[inline]
fn valid_env_ptr(env: *const VectorEnv) -> bool {
    !env.is_null() && env.is_aligned()
}

#[inline]
fn valid_input_range<T>(vec_env: &VectorEnv, ptr: *const T, len: usize) -> bool {
    if ptr.is_null() || !ptr.is_aligned() {
        return false;
    }
    let Some(byte_len) = len.checked_mul(std::mem::size_of::<T>()) else {
        return false;
    };
    if byte_len > isize::MAX as usize {
        return false;
    }
    if (ptr as usize).checked_add(byte_len).is_none() {
        return false;
    }
    !vec_env.overlaps_any_buffer(ptr as usize, byte_len)
}

#[inline]
unsafe fn write_out_usize(vec_env: &VectorEnv, out: *mut usize, val: usize) {
    if !out.is_null()
        && out.is_aligned()
        && !vec_env.overlaps_any_buffer(out as usize, std::mem::size_of::<usize>())
    {
        // SAFETY: Caller guarantees non-null `out` is writable, and we verified alignment
        // and non-overlap with `vec_env`.
        unsafe {
            *out = val;
        }
    }
}

/// Allocate a new `VectorEnv` with `num_envs` parallel 6-player games.
///
/// Returns null if `num_envs == 0`, `num_envs > MAX_ENVS` (4096), `width` or `height` is
/// negative, below `MIN_WIDTH`/`MIN_HEIGHT` (when non-zero), or exceeds `MAX_WIDTH`/`MAX_HEIGHT`,
/// tensor buffer reservation fails, or initialization panics. Internal `GameState` and handle
/// `Box` allocations still use standard Rust heap allocation.
/// Pass `width = 0` / `height = 0` for the default 48x32 map, and `turn_limit = 0` for no limit.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_vec_new(
    num_envs: usize,
    seed: u64,
    width: i32,
    height: i32,
    turn_limit: u32,
) -> *mut VectorEnv {
    if num_envs == 0
        || num_envs > MAX_ENVS
        || width < 0
        || height < 0
        || (width > 0 && width < MIN_WIDTH)
        || (height > 0 && height < MIN_HEIGHT)
        || width > MAX_WIDTH as i32
        || height > MAX_HEIGHT as i32
    {
        return ptr::null_mut();
    }
    let limit = if turn_limit == 0 {
        None
    } else {
        Some(turn_limit)
    };
    catch_unwind(AssertUnwindSafe(|| {
        match VectorEnv::try_new(num_envs, seed, width, height, limit) {
            Ok(vec_env) => {
                let raw = Box::into_raw(Box::new(vec_env));
                register_handle(raw);
                raw
            }
            Err(_) => ptr::null_mut(),
        }
    }))
    .unwrap_or(ptr::null_mut())
}

/// Free a `VectorEnv` allocated by `legatum_vec_new`.
///
/// Null, misaligned, unknown, or already-freed addresses are ignored via `LIVE_HANDLES`
/// (which tracks addresses for `legatum_vec_free` only).
///
/// # Safety
/// If `env` is a live handle returned by `legatum_vec_new`, the caller must hold exclusive
/// access to it (no concurrent reads or writes) and must not pass it to other FFI functions
/// afterward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_free(env: *mut VectorEnv) {
    if !valid_env_ptr(env) {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !unregister_handle(env) {
            return;
        }
        // SAFETY: Pointer was created by `Box::into_raw` in `legatum_vec_new` and removed
        // atomically from `LIVE_HANDLES`, guaranteeing single ownership and no double-free.
        unsafe {
            drop(Box::from_raw(env));
        }
    }));
}

/// Reset all environments in `env` with a new base seed.
///
/// # Safety
/// `env` must be a live, exclusively-accessed handle returned by `legatum_vec_new` (or null,
/// which is ignored).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_reset(env: *mut VectorEnv, seed: u64) {
    if !valid_env_ptr(env) {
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
/// Returns `0` on success, `-1` on invalid arguments (null/misaligned `env`, misaligned or
/// buffer-aliasing `actions_ptr`, non-null `actions_ptr` with
/// `actions_len != num_envs * 6 * ACTION_DIM`, or null `actions_ptr` with `actions_len != 0`)
/// or if a panic is caught.
///
/// When `actions_ptr` is null and `actions_len == 0`, deterministically samples masked legal actions.
///
/// # Safety
/// `env` must be a live, exclusively-accessed handle returned by `legatum_vec_new` (or null,
/// which returns `-1`); if `actions_ptr` is non-null, it must point to valid caller-owned
/// storage for `actions_len` reads of `i32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_step(
    env: *mut VectorEnv,
    actions_ptr: *const i32,
    actions_len: usize,
) -> i32 {
    if !valid_env_ptr(env) {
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
            if actions_len != vec_env.expected_actions_len()
                || !valid_input_range(vec_env, actions_ptr, actions_len)
            {
                return -1;
            }
            // SAFETY: Alignment, length, bounds, and non-overlap with `vec_env` are verified above.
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which is ignored); any non-null output pointer must point to valid, writable
/// caller-owned `usize` storage.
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
    if !valid_env_ptr(env) {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        let vec_env = unsafe { &*env };
        unsafe {
            write_out_usize(vec_env, out_num_envs, vec_env.num_envs());
            write_out_usize(vec_env, out_num_players, NUM_PLAYERS);
            write_out_usize(vec_env, out_max_width, MAX_WIDTH);
            write_out_usize(vec_env, out_max_height, MAX_HEIGHT);
            write_out_usize(vec_env, out_spatial_ch, SPATIAL_CHANNELS);
            write_out_usize(vec_env, out_global_dim, GLOBAL_LEN);
            write_out_usize(vec_env, out_action_dim, ACTION_DIM);
        }
    }));
}

/// Zero-copy pointer to flat spatial observations (`[num_envs, 6, 32, 48, 32]` f32).
///
/// # Safety
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_spatial_ptr(env: *const VectorEnv) -> *const f32 {
    if !valid_env_ptr(env) {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        unsafe { (*env).spatial_slice().as_ptr() }
    }))
    .unwrap_or(ptr::null())
}

/// Zero-copy pointer to flat global observations (`[num_envs, 6, 194]` f32).
///
/// # Safety
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_global_ptr(env: *const VectorEnv) -> *const f32 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_done_ptr(env: *const VectorEnv) -> *const u8 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_reward_ptr(env: *const VectorEnv) -> *const f32 {
    if !valid_env_ptr(env) {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is valid.
        unsafe { (*env).rewards_slice().as_ptr() }
    }))
    .unwrap_or(ptr::null())
}

/// Flat legality mask length per player (`MASK_LEN = 527`).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_vec_mask_len() -> usize {
    MASK_LEN
}

/// Zero-copy pointer to flat per-seat legality masks (`[num_envs, 6, 527]` u8).
///
/// # Safety
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_masks_ptr(env: *const VectorEnv) -> *const u8 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_city_tiles_ptr(env: *const VectorEnv) -> *const i32 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_unit_tiles_ptr(env: *const VectorEnv) -> *const i32 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_alive_ptr(env: *const VectorEnv) -> *const u8 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_last_winners_ptr(env: *const VectorEnv) -> *const u8 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_last_ranks_ptr(env: *const VectorEnv) -> *const u8 {
    if !valid_env_ptr(env) {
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
/// `env` must be a live handle returned by `legatum_vec_new` with no concurrent mutation
/// (or null, which returns null). The returned pointer remains valid until `legatum_vec_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_last_turns_ptr(env: *const VectorEnv) -> *const u32 {
    if !valid_env_ptr(env) {
        return ptr::null();
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (*env).last_turns_slice().as_ptr()
    }))
    .unwrap_or(ptr::null())
}

/// Configure per-seat controller modes (`[num_envs * 6]` u8: 0=neural, 1=normal_scripted, 2=normal_full).
///
/// Returns `0` on success, `-1` on invalid arguments (null/misaligned `env`, null or
/// buffer-aliasing `modes_ptr`, `modes_len != num_envs * 6`, or invalid mode enum) or panic.
///
/// # Safety
/// `env` must be a live, exclusively-accessed handle returned by `legatum_vec_new` (or null,
/// which returns `-1`), and `modes_ptr` must point to valid caller-owned storage for
/// `modes_len` reads of `u8`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_vec_set_seat_modes(
    env: *mut VectorEnv,
    modes_ptr: *const u8,
    modes_len: usize,
) -> i32 {
    if !valid_env_ptr(env) || modes_ptr.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `env` is a valid, exclusively-accessed `VectorEnv`.
        let vec_env = unsafe { &mut *env };
        if modes_len != vec_env.expected_seat_modes_len()
            || !valid_input_range(vec_env, modes_ptr, modes_len)
        {
            return -1;
        }
        // SAFETY: Length, bounds, and non-overlap with `vec_env` are verified above.
        let modes = unsafe { std::slice::from_raw_parts(modes_ptr, modes_len) };
        if vec_env.set_seat_modes(modes).is_ok() {
            0
        } else {
            -1
        }
    }))
    .unwrap_or(-1)
}
