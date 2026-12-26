#!/usr/bin/env python3
"""Offline Colab GPU / CPU neural challenger & distillation scaffold for Hard AI operation ranking.

Phase 2/3 pipeline from the Hard AI Consensus RFC (Refs #3236).

Consumes counterfactual CSVs produced by `op_opportunity_bench.rs` with columns:
    game_id,position_id,op_kind,<fog_safe_features...>,delta_win

Trains and compares three deterministic `i32`/`i64` fixed-point models on identical
leak-free game-grouped `(train, val, test)` splits:
  1. Direct readable additive integer ranker (`Candidate.terms`-compatible baseline).
  2. Monotone / regularized quantized integer pairwise MLP challenger (`i32`/`i64`
     truncating arithmetic matching Rust/WASM bit-for-bit, with golden test vectors).
  3. Distilled readable additive integer ranker (`Candidate.terms`-compatible student
     fit to the neural challenger's within-position pairwise score differences), explicitly
     measuring the distillation gap (`neural_lift_pp - distilled_readable_lift_pp`) to test
     the Consensus RFC Q4 / 2026-12-08 explainability criterion.

Supports:
  - PyTorch + CUDA mixed precision (`--amp auto`, bf16 on A100/L4/H100/G4, fp16+GradScaler
    on T4) for one-command Colab GPU runs once G2/G3 counterfactual CSVs are approved:
        ~/.local/bin/colab --auth=adc run --gpu A100 tools/sim/train_op_ranker_nn.py \\
            --csv /content/op_counterfactuals.csv --amp auto \\
            --out-report /content/op_ranker_report.json \\
            --out-neural /content/op_ranker_neural.json \\
            --out-readable /content/op_ranker_readable.json
  - Pure-stdlib deterministic CPU backend (`--backend stdlib` or automatic fallback when
    PyTorch is not installed) and synthetic `--smoke-test` mode so CI and unit tests run
    in <3s with zero external dependencies or data.

Safety / governance note (2026-12-08 decision):
  - Never upload private human replay data to Colab without explicit maintainer approval.
  - Paid Colab GPU runs require per-issue maintainer approval and a spend cap after G2/G3.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import os
import random
import sys
import time
from collections import defaultdict
from dataclasses import dataclass
from typing import Any

try:
    import torch
    import torch.nn as nn
    import torch.nn.functional as F

    HAS_TORCH = True
except ImportError:  # pragma: no cover - exercised on stdlib-only environments
    torch = None  # type: ignore[assignment]
    nn = None  # type: ignore[assignment]
    F = None  # type: ignore[assignment]
    HAS_TORCH = False

# Fixed-point conventions matching crates/ai/src/search/value_fn.rs & plan.rs.
FEAT_SCALE = 1000          # 1000 = 1.0 feature unit (permille)
WEIGHT_SCALE = 1024        # 1024 = 1.0 MLP weight (power-of-two friendly)
SCORE_SCALE = 10_000       # 10_000 bps = 100.00 pp = 1.0 delta_win (100 bps = 1.00 pp)
OUTPUT_FLOAT_UNIT = 10.0   # float score 1.0 == 0.10 delta_win == 10.0 pp == 1000 bps
ACTIVATION_LIMIT = 1_000_000
I32_MIN = -(1 << 31)
I32_MAX = (1 << 31) - 1
I64_MIN = -(1 << 63)
I64_MAX = (1 << 63) - 1

REQUIRED_COLUMNS = ("game_id", "position_id", "op_kind", "delta_win")
NON_FEATURE_COLUMNS = frozenset(
    {
        "game_id",
        "position_id",
        "op_kind",
        "delta_win",
        "turn",
        "seat",
        "faction",
        "target_city",
        "incumbent",
        "is_incumbent",
        "baseline_win",
        "candidate_win",
        "sample_weight",
        "rules_version",
        "map_id",
        "player_id",
        "group_id",
    }
)
FORBIDDEN_FOG_PREFIXES = (
    "hidden_",
    "oracle_",
    "queued_human_",
    "opponent_memory_",
    "enemy_hidden_",
    "fog_unsafe_",
    "true_hidden_",
)
CANONICAL_OP_KINDS = ("strike", "strike_prepare", "defend", "expand", "continue")
SMOKE_FEATURE_NAMES = (
    "vp_gap_leader",
    "army_ratio",
    "target_distance",
    "target_walled",
    "gold_reserve_ratio",
    "threatened_cities",
    "open_city_sites",
    "prepare_budget",
)


# ---------------------------------------------------------------------------
# Exact Rust-compatible signed integer arithmetic (zero float in inference)
# ---------------------------------------------------------------------------


def rust_div_i64(a: int, d: int) -> int:
    """Exact Rust `i64 / i64` truncating division toward zero using pure integer math."""
    if d <= 0:
        raise ValueError(f"divisor must be positive, got {d}")
    if a < I64_MIN or a > I64_MAX:
        raise OverflowError(f"i64 overflow before division: {a}")
    return -(abs(a) // d) if a < 0 else (a // d)


def clamp_i64(x: int, lo: int, hi: int) -> int:
    if x < lo:
        return lo
    if x > hi:
        return hi
    return x


def check_i32(val: int, label: str = "value") -> int:
    iv = int(val)
    if iv < I32_MIN or iv > I32_MAX:
        raise OverflowError(f"{label} overflows i32: {iv}")
    return iv


def round_half_even_i32(val: float, label: str = "weight") -> int:
    if not math.isfinite(val):
        raise ValueError(f"non-finite {label}: {val}")
    return check_i32(int(round(val)), label)


# ---------------------------------------------------------------------------
# Dataset representation, CSV loading, fog-safety & leak-free game splits
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class CandidateRow:
    game_id: str
    position_id: str
    op_kind: str
    op_idx: int
    features_i32: tuple[int, ...]
    delta_win: float  # [-1.0, +1.0], where +0.03 == +3.0 pp
    group_key: str    # game_id (or --group-col) used for leak-free splitting


@dataclass(frozen=True)
class Dataset:
    rows: tuple[CandidateRow, ...]
    feature_names: tuple[str, ...]
    op_kinds: tuple[str, ...]
    positions: dict[tuple[str, str], tuple[int, ...]]  # (game_id, position_id) -> row indices
    groups: tuple[str, ...]


def validate_fog_safe_features(feature_names: list[str]) -> None:
    if not feature_names:
        raise ValueError("dataset must contain at least one fog-safe feature column")
    for name in feature_names:
        low = name.strip().lower()
        for bad in FORBIDDEN_FOG_PREFIXES:
            if low.startswith(bad):
                raise ValueError(
                    f"refusing fog-unsafe feature column {name!r} (matches forbidden prefix {bad!r})"
                )


def _canonical_op_order(seen_ops: set[str]) -> tuple[str, ...]:
    ordered = [op for op in CANONICAL_OP_KINDS if op in seen_ops]
    extras = sorted(op for op in seen_ops if op not in CANONICAL_OP_KINDS)
    return tuple(ordered + extras)


def _parse_feature_value(raw: str, float_features: bool, col: str) -> int:
    s = raw.strip()
    if not s:
        raise ValueError(f"empty value in feature column {col!r}")
    if not float_features:
        try:
            return check_i32(int(s), f"feature {col}")
        except ValueError:
            # Allow clean float values if user omitted --float-features? No: fail loudly unless flag set.
            raise ValueError(
                f"feature column {col!r} has non-integer value {raw!r}; "
                "pass integer permille (1000=1.0) or enable --float-features"
            ) from None
    fval = float(s)
    if not math.isfinite(fval):
        raise ValueError(f"non-finite feature value in {col!r}: {raw!r}")
    return check_i32(int(round(fval * FEAT_SCALE)), f"feature {col}")


def build_dataset(
    raw_rows: list[tuple[str, str, str, tuple[int, ...], float, str]],
    feature_names: tuple[str, ...],
    op_kinds: tuple[str, ...] | None = None,
) -> Dataset:
    validate_fog_safe_features(list(feature_names))
    if not raw_rows:
        raise ValueError("dataset has zero rows")
    seen_ops = {r[2] for r in raw_rows}
    ops = op_kinds if op_kinds is not None else _canonical_op_order(seen_ops)
    op_to_idx = {op: i for i, op in enumerate(ops)}
    rows: list[CandidateRow] = []
    pos_map: dict[tuple[str, str], list[int]] = defaultdict(list)
    group_set: set[str] = set()
    for idx, (gid, pid, op, feats, dw, gkey) in enumerate(raw_rows):
        if op not in op_to_idx:
            raise ValueError(f"unknown op_kind {op!r} not in {ops}")
        if len(feats) != len(feature_names):
            raise ValueError(f"expected {len(feature_names)} features, got {len(feats)}")
        rows.append(
            CandidateRow(
                game_id=gid,
                position_id=pid,
                op_kind=op,
                op_idx=op_to_idx[op],
                features_i32=tuple(check_i32(v, "feature") for v in feats),
                delta_win=float(dw),
                group_key=gkey,
            )
        )
        pos_map[(gid, pid)].append(idx)
        group_set.add(gkey)
    positions = {k: tuple(v) for k, v in sorted(pos_map.items())}
    return Dataset(
        rows=tuple(rows),
        feature_names=tuple(feature_names),
        op_kinds=ops,
        positions=positions,
        groups=tuple(sorted(group_set)),
    )


def load_counterfactual_csv(
    paths: list[str],
    feature_cols: list[str] | None = None,
    group_col: str = "game_id",
    float_features: bool = False,
    delta_scale: float = 1.0,
    op_kinds: tuple[str, ...] | None = None,
) -> Dataset:
    """Load one or more counterfactual CSVs produced by `op_opportunity_bench.rs`."""
    if delta_scale <= 0 or not math.isfinite(delta_scale):
        raise ValueError(f"delta_scale must be positive finite, got {delta_scale}")

    resolved_features: tuple[str, ...] | None = None
    raw_rows: list[tuple[str, str, str, tuple[int, ...], float, str]] = []

    for path in paths:
        with open(path, newline="", encoding="utf-8") as fh:
            reader = csv.DictReader(fh)
            if not reader.fieldnames:
                raise ValueError(f"CSV {path!r} is missing a header row")
            fields = [f.strip() for f in reader.fieldnames]
            for req in REQUIRED_COLUMNS:
                if req not in fields:
                    raise ValueError(f"CSV {path!r} missing required column {req!r}; found {fields}")
            if group_col not in fields:
                raise ValueError(f"CSV {path!r} missing group column {group_col!r}")

            if feature_cols is not None:
                for fc in feature_cols:
                    if fc not in fields:
                        raise ValueError(f"CSV {path!r} missing requested feature column {fc!r}")
                cur_feats = tuple(feature_cols)
            else:
                cur_feats = tuple(f for f in fields if f not in NON_FEATURE_COLUMNS and f != group_col)
            validate_fog_safe_features(list(cur_feats))

            if resolved_features is None:
                resolved_features = cur_feats
            elif resolved_features != cur_feats:
                raise ValueError(
                    f"CSV {path!r} feature columns {cur_feats} do not match previous {resolved_features}"
                )

            for line_num, rec in enumerate(reader, start=2):
                gid = rec["game_id"].strip()
                pid = rec["position_id"].strip()
                op = rec["op_kind"].strip().lower()
                gkey = rec[group_col].strip()
                if not gid or not pid or not op or not gkey:
                    raise ValueError(f"{path}:{line_num}: blank key column in row")
                dw = float(rec["delta_win"].strip()) / delta_scale
                if not math.isfinite(dw):
                    raise ValueError(f"{path}:{line_num}: non-finite delta_win {rec['delta_win']!r}")
                feats = tuple(
                    _parse_feature_value(rec[col], float_features=float_features, col=col)
                    for col in resolved_features
                )
                raw_rows.append((gid, pid, op, feats, dw, gkey))

    assert resolved_features is not None
    return build_dataset(raw_rows, resolved_features, op_kinds=op_kinds)


def subset_dataset(ds: Dataset, allowed_groups: set[str]) -> Dataset:
    raw = [
        (r.game_id, r.position_id, r.op_kind, r.features_i32, r.delta_win, r.group_key)
        for r in ds.rows
        if r.group_key in allowed_groups
    ]
    return build_dataset(raw, ds.feature_names, op_kinds=ds.op_kinds)


def split_dataset_by_group(
    ds: Dataset,
    val_frac: float = 0.15,
    test_frac: float = 0.15,
    seed: int = 42,
) -> tuple[Dataset, Dataset, Dataset]:
    """Deterministic, strictly leak-free game/group-grouped train/val/test split."""
    if not (0.0 < val_frac < 0.5 and 0.0 < test_frac < 0.5 and val_frac + test_frac < 0.9):
        raise ValueError(f"invalid split fractions: val={val_frac}, test={test_frac}")
    groups = list(ds.groups)
    if len(groups) < 3:
        raise ValueError(f"need at least 3 distinct groups for train/val/test split, got {len(groups)}")

    # Stable keyed shuffle invariant across Python versions and hash randomization.
    def _sort_key(g: str) -> str:
        return hashlib.sha256(f"{seed}:{g}".encode("utf-8")).hexdigest()

    shuffled = sorted(groups, key=_sort_key)
    n = len(shuffled)
    n_test = max(1, int(round(n * test_frac)))
    n_val = max(1, int(round(n * val_frac)))
    if n_test + n_val >= n:
        n_test = 1
        n_val = 1
    test_groups = set(shuffled[:n_test])
    val_groups = set(shuffled[n_test : n_test + n_val])
    train_groups = set(shuffled[n_test + n_val :])

    assert train_groups.isdisjoint(val_groups)
    assert train_groups.isdisjoint(test_groups)
    assert val_groups.isdisjoint(test_groups)
    assert len(train_groups) + len(val_groups) + len(test_groups) == n

    train_ds = subset_dataset(ds, train_groups)
    val_ds = subset_dataset(ds, val_groups)
    test_ds = subset_dataset(ds, test_groups)

    # Secondary check: game_id sets must also be disjoint even if --group-col is map_id.
    tr_g = {r.game_id for r in train_ds.rows}
    va_g = {r.game_id for r in val_ds.rows}
    te_g = {r.game_id for r in test_ds.rows}
    if not (tr_g.isdisjoint(va_g) and tr_g.isdisjoint(te_g) and va_g.isdisjoint(te_g)):
        raise ValueError("group split leaked a game_id across splits")
    return train_ds, val_ds, test_ds


def split_train_val_by_group(ds: Dataset, val_frac: float = 0.15, seed: int = 42) -> tuple[Dataset, Dataset]:
    """Split a pre-separated training dataset into leak-free train/val by group."""
    groups = list(ds.groups)
    if len(groups) < 2:
        raise ValueError(f"need at least 2 distinct groups for train/val split, got {len(groups)}")

    def _sort_key(g: str) -> str:
        return hashlib.sha256(f"{seed}:{g}".encode("utf-8")).hexdigest()

    shuffled = sorted(groups, key=_sort_key)
    n_val = max(1, int(round(len(shuffled) * val_frac)))
    if n_val >= len(shuffled):
        n_val = 1
    val_groups = set(shuffled[:n_val])
    train_groups = set(shuffled[n_val:])
    assert train_groups.isdisjoint(val_groups)
    return subset_dataset(ds, train_groups), subset_dataset(ds, val_groups)


# ---------------------------------------------------------------------------
# Synthetic smoke-test dataset generator (zero external data, <3s on CPU)
# ---------------------------------------------------------------------------


def generate_synthetic_dataset(
    n_games: int = 90,
    positions_per_game: int = 3,
    seed: int = 42,
    nonlinear_strength: float = 0.12,
    noise_std: float = 0.015,
) -> Dataset:
    """Generate realistic multi-game counterfactuals matching `op_opportunity_bench.rs`.

    Includes both strong additive terms (captured by the readable ranker) and
    multiplicative regime interactions (e.g. walled-target + high gold reserve favoring
    `strike_prepare`, unwalled + strong army favoring immediate `strike`, threatened
    homeland + weak army favoring `defend`) so neural vs readable distillation is nontrivial.
    """
    rng = random.Random(seed)
    raw_rows: list[tuple[str, str, str, tuple[int, ...], float, str]] = []

    for g in range(n_games):
        gid = f"sim_game_{g:04d}"
        for p in range(positions_per_game):
            pid = f"t{20 + 25 * p}_p{p}"
            vp_gap = rng.randint(-600, 600)
            base_army = rng.randint(-500, 900)
            base_dist = rng.randint(200, 1400)
            target_walled = 1000 if rng.random() < 0.48 else 0
            gold_ratio = rng.randint(0, 1200)
            threatened = rng.choice([0, 0, 333, 666, 1000])
            open_sites = rng.choice([0, 250, 500, 750, 1000])

            # Position baseline so `continue` sits near 0.0 and alternatives vary meaningfully.
            for op in CANONICAL_OP_KINDS:
                prep_budget = 600 if op == "strike_prepare" else (150 if op == "defend" else 0)
                army_r = max(-1000, min(1500, base_army + (180 if op == "strike_prepare" else 0)))
                dist = base_dist if op in ("strike", "strike_prepare") else 0
                walled = target_walled if op in ("strike", "strike_prepare") else 0

                a = army_r / 1000.0
                d = dist / 1000.0
                w = walled / 1000.0
                gr = gold_ratio / 1000.0
                th = threatened / 1000.0
                os_f = open_sites / 1000.0
                vp = vp_gap / 1000.0

                if op == "strike":
                    additive = 0.03 + 0.14 * a - 0.08 * d - 0.09 * w - 0.06 * th
                    # Nonlinear: immediate strike shines when strong army meets unwalled, close target.
                    nl = nonlinear_strength * (
                        max(0.0, a - 0.25) * (1.0 - w) * max(0.0, 1.0 - d)
                        - 0.7 * max(0.0, 0.35 - a) * w
                    )
                elif op == "strike_prepare":
                    additive = 0.01 + 0.10 * a - 0.05 * d - 0.03 * w + 0.07 * gr - 0.05 * th
                    # Nonlinear: prepare phase shines specifically on walled targets with gold banked.
                    nl = nonlinear_strength * (
                        1.25 * w * max(0.0, gr - 0.35) * max(0.0, a + 0.1)
                        - 0.5 * (1.0 - w) * max(0.0, 0.5 - gr)
                    )
                elif op == "defend":
                    additive = -0.02 + 0.13 * th - 0.04 * a + 0.03 * gr
                    # Nonlinear: defend rescues threatened positions when behind in army.
                    nl = nonlinear_strength * (
                        1.35 * max(0.0, th - 0.25) * max(0.0, 0.35 - a)
                        - 0.4 * (1.0 - th) * max(0.0, a)
                    )
                elif op == "expand":
                    additive = -0.01 + 0.10 * os_f - 0.07 * th - 0.03 * max(0.0, vp)
                    nl = nonlinear_strength * (0.9 * os_f * (1.0 - th) * max(0.0, 0.4 - a))
                else:  # continue
                    additive = 0.0
                    nl = 0.0

                dw = max(-0.95, min(0.95, additive + nl + rng.gauss(0.0, noise_std)))
                feats = (
                    vp_gap,
                    army_r,
                    dist,
                    walled,
                    gold_ratio,
                    threatened,
                    open_sites,
                    prep_budget,
                )
                raw_rows.append((gid, pid, op, feats, dw, gid))

    return build_dataset(raw_rows, SMOKE_FEATURE_NAMES, op_kinds=CANONICAL_OP_KINDS)


# ---------------------------------------------------------------------------
# Feature encoding & monotonicity specification
# ---------------------------------------------------------------------------


def parse_monotone_spec(spec_str: str, feature_names: tuple[str, ...]) -> dict[int, int]:
    """Parse `--monotone-features feat1:+,feat2:-` into `{feature_index: +1 | -1}`."""
    out: dict[int, int] = {}
    if not spec_str.strip():
        return out
    name_to_idx = {name: i for i, name in enumerate(feature_names)}
    for item in spec_str.split(","):
        tok = item.strip()
        if not tok:
            continue
        if ":" not in tok:
            raise ValueError(f"invalid monotone spec {tok!r}; expected 'feature:+' or 'feature:-'")
        fname, sign_str = tok.rsplit(":", 1)
        fname = fname.strip()
        sign_str = sign_str.strip()
        if fname not in name_to_idx:
            raise ValueError(f"monotone feature {fname!r} not in dataset features {feature_names}")
        if sign_str in ("+", "+1", "inc", "up"):
            out[name_to_idx[fname]] = 1
        elif sign_str in ("-", "-1", "dec", "down"):
            out[name_to_idx[fname]] = -1
        else:
            raise ValueError(f"invalid monotone direction {sign_str!r} for {fname!r}; use '+' or '-'")
    return out


def encode_mlp_input_i32(row: CandidateRow, num_ops: int) -> list[int]:
    """Encode `[fog_safe_features..., op_kind_one_hot...]` at fixed-point scale `FEAT_SCALE`."""
    one_hot = [FEAT_SCALE if k == row.op_idx else 0 for k in range(num_ops)]
    return list(row.features_i32) + one_hot


def build_mlp_inputs(ds: Dataset) -> tuple[list[list[int]], list[list[float]]]:
    num_ops = len(ds.op_kinds)
    x_i32 = [encode_mlp_input_i32(r, num_ops) for r in ds.rows]
    x_f = [[v / float(FEAT_SCALE) for v in vec] for vec in x_i32]
    return x_i32, x_f


def build_pairs_by_position(
    ds: Dataset,
    min_pair_margin: float = 1e-4,
) -> list[tuple[int, int, float]]:
    """Build ordered within-position pairs `(winner_idx, loser_idx, gap_10pp)`."""
    pairs: list[tuple[int, int, float]] = []
    for idxs in ds.positions.values():
        m = len(idxs)
        for a in range(m):
            ia = idxs[a]
            dwa = ds.rows[ia].delta_win
            for b in range(a + 1, m):
                ib = idxs[b]
                dwb = ds.rows[ib].delta_win
                diff = dwa - dwb
                if abs(diff) <= min_pair_margin:
                    continue
                if diff > 0:
                    pairs.append((ia, ib, diff * OUTPUT_FLOAT_UNIT))
                else:
                    pairs.append((ib, ia, -diff * OUTPUT_FLOAT_UNIT))
    return pairs


# ---------------------------------------------------------------------------
# Exact quantized integer inference (MLP & Readable Additive Ranker)
# ---------------------------------------------------------------------------


def eval_quantized_mlp_single_i64(export: dict[str, Any], x_i32: list[int]) -> int:
    """Bit-exact Rust/WASM `i32`/`i64` MLP forward pass returning score in basis points."""
    scale = int(export["weight_scale"])
    limit = int(export["activation_limit"])
    a: list[int] = [check_i32(v, "x_i32") for v in x_i32]
    for layer in export["layers"]:
        w_mat = layer["w"]
        b_vec = layer["b"]
        is_relu = bool(layer["relu"])
        nxt: list[int] = []
        for row_w, b_val in zip(w_mat, b_vec):
            dot = 0
            for av, wv in zip(a, row_w):
                dot += av * check_i32(wv, "w_i32")
            z = rust_div_i64(dot, scale) + check_i32(b_val, "b_i32")
            if is_relu and z < 0:
                z = 0
            nxt.append(clamp_i64(z, -limit, limit))
        a = nxt
    assert len(a) == 1
    return a[0]


def eval_quantized_mlp_rust_sim_i64(export: dict[str, Any], x_i32: list[int]) -> int:
    """Independent 3-layer static-array Rust/WASM inference mirror (`W1/B1/W2/B2/W3/B3`).

    Mirrors the exact control flow and `i32`/`i64` casts of the emitted Rust code so tests
    and `--smoke-test` verify 100% bit-for-bit agreement against `eval_quantized_mlp_single_i64`.
    """
    l0, l1, l2 = export["layers"]
    scale = int(export["weight_scale"])
    limit = int(export["activation_limit"])
    x = [check_i32(v, "x") for v in x_i32]

    h1 = [0] * len(l0["b"])
    for u, (row_w, b_val) in enumerate(zip(l0["w"], l0["b"])):
        acc = 0
        for k in range(len(x)):
            acc += x[k] * check_i32(row_w[k], "W1")
        z = rust_div_i64(acc, scale) + check_i32(b_val, "B1")
        h1[u] = clamp_i64(z if z > 0 else 0, -limit, limit)

    h2 = [0] * len(l1["b"])
    for v, (row_w, b_val) in enumerate(zip(l1["w"], l1["b"])):
        acc = 0
        for u in range(len(h1)):
            acc += h1[u] * check_i32(row_w[u], "W2")
        z = rust_div_i64(acc, scale) + check_i32(b_val, "B2")
        h2[v] = clamp_i64(z if z > 0 else 0, -limit, limit)

    acc = 0
    w3 = l2["w"][0]
    for v in range(len(h2)):
        acc += h2[v] * check_i32(w3[v], "W3")
    out = rust_div_i64(acc, scale) + check_i32(l2["b"][0], "B3")
    return clamp_i64(out, -limit, limit)


def eval_quantized_mlp_batch_i64(export: dict[str, Any], x_i32_rows: list[list[int]]) -> list[int]:
    return [eval_quantized_mlp_single_i64(export, row) for row in x_i32_rows]


def eval_readable_single_i64(
    readable: dict[str, Any],
    op_kind: str,
    features_i32: tuple[int, ...] | list[int],
) -> tuple[int, list[tuple[str, int]]]:
    """Bit-exact `Candidate.terms`-compatible integer evaluation (returns `(score_bps, terms)`).

    Invariant: `sum(val for _, val in terms) == score_bps` (zero rounding mismatch).
    """
    feat_scale = int(readable["feat_scale"])
    feat_names = readable["feature_names"]
    op_entry = readable["ops"][op_kind]
    bias_bps = int(op_entry["bias_bps"])
    weights = op_entry["weights"]
    terms: list[tuple[str, int]] = [(f"op_bias:{op_kind}", bias_bps)]
    total = bias_bps
    for fname, x_val, w_val in zip(feat_names, features_i32, weights):
        term_bps = rust_div_i64(int(x_val) * int(w_val), feat_scale)
        if term_bps != 0:
            terms.append((fname, term_bps))
            total += term_bps
    return total, terms


def eval_readable_batch_i64(readable: dict[str, Any], ds: Dataset) -> list[int]:
    scores: list[int] = []
    for row in ds.rows:
        s, _ = eval_readable_single_i64(readable, row.op_kind, row.features_i32)
        scores.append(s)
    return scores


def verify_monotone_constraints_i64(
    export: dict[str, Any],
    monotone_spec: dict[int, int],
    sample_inputs: list[list[int]],
    seed: int = 42,
) -> dict[str, Any]:
    """Verify monotone weight signs AND exact integer finite-difference monotonicity."""
    if not monotone_spec:
        return {"checked": True, "monotone_features": 0, "violations": 0}
    h1_mono = int(export["monotone_h1"])
    h2_mono = int(export["monotone_h2"])
    l0, l1, l2 = export["layers"]

    # 1. Structural weight-sign audit (sufficient mathematical proof for all inputs).
    structural_violations = 0
    for f_idx, sign in monotone_spec.items():
        for u in range(len(l0["w"])):
            w = int(l0["w"][u][f_idx])
            if u < h1_mono:
                if (sign > 0 and w < 0) or (sign < 0 and w > 0):
                    structural_violations += 1
            else:
                if w != 0:
                    structural_violations += 1
    for v in range(len(l1["w"])):
        for u in range(h1_mono):
            w = int(l1["w"][v][u])
            if v < h2_mono:
                if w < 0:
                    structural_violations += 1
            else:
                if w != 0:
                    structural_violations += 1
    for v in range(h2_mono):
        if int(l2["w"][0][v]) < 0:
            structural_violations += 1

    # 2. Direct empirical finite-difference check in exact i64 arithmetic.
    rng = random.Random(seed)
    emp_violations = 0
    probes = sample_inputs[: min(32, len(sample_inputs))]
    for x in probes:
        base_score = eval_quantized_mlp_single_i64(export, x)
        for f_idx, sign in monotone_spec.items():
            step = rng.randint(50, 500)
            x_hi = list(x)
            x_hi[f_idx] = x_hi[f_idx] + step
            hi_score = eval_quantized_mlp_single_i64(export, x_hi)
            if sign > 0 and hi_score < base_score:
                emp_violations += 1
            if sign < 0 and hi_score > base_score:
                emp_violations += 1

    total_violations = structural_violations + emp_violations
    return {
        "checked": True,
        "monotone_features": len(monotone_spec),
        "structural_violations": structural_violations,
        "empirical_violations": emp_violations,
        "violations": total_violations,
    }


# ---------------------------------------------------------------------------
# Monotone projection & quantization helpers (shared by torch & stdlib)
# ---------------------------------------------------------------------------


def monotone_channel_sizes(hidden: list[int], has_monotone: bool) -> tuple[int, int]:
    """Partition hidden widths into `(h1_mono, h2_mono)` when monotonicity is active."""
    if not has_monotone:
        return 0, 0
    h1, h2 = hidden[0], hidden[1]
    return max(1, h1 // 2), max(1, h2 // 2)


def project_monotone_lists(
    w1: list[list[float]],
    w2: list[list[float]],
    w3: list[float],
    monotone_spec: dict[int, int],
    h1_mono: int,
    h2_mono: int,
) -> None:
    if not monotone_spec:
        return
    h1 = len(w1)
    h2 = len(w2)
    for f_idx, sign in monotone_spec.items():
        for u in range(h1):
            if u < h1_mono:
                if sign > 0 and w1[u][f_idx] < 0.0:
                    w1[u][f_idx] = 0.0
                elif sign < 0 and w1[u][f_idx] > 0.0:
                    w1[u][f_idx] = 0.0
            else:
                w1[u][f_idx] = 0.0
    for v in range(h2):
        for u in range(h1_mono):
            if v < h2_mono:
                if w2[v][u] < 0.0:
                    w2[v][u] = 0.0
            else:
                w2[v][u] = 0.0
    for v in range(h2_mono):
        if w3[v] < 0.0:
            w3[v] = 0.0


def quantize_mlp_weights(
    w1: list[list[float]],
    b1: list[float],
    w2: list[list[float]],
    b2: list[float],
    w3: list[float],
    b3: float,
    feature_names: tuple[str, ...],
    op_kinds: tuple[str, ...],
    monotone_spec: dict[int, int],
    h1_mono: int,
    h2_mono: int,
    golden_inputs: list[list[int]],
) -> dict[str, Any]:
    """Quantize float 3-layer MLP weights to exact i32 while preserving monotonicity."""
    project_monotone_lists(w1, w2, w3, monotone_spec, h1_mono, h2_mono)

    def _q_mat(mat: list[list[float]]) -> list[list[int]]:
        return [[round_half_even_i32(v * WEIGHT_SCALE, "w_q") for v in row] for row in mat]

    w1_q = _q_mat(w1)
    b1_q = [round_half_even_i32(v * FEAT_SCALE, "b1_q") for v in b1]
    w2_q = _q_mat(w2)
    b2_q = [round_half_even_i32(v * FEAT_SCALE, "b2_q") for v in b2]
    w3_q = [[round_half_even_i32(v * WEIGHT_SCALE, "w3_q") for v in w3]]
    b3_q = [round_half_even_i32(b3 * FEAT_SCALE, "b3_q")]

    # Enforce exact sign preservation after rounding.
    if monotone_spec:
        for f_idx, sign in monotone_spec.items():
            for u in range(len(w1_q)):
                if u < h1_mono:
                    if sign > 0:
                        w1_q[u][f_idx] = max(0, w1_q[u][f_idx])
                    else:
                        w1_q[u][f_idx] = min(0, w1_q[u][f_idx])
                else:
                    w1_q[u][f_idx] = 0
        for v in range(len(w2_q)):
            for u in range(h1_mono):
                w2_q[v][u] = max(0, w2_q[v][u]) if v < h2_mono else 0
        for v in range(h2_mono):
            w3_q[0][v] = max(0, w3_q[0][v])

    in_dim = len(w1_q[0])
    export: dict[str, Any] = {
        "weight_scale": WEIGHT_SCALE,
        "feat_scale": FEAT_SCALE,
        "score_scale": SCORE_SCALE,
        "activation_limit": ACTIVATION_LIMIT,
        "in_dim": in_dim,
        "hidden": [len(w1_q), len(w2_q)],
        "feature_names": list(feature_names),
        "op_kinds": list(op_kinds),
        "monotone_spec": {feature_names[k]: ("+" if v > 0 else "-") for k, v in monotone_spec.items()},
        "monotone_h1": h1_mono,
        "monotone_h2": h2_mono,
        "layers": [
            {"in": in_dim, "out": len(w1_q), "w": w1_q, "b": b1_q, "relu": True},
            {"in": len(w1_q), "out": len(w2_q), "w": w2_q, "b": b2_q, "relu": True},
            {"in": len(w2_q), "out": 1, "w": w3_q, "b": b3_q, "relu": False},
        ],
    }
    golden = []
    for x in golden_inputs[:8]:
        golden.append({"x": [int(v) for v in x], "score_bps": eval_quantized_mlp_single_i64(export, x)})
    export["golden"] = golden
    return export


# ---------------------------------------------------------------------------
# Readable additive ranker solver (pure stdlib Ridge on pairwise differences)
# ---------------------------------------------------------------------------


def _solve_linear_system(a_mat: list[list[float]], b_vec: list[float]) -> list[float]:
    """Solve `A x = b` via Gaussian elimination with partial pivoting (pure stdlib)."""
    n = len(b_vec)
    aug = [list(a_mat[i]) + [b_vec[i]] for i in range(n)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(aug[r][col]))
        if abs(aug[piv][col]) < 1e-12:
            raise ValueError("singular linear system while fitting readable additive ranker")
        if piv != col:
            aug[col], aug[piv] = aug[piv], aug[col]
        diag = aug[col][col]
        row_c = aug[col]
        for j in range(col, n + 1):
            row_c[j] /= diag
        for r in range(n):
            if r == col:
                continue
            factor = aug[r][col]
            if factor == 0.0:
                continue
            row_r = aug[r]
            for j in range(col, n + 1):
                row_r[j] -= factor * row_c[j]
    return [aug[i][n] for i in range(n)]


def fit_readable_additive_ranker(
    ds: Dataset,
    target_scores_10pp: list[float],
    l2: float = 10.0,
    min_pair_margin: float = 1e-4,
    anchor_weight: float = 0.05,
    mode: str = "direct",
) -> dict[str, Any]:
    """Fit a `Candidate.terms`-compatible per-`op_kind` integer additive ranker.

    Minimizes gap-weighted within-position pairwise squared difference error against
    `target_scores_10pp` (either true `delta_win * 10` for the direct readable baseline,
    or the neural challenger's predicted scores for the distillation pass), plus a small
    absolute anchor and L2 regularization.
    """
    num_ops = len(ds.op_kinds)
    num_feats = len(ds.feature_names)
    stride = 1 + num_feats  # [bias, f_0, ..., f_{D-1}] per op_kind
    dim = num_ops * stride

    ata = [[0.0] * dim for _ in range(dim)]
    atb = [0.0] * dim

    def _row_sparse(idx: int) -> list[tuple[int, float]]:
        row = ds.rows[idx]
        base = row.op_idx * stride
        entries = [(base, 1.0)]
        for k, fv in enumerate(row.features_i32):
            if fv != 0:
                entries.append((base + 1 + k, fv / float(FEAT_SCALE)))
        return entries

    # 1. Within-position pairwise difference objective (exact for ranking & distillation).
    for idxs in ds.positions.values():
        m = len(idxs)
        sparse_rows = [_row_sparse(i) for i in idxs]
        for a in range(m):
            ia = idxs[a]
            ta = target_scores_10pp[ia]
            sa = sparse_rows[a]
            for b in range(a + 1, m):
                ib = idxs[b]
                tb = target_scores_10pp[ib]
                diff_t = ta - tb
                if abs(diff_t) <= min_pair_margin:
                    continue
                # Weight by sqrt-capped gap so high-stakes errors dominate without outlier blowup.
                w = max(0.05, min(5.0, abs(diff_t)))
                # Form sparse difference vector d = sa - sb.
                diff_map: dict[int, float] = {}
                for col, val in sa:
                    diff_map[col] = diff_map.get(col, 0.0) + val
                for col, val in sparse_rows[b]:
                    diff_map[col] = diff_map.get(col, 0.0) - val
                items = [(c, v) for c, v in diff_map.items() if v != 0.0]
                for c1, v1 in items:
                    wv1 = w * v1
                    atb[c1] += wv1 * diff_t
                    row_a = ata[c1]
                    for c2, v2 in items:
                        row_a[c2] += wv1 * v2

    # 2. Gentle absolute anchor so per-op biases stay calibrated to delta_win bps.
    if anchor_weight > 0.0:
        for idx in range(len(ds.rows)):
            t_val = target_scores_10pp[idx]
            entries = _row_sparse(idx)
            for c1, v1 in entries:
                wv1 = anchor_weight * v1
                atb[c1] += wv1 * t_val
                row_a = ata[c1]
                for c2, v2 in entries:
                    row_a[c2] += wv1 * v2

    # 3. L2 regularization (mild on biases, full `l2` on feature weights).
    for op_i in range(num_ops):
        base = op_i * stride
        ata[base][base] += max(1e-3, l2 * 0.05)
        for k in range(num_feats):
            ata[base + 1 + k][base + 1 + k] += l2

    theta = _solve_linear_system(ata, atb)

    ops_out: dict[str, Any] = {}
    for op_i, op_name in enumerate(ds.op_kinds):
        base = op_i * stride
        # theta is in 10-pp units (1.0 == 1000 bps == FEAT_SCALE bps).
        bias_bps = round_half_even_i32(theta[base] * FEAT_SCALE, f"{op_name}.bias_bps")
        weights_q = [
            round_half_even_i32(theta[base + 1 + k] * FEAT_SCALE, f"{op_name}.{ds.feature_names[k]}")
            for k in range(num_feats)
        ]
        ops_out[op_name] = {"bias_bps": bias_bps, "weights": weights_q}

    export: dict[str, Any] = {
        "mode": mode,
        "feat_scale": FEAT_SCALE,
        "score_scale": SCORE_SCALE,
        "feature_names": list(ds.feature_names),
        "op_kinds": list(ds.op_kinds),
        "l2": l2,
        "ops": ops_out,
    }
    golden = []
    for row in ds.rows[:8]:
        s_bps, terms = eval_readable_single_i64(export, row.op_kind, row.features_i32)
        golden.append(
            {
                "op_kind": row.op_kind,
                "features": list(row.features_i32),
                "score_bps": s_bps,
                "terms": [[k, v] for k, v in terms],
            }
        )
    export["golden"] = golden
    return export


# ---------------------------------------------------------------------------
# Pairwise MLP Trainers: (A) Pure-stdlib CPU and (B) PyTorch GPU/CPU with AMP
# ---------------------------------------------------------------------------


def _sigmoid_scalar(z: float) -> float:
    if z >= 0.0:
        ez = math.exp(-min(z, 35.0))
        return 1.0 / (1.0 + ez)
    ez = math.exp(max(z, -35.0))
    return ez / (1.0 + ez)


def _softplus_scalar(z: float) -> float:
    if z > 30.0:
        return z
    if z < -30.0:
        return math.exp(z)
    return math.log1p(math.exp(z))


def _pairwise_loss_and_grad_scores(
    scores: list[float],
    pairs: list[tuple[int, int, float]],
    targets_10pp: list[float],
    temperature: float,
    calib_weight: float,
    anchor_weight: float,
) -> tuple[float, list[float]]:
    n = len(scores)
    grads = [0.0] * n
    total_w = 0.0
    loss = 0.0
    inv_tau = 1.0 / temperature
    for iw, il, gap in pairs:
        diff_s = scores[iw] - scores[il]
        z = -diff_s * inv_tau
        loss += gap * _softplus_scalar(z)
        p = _sigmoid_scalar(z)
        g_rank = -gap * p * inv_tau
        err = diff_s - gap
        loss += 0.5 * calib_weight * gap * err * err
        g_cal = calib_weight * gap * err
        g = g_rank + g_cal
        grads[iw] += g
        grads[il] -= g
        total_w += gap

    denom = max(total_w, 1e-6)
    loss /= denom
    inv_denom = 1.0 / denom
    for i in range(n):
        grads[i] *= inv_denom

    if anchor_weight > 0.0 and n > 0:
        inv_n = anchor_weight / float(n)
        for i in range(n):
            err = scores[i] - targets_10pp[i]
            loss += 0.5 * inv_n * err * err
            grads[i] += inv_n * err
    return loss, grads


def train_mlp_stdlib(
    train_ds: Dataset,
    val_ds: Dataset,
    test_ds: Dataset,
    hidden: list[int],
    monotone_spec: dict[int, int],
    epochs: int = 80,
    lr: float = 8e-3,
    weight_decay: float = 1e-2,
    temperature: float = 1.0,
    calib_weight: float = 0.25,
    anchor_weight: float = 0.05,
    seed: int = 42,
) -> tuple[dict[str, Any], list[float], list[float], dict[str, Any]]:
    """Deterministic pure-stdlib mini-batch AdamW trainer for 3-layer monotone/regularized pairwise MLP."""
    rng = random.Random(seed)
    x_tr_i32, x_tr = build_mlp_inputs(train_ds)
    x_va_i32, x_va = build_mlp_inputs(val_ds)
    _x_te_i32, x_te = build_mlp_inputs(test_ds)
    pairs_va = build_pairs_by_position(val_ds)
    y_tr = [r.delta_win * OUTPUT_FLOAT_UNIT for r in train_ds.rows]
    y_va = [r.delta_win * OUTPUT_FLOAT_UNIT for r in val_ds.rows]

    in_dim = len(x_tr[0])
    h1, h2 = hidden[0], hidden[1]
    h1_mono, h2_mono = monotone_channel_sizes(hidden, bool(monotone_spec))

    def _init_mat(rows: int, cols: int) -> list[list[float]]:
        scale = math.sqrt(2.0 / max(1, cols))
        return [[rng.gauss(0.0, scale) for _ in range(cols)] for _ in range(rows)]

    w1 = _init_mat(h1, in_dim)
    b1 = [0.0] * h1
    w2 = _init_mat(h2, h1)
    b2 = [0.0] * h2
    w3 = [rng.gauss(0.0, math.sqrt(1.0 / max(1, h2))) for _ in range(h2)]
    b3 = 0.0
    project_monotone_lists(w1, w2, w3, monotone_spec, h1_mono, h2_mono)

    # AdamW moments
    mw1 = [[0.0] * in_dim for _ in range(h1)]
    vw1 = [[0.0] * in_dim for _ in range(h1)]
    mb1, vb1 = [0.0] * h1, [0.0] * h1
    mw2 = [[0.0] * h1 for _ in range(h2)]
    vw2 = [[0.0] * h1 for _ in range(h2)]
    mb2, vb2 = [0.0] * h2, [0.0] * h2
    mw3, vw3 = [0.0] * h2, [0.0] * h2
    mb3, vb3 = 0.0, 0.0

    def _forward(x_rows: list[list[float]]):
        h1_out, h2_out, scores = [], [], []
        for xv in x_rows:
            a1 = [0.0] * h1
            for u in range(h1):
                row = w1[u]
                s = b1[u]
                for k in range(in_dim):
                    s += row[k] * xv[k]
                a1[u] = s if s > 0.0 else 0.0
            a2 = [0.0] * h2
            for v in range(h2):
                row = w2[v]
                s = b2[v]
                for u in range(h1):
                    s += row[u] * a1[u]
                a2[v] = s if s > 0.0 else 0.0
            out = b3
            for v in range(h2):
                out += w3[v] * a2[v]
            h1_out.append(a1)
            h2_out.append(a2)
            scores.append(out)
        return h1_out, h2_out, scores

    beta1, beta2, eps = 0.9, 0.999, 1e-8
    best_val = float("inf")
    best_params = (
        [list(r) for r in w1],
        list(b1),
        [list(r) for r in w2],
        list(b2),
        list(w3),
        float(b3),
    )

    pos_keys = list(train_ds.positions.keys())
    pos_batch = min(48, max(8, len(pos_keys) // 5))
    step_num = 0
    total_steps = max(1, epochs * max(1, (len(pos_keys) + pos_batch - 1) // pos_batch))

    for _ep in range(1, epochs + 1):
        rng.shuffle(pos_keys)
        for start in range(0, len(pos_keys), pos_batch):
            batch_keys = pos_keys[start : start + pos_batch]
            row_idxs: list[int] = []
            local_map: dict[int, int] = {}
            for pk in batch_keys:
                for ri in train_ds.positions[pk]:
                    local_map[ri] = len(row_idxs)
                    row_idxs.append(ri)
            b_pairs: list[tuple[int, int, float]] = []
            for pk in batch_keys:
                idxs = train_ds.positions[pk]
                for a in range(len(idxs)):
                    ia = idxs[a]
                    dwa = train_ds.rows[ia].delta_win
                    for b in range(a + 1, len(idxs)):
                        ib = idxs[b]
                        diff = dwa - train_ds.rows[ib].delta_win
                        if abs(diff) <= 1e-4:
                            continue
                        if diff > 0:
                            b_pairs.append((local_map[ia], local_map[ib], diff * OUTPUT_FLOAT_UNIT))
                        else:
                            b_pairs.append((local_map[ib], local_map[ia], -diff * OUTPUT_FLOAT_UNIT))

            bx = [x_tr[ri] for ri in row_idxs]
            by = [y_tr[ri] for ri in row_idxs]
            h1_b, h2_b, s_b = _forward(bx)
            _, ds_b = _pairwise_loss_and_grad_scores(
                s_b, b_pairs, by, temperature, calib_weight, anchor_weight
            )

            gw1 = [[0.0] * in_dim for _ in range(h1)]
            gb1 = [0.0] * h1
            gw2 = [[0.0] * h1 for _ in range(h2)]
            gb2 = [0.0] * h2
            gw3 = [0.0] * h2
            gb3 = 0.0

            for idx, g_out in enumerate(ds_b):
                if g_out == 0.0:
                    continue
                a1 = h1_b[idx]
                a2 = h2_b[idx]
                xv = bx[idx]
                gb3 += g_out
                dh2 = [0.0] * h2
                for v in range(h2):
                    gw3[v] += g_out * a2[v]
                    if a2[v] > 0.0:
                        dh2[v] = g_out * w3[v]
                dh1 = [0.0] * h1
                for v in range(h2):
                    gv = dh2[v]
                    if gv == 0.0:
                        continue
                    gb2[v] += gv
                    row_gw2 = gw2[v]
                    row_w2 = w2[v]
                    for u in range(h1):
                        if a1[u] > 0.0:
                            row_gw2[u] += gv * a1[u]
                            dh1[u] += gv * row_w2[u]
                for u in range(h1):
                    gu = dh1[u]
                    if gu == 0.0:
                        continue
                    gb1[u] += gu
                    row_gw1 = gw1[u]
                    for k in range(in_dim):
                        if xv[k] != 0.0:
                            row_gw1[k] += gu * xv[k]

            step_num += 1
            step_lr = lr * 0.5 * (1.0 + math.cos(math.pi * (step_num - 1) / total_steps))
            bc1 = 1.0 - beta1**step_num
            bc2 = 1.0 - beta2**step_num

            def _adamw_mat(p, g, m, v, wd):
                for r in range(len(p)):
                    pr, gr, mr, vr = p[r], g[r], m[r], v[r]
                    for c in range(len(pr)):
                        gc = gr[c]
                        mc = beta1 * mr[c] + (1.0 - beta1) * gc
                        vc = beta2 * vr[c] + (1.0 - beta2) * gc * gc
                        mr[c], vr[c] = mc, vc
                        pr[c] -= step_lr * ((mc / bc1) / (math.sqrt(vc / bc2) + eps) + wd * pr[c])

            def _adamw_vec(p, g, m, v, wd):
                for c in range(len(p)):
                    gc = g[c]
                    mc = beta1 * m[c] + (1.0 - beta1) * gc
                    vc = beta2 * v[c] + (1.0 - beta2) * gc * gc
                    m[c], v[c] = mc, vc
                    p[c] -= step_lr * ((mc / bc1) / (math.sqrt(vc / bc2) + eps) + wd * p[c])

            _adamw_mat(w1, gw1, mw1, vw1, weight_decay)
            _adamw_vec(b1, gb1, mb1, vb1, 0.0)
            _adamw_mat(w2, gw2, mw2, vw2, weight_decay)
            _adamw_vec(b2, gb2, mb2, vb2, 0.0)
            _adamw_vec(w3, gw3, mw3, vw3, weight_decay)
            mb3 = beta1 * mb3 + (1.0 - beta1) * gb3
            vb3 = beta2 * vb3 + (1.0 - beta2) * gb3 * gb3
            b3 -= step_lr * (mb3 / bc1) / (math.sqrt(vb3 / bc2) + eps)

            project_monotone_lists(w1, w2, w3, monotone_spec, h1_mono, h2_mono)

        # Validation check at end of epoch.
        _, _, s_va = _forward(x_va)
        val_loss, _ = _pairwise_loss_and_grad_scores(
            s_va, pairs_va, y_va, temperature, calib_weight, anchor_weight
        )
        if val_loss < best_val:
            best_val = val_loss
            best_params = (
                [list(r) for r in w1],
                list(b1),
                [list(r) for r in w2],
                list(b2),
                list(w3),
                float(b3),
            )

    assert best_params is not None
    w1, b1, w2, b2, w3, b3 = best_params
    _, _, tr_float_scores = _forward(x_tr)
    _, _, te_float_scores = _forward(x_te)
    export = quantize_mlp_weights(
        w1, b1, w2, b2, w3, b3,
        train_ds.feature_names, train_ds.op_kinds,
        monotone_spec, h1_mono, h2_mono,
        golden_inputs=x_va_i32 or x_tr_i32,
    )
    meta = {
        "backend": "stdlib",
        "device": "cpu",
        "amp_mode": "off",
        "best_val_loss": round(best_val, 6),
        "params": in_dim * h1 + h1 + h1 * h2 + h2 + h2 + 1,
    }
    return export, tr_float_scores, te_float_scores, meta


def _resolve_amp_mode(amp: str, device: Any) -> tuple[str, Any, bool]:
    """Select AMP dtype and whether GradScaler is needed for CUDA."""
    if not HAS_TORCH or device.type != "cuda" or amp == "off":
        return "off", None, False
    if amp == "bf16":
        return "bf16", torch.bfloat16, False
    if amp == "fp16":
        return "fp16", torch.float16, True
    if amp == "auto":
        if torch.cuda.is_bf16_supported():
            return "bf16", torch.bfloat16, False
        return "fp16", torch.float16, True
    raise ValueError(f"unsupported --amp mode: {amp!r}")


def train_mlp_torch(
    train_ds: Dataset,
    val_ds: Dataset,
    test_ds: Dataset,
    hidden: list[int],
    monotone_spec: dict[int, int],
    epochs: int = 80,
    lr: float = 3e-3,
    weight_decay: float = 1e-2,
    dropout: float = 0.05,
    temperature: float = 1.0,
    calib_weight: float = 0.25,
    anchor_weight: float = 0.05,
    amp: str = "auto",
    seed: int = 42,
) -> tuple[dict[str, Any], list[float], list[float], dict[str, Any]]:
    """PyTorch CUDA/CPU trainer with optional AMP (`--amp auto`) and monotone projection."""
    if not HAS_TORCH:
        raise RuntimeError("PyTorch is not installed; use --backend stdlib or --backend auto")

    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    amp_mode, amp_dtype, use_scaler = _resolve_amp_mode(amp, device)

    x_tr_i32, x_tr_list = build_mlp_inputs(train_ds)
    x_va_i32, x_va_list = build_mlp_inputs(val_ds)
    _x_te_i32, x_te_list = build_mlp_inputs(test_ds)
    pairs_va = build_pairs_by_position(val_ds)

    in_dim = len(x_tr_list[0])
    h1, h2 = hidden[0], hidden[1]
    h1_mono, h2_mono = monotone_channel_sizes(hidden, bool(monotone_spec))

    class PairwiseOpMLP(nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.fc1 = nn.Linear(in_dim, h1)
            self.fc2 = nn.Linear(h1, h2)
            self.fc3 = nn.Linear(h2, 1)
            self.drop = nn.Dropout(dropout) if dropout > 0.0 else nn.Identity()

        def forward(self, x: Any) -> Any:
            a1 = self.drop(F.relu(self.fc1(x)))
            a2 = self.drop(F.relu(self.fc2(a1)))
            return self.fc3(a2).squeeze(-1)

        def project_monotone_(self) -> None:
            if not monotone_spec:
                return
            with torch.no_grad():
                for f_idx, sign in monotone_spec.items():
                    if sign > 0:
                        self.fc1.weight[:h1_mono, f_idx].clamp_(min=0.0)
                    else:
                        self.fc1.weight[:h1_mono, f_idx].clamp_(max=0.0)
                    self.fc1.weight[h1_mono:, f_idx].zero_()
                self.fc2.weight[:h2_mono, :h1_mono].clamp_(min=0.0)
                self.fc2.weight[h2_mono:, :h1_mono].zero_()
                self.fc3.weight[:, :h2_mono].clamp_(min=0.0)

    model = PairwiseOpMLP().to(device)
    model.project_monotone_()

    x_tr_t = torch.tensor(x_tr_list, dtype=torch.float32, device=device)
    x_va_t = torch.tensor(x_va_list, dtype=torch.float32, device=device)
    x_te_t = torch.tensor(x_te_list, dtype=torch.float32, device=device)
    y_tr_t = torch.tensor([r.delta_win * OUTPUT_FLOAT_UNIT for r in train_ds.rows], dtype=torch.float32, device=device)
    y_va_t = torch.tensor([r.delta_win * OUTPUT_FLOAT_UNIT for r in val_ds.rows], dtype=torch.float32, device=device)

    iw_va = torch.tensor([p[0] for p in pairs_va], dtype=torch.long, device=device)
    il_va = torch.tensor([p[1] for p in pairs_va], dtype=torch.long, device=device)
    gap_va = torch.tensor([p[2] for p in pairs_va], dtype=torch.float32, device=device)

    decay = [p for n, p in model.named_parameters() if not n.endswith(".bias")]
    no_decay = [p for n, p in model.named_parameters() if n.endswith(".bias")]
    opt = torch.optim.AdamW(
        [{"params": decay, "weight_decay": weight_decay}, {"params": no_decay, "weight_decay": 0.0}],
        lr=lr,
    )
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, epochs))
    scaler = torch.amp.GradScaler("cuda", enabled=use_scaler) if device.type == "cuda" else None

    def _loss_fn(scores: Any, iw: Any, il: Any, gap: Any, y_t: Any) -> Any:
        if iw.numel() > 0:
            diff_s = scores[iw] - scores[il]
            rank_loss = (gap * F.softplus(-diff_s / temperature)).sum()
            cal_loss = 0.5 * calib_weight * (gap * (diff_s - gap).pow(2)).sum()
            total = (rank_loss + cal_loss) / gap.sum().clamp(min=1e-6)
        else:
            total = scores.new_zeros(())
        if anchor_weight > 0.0:
            total = total + 0.5 * anchor_weight * (scores - y_t).pow(2).mean()
        return total

    best_val = float("inf")
    best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
    pos_keys = list(train_ds.positions.keys())
    rng = random.Random(seed)
    positions_per_batch = min(64, max(8, len(pos_keys) // 5))

    for _ in range(epochs):
        model.train()
        rng.shuffle(pos_keys)
        # Batch by positions so within-position pairs remain intact.
        for start in range(0, len(pos_keys), positions_per_batch):
            batch_keys = pos_keys[start : start + positions_per_batch]
            row_idxs: list[int] = []
            local_map: dict[int, int] = {}
            for pk in batch_keys:
                for ri in train_ds.positions[pk]:
                    local_map[ri] = len(row_idxs)
                    row_idxs.append(ri)
            b_iw, b_il, b_gap = [], [], []
            for pk in batch_keys:
                idxs = train_ds.positions[pk]
                for a in range(len(idxs)):
                    ia = idxs[a]
                    for b in range(a + 1, len(idxs)):
                        ib = idxs[b]
                        diff = train_ds.rows[ia].delta_win - train_ds.rows[ib].delta_win
                        if abs(diff) <= 1e-4:
                            continue
                        if diff > 0:
                            b_iw.append(local_map[ia])
                            b_il.append(local_map[ib])
                            b_gap.append(diff * OUTPUT_FLOAT_UNIT)
                        else:
                            b_iw.append(local_map[ib])
                            b_il.append(local_map[ia])
                            b_gap.append(-diff * OUTPUT_FLOAT_UNIT)

            bx = x_tr_t[row_idxs]
            by = y_tr_t[row_idxs]
            t_iw = torch.tensor(b_iw, dtype=torch.long, device=device)
            t_il = torch.tensor(b_il, dtype=torch.long, device=device)
            t_gap = torch.tensor(b_gap, dtype=torch.float32, device=device)

            opt.zero_grad(set_to_none=True)
            if amp_dtype is not None:
                with torch.amp.autocast("cuda", dtype=amp_dtype):
                    loss = _loss_fn(model(bx), t_iw, t_il, t_gap, by)
            else:
                loss = _loss_fn(model(bx), t_iw, t_il, t_gap, by)

            if scaler is not None and use_scaler:
                scaler.scale(loss).backward()
                scaler.step(opt)
                scaler.update()
            else:
                loss.backward()
                opt.step()
            model.project_monotone_()

        sched.step()
        model.eval()
        with torch.no_grad():
            val_loss = float(_loss_fn(model(x_va_t), iw_va, il_va, gap_va, y_va_t).item())
            if val_loss < best_val:
                best_val = val_loss
                best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}

    assert best_state is not None
    model.load_state_dict(best_state)
    model.eval()
    with torch.no_grad():
        tr_float = model(x_tr_t).detach().cpu().tolist()
        te_float = model(x_te_t).detach().cpu().tolist()

    w1 = model.fc1.weight.detach().cpu().tolist()
    b1 = model.fc1.bias.detach().cpu().tolist()
    w2 = model.fc2.weight.detach().cpu().tolist()
    b2 = model.fc2.bias.detach().cpu().tolist()
    w3 = model.fc3.weight.detach().cpu().squeeze(0).tolist()
    b3 = float(model.fc3.bias.detach().cpu().item())

    export = quantize_mlp_weights(
        w1, b1, w2, b2, w3, b3,
        train_ds.feature_names, train_ds.op_kinds,
        monotone_spec, h1_mono, h2_mono,
        golden_inputs=x_va_i32 or x_tr_i32,
    )
    dev_name = torch.cuda.get_device_name(0) if device.type == "cuda" else "cpu"
    meta = {
        "backend": "torch",
        "device": f"{device.type}:{dev_name}",
        "amp_mode": amp_mode,
        "best_val_loss": round(best_val, 6),
        "params": sum(p.numel() for p in model.parameters()),
    }
    return export, tr_float, te_float, meta


# ---------------------------------------------------------------------------
# Held-out ranking evaluation, game-cluster bootstrap & RFC Q4 verdict
# ---------------------------------------------------------------------------


def evaluate_ranker_scores(
    ds: Dataset,
    scores_bps: list[int],
    min_pair_margin: float = 1e-4,
) -> dict[str, Any]:
    """Evaluate integer scores on counterfactual positions (lift, regret, pairwise acc)."""
    if len(scores_bps) != len(ds.rows):
        raise ValueError("scores length mismatch")

    policy_deltas: list[float] = []
    oracle_deltas: list[float] = []
    top1_hits = 0
    pair_hits = 0
    pair_ties = 0
    pair_total = 0
    per_game_deltas: dict[str, list[float]] = defaultdict(list)

    for (gid, _pid), idxs in ds.positions.items():
        # Deterministic argmax: highest integer score_bps, tie-break by earliest candidate.
        best_idx = max(idxs, key=lambda i: (scores_bps[i], -i))
        best_dw = max(ds.rows[i].delta_win for i in idxs)
        chosen_dw = ds.rows[best_idx].delta_win

        policy_deltas.append(chosen_dw)
        oracle_deltas.append(best_dw)
        per_game_deltas[gid].append(chosen_dw)
        if chosen_dw >= best_dw - 1e-9:
            top1_hits += 1

        m = len(idxs)
        for a in range(m):
            ia = idxs[a]
            for b in range(a + 1, m):
                ib = idxs[b]
                diff_dw = ds.rows[ia].delta_win - ds.rows[ib].delta_win
                if abs(diff_dw) <= min_pair_margin:
                    continue
                pair_total += 1
                diff_s = scores_bps[ia] - scores_bps[ib]
                if diff_s == 0:
                    pair_ties += 1
                elif (diff_dw > 0 and diff_s > 0) or (diff_dw < 0 and diff_s < 0):
                    pair_hits += 1

    n_pos = max(1, len(policy_deltas))
    policy_lift_pp = 100.0 * sum(policy_deltas) / n_pos
    oracle_lift_pp = 100.0 * sum(oracle_deltas) / n_pos
    mean_regret_pp = oracle_lift_pp - policy_lift_pp
    # Credit ties as 0.5 for pairwise concordance (standard AUC/Kendall convention).
    pairwise_acc_pct = 100.0 * (pair_hits + 0.5 * pair_ties) / max(1, pair_total)
    top1_acc_pct = 100.0 * top1_hits / n_pos

    return {
        "positions": len(policy_deltas),
        "games": len(per_game_deltas),
        "policy_lift_pp": round(policy_lift_pp, 4),
        "oracle_lift_pp": round(oracle_lift_pp, 4),
        "mean_regret_pp": round(mean_regret_pp, 4),
        "pairwise_acc_pct": round(pairwise_acc_pct, 2),
        "top1_oracle_match_pct": round(top1_acc_pct, 2),
        "pairs_evaluated": pair_total,
    }


def teacher_student_agreement(
    ds: Dataset,
    teacher_bps: list[int],
    student_bps: list[int],
) -> dict[str, Any]:
    """Measure how faithfully the distilled readable model reproduces the neural teacher."""
    pair_agree = 0
    pair_total = 0
    top1_agree = 0
    diff_sq_err = 0.0
    diff_sq_tot = 0.0
    t_diffs: list[float] = []
    s_diffs: list[float] = []

    for idxs in ds.positions.values():
        t_best = max(idxs, key=lambda i: (teacher_bps[i], -i))
        s_best = max(idxs, key=lambda i: (student_bps[i], -i))
        if t_best == s_best:
            top1_agree += 1
        m = len(idxs)
        for a in range(m):
            ia = idxs[a]
            for b in range(a + 1, m):
                ib = idxs[b]
                dt = teacher_bps[ia] - teacher_bps[ib]
                ds_v = student_bps[ia] - student_bps[ib]
                t_diffs.append(float(dt))
                s_diffs.append(float(ds_v))
                if dt != 0:
                    pair_total += 1
                    if (dt > 0 and ds_v > 0) or (dt < 0 and ds_v < 0):
                        pair_agree += 1

    if t_diffs:
        mean_t = sum(t_diffs) / len(t_diffs)
        diff_sq_err = sum((s - t) ** 2 for s, t in zip(s_diffs, t_diffs))
        diff_sq_tot = sum((t - mean_t) ** 2 for t in t_diffs)
        pairwise_r2 = 1.0 - (diff_sq_err / diff_sq_tot) if diff_sq_tot > 1e-9 else 0.0
    else:
        pairwise_r2 = 0.0

    return {
        "top1_agreement_pct": round(100.0 * top1_agree / max(1, len(ds.positions)), 2),
        "pairwise_agreement_pct": round(100.0 * pair_agree / max(1, pair_total), 2),
        "pairwise_diff_r2": round(pairwise_r2, 4),
    }


def game_cluster_bootstrap_diff_ci(
    ds: Dataset,
    scores_a: list[int],
    scores_b: list[int],
    n_boot: int = 500,
    seed: int = 42,
) -> tuple[float, float, float]:
    """Paired game-cluster bootstrap 95% CI for `lift_pp(A) - lift_pp(B)`."""
    per_game: dict[str, list[float]] = defaultdict(list)
    for (gid, _pid), idxs in ds.positions.items():
        ia = max(idxs, key=lambda i: (scores_a[i], -i))
        ib = max(idxs, key=lambda i: (scores_b[i], -i))
        per_game[gid].append(100.0 * (ds.rows[ia].delta_win - ds.rows[ib].delta_win))

    game_ids = sorted(per_game.keys())
    if not game_ids:
        return 0.0, 0.0, 0.0
    all_diffs = [d for gid in game_ids for d in per_game[gid]]
    point = sum(all_diffs) / len(all_diffs)
    if len(game_ids) < 2 or n_boot <= 0:
        return round(point, 4), round(point, 4), round(point, 4)

    rng = random.Random(seed)
    n_g = len(game_ids)
    samples: list[float] = []
    for _ in range(n_boot):
        s_sum = 0.0
        s_cnt = 0
        for _ in range(n_g):
            vals = per_game[game_ids[rng.randrange(n_g)]]
            s_sum += sum(vals)
            s_cnt += len(vals)
        samples.append(s_sum / max(1, s_cnt))
    samples.sort()
    lo = samples[int(0.025 * (len(samples) - 1))]
    hi = samples[int(0.975 * (len(samples) - 1))]
    return round(point, 4), round(lo, 4), round(hi, 4)


def compute_distillation_verdict(
    direct_metrics: dict[str, Any],
    neural_metrics: dict[str, Any],
    distilled_metrics: dict[str, Any],
    agreement: dict[str, Any],
    neural_vs_distilled_ci: tuple[float, float, float],
    neural_vs_direct_ci: tuple[float, float, float],
    reopen_gain_pp: float = 3.0,
    distill_loss_frac_threshold: float = 0.5,
) -> dict[str, Any]:
    """Compute Consensus RFC Q4 distillation gap & 2026-12-08 explainability decision."""
    direct_lift = float(direct_metrics["policy_lift_pp"])
    neural_lift = float(neural_metrics["policy_lift_pp"])
    distilled_lift = float(distilled_metrics["policy_lift_pp"])
    best_readable_lift = max(direct_lift, distilled_lift)

    neural_over_direct = round(neural_lift - direct_lift, 4)
    distillation_gap = round(neural_lift - distilled_lift, 4)
    neural_over_best_readable = round(neural_lift - best_readable_lift, 4)
    distilled_over_direct = round(distilled_lift - direct_lift, 4)

    if neural_over_direct > 1e-6:
        loss_frac = distillation_gap / neural_over_direct
        retained_frac = 1.0 - loss_frac
    else:
        loss_frac = 0.0
        retained_frac = 1.0

    beats_readable_bar = neural_over_best_readable >= reopen_gain_pp
    distillation_loses_most = (
        neural_over_direct > 1e-6 and loss_frac > distill_loss_frac_threshold
    )
    reopen_prescreen = bool(beats_readable_bar and distillation_loses_most)

    if reopen_prescreen:
        recommendation = (
            "OFFLINE_PRESCREEN_REOPEN_CANDIDATE: undistilled neural exceeds best readable by "
            f"{neural_over_best_readable:+.2f} pp (>= +{reopen_gain_pp:.1f} pp) and distillation "
            f"loses {loss_frac * 100.0:.1f}% of the gain; verify in held-out full games at matched "
            "latency before reopening the 2026-12-08 explainability rule."
        )
    else:
        recommendation = (
            "KEEP_READABLE: ship readable additive Candidate.terms ranker "
            f"(neural vs best readable = {neural_over_best_readable:+.2f} pp, "
            f"distillation gap = {distillation_gap:+.2f} pp)."
        )

    return {
        "direct_readable_lift_pp": direct_lift,
        "neural_lift_pp": neural_lift,
        "distilled_readable_lift_pp": distilled_lift,
        "best_readable_lift_pp": round(best_readable_lift, 4),
        "neural_over_direct_pp": neural_over_direct,
        "distilled_over_direct_pp": distilled_over_direct,
        "distillation_gap_pp": distillation_gap,
        "neural_over_best_readable_pp": neural_over_best_readable,
        "distillation_loss_fraction": round(loss_frac, 4),
        "distillation_retained_fraction": round(retained_frac, 4),
        "neural_vs_distilled_ci95_pp": list(neural_vs_distilled_ci),
        "neural_vs_direct_ci95_pp": list(neural_vs_direct_ci),
        "teacher_student_agreement": agreement,
        "reopen_gain_threshold_pp": reopen_gain_pp,
        "distill_loss_fraction_threshold": distill_loss_frac_threshold,
        "reopen_2026_12_08_prescreen": reopen_prescreen,
        "recommendation": recommendation,
    }


# ---------------------------------------------------------------------------
# Optional zero-allocation Rust codegen (matching train_value_fn_mlp.py)
# ---------------------------------------------------------------------------


def format_rust_neural_weights(export: dict[str, Any], rules_version: int, summary: str) -> str:
    l0, l1, l2 = export["layers"]
    in_dim = export["in_dim"]
    h1, h2 = l0["out"], l1["out"]

    def fmt_2d(mat: list[list[int]]) -> str:
        rows = [f"    [{', '.join(str(v) for v in row)}]," for row in mat]
        return "[\n" + "\n".join(rows) + "\n]"

    def fmt_1d(vec: list[int]) -> str:
        return "[" + ", ".join(str(v) for v in vec) + "]"

    golden_rows = [
        f"    ({fmt_1d(g['x'])}, {g['score_bps']}),"
        for g in export["golden"]
    ]
    return f"""//! Auto-generated quantized integer pairwise MLP weights for offline Hard AI op ranker.
//! Generated by `tools/sim/train_op_ranker_nn.py` — do not edit by hand.
//! {summary}

pub const TRAINED_RULES_VERSION: u32 = {rules_version};
pub const MLP_FEAT_SCALE: i64 = {export['feat_scale']};
pub const MLP_WEIGHT_SCALE: i64 = {export['weight_scale']};
pub const MLP_ACTIVATION_LIMIT: i64 = {export['activation_limit']};
pub const MLP_IN: usize = {in_dim};
pub const MLP_H1: usize = {h1};
pub const MLP_H2: usize = {h2};

#[rustfmt::skip]
pub const W1: [[i32; MLP_IN]; MLP_H1] = {fmt_2d(l0['w'])};

#[rustfmt::skip]
pub const B1: [i32; MLP_H1] = {fmt_1d(l0['b'])};

#[rustfmt::skip]
pub const W2: [[i32; MLP_H1]; MLP_H2] = {fmt_2d(l1['w'])};

#[rustfmt::skip]
pub const B2: [i32; MLP_H2] = {fmt_1d(l1['b'])};

#[rustfmt::skip]
pub const W3: [i32; MLP_H2] = {fmt_1d(l2['w'][0])};

pub const B3: i32 = {l2['b'][0]};

/// Golden `(x_i32, expected_score_bps)` vectors matching Python exact `i64` inference bit-for-bit.
#[cfg(test)]
#[rustfmt::skip]
pub const GOLDEN: &[([i32; MLP_IN], i64)] = &[
{chr(10).join(golden_rows)}
];
"""


def format_rust_readable_weights(readable: dict[str, Any], rules_version: int, summary: str) -> str:
    feat_names = readable["feature_names"]
    op_kinds = readable["op_kinds"]
    n_ops = len(op_kinds)
    n_feats = len(feat_names)

    op_names_rs = ", ".join(f'"{op}"' for op in op_kinds)
    feat_names_rs = ", ".join(f'"{fn}"' for fn in feat_names)
    biases_rs = ", ".join(str(readable["ops"][op]["bias_bps"]) for op in op_kinds)
    weights_rows = [
        f"    [{', '.join(str(w) for w in readable['ops'][op]['weights'])}], // {op}"
        for op in op_kinds
    ]
    golden_rows = []
    for g in readable["golden"]:
        op_idx = op_kinds.index(g["op_kind"])
        feats_rs = ", ".join(str(v) for v in g["features"])
        golden_rows.append(f"    ({op_idx}, [{feats_rs}], {g['score_bps']}),")

    return f"""//! Auto-generated distilled readable additive operation ranker weights (`Candidate.terms`-compatible).
//! Generated by `tools/sim/train_op_ranker_nn.py` — do not edit by hand.
//! {summary}

pub const TRAINED_RULES_VERSION: u32 = {rules_version};
pub const FEAT_SCALE: i64 = {readable['feat_scale']};
pub const NUM_OPS: usize = {n_ops};
pub const NUM_FEATURES: usize = {n_feats};

pub const OP_KINDS: [&str; NUM_OPS] = [{op_names_rs}];
pub const FEATURE_NAMES: [&str; NUM_FEATURES] = [{feat_names_rs}];

#[rustfmt::skip]
pub const OP_BIAS_BPS: [i32; NUM_OPS] = [{biases_rs}];

#[rustfmt::skip]
pub const OP_WEIGHTS: [[i32; NUM_FEATURES]; NUM_OPS] = [
{chr(10).join(weights_rows)}
];

/// Golden `(op_idx, features_i32, expected_score_bps)` vectors verified against Python exact `i64` math.
#[cfg(test)]
#[rustfmt::skip]
pub const GOLDEN: &[(usize, [i32; NUM_FEATURES], i64)] = &[
{chr(10).join(golden_rows)}
];
"""


# ---------------------------------------------------------------------------
# End-to-end training & distillation pipeline
# ---------------------------------------------------------------------------


def run_pipeline(
    train_ds: Dataset,
    val_ds: Dataset,
    test_ds: Dataset,
    hidden: list[int],
    monotone_spec: dict[int, int],
    backend: str = "auto",
    amp: str = "auto",
    epochs: int = 80,
    lr: float = 5e-3,
    weight_decay: float = 1e-2,
    dropout: float = 0.05,
    l2_readable: float = 10.0,
    distill_alpha: float = 1.0,
    reopen_gain_pp: float = 3.0,
    distill_loss_frac: float = 0.5,
    rules_version: int = 167,
    seed: int = 42,
    n_boot: int = 400,
) -> tuple[dict[str, Any], dict[str, Any], dict[str, Any]]:
    """Run full neural challenger + readable baseline + distillation pass on identical splits."""
    if not (0.0 <= distill_alpha <= 1.0):
        raise ValueError(f"distill_alpha must be in [0, 1], got {distill_alpha}")
    if len(hidden) != 2 or hidden[0] < 2 or hidden[1] < 2:
        raise ValueError(f"hidden must be two integers >= 2 (H1,H2), got {hidden}")
    if epochs < 1:
        raise ValueError(f"epochs must be >= 1, got {epochs}")

    t0 = time.time()

    # Leak-free invariant double-check across all three splits.
    tr_groups = set(train_ds.groups)
    va_groups = set(val_ds.groups)
    te_groups = set(test_ds.groups)
    assert tr_groups.isdisjoint(va_groups)
    assert tr_groups.isdisjoint(te_groups)
    assert va_groups.isdisjoint(te_groups)

    # 1. Direct readable additive baseline (fit directly on counterfactual delta_win).
    y_tr_10pp = [r.delta_win * OUTPUT_FLOAT_UNIT for r in train_ds.rows]
    direct_readable = fit_readable_additive_ranker(
        train_ds, y_tr_10pp, l2=l2_readable, mode="direct_counterfactual"
    )
    direct_test_bps = eval_readable_batch_i64(direct_readable, test_ds)
    direct_metrics = evaluate_ranker_scores(test_ds, direct_test_bps)

    # 2. Quantized integer pairwise MLP challenger (torch GPU/CPU or pure stdlib).
    use_torch = (backend == "torch") or (backend == "auto" and HAS_TORCH)
    if backend == "torch" and not HAS_TORCH:
        raise RuntimeError("--backend torch requested, but PyTorch is not installed")

    if use_torch:
        neural_export, _tr_fl, te_fl, train_meta = train_mlp_torch(
            train_ds,
            val_ds,
            test_ds,
            hidden=hidden,
            monotone_spec=monotone_spec,
            epochs=epochs,
            lr=lr,
            weight_decay=weight_decay,
            dropout=dropout,
            amp=amp,
            seed=seed,
        )
    else:
        neural_export, _tr_fl, te_fl, train_meta = train_mlp_stdlib(
            train_ds,
            val_ds,
            test_ds,
            hidden=hidden,
            monotone_spec=monotone_spec,
            epochs=epochs,
            lr=lr,
            weight_decay=weight_decay,
            seed=seed,
        )

    x_tr_i32, _ = build_mlp_inputs(train_ds)
    x_te_i32, _ = build_mlp_inputs(test_ds)
    neural_tr_bps = eval_quantized_mlp_batch_i64(neural_export, x_tr_i32)
    neural_te_bps = eval_quantized_mlp_batch_i64(neural_export, x_te_i32)
    neural_metrics = evaluate_ranker_scores(test_ds, neural_te_bps)

    # Verify exact bit-for-bit agreement between reference Python i64 evaluator and
    # the static-array Rust/WASM inference mirror on ALL test rows and golden vectors.
    golden_mismatches = 0
    for g in neural_export["golden"]:
        got_ref = eval_quantized_mlp_single_i64(neural_export, g["x"])
        got_sim = eval_quantized_mlp_rust_sim_i64(neural_export, g["x"])
        if got_ref != g["score_bps"] or got_sim != g["score_bps"]:
            golden_mismatches += 1
    if golden_mismatches != 0:
        raise AssertionError(f"quantized MLP golden vector mismatch count: {golden_mismatches}")

    bit_exact_mismatches = 0
    for xv, s_ref in zip(x_te_i32, neural_te_bps):
        if eval_quantized_mlp_rust_sim_i64(neural_export, xv) != s_ref:
            bit_exact_mismatches += 1
    if bit_exact_mismatches != 0:
        raise AssertionError(f"bit-exact Python vs Rust-sim i64 mismatches: {bit_exact_mismatches}")

    quant_errs_bps = [abs(fl * FEAT_SCALE - float(qb)) for fl, qb in zip(te_fl, neural_te_bps)]
    max_quant_err_bps = round(max(quant_errs_bps), 3) if quant_errs_bps else 0.0
    mean_quant_err_bps = round(sum(quant_errs_bps) / max(1, len(quant_errs_bps)), 3)

    mono_check = verify_monotone_constraints_i64(neural_export, monotone_spec, x_te_i32, seed=seed)
    if mono_check["violations"] != 0:
        raise AssertionError(f"monotone constraint violations detected: {mono_check}")

    # 3. Distillation Pass: distill quantized neural challenger back into readable additive terms.
    # Use the quantized neural teacher's exact integer scores (converted to 10-pp float units).
    teacher_targets_10pp = [
        distill_alpha * (s_bps / float(FEAT_SCALE)) + (1.0 - distill_alpha) * y_true
        for s_bps, y_true in zip(neural_tr_bps, y_tr_10pp)
    ]
    distilled_readable = fit_readable_additive_ranker(
        train_ds, teacher_targets_10pp, l2=l2_readable, mode="distilled_from_neural"
    )
    distilled_test_bps = eval_readable_batch_i64(distilled_readable, test_ds)
    distilled_metrics = evaluate_ranker_scores(test_ds, distilled_test_bps)

    # Verify exact Candidate.terms additive identity on every held-out test row.
    for row, score in zip(test_ds.rows, distilled_test_bps):
        s_check, terms = eval_readable_single_i64(distilled_readable, row.op_kind, row.features_i32)
        if s_check != score or sum(v for _, v in terms) != score:
            raise AssertionError("readable Candidate.terms additive sum invariant violated")

    agreement = teacher_student_agreement(test_ds, neural_te_bps, distilled_test_bps)
    ci_nn_vs_distill = game_cluster_bootstrap_diff_ci(
        test_ds, neural_te_bps, distilled_test_bps, n_boot=n_boot, seed=seed
    )
    ci_nn_vs_direct = game_cluster_bootstrap_diff_ci(
        test_ds, neural_te_bps, direct_test_bps, n_boot=n_boot, seed=seed + 1
    )
    verdict = compute_distillation_verdict(
        direct_metrics=direct_metrics,
        neural_metrics=neural_metrics,
        distilled_metrics=distilled_metrics,
        agreement=agreement,
        neural_vs_distilled_ci=ci_nn_vs_distill,
        neural_vs_direct_ci=ci_nn_vs_direct,
        reopen_gain_pp=reopen_gain_pp,
        distill_loss_frac_threshold=distill_loss_frac,
    )

    report: dict[str, Any] = {
        "rules_version": rules_version,
        "elapsed_sec": round(time.time() - t0, 3),
        "trainer": train_meta,
        "splits": {
            "train_rows": len(train_ds.rows),
            "train_games": len({r.game_id for r in train_ds.rows}),
            "train_positions": len(train_ds.positions),
            "val_rows": len(val_ds.rows),
            "val_games": len({r.game_id for r in val_ds.rows}),
            "val_positions": len(val_ds.positions),
            "test_rows": len(test_ds.rows),
            "test_games": len({r.game_id for r in test_ds.rows}),
            "test_positions": len(test_ds.positions),
            "leak_free_verified": True,
        },
        "schema": {
            "feature_names": list(train_ds.feature_names),
            "op_kinds": list(train_ds.op_kinds),
            "monotone_spec": neural_export["monotone_spec"],
        },
        "verification": {
            "golden_vectors_checked": len(neural_export["golden"]),
            "golden_mismatches": golden_mismatches,
            "bit_exact_test_rows_checked": len(x_te_i32),
            "bit_exact_mismatches": bit_exact_mismatches,
            "max_float_vs_quant_err_bps": max_quant_err_bps,
            "mean_float_vs_quant_err_bps": mean_quant_err_bps,
            "monotone_check": mono_check,
            "readable_terms_sum_verified": True,
        },
        "models": {
            "direct_readable_i32": direct_metrics,
            "neural_challenger_i32": neural_metrics,
            "distilled_readable_i32": distilled_metrics,
        },
        "distillation": verdict,
    }
    return report, neural_export, distilled_readable


def _print_summary(report: dict[str, Any]) -> None:
    tr = report["trainer"]
    sp = report["splits"]
    print(
        f"Backend: {tr['backend']} ({tr['device']}, amp={tr['amp_mode']}) | "
        f"Splits (leak-free): train={sp['train_games']}g/{sp['train_positions']}p, "
        f"val={sp['val_games']}g/{sp['val_positions']}p, "
        f"test={sp['test_games']}g/{sp['test_positions']}p | "
        f"elapsed={report['elapsed_sec']}s"
    )
    print("\n=== HELD-OUT COUNTERFACTUAL RANKING (exact i32/i64 integer inference) ===")
    header = f"{'Model':<26} {'Lift(pp)':>9} {'Oracle':>8} {'Regret':>8} {'PairAcc':>8} {'Top1%':>7}"
    print(header)
    print("-" * len(header))
    for name, m in report["models"].items():
        print(
            f"{name:<26} {m['policy_lift_pp']:>+8.3f} {m['oracle_lift_pp']:>+7.3f} "
            f"{m['mean_regret_pp']:>8.3f} {m['pairwise_acc_pct']:>7.2f}% "
            f"{m['top1_oracle_match_pct']:>6.2f}%"
        )
    d = report["distillation"]
    ag = d["teacher_student_agreement"]
    print("\n=== DISTILLATION & CONSENSUS RFC Q4 REPORT ===")
    print(f"Neural vs direct readable:    {d['neural_over_direct_pp']:+.3f} pp (95% CI {d['neural_vs_direct_ci95_pp'][1]:+.3f}..{d['neural_vs_direct_ci95_pp'][2]:+.3f})")
    print(f"Distillation gap (NN - Dist): {d['distillation_gap_pp']:+.3f} pp (95% CI {d['neural_vs_distilled_ci95_pp'][1]:+.3f}..{d['neural_vs_distilled_ci95_pp'][2]:+.3f})")
    print(f"Teacher-student agreement:    top1={ag['top1_agreement_pct']:.2f}%, pair={ag['pairwise_agreement_pct']:.2f}%, diff_R2={ag['pairwise_diff_r2']:.4f}")
    v = report["verification"]
    print(
        f"Bit-exact i32/i64 check:      {v['bit_exact_test_rows_checked']} test rows + "
        f"{v['golden_vectors_checked']} golden vectors, {v['bit_exact_mismatches'] + v['golden_mismatches']} mismatches | "
        f"float-vs-i32 err: mean={v['mean_float_vs_quant_err_bps']:.2f} bps, max={v['max_float_vs_quant_err_bps']:.2f} bps | "
        f"monotone violations={v['monotone_check']['violations']}"
    )
    print(f"Verdict: {d['recommendation']}")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(
        description="Offline neural operation ranker challenger & readable distillation scaffold."
    )
    ap.add_argument("--csv", nargs="+", default=[], help="Counterfactual CSV(s) split leak-free by game_id.")
    ap.add_argument("--train", nargs="+", default=[], help="Explicit training counterfactual CSV(s).")
    ap.add_argument("--test", nargs="+", default=[], help="Explicit held-out test counterfactual CSV(s).")
    ap.add_argument("--smoke-test", action="store_true", help="Run fast synthetic CPU smoke test (<3s, zero external data).")
    ap.add_argument("--features", default="", help="Comma-separated fog-safe feature column list (default: auto-detect).")
    ap.add_argument("--group-col", default="game_id", help="Group column for leak-free splits (default: game_id).")
    ap.add_argument("--float-features", action="store_true", help="Scale float CSV feature columns by 1000 into permille i32.")
    ap.add_argument("--delta-scale", type=float, default=1.0, help="Divisor to convert delta_win column into [-1, 1] probability delta.")
    ap.add_argument("--monotone-features", default="", help="Monotonicity constraints, e.g. 'army_ratio:+,target_distance:-'.")
    ap.add_argument("--hidden", default="", help="Two hidden widths 'H1,H2' (default: 32,16; smoke-test: 16,8).")
    ap.add_argument("--epochs", type=int, default=0, help="Training epochs (default: 80; smoke-test: 45).")
    ap.add_argument("--lr", type=float, default=6e-3, help="AdamW learning rate.")
    ap.add_argument("--weight-decay", type=float, default=1e-2, help="AdamW weight decay.")
    ap.add_argument("--dropout", type=float, default=0.05, help="Dropout for PyTorch backend.")
    ap.add_argument("--l2-readable", type=float, default=10.0, help="L2 regularization for readable additive ranker.")
    ap.add_argument("--distill-alpha", type=float, default=1.0, help="Weight on neural teacher vs true delta_win during distillation (1.0=pure).")
    ap.add_argument("--backend", choices=("auto", "torch", "stdlib"), default="auto", help="Training backend.")
    ap.add_argument("--amp", choices=("auto", "bf16", "fp16", "off"), default="auto", help="CUDA mixed-precision mode.")
    ap.add_argument("--val-frac", type=float, default=0.15, help="Validation fraction of distinct games.")
    ap.add_argument("--test-frac", type=float, default=0.15, help="Test fraction of distinct games (when using --csv or --smoke-test).")
    ap.add_argument("--reopen-gain-pp", type=float, default=3.0, help="RFC Q4 neural-over-readable threshold in pp.")
    ap.add_argument("--distill-loss-frac", type=float, default=0.5, help="RFC Q4 distillation loss fraction threshold.")
    ap.add_argument("--rules-version", type=int, default=167, help="Engine RULES_VERSION tag for exported artifacts.")
    ap.add_argument("--seed", type=int, default=42, help="Deterministic RNG seed.")
    ap.add_argument("--out-report", default="", help="Optional JSON path for full evaluation + distillation report.")
    ap.add_argument("--out-neural", default="", help="Optional JSON path for quantized neural MLP export + golden vectors.")
    ap.add_argument("--out-readable", default="", help="Optional JSON path for distilled readable additive ranker export.")
    ap.add_argument("--out-rust-neural", default="", help="Optional Rust weights file for quantized neural MLP.")
    ap.add_argument("--out-rust-readable", default="", help="Optional Rust weights file for distilled readable additive ranker.")
    return ap.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    feature_cols = [c.strip() for c in args.features.split(",") if c.strip()] or None

    if args.smoke_test:
        full_ds = generate_synthetic_dataset(n_games=75, positions_per_game=3, seed=args.seed)
        train_ds, val_ds, test_ds = split_dataset_by_group(
            full_ds, val_frac=args.val_frac, test_frac=args.test_frac, seed=args.seed
        )
        default_hidden = [16, 8]
        default_epochs = 45
        default_mono = "army_ratio:+"
    elif args.train and args.test:
        raw_train = load_counterfactual_csv(
            args.train,
            feature_cols=feature_cols,
            group_col=args.group_col,
            float_features=args.float_features,
            delta_scale=args.delta_scale,
        )
        test_ds = load_counterfactual_csv(
            args.test,
            feature_cols=list(raw_train.feature_names),
            group_col=args.group_col,
            float_features=args.float_features,
            delta_scale=args.delta_scale,
            op_kinds=raw_train.op_kinds,
        )
        # Assert strict disjointness between supplied train and test CSVs.
        overlap = set(raw_train.groups) & set(test_ds.groups)
        if overlap:
            raise ValueError(f"train and test CSVs share {len(overlap)} group(s), e.g. {sorted(overlap)[:3]}")
        train_ds, val_ds = split_train_val_by_group(raw_train, val_frac=args.val_frac, seed=args.seed)
        default_hidden = [32, 16]
        default_epochs = 80
        default_mono = ""
    elif args.csv:
        full_ds = load_counterfactual_csv(
            args.csv,
            feature_cols=feature_cols,
            group_col=args.group_col,
            float_features=args.float_features,
            delta_scale=args.delta_scale,
        )
        train_ds, val_ds, test_ds = split_dataset_by_group(
            full_ds, val_frac=args.val_frac, test_frac=args.test_frac, seed=args.seed
        )
        default_hidden = [32, 16]
        default_epochs = 80
        default_mono = ""
    else:
        raise SystemExit("Provide --smoke-test, --csv <files...>, or --train <files...> --test <files...>")

    hidden = [int(x.strip()) for x in args.hidden.split(",") if x.strip()] if args.hidden else default_hidden
    epochs = args.epochs if args.epochs > 0 else default_epochs
    mono_str = args.monotone_features if args.monotone_features else default_mono
    monotone_spec = parse_monotone_spec(mono_str, train_ds.feature_names)

    report, neural_export, distilled_readable = run_pipeline(
        train_ds=train_ds,
        val_ds=val_ds,
        test_ds=test_ds,
        hidden=hidden,
        monotone_spec=monotone_spec,
        backend=args.backend,
        amp=args.amp,
        epochs=epochs,
        lr=args.lr,
        weight_decay=args.weight_decay,
        dropout=args.dropout,
        l2_readable=args.l2_readable,
        distill_alpha=args.distill_alpha,
        reopen_gain_pp=args.reopen_gain_pp,
        distill_loss_frac=args.distill_loss_frac,
        rules_version=args.rules_version,
        seed=args.seed,
        n_boot=250 if args.smoke_test else 500,
    )

    _print_summary(report)

    def _write_json(path: str, payload: dict[str, Any]) -> None:
        os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(payload, fh, indent=2)

    if args.out_report:
        _write_json(args.out_report, report)
    if args.out_neural:
        _write_json(args.out_neural, neural_export)
    if args.out_readable:
        _write_json(args.out_readable, distilled_readable)

    summary = (
        f"Rules {args.rules_version}, test_games={report['splits']['test_games']}, "
        f"neural_lift={report['models']['neural_challenger_i32']['policy_lift_pp']:+.2f}pp, "
        f"distilled_lift={report['models']['distilled_readable_i32']['policy_lift_pp']:+.2f}pp"
    )
    if args.out_rust_neural:
        os.makedirs(os.path.dirname(os.path.abspath(args.out_rust_neural)), exist_ok=True)
        with open(args.out_rust_neural, "w", encoding="utf-8") as fh:
            fh.write(format_rust_neural_weights(neural_export, args.rules_version, summary))
    if args.out_rust_readable:
        os.makedirs(os.path.dirname(os.path.abspath(args.out_rust_readable)), exist_ok=True)
        with open(args.out_rust_readable, "w", encoding="utf-8") as fh:
            fh.write(format_rust_readable_weights(distilled_readable, args.rules_version, summary))

    return 0


if __name__ == "__main__":
    sys.exit(main())
