#!/usr/bin/env python3
"""Colab GPU / PyTorch trainer for Legatum Layer 3 value_fn.rs quantized integer MLP.

Reads train.csv and test.csv produced by `crates/sim/examples/value_fn_data.rs`:
    seed,turn,seat,won,f0,f1,...,f17

Evaluates:
  1. Current hardcoded value_fn.rs weights (exact integer math)
  2. Converged L2 linear logistic regression (IRLS Newton-Raphson, exact i32)
  3. Compact PyTorch MLPs (18->32->16->1, 19->32->16->1, 19->64->32->1, ResMLP)
     trained on GPU, quantized to exact i32/i64 truncating fixed-point arithmetic
     matching Rust/WASM bit-for-bit.

Optionally emits `crates/ai/src/search/value_fn_weights.rs` (`--out-rust`) with
zero-allocation static arrays, `TRAINED_RULES_VERSION`, and golden test vectors.
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import time
from collections import defaultdict

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

FEATURE_NAMES = [
    "vp_progress",
    "vp_gap_leader",
    "cities_share",
    "cities_gap_leader",
    "pop_own",
    "army_share",
    "army_gap_leader",
    "science_share",
    "science_gap_leader",
    "prod_own_rate",
    "economy_share",
    "gold_net_rate",
    "era_lead",
    "active_wars",
    "threatened_cities",
    "capitals_and_wonders",
    "strategic_supply",
    "phase_vp_interaction",
]
NUM_FEATURES = len(FEATURE_NAMES)

# Baseline constants from crates/ai/src/search/value_fn.rs (pre-Rules-119 linear fit).
CURRENT_BIAS = -1635
CURRENT_WEIGHTS = [
    -11, 487, 320, 761, 80, 217, 647, 388, 1565,
    586, 461, 30, 229, -311, -279, -15, 158, 484,
]

WEIGHT_SCALE = 1024
ACTIVATION_LIMIT = 1_000_000


def load_csv(paths: list[str]):
    seeds, turns, seats, y, x18, x19 = [], [], [], [], [], []
    for path in paths:
        with open(path, newline="") as f:
            reader = csv.reader(f)
            next(reader, None)
            for line in reader:
                if not line or len(line) < 4 + NUM_FEATURES:
                    continue
                seed = int(line[0])
                turn = int(line[1])
                seat = int(line[2])
                won = int(line[3])
                feats = [int(line[4 + k]) for k in range(NUM_FEATURES)]
                phase = max(0, min(1500, (turn * 1000) // 200))
                seeds.append(seed)
                turns.append(turn)
                seats.append(seat)
                y.append(won)
                x18.append(feats)
                x19.append(feats + [phase])
    return {
        "seed": np.array(seeds, dtype=np.int64),
        "turn": np.array(turns, dtype=np.int32),
        "seat": np.array(seats, dtype=np.int32),
        "y": np.array(y, dtype=np.float32),
        "x18_i32": np.array(x18, dtype=np.int64),
        "x19_i32": np.array(x19, dtype=np.int64),
        "x18": np.array(x18, dtype=np.float32) / 1000.0,
        "x19": np.array(x19, dtype=np.float32) / 1000.0,
    }


def sigmoid_np(z: np.ndarray) -> np.ndarray:
    z = np.clip(z, -30.0, 30.0)
    return 1.0 / (1.0 + np.exp(-z))


def eval_metrics(data: dict, logits: np.ndarray) -> dict:
    y = data["y"]
    turns = data["turn"]
    seeds = data["seed"]
    p = np.clip(sigmoid_np(logits), 1e-7, 1.0 - 1e-7)

    ll = float(-np.mean(y * np.log(p) + (1.0 - y) * np.log(1.0 - p)))
    brier = float(np.mean((p - y) ** 2))
    base_brier = float(np.mean((1.0 / 6.0 - y) ** 2))
    skill = (1.0 - brier / base_brier) * 100.0

    phases = {}
    for name, lo, hi in [("early_T20_40", 0, 45), ("mid_T60_100", 46, 105), ("late_T120_180", 106, 999)]:
        m = (turns >= lo) & (turns <= hi)
        if np.any(m):
            p_m, y_m = p[m], y[m]
            ll_m = float(-np.mean(y_m * np.log(p_m) + (1.0 - y_m) * np.log(1.0 - p_m)))
            b_m = float(np.mean((p_m - y_m) ** 2))
            bb_m = float(np.mean((1.0 / 6.0 - y_m) ** 2))
            phases[name] = {"ll": round(ll_m, 4), "skill_pct": round((1.0 - b_m / bb_m) * 100.0, 2)}

    groups = defaultdict(list)
    for idx in range(len(y)):
        groups[(int(seeds[idx]), int(turns[idx]))].append((float(logits[idx]), int(y[idx])))

    rank_hits, rank_total, top2_hits = 0, 0, 0
    for items in groups.values():
        if sum(lbl for _, lbl in items) != 1:
            continue
        items_sorted = sorted(items, key=lambda t: t[0], reverse=True)
        rank_total += 1
        if items_sorted[0][1] == 1:
            rank_hits += 1
        if any(lbl == 1 for _, lbl in items_sorted[:2]):
            top2_hits += 1

    return {
        "log_loss": round(ll, 5),
        "brier": round(brier, 5),
        "brier_skill_pct": round(skill, 2),
        "top1_winner_pct": round(100.0 * rank_hits / max(1, rank_total), 2),
        "top2_winner_pct": round(100.0 * top2_hits / max(1, rank_total), 2),
        "phases": phases,
    }


def eval_current_value_fn(data: dict) -> np.ndarray:
    x = data["x18_i32"]
    w = np.array(CURRENT_WEIGHTS, dtype=np.int64)
    dot = np.trunc((x @ w) / 1000.0).astype(np.int64)
    return (CURRENT_BIAS + dot).astype(np.float64) / 1000.0


def fit_irls_linear(x: np.ndarray, y: np.ndarray, l2: float = 25.0, max_iter: int = 25) -> np.ndarray:
    n, d = x.shape
    X = np.hstack([np.ones((n, 1), dtype=np.float64), x.astype(np.float64)])
    y64 = y.astype(np.float64)
    theta = np.zeros(d + 1, dtype=np.float64)
    theta[0] = math.log(1.0 / 5.0)
    reg = np.eye(d + 1, dtype=np.float64) * l2
    reg[0, 0] = 1e-6
    for _ in range(max_iter):
        z = np.clip(X @ theta, -30.0, 30.0)
        p = 1.0 / (1.0 + np.exp(-z))
        w = np.maximum(p * (1.0 - p), 1e-6)
        grad = X.T @ (y64 - p) - reg @ theta
        grad[0] += reg[0, 0] * theta[0]
        hess = (X.T * w) @ X + reg
        step = np.linalg.solve(hess, grad)
        max_step = float(np.max(np.abs(step)))
        scale = 1.0 if max_step <= 2.0 else 2.0 / max_step
        theta += scale * step
        if max_step < 1e-6:
            break
    return theta


class MLPModel(nn.Module):
    def __init__(self, in_dim: int, hidden: list[int], residual: bool = False, dropout: float = 0.0):
        super().__init__()
        self.in_dim = in_dim
        self.hidden = hidden
        self.residual = residual
        layers = []
        w = in_dim
        for h in hidden:
            layers.append(nn.Linear(w, h))
            w = h
        self.layers = nn.ModuleList(layers)
        self.out = nn.Linear(w, 1)
        self.skip = nn.Linear(in_dim, 1, bias=False) if residual else None
        self.drop = nn.Dropout(dropout) if dropout > 0 else nn.Identity()

    def forward(self, x):
        h = x
        for layer in self.layers:
            h = self.drop(F.relu(layer(h)))
        z = self.out(h).squeeze(-1)
        if self.skip is not None:
            z = z + self.skip(x).squeeze(-1)
        return z


def train_mlp(
    model: MLPModel,
    train_data: dict,
    feat_key: str,
    device: torch.device,
    epochs: int = 80,
    lr: float = 3e-3,
    weight_decay: float = 1e-2,
    seed: int = 42,
):
    torch.manual_seed(seed)
    np.random.seed(seed)
    model = model.to(device)

    unique_seeds = np.unique(train_data["seed"])
    val_seeds = set(unique_seeds[::10].tolist())
    is_val = np.array([int(s) in val_seeds for s in train_data["seed"]], dtype=np.bool_)
    is_tr = ~is_val

    x_all = torch.tensor(train_data[feat_key], dtype=torch.float32, device=device)
    y_all = torch.tensor(train_data["y"], dtype=torch.float32, device=device)
    x_tr, y_tr = x_all[is_tr], y_all[is_tr]
    x_va, y_va = x_all[is_val], y_all[is_val]

    decay_params = [p for n, p in model.named_parameters() if not n.endswith(".bias")]
    no_decay_params = [p for n, p in model.named_parameters() if n.endswith(".bias")]
    opt = torch.optim.AdamW(
        [
            {"params": decay_params, "weight_decay": weight_decay},
            {"params": no_decay_params, "weight_decay": 0.0},
        ],
        lr=lr,
    )
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=epochs)

    best_val = float("inf")
    best_state = None
    batch_size = 2048
    n_tr = x_tr.shape[0]

    for _ in range(epochs):
        model.train()
        perm = torch.randperm(n_tr, device=device)
        for start in range(0, n_tr, batch_size):
            b = perm[start : start + batch_size]
            loss = F.binary_cross_entropy_with_logits(model(x_tr[b]), y_tr[b])
            opt.zero_grad()
            loss.backward()
            opt.step()
        sched.step()

        model.eval()
        with torch.no_grad():
            val_loss = float(F.binary_cross_entropy_with_logits(model(x_va), y_va).item())
            if val_loss < best_val:
                best_val = val_loss
                best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}

    model.load_state_dict(best_state)
    model.eval()
    return model, best_val


def quantize_and_score_mlp(model: MLPModel, x_i32: np.ndarray) -> tuple[dict, np.ndarray]:
    q_layers = []
    for layer in list(model.layers) + [model.out]:
        w = layer.weight.detach().cpu().numpy()
        b = layer.bias.detach().cpu().numpy()
        w_q = np.rint(w * WEIGHT_SCALE).astype(np.int64)
        b_q = np.rint(b * 1000.0).astype(np.int64)
        q_layers.append((w_q, b_q, layer is not model.out))

    skip_q = None
    if model.skip is not None:
        skip_q = np.rint(model.skip.weight.detach().cpu().numpy() * WEIGHT_SCALE).astype(np.int64)

    def rust_div(a: np.ndarray, d: int) -> np.ndarray:
        return np.trunc(a / d).astype(np.int64)

    a = x_i32.astype(np.int64)
    for w_q, b_q, is_relu in q_layers:
        dot = a @ w_q.T
        z = rust_div(dot, WEIGHT_SCALE) + b_q[None, :]
        if is_relu:
            z = np.maximum(z, 0)
        a = np.clip(z, -ACTIVATION_LIMIT, ACTIVATION_LIMIT)

    out_milli = a[:, 0]
    if skip_q is not None:
        out_milli = out_milli + rust_div((x_i32.astype(np.int64) @ skip_q.T)[:, 0], WEIGHT_SCALE)

    export = {
        "weight_scale": WEIGHT_SCALE,
        "in_dim": model.in_dim,
        "hidden": model.hidden,
        "residual": model.residual,
        "layers": [
            {
                "in": int(w_q.shape[1]),
                "out": int(w_q.shape[0]),
                "w": w_q.astype(int).tolist(),
                "b": b_q.astype(int).tolist(),
                "relu": is_relu,
            }
            for w_q, b_q, is_relu in q_layers
        ],
        "skip_w": skip_q.astype(int).tolist()[0] if skip_q is not None else None,
        "golden": [
            {"x": x_i32[i].astype(int).tolist(), "score_milli": int(out_milli[i])}
            for i in range(min(8, len(x_i32)))
        ],
    }
    return export, out_milli.astype(np.float64) / 1000.0


def write_rust_weights(path: str, export: dict, rules_version: int, summary: str):
    """Emit zero-allocation static Rust arrays for 19->H1->H2->1 MLP."""
    assert export["in_dim"] == 19 and len(export["layers"]) == 3 and export["skip_w"] is None
    l0, l1, l2 = export["layers"]
    h1, h2 = l0["out"], l1["out"]

    def fmt_2d(mat):
        rows = [f"    [{', '.join(str(v) for v in row)}]," for row in mat]
        return "[\n" + "\n".join(rows) + "\n]"

    def fmt_1d(vec):
        return "[" + ", ".join(str(v) for v in vec) + "]"

    golden_rows = []
    for g in export["golden"]:
        golden_rows.append(f"    ({fmt_1d(g['x'])}, {g['score_milli']}),")

    src = f"""//! Auto-generated quantized integer MLP weights for `value_fn.rs`.
//! Generated by `tools/sim/train_value_fn_mlp.py` — do not edit by hand.
//! {summary}

/// Engine `RULES_VERSION` on which these weights were trained.
pub const TRAINED_RULES_VERSION: u32 = {rules_version};
/// Fixed-point weight scale (`1024 = 1.0`).
pub const MLP_WEIGHT_SCALE: i64 = {export['weight_scale']};
/// Input width: 18 `PositionFeatures` + `phase`.
pub const MLP_IN: usize = 19;
pub const MLP_H1: usize = {h1};
pub const MLP_H2: usize = {h2};
pub const MLP_ACTIVATION_LIMIT: i64 = {ACTIVATION_LIMIT};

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

/// Golden `(x19, expected_logit_milli)` vectors verified against Python exact integer inference.
#[cfg(test)]
#[rustfmt::skip]
pub const GOLDEN: &[([i32; MLP_IN], i64)] = &[
{chr(10).join(golden_rows)}
];
"""
    with open(path, "w") as f:
        f.write(src)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--train", nargs="+", required=True)
    ap.add_argument("--test", nargs="+", required=True)
    ap.add_argument("--rules-version", type=int, default=120)
    ap.add_argument("--out-report", default="/content/vfn_report.json")
    ap.add_argument("--out-best", default="/content/vfn_best_mlp.json")
    ap.add_argument("--out-rust", default="")
    args = ap.parse_args()

    t0 = time.time()
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    print(f"Device: {device}" + (f" ({torch.cuda.get_device_name(0)})" if device.type == "cuda" else ""))

    train_data = load_csv(args.train)
    test_data = load_csv(args.test)
    print(
        f"Loaded train={len(train_data['y'])} rows ({len(np.unique(train_data['seed']))} games), "
        f"test={len(test_data['y'])} rows ({len(np.unique(test_data['seed']))} games)"
    )

    results = {}
    results["0_current_value_fn_i32"] = eval_metrics(test_data, eval_current_value_fn(test_data))

    # Converged IRLS linear refit (18 features)
    th18 = fit_irls_linear(train_data["x18"], train_data["y"], l2=25.0)
    b18_q = int(round(th18[0] * 1000.0))
    w18_q = np.rint(th18[1:] * 1000.0).astype(np.int64)
    lin18_logits = (b18_q + np.trunc((test_data["x18_i32"] @ w18_q) / 1000.0)).astype(np.float64) / 1000.0
    results["1_irls_linear_18_i32"] = eval_metrics(test_data, lin18_logits)

    # Candidate 19-input quantized MLPs (all zero-alloc Rust compatible)
    specs = [
        ("2_mlp_19_32_16", [32, 16], 0.0, 1e-2),
        ("3_mlp_19_64_32_wd1e2", [64, 32], 0.05, 1e-2),
        ("4_mlp_19_64_32_wd2e2", [64, 32], 0.05, 2e-2),
        ("5_mlp_19_64_32_d10", [64, 32], 0.10, 1e-2),
    ]

    best_name, best_ll, best_export = None, float("inf"), None
    for name, hidden, drop, wd in specs:
        m = MLPModel(19, hidden, residual=False, dropout=drop)
        m, val_ll = train_mlp(m, train_data, "x19", device, epochs=90, lr=3e-3, weight_decay=wd)
        with torch.no_grad():
            fl_logits = m(torch.tensor(test_data["x19"], dtype=torch.float32, device=device)).cpu().numpy()
        q_export, q_logits = quantize_and_score_mlp(m, test_data["x19_i32"])
        metrics_q = eval_metrics(test_data, q_logits)
        metrics_q["val_bce"] = round(val_ll, 5)
        metrics_q["max_quant_err_logit"] = round(float(np.max(np.abs(fl_logits - q_logits))), 5)
        metrics_q["params"] = sum(p.numel() for p in m.parameters())
        results[name] = metrics_q
        if metrics_q["log_loss"] < best_ll:
            best_ll, best_name, best_export = metrics_q["log_loss"], name, q_export

    print("\n=== HELD-OUT TEST RESULTS (exact i32/i64 integer inference) ===")
    header = f"{'Model':<24} {'LogLoss':>8} {'BrierSk':>8} {'Top1%':>7} {'Top2%':>7} {'EarlySk':>8} {'MidSk':>8} {'LateSk':>8}"
    print(header)
    print("-" * len(header))
    for name, r in results.items():
        ph = r["phases"]
        print(
            f"{name:<24} {r['log_loss']:>8.5f} {r['brier_skill_pct']:>+7.2f}% "
            f"{r['top1_winner_pct']:>6.2f}% {r['top2_winner_pct']:>6.2f}% "
            f"{ph.get('early_T20_40', {}).get('skill_pct', 0):>+7.2f}% "
            f"{ph.get('mid_T60_100', {}).get('skill_pct', 0):>+7.2f}% "
            f"{ph.get('late_T120_180', {}).get('skill_pct', 0):>+7.2f}%"
        )

    report = {
        "rules_version": args.rules_version,
        "train_rows": int(len(train_data["y"])),
        "train_games": int(len(np.unique(train_data["seed"]))),
        "test_rows": int(len(test_data["y"])),
        "test_games": int(len(np.unique(test_data["seed"]))),
        "elapsed_sec": round(time.time() - t0, 1),
        "best_model": best_name,
        "irls_linear_18": {"bias": b18_q, "weights": w18_q.astype(int).tolist()},
        "results": results,
    }
    with open(args.out_report, "w") as f:
        json.dump(report, f, indent=2)
    if best_export is not None:
        best_export["name"] = best_name
        with open(args.out_best, "w") as f:
            json.dump(best_export, f, indent=2)
        if args.out_rust:
            summary = (
                f"Rules {args.rules_version}, {report['train_games']} train / {report['test_games']} test games, "
                f"best={best_name}, held-out log_loss={best_ll:.5f}, "
                f"brier_skill={results[best_name]['brier_skill_pct']:+.2f}%"
            )
            write_rust_weights(args.out_rust, best_export, args.rules_version, summary)
            print(f"Wrote Rust weights to {args.out_rust}")
    print(f"\nBest model: {best_name} (log_loss={best_ll:.5f}). Saved report to {args.out_report}")


if __name__ == "__main__":
    main()
