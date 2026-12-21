"""Zero-copy ctypes wrapper around `liblegatum_rl.so` (crates/rl).

Works with the Python standard library alone (exposing zero-copy `memoryview`s
that are deterministically released on `close()` to prevent use-after-free) and
optionally exposes safe owned NumPy / PyTorch tensor snapshots when those
libraries are installed.

Layout & Semantics:
- Spatial observation buffer: `[num_envs, 6, 32, 48, 32]` (`f32`, stride
  `(y * 48 + x) * 32 + ch`), zero-padded on the right/bottom for smaller maps.
- Global observation buffer: `[num_envs, 6, 192]` (`f32`).
- Auto-reset: when an environment finishes on a step, `dones[env] == 1`,
  `rewards[env]` holds the terminal step's rewards, and the terminal observation
  is discarded in-place and replaced by the fresh episode's initial observation.
- Fixed action caps: each player's `ACTION_DIM = 56` vector controls up to 16
  cities (sorted by `CityId`) and 32 units (sorted by `UnitId`); cities beyond
  16 and units beyond 32 receive no decoded order.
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


SEAT_MODE_NEURAL = 0
SEAT_MODE_HARD_SCRIPTED = 1
SEAT_MODE_HARD_FULL = 2
SEAT_MODE_NEURAL_HYBRID_FAST = 3
SEAT_MODE_NEURAL_HYBRID_FULL = 4
SEAT_MODE_HARD_FAST_FULL = 5

AGENT_MODE_MAP = {
    "neural": SEAT_MODE_NEURAL,
    "hybrid_fast": SEAT_MODE_NEURAL_HYBRID_FAST,
    "hybrid_full": SEAT_MODE_NEURAL_HYBRID_FULL,
}

OPPONENT_MODE_MAP = {
    "hard_scripted": SEAT_MODE_HARD_SCRIPTED,
    "hard_fast_full": SEAT_MODE_HARD_FAST_FULL,
    "hard_full": SEAT_MODE_HARD_FULL,
}

RESEARCH_ACTIONS = 50
MAX_CITIES = 16
CITY_ACTIONS = 8
MAX_RIVALS = 7
DIPLO_ACTIONS = 4
MAX_UNITS = 32
UNIT_ACTIONS = 10
MASK_LEN = (
    RESEARCH_ACTIONS
    + MAX_CITIES * CITY_ACTIONS
    + MAX_RIVALS * DIPLO_ACTIONS
    + MAX_UNITS * UNIT_ACTIONS
)


def unpack_flat_masks(masks_u8: Any) -> tuple[Any, Any, Any, Any]:
    """Slice flat `[..., 526]` uint8 masks into 4 boolean head masks matching `model.py`."""
    o0 = RESEARCH_ACTIONS
    o1 = o0 + MAX_CITIES * CITY_ACTIONS
    o2 = o1 + MAX_RIVALS * DIPLO_ACTIONS
    lead = masks_u8.shape[:-1]
    m_res = masks_u8[..., :o0] != 0
    m_eco = (masks_u8[..., o0:o1] != 0).reshape(*lead, MAX_CITIES, CITY_ACTIONS)
    m_dip = (masks_u8[..., o1:o2] != 0).reshape(*lead, MAX_RIVALS, DIPLO_ACTIONS)
    m_tac = (masks_u8[..., o2:] != 0).reshape(*lead, MAX_UNITS, UNIT_ACTIONS)
    return m_res, m_eco, m_dip, m_tac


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
    lib.legatum_vec_step.restype = ctypes.c_int32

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

    if hasattr(lib, "legatum_vec_mask_len"):
        lib.legatum_vec_mask_len.argtypes = []
        lib.legatum_vec_mask_len.restype = c_size_t

        lib.legatum_vec_masks_ptr.argtypes = [c_void_p]
        lib.legatum_vec_masks_ptr.restype = ctypes.POINTER(ctypes.c_uint8)

        if hasattr(lib, "legatum_vec_city_tiles_ptr"):
            lib.legatum_vec_city_tiles_ptr.argtypes = [c_void_p]
            lib.legatum_vec_city_tiles_ptr.restype = ctypes.POINTER(ctypes.c_int32)
            lib.legatum_vec_unit_tiles_ptr.argtypes = [c_void_p]
            lib.legatum_vec_unit_tiles_ptr.restype = ctypes.POINTER(ctypes.c_int32)

        lib.legatum_vec_alive_ptr.argtypes = [c_void_p]
        lib.legatum_vec_alive_ptr.restype = ctypes.POINTER(ctypes.c_uint8)

        lib.legatum_vec_last_winners_ptr.argtypes = [c_void_p]
        lib.legatum_vec_last_winners_ptr.restype = ctypes.POINTER(ctypes.c_uint8)

        lib.legatum_vec_last_ranks_ptr.argtypes = [c_void_p]
        lib.legatum_vec_last_ranks_ptr.restype = ctypes.POINTER(ctypes.c_uint8)

        lib.legatum_vec_last_turns_ptr.argtypes = [c_void_p]
        lib.legatum_vec_last_turns_ptr.restype = ctypes.POINTER(ctypes.c_uint32)

        lib.legatum_vec_set_seat_modes.argtypes = [
            c_void_p,
            ctypes.POINTER(ctypes.c_uint8),
            c_size_t,
        ]
        lib.legatum_vec_set_seat_modes.restype = ctypes.c_int32

    return lib


class LegatumVecEnv:
    """Vectorized 6-player Legatum environment with UAF-safe zero-copy views."""

    def __init__(
        self,
        num_envs: int = 8,
        seed: int = 42,
        width: int = 48,
        height: int = 32,
        turn_limit: int = 200,
        lib_path: Optional[str] = None,
    ) -> None:
        self._ptr: Optional[int] = None
        self._lib_path = find_library(lib_path)
        self._lib = _bind_lib(ctypes.CDLL(str(self._lib_path)))
        self._ptr = self._lib.legatum_vec_new(
            num_envs, seed, width, height, turn_limit
        )
        if not self._ptr:
            raise ValueError(
                f"legatum_vec_new failed (num_envs={num_envs} must be in 1..=4096)"
            )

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
            * self.max_height
            * self.max_width
            * self.spatial_channels
        )
        self._global_len = self.num_envs * self.num_players * self.global_dim
        self._reward_len = self.num_envs * self.num_players
        self._done_len = self.num_envs
        self._action_len = self.num_envs * self.num_players * self.action_dim
        self._has_v2_ext = hasattr(self._lib, "legatum_vec_mask_len")
        self.mask_len: int = (
            int(self._lib.legatum_vec_mask_len()) if self._has_v2_ext else MASK_LEN
        )
        self._masks_len = self.num_envs * self.num_players * self.mask_len

        self._bind_zero_copy_views()

    def _bind_zero_copy_views(self) -> None:
        self._sp_ptr = self._lib.legatum_vec_spatial_ptr(self._ptr)
        self._gl_ptr = self._lib.legatum_vec_global_ptr(self._ptr)
        self._rw_ptr = self._lib.legatum_vec_reward_ptr(self._ptr)
        self._dn_ptr = self._lib.legatum_vec_done_ptr(self._ptr)
        if self._has_v2_ext:
            self._mk_ptr = self._lib.legatum_vec_masks_ptr(self._ptr)
            self._ct_ptr = (
                self._lib.legatum_vec_city_tiles_ptr(self._ptr)
                if hasattr(self._lib, "legatum_vec_city_tiles_ptr")
                else None
            )
            self._ut_ptr = (
                self._lib.legatum_vec_unit_tiles_ptr(self._ptr)
                if hasattr(self._lib, "legatum_vec_unit_tiles_ptr")
                else None
            )
            self._al_ptr = self._lib.legatum_vec_alive_ptr(self._ptr)
            self._lw_ptr = self._lib.legatum_vec_last_winners_ptr(self._ptr)
            self._lr_ptr = self._lib.legatum_vec_last_ranks_ptr(self._ptr)
            self._lt_ptr = self._lib.legatum_vec_last_turns_ptr(self._ptr)
        else:
            self._mk_ptr = None
            self._ct_ptr = None
            self._ut_ptr = None
            self._al_ptr = None
            self._lw_ptr = None
            self._lr_ptr = None
            self._lt_ptr = None

        self.spatial_addr: int = ctypes.addressof(self._sp_ptr.contents)
        self.global_addr: int = ctypes.addressof(self._gl_ptr.contents)
        self.reward_addr: int = ctypes.addressof(self._rw_ptr.contents)
        self.done_addr: int = ctypes.addressof(self._dn_ptr.contents)

        self._spatial_buf: Any = (ctypes.c_float * self._spatial_len).from_address(
            self.spatial_addr
        )
        self._global_buf: Any = (ctypes.c_float * self._global_len).from_address(
            self.global_addr
        )
        self._reward_buf: Any = (ctypes.c_float * self._reward_len).from_address(
            self.reward_addr
        )
        self._done_buf: Any = (ctypes.c_uint8 * self._done_len).from_address(
            self.done_addr
        )

        # Standard-library zero-copy memoryviews; explicitly released in close()
        # before legatum_vec_free() so any post-close access raises ValueError.
        self._spatial_mv: Optional[memoryview] = (
            memoryview(self._spatial_buf).cast("B").cast("f")
        )
        self._global_mv: Optional[memoryview] = (
            memoryview(self._global_buf).cast("B").cast("f")
        )
        self._reward_mv: Optional[memoryview] = (
            memoryview(self._reward_buf).cast("B").cast("f")
        )
        self._done_mv: Optional[memoryview] = memoryview(self._done_buf).cast("B")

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

    def set_seat_modes(self, modes: Any) -> None:
        """Set per-seat controller modes (`[num_envs, 6]` uint8: 0=neural, 1=hard_scripted, 2=hard_full)."""
        self._ensure_open()
        if not self._has_v2_ext:
            raise RuntimeError("Loaded liblegatum_rl does not support legatum_vec_set_seat_modes")
        expected = self.num_envs * self.num_players
        if _np is not None and isinstance(modes, _np.ndarray):
            arr = _np.ascontiguousarray(modes, dtype=_np.uint8)
            if arr.size != expected:
                raise ValueError(f"Expected {expected} seat modes, got {arr.size}")
            ptr = arr.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8))
            rc = self._lib.legatum_vec_set_seat_modes(self._ptr, ptr, arr.size)
        else:
            flat = [int(x) for x in modes]
            if len(flat) != expected:
                raise ValueError(f"Expected {expected} seat modes, got {len(flat)}")
            buf = (ctypes.c_uint8 * expected)(*flat)
            rc = self._lib.legatum_vec_set_seat_modes(self._ptr, buf, expected)
        if rc != 0:
            raise ValueError(f"legatum_vec_set_seat_modes failed (rc={rc})")

    def step(self, actions: Any = None) -> None:
        """Step all environments by one turn.

        `actions` may be:
        - `None`: Rust deterministically samples masked legal actions.
        - A `ctypes.Array` of `c_int32` of exact length `num_envs * 6 * action_dim`.
        - A contiguous `numpy.ndarray` (`int32`) or `torch.Tensor` (`int32`) of exact size.
        """
        self._ensure_open()
        if actions is None:
            rc = self._lib.legatum_vec_step(self._ptr, None, 0)
        elif isinstance(actions, ctypes.Array):
            rc = self._lib.legatum_vec_step(self._ptr, actions, len(actions))
        elif _np is not None and isinstance(actions, _np.ndarray):
            arr = _np.ascontiguousarray(actions, dtype=_np.int32)
            ptr = arr.ctypes.data_as(ctypes.POINTER(ctypes.c_int32))
            rc = self._lib.legatum_vec_step(self._ptr, ptr, arr.size)
        elif _torch is not None and isinstance(actions, _torch.Tensor):
            t = actions.contiguous().to(dtype=_torch.int32)
            ptr = ctypes.cast(t.data_ptr(), ctypes.POINTER(ctypes.c_int32))
            rc = self._lib.legatum_vec_step(self._ptr, ptr, t.numel())
        else:
            flat = (ctypes.c_int32 * len(actions))(*actions)
            rc = self._lib.legatum_vec_step(self._ptr, flat, len(flat))

        if rc != 0:
            raise ValueError(
                f"legatum_vec_step failed (rc={rc}); expected actions_len={self._action_len}"
            )

    @property
    def spatial_mv(self) -> memoryview:
        self._ensure_open()
        assert self._spatial_mv is not None
        return self._spatial_mv

    @property
    def global_mv(self) -> memoryview:
        self._ensure_open()
        assert self._global_mv is not None
        return self._global_mv

    @property
    def reward_mv(self) -> memoryview:
        self._ensure_open()
        assert self._reward_mv is not None
        return self._reward_mv

    @property
    def done_mv(self) -> memoryview:
        self._ensure_open()
        assert self._done_mv is not None
        return self._done_mv

    def spatial_view(self) -> memoryview:
        return self.spatial_mv

    def global_view(self) -> memoryview:
        return self.global_mv

    def reward_view(self) -> memoryview:
        return self.reward_mv

    def done_view(self) -> memoryview:
        return self.done_mv

    @property
    def spatial_np(self) -> Any:
        """Owned NumPy copy `[N, 6, 32, 48, 32]` (safe across `close()`)."""
        self._ensure_open()
        if _np is None:
            return None
        return (
            _np.ctypeslib.as_array(self._sp_ptr, shape=(self._spatial_len,))
            .reshape(
                self.num_envs,
                self.num_players,
                self.max_height,
                self.max_width,
                self.spatial_channels,
            )
            .copy()
        )

    @property
    def global_np(self) -> Any:
        """Owned NumPy copy `[N, 6, 192]` (safe across `close()`)."""
        self._ensure_open()
        if _np is None:
            return None
        return (
            _np.ctypeslib.as_array(self._gl_ptr, shape=(self._global_len,))
            .reshape(self.num_envs, self.num_players, self.global_dim)
            .copy()
        )

    @property
    def reward_np(self) -> Any:
        """Owned NumPy copy `[N, 6]` (safe across `close()`)."""
        self._ensure_open()
        if _np is None:
            return None
        return (
            _np.ctypeslib.as_array(self._rw_ptr, shape=(self._reward_len,))
            .reshape(self.num_envs, self.num_players)
            .copy()
        )

    @property
    def done_np(self) -> Any:
        """Owned NumPy copy `[N]` (safe across `close()`)."""
        self._ensure_open()
        if _np is None:
            return None
        return _np.ctypeslib.as_array(self._dn_ptr, shape=(self._done_len,)).copy()

    @property
    def masks_np(self) -> Any:
        """Owned NumPy copy `[N, 6, 526]` uint8 exact legality masks."""
        self._ensure_open()
        if _np is None or self._mk_ptr is None:
            return None
        return (
            _np.ctypeslib.as_array(self._mk_ptr, shape=(self._masks_len,))
            .reshape(self.num_envs, self.num_players, self.mask_len)
            .copy()
        )

    @property
    def city_tiles_np(self) -> Any:
        """Owned NumPy copy `[N, 6, 16]` int32 flat city tile indices (`-1` if empty)."""
        self._ensure_open()
        if _np is None or self._ct_ptr is None:
            return None
        return (
            _np.ctypeslib.as_array(
                self._ct_ptr, shape=(self.num_envs * self.num_players * MAX_CITIES,)
            )
            .reshape(self.num_envs, self.num_players, MAX_CITIES)
            .copy()
        )

    @property
    def unit_tiles_np(self) -> Any:
        """Owned NumPy copy `[N, 6, 32]` int32 flat unit tile indices (`-1` if empty)."""
        self._ensure_open()
        if _np is None or self._ut_ptr is None:
            return None
        return (
            _np.ctypeslib.as_array(
                self._ut_ptr, shape=(self.num_envs * self.num_players * MAX_UNITS,)
            )
            .reshape(self.num_envs, self.num_players, MAX_UNITS)
            .copy()
        )

    @property
    def alive_np(self) -> Any:
        """Owned NumPy copy `[N, 6]` uint8 alive flags."""
        self._ensure_open()
        if _np is None or self._al_ptr is None:
            return None
        return (
            _np.ctypeslib.as_array(self._al_ptr, shape=(self._reward_len,))
            .reshape(self.num_envs, self.num_players)
            .copy()
        )

    @property
    def last_winners_np(self) -> Any:
        """Owned NumPy copy `[N, 6]` uint8 winner flags for most recent completed episode."""
        self._ensure_open()
        if _np is None or self._lw_ptr is None:
            return None
        return (
            _np.ctypeslib.as_array(self._lw_ptr, shape=(self._reward_len,))
            .reshape(self.num_envs, self.num_players)
            .copy()
        )

    @property
    def last_ranks_np(self) -> Any:
        """Owned NumPy copy `[N, 6]` uint8 VP ranks (1..=6) for most recent completed episode."""
        self._ensure_open()
        if _np is None or self._lr_ptr is None:
            return None
        return (
            _np.ctypeslib.as_array(self._lr_ptr, shape=(self._reward_len,))
            .reshape(self.num_envs, self.num_players)
            .copy()
        )

    @property
    def last_turns_np(self) -> Any:
        """Owned NumPy copy `[N]` uint32 turn count of most recent completed episode."""
        self._ensure_open()
        if _np is None or self._lt_ptr is None:
            return None
        return _np.ctypeslib.as_array(self._lt_ptr, shape=(self._done_len,)).copy()

    @property
    def spatial_torch(self) -> Any:
        """Owned PyTorch tensor `[N, 6, 32, 48, 32]` (safe across `close()`)."""
        if _torch is None or _np is None:
            return None
        return _torch.from_numpy(self.spatial_np)

    @property
    def global_torch(self) -> Any:
        """Owned PyTorch tensor `[N, 6, 192]` (safe across `close()`)."""
        if _torch is None or _np is None:
            return None
        return _torch.from_numpy(self.global_np)

    @property
    def reward_torch(self) -> Any:
        """Owned PyTorch tensor `[N, 6]` (safe across `close()`)."""
        if _torch is None or _np is None:
            return None
        return _torch.from_numpy(self.reward_np)

    @property
    def done_torch(self) -> Any:
        """Owned PyTorch tensor `[N]` (safe across `close()`)."""
        if _torch is None or _np is None:
            return None
        return _torch.from_numpy(self.done_np)

    def _ensure_open(self) -> None:
        if not self._ptr:
            raise RuntimeError("LegatumVecEnv has already been closed")

    def close(self) -> None:
        if getattr(self, "_ptr", None):
            # Release memoryviews and drop raw buffer references BEFORE freeing Rust memory
            # so any held memoryview raises ValueError instead of reading freed memory.
            for attr in ("_spatial_mv", "_global_mv", "_reward_mv", "_done_mv"):
                mv = getattr(self, attr, None)
                if mv is not None:
                    mv.release()
                    setattr(self, attr, None)
            for attr in (
                "_spatial_buf",
                "_global_buf",
                "_reward_buf",
                "_done_buf",
                "_sp_ptr",
                "_gl_ptr",
                "_rw_ptr",
                "_dn_ptr",
                "_mk_ptr",
                "_ct_ptr",
                "_ut_ptr",
                "_al_ptr",
                "_lw_ptr",
                "_lr_ptr",
                "_lt_ptr",
            ):
                setattr(self, attr, None)
            self._lib.legatum_vec_free(self._ptr)
            self._ptr = None

    def __enter__(self) -> "LegatumVecEnv":
        return self

    def __exit__(self, exc_type: Any, exc: Any, tb: Any) -> None:
        self.close()

    def __del__(self) -> None:
        self.close()
