#!/usr/bin/env python3
"""Offline PyTorch neural challenger & readable distillation for Normal AI op ranking (RFC #3236).

Consumes counterfactual CSVs produced by `crates/sim/examples/op_opportunity_bench.rs` and
compares on identical leak-free connected-component splits:
  1. Direct readable additive `i32` ranker (`Candidate.terms`-compatible, 23 `f_*` features).
  2. Quantized `i32`/`i64` pairwise MLP challenger (PyTorch CPU/GPU, fp32).
  3. Distilled readable additive `i32` ranker with CI-gated RFC Q4 distillation verdict.

Governance (2026-12-08): never upload private human replays to Colab without approval; paid
GPU runs require per-issue maintainer approval after G2/G3 pass.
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
from dataclasses import dataclass, replace
from typing import Any

try:
    import torch
    import torch.nn as nn
    import torch.nn.functional as F

    HAS_TORCH = True
except ImportError:  # pragma: no cover
    torch = nn = F = None  # type: ignore[assignment]
    HAS_TORCH = False

FEAT_SCALE, WEIGHT_SCALE, SCORE_SCALE = 1000, 1024, 10_000
OUTPUT_FLOAT_UNIT, ACTIVATION_LIMIT = 10.0, 1_000_000
I32_MIN, I32_MAX, I64_MIN, I64_MAX = -(1 << 31), (1 << 31) - 1, -(1 << 63), (1 << 63) - 1
REQUIRED_COLUMNS = ("game_id", "map_seed", "turn", "seat", "op_kind", "delta_win", "finished_rate")
MIN_TEST_COMPONENTS = 20

# Canonical 23 fog-safe features emitted by crates/sim/examples/op_opportunity_bench.rs.
ALLOWED_FEATURES: tuple[str, ...] = (
    "f_op_is_strike", "f_op_is_defend", "f_op_is_expand", "f_op_buy",
    "f_strike_force_ratio", "f_strike_dist", "f_strike_walls", "f_strike_era_gap",
    "f_strike_treasury_ratio", "f_strike_active_wars", "f_strike_target_vp",
    "f_strike_home_threat", "f_strike_at_war", "f_strike_target_hp_pct",
    "f_strike_mil_ready", "f_strike_target_visible", "f_strike_turn_phase",
    "f_defend_home_threat", "f_defend_force_ratio", "f_defend_city_vp",
    "f_expand_cities_gap", "f_expand_home_threat", "f_expand_turn_phase",
)
ALLOWED_FEATURE_SET = frozenset(ALLOWED_FEATURES)


DEFAULT_CONFIG: dict[str, Any] = {
    "hidden": [32, 16], "epochs": 80, "lr": 3e-3, "weight_decay": 1e-2, "dropout": 0.05,
    "l2_readable": 10.0, "distill_alpha": 1.0, "val_frac": 0.15, "test_frac": 0.15,
    "split_seed": 1337, "seed": 42, "reopen_gain_pp": 3.0, "distill_loss_frac": 0.5,
    "min_test_components": MIN_TEST_COMPONENTS, "n_boot": 500, "rules_version": None,
}


def rust_div_i64(a: int, d: int) -> int:
    if d <= 0 or not (I64_MIN <= a <= I64_MAX):
        raise (ValueError if d <= 0 else OverflowError)(f"invalid rust_div_i64({a}, {d})")
    return -(abs(a) // d) if a < 0 else (a // d)


def add_i64(a: int, b: int) -> int:
    s = a + b
    if not (I64_MIN <= s <= I64_MAX):
        raise OverflowError(f"i64 overflow: {a} + {b}")
    return s


def check_i32(val: int, label: str = "value") -> int:
    iv = int(val)
    if not (I32_MIN <= iv <= I32_MAX):
        raise OverflowError(f"{label} overflows i32: {iv}")
    return iv


def round_i32(val: float, label: str = "weight") -> int:
    if not math.isfinite(val):
        raise ValueError(f"non-finite {label}: {val}")
    return check_i32(int(round(val)), label)


def sha256_file(path: str) -> str:
    with open(path, "rb") as fh:
        return hashlib.file_digest(fh, "sha256").hexdigest()


@dataclass(frozen=True)
class CandidateRow:
    game_id: str
    map_seed: int
    source_kind: str
    turn: int
    seat: int
    player_id: str
    op_kind: str
    target_id: int
    features_i32: tuple[int, ...]
    delta_win: float
    disc_delta_win: float | None
    conf_delta_win: float | None
    group_key: str = ""

    @property
    def pos_key(self) -> tuple[str, int, int, int]:
        return (self.game_id, self.map_seed, self.turn, self.seat)

    @property
    def game_map_seat(self) -> tuple[str, int, int]:
        return (self.game_id, self.map_seed, self.seat)


@dataclass(frozen=True)
class Dataset:
    rows: tuple[CandidateRow, ...]
    feature_names: tuple[str, ...]
    positions: dict[tuple[str, int, int, int], tuple[int, ...]]
    groups: tuple[str, ...]
    rules_version: int | None = None
    input_hashes: dict[str, str] | None = None


def build_dataset(
    rows: list[CandidateRow], feature_names: tuple[str, ...],
    *, rules_version: int | None = None, input_hashes: dict[str, str] | None = None, recompute_components: bool = True,
) -> Dataset:
    """Build Dataset with connected components over (game_id, map_seed, seat[, player_id])."""
    if not rows or any(fn not in ALLOWED_FEATURE_SET for fn in feature_names):
        raise ValueError("dataset must be non-empty with allowlisted f_* features only")
    assigned = list(rows)
    if recompute_components:
        parent: dict[tuple[Any, ...], tuple[Any, ...]] = {}

        def find(x: tuple[Any, ...]) -> tuple[Any, ...]:
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x

        anchors = []
        for r in rows:
            tags: list[tuple[Any, ...]] = [("game", r.game_id), ("map", r.map_seed), ("seat", r.game_map_seat)]
            if r.player_id:
                tags.append(("player", r.player_id))
            for t in tags:
                parent.setdefault(t, t)
            for t in tags[1:]:
                ra, rb = find(tags[0]), find(t)
                if ra != rb:
                    parent[max(ra, rb)] = min(ra, rb)
            anchors.append(tags[0])
        assigned = [replace(r, group_key=f"cc:{':'.join(map(str, find(a)))}") for r, a in zip(rows, anchors)]
    pos_map: dict[tuple[str, int, int, int], list[int]] = defaultdict(list)
    for idx, r in enumerate(assigned):
        if len(r.features_i32) != len(feature_names):
            raise ValueError(f"feature width mismatch: expected {len(feature_names)}, got {len(r.features_i32)}")
        pos_map[r.pos_key].append(idx)
    for pk, idxs in pos_map.items():
        n_cont = sum(1 for i in idxs if assigned[i].op_kind == "continue")
        if n_cont != 1:
            raise ValueError(f"position {pk} must have exactly 1 'continue' row (found {n_cont})")
    return Dataset(
        tuple(assigned), tuple(feature_names), {k: tuple(v) for k, v in sorted(pos_map.items())},
        tuple(sorted({r.group_key for r in assigned})), rules_version, dict(input_hashes) if input_hashes else None,
    )


def load_counterfactual_csv(
    paths: list[str], *, feature_cols: list[str] | None = None, float_features: bool = False,
    delta_scale: float = 1.0, expected_rules_version: int | None = None,
) -> Dataset:
    """Load `op_opportunity_bench.rs` CSV(s) with exact allowlist and integrity checks."""
    if not paths or delta_scale <= 0.0 or not math.isfinite(delta_scale):
        raise ValueError("need at least one CSV path and positive finite delta_scale")
    if feature_cols is not None and (not feature_cols or any(c not in ALLOWED_FEATURE_SET for c in feature_cols)):
        raise ValueError(f"refusing non-allowlisted feature_cols: {feature_cols}")

    def parse_delta(raw: str, label: str, loc: str) -> float:
        val = float(raw.strip()) / delta_scale
        if not math.isfinite(val) or abs(val) > 1.0 + 1e-9:
            raise ValueError(f"{loc}: {label}={val!r} outside [-1.0, 1.0]")
        return max(-1.0, min(1.0, val))

    def parse_unit_rate(raw: str | None, label: str, loc: str) -> float:
        s = (raw or "").strip()
        if not s:
            raise ValueError(f"{loc}: blank required rate column {label!r}")
        val = float(s)
        if not math.isfinite(val) or val < 0.0 - 1e-9 or val > 1.0 + 1e-9:
            raise ValueError(f"{loc}: {label}={raw!r} outside [0.0, 1.0]")
        return max(0.0, min(1.0, val))

    resolved: tuple[str, ...] | None = None
    seen_keys: set[tuple[str, int, int, int, str, int, int]] = set()
    seen_rv: set[int] = set()
    missing_rv_rows = 0
    hashes: dict[str, str] = {}
    rows: list[CandidateRow] = []
    for path in paths:
        hashes[path] = sha256_file(path)
        with open(path, newline="", encoding="utf-8") as fh:
            reader = csv.DictReader(fh)
            fields = [f.strip() for f in (reader.fieldnames or [])]
            if any(c not in fields for c in REQUIRED_COLUMNS) or ("op_took" not in fields and "op_took_rate" not in fields):
                raise ValueError(f"CSV {path!r} missing required column(s) from {REQUIRED_COLUMNS} or op_took")
            took_col = "op_took" if "op_took" in fields else "op_took_rate"
            cur_feats = tuple(feature_cols) if feature_cols is not None else ALLOWED_FEATURES
            if not cur_feats or any(c not in fields for c in cur_feats) or (resolved is not None and resolved != cur_feats):
                raise ValueError(f"CSV {path!r} missing or mismatched allowlisted f_* features: {cur_feats}")
            resolved = cur_feats
            for line_num, rec in enumerate(reader, start=2):
                loc = f"{path}:{line_num}"
                gid, op = rec["game_id"].strip(), rec["op_kind"].strip().lower()
                if not gid or not op:
                    raise ValueError(f"{loc}: blank game_id or op_kind")
                mseed, turn, seat = int(rec["map_seed"]), int(rec["turn"]), int(rec["seat"])
                tid = int(rec["target_id"]) if (rec.get("target_id") or "").strip() else -1
                buy = int(rec["op_buy"]) if (rec.get("op_buy") or "").strip() else 0
                dkey = (gid, mseed, turn, seat, op, tid, buy)
                if dkey in seen_keys:
                    raise ValueError(f"{loc}: duplicate candidate row {dkey}")
                seen_keys.add(dkey)
                fin_rate = parse_unit_rate(rec.get("finished_rate"), "finished_rate", loc)
                if fin_rate < 1.0 - 1e-9:
                    raise ValueError(f"{loc}: incomplete rollout row finished_rate={fin_rate!r} (< 1.0)")
                took_rate = parse_unit_rate(rec.get(took_col), took_col, loc)
                if op != "continue" and took_rate < 1.0 - 1e-9:
                    continue
                rv_s = (rec.get("rules_version") or "").strip()
                if rv_s:
                    seen_rv.add(int(rv_s))
                    if len(seen_rv) > 1:
                        raise ValueError(f"{loc}: mixed rules_version {sorted(seen_rv)}")
                else:
                    missing_rv_rows += 1
                dw = parse_delta(rec["delta_win"], "delta_win", loc)
                disc_s, conf_s = (rec.get("disc_delta_win") or "").strip(), (rec.get("conf_delta_win") or "").strip()
                disc = None if (not disc_s or disc_s.lower() in ("none", "null")) else parse_delta(disc_s, "disc_delta_win", loc)
                conf = None if (not conf_s or conf_s.lower() in ("none", "null")) else parse_delta(conf_s, "conf_delta_win", loc)
                feats = tuple(round_i32(float(rec[c]) * FEAT_SCALE, c) if float_features else check_i32(int(rec[c].strip()), c) for c in resolved)
                rows.append(CandidateRow(
                    gid, mseed, (rec.get("source_kind") or "selfplay").strip(), turn, seat,
                    (rec.get("player_id") or "").strip(), op, tid, feats, dw, disc, conf,
                ))
    if seen_rv and missing_rv_rows > 0:
        raise ValueError(f"mixed versioned ({sorted(seen_rv)}) and unversioned ({missing_rv_rows}) rows")
    csv_rv = next(iter(seen_rv)) if seen_rv else None
    if expected_rules_version is not None and csv_rv != expected_rules_version:
        raise ValueError(f"observed CSV rules_version={csv_rv!r} != expected_rules_version={expected_rules_version!r}")
    assert resolved is not None
    return build_dataset(rows, resolved, rules_version=csv_rv, input_hashes=hashes)


def verify_leak_free(*splits: Dataset) -> dict[str, Any]:
    """Dynamically verify strict disjointness across splits on games, maps, seats, players & components."""
    axes = (
        ("shared_games", lambda ds: {r.game_id for r in ds.rows}),
        ("shared_maps", lambda ds: {r.map_seed for r in ds.rows}),
        ("shared_game_map_seats", lambda ds: {r.game_map_seat for r in ds.rows}),
        ("shared_players", lambda ds: {r.player_id for r in ds.rows if r.player_id}),
        ("shared_components", lambda ds: set(ds.groups)),
    )
    counts = {
        name: len(set().union(*(s[i] & s[j] for i in range(len(s)) for j in range(i + 1, len(s)))))
        for name, fn in axes for s in ([fn(sp) for sp in splits],)
    }
    return {"verified": all(v == 0 for v in counts.values()), **counts}


def split_train_val_test(
    ds: Dataset, val_frac: float = 0.15, test_frac: float = 0.15, split_seed: int = 1337, *, pre_test_ds: Dataset | None = None,
) -> tuple[Dataset, Dataset, Dataset]:
    """ONE shared connected-component split helper with a fixed, training-independent split seed."""
    if not (0.0 < val_frac < 0.5) or (pre_test_ds is None and not (0.0 < test_frac < 0.5 and val_frac + test_frac < 0.9)):
        raise ValueError(f"invalid split fractions: val={val_frac}, test={test_frac}")
    if pre_test_ds is not None and not verify_leak_free(ds, pre_test_ds)["verified"]:
        raise ValueError(f"train and test splits leak entities: {verify_leak_free(ds, pre_test_ds)}")
    groups = sorted(ds.groups, key=lambda g: hashlib.sha256(f"{split_seed}:{g}".encode("utf-8")).hexdigest())
    n, min_g = len(groups), (2 if pre_test_ds is not None else 3)
    if n < min_g:
        raise ValueError(f"need at least {min_g} connected components, got {n}")
    def sub(allow: set[str]) -> Dataset:
        return build_dataset(
            [r for r in ds.rows if r.group_key in allow], ds.feature_names,
            rules_version=ds.rules_version, input_hashes=ds.input_hashes, recompute_components=False,
        )
    if pre_test_ds is not None:
        nv = max(1, min(n - 1, int(round(n * val_frac))))
        tr, va, te = sub(set(groups[nv:])), sub(set(groups[:nv])), pre_test_ds
    else:
        nt, nv = max(1, int(round(n * test_frac))), max(1, int(round(n * val_frac)))
        while nt + nv >= n:
            nt, nv = (nt - 1, nv) if (nt >= nv and nt > 1) else (nt, nv - 1)
        te, va, tr = sub(set(groups[:nt])), sub(set(groups[nt : nt + nv])), sub(set(groups[nt + nv :]))
    if not verify_leak_free(tr, va, te)["verified"]:
        raise ValueError(f"split failed leak-free verification: {verify_leak_free(tr, va, te)}")
    return tr, va, te


def parse_monotone_spec(spec_str: str, feature_names: tuple[str, ...]) -> list[tuple[str, int, int]]:
    out, idx_map, seen = [], {name: i for i, name in enumerate(feature_names)}, set()
    for tok in (t.strip() for t in spec_str.split(",") if t.strip()):
        parts = [p.strip() for p in tok.split(":")]
        if len(parts) != 3 or parts[1] not in idx_map or parts[2] not in ("+", "-", "+1", "-1"):
            raise ValueError(f"invalid per-op monotone spec {tok!r}; use 'op_kind:f_<op>_...:+|-'")
        op, fname, sign = parts[0].lower(), parts[1], (1 if parts[2] in ("+", "+1") else -1)
        if not fname.startswith(f"f_{op}_") or idx_map[fname] in seen:
            raise ValueError(f"monotone feature {fname!r} must uniquely match prefix 'f_{op}_'")
        seen.add(idx_map[fname])
        out.append((op, idx_map[fname], sign))
    return out


def build_pairs_by_position(
    ds: Dataset, pos_keys: list[tuple[str, int, int, int]] | None = None, min_margin: float = 1e-4,
) -> list[tuple[int, int, float]]:
    pairs: list[tuple[int, int, float]] = []
    for pk in (pos_keys if pos_keys is not None else ds.positions.keys()):
        idxs = ds.positions[pk]
        for a in range(len(idxs)):
            for b in range(a + 1, len(idxs)):
                ia, ib = idxs[a], idxs[b]
                diff = ds.rows[ia].delta_win - ds.rows[ib].delta_win
                if abs(diff) > min_margin:
                    pairs.append((ia, ib, diff * OUTPUT_FLOAT_UNIT) if diff > 0 else (ib, ia, -diff * OUTPUT_FLOAT_UNIT))
    return pairs


def eval_quantized_mlp_i64(export: dict[str, Any], x_i32: tuple[int, ...] | list[int]) -> int:
    scale, limit = int(export["weight_scale"]), int(export["activation_limit"])
    a = [check_i32(v, "x_i32") for v in x_i32]
    for layer in export["layers"]:
        nxt = []
        for row_w, b_val in zip(layer["w"], layer["b"]):
            acc = 0
            for av, wv in zip(a, row_w):
                acc = add_i64(acc, av * check_i32(wv, "w_i32"))
            z = add_i64(rust_div_i64(acc, scale), check_i32(b_val, "b_i32"))
            nxt.append(max(-limit, min(limit, 0 if (layer["relu"] and z < 0) else z)))
        a = nxt
    return a[0]


def eval_readable_i64(readable: dict[str, Any], features_i32: tuple[int, ...] | list[int]) -> tuple[int, list[tuple[str, int]]]:
    fnames, weights = readable["feature_names"], readable["weights"]
    if len(features_i32) != len(fnames) or len(weights) != len(fnames):
        raise ValueError(f"readable width mismatch: x={len(features_i32)}, names={len(fnames)}, weights={len(weights)}")
    scale = int(readable["feat_scale"])
    bias = check_i32(int(readable.get("bias", 0)), "bias")
    acc, terms, terms_sum = 0, [], 0
    if bias != 0:
        terms.append(("bias", bias))
        terms_sum = add_i64(terms_sum, bias)
    for fname, xv, wv in zip(fnames, features_i32, weights):
        prod = int(check_i32(int(xv), "x_i32")) * int(check_i32(int(wv), "w_i32"))
        acc = add_i64(acc, prod)
        term = rust_div_i64(prod, scale)
        if term != 0:
            terms.append((fname, term))
            terms_sum = add_i64(terms_sum, term)
    total = add_i64(bias, rust_div_i64(acc, scale))
    rem = total - terms_sum
    if rem != 0:
        terms.append(("rounding", rem))
    return total, terms


def verify_monotone_i64(export: dict[str, Any], mono: list[tuple[str, int, int]], ds: Dataset, seed: int = 42) -> dict[str, Any]:
    if not mono:
        return {"checked": True, "constraints": 0, "violations": 0}
    h1_m, h2_m, (l0, l1, l2) = int(export["monotone_h1"]), int(export["monotone_h2"]), export["layers"]
    sv = (
        sum(1 for _op, fi, s in mono for u, rw in enumerate(l0["w"]) if (u < h1_m and ((s > 0 and rw[fi] < 0) or (s < 0 and rw[fi] > 0))) or (u >= h1_m and rw[fi] != 0))
        + sum(1 for v, rw in enumerate(l1["w"]) for u in range(h1_m) if (v < h2_m and rw[u] < 0) or (v >= h2_m and rw[u] != 0))
        + sum(1 for v in range(h2_m) if l2["w"][0][v] < 0)
    )
    rng, ev = random.Random(seed), 0
    for op, fi, s in mono:
        for r in [row for row in ds.rows if row.op_kind == op][:24]:
            base, hi_x = eval_quantized_mlp_i64(export, r.features_i32), list(r.features_i32)
            hi_x[fi] += rng.randint(50, 500)
            hi = eval_quantized_mlp_i64(export, hi_x)
            ev += int((s > 0 and hi < base) or (s < 0 and hi > base))
    return {"checked": True, "constraints": len(mono), "structural_violations": sv, "empirical_violations": ev, "violations": sv + ev}


def check_training_health(loss_val: float, best_val_loss: float | None = None, step_label: str = "train") -> None:
    if not math.isfinite(loss_val) or (best_val_loss is not None and not math.isfinite(best_val_loss)):
        raise RuntimeError(f"training diverged at {step_label}: loss={loss_val!r}, best_val={best_val_loss!r}")


def quantize_mlp_weights(
    layers_float: list[tuple[list[list[float]], list[float], bool]], feature_names: tuple[str, ...],
    mono: list[tuple[str, int, int]], h1_m: int, h2_m: int, golden_inputs: list[tuple[int, ...]],
) -> dict[str, Any]:
    q_layers = [
        {"in": len(w[0]), "out": len(w), "w": [[round_i32(v * WEIGHT_SCALE, "w") for v in row] for row in w], "b": [round_i32(v * FEAT_SCALE, "b") for v in b], "relu": is_relu}
        for w, b, is_relu in layers_float
    ]
    if mono:
        w1_q, w2_q, w3_q = q_layers[0]["w"], q_layers[1]["w"], q_layers[2]["w"]
        for _op, fi, s in mono:
            for u in range(len(w1_q)):
                w1_q[u][fi] = (max(0, w1_q[u][fi]) if s > 0 else min(0, w1_q[u][fi])) if u < h1_m else 0
        for v in range(len(w2_q)):
            for u in range(h1_m):
                w2_q[v][u] = max(0, w2_q[v][u]) if v < h2_m else 0
        for v in range(h2_m):
            w3_q[0][v] = max(0, w3_q[0][v])
    exp: dict[str, Any] = {
        "weight_scale": WEIGHT_SCALE, "feat_scale": FEAT_SCALE, "score_scale": SCORE_SCALE, "activation_limit": ACTIVATION_LIMIT,
        "in_dim": q_layers[0]["in"], "hidden": [q_layers[0]["out"], q_layers[1]["out"]], "feature_names": list(feature_names),
        "monotone_spec": [f"{op}:{feature_names[fi]}:{'+' if s > 0 else '-'}" for op, fi, s in mono],
        "monotone_h1": h1_m, "monotone_h2": h2_m, "layers": q_layers,
    }
    exp["golden"] = [{"x": list(x), "score_bps": eval_quantized_mlp_i64(exp, x)} for x in golden_inputs[:8]]
    return exp


def fit_readable_ridge_torch(ds: Dataset, targets_10pp: list[float], l2: float = 10.0, mode: str = "direct_counterfactual") -> dict[str, Any]:
    if not HAS_TORCH:
        raise RuntimeError("PyTorch is required for training")
    d, dx, dy, wt = len(ds.feature_names), [], [], []
    for idxs in ds.positions.values():
        for a in range(len(idxs)):
            for b in range(a + 1, len(idxs)):
                ia, ib = idxs[a], idxs[b]
                diff = targets_10pp[ia] - targets_10pp[ib]
                if abs(diff) > 1e-6:
                    dx.append([(fa - fb) / float(FEAT_SCALE) for fa, fb in zip(ds.rows[ia].features_i32, ds.rows[ib].features_i32)])
                    dy.append(diff)
                    wt.append(abs(diff))
    if not dx:
        w_i32 = [0] * d
    else:
        sw = torch.tensor(wt, dtype=torch.float64).sqrt()
        xw = torch.tensor(dx, dtype=torch.float64) * sw.unsqueeze(1)
        w_f = torch.linalg.solve(xw.T @ xw + float(l2) * torch.eye(d, dtype=torch.float64), xw.T @ (torch.tensor(dy, dtype=torch.float64) * sw)).tolist()
        w_i32 = [round_i32(v * FEAT_SCALE, "readable_w") for v in w_f]
    return {
        "mode": mode, "feat_scale": FEAT_SCALE, "score_scale": SCORE_SCALE,
        "score_unit": "bps", "feature_names": list(ds.feature_names), "weights": w_i32,
    }


def build_mlp_module(in_dim: int, h1: int, h2: int, dropout: float) -> Any:
    if not HAS_TORCH:
        raise RuntimeError("PyTorch is required for training")
    if not math.isfinite(dropout) or not (0.0 <= dropout < 1.0):
        raise ValueError(f"invalid dropout: {dropout!r} (expected 0.0 <= dropout < 1.0)")

    class OpRankerMLP(nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.fcs = nn.ModuleList([nn.Linear(in_dim, h1), nn.Linear(h1, h2), nn.Linear(h2, 1)])
            self.drop = nn.Dropout(dropout) if dropout > 0.0 else nn.Identity()

        def forward(self, x: Any) -> Any:
            return self.fcs[2](self.drop(F.relu(self.fcs[1](self.drop(F.relu(self.fcs[0](x))))))).squeeze(-1)

    return OpRankerMLP()


def train_mlp_torch(
    train_ds: Dataset, val_ds: Dataset, test_ds: Dataset, cfg: dict[str, Any], mono: list[tuple[str, int, int]],
) -> tuple[dict[str, Any], list[float], list[float], dict[str, Any]]:
    if not HAS_TORCH:
        raise RuntimeError("PyTorch is required for training")
    seed, epochs = int(cfg["seed"]), int(cfg["epochs"])
    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)
    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")

    def to_xy(ds: Dataset) -> tuple[Any, Any]:
        return (
            torch.tensor([[v / float(FEAT_SCALE) for v in r.features_i32] for r in ds.rows], dtype=torch.float32, device=dev),
            torch.tensor([r.delta_win * OUTPUT_FLOAT_UNIT for r in ds.rows], dtype=torch.float32, device=dev),
        )

    def pair_t(ps: list[tuple[int, int, float]], m: dict[int, int] | None = None) -> tuple[Any, Any, Any]:
        return (
            torch.tensor([m[p[0]] if m else p[0] for p in ps], dtype=torch.long, device=dev),
            torch.tensor([m[p[1]] if m else p[1] for p in ps], dtype=torch.long, device=dev),
            torch.tensor([p[2] for p in ps], dtype=torch.float32, device=dev),
        )

    x_tr, y_tr = to_xy(train_ds)
    x_va, y_va = to_xy(val_ds)
    x_te, _ = to_xy(test_ds)
    iw_va, il_va, gap_va = pair_t(build_pairs_by_position(val_ds))
    h1, h2 = int(cfg["hidden"][0]), int(cfg["hidden"][1])
    h1_m, h2_m = (max(1, h1 // 2), max(1, h2 // 2)) if mono else (0, 0)
    model = build_mlp_module(len(train_ds.feature_names), h1, h2, float(cfg["dropout"])).to(dev)

    def project_mono() -> None:
        if mono:
            with torch.no_grad():
                for _op, fi, s in mono:
                    model.fcs[0].weight[:h1_m, fi].clamp_(min=0.0) if s > 0 else model.fcs[0].weight[:h1_m, fi].clamp_(max=0.0)
                    model.fcs[0].weight[h1_m:, fi].zero_()
                model.fcs[1].weight[:h2_m, :h1_m].clamp_(min=0.0)
                model.fcs[1].weight[h2_m:, :h1_m].zero_()
                model.fcs[2].weight[:, :h2_m].clamp_(min=0.0)

    def loss_fn(sc: Any, iw: Any, il: Any, g: Any, yt: Any) -> Any:
        d = sc[iw] - sc[il] if iw.numel() > 0 else None
        base = ((g * F.softplus(-d)).sum() + 0.125 * (g * (d - g).pow(2)).sum()) / g.sum().clamp(min=1e-6) if d is not None else sc.new_zeros(())
        return base + 0.025 * (sc - yt).pow(2).mean()

    project_mono()
    opt = torch.optim.AdamW([
        {"params": [p for n, p in model.named_parameters() if not n.endswith(".bias")], "weight_decay": float(cfg["weight_decay"])},
        {"params": [p for n, p in model.named_parameters() if n.endswith(".bias")], "weight_decay": 0.0},
    ], lr=float(cfg["lr"]))
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, epochs))
    best_val, best_state, pkeys, rng = float("inf"), None, list(train_ds.positions.keys()), random.Random(seed)
    bsize = min(64, max(8, len(pkeys) // 5))
    for ep in range(epochs):
        model.train()
        rng.shuffle(pkeys)
        for start in range(0, len(pkeys), bsize):
            bk = pkeys[start : start + bsize]
            ridxs = [ri for pk in bk for ri in train_ds.positions[pk]]
            iw, il, g = pair_t(build_pairs_by_position(train_ds, pos_keys=bk), {ri: i for i, ri in enumerate(ridxs)})
            opt.zero_grad(set_to_none=True)
            loss = loss_fn(model(x_tr[ridxs]), iw, il, g, y_tr[ridxs])
            check_training_health(float(loss.item()), step_label=f"epoch {ep}")
            loss.backward()
            opt.step()
            project_mono()
        sched.step()
        model.eval()
        with torch.no_grad():
            vl = float(loss_fn(model(x_va), iw_va, il_va, gap_va, y_va).item())
            check_training_health(vl, step_label=f"val epoch {ep}")
            if vl < best_val:
                best_val, best_state = vl, {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
    check_training_health(best_val, best_val, step_label="final")
    assert best_state is not None
    model.load_state_dict(best_state)
    model.eval()
    with torch.no_grad():
        tr_fl, te_fl = model(x_tr).detach().cpu().tolist(), model(x_te).detach().cpu().tolist()
    exp = quantize_mlp_weights(
        [(fc.weight.detach().cpu().tolist(), fc.bias.detach().cpu().tolist(), i < 2) for i, fc in enumerate(model.fcs)],
        train_ds.feature_names, mono, h1_m, h2_m, [r.features_i32 for r in (val_ds.rows or train_ds.rows)],
    )
    return exp, tr_fl, te_fl, {
        "backend": "torch", "device": f"{dev.type}:{torch.cuda.get_device_name(0) if dev.type == 'cuda' else 'cpu'}",
        "best_val_loss": round(best_val, 6), "params": sum(p.numel() for p in model.parameters()),
    }


def evaluate_ranker_scores(ds: Dataset, scores_bps: list[int], min_margin: float = 1e-4) -> dict[str, Any]:
    """Evaluate integer scores using split-salt confirmation for unbiased oracle lift & regret."""
    if len(scores_bps) != len(ds.rows):
        raise ValueError("scores length mismatch")
    pol, naive_or, conf_or, conf_pol, hits, ties, total = [], [], [], [], 0, 0, 0
    for idxs in ds.positions.values():
        chosen = max(idxs, key=lambda i: (scores_bps[i], -i))
        pol.append(ds.rows[chosen].delta_win)
        naive_or.append(max(ds.rows[i].delta_win for i in idxs))
        if all(ds.rows[i].disc_delta_win is not None and ds.rows[i].conf_delta_win is not None for i in idxs):
            dbest = max(idxs, key=lambda i: (float(ds.rows[i].disc_delta_win), -i))  # type: ignore[arg-type]
            conf_or.append(float(ds.rows[dbest].conf_delta_win))  # type: ignore[arg-type]
            conf_pol.append(float(ds.rows[chosen].conf_delta_win))  # type: ignore[arg-type]
        for a in range(len(idxs)):
            for b in range(a + 1, len(idxs)):
                ddw = ds.rows[idxs[a]].delta_win - ds.rows[idxs[b]].delta_win
                if abs(ddw) > min_margin:
                    total += 1
                    ds_v = scores_bps[idxs[a]] - scores_bps[idxs[b]]
                    ties += int(ds_v == 0)
                    hits += int((ddw > 0 and ds_v > 0) or (ddw < 0 and ds_v < 0))
    n, has_conf = max(1, len(pol)), (len(conf_or) == len(ds.positions) and bool(conf_or))
    c_or = round(100.0 * sum(conf_or) / len(conf_or), 4) if has_conf else None
    c_reg = round(c_or - 100.0 * sum(conf_pol) / len(conf_pol), 4) if (has_conf and c_or is not None) else None
    return {
        "positions": len(pol), "components": len(ds.groups), "policy_lift_pp": round(100.0 * sum(pol) / n, 4),
        "oracle_lift_pp": c_or, "mean_regret_pp": c_reg, "naive_oracle_lift_pp": round(100.0 * sum(naive_or) / n, 4),
        "split_salt_confirmed": has_conf, "pairwise_acc_pct": round(100.0 * (hits + 0.5 * ties) / max(1, total), 2), "pairs_evaluated": total,
    }


def teacher_student_agreement(ds: Dataset, teacher_bps: list[int], student_bps: list[int]) -> dict[str, Any]:
    pa = pt = t1 = 0
    td, sd = [], []
    for idxs in ds.positions.values():
        t1 += int(max(idxs, key=lambda i: (teacher_bps[i], -i)) == max(idxs, key=lambda i: (student_bps[i], -i)))
        for a in range(len(idxs)):
            for b in range(a + 1, len(idxs)):
                dt, dv = teacher_bps[idxs[a]] - teacher_bps[idxs[b]], student_bps[idxs[a]] - student_bps[idxs[b]]
                td.append(float(dt))
                sd.append(float(dv))
                if dt != 0:
                    pt += 1
                    pa += int((dt > 0 and dv > 0) or (dt < 0 and dv < 0))
    mean_t = sum(td) / len(td) if td else 0.0
    tot = sum((t - mean_t) ** 2 for t in td)
    r2 = 1.0 - sum((s - t) ** 2 for s, t in zip(sd, td)) / tot if tot > 1e-9 else 0.0
    return {"top1_agreement_pct": round(100.0 * t1 / max(1, len(ds.positions)), 2), "pairwise_agreement_pct": round(100.0 * pa / max(1, pt), 2), "pairwise_diff_r2": round(r2, 4)}


def cluster_bootstrap_diff_ci(
    ds: Dataset, scores_a: list[int], scores_b: list[int] | None = None, n_boot: int = 500, seed: int = 42,
) -> tuple[float, float | None, float | None]:
    """Paired component-cluster bootstrap 95% CI for `lift_pp(A) - lift_pp(B)` (or vs 0 if `scores_b` is None).

    Returns `(point, None, None)` when fewer than 2 connected clusters are present or `n_boot <= 0`.
    """
    by_c: dict[str, list[float]] = defaultdict(list)
    for idxs in ds.positions.values():
        ia = max(idxs, key=lambda i: (scores_a[i], -i))
        dw_b = ds.rows[max(idxs, key=lambda i: (scores_b[i], -i))].delta_win if scores_b is not None else 0.0
        by_c[ds.rows[idxs[0]].group_key].append(100.0 * (ds.rows[ia].delta_win - dw_b))
    clusters = sorted(by_c.keys())
    if not clusters:
        return 0.0, None, None
    pt = sum(d for c in clusters for d in by_c[c]) / sum(len(by_c[c]) for c in clusters)
    if len(clusters) < 2 or n_boot <= 0:
        return round(pt, 4), None, None
    stats, rng = [(sum(by_c[c]), len(by_c[c])) for c in clusters], random.Random(seed)
    n_c = len(stats)
    samples = sorted(
        sum(s[0] for s in draw) / max(1, sum(s[1] for s in draw))
        for draw in ([stats[rng.randrange(n_c)] for _ in range(n_c)] for _ in range(n_boot))
    )
    return round(pt, 4), round(samples[int(math.floor(0.025 * (n_boot - 1)))], 4), round(samples[int(math.ceil(0.975 * (n_boot - 1)))], 4)


VALID_COMPARATORS = ("direct_readable_i32", "distilled_readable_i32")


def select_readable_comparator(dir_val_m: dict[str, Any], dist_val_m: dict[str, Any]) -> str:
    """Select the readable comparator strictly on validation lift before inspecting test metrics."""
    return "distilled_readable_i32" if float(dist_val_m["policy_lift_pp"]) >= float(dir_val_m["policy_lift_pp"]) else "direct_readable_i32"


def compute_distillation_verdict(
    direct_m: dict[str, Any], neural_m: dict[str, Any], distilled_m: dict[str, Any], agreement: dict[str, Any],
    nn_dist_ci: tuple[float, float | None, float | None], nn_dir_ci: tuple[float, float | None, float | None],
    nn_inc_ci: tuple[float, float | None, float | None] | None = None,
    *,
    selected_comparator: str = "distilled_readable_i32",
    reopen_gain_pp: float = 3.0, distill_loss_frac_threshold: float = 0.5,
    selected_inc_ci: tuple[float, float | None, float | None] | None = None,
    n_test_components: int | None = None, min_test_components: int = MIN_TEST_COMPONENTS,
) -> dict[str, Any]:
    """CI-gated RFC Q4 distillation verdict using the validation-selected comparator consistently."""
    if selected_comparator not in VALID_COMPARATORS:
        raise ValueError(f"invalid selected_comparator {selected_comparator!r}; expected one of {VALID_COMPARATORS}")
    dl, nl, stl = float(direct_m["policy_lift_pp"]), float(neural_m["policy_lift_pp"]), float(distilled_m["policy_lift_pp"])
    nn_dir, gap = round(nl - dl, 4), round(nl - stl, 4)
    if selected_comparator == "distilled_readable_i32":
        sel_lift, nn_sel, nn_sel_ci = stl, gap, nn_dist_ci
    else:
        sel_lift, nn_sel, nn_sel_ci = dl, nn_dir, nn_dir_ci
    loss_f = round(gap / nn_dir, 4) if nn_dir > 1e-6 else None
    ret_f = round(1.0 - gap / nn_dir, 4) if nn_dir > 1e-6 else None
    n_comp = int(neural_m["components"]) if (n_test_components is None and "components" in neural_m) else n_test_components
    powered = (
        (n_comp is None or n_comp >= min_test_components)
        and nn_sel_ci[1] is not None and nn_sel_ci[2] is not None
        and nn_dist_ci[1] is not None and nn_dist_ci[2] is not None
        and nn_dir_ci[1] is not None and nn_dir_ci[2] is not None
        and (nn_inc_ci is None or nn_inc_ci[1] is not None)
    )
    # Explicit separate requirement: neural must clear 0 in CI against both readable models to reopen.
    nn_beats_both_readable_ci = bool(
        nn_dist_ci[1] is not None and nn_dist_ci[1] > 0.0
        and nn_dir_ci[1] is not None and nn_dir_ci[1] > 0.0
    )
    reopen = bool(
        powered
        and nn_sel >= reopen_gain_pp
        and nn_sel_ci[1] is not None and nn_sel_ci[1] > 0.0
        and nn_beats_both_readable_ci
        and (True if nn_inc_ci is None else (nn_inc_ci[1] is not None and nn_inc_ci[1] > 0.0))
        and loss_f is not None and loss_f > distill_loss_frac_threshold
    )
    readable_beats_inc = (
        selected_inc_ci[1] is not None and selected_inc_ci[1] > 0.0
        if selected_inc_ci is not None
        else sel_lift > 0.0
    )
    ci_str = (
        f"[{nn_sel_ci[1]:+.2f}, {nn_sel_ci[2]:+.2f}]"
        if (nn_sel_ci[1] is not None and nn_sel_ci[2] is not None)
        else "unavailable"
    )
    if reopen:
        verdict = "OFFLINE_PRESCREEN_REOPEN_CANDIDATE"
        rec = (
            f"{verdict}: neural exceeds selected readable ({selected_comparator}) by {nn_sel:+.2f} pp "
            f"(95% CI {ci_str}, beats both readable CIs={nn_beats_both_readable_ci}) and distillation loses "
            f"{loss_f * 100.0:.1f}%; verify in G3 full games."
        )
    elif (not powered) or (nn_sel_ci[2] is None) or nn_sel_ci[2] >= reopen_gain_pp or not readable_beats_inc:
        verdict = "INCONCLUSIVE"
        rec = (
            f"{verdict}: offline evidence does not clear CI-gated bar (components={n_comp}, min={min_test_components}, "
            f"comparator={selected_comparator}, neural vs selected readable = {nn_sel:+.2f} pp, 95% CI {ci_str}, "
            f"selected readable = {sel_lift:+.2f} pp, beats both readable CIs={nn_beats_both_readable_ci})."
        )
    else:
        verdict = "KEEP_READABLE"
        rec = (
            f"{verdict}: selected readable additive model ({selected_comparator}) clears incumbent CI and stays "
            f"within RFC Q4 tolerance (neural vs selected readable = {nn_sel:+.2f} pp, 95% CI {ci_str}); "
            "evaluate in G3 full games."
        )
    return {
        "verdict": verdict, "direct_readable_lift_pp": dl, "neural_lift_pp": nl, "distilled_readable_lift_pp": stl,
        "val_selected_readable_comparator": selected_comparator, "selected_readable_lift_pp": round(sel_lift, 4),
        "neural_over_direct_pp": nn_dir, "distillation_gap_pp": gap, "neural_over_selected_readable_pp": nn_sel,
        "distillation_loss_fraction": loss_f, "distillation_retained_fraction": ret_f,
        "neural_vs_distilled_ci95_pp": list(nn_dist_ci), "neural_vs_direct_ci95_pp": list(nn_dir_ci),
        "neural_vs_selected_readable_ci95_pp": list(nn_sel_ci),
        "nn_beats_both_readable_ci": nn_beats_both_readable_ci,
        "neural_vs_incumbent_ci95_pp": list(nn_inc_ci) if nn_inc_ci is not None else None,
        "selected_readable_vs_incumbent_ci95_pp": list(selected_inc_ci) if selected_inc_ci is not None else None,
        "test_components": n_comp, "min_test_components": min_test_components,
        "teacher_student_agreement": agreement, "reopen_gain_threshold_pp": reopen_gain_pp,
        "distill_loss_fraction_threshold": distill_loss_frac_threshold, "reopen_2026_12_08_prescreen": reopen,
        "recommendation": rec,
    }


def run_pipeline(
    train_ds: Dataset, val_ds: Dataset, test_ds: Dataset, cfg: dict[str, Any], mono: list[tuple[str, int, int]],
    *, input_hashes: dict[str, str] | None = None,
) -> tuple[dict[str, Any], dict[str, Any], dict[str, Any]]:
    cfg = {**DEFAULT_CONFIG, **cfg}
    alpha, seed, n_boot = float(cfg["distill_alpha"]), int(cfg["seed"]), int(cfg["n_boot"])
    if not (0.0 <= alpha <= 1.0) or len(cfg["hidden"]) != 2 or min(cfg["hidden"]) < 2 or int(cfg["epochs"]) < 1:
        raise ValueError("invalid training/distillation hyperparameters")
    t0, leak = time.time(), verify_leak_free(train_ds, val_ds, test_ds)
    if not leak["verified"]:
        raise ValueError(f"leakage across splits: {leak}")
    y_tr = [r.delta_win * OUTPUT_FLOAT_UNIT for r in train_ds.rows]
    direct = fit_readable_ridge_torch(train_ds, y_tr, l2=float(cfg["l2_readable"]), mode="direct_counterfactual")
    dir_te = [eval_readable_i64(direct, r.features_i32)[0] for r in test_ds.rows]
    dir_m = evaluate_ranker_scores(test_ds, dir_te)
    nn_exp, _tr_fl, te_fl, tmeta = train_mlp_torch(train_ds, val_ds, test_ds, cfg, mono)
    nn_tr = [eval_quantized_mlp_i64(nn_exp, r.features_i32) for r in train_ds.rows]
    nn_te = [eval_quantized_mlp_i64(nn_exp, r.features_i32) for r in test_ds.rows]
    nn_m = evaluate_ranker_scores(test_ds, nn_te)
    qerr = [abs(fl * FEAT_SCALE - float(qb)) for fl, qb in zip(te_fl, nn_te)]
    mchk = verify_monotone_i64(nn_exp, mono, test_ds, seed=seed)
    if mchk["violations"] != 0:
        raise AssertionError(f"verification failed: monotone={mchk}")
    dmode = "distilled_from_neural" if alpha == 1.0 else ("direct_counterfactual" if alpha == 0.0 else "blended_distillation")
    dist = fit_readable_ridge_torch(
        train_ds, [alpha * (sb / float(FEAT_SCALE)) + (1.0 - alpha) * yt for sb, yt in zip(nn_tr, y_tr)],
        l2=float(cfg["l2_readable"]), mode=dmode,
    )
    dist_pairs = [eval_readable_i64(dist, r.features_i32) for r in test_ds.rows]
    terms_ok = all(sum(v for _, v in terms) == s for s, terms in dist_pairs)
    if not terms_ok:
        raise AssertionError("readable Candidate.terms sum invariant violated")
    dist_te = [s for s, _ in dist_pairs]
    dist_m = evaluate_ranker_scores(test_ds, dist_te)
    # Select readable comparator strictly on validation before touching test labels.
    dir_va_m = evaluate_ranker_scores(val_ds, [eval_readable_i64(direct, r.features_i32)[0] for r in val_ds.rows])
    dist_va_m = evaluate_ranker_scores(val_ds, [eval_readable_i64(dist, r.features_i32)[0] for r in val_ds.rows])
    comparator_name = select_readable_comparator(dir_va_m, dist_va_m)
    sel_te = dist_te if comparator_name == "distilled_readable_i32" else dir_te
    verdict = compute_distillation_verdict(
        dir_m, nn_m, dist_m, teacher_student_agreement(test_ds, nn_te, dist_te),
        cluster_bootstrap_diff_ci(test_ds, nn_te, dist_te, n_boot=n_boot, seed=seed),
        cluster_bootstrap_diff_ci(test_ds, nn_te, dir_te, n_boot=n_boot, seed=seed + 1),
        cluster_bootstrap_diff_ci(test_ds, nn_te, None, n_boot=n_boot, seed=seed + 2),
        selected_comparator=comparator_name,
        reopen_gain_pp=float(cfg["reopen_gain_pp"]), distill_loss_frac_threshold=float(cfg["distill_loss_frac"]),
        selected_inc_ci=cluster_bootstrap_diff_ci(test_ds, sel_te, None, n_boot=n_boot, seed=seed + 3),
        n_test_components=len(test_ds.groups), min_test_components=int(cfg["min_test_components"]),
    )
    splits_meta = {
        f"{k}_{m}": v for k, ds in (("train", train_ds), ("val", val_ds), ("test", test_ds))
        for m, v in (("rows", len(ds.rows)), ("components", len(ds.groups)), ("positions", len(ds.positions)))
    }
    report = {
        "observed_rules_version": train_ds.rules_version,
        "assumed_rules_version": cfg["rules_version"] if train_ds.rules_version is None else None,
        "rules_version": train_ds.rules_version,
        "elapsed_sec": round(time.time() - t0, 3), "config": {**cfg, "monotone_spec": nn_exp["monotone_spec"]},
        "input_files": dict(input_hashes or train_ds.input_hashes or {}), "trainer": tmeta,
        "splits": {**splits_meta, "leak_free_verified": leak["verified"], "leak_check": leak},
        "schema": {"feature_names": list(train_ds.feature_names), "monotone_spec": nn_exp["monotone_spec"]},
        "verification": {
            "golden_vectors_exported": len(nn_exp["golden"]),
            "max_float_vs_quant_err_bps": round(max(qerr), 3) if qerr else 0.0,
            "mean_float_vs_quant_err_bps": round(sum(qerr) / max(1, len(qerr)), 3),
            "monotone_check": mchk, "readable_terms_sum_verified": terms_ok,
        },
        "models": {"direct_readable_i32": dir_m, "neural_challenger_i32": nn_m, "distilled_readable_i32": dist_m},
        "distillation": verdict,
    }
    return report, nn_exp, dist


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Offline PyTorch op-ranker challenger & readable distillation.")
    for flag, kw in (
        ("--csv", {"nargs": "+", "default": []}), ("--train", {"nargs": "+", "default": []}), ("--test", {"nargs": "+", "default": []}),
        ("--features", {"default": ""}), ("--float-features", {"action": "store_true"}), ("--delta-scale", {"type": float, "default": 1.0}),
        ("--monotone-features", {"default": ""}), ("--hidden", {"default": "32,16"}), ("--epochs", {"type": int, "default": 80}),
        ("--lr", {"type": float, "default": 3e-3}), ("--weight-decay", {"type": float, "default": 1e-2}),
        ("--dropout", {"type": float, "default": 0.05}), ("--l2-readable", {"type": float, "default": 10.0}),
        ("--distill-alpha", {"type": float, "default": 1.0}), ("--val-frac", {"type": float, "default": 0.15}),
        ("--test-frac", {"type": float, "default": 0.15}), ("--split-seed", {"type": int, "default": 1337}),
        ("--seed", {"type": int, "default": 42}), ("--reopen-gain-pp", {"type": float, "default": 3.0}),
        ("--distill-loss-frac", {"type": float, "default": 0.5}), ("--rules-version", {"type": int, "default": None}),
        ("--out-report", {"default": ""}), ("--out-neural", {"default": ""}), ("--out-readable", {"default": ""}),
    ):
        ap.add_argument(flag, **kw)
    args = ap.parse_args(argv)
    fcols = [c.strip() for c in args.features.split(",") if c.strip()] or None
    if args.train and args.test:
        raw_tr = load_counterfactual_csv(args.train, feature_cols=fcols, float_features=args.float_features, delta_scale=args.delta_scale, expected_rules_version=args.rules_version)
        te_ds = load_counterfactual_csv(args.test, feature_cols=list(raw_tr.feature_names), float_features=args.float_features, delta_scale=args.delta_scale, expected_rules_version=raw_tr.rules_version)
        if raw_tr.rules_version is None and te_ds.rules_version is not None:
            raise ValueError(f"unversioned --train paired with versioned --test (rules_version={te_ds.rules_version})")
        hashes = {**(raw_tr.input_hashes or {}), **(te_ds.input_hashes or {})}
        train_ds, val_ds, test_ds = split_train_val_test(raw_tr, val_frac=args.val_frac, split_seed=args.split_seed, pre_test_ds=te_ds)
    elif args.csv:
        full_ds = load_counterfactual_csv(args.csv, feature_cols=fcols, float_features=args.float_features, delta_scale=args.delta_scale, expected_rules_version=args.rules_version)
        hashes = dict(full_ds.input_hashes or {})
        train_ds, val_ds, test_ds = split_train_val_test(full_ds, val_frac=args.val_frac, test_frac=args.test_frac, split_seed=args.split_seed)
    else:
        raise SystemExit("Provide --csv <files...> or --train <files...> --test <files...>")
    cfg = {k: getattr(args, k) for k in DEFAULT_CONFIG if hasattr(args, k)}
    cfg["hidden"] = [int(x.strip()) for x in args.hidden.split(",") if x.strip()]
    report, nn_exp, rd_exp = run_pipeline(
        train_ds, val_ds, test_ds, cfg, parse_monotone_spec(args.monotone_features, train_ds.feature_names), input_hashes=hashes
    )
    print(f"Verdict: {report['distillation']['verdict']} | {report['distillation']['recommendation']}")
    for p, obj in ((args.out_report, report), (args.out_neural, nn_exp), (args.out_readable, rd_exp)):
        if p:
            os.makedirs(os.path.dirname(os.path.abspath(p)), exist_ok=True)
            with open(p, "w", encoding="utf-8") as fh:
                json.dump(obj, fh, indent=2)
    return 0


if __name__ == "__main__":
    sys.exit(main())
