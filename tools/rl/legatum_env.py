"""Zero-copy ctypes wrapper around `liblegatum_rl.so` (crates/rl).

Works with the Python standard library alone (exposing zero-copy ctypes arrays
and `memoryview`s directly over Rust's pre-allocated buffers) and optionally
exposes zero-copy NumPy and PyTorch tensor views when those libraries are
installed.
"""

from __future__ import annotations

import ctypes
import os
from pathlib import Path
from typing import Any, Optional

try:
    import numpy as _np  # type: ignore[import-not-found]
except ImportError:
    _np = None

try:
    import torch as _torch  # type: ignore[import-not-found]
except ImportError:
    _torch = None


def find_library(explicit_path: Optional[str] = None) -> Path:
    """Locate compiled `liblegatum_rl.so` (or `.dylib` / `.dll`)."""
    candidates: list[Path] = []
    if explicit_path:
        candidates.append(Path(explicit_path))
    env_lib = os.environ.get("LEGATUM_RL_LIB")
    if env_lib:
        candidates.append(Path(env_lib))

    lib_names = ("liblegatum_rl.so", "liblegatum_rl.dylib", "legatum_rl.dll")
    cargo_target = os.environ.get("CARGO_TARGET_DIR")
    repo_root = Path(__file__).resolve().parents[2]

    search_dirs: list[Path] = []
    if cargo_target:
        search_dirs.append(Path(cargo_target) / "release")
        search_dirs.append(Path(cargo_target) / "debug")
    search_dirs.extend(
        [
            repo_root / "target" / "release",
            repo_root / "target" / "debug",
            Path("/tmp/target-spike2/release"),
            Path("/tmp/target-spike2/debug"),
        ]
    )

    for directory in search_dirs:
        for name in lib_names:
            candidates.append(directory / name)

    for path in candidates:
        if path.is_file():
            return path

    searched = ", ".join(str(p) for p in candidates)
    raise FileNotFoundError(
        f"Could not locate liblegatum_rl shared library. Build with "
        f"`cargo build --release -p legatum-rl` or set LEGATUM_RL_LIB. Searched: {searched}"
    )


def _bind_lib(lib: ctypes.CDLL) -> ctypes.CDLL:
    c_void_p = ctypes.c_void_p
    c_size_t = ctypes.c_size_t
    c_size_p = ctypes.POINTER(c_size_t)

    lib.legatum_vec_new.argtypes = [
        c_size_t,
        ctypes.c_uint64,
        ctypes.c_int32,
        ctypes.c_int32,
        ctypes.c_uint32,
    ]
    lib.legatum_vec_new.restype = c_void_p

    lib.legatum_vec_free.argtypes = [c_void_p]
    lib.legatum_vec_free.restype = None

    lib.legatum_vec_reset.argtypes = [c_void_p, ctypes.c_uint64]
    lib.legatum_vec_reset.restype = None

    lib.legatum_vec_step.argtypes = [c_void_p, ctypes.POINTER(ctypes.c_int32), c_size_t]
    lib.legatum_vec_step.restype = None

    lib.legatum_vec_obs_shape.argtypes = [
        c_void_p,
        c_size_p,
        c_size_p,
        c_size_p,
        c_size_p,
        c_size_p,
        c_size_p,
        c_size_p,
    ]
    lib.legatum_vec_obs_shape.restype = None

    lib.legatum_vec_spatial_ptr.argtypes = [c_void_p]
    lib.legatum_vec_spatial_ptr.restype = ctypes.POINTER(ctypes.c_float)

    lib.legatum_vec_global_ptr.argtypes = [c_void_p]
    lib.legatum_vec_global_ptr.restype = ctypes.POINTER(ctypes.c_float)

    lib.legatum_vec_done_ptr.argtypes = [c_void_p]
    lib.legatum_vec_done_ptr.restype = ctypes.POINTER(ctypes.c_uint8)

    lib.legatum_vec_reward_ptr.argtypes = [c_void_p]
    lib.legatum_vec_reward_ptr.restype = ctypes.POINTER(ctypes.c_float)

    return lib


class LegatumVecEnv:
    """Vectorized 6-player Legatum environment with zero-copy observation views."""

    def __init__(
        self,
        num_envs: int = 8,
        seed: int = 42,
        width: int = 48,
        height: int = 32,
        turn_limit: int = 200,
        lib_path: Optional[str] = None,
    ) -> None:
        self._lib_path = find_library(lib_path)
        self._lib = _bind_lib(ctypes.CDLL(str(self._lib_path)))
        self._ptr = self._lib.legatum_vec_new(
            num_envs, seed, width, height, turn_limit
        )
        if not self._ptr:
            raise RuntimeError("legatum_vec_new returned null pointer")

        ne = ctypes.c_size_t()
        np_ = ctypes.c_size_t()
        mw = ctypes.c_size_t()
        mh = ctypes.c_size_t()
        ch = ctypes.c_size_t()
        gd = ctypes.c_size_t()
        ad = ctypes.c_size_t()
        self._lib.legatum_vec_obs_shape(
            self._ptr,
            ctypes.byref(ne),
            ctypes.byref(np_),
            ctypes.byref(mw),
            ctypes.byref(mh),
            ctypes.byref(ch),
            ctypes.byref(gd),
            ctypes.byref(ad),
        )

        self.num_envs: int = ne.value
        self.num_players: int = np_.value
        self.max_width: int = mw.value
        self.max_height: int = mh.value
        self.spatial_channels: int = ch.value
        self.global_dim: int = gd.value
        self.action_dim: int = ad.value

        self._spatial_len = (
            self.num_envs
            * self.num_players
            * self.max_width
            * self.max_height
            * self.spatial_channels
        )
        self._global_len = self.num_envs * self.num_players * self.global_dim
        self._reward_len = self.num_envs * self.num_players
        self._done_len = self.num_envs
        self._action_len = self.num_envs * self.num_players * self.action_dim

        self._bind_zero_copy_views()

    def _bind_zero_copy_views(self) -> None:
        sp_ptr = self._lib.legatum_vec_spatial_ptr(self._ptr)
        gl_ptr = self._lib.legatum_vec_global_ptr(self._ptr)
        rw_ptr = self._lib.legatum_vec_reward_ptr(self._ptr)
        dn_ptr = self._lib.legatum_vec_done_ptr(self._ptr)

        self.spatial_addr: int = ctypes.addressof(sp_ptr.contents)
        self.global_addr: int = ctypes.addressof(gl_ptr.contents)
        self.reward_addr: int = ctypes.addressof(rw_ptr.contents)
        self.done_addr: int = ctypes.addressof(dn_ptr.contents)

        self._spatial_buf = (ctypes.c_float * self._spatial_len).from_address(
            self.spatial_addr
        )
        self._global_buf = (ctypes.c_float * self._global_len).from_address(
            self.global_addr
        )
        self._reward_buf = (ctypes.c_float * self._reward_len).from_address(
            self.reward_addr
        )
        self._done_buf = (ctypes.c_uint8 * self._done_len).from_address(
            self.done_addr
        )

        # Standard-library zero-copy memoryviews (cast via 'B' to native format for O(1) indexing).
        self.spatial_mv = memoryview(self._spatial_buf).cast("B").cast("f")
        self.global_mv = memoryview(self._global_buf).cast("B").cast("f")
        self.reward_mv = memoryview(self._reward_buf).cast("B").cast("f")
        self.done_mv = memoryview(self._done_buf).cast("B")

        # Optional zero-copy NumPy and PyTorch views.
        self.spatial_np: Any = None
        self.global_np: Any = None
        self.reward_np: Any = None
        self.done_np: Any = None
        if _np is not None:
            self.spatial_np = _np.ctypeslib.as_array(
                sp_ptr, shape=(self._spatial_len,)
            ).reshape(
                self.num_envs,
                self.num_players,
                self.max_width,
                self.max_height,
                self.spatial_channels,
            )
            self.global_np = _np.ctypeslib.as_array(
                gl_ptr, shape=(self._global_len,)
            ).reshape(self.num_envs, self.num_players, self.global_dim)
            self.reward_np = _np.ctypeslib.as_array(
                rw_ptr, shape=(self._reward_len,)
            ).reshape(self.num_envs, self.num_players)
            self.done_np = _np.ctypeslib.as_array(
                dn_ptr, shape=(self._done_len,)
            )

        self.spatial_torch: Any = None
        self.global_torch: Any = None
        self.reward_torch: Any = None
        self.done_torch: Any = None
        if _torch is not None and self.spatial_np is not None:
            self.spatial_torch = _torch.from_numpy(self.spatial_np)
            self.global_torch = _torch.from_numpy(self.global_np)
            self.reward_torch = _torch.from_numpy(self.reward_np)
            self.done_torch = _torch.from_numpy(self.done_np)

    def make_action_buffer(self, fill: int = 0) -> ctypes.Array:
        """Allocate a reusable contiguous `c_int32` action buffer of length `N * 6 * ACTION_DIM`."""
        buf = (ctypes.c_int32 * self._action_len)()
        if fill != 0:
            for i in range(self._action_len):
                buf[i] = fill
        return buf

    def reset(self, seed: int = 42) -> None:
        self._ensure_open()
        self._lib.legatum_vec_reset(self._ptr, seed)

    def step(self, actions: Any = None) -> None:
        """Step all environments by one turn.

        `actions` may be:
        - `None`: Rust deterministically samples masked legal actions.
        - A `ctypes.Array` of `c_int32` (length `num_envs * 6 * action_dim`).
        - A contiguous `numpy.ndarray` (`int32`) or `torch.Tensor` (`int32`).
        """
        self._ensure_open()
        if actions is None:
            self._lib.legatum_vec_step(self._ptr, None, 0)
            return

        if isinstance(actions, ctypes.Array):
            self._lib.legatum_vec_step(self._ptr, actions, len(actions))
            return

        if _np is not None and isinstance(actions, _np.ndarray):
            arr = _np.ascontiguousarray(actions, dtype=_np.int32)
            ptr = arr.ctypes.data_as(ctypes.POINTER(ctypes.c_int32))
            self._lib.legatum_vec_step(self._ptr, ptr, arr.size)
            return

        if _torch is not None and isinstance(actions, _torch.Tensor):
            t = actions.contiguous().to(dtype=_torch.int32)
            ptr = ctypes.cast(t.data_ptr(), ctypes.POINTER(ctypes.c_int32))
            self._lib.legatum_vec_step(self._ptr, ptr, t.numel())
            return

        flat = (ctypes.c_int32 * len(actions))(*actions)
        self._lib.legatum_vec_step(self._ptr, flat, len(flat))

    def spatial_view(self) -> memoryview:
        return self.spatial_mv

    def global_view(self) -> memoryview:
        return self.global_mv

    def reward_view(self) -> memoryview:
        return self.reward_mv

    def done_view(self) -> memoryview:
        return self.done_mv

    def _ensure_open(self) -> None:
        if not self._ptr:
            raise RuntimeError("LegatumVecEnv has already been closed")

    def close(self) -> None:
        if getattr(self, "_ptr", None):
            self._lib.legatum_vec_free(self._ptr)
            self._ptr = None

    def __enter__(self) -> "LegatumVecEnv":
        return self

    def __exit__(self, exc_type: Any, exc: Any, tb: Any) -> None:
        self.close()

    def __del__(self) -> None:
        self.close()
