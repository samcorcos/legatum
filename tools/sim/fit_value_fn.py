#!/usr/bin/env python3
"""Offline L2-regularized logistic regression trainer for Legatum Layer 3 value_fn.

Stdlib-only (no numpy/scipy/torch). Reads CSV produced by:
    cargo run --release -p legatum-sim --example value_fn_data -- ...
Columns: seed,turn,seat,won,f0,f1,...,f17

Fits win probability P(won = 1 | x) = sigmoid(b + w . x) where features x are scaled
by 1/1000.0 (matching PositionFeatures::values fixed-point permille), using damped
Newton-Raphson (IRLS) with L2 penalty on weights (not intercept). Evaluates both full
fit and 5-fold seed-grouped cross-validation (log-loss, Brier score, Brier skill over
uniform 1/6 baseline, and reliability bins), and prints quantized i32 Rust constants.
"""

from __future__ import annotations

import argparse
import csv
import math
import sys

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


def sigmoid(z: float) -> float:
    if z >= 0.0:
        e = math.exp(-z)
        return 1.0 / (1.0 + e)
    e = math.exp(z)
    return e / (1.0 + e)


def solve_linear(a: list[list[float]], b: list[float]) -> list[float]:
    """Gaussian elimination with partial pivoting."""
    n = len(b)
    m = [row[:] + [rhs] for row, rhs in zip(a, b)]
    for col in range(n):
        pivot = max(range(col, n), key=lambda r: abs(m[r][col]))
        m[col], m[pivot] = m[pivot], m[col]
        diag = m[col][col]
        if abs(diag) < 1e-12:
            diag = 1e-12
        inv = 1.0 / diag
        for j in range(col, n + 1):
            m[col][j] *= inv
        for r in range(n):
            if r == col:
                continue
            f = m[r][col]
            if f != 0.0:
                for j in range(col, n + 1):
                    m[r][j] -= f * m[col][j]
    return [m[i][n] for i in range(n)]


def fit_logistic(
    rows: list[tuple[int, int, list[float]]], l2: float = 20.0, max_iter: int = 25
) -> list[float]:
    """Fit [bias, w0..w_{K-1}] maximizing log-likelihood - 0.5 * l2 * ||w||^2."""
    d = NUM_FEATURES + 1
    theta = [0.0] * d
    theta[0] = math.log(1.0 / 5.0)  # 6-player prior

    for _ in range(max_iter):
        grad = [0.0] * d
        hess = [[0.0] * d for _ in range(d)]

        for _, y, x in rows:
            z = theta[0] + sum(theta[k + 1] * x[k] for k in range(NUM_FEATURES))
            p = sigmoid(z)
            diff = y - p
            w_ir = max(p * (1.0 - p), 1e-6)

            grad[0] += diff
            hess[0][0] += w_ir
            for k in range(NUM_FEATURES):
                xk = x[k]
                grad[k + 1] += diff * xk
                hess[0][k + 1] += w_ir * xk
                hess[k + 1][0] += w_ir * xk
                wxk = w_ir * xk
                row_h = hess[k + 1]
                for j in range(k, NUM_FEATURES):
                    v = wxk * x[j]
                    row_h[j + 1] += v
                    if j != k:
                        hess[j + 1][k + 1] += v

        # L2 regularization on weights (not intercept).
        for k in range(1, d):
            grad[k] -= l2 * theta[k]
            hess[k][k] += l2
        hess[0][0] += 1e-6

        step = solve_linear(hess, grad)
        max_step = max(abs(s) for s in step)
        scale = 1.0 if max_step <= 2.0 else 2.0 / max_step
        for i in range(d):
            theta[i] += scale * step[i]
        if max_step < 1e-6:
            break

    return theta


def evaluate(rows: list[tuple[int, int, list[float]]], theta: list[float]) -> tuple[float, float, float]:
    n = len(rows)
    if n == 0:
        return 0.0, 0.0, 0.0
    ll = 0.0
    brier = 0.0
    base_brier = 0.0
    prior = 1.0 / 6.0
    for _, y, x in rows:
        z = theta[0] + sum(theta[k + 1] * x[k] for k in range(NUM_FEATURES))
        p = min(max(sigmoid(z), 1e-9), 1.0 - 1e-9)
        ll -= y * math.log(p) + (1 - y) * math.log(1.0 - p)
        brier += (p - y) ** 2
        base_brier += (prior - y) ** 2
    ll /= n
    brier /= n
    base_brier /= n
    skill = 1.0 - brier / base_brier if base_brier > 0 else 0.0
    return ll, brier, skill


def load_csv(path: str) -> list[tuple[int, int, list[float]]]:
    rows = []
    with open(path, newline="") as f:
        reader = csv.reader(f)
        header = next(reader, None)
        if header is None:
            return rows
        for line in reader:
            if not line or len(line) < 4 + NUM_FEATURES:
                continue
            seed = int(line[0])
            won = int(line[3])
            feats = [int(line[4 + k]) / 1000.0 for k in range(NUM_FEATURES)]
            rows.append((seed, won, feats))
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("csv_path", help="Training CSV from value_fn_data")
    ap.add_argument("--l2", type=float, default=25.0, help="L2 regularization strength")
    args = ap.parse_args()

    rows = load_csv(args.csv_path)
    if not rows:
        print("No rows loaded!", file=sys.stderr)
        return 1

    seeds = sorted({r[0] for r in rows})
    print(f"Loaded {len(rows)} rows across {len(seeds)} games (l2={args.l2})")

    # 5-fold seed-grouped cross-validation.
    folds = 5
    cv_preds: list[tuple[int, float]] = []
    for fold in range(folds):
        val_seeds = {s for i, s in enumerate(seeds) if i % folds == fold}
        tr = [r for r in rows if r[0] not in val_seeds]
        va = [r for r in rows if r[0] in val_seeds]
        th = fit_logistic(tr, l2=args.l2)
        for _, y, x in va:
            z = th[0] + sum(th[k + 1] * x[k] for k in range(NUM_FEATURES))
            cv_preds.append((y, min(max(sigmoid(z), 1e-9), 1.0 - 1e-9)))

    cv_ll = -sum(y * math.log(p) + (1 - y) * math.log(1.0 - p) for y, p in cv_preds) / len(cv_preds)
    cv_brier = sum((p - y) ** 2 for y, p in cv_preds) / len(cv_preds)
    base_brier = sum((1.0 / 6.0 - y) ** 2 for y, _ in cv_preds) / len(cv_preds)
    cv_skill = 1.0 - cv_brier / base_brier
    print(f"5-fold CV: log_loss={cv_ll:.4f}, brier={cv_brier:.4f}, brier_skill={cv_skill * 100:+.2f}%")

    # Full fit + integer quantization check.
    theta = fit_logistic(rows, l2=args.l2)
    tr_ll, tr_brier, tr_skill = evaluate(rows, theta)
    print(f"Full fit (float): log_loss={tr_ll:.4f}, brier={tr_brier:.4f}, brier_skill={tr_skill * 100:+.2f}%")

    q_theta = [round(v * 1000.0) / 1000.0 for v in theta]
    q_ll, q_brier, q_skill = evaluate(rows, q_theta)
    print(f"Full fit (i32)  : log_loss={q_ll:.4f}, brier={q_brier:.4f}, brier_skill={q_skill * 100:+.2f}%")

    print("\n--- Rust constants for crates/ai/src/search/value_fn.rs ---")
    print(f"pub const BIAS: i32 = {round(theta[0] * 1000.0)};")
    print("pub const WEIGHTS: [i32; NUM_FEATURES] = [")
    for k, name in enumerate(FEATURE_NAMES):
        print(f"    {round(theta[k + 1] * 1000.0)}, // {name}")
    print("];")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
