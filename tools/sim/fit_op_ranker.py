#!/usr/bin/env python3
"""Phase 2 G2 Opportunity Ceiling Analyzer & Readable Additive Integer Ranker (G2/G3 Pipeline).

Stdlib-only (no numpy/scipy/torch required). Reads counterfactual CSV or JSONL produced by:
    cargo run --release -p legatum-sim --example op_opportunity_bench -- ...

Capabilities:
1. Enforces leak-free cross-validation splits strictly grouped by `(game_id, map_seed, seat)`
   (or coarser `(game_id, map_seed)` via `--group-by game`).
2. Computes the exact G2 Opportunity Ceiling metric:
   - Fraction of prespecified opportunity windows where an independently confirmed alternative
     operation beats incumbent (`continue`) by >= +10 pp terminal WR, with 95% confidence
     interval clustered by `game_id`.
   - Reports split-salt independent confirmation (when `salts >= 2` / `conf_delta_win` present),
     held-out out-of-fold ranker confirmation (always available), and naive in-sample oracle
     side-by-side, broken down across All / Offense (`strike`) / Defense (`defend`) / `expand`.
3. Fits a compact, readable additive integer ranker (`i32` fixed-point weights matching
   `Candidate.terms`, `1000 = 1.0`) via L2-regularized pairwise logistic ranking loss weighted
   by `DeltaW(state, op_a) - DeltaW(state, op_b)`.
4. Evaluates strictly out-of-fold using exact quantized `i32` integer scoring:
   - Held-out pairwise accuracy
   - Held-out expected win-rate lift vs incumbent (with 95% cluster CI by `game_id`)
   - Remaining held-out regret vs confirmed & oracle ceilings (signals whether a Colab GPU
     neural challenger is warranted under the Consensus RFC's >= +3 pp rule).
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import random
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, Sequence

DEFAULT_FEATURE_NAMES: tuple[str, ...] = (
    "f_op_is_strike",
    "f_op_is_defend",
    "f_op_is_expand",
    "f_strike_force_ratio",
    "f_strike_dist",
    "f_strike_walls",
    "f_strike_era_gap",
    "f_strike_treasury_ratio",
    "f_strike_active_wars",
    "f_strike_target_vp",
    "f_strike_home_threat",
    "f_strike_at_war",
    "f_strike_target_hp_pct",
    "f_strike_mil_ready",
    "f_strike_target_visible",
    "f_strike_turn_phase",
    "f_defend_home_threat",
    "f_defend_force_ratio",
    "f_defend_city_vp",
    "f_expand_cities_gap",
    "f_expand_home_threat",
    "f_expand_turn_phase",
)

FEAT_SCALE = 1000
WEIGHT_SCALE = 1000
G2_DELTA_THRESHOLD = 0.10
G2_GO_WINDOW_FRACTION = 0.30
NEURAL_REGRET_THRESHOLD = 0.03


@dataclass(frozen=True)
class CandidateRow:
    game_id: str
    map_seed: int
    source_kind: str
    turn: int
    seat: int
    faction: str
    op_kind: str
    target_id: int
    op_buy: int
    salts: int
    features: tuple[int, ...]
    incumbent_won: float
    cand_won: float
    delta_win: float
    disc_delta_win: float
    conf_delta_win: float | None
    t20_captured: float
    t20_retained: float


@dataclass(frozen=True)
class OpportunityWindow:
    game_id: str
    map_seed: int
    turn: int
    seat: int
    candidates: tuple[CandidateRow, ...]

    @property
    def window_key(self) -> tuple[str, int, int, int]:
        return (self.game_id, self.map_seed, self.turn, self.seat)

    @property
    def game_seat_group(self) -> tuple[str, int, int]:
        return (self.game_id, self.map_seed, self.seat)

    @property
    def game_group(self) -> tuple[str, int]:
        return (self.game_id, self.map_seed)

    @property
    def alternatives(self) -> list[CandidateRow]:
        return [c for c in self.candidates if c.op_kind != "continue"]

    @property
    def has_split_salt_confirmation(self) -> bool:
        alts = self.alternatives
        return bool(alts) and all(c.conf_delta_win is not None for c in alts)


@dataclass(frozen=True)
class ClusterCI:
    estimate: float
    ci_low: float
    ci_high: float
    se_cluster: float
    n_windows: int
    n_games: int


def _parse_optional_float(raw: object) -> float | None:
    if raw is None:
        return None
    if isinstance(raw, (int, float)):
        return float(raw)
    s = str(raw).strip()
    if not s or s.lower() in ("none", "null", "nan"):
        return None
    return float(s)


def _row_from_mapping(
    mapping: dict[str, object], feature_names: Sequence[str]
) -> CandidateRow:
    feats = tuple(int(round(float(mapping[name]))) for name in feature_names)
    delta_win = float(mapping["delta_win"])
    disc_raw = mapping.get("disc_delta_win")
    disc_delta = float(disc_raw) if disc_raw not in (None, "") else delta_win
    conf_delta = _parse_optional_float(mapping.get("conf_delta_win"))
    return CandidateRow(
        game_id=str(mapping["game_id"]),
        map_seed=int(mapping.get("map_seed", 0)),
        source_kind=str(mapping.get("source_kind", "selfplay")),
        turn=int(mapping["turn"]),
        seat=int(mapping["seat"]),
        faction=str(mapping.get("faction", "")),
        op_kind=str(mapping["op_kind"]).strip().lower(),
        target_id=int(mapping.get("target_id", -1)),
        op_buy=int(mapping.get("op_buy", 0)),
        salts=int(mapping.get("salts", 1)),
        features=feats,
        incumbent_won=float(mapping["incumbent_won"]),
        cand_won=float(mapping["cand_won"]),
        delta_win=delta_win,
        disc_delta_win=disc_delta,
        conf_delta_win=conf_delta,
        t20_captured=float(mapping.get("t20_captured", 0.0)),
        t20_retained=float(mapping.get("t20_retained", 0.0)),
    )


def load_dataset(
    path: str | Path, fmt: str | None = None
) -> tuple[list[str], list[OpportunityWindow]]:
    """Load CSV or JSONL counterfactual dataset and group into OpportunityWindows."""
    p = Path(path)
    use_jsonl = (
        fmt == "jsonl"
        if fmt is not None
        else p.suffix.lower() in (".jsonl", ".ndjson")
    )

    rows: list[CandidateRow] = []
    feature_names: list[str] = []

    if use_jsonl:
        raw_dicts: list[dict[str, object]] = []
        with p.open("r", encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if not line:
                    continue
                raw_dicts.append(json.loads(line))
        if not raw_dicts:
            return list(DEFAULT_FEATURE_NAMES), []
        feature_names = [k for k in raw_dicts[0].keys() if k.startswith("f_")]
        if not feature_names:
            raise ValueError("No feature columns (f_*) found in JSONL input")
        for d in raw_dicts:
            rows.append(_row_from_mapping(d, feature_names))
    else:
        with p.open("r", encoding="utf-8", newline="") as fh:
            reader = csv.DictReader(fh)
            if reader.fieldnames is None:
                return list(DEFAULT_FEATURE_NAMES), []
            feature_names = [c for c in reader.fieldnames if c.startswith("f_")]
            if not feature_names:
                raise ValueError("No feature columns (f_*) found in CSV input")
            for record in reader:
                if not record or not record.get("game_id"):
                    continue
                rows.append(_row_from_mapping(record, feature_names))

    grouped: dict[tuple[str, int, int, int], list[CandidateRow]] = defaultdict(list)
    for row in rows:
        key = (row.game_id, row.map_seed, row.turn, row.seat)
        grouped[key].append(row)

    windows: list[OpportunityWindow] = []
    for key in sorted(grouped.keys()):
        cands = sorted(
            grouped[key],
            key=lambda c: (0 if c.op_kind == "continue" else 1, c.op_kind, c.target_id, c.op_buy),
        )
        windows.append(
            OpportunityWindow(
                game_id=key[0],
                map_seed=key[1],
                turn=key[2],
                seat=key[3],
                candidates=tuple(cands),
            )
        )
    return feature_names, windows


def make_grouped_folds(
    windows: Sequence[OpportunityWindow],
    n_folds: int = 5,
    group_by: str = "game_seat",
) -> list[tuple[list[OpportunityWindow], list[OpportunityWindow]]]:
    """Create deterministic leak-free CV folds strictly grouped by group_by.

    - `game_seat` (default): strictly grouped by `(game_id, map_seed, seat)`.
    - `game`: strictly grouped by `(game_id, map_seed)` (stronger cross-seat isolation).
    """
    if group_by not in ("game_seat", "game"):
        raise ValueError(f"Unknown group_by={group_by!r}; expected 'game_seat' or 'game'")

    def key_fn(w: OpportunityWindow) -> tuple:
        return w.game_seat_group if group_by == "game_seat" else w.game_group

    groups = sorted({key_fn(w) for w in windows})
    k = min(max(n_folds, 2), len(groups))
    if k < 2:
        raise ValueError(
            f"Need at least 2 distinct {group_by} groups for leak-free CV (found {len(groups)})"
        )

    group_to_fold = {g: idx % k for idx, g in enumerate(groups)}
    folds: list[tuple[list[OpportunityWindow], list[OpportunityWindow]]] = []
    for fold in range(k):
        train = [w for w in windows if group_to_fold[key_fn(w)] != fold]
        val = [w for w in windows if group_to_fold[key_fn(w)] == fold]
        # Hard anti-leakage assertion.
        train_keys = {key_fn(w) for w in train}
        val_keys = {key_fn(w) for w in val}
        assert train_keys.isdisjoint(val_keys), "Leakage detected between train and val folds!"
        folds.append((train, val))
    return folds


def cluster_ci_95(
    observations: Sequence[tuple[str, float]],
    n_boot: int = 2000,
    seed: int = 42,
) -> ClusterCI:
    """Compute mean estimate, analytical cluster-robust SE, and 95% cluster-bootstrap CI by game_id."""
    n_win = len(observations)
    if n_win == 0:
        return ClusterCI(0.0, 0.0, 0.0, 0.0, 0, 0)

    by_game: dict[str, list[float]] = defaultdict(list)
    for gid, val in observations:
        by_game[gid].append(float(val))
    game_ids = sorted(by_game.keys())
    g_count = len(game_ids)
    estimate = sum(val for _, val in observations) / n_win

    # Analytical cluster-robust SE for ratio estimator sum(y) / sum(n_g).
    if g_count > 1:
        n_bar = n_win / g_count
        sq_sum = 0.0
        for gid in game_ids:
            vals = by_game[gid]
            resid = sum(vals) - estimate * len(vals)
            sq_sum += resid * resid
        var_est = (g_count / (g_count - 1)) * sq_sum / ((g_count * n_bar) ** 2)
        se_cluster = math.sqrt(max(var_est, 0.0))
    else:
        se_cluster = 0.0

    # Deterministic seeded cluster bootstrap over games.
    if g_count <= 1 or n_boot <= 0:
        return ClusterCI(estimate, estimate, estimate, se_cluster, n_win, g_count)

    cluster_sums = [(sum(by_game[gid]), len(by_game[gid])) for gid in game_ids]
    rng = random.Random(seed)
    boot_means: list[float] = []
    for _ in range(n_boot):
        s_y = 0.0
        s_n = 0
        for _ in range(g_count):
            cy, cn = cluster_sums[rng.randrange(g_count)]
            s_y += cy
            s_n += cn
        boot_means.append(s_y / s_n if s_n > 0 else estimate)
    boot_means.sort()
    lo_idx = max(0, min(n_boot - 1, int(math.floor(0.025 * (n_boot - 1)))))
    hi_idx = max(0, min(n_boot - 1, int(math.ceil(0.975 * (n_boot - 1)))))
    return ClusterCI(
        estimate=estimate,
        ci_low=boot_means[lo_idx],
        ci_high=boot_means[hi_idx],
        se_cluster=se_cluster,
        n_windows=n_win,
        n_games=g_count,
    )


def _filter_alternatives(
    window: OpportunityWindow, op_kind_filter: str | None
) -> list[CandidateRow]:
    if op_kind_filter is None:
        return window.alternatives
    return [c for c in window.candidates if c.op_kind == op_kind_filter]


def compute_g2_opportunity_ceiling(
    windows: Sequence[OpportunityWindow],
    threshold: float = G2_DELTA_THRESHOLD,
    op_kind_filter: str | None = None,
    n_boot: int = 2000,
) -> dict[str, object]:
    """Compute exact G2 Opportunity Ceiling metrics (split-salt confirmed & naive oracle).

    For each prespecified opportunity window containing at least one eligible alternative:
    - Split-salt independent confirmation (when `conf_delta_win` is available):
        1. Select `best = argmax_{op} disc_delta_win` on discovery salts.
        2. Confirmed G2 hit = 1 iff `best.disc_delta_win >= threshold` AND `best.conf_delta_win >= threshold`.
        3. Unbiased confirmed lift = `best.conf_delta_win` if `best.disc_delta_win > 0` else `0.0`.
    - Naive in-sample oracle (for comparison only — subject to selection bias):
        1. Naive hit = 1 iff `max_{op} delta_win >= threshold`.
        2. Naive oracle lift = `max(0.0, max_{op} delta_win)`.
    """
    confirmed_hits: list[tuple[str, float]] = []
    confirmed_lifts: list[tuple[str, float]] = []
    naive_hits: list[tuple[str, float]] = []
    naive_lifts: list[tuple[str, float]] = []

    for w in windows:
        alts = _filter_alternatives(w, op_kind_filter)
        if not alts:
            continue

        best_overall = max(alts, key=lambda c: (c.delta_win, c.op_kind, -c.target_id))
        naive_hits.append((w.game_id, 1.0 if best_overall.delta_win >= threshold else 0.0))
        naive_lifts.append((w.game_id, max(0.0, best_overall.delta_win)))

        if all(c.conf_delta_win is not None for c in alts):
            best_disc = max(
                alts, key=lambda c: (c.disc_delta_win, c.op_kind, -c.target_id)
            )
            assert best_disc.conf_delta_win is not None
            hit = (
                1.0
                if (
                    best_disc.disc_delta_win >= threshold
                    and best_disc.conf_delta_win >= threshold
                )
                else 0.0
            )
            lift = best_disc.conf_delta_win if best_disc.disc_delta_win > 0.0 else 0.0
            confirmed_hits.append((w.game_id, hit))
            confirmed_lifts.append((w.game_id, lift))

    conf_hit_ci = cluster_ci_95(confirmed_hits, n_boot=n_boot)
    conf_lift_ci = cluster_ci_95(confirmed_lifts, n_boot=n_boot)
    naive_hit_ci = cluster_ci_95(naive_hits, n_boot=n_boot)
    naive_lift_ci = cluster_ci_95(naive_lifts, n_boot=n_boot)

    return {
        "op_kind_filter": op_kind_filter or "all",
        "threshold": threshold,
        "has_split_salt_confirmation": bool(confirmed_hits),
        "confirmed_hit_rate": conf_hit_ci,
        "confirmed_lift": conf_lift_ci,
        "naive_hit_rate": naive_hit_ci,
        "naive_lift": naive_lift_ci,
        "g2_go_met": (
            conf_hit_ci.estimate >= G2_GO_WINDOW_FRACTION
            if confirmed_hits
            else None
        ),
    }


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
            factor = m[r][col]
            if factor != 0.0:
                for j in range(col, n + 1):
                    m[r][j] -= factor * m[col][j]
    return [m[i][n] for i in range(n)]


def extract_pairwise_examples(
    windows: Sequence[OpportunityWindow], min_gap: float = 1e-6
) -> list[tuple[list[float], float]]:
    """Build weighted within-window pairwise comparisons (x_better - x_worse, gap)."""
    pairs: list[tuple[list[float], float]] = []
    for w in windows:
        cands = w.candidates
        n = len(cands)
        for i in range(n):
            for j in range(i + 1, n):
                diff_y = cands[i].delta_win - cands[j].delta_win
                if abs(diff_y) <= min_gap:
                    continue
                if diff_y > 0.0:
                    hi, lo, weight = cands[i], cands[j], diff_y
                else:
                    hi, lo, weight = cands[j], cands[i], -diff_y
                dx = [
                    (hi.features[k] - lo.features[k]) / float(FEAT_SCALE)
                    for k in range(len(hi.features))
                ]
                pairs.append((dx, weight))
    return pairs


def fit_pairwise_ranker(
    windows: Sequence[OpportunityWindow],
    n_features: int,
    l2: float = 10.0,
    max_iter: int = 35,
) -> list[float]:
    """Fit L2-regularized pairwise logistic ranker via damped Newton-Raphson (IRLS).

    Minimizes:
        sum_{(a > b)} (DeltaW_a - DeltaW_b) * log(1 + exp(-w . (x_a - x_b))) + 0.5 * l2 * ||w||^2
    """
    w = [0.0] * n_features
    pairs = extract_pairwise_examples(windows)
    if not pairs:
        return w

    def objective(vec: Sequence[float]) -> float:
        loss = 0.5 * l2 * sum(v * v for v in vec)
        for dx, weight in pairs:
            z = sum(vec[k] * dx[k] for k in range(n_features))
            if z >= 0.0:
                loss += weight * math.log1p(math.exp(-z))
            else:
                loss += weight * (-z + math.log1p(math.exp(z)))
        return loss

    for _ in range(max_iter):
        grad = [l2 * w[k] for k in range(n_features)]
        hess = [[0.0] * n_features for _ in range(n_features)]
        for k in range(n_features):
            hess[k][k] = l2 + 1e-6

        for dx, weight in pairs:
            z = sum(w[k] * dx[k] for k in range(n_features))
            p = sigmoid(z)
            # d/dw [weight * log(1 + exp(-z))] = -weight * (1 - p) * dx
            g_scale = -weight * (1.0 - p)
            h_scale = weight * max(p * (1.0 - p), 1e-6)
            for k in range(n_features):
                dxk = dx[k]
                if dxk == 0.0:
                    continue
                grad[k] += g_scale * dxk
                h_row = hess[k]
                h_k = h_scale * dxk
                for j in range(k, n_features):
                    dxj = dx[j]
                    if dxj != 0.0:
                        v = h_k * dxj
                        h_row[j] += v
                        if j != k:
                            hess[j][k] += v

        # Newton step solves H * step = -grad
        step = solve_linear(hess, [-g for g in grad])
        max_step = max((abs(s) for s in step), default=0.0)
        if max_step < 1e-7:
            break

        # Backtracking line search for guaranteed monotone descent.
        cur_obj = objective(w)
        alpha = 1.0 if max_step <= 3.0 else 3.0 / max_step
        accepted = False
        for _ in range(12):
            cand_w = [w[k] + alpha * step[k] for k in range(n_features)]
            if objective(cand_w) <= cur_obj + 1e-12:
                w = cand_w
                accepted = True
                break
            alpha *= 0.5
        if not accepted:
            break

    return w


def quantize_weights(weights: Sequence[float], scale: int = WEIGHT_SCALE) -> list[int]:
    """Quantize floating weights to exact fixed-point i32 integers."""
    return [int(round(v * scale)) for v in weights]


def score_candidate_i32(features: Sequence[int], weights_i32: Sequence[int]) -> int:
    """Exact deterministic fixed-point integer dot product matching Rust `Candidate.terms`."""
    total = 0
    for f, w in zip(features, weights_i32):
        # Match Rust integer truncation toward zero `(w as i64 * f as i64) / 1000`.
        prod = w * f
        total += int(prod / FEAT_SCALE)
    return total


def select_candidate_i32(
    window: OpportunityWindow, weights_i32: Sequence[int]
) -> CandidateRow:
    """Select the highest-scoring candidate in a window (ties prefer incumbent `continue`)."""
    best = window.candidates[0]
    best_score = score_candidate_i32(best.features, weights_i32)
    for c in window.candidates[1:]:
        s = score_candidate_i32(c.features, weights_i32)
        if s > best_score:
            best = c
            best_score = s
    return best


def evaluate_ranker_on_windows(
    windows: Sequence[OpportunityWindow],
    weights_i32: Sequence[int],
    n_boot: int = 2000,
) -> dict[str, object]:
    """Evaluate quantized i32 ranker on a set of windows (pairwise acc, WR lift, regret)."""
    correct_pairs = 0.0
    total_pairs = 0
    weighted_correct = 0.0
    total_weight = 0.0

    lift_obs: list[tuple[str, float]] = []
    oracle_regret_obs: list[tuple[str, float]] = []
    oof_confirmed_hits: list[tuple[str, float]] = []

    for w in windows:
        cands = w.candidates
        scores = [score_candidate_i32(c.features, weights_i32) for c in cands]

        for i in range(len(cands)):
            for j in range(i + 1, len(cands)):
                dy = cands[i].delta_win - cands[j].delta_win
                if abs(dy) <= 1e-9:
                    continue
                total_pairs += 1
                w_pair = abs(dy)
                total_weight += w_pair
                ds = scores[i] - scores[j]
                if (dy > 0 and ds > 0) or (dy < 0 and ds < 0):
                    correct_pairs += 1.0
                    weighted_correct += w_pair
                elif ds == 0:
                    correct_pairs += 0.5
                    weighted_correct += 0.5 * w_pair

        chosen = select_candidate_i32(w, weights_i32)
        oracle_best = max(c.delta_win for c in cands)
        lift_obs.append((w.game_id, chosen.delta_win))
        oracle_regret_obs.append((w.game_id, oracle_best - chosen.delta_win))
        oof_confirmed_hits.append(
            (
                w.game_id,
                1.0
                if (chosen.op_kind != "continue" and chosen.delta_win >= G2_DELTA_THRESHOLD)
                else 0.0,
            )
        )

    return {
        "pairwise_accuracy": correct_pairs / total_pairs if total_pairs > 0 else 0.0,
        "weighted_pairwise_accuracy": (
            weighted_correct / total_weight if total_weight > 0 else 0.0
        ),
        "n_pairs": total_pairs,
        "expected_wr_lift": cluster_ci_95(lift_obs, n_boot=n_boot),
        "oracle_regret": cluster_ci_95(oracle_regret_obs, n_boot=n_boot),
        "oof_ranker_g2_hit_rate": cluster_ci_95(oof_confirmed_hits, n_boot=n_boot),
    }


def cross_validate_ranker(
    windows: Sequence[OpportunityWindow],
    n_features: int,
    n_folds: int = 5,
    group_by: str = "game_seat",
    l2: float = 10.0,
    n_boot: int = 2000,
) -> dict[str, object]:
    """Run leak-free grouped CV and evaluate exact i32 quantized predictions out-of-fold."""
    folds = make_grouped_folds(windows, n_folds=n_folds, group_by=group_by)

    correct_pairs = 0.0
    total_pairs = 0
    weighted_correct = 0.0
    total_weight = 0.0
    lift_obs: list[tuple[str, float]] = []
    oracle_regret_obs: list[tuple[str, float]] = []
    oof_g2_hits: list[tuple[str, float]] = []

    for train_w, val_w in folds:
        w_float = fit_pairwise_ranker(train_w, n_features=n_features, l2=l2)
        w_i32 = quantize_weights(w_float)
        for w in val_w:
            cands = w.candidates
            scores = [score_candidate_i32(c.features, w_i32) for c in cands]
            for i in range(len(cands)):
                for j in range(i + 1, len(cands)):
                    dy = cands[i].delta_win - cands[j].delta_win
                    if abs(dy) <= 1e-9:
                        continue
                    total_pairs += 1
                    w_pair = abs(dy)
                    total_weight += w_pair
                    ds = scores[i] - scores[j]
                    if (dy > 0 and ds > 0) or (dy < 0 and ds < 0):
                        correct_pairs += 1.0
                        weighted_correct += w_pair
                    elif ds == 0:
                        correct_pairs += 0.5
                        weighted_correct += 0.5 * w_pair

            chosen = select_candidate_i32(w, w_i32)
            oracle_best = max(c.delta_win for c in cands)
            lift_obs.append((w.game_id, chosen.delta_win))
            oracle_regret_obs.append((w.game_id, oracle_best - chosen.delta_win))
            oof_g2_hits.append(
                (
                    w.game_id,
                    1.0
                    if (chosen.op_kind != "continue" and chosen.delta_win >= G2_DELTA_THRESHOLD)
                    else 0.0,
                )
            )

    return {
        "n_folds": len(folds),
        "group_by": group_by,
        "l2": l2,
        "pairwise_accuracy": correct_pairs / total_pairs if total_pairs > 0 else 0.0,
        "weighted_pairwise_accuracy": (
            weighted_correct / total_weight if total_weight > 0 else 0.0
        ),
        "n_pairs": total_pairs,
        "held_out_wr_lift": cluster_ci_95(lift_obs, n_boot=n_boot),
        "held_out_oracle_regret": cluster_ci_95(oracle_regret_obs, n_boot=n_boot),
        "oof_ranker_g2_hit_rate": cluster_ci_95(oof_g2_hits, n_boot=n_boot),
    }


def format_rust_weights(
    feature_names: Sequence[str], weights_i32: Sequence[int]
) -> str:
    lines = [
        f"pub const OP_RANKER_NUM_FEATURES: usize = {len(feature_names)};",
        "pub const OP_RANKER_WEIGHTS: [i32; OP_RANKER_NUM_FEATURES] = [",
    ]
    for name, w in zip(feature_names, weights_i32):
        lines.append(f"    {w:>6}, // {name}")
    lines.append("];")
    return "\n".join(lines)


def _fmt_ci_pct(ci: ClusterCI, signed: bool = False) -> str:
    fmt = "{:+.2f}%" if signed else "{:.2f}%"
    return (
        f"{fmt.format(ci.estimate * 100.0)} "
        f"[95% game-cluster CI: {fmt.format(ci.ci_low * 100.0)}, {fmt.format(ci.ci_high * 100.0)}] "
        f"(n={ci.n_windows} windows, {ci.n_games} games)"
    )


def _ci_to_dict(ci: ClusterCI) -> dict[str, object]:
    return {
        "estimate": ci.estimate,
        "ci_low": ci.ci_low,
        "ci_high": ci.ci_high,
        "se_cluster": ci.se_cluster,
        "n_windows": ci.n_windows,
        "n_games": ci.n_games,
    }


def analyze_dataset(
    feature_names: Sequence[str],
    windows: Sequence[OpportunityWindow],
    *,
    n_folds: int = 5,
    group_by: str = "game_seat",
    l2: float = 10.0,
    threshold: float = G2_DELTA_THRESHOLD,
    n_boot: int = 2000,
) -> dict[str, object]:
    """Run full G2 Opportunity Ceiling + leak-free G3 Additive Ranker analysis."""
    g2_all = compute_g2_opportunity_ceiling(
        windows, threshold=threshold, op_kind_filter=None, n_boot=n_boot
    )
    g2_strike = compute_g2_opportunity_ceiling(
        windows, threshold=threshold, op_kind_filter="strike", n_boot=n_boot
    )
    g2_defend = compute_g2_opportunity_ceiling(
        windows, threshold=threshold, op_kind_filter="defend", n_boot=n_boot
    )
    g2_expand = compute_g2_opportunity_ceiling(
        windows, threshold=threshold, op_kind_filter="expand", n_boot=n_boot
    )

    cv = cross_validate_ranker(
        windows,
        n_features=len(feature_names),
        n_folds=n_folds,
        group_by=group_by,
        l2=l2,
        n_boot=n_boot,
    )

    full_w_float = fit_pairwise_ranker(windows, n_features=len(feature_names), l2=l2)
    full_w_i32 = quantize_weights(full_w_float)
    full_eval = evaluate_ranker_on_windows(windows, full_w_i32, n_boot=n_boot)

    held_out_lift: ClusterCI = cv["held_out_wr_lift"]  # type: ignore[assignment]
    held_out_oracle_regret: ClusterCI = cv["held_out_oracle_regret"]  # type: ignore[assignment]
    confirmed_lift_ci: ClusterCI = g2_all["confirmed_lift"]  # type: ignore[assignment]

    confirmed_regret: float | None = None
    if g2_all["has_split_salt_confirmation"]:
        confirmed_regret = max(0.0, confirmed_lift_ci.estimate - held_out_lift.estimate)

    neural_signal_gap = (
        confirmed_regret
        if confirmed_regret is not None
        else held_out_oracle_regret.estimate
    )
    neural_warranted = neural_signal_gap >= NEURAL_REGRET_THRESHOLD

    return {
        "n_windows": len(windows),
        "n_games": len({w.game_id for w in windows}),
        "n_game_seat_groups": len({w.game_seat_group for w in windows}),
        "feature_names": list(feature_names),
        "g2": {
            "all": g2_all,
            "strike": g2_strike,
            "defend": g2_defend,
            "expand": g2_expand,
        },
        "cv": cv,
        "full_fit": {
            "weights_float": full_w_float,
            "weights_i32": full_w_i32,
            "eval": full_eval,
        },
        "remaining_confirmed_regret": confirmed_regret,
        "neural_challenger_warranted": neural_warranted,
    }


def _serialize_report(report: dict[str, object]) -> dict[str, object]:
    def conv(obj: object) -> object:
        if isinstance(obj, ClusterCI):
            return _ci_to_dict(obj)
        if isinstance(obj, dict):
            return {k: conv(v) for k, v in obj.items()}
        if isinstance(obj, (list, tuple)):
            return [conv(v) for v in obj]
        return obj

    return conv(report)  # type: ignore[return-value]


def main(argv: Sequence[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description="Analyze G2 Opportunity Ceiling and fit readable additive i32 op ranker."
    )
    ap.add_argument("input_path", help="Counterfactual CSV or JSONL from op_opportunity_bench")
    ap.add_argument(
        "--format",
        choices=("csv", "jsonl"),
        default=None,
        help="Input format (auto-detected from extension if omitted)",
    )
    ap.add_argument(
        "--group-by",
        choices=("game_seat", "game"),
        default="game_seat",
        help="Leak-free CV grouping key: game_seat=(game_id,map_seed,seat) or game=(game_id,map_seed)",
    )
    ap.add_argument("--folds", type=int, default=5, help="Number of grouped CV folds")
    ap.add_argument("--l2", type=float, default=10.0, help="L2 regularization strength")
    ap.add_argument(
        "--g2-threshold",
        type=float,
        default=G2_DELTA_THRESHOLD,
        help="Terminal WR improvement threshold for G2 opportunity windows (default 0.10 = +10 pp)",
    )
    ap.add_argument(
        "--boot",
        type=int,
        default=2000,
        help="Cluster bootstrap resamples for 95%% CIs (by game_id)",
    )
    ap.add_argument(
        "--json-out",
        default=None,
        help="Optional path to write full machine-readable JSON report",
    )
    args = ap.parse_args(argv)

    feature_names, windows = load_dataset(args.input_path, fmt=args.format)
    if not windows:
        print("No opportunity windows loaded!", file=sys.stderr)
        return 1

    report = analyze_dataset(
        feature_names,
        windows,
        n_folds=args.folds,
        group_by=args.group_by,
        l2=args.l2,
        threshold=args.g2_threshold,
        n_boot=args.boot,
    )

    print(
        f"Loaded {report['n_windows']} opportunity windows across "
        f"{report['n_games']} games ({report['n_game_seat_groups']} (game,seed,seat) groups)"
    )

    print("\n=== G2 Opportunity Ceiling (Threshold >= +{:.0f} pp terminal WR) ===".format(args.g2_threshold * 100.0))
    g2_map: dict[str, dict[str, object]] = report["g2"]  # type: ignore[assignment]
    for label, key in (
        ("All Ops", "all"),
        ("Offense (Strike)", "strike"),
        ("Defense (Defend)", "defend"),
        ("Expand (Economy)", "expand"),
    ):
        g2 = g2_map[key]
        if g2["has_split_salt_confirmation"]:
            print(
                f"  {label:<17} Confirmed G2 Hit Rate : {_fmt_ci_pct(g2['confirmed_hit_rate'])}"  # type: ignore[arg-type]
            )
            print(
                f"  {'':<17} Confirmed Mean Lift   : {_fmt_ci_pct(g2['confirmed_lift'], signed=True)}"  # type: ignore[arg-type]
            )
        print(
            f"  {label:<17} Naive Oracle Hit Rate : {_fmt_ci_pct(g2['naive_hit_rate'])}"  # type: ignore[arg-type]
        )
        print(
            f"  {'':<17} Naive Oracle Lift     : {_fmt_ci_pct(g2['naive_lift'], signed=True)}"  # type: ignore[arg-type]
        )

    cv: dict[str, object] = report["cv"]  # type: ignore[assignment]
    print(
        f"\n=== G3 Readable Additive i32 Ranker ({cv['n_folds']}-fold CV, grouped by {cv['group_by']}, l2={cv['l2']}) ==="
    )
    print(
        f"  Held-out Pairwise Acc (i32) : {cv['pairwise_accuracy'] * 100.0:.2f}% "
        f"(weighted: {cv['weighted_pairwise_accuracy'] * 100.0:.2f}%, {cv['n_pairs']} pairs)"
    )
    print(
        f"  Held-out WR Lift vs Incumb. : {_fmt_ci_pct(cv['held_out_wr_lift'], signed=True)}"  # type: ignore[arg-type]
    )
    print(
        f"  Held-out OOF G2 Hit Rate    : {_fmt_ci_pct(cv['oof_ranker_g2_hit_rate'])}"  # type: ignore[arg-type]
    )
    print(
        f"  Remaining Oracle Regret     : {_fmt_ci_pct(cv['held_out_oracle_regret'])}"  # type: ignore[arg-type]
    )
    if report["remaining_confirmed_regret"] is not None:
        print(
            f"  Remaining Confirmed Regret  : {report['remaining_confirmed_regret'] * 100.0:.2f} pp"
        )
    print(
        f"  Neural Challenger Warranted : {'YES (>= +3 pp regret headroom)' if report['neural_challenger_warranted'] else 'NO (< +3 pp regret headroom)'}"
    )

    full_fit: dict[str, object] = report["full_fit"]  # type: ignore[assignment]
    weights_i32: list[int] = full_fit["weights_i32"]  # type: ignore[assignment]
    print("\n--- Readable Fixed-Point Rust Weights (`Candidate.terms` / i32 permille) ---")
    print(format_rust_weights(feature_names, weights_i32))

    if args.json_out:
        out_p = Path(args.json_out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(
            json.dumps(_serialize_report(report), indent=2) + "\n", encoding="utf-8"
        )
        print(f"\nWrote JSON report to {out_p}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
