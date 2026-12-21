#!/usr/bin/env python3
"""Behavior Cloning + Value Net trainer and shard I/O for Legatum RL (Spike 3).

Aligned to SCHEMA_VERSION = 2 (`crates/rl/src/{encoder,action}.rs`, PR #2314):
- Spatial obs:  [N, 32, 48, 32] (float32, row-major H=32, W=48, C=32)
- Global obs:   [N, 192]        (float32)
- Research:     mask [N, 50],      target [N]
- City Economy: mask [N, 16, 8],   target [N, 16]
- Diplomacy:    mask [N, 7, 4],    target [N, 7]
- Unit Tactics: mask [N, 32, 10],  target [N, 32]
- Value:        win_label [N]      (float32)
- Grouping:     game_id [N]        (uint64) for leak-free train/val splits
"""

from __future__ import annotations

import argparse
import json
import math
import random
import struct
import sys
import time
import zlib
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

_THIS_DIR = Path(__file__).resolve().parent
if str(_THIS_DIR) not in sys.path:
    sys.path.insert(0, str(_THIS_DIR))

from model import (  # noqa: E402
    CITY_ACTIONS,
    DIPLO_ACTIONS,
    GLOBAL_DIM,
    MAP_HEIGHT,
    MAP_WIDTH,
    MAX_CITIES,
    MAX_RIVALS,
    MAX_UNITS,
    RESEARCH_ACTIONS,
    SCHEMA_VERSION,
    SPATIAL_C,
    TORCH_AVAILABLE,
    UNIT_ACTIONS,
    ModelConfig,
    export_quantized_weights,
    masked_cross_entropy,
    masked_top1_accuracy,
)

try:
    import numpy as np

    NUMPY_AVAILABLE = True
except ImportError:  # pragma: no cover - exercised when numpy is absent
    np = None  # type: ignore[assignment]
    NUMPY_AVAILABLE = False

if TORCH_AVAILABLE:
    import torch
    import torch.nn.functional as F
    from torch.utils.data import DataLoader, Dataset
    from model import LegatumPolicyValueNet

LBC_MAGIC = b"LBC2"
LBC_VERSION = 2


@dataclass
class ShardHeader:
    """Metadata header for a `.lbc` v2 transition shard."""

    version: int = LBC_VERSION
    schema_version: int = SCHEMA_VERSION
    num_samples: int = 0
    map_height: int = MAP_HEIGHT
    map_width: int = MAP_WIDTH
    spatial_c: int = SPATIAL_C
    global_dim: int = GLOBAL_DIM
    research_actions: int = RESEARCH_ACTIONS
    max_cities: int = MAX_CITIES
    city_actions: int = CITY_ACTIONS
    max_rivals: int = MAX_RIVALS
    diplo_actions: int = DIPLO_ACTIONS
    max_units: int = MAX_UNITS
    unit_actions: int = UNIT_ACTIONS
    compressed: bool = True

    def validate(self) -> None:
        if self.version != LBC_VERSION:
            raise ValueError(f"Unsupported .lbc version {self.version}; expected {LBC_VERSION}")
        if self.schema_version != SCHEMA_VERSION:
            raise ValueError(
                f"Unsupported schema_version {self.schema_version}; expected {SCHEMA_VERSION}"
            )
        if (
            self.map_height != MAP_HEIGHT
            or self.map_width != MAP_WIDTH
            or self.spatial_c != SPATIAL_C
            or self.global_dim != GLOBAL_DIM
            or self.research_actions != RESEARCH_ACTIONS
            or self.max_cities != MAX_CITIES
            or self.city_actions != CITY_ACTIONS
            or self.max_rivals != MAX_RIVALS
            or self.diplo_actions != DIPLO_ACTIONS
            or self.max_units != MAX_UNITS
            or self.unit_actions != UNIT_ACTIONS
        ):
            raise ValueError(f"ShardHeader dimensions do not match SCHEMA_VERSION {SCHEMA_VERSION}: {self}")

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> "ShardHeader":
        hdr = cls(**data)
        hdr.validate()
        return hdr


def _flatten_values(seq: Any) -> List[Any]:
    """Recursively flatten nested Python sequences (or numpy arrays) to a 1D list."""
    if NUMPY_AVAILABLE and isinstance(seq, np.ndarray):
        return seq.reshape(-1).tolist()
    if isinstance(seq, (list, tuple)):
        out: List[Any] = []
        for item in seq:
            if isinstance(item, (list, tuple)):
                out.extend(_flatten_values(item))
            else:
                out.append(item)
        return out
    return [seq]


def _pack_array(values: Any, fmt_char: str) -> bytes:
    """Pack a sequence or ndarray into contiguous little-endian bytes."""
    if NUMPY_AVAILABLE and isinstance(values, np.ndarray):
        dtype_map = {"f": "<f4", "B": "<u1", "i": "<i4", "Q": "<u8"}
        return np.ascontiguousarray(values, dtype=dtype_map[fmt_char]).tobytes()
    flat = _flatten_values(values)
    if fmt_char == "B":
        return bytes(int(bool(v)) if isinstance(v, bool) else int(v) for v in flat)
    return struct.pack(f"<{len(flat)}{fmt_char}", *flat)


def write_lbc_shard(
    path: str | Path,
    shard: Dict[str, Any],
    header: ShardHeader,
) -> Path:
    """Write a transition shard in compact `.lbc` v2 binary format (stdlib-compatible).

    Required keys in ``shard``:
      spatial, global_obs (or global),
      mask_research, mask_economy, mask_diplomacy, mask_tactics,
      target_research, target_economy, target_diplomacy, target_tactics,
      win_label, game_id
    """
    header.validate()
    out_path = Path(path)
    out_path.parent.mkdir(parents=True, exist_ok=True)

    global_arr = shard["global_obs"] if "global_obs" in shard else shard["global"]

    n = header.num_samples
    expected_counts = [
        ("spatial", shard["spatial"], "f", n * header.map_height * header.map_width * header.spatial_c),
        ("global_obs", global_arr, "f", n * header.global_dim),
        ("mask_research", shard["mask_research"], "B", n * header.research_actions),
        ("mask_economy", shard["mask_economy"], "B", n * header.max_cities * header.city_actions),
        ("mask_diplomacy", shard["mask_diplomacy"], "B", n * header.max_rivals * header.diplo_actions),
        ("mask_tactics", shard["mask_tactics"], "B", n * header.max_units * header.unit_actions),
        ("target_research", shard["target_research"], "i", n),
        ("target_economy", shard["target_economy"], "i", n * header.max_cities),
        ("target_diplomacy", shard["target_diplomacy"], "i", n * header.max_rivals),
        ("target_tactics", shard["target_tactics"], "i", n * header.max_units),
        ("win_label", shard["win_label"], "f", n),
        ("game_id", shard["game_id"], "Q", n),
    ]

    item_sizes = {"f": 4, "B": 1, "i": 4, "Q": 8}
    chunks: List[bytes] = []
    for name, arr, fmt, expected_len in expected_counts:
        packed = _pack_array(arr, fmt)
        expected_bytes = expected_len * item_sizes[fmt]
        if len(packed) != expected_bytes:
            raise ValueError(
                f"Field {name!r} byte length mismatch: got {len(packed)}, expected {expected_bytes}"
            )
        chunks.append(packed)

    payload = b"".join(chunks)
    if header.compressed:
        payload = zlib.compress(payload, level=3)

    header_bytes = json.dumps(header.to_dict(), separators=(",", ":")).encode("utf-8")
    with out_path.open("wb") as f:
        f.write(LBC_MAGIC)
        f.write(struct.pack("<I", len(header_bytes)))
        f.write(header_bytes)
        f.write(payload)

    return out_path


def _reshape_list(flat: Sequence[Any], shape: Tuple[int, ...]) -> Any:
    """Reshape a flat sequence into nested Python lists when NumPy is absent."""
    if len(shape) == 1:
        return list(flat)
    stride = 1
    for dim in shape[1:]:
        stride *= dim
    return [
        _reshape_list(flat[i * stride : (i + 1) * stride], shape[1:])
        for i in range(shape[0])
    ]


def read_lbc_shard(
    path: str | Path,
    as_numpy: Optional[bool] = None,
) -> Tuple[ShardHeader, Dict[str, Any]]:
    """Read a `.lbc` v2 transition shard (NumPy zero-copy or stdlib fallback)."""
    use_np = NUMPY_AVAILABLE if as_numpy is None else as_numpy
    if use_np and not NUMPY_AVAILABLE:
        raise ImportError("NumPy requested (as_numpy=True) but numpy is not installed.")

    raw_bytes = Path(path).read_bytes()
    if len(raw_bytes) < 8 or raw_bytes[:4] != LBC_MAGIC:
        raise ValueError(f"Invalid .lbc v2 shard magic in {path} (expected {LBC_MAGIC!r})")

    header_len = struct.unpack("<I", raw_bytes[4:8])[0]
    header_end = 8 + header_len
    if header_end > len(raw_bytes):
        raise ValueError(f"Truncated .lbc header in {path}")

    header = ShardHeader.from_dict(json.loads(raw_bytes[8:header_end].decode("utf-8")))

    payload = raw_bytes[header_end:]
    if header.compressed:
        payload = zlib.decompress(payload)

    n = header.num_samples
    specs: List[Tuple[str, str, Tuple[int, ...]]] = [
        ("spatial", "f", (n, header.map_height, header.map_width, header.spatial_c)),
        ("global_obs", "f", (n, header.global_dim)),
        ("mask_research", "B", (n, header.research_actions)),
        ("mask_economy", "B", (n, header.max_cities, header.city_actions)),
        ("mask_diplomacy", "B", (n, header.max_rivals, header.diplo_actions)),
        ("mask_tactics", "B", (n, header.max_units, header.unit_actions)),
        ("target_research", "i", (n,)),
        ("target_economy", "i", (n, header.max_cities)),
        ("target_diplomacy", "i", (n, header.max_rivals)),
        ("target_tactics", "i", (n, header.max_units)),
        ("win_label", "f", (n,)),
        ("game_id", "Q", (n,)),
    ]

    item_sizes = {"f": 4, "B": 1, "i": 4, "Q": 8}
    np_dtypes = {"f": np.float32, "B": np.bool_, "i": np.int64, "Q": np.uint64} if use_np else {}
    np_wire_dtypes = {"f": "<f4", "B": "<u1", "i": "<i4", "Q": "<u8"} if use_np else {}

    offset = 0
    out: Dict[str, Any] = {}
    for name, fmt, shape in specs:
        count = 1
        for dim in shape:
            count *= dim
        nbytes = count * item_sizes[fmt]
        if offset + nbytes > len(payload):
            raise ValueError(f"Truncated .lbc payload reading field {name!r}")
        chunk = payload[offset : offset + nbytes]
        offset += nbytes

        if use_np:
            arr = np.frombuffer(chunk, dtype=np_wire_dtypes[fmt]).reshape(shape)
            out[name] = arr.astype(np_dtypes[fmt], copy=True)
        else:
            if fmt == "B":
                vals: Sequence[Any] = [bool(b) for b in chunk]
            else:
                vals = struct.unpack(f"<{count}{fmt}", chunk)
            out[name] = _reshape_list(vals, shape)

    return header, out


def read_npz_shard(path: str | Path) -> Tuple[ShardHeader, Dict[str, Any]]:
    """Read a `.npz` transition shard matching SCHEMA_VERSION = 2."""
    if not NUMPY_AVAILABLE:
        raise ImportError("NumPy is required to read .npz shards.")
    with np.load(path) as data:
        if "game_id" not in data:
            raise ValueError(f"Shard {path} is missing required 'game_id' (uint64) array")
        spatial = np.asarray(data["spatial"], dtype=np.float32)
        global_key = "global_obs" if "global_obs" in data else "global"
        global_obs = np.asarray(data[global_key], dtype=np.float32)

        mask_research = np.asarray(data["mask_research"], dtype=np.bool_)
        mask_economy = np.asarray(data["mask_economy"], dtype=np.bool_)
        mask_diplomacy = np.asarray(data["mask_diplomacy"], dtype=np.bool_)
        mask_tactics = np.asarray(data["mask_tactics"], dtype=np.bool_)

        target_research = np.asarray(data["target_research"], dtype=np.int64)
        target_economy = np.asarray(data["target_economy"], dtype=np.int64)
        target_diplomacy = np.asarray(data["target_diplomacy"], dtype=np.int64)
        target_tactics = np.asarray(data["target_tactics"], dtype=np.int64)
        win_label = np.asarray(data["win_label"], dtype=np.float32)
        game_id = np.asarray(data["game_id"], dtype=np.uint64)

    header = ShardHeader(
        num_samples=int(spatial.shape[0]),
        map_height=int(spatial.shape[1]),
        map_width=int(spatial.shape[2]),
        spatial_c=int(spatial.shape[3]),
        global_dim=int(global_obs.shape[1]),
        research_actions=int(mask_research.shape[1]),
        max_cities=int(mask_economy.shape[1]),
        city_actions=int(mask_economy.shape[2]),
        max_rivals=int(mask_diplomacy.shape[1]),
        diplo_actions=int(mask_diplomacy.shape[2]),
        max_units=int(mask_tactics.shape[1]),
        unit_actions=int(mask_tactics.shape[2]),
        compressed=True,
    )
    header.validate()
    return header, {
        "spatial": spatial,
        "global_obs": global_obs,
        "mask_research": mask_research,
        "mask_economy": mask_economy,
        "mask_diplomacy": mask_diplomacy,
        "mask_tactics": mask_tactics,
        "target_research": target_research,
        "target_economy": target_economy,
        "target_diplomacy": target_diplomacy,
        "target_tactics": target_tactics,
        "win_label": win_label,
        "game_id": game_id,
    }


def read_lbc_header(path: str | Path) -> ShardHeader:
    """Read only the JSON metadata header from a `.lbc` v2 shard."""
    with Path(path).open("rb") as f:
        magic = f.read(4)
        if len(magic) < 4 or magic != LBC_MAGIC:
            raise ValueError(f"Invalid .lbc v2 shard magic in {path} (expected {LBC_MAGIC!r})")
        len_bytes = f.read(4)
        if len(len_bytes) < 4:
            raise ValueError(f"Truncated .lbc header length in {path}")
        header_len = struct.unpack("<I", len_bytes)[0]
        raw_hdr = f.read(header_len)
        if len(raw_hdr) < header_len:
            raise ValueError(f"Truncated .lbc header in {path}")
        return ShardHeader.from_dict(json.loads(raw_hdr.decode("utf-8")))


def load_shard_files(
    paths: Sequence[Path],
    spatial_fp16: bool = False,
) -> Tuple[ShardHeader, Dict[str, Any]]:
    """Load and merge one or more `.lbc` or `.npz` shards (requires NumPy).

    When all inputs are `.lbc` shards, pre-allocates the output arrays from shard
    headers and streams each shard directly into its slice, avoiding the 2x peak
    RAM spike of `np.concatenate`. Setting `spatial_fp16=True` stores the spatial
    tensor in `float16` in RAM (halving memory usage for 1,000+ game runs).
    """
    if not NUMPY_AVAILABLE:
        raise ImportError("NumPy is required to concatenate training shards.")
    if not paths:
        raise ValueError("No shard files provided.")

    spatial_dtype = np.float16 if spatial_fp16 else np.float32

    if all(p.suffix == ".lbc" for p in paths):
        headers = [read_lbc_header(p) for p in paths]
        ref = headers[0]
        total_n = sum(h.num_samples for h in headers)
        has_tiles = all(Path(f"{p}.tiles").is_file() for p in paths)
        merged: Dict[str, Any] = {
            "spatial": np.empty(
                (total_n, ref.map_height, ref.map_width, ref.spatial_c),
                dtype=spatial_dtype,
            ),
            "global_obs": np.empty((total_n, ref.global_dim), dtype=np.float32),
            "mask_research": np.empty((total_n, ref.research_actions), dtype=np.bool_),
            "mask_economy": np.empty((total_n, ref.max_cities, ref.city_actions), dtype=np.bool_),
            "mask_diplomacy": np.empty((total_n, ref.max_rivals, ref.diplo_actions), dtype=np.bool_),
            "mask_tactics": np.empty((total_n, ref.max_units, ref.unit_actions), dtype=np.bool_),
            "target_research": np.empty((total_n,), dtype=np.int64),
            "target_economy": np.empty((total_n, ref.max_cities), dtype=np.int64),
            "target_diplomacy": np.empty((total_n, ref.max_rivals), dtype=np.int64),
            "target_tactics": np.empty((total_n, ref.max_units), dtype=np.int64),
            "win_label": np.empty((total_n,), dtype=np.float32),
            "game_id": np.empty((total_n,), dtype=np.uint64),
        }
        if has_tiles:
            merged["city_tiles"] = np.empty((total_n, ref.max_cities), dtype=np.int16)
            merged["unit_tiles"] = np.empty((total_n, ref.max_units), dtype=np.int16)
        cursor = 0
        for p in paths:
            h, d = read_lbc_shard(p, as_numpy=True)
            end = cursor + h.num_samples
            for k, arr in d.items():
                if k == "spatial" and spatial_fp16:
                    merged[k][cursor:end] = arr.astype(np.float16, copy=False)
                else:
                    merged[k][cursor:end] = arr
            if has_tiles:
                raw_t = np.fromfile(Path(f"{p}.tiles"), dtype="<i2").reshape(
                    h.num_samples, ref.max_cities + ref.max_units
                )
                merged["city_tiles"][cursor:end] = raw_t[:, : ref.max_cities]
                merged["unit_tiles"][cursor:end] = raw_t[:, ref.max_cities :]
            del d
            cursor = end
        total_header = ShardHeader(**{**ref.to_dict(), "num_samples": total_n})
        total_header.validate()
        return total_header, merged

    headers = []
    shards: List[Dict[str, Any]] = []
    for p in paths:
        if p.suffix == ".npz":
            h, d = read_npz_shard(p)
        elif p.suffix == ".lbc":
            h, d = read_lbc_shard(p, as_numpy=True)
        else:
            raise ValueError(f"Unsupported shard extension: {p}")
        if spatial_fp16:
            d["spatial"] = d["spatial"].astype(np.float16, copy=False)
        headers.append(h)
        shards.append(d)

    ref = headers[0]
    merged = {k: np.concatenate([s[k] for s in shards], axis=0) for k in shards[0]}
    total_header = ShardHeader(**{**ref.to_dict(), "num_samples": int(merged["spatial"].shape[0])})
    total_header.validate()
    return total_header, merged


def split_indices_by_game_id(
    game_ids: Sequence[int],
    val_split: float = 0.15,
    seed: int = 42,
) -> Tuple[List[int], List[int]]:
    """Split transition indices strictly by `game_id` so no match crosses train/val.

    Raises ``ValueError`` if fewer than 2 distinct games are present or if
    ``val_split`` is not in ``(0, 1)``.
    """
    if not (0.0 < val_split < 1.0):
        raise ValueError(f"val_split must be in (0, 1), got {val_split}")

    ids = [int(g) for g in game_ids]
    unique_games = sorted(set(ids))
    if len(unique_games) < 2:
        raise ValueError(
            f"Need at least 2 distinct game_ids for a leak-free train/val split; "
            f"got {len(unique_games)} distinct game(s) across {len(ids)} transition(s)."
        )

    rng = random.Random(seed)
    shuffled_games = list(unique_games)
    rng.shuffle(shuffled_games)

    n_val_games = max(1, min(len(shuffled_games) - 1, int(round(len(shuffled_games) * val_split))))
    val_games = set(shuffled_games[:n_val_games])

    train_idx = [i for i, gid in enumerate(ids) if gid not in val_games]
    val_idx = [i for i, gid in enumerate(ids) if gid in val_games]
    return train_idx, val_idx


def compute_brier_score(probs: Sequence[float], labels: Sequence[float]) -> float:
    """Mean squared error between predicted win probabilities and labels."""
    if not probs:
        return 0.0
    if len(probs) != len(labels):
        raise ValueError("probs and labels must have the same length")
    return sum((float(p) - float(y)) ** 2 for p, y in zip(probs, labels)) / len(probs)


def compute_roc_auc(scores: Sequence[float], labels: Sequence[float]) -> Optional[float]:
    """Compute binary ROC-AUC on decisive labels (excluding 0.5 draws) via Mann-Whitney U."""
    if len(scores) != len(labels) or not scores:
        return None
    pairs = sorted(
        (
            (float(s), 1 if float(y) > 0.5 else 0)
            for s, y in zip(scores, labels)
            if abs(float(y) - 0.5) > 1e-6
        ),
        key=lambda x: x[0],
    )
    n_pos = sum(y for _, y in pairs)
    n_neg = len(pairs) - n_pos
    if n_pos == 0 or n_neg == 0:
        return None

    rank_sum_pos = 0.0
    i = 0
    n = len(pairs)
    while i < n:
        j = i
        while j + 1 < n and pairs[j + 1][0] == pairs[i][0]:
            j += 1
        avg_rank = 0.5 * (i + j) + 1.0
        for k in range(i, j + 1):
            if pairs[k][1] == 1:
                rank_sum_pos += avg_rank
        i = j + 1

    u_stat = rank_sum_pos - (n_pos * (n_pos + 1)) / 2.0
    return u_stat / (n_pos * n_neg)


def make_synthetic_shard_stdlib(
    num_samples: int = 8,
    num_games: int = 4,
    seed: int = 42,
    compressed: bool = True,
) -> Tuple[ShardHeader, Dict[str, Any]]:
    """Build a small deterministic v2 shard using pure stdlib (for tests without numpy)."""
    rng = random.Random(seed)
    header = ShardHeader(num_samples=num_samples, compressed=compressed)
    spatial = [
        [
            [[round(rng.uniform(-1.0, 1.0), 3) for _ in range(SPATIAL_C)] for _ in range(MAP_WIDTH)]
            for _ in range(MAP_HEIGHT)
        ]
        for _ in range(num_samples)
    ]
    global_obs = [
        [round(rng.uniform(-1.0, 1.0), 3) for _ in range(GLOBAL_DIM)] for _ in range(num_samples)
    ]

    mask_research = [[False] * RESEARCH_ACTIONS for _ in range(num_samples)]
    target_research = []
    mask_economy = [[[False] * CITY_ACTIONS for _ in range(MAX_CITIES)] for _ in range(num_samples)]
    target_economy = []
    mask_diplomacy = [[[False] * DIPLO_ACTIONS for _ in range(MAX_RIVALS)] for _ in range(num_samples)]
    target_diplomacy = []
    mask_tactics = [[[False] * UNIT_ACTIONS for _ in range(MAX_UNITS)] for _ in range(num_samples)]
    target_tactics = []
    win_label = []
    game_id = []

    n_games = max(1, num_games)
    for i in range(num_samples):
        gid = 1000 + (i % n_games)
        game_id.append(gid)
        win_label.append(1.0 if gid % 2 == 0 else 0.0)

        if i % 4 == 3:
            target_research.append(-1)
        else:
            t = i % RESEARCH_ACTIONS
            for k in range(3):
                mask_research[i][(t + k) % RESEARCH_ACTIONS] = True
            target_research.append(t)

        eco_targets = []
        for c in range(MAX_CITIES):
            if c >= 3:
                eco_targets.append(-1)
            else:
                a = (i + c) % CITY_ACTIONS
                mask_economy[i][c][0] = True
                mask_economy[i][c][a] = True
                eco_targets.append(a)
        target_economy.append(eco_targets)

        dip_targets = []
        for r in range(MAX_RIVALS):
            if r == MAX_RIVALS - 1 and i % 2 == 0:
                dip_targets.append(-1)
            else:
                a = (i + r) % DIPLO_ACTIONS
                mask_diplomacy[i][r][0] = True
                mask_diplomacy[i][r][a] = True
                dip_targets.append(a)
        target_diplomacy.append(dip_targets)

        tac_targets = []
        for u in range(MAX_UNITS):
            if u >= 4:
                tac_targets.append(-1)
            else:
                a = (i + u) % UNIT_ACTIONS
                mask_tactics[i][u][0] = True
                mask_tactics[i][u][a] = True
                tac_targets.append(a)
        target_tactics.append(tac_targets)

    return header, {
        "spatial": spatial,
        "global_obs": global_obs,
        "mask_research": mask_research,
        "mask_economy": mask_economy,
        "mask_diplomacy": mask_diplomacy,
        "mask_tactics": mask_tactics,
        "target_research": target_research,
        "target_economy": target_economy,
        "target_diplomacy": target_diplomacy,
        "target_tactics": target_tactics,
        "win_label": win_label,
        "game_id": game_id,
    }


def make_synthetic_smoke_dataset(
    num_samples: int = 256,
    num_games: int = 16,
    seed: int = 7,
    config: Optional[ModelConfig] = None,
) -> Dict[str, Any]:
    """Generate a synthetic learnable v2 dataset (NumPy) for fast `--smoke-test`."""
    if not NUMPY_AVAILABLE:
        raise ImportError("NumPy is required for `--smoke-test` PyTorch training.")
    cfg = config or ModelConfig()
    rng = np.random.default_rng(seed)

    n_games = max(2, min(num_games, num_samples))
    game_id = (7_000_000 + (np.arange(num_samples, dtype=np.uint64) % n_games)).astype(np.uint64)
    win_label = (game_id % 2 == 0).astype(np.float32)

    spatial = rng.normal(
        0.0, 0.25, size=(num_samples, cfg.map_height, cfg.map_width, cfg.spatial_c)
    ).astype(np.float32)
    global_obs = rng.normal(0.0, 0.25, size=(num_samples, cfg.global_dim)).astype(np.float32)

    target_research = rng.integers(0, cfg.research_actions, size=(num_samples,), dtype=np.int64)
    target_economy = np.full((num_samples, cfg.max_cities), -1, dtype=np.int64)
    target_diplomacy = rng.integers(
        0, cfg.diplo_actions, size=(num_samples, cfg.max_rivals), dtype=np.int64
    )
    target_tactics = np.full((num_samples, cfg.max_units), -1, dtype=np.int64)

    # Populate 4 active city slots and 6 active unit slots per sample
    active_cities = 4
    active_units = 6
    target_economy[:, :active_cities] = rng.integers(
        0, cfg.city_actions, size=(num_samples, active_cities), dtype=np.int64
    )
    target_tactics[:, :active_units] = rng.integers(
        0, cfg.unit_actions, size=(num_samples, active_units), dtype=np.int64
    )

    mask_research = np.zeros((num_samples, cfg.research_actions), dtype=np.bool_)
    mask_economy = np.zeros((num_samples, cfg.max_cities, cfg.city_actions), dtype=np.bool_)
    mask_diplomacy = np.zeros((num_samples, cfg.max_rivals, cfg.diplo_actions), dtype=np.bool_)
    mask_tactics = np.zeros((num_samples, cfg.max_units, cfg.unit_actions), dtype=np.bool_)

    idx = np.arange(num_samples)
    for offset in range(4):
        mask_research[idx, (target_research + offset) % cfg.research_actions] = True

    for c in range(active_cities):
        mask_economy[:, c, 0] = True
        mask_economy[idx, c, target_economy[:, c]] = True
        mask_economy[idx, c, (target_economy[:, c] + 1) % cfg.city_actions] = True

    mask_diplomacy[:, :, 0] = True
    for r in range(cfg.max_rivals):
        mask_diplomacy[idx, r, target_diplomacy[:, r]] = True
        mask_diplomacy[idx, r, (target_diplomacy[:, r] + 1) % cfg.diplo_actions] = True

    for u in range(active_units):
        mask_tactics[:, u, 0] = True
        mask_tactics[idx, u, target_tactics[:, u]] = True
        mask_tactics[idx, u, (target_tactics[:, u] + 1) % cfg.unit_actions] = True

    # Inject clear signals so a small net converges quickly in smoke tests
    global_obs[idx, target_research] += 3.0
    for c in range(active_cities):
        global_obs[idx, 50 + c * cfg.city_actions + target_economy[:, c]] += 2.5
    for r in range(cfg.max_rivals):
        global_obs[idx, 130 + r * cfg.diplo_actions + target_diplomacy[:, r]] += 2.5
    for u in range(active_units):
        spatial[idx, :, :, (u * 5 + target_tactics[:, u]) % cfg.spatial_c] += 1.5
    global_obs[:, 185:190] += (win_label[:, None] * 2.0 - 1.0) * 2.5

    return {
        "spatial": spatial,
        "global_obs": global_obs,
        "mask_research": mask_research,
        "mask_economy": mask_economy,
        "mask_diplomacy": mask_diplomacy,
        "mask_tactics": mask_tactics,
        "target_research": target_research,
        "target_economy": target_economy,
        "target_diplomacy": target_diplomacy,
        "target_tactics": target_tactics,
        "win_label": win_label,
        "game_id": game_id,
    }


if TORCH_AVAILABLE:

    class TransitionDataset(Dataset):
        """In-memory tensor dataset backed by numpy arrays."""

        def __init__(self, data: Dict[str, Any], indices: Sequence[int]) -> None:
            self.data = data
            self.indices = list(indices)

        def __len__(self) -> int:
            return len(self.indices)

        def __getitem__(self, item: int) -> Dict[str, torch.Tensor]:
            i = self.indices[item]
            sp = self.data["spatial"][i]
            sp_t = torch.from_numpy(sp)
            if sp_t.dtype != torch.float32:
                sp_t = sp_t.float()
            item_dict = {
                "spatial": sp_t,
                "global_obs": torch.from_numpy(self.data["global_obs"][i]),
                "mask_research": torch.from_numpy(self.data["mask_research"][i]),
                "mask_economy": torch.from_numpy(self.data["mask_economy"][i]),
                "mask_diplomacy": torch.from_numpy(self.data["mask_diplomacy"][i]),
                "mask_tactics": torch.from_numpy(self.data["mask_tactics"][i]),
                "target_research": torch.tensor(self.data["target_research"][i], dtype=torch.long),
                "target_economy": torch.from_numpy(self.data["target_economy"][i]).long(),
                "target_diplomacy": torch.from_numpy(self.data["target_diplomacy"][i]).long(),
                "target_tactics": torch.from_numpy(self.data["target_tactics"][i]).long(),
                "win_label": torch.tensor(self.data["win_label"][i], dtype=torch.float32),
            }
            if "city_tiles" in self.data:
                item_dict["city_tiles"] = torch.from_numpy(self.data["city_tiles"][i]).to(torch.int32)
                item_dict["unit_tiles"] = torch.from_numpy(self.data["unit_tiles"][i]).to(torch.int32)
            return item_dict


def _resolve_amp_dtype(amp_arg: str, device: "torch.device") -> Optional["torch.dtype"]:
    if device.type != "cuda" or amp_arg == "off":
        return None
    if amp_arg == "bf16":
        return torch.bfloat16
    if amp_arg == "fp16":
        return torch.float16
    if hasattr(torch.cuda, "is_bf16_supported") and torch.cuda.is_bf16_supported():
        return torch.bfloat16
    return torch.float16


def _compute_batch_loss(
    outputs: Dict[str, "torch.Tensor"],
    batch: Dict[str, "torch.Tensor"],
    weights: Dict[str, float],
    value_activation: str,
) -> Tuple["torch.Tensor", Dict[str, float]]:
    loss_res = masked_cross_entropy(outputs["research"], batch["target_research"], batch["mask_research"])
    loss_eco = masked_cross_entropy(outputs["economy"], batch["target_economy"], batch["mask_economy"])
    loss_dip = masked_cross_entropy(outputs["diplomacy"], batch["target_diplomacy"], batch["mask_diplomacy"])
    loss_tac = masked_cross_entropy(outputs["tactics"], batch["target_tactics"], batch["mask_tactics"])

    win_y = batch["win_label"].float()
    if value_activation == "tanh":
        loss_val = F.mse_loss(outputs["value"].float(), win_y * 2.0 - 1.0)
    else:
        loss_val = F.binary_cross_entropy_with_logits(outputs["value_logit"].float(), win_y)

    total = (
        weights["research"] * loss_res
        + weights["economy"] * loss_eco
        + weights["diplomacy"] * loss_dip
        + weights["tactics"] * loss_tac
        + weights["value"] * loss_val
    )
    parts = {
        "total": float(total.detach().item()),
        "research": float(loss_res.detach().item()),
        "economy": float(loss_eco.detach().item()),
        "diplomacy": float(loss_dip.detach().item()),
        "tactics": float(loss_tac.detach().item()),
        "value": float(loss_val.detach().item()),
    }
    return total, parts


def evaluate(
    model: "LegatumPolicyValueNet",
    loader: "DataLoader",
    device: "torch.device",
    weights: Dict[str, float],
    amp_dtype: Optional["torch.dtype"],
) -> Dict[str, Any]:
    model.eval()
    loss_sum = 0.0
    n_batches = 0
    acc_counts: Dict[str, List[int]] = {
        "research": [0, 0],
        "economy": [0, 0],
        "diplomacy": [0, 0],
        "tactics": [0, 0],
    }
    all_probs: List[float] = []
    all_labels: List[float] = []

    with torch.no_grad():
        for batch in loader:
            batch = {k: v.to(device, non_blocking=True) for k, v in batch.items()}
            with torch.amp.autocast(device_type=device.type, dtype=amp_dtype, enabled=amp_dtype is not None):
                outputs = model(
                    batch["spatial"],
                    batch["global_obs"],
                    city_tiles=batch.get("city_tiles"),
                    unit_tiles=batch.get("unit_tiles"),
                )
            loss, _ = _compute_batch_loss(outputs, batch, weights, model.config.value_activation)
            loss_sum += float(loss.item())
            n_batches += 1

            for head in ("research", "economy", "diplomacy", "tactics"):
                c, t = masked_top1_accuracy(outputs[head], batch[f"target_{head}"], batch[f"mask_{head}"])
                acc_counts[head][0] += c
                acc_counts[head][1] += t

            probs = outputs["value"].float()
            if model.config.value_activation == "tanh":
                probs = (probs + 1.0) * 0.5
            all_probs.extend(probs.cpu().tolist())
            all_labels.extend(batch["win_label"].float().cpu().tolist())

    metrics: Dict[str, Any] = {
        "val_loss": round(loss_sum / max(n_batches, 1), 5),
        "val_brier": round(compute_brier_score(all_probs, all_labels), 5),
        "val_auc": (
            round(auc, 5)
            if (auc := compute_roc_auc(all_probs, all_labels)) is not None
            else None
        ),
    }
    for head, (c, t) in acc_counts.items():
        metrics[f"acc_{head}"] = round(c / t, 4) if t > 0 else None
    return metrics


def train(args: argparse.Namespace) -> Dict[str, Any]:
    if not TORCH_AVAILABLE or not NUMPY_AVAILABLE:
        raise ImportError(
            "Both PyTorch and NumPy are required to run BC training. "
            "Install them (`pip install torch numpy`) or run tools/rl/Legatum_BC_Colab.ipynb on Colab."
        )

    random.seed(args.seed)
    np.random.seed(args.seed)
    torch.manual_seed(args.seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(args.seed)

    device = torch.device(
        args.device if args.device != "auto" else ("cuda" if torch.cuda.is_available() else "cpu")
    )
    amp_dtype = _resolve_amp_dtype(args.amp, device)
    use_scaler = amp_dtype == torch.float16

    config = ModelConfig(
        value_activation=args.value_activation,
        trunk_channels=args.trunk_channels,
        num_res_blocks=args.num_res_blocks,
        entity_aligned=args.entity_aligned,
    )
    config.validate()

    if args.smoke_test:
        data = make_synthetic_smoke_dataset(num_samples=args.smoke_samples, seed=args.seed, config=config)
    else:
        shard_paths: List[Path] = []
        if args.shards:
            shard_paths.extend(Path(p) for p in args.shards)
        if args.data_dir:
            d = Path(args.data_dir)
            shard_paths.extend(sorted(d.glob("*.lbc")))
            shard_paths.extend(sorted(d.glob("*.npz")))
        if not shard_paths:
            raise ValueError("Provide --data-dir, --shards, or --smoke-test.")
        _, data = load_shard_files(shard_paths, spatial_fp16=args.spatial_fp16)

    train_idx, val_idx = split_indices_by_game_id(
        data["game_id"].tolist(),
        val_split=args.val_split,
        seed=args.seed,
    )

    train_loader = DataLoader(
        TransitionDataset(data, train_idx),
        batch_size=args.batch_size,
        shuffle=True,
        num_workers=args.num_workers,
        pin_memory=(device.type == "cuda"),
    )
    val_loader = DataLoader(
        TransitionDataset(data, val_idx),
        batch_size=args.batch_size,
        shuffle=False,
        num_workers=args.num_workers,
        pin_memory=(device.type == "cuda"),
    )

    model = LegatumPolicyValueNet(config).to(device)
    n_params = model.count_parameters()
    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=args.weight_decay)

    def lr_lambda(epoch: int) -> float:
        if args.warmup_epochs > 0 and epoch < args.warmup_epochs:
            return float(epoch + 1) / float(args.warmup_epochs)
        progress = (epoch - args.warmup_epochs) / max(1, args.epochs - args.warmup_epochs)
        return 0.05 + 0.95 * 0.5 * (1.0 + math.cos(math.pi * min(1.0, progress)))

    scheduler = torch.optim.lr_scheduler.LambdaLR(optimizer, lr_lambda=lr_lambda)
    scaler = torch.amp.GradScaler(device.type, enabled=use_scaler)

    weights = {
        "research": args.w_research,
        "economy": args.w_economy,
        "diplomacy": args.w_diplomacy,
        "tactics": args.w_tactics,
        "value": args.w_value,
    }

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    train_games = len(set(int(data["game_id"][i]) for i in train_idx))
    val_games = len(set(int(data["game_id"][i]) for i in val_idx))
    print(
        f"[train_bc] schema=v{SCHEMA_VERSION} device={device} amp={amp_dtype} params={n_params:,} "
        f"train={len(train_idx)} ({train_games} games) val={len(val_idx)} ({val_games} games) "
        f"epochs={args.epochs}"
    )

    best_val_loss = float("inf")
    best_epoch = 0
    epochs_no_improve = 0
    history: List[Dict[str, Any]] = []
    t0 = time.perf_counter()

    for epoch in range(1, args.epochs + 1):
        model.train()
        train_loss_sum = 0.0
        steps = 0
        for batch in train_loader:
            batch = {k: v.to(device, non_blocking=True) for k, v in batch.items()}
            optimizer.zero_grad(set_to_none=True)
            with torch.amp.autocast(device_type=device.type, dtype=amp_dtype, enabled=amp_dtype is not None):
                outputs = model(
                    batch["spatial"],
                    batch["global_obs"],
                    city_tiles=batch.get("city_tiles"),
                    unit_tiles=batch.get("unit_tiles"),
                )
                loss, _ = _compute_batch_loss(outputs, batch, weights, config.value_activation)

            if use_scaler:
                scaler.scale(loss).backward()
                scaler.unscale_(optimizer)
                torch.nn.utils.clip_grad_norm_(model.parameters(), args.grad_clip)
                scaler.step(optimizer)
                scaler.update()
            else:
                loss.backward()
                torch.nn.utils.clip_grad_norm_(model.parameters(), args.grad_clip)
                optimizer.step()

            train_loss_sum += float(loss.detach().item())
            steps += 1

        scheduler.step()
        val_metrics = evaluate(model, val_loader, device, weights, amp_dtype)
        row = {
            "epoch": epoch,
            "lr": round(optimizer.param_groups[0]["lr"], 7),
            "train_loss": round(train_loss_sum / max(steps, 1), 5),
            **val_metrics,
        }
        history.append(row)
        print(
            f"  epoch {epoch:02d}/{args.epochs:02d} | "
            f"train={row['train_loss']:.4f} val={row['val_loss']:.4f} | "
            f"acc(res={row['acc_research']}, eco={row['acc_economy']}, "
            f"dip={row['acc_diplomacy']}, tac={row['acc_tactics']}) | "
            f"brier={row['val_brier']:.4f} auc={row['val_auc']}",
            flush=True,
        )

        ckpt = {
            "epoch": epoch,
            "schema_version": SCHEMA_VERSION,
            "model_config": config.to_dict(),
            "model_state_dict": model.state_dict(),
            "metrics": row,
        }
        torch.save(ckpt, out_dir / "last.pt")
        if row["val_loss"] < best_val_loss:
            best_val_loss = row["val_loss"]
            best_epoch = epoch
            epochs_no_improve = 0
            torch.save(ckpt, out_dir / "best.pt")
        else:
            epochs_no_improve += 1
            if args.patience > 0 and epochs_no_improve >= args.patience:
                print(
                    f"[train_bc] early stopping at epoch {epoch} "
                    f"(best_epoch={best_epoch}, best_val_loss={best_val_loss:.5f})",
                    flush=True,
                )
                break

    elapsed = round(time.perf_counter() - t0, 2)
    summary: Dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "elapsed_sec": elapsed,
        "params": n_params,
        "device": str(device),
        "amp": str(amp_dtype),
        "train_games": train_games,
        "val_games": val_games,
        "best_epoch": best_epoch,
        "best_val_loss": best_val_loss,
        "history": history,
    }

    if args.export_int8:
        best_path = out_dir / "best.pt"
        if best_epoch == 0 or not best_path.exists():
            raise RuntimeError(
                "Cannot export INT8 weights: no finite validation loss produced a best.pt "
                f"checkpoint in this run (best_epoch={best_epoch}, path={best_path})."
            )
        best_ckpt = torch.load(best_path, map_location=device, weights_only=True)
        model.load_state_dict(best_ckpt["model_state_dict"])
        q_info = export_quantized_weights(model, out_dir / "policy_value_int8.lqw")
        summary["quantized_export"] = q_info
        print(
            f"[train_bc] exported INT8 weights (epoch {best_epoch}) -> {q_info['output_path']} "
            f"({q_info['quantized_bytes'] / 1e6:.2f} MB, {q_info['compression_ratio']}x)",
            flush=True,
        )

    (out_dir / "metrics.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    print(f"[train_bc] done in {elapsed}s; artifacts in {out_dir}")
    return summary


def build_arg_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Train Legatum multi-head BC + Value network (Spike 3, v2).")
    p.add_argument("--data-dir", type=str, default=None, help="Directory containing .lbc / .npz shards.")
    p.add_argument("--shards", nargs="*", default=None, help="Explicit list of .lbc / .npz shard paths.")
    p.add_argument("--smoke-test", action="store_true", help="Run fast synthetic convergence check (<10s).")
    p.add_argument("--smoke-samples", type=int, default=256, help="Synthetic samples for --smoke-test.")
    p.add_argument("--write-smoke-shard", type=str, default=None, help="Write a small stdlib .lbc v2 shard and exit.")

    p.add_argument("--out-dir", type=str, default="runs/bc_spike3", help="Checkpoint and metrics output dir.")
    p.add_argument("--epochs", type=int, default=6, help="Number of training epochs.")
    p.add_argument("--warmup-epochs", type=int, default=1, help="Linear LR warmup epochs.")
    p.add_argument("--batch-size", type=int, default=32, help="Mini-batch size.")
    p.add_argument("--lr", type=float, default=1e-3, help="Peak learning rate.")
    p.add_argument("--weight-decay", type=float, default=1e-3, help="AdamW weight decay.")
    p.add_argument("--patience", type=int, default=0, help="Early stopping patience in epochs (0 = disabled).")
    p.add_argument(
        "--spatial-fp16",
        action="store_true",
        help="Store spatial tensors as float16 in host RAM (halves memory for 1,000+ game runs).",
    )
    p.add_argument("--grad-clip", type=float, default=1.0, help="Max gradient L2 norm.")
    p.add_argument("--val-split", type=float, default=0.15, help="Fraction of distinct games reserved for validation.")
    p.add_argument("--num-workers", type=int, default=0, help="PyTorch DataLoader workers.")
    p.add_argument("--seed", type=int, default=42, help="Random seed.")

    p.add_argument("--device", type=str, default="auto", choices=("auto", "cpu", "cuda"))
    p.add_argument("--amp", type=str, default="auto", choices=("auto", "bf16", "fp16", "off"))
    p.add_argument("--export-int8", action="store_true", help="Export INT8 .lqw weights after training.")

    p.add_argument("--value-activation", type=str, default="sigmoid", choices=("sigmoid", "tanh"))
    p.add_argument("--trunk-channels", type=int, default=80)
    p.add_argument("--num-res-blocks", type=int, default=4)
    p.add_argument(
        "--entity-aligned",
        action="store_true",
        help="Train entity-aligned spatial gather heads (uses .lbc.tiles sidecars).",
    )

    p.add_argument("--w-research", type=float, default=1.0)
    p.add_argument("--w-economy", type=float, default=1.0)
    p.add_argument("--w-diplomacy", type=float, default=1.0)
    p.add_argument("--w-tactics", type=float, default=1.0)
    p.add_argument("--w-value", type=float, default=1.0)
    return p


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    if args.write_smoke_shard:
        header, shard = make_synthetic_shard_stdlib(
            num_samples=min(args.smoke_samples, 32),
            num_games=4,
            seed=args.seed,
        )
        out = write_lbc_shard(args.write_smoke_shard, shard, header)
        print(f"[train_bc] wrote synthetic .lbc v2 shard ({header.num_samples} samples) -> {out}")
        return 0

    train(args)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
