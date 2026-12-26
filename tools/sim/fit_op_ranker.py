#!/usr/bin/env python3
"""Phase 2 G2 Opportunity Ceiling Analyzer & Readable Additive Integer Ranker (G2/G3 Pipeline).

Stdlib-only (no numpy/scipy/torch required). Reads counterfactual CSV or JSONL produced by:
    cargo run --release -p legatum-sim --example op_opportunity_bench -- ...

Capabilities:
1. Enforces leak-free cross-validation splits AND cluster-bootstrap CIs strictly grouped by
   connected components over `(game_id, map_seed)` (never splitting seats from the same game
   or two saves of the same map seed across train/val or bootstrap clusters).
2. Validates dataset integrity: rejects windows without exact 1 `continue` row, rejects
   missing/incomplete rate rows (`finished_rate < 1.0` or missing `finished_rate`/`op_took`)
   by default, preserves missingness (`None`) under `--allow-incomplete`, and excludes
   refused operations (`op_took < 1.0`) from tested opportunities.
3. Computes the unbiased G2 Opportunity Ceiling metric:
   - Requires >= 2 confirmation salts (>= 4 total salts) for split-salt estimation.
   - Subtracts the mirrored confirmation rate (`conf_delta_win <= -threshold`) from the
     positive confirmation rate (`conf_delta_win >= +threshold`) so pure noise centers at 0%.
   - Tracks and reports per-slice exclusions (`excluded_windows`, `missing_split_windows`,
     `incomplete_windows`, `missing_op_took_windows`, `refused_only_windows`).
   - Uses a one-sided `g2_go_met` verdict (`True` / `None` "not confirmed") per slice
     (`all`, `strike`, `defend`): `True` only when non-exploratory, zero tested windows in
     the slice are missing required discovery/confirmation splits, and 95% cluster CI lower
     bound >= 30%; else `None` (never emits an uncalibrated automatic `False`).
4. Fits a compact, readable additive integer ranker (`i32` fixed-point weights matching
   `Candidate.terms` / `value_fn.rs`, `1000 = 1.0`) via L2-regularized pairwise logistic
   ranking loss weighted by `DeltaW(state, op_a) - DeltaW(state, op_b)`.
5. Evaluates strictly out-of-fold using exact `i64` sum-then-divide integer scoring
   matching `crates/ai/src/search/value_fn.rs`, and confirms `neural_challenger_warranted`
   only when non-exploratory, zero tested windows are missing splits, >= 2 confirmation
   salts are available, and paired cluster CI bounds are available with `ci_low >= +3 pp`
   (keeping point estimates descriptive while withholding confirmation otherwise).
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
from typing import Sequence

DEFAULT_FEATURE_NAMES: tuple[str, ...] = (
    "f_op_is_strike",
    "f_op_is_defend",
    "f_op_is_expand",
    "f_op_buy",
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
MIN_G2_CONF_SALTS = 2
MIN_G2_TOTAL_SALTS = MIN_G2_CONF_SALTS * 2
MIN_CI_CLUSTERS = 2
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
    disc_delta_win: float | None
    conf_delta_win: float | None
    t20_captured: float
    t20_retained: float
    finished_rate: float | None = 1.0
    op_took: float | None = 1.0

    @property
    def conf_salts(self) -> int:
        return self.salts // 2

    @property
    def has_min_g2_confirmation(self) -> bool:
        return (
            self.disc_delta_win is not None
            and math.isfinite(self.disc_delta_win)
            and self.conf_delta_win is not None
            and math.isfinite(self.conf_delta_win)
            and self.conf_salts >= MIN_G2_CONF_SALTS
        )

    @property
    def is_complete(self) -> bool:
        return (
            self.finished_rate is not None
            and math.isfinite(self.finished_rate)
            and self.finished_rate >= 1.0 - 1e-9
        )

    @property
    def is_tested_alternative(self) -> bool:
        return (
            self.op_kind != "continue"
            and self.op_took is not None
            and math.isfinite(self.op_took)
            and self.op_took >= 1.0 - 1e-9
        )

    @property
    def is_exploratory_alternative(self) -> bool:
        """Non-continue alternative that was not explicitly refused (includes missing op_took)."""
        return self.op_kind != "continue" and (
            self.op_took is None
            or (math.isfinite(self.op_took) and self.op_took >= 1.0 - 1e-9)
        )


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
    def game_group(self) -> tuple[str, int]:
        return (self.game_id, self.map_seed)

    @property
    def continue_row(self) -> CandidateRow:
        cont = [c for c in self.candidates if c.op_kind == "continue"]
        if len(cont) != 1:
            raise ValueError(
                f"Window {self.window_key} must have exactly 1 'continue' row (found {len(cont)})"
            )
        return cont[0]

    @property
    def alternatives(self) -> list[CandidateRow]:
        """Verified tested non-continue alternatives (missing or refused op_took excluded)."""
        return [c for c in self.candidates if c.is_tested_alternative]

    @property
    def tested_candidates(self) -> list[CandidateRow]:
        """The unique continue baseline plus all verified tested alternatives."""
        return [self.continue_row, *self.alternatives]

    def alternatives_for(self, *, allow_incomplete: bool = False) -> list[CandidateRow]:
        """Non-continue alternatives for strict or exploratory analysis."""
        if not allow_incomplete:
            return self.alternatives
        return [c for c in self.candidates if c.is_exploratory_alternative]

    def candidates_for(self, *, allow_incomplete: bool = False) -> list[CandidateRow]:
        """The unique continue baseline plus alternatives selected for the analysis mode."""
        return [self.continue_row, *self.alternatives_for(allow_incomplete=allow_incomplete)]

    @property
    def has_split_salt_confirmation(self) -> bool:
        alts = self.alternatives
        return bool(alts) and all(c.has_min_g2_confirmation for c in alts)


@dataclass(frozen=True)
class ClusterCI:
    estimate: float
    ci_low: float | None
    ci_high: float | None
    se_cluster: float | None
    n_windows: int
    n_games: int


def _parse_optional_float(raw: object, label: str = "value") -> float | None:
    if raw is None:
        return None
    if isinstance(raw, (int, float)):
        v = float(raw)
        if not math.isfinite(v):
            raise ValueError(f"Non-finite {label}: {raw!r}")
        return v
    s = str(raw).strip()
    if not s or s.lower() in ("none", "null"):
        return None
    v = float(s)
    if not math.isfinite(v):
        raise ValueError(f"Non-finite {label}: {raw!r}")
    return v


def _parse_unit_rate(
    raw: object,
    label: str,
    *,
    allow_missing: bool,
) -> float | None:
    if raw is None or (
        isinstance(raw, str)
        and (not raw.strip() or raw.strip().lower() in ("none", "null"))
    ):
        if allow_missing:
            return None
        raise ValueError(
            f"Missing required rate column {label!r} (pass --allow-incomplete for legacy exploratory data)"
        )
    v = float(raw) if isinstance(raw, (int, float)) else float(str(raw).strip())
    if not math.isfinite(v) or v < -1e-9 or v > 1.0 + 1e-9:
        raise ValueError(f"Invalid {label}={raw!r}: must be finite in [0.0, 1.0]")
    return max(0.0, min(1.0, v))


def _row_from_mapping(
    mapping: dict[str, object],
    feature_names: Sequence[str],
    *,
    allow_incomplete: bool = False,
) -> CandidateRow:
    feats = tuple(int(round(float(mapping[name]))) for name in feature_names)
    op_kind = str(mapping["op_kind"]).strip().lower()
    delta_win = float(mapping["delta_win"])
    if not math.isfinite(delta_win):
        raise ValueError(f"Non-finite delta_win: {mapping['delta_win']!r}")
    disc_delta = _parse_optional_float(mapping.get("disc_delta_win"), "disc_delta_win")
    conf_delta = _parse_optional_float(mapping.get("conf_delta_win"), "conf_delta_win")
    finished_rate = _parse_unit_rate(
        mapping.get("finished_rate"),
        "finished_rate",
        allow_missing=allow_incomplete,
    )
    op_took = _parse_unit_rate(
        mapping.get("op_took"),
        "op_took",
        allow_missing=allow_incomplete,
    )
    return CandidateRow(
        game_id=str(mapping["game_id"]),
        map_seed=int(mapping.get("map_seed", 0)),
        source_kind=str(mapping.get("source_kind", "selfplay")),
        turn=int(mapping["turn"]),
        seat=int(mapping["seat"]),
        faction=str(mapping.get("faction", "")),
        op_kind=op_kind,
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
        finished_rate=finished_rate,
        op_took=op_took,
    )


def validate_windows(
    windows: Sequence[OpportunityWindow], *, allow_incomplete: bool = False
) -> None:
    """Validate every window has exact 1 continue row and (unless allowed) complete valid rates."""
    incomplete_count = 0
    missing_finished_count = 0
    missing_op_took_count = 0
    min_finished = 1.0
    for w in windows:
        n_cont = sum(1 for c in w.candidates if c.op_kind == "continue")
        if n_cont != 1:
            raise ValueError(
                f"Window {w.window_key} must have exactly 1 'continue' row (found {n_cont})"
            )
        for c in w.candidates:
            if c.finished_rate is None:
                missing_finished_count += 1
            else:
                if (
                    not math.isfinite(c.finished_rate)
                    or c.finished_rate < -1e-9
                    or c.finished_rate > 1.0 + 1e-9
                ):
                    raise ValueError(
                        f"Window {w.window_key} has invalid finished_rate={c.finished_rate!r}"
                    )
                if c.finished_rate < 1.0 - 1e-9:
                    incomplete_count += 1
                    min_finished = min(min_finished, c.finished_rate)
            if c.op_took is None:
                missing_op_took_count += 1
            else:
                if (
                    not math.isfinite(c.op_took)
                    or c.op_took < -1e-9
                    or c.op_took > 1.0 + 1e-9
                ):
                    raise ValueError(
                        f"Window {w.window_key} has invalid op_took={c.op_took!r}"
                    )
    if not allow_incomplete:
        if missing_finished_count > 0:
            raise ValueError(
                f"Rejected {missing_finished_count} row(s) with missing finished_rate "
                f"(pass --allow-incomplete for legacy exploratory data)"
            )
        if missing_op_took_count > 0:
            raise ValueError(
                f"Rejected {missing_op_took_count} row(s) with missing op_took "
                f"(pass --allow-incomplete for legacy exploratory data)"
            )
        if incomplete_count > 0:
            raise ValueError(
                f"Rejected {incomplete_count} incomplete row(s) with finished_rate < 1.0 "
                f"(min={min_finished:.4f}); re-run with a higher --turn-cap or pass --allow-incomplete"
            )


def _dataset_rate_completeness(
    windows: Sequence[OpportunityWindow], *, allow_incomplete: bool
) -> dict[str, int | bool]:
    incomplete_windows = 0
    missing_finished_windows = 0
    missing_op_took_windows = 0
    for w in windows:
        if any(c.finished_rate is None for c in w.candidates):
            missing_finished_windows += 1
        if any(not c.is_complete for c in w.candidates):
            incomplete_windows += 1
        if any(c.op_took is None for c in w.candidates):
            missing_op_took_windows += 1
    exploratory = bool(
        allow_incomplete
        or incomplete_windows > 0
        or missing_finished_windows > 0
        or missing_op_took_windows > 0
    )
    return {
        "exploratory": exploratory,
        "incomplete_windows": incomplete_windows,
        "missing_finished_windows": missing_finished_windows,
        "missing_op_took_windows": missing_op_took_windows,
    }


def build_cluster_map(
    windows: Sequence[OpportunityWindow],
) -> dict[tuple[str, int], str]:
    """Assign each `(game_id, map_seed)` pair its connected-component cluster ID.

    Two windows belong to the same cluster if they share a `game_id` OR a `map_seed`
    (transitively), so multiple seats of a game and multiple saves/files of the same map
    never split across CV folds or bootstrap clusters.
    """
    parent: dict[tuple[str, object], tuple[str, object]] = {}

    def find(node: tuple[str, object]) -> tuple[str, object]:
        root = node
        while parent.get(root, root) != root:
            root = parent[root]
        cur = node
        while parent.get(cur, cur) != cur:
            nxt = parent[cur]
            parent[cur] = root
            cur = nxt
        return root

    def union(a: tuple[str, object], b: tuple[str, object]) -> None:
        ra, rb = find(a), find(b)
        if ra != rb:
            if ra < rb:
                parent[rb] = ra
            else:
                parent[ra] = rb

    pairs = sorted({(w.game_id, w.map_seed) for w in windows})
    for gid, seed in pairs:
        g_node: tuple[str, object] = ("g", gid)
        s_node: tuple[str, object] = ("s", seed)
        parent.setdefault(g_node, g_node)
        parent.setdefault(s_node, s_node)
        union(g_node, s_node)

    comp_members: dict[tuple[str, object], list[tuple[str, int]]] = defaultdict(list)
    for pair in pairs:
        comp_members[find(("g", pair[0]))].append(pair)

    cluster_map: dict[tuple[str, int], str] = {}
    for members in comp_members.values():
        members.sort()
        canon_gid, canon_seed = members[0]
        cid = f"{canon_gid}#{canon_seed}"
        for pair in members:
            cluster_map[pair] = cid
    return cluster_map


def load_dataset(
    path: str | Path,
    fmt: str | None = None,
    *,
    allow_incomplete: bool = False,
) -> tuple[list[str], list[OpportunityWindow]]:
    """Load CSV or JSONL counterfactual dataset, validate, and group into OpportunityWindows."""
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
            rows.append(
                _row_from_mapping(d, feature_names, allow_incomplete=allow_incomplete)
            )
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
                rows.append(
                    _row_from_mapping(
                        record, feature_names, allow_incomplete=allow_incomplete
                    )
                )

    grouped: dict[tuple[str, int, int, int], list[CandidateRow]] = defaultdict(list)
    for row in rows:
        key = (row.game_id, row.map_seed, row.turn, row.seat)
        grouped[key].append(row)

    windows: list[OpportunityWindow] = []
    for key in sorted(grouped.keys()):
        cands = sorted(
            grouped[key],
            key=lambda c: (
                0 if c.op_kind == "continue" else 1,
                c.op_kind,
                c.target_id,
                c.op_buy,
            ),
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

    validate_windows(windows, allow_incomplete=allow_incomplete)
    return feature_names, windows


def make_grouped_folds(
    windows: Sequence[OpportunityWindow],
    n_folds: int = 5,
    *,
    allow_incomplete: bool = False,
) -> list[tuple[list[OpportunityWindow], list[OpportunityWindow]]]:
    """Create deterministic leak-free CV folds grouped strictly by connected `(game_id, map_seed)` clusters.

    Never splits seats from the same game or two saves/files sharing a `map_seed` across train/val.
    """
    validate_windows(windows, allow_incomplete=allow_incomplete)
    cluster_map = build_cluster_map(windows)
    clusters = sorted(set(cluster_map.values()))
    k = min(max(n_folds, 2), len(clusters))
    if k < 2:
        raise ValueError(
            f"Need at least 2 distinct connected (game_id, map_seed) clusters for leak-free CV "
            f"(found {len(clusters)})"
        )

    cluster_to_fold = {cid: idx % k for idx, cid in enumerate(clusters)}
    folds: list[tuple[list[OpportunityWindow], list[OpportunityWindow]]] = []
    for fold in range(k):
        train = [w for w in windows if cluster_to_fold[cluster_map[w.game_group]] != fold]
        val = [w for w in windows if cluster_to_fold[cluster_map[w.game_group]] == fold]
        # Hard anti-leakage assertions on clusters, game_ids, and map_seeds.
        assert {cluster_map[w.game_group] for w in train}.isdisjoint(
            {cluster_map[w.game_group] for w in val}
        ), "Cluster leakage detected between train and val folds!"
        assert {w.game_id for w in train}.isdisjoint(
            {w.game_id for w in val}
        ), "game_id leakage detected between train and val folds!"
        assert {w.map_seed for w in train}.isdisjoint(
            {w.map_seed for w in val}
        ), "map_seed leakage detected between train and val folds!"
        folds.append((train, val))
    return folds


def cluster_ci_95(
    observations: Sequence[tuple[str, float]],
    n_boot: int = 2000,
    seed: int = 42,
) -> ClusterCI:
    """Compute mean estimate, cluster-robust SE, and 95% cluster-bootstrap CI by cluster ID.

    With fewer than 2 clusters, CI bounds and SE are reported as `None` (unavailable) rather
    than returning degenerate zero-width intervals.
    """
    n_win = len(observations)
    if n_win == 0:
        return ClusterCI(0.0, None, None, None, 0, 0)

    by_cluster: dict[str, list[float]] = defaultdict(list)
    for cid, val in observations:
        by_cluster[cid].append(float(val))
    cluster_ids = sorted(by_cluster.keys())
    g_count = len(cluster_ids)
    estimate = sum(val for _, val in observations) / n_win

    if g_count < MIN_CI_CLUSTERS:
        return ClusterCI(estimate, None, None, None, n_win, g_count)

    # Analytical cluster-robust SE for ratio estimator sum(y) / sum(n_g).
    n_bar = n_win / g_count
    sq_sum = 0.0
    for cid in cluster_ids:
        vals = by_cluster[cid]
        resid = sum(vals) - estimate * len(vals)
        sq_sum += resid * resid
    var_est = (g_count / (g_count - 1)) * sq_sum / ((g_count * n_bar) ** 2)
    se_cluster = math.sqrt(max(var_est, 0.0))

    if n_boot <= 0:
        return ClusterCI(estimate, None, None, se_cluster, n_win, g_count)

    cluster_sums = [(sum(by_cluster[cid]), len(by_cluster[cid])) for cid in cluster_ids]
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
    window: OpportunityWindow,
    op_kind_filter: str | None,
    *,
    allow_incomplete: bool = False,
) -> list[CandidateRow]:
    alts = window.alternatives_for(allow_incomplete=allow_incomplete)
    if op_kind_filter is None:
        return alts
    return [c for c in alts if c.op_kind == op_kind_filter]


def compute_g2_opportunity_ceiling(
    windows: Sequence[OpportunityWindow],
    threshold: float = G2_DELTA_THRESHOLD,
    op_kind_filter: str | None = None,
    n_boot: int = 2000,
    *,
    allow_incomplete: bool = False,
) -> dict[str, object]:
    """Compute unbiased G2 Opportunity Ceiling metrics (split-salt confirmed & naive oracle).

    For each prespecified opportunity window containing at least one tested alternative:
    - Split-salt independent confirmation (requires >= 2 confirmation salts, i.e. salts >= 4):
        1. Select `best = argmax_{op} disc_delta_win` on discovery salts.
        2. Positive hit = 1 iff `best.disc_delta_win >= threshold` AND `best.conf_delta_win >= threshold`.
        3. Mirrored hit = 1 iff `best.disc_delta_win >= threshold` AND `best.conf_delta_win <= -threshold`.
        4. Unbiased G2 hit = `pos_hit - neg_hit` (centers at exactly 0% under pure noise).
        5. Unbiased confirmed lift = `best.conf_delta_win` if `best.disc_delta_win > 0` else `0.0`.
        6. `g2_go_met` requires non-exploratory complete rates, zero tested windows missing
           required discovery/confirmation splits, valid cluster CI (`ci_low is not None` and
           `n_games >= MIN_CI_CLUSTERS`), AND `ci_low >= G2_GO_WINDOW_FRACTION`.
    - Naive in-sample oracle (for comparison only — subject to winner's-curse selection bias):
        1. Naive hit = 1 iff `max_{op} delta_win >= threshold`.
        2. Naive oracle lift = `max(0.0, max_{op} delta_win)`.
    """
    validate_windows(windows, allow_incomplete=allow_incomplete)
    cluster_map = build_cluster_map(windows)

    unbiased_hits: list[tuple[str, float]] = []
    raw_hits: list[tuple[str, float]] = []
    mirrored_hits: list[tuple[str, float]] = []
    confirmed_lifts: list[tuple[str, float]] = []
    naive_hits: list[tuple[str, float]] = []
    naive_lifts: list[tuple[str, float]] = []
    min_conf_salts: int | None = None

    tested_windows = 0
    missing_split_windows = 0
    incomplete_windows = 0
    missing_op_took_windows = 0
    refused_only_windows = 0

    for w in windows:
        raw_slice_alts = [
            c
            for c in w.candidates
            if c.op_kind != "continue"
            and (op_kind_filter is None or c.op_kind == op_kind_filter)
        ]
        if not raw_slice_alts:
            continue
        alts = _filter_alternatives(w, op_kind_filter, allow_incomplete=allow_incomplete)
        if not alts:
            refused_only_windows += 1
            continue

        tested_windows += 1
        if (not w.continue_row.is_complete) or any(not c.is_complete for c in alts):
            incomplete_windows += 1
        if (w.continue_row.op_took is None) or any(c.op_took is None for c in alts):
            missing_op_took_windows += 1

        cid = cluster_map[w.game_group]

        best_overall = max(
            alts, key=lambda c: (c.delta_win, c.op_kind, -c.target_id, -c.op_buy)
        )
        naive_hits.append((cid, 1.0 if best_overall.delta_win >= threshold else 0.0))
        naive_lifts.append((cid, max(0.0, best_overall.delta_win)))

        if all(c.has_min_g2_confirmation for c in alts):
            win_conf_salts = min(c.conf_salts for c in alts)
            min_conf_salts = (
                win_conf_salts
                if min_conf_salts is None
                else min(min_conf_salts, win_conf_salts)
            )
            best_disc = max(
                alts,
                key=lambda c: (
                    float(c.disc_delta_win),  # type: ignore[arg-type]
                    c.op_kind,
                    -c.target_id,
                    -c.op_buy,
                ),
            )
            assert best_disc.disc_delta_win is not None and best_disc.conf_delta_win is not None
            pos_hit = (
                1.0
                if (
                    best_disc.disc_delta_win >= threshold
                    and best_disc.conf_delta_win >= threshold
                )
                else 0.0
            )
            neg_hit = (
                1.0
                if (
                    best_disc.disc_delta_win >= threshold
                    and best_disc.conf_delta_win <= -threshold
                )
                else 0.0
            )
            lift = best_disc.conf_delta_win if best_disc.disc_delta_win > 0.0 else 0.0
            unbiased_hits.append((cid, pos_hit - neg_hit))
            raw_hits.append((cid, pos_hit))
            mirrored_hits.append((cid, neg_hit))
            confirmed_lifts.append((cid, lift))
        else:
            missing_split_windows += 1

    conf_hit_ci = cluster_ci_95(unbiased_hits, n_boot=n_boot)
    raw_hit_ci = cluster_ci_95(raw_hits, n_boot=n_boot)
    mirrored_hit_ci = cluster_ci_95(mirrored_hits, n_boot=n_boot)
    conf_lift_ci = cluster_ci_95(confirmed_lifts, n_boot=n_boot)
    naive_hit_ci = cluster_ci_95(naive_hits, n_boot=n_boot)
    naive_lift_ci = cluster_ci_95(naive_lifts, n_boot=n_boot)

    exploratory = bool(
        allow_incomplete or incomplete_windows > 0 or missing_op_took_windows > 0
    )
    withheld_reasons: list[str] = []
    if allow_incomplete:
        withheld_reasons.append("exploratory_allow_incomplete")
    if incomplete_windows > 0:
        withheld_reasons.append(f"incomplete_windows({incomplete_windows})")
    if missing_op_took_windows > 0:
        withheld_reasons.append(f"missing_op_took_windows({missing_op_took_windows})")
    if missing_split_windows > 0:
        withheld_reasons.append(f"missing_split_windows({missing_split_windows})")
    if not unbiased_hits:
        withheld_reasons.append("no_split_salt_confirmation")
    elif (
        conf_hit_ci.n_games < MIN_CI_CLUSTERS
        or conf_hit_ci.ci_low is None
        or conf_hit_ci.ci_high is None
    ):
        withheld_reasons.append(f"unavailable_ci(n_clusters={conf_hit_ci.n_games})")

    g2_go_met: bool | None = None
    if (
        not withheld_reasons
        and unbiased_hits
        and conf_hit_ci.ci_low is not None
        and conf_hit_ci.ci_low >= G2_GO_WINDOW_FRACTION
    ):
        g2_go_met = True

    return {
        "op_kind_filter": op_kind_filter or "all",
        "threshold": threshold,
        "has_split_salt_confirmation": bool(unbiased_hits),
        "min_conf_salts": min_conf_salts,
        "total_windows": len(windows),
        "tested_windows": tested_windows,
        "eligible_windows": len(unbiased_hits),
        "excluded_windows": missing_split_windows,
        "missing_split_windows": missing_split_windows,
        "incomplete_windows": incomplete_windows,
        "missing_op_took_windows": missing_op_took_windows,
        "refused_only_windows": refused_only_windows,
        "exploratory": exploratory,
        "confirmation_withheld_reasons": withheld_reasons,
        "confirmed_hit_rate": conf_hit_ci,
        "raw_confirmed_hit_rate": raw_hit_ci,
        "mirrored_hit_rate": mirrored_hit_ci,
        "confirmed_lift": conf_lift_ci,
        "naive_hit_rate": naive_hit_ci,
        "naive_lift": naive_lift_ci,
        "g2_go_met": g2_go_met,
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
    windows: Sequence[OpportunityWindow],
    min_gap: float = 1e-6,
    *,
    allow_incomplete: bool = False,
) -> list[tuple[list[float], float]]:
    """Build weighted within-window pairwise comparisons (x_better - x_worse, gap) over tested ops."""
    pairs: list[tuple[list[float], float]] = []
    for w in windows:
        cands = w.candidates_for(allow_incomplete=allow_incomplete)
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
    *,
    allow_incomplete: bool = False,
) -> list[float]:
    """Fit L2-regularized pairwise logistic ranker via damped Newton-Raphson (IRLS).

    Minimizes:
        sum_{(a > b)} (DeltaW_a - DeltaW_b) * log(1 + exp(-w . (x_a - x_b))) + 0.5 * l2 * ||w||^2
    """
    w = [0.0] * n_features
    pairs = extract_pairwise_examples(windows, allow_incomplete=allow_incomplete)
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

        step = solve_linear(hess, [-g for g in grad])
        max_step = max((abs(s) for s in step), default=0.0)
        if max_step < 1e-7:
            break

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


def rust_div_i64(num: int, den: int) -> int:
    """Exact Rust `i64` integer division truncating toward zero (no float precision loss)."""
    if den == 0:
        raise ZeroDivisionError("division by zero")
    q = abs(num) // abs(den)
    return -q if (num < 0) ^ (den < 0) else q


def score_candidate_i32(
    features: Sequence[int], weights_i32: Sequence[int], bias: int = 0
) -> int:
    """Exact deterministic i64 sum-then-divide dot product matching Rust `op_ranker.rs`."""
    acc = 0
    for f, w in zip(features, weights_i32):
        acc += int(w) * int(f)
    return int(bias) + rust_div_i64(acc, FEAT_SCALE)


def select_candidate_i32(
    window: OpportunityWindow,
    weights_i32: Sequence[int],
    *,
    bias: int = 0,
    allow_incomplete: bool = False,
) -> CandidateRow:
    """Select the highest-scoring tested candidate in a window (ties prefer incumbent `continue`)."""
    best = window.continue_row
    best_score = score_candidate_i32(best.features, weights_i32, bias=bias)
    for c in window.alternatives_for(allow_incomplete=allow_incomplete):
        s = score_candidate_i32(c.features, weights_i32, bias=bias)
        if s > best_score:
            best = c
            best_score = s
    return best


def _evaluate_window_predictions(
    window_weights: Sequence[tuple[OpportunityWindow, Sequence[int]]],
    cluster_map: dict[tuple[str, int], str],
    n_boot: int = 2000,
    *,
    allow_incomplete: bool = False,
) -> dict[str, object]:
    """Shared evaluation loop for both in-sample and out-of-fold quantized i32 predictions."""
    correct_pairs = 0.0
    total_pairs = 0
    weighted_correct = 0.0
    total_weight = 0.0

    lift_obs: list[tuple[str, float]] = []
    oracle_regret_obs: list[tuple[str, float]] = []
    oof_g2_hits: list[tuple[str, float]] = []
    confirmed_lift_obs: list[tuple[str, float]] = []
    paired_confirmed_regret_obs: list[tuple[str, float]] = []

    for w, weights_i32 in window_weights:
        cid = cluster_map[w.game_group]
        cands = w.candidates_for(allow_incomplete=allow_incomplete)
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

        chosen = select_candidate_i32(w, weights_i32, allow_incomplete=allow_incomplete)
        oracle_best = max(c.delta_win for c in cands)
        lift_obs.append((cid, chosen.delta_win))
        oracle_regret_obs.append((cid, oracle_best - chosen.delta_win))
        oof_g2_hits.append(
            (
                cid,
                1.0
                if (chosen.op_kind != "continue" and chosen.delta_win >= G2_DELTA_THRESHOLD)
                else 0.0,
            )
        )

        # Paired confirmed regret on the exact same eligible split-salt windows & confirmation salts.
        alts = w.alternatives_for(allow_incomplete=allow_incomplete)
        if alts and all(c.has_min_g2_confirmation for c in alts):
            best_disc = max(
                alts,
                key=lambda c: (
                    float(c.disc_delta_win),  # type: ignore[arg-type]
                    c.op_kind,
                    -c.target_id,
                    -c.op_buy,
                ),
            )
            assert best_disc.disc_delta_win is not None and best_disc.conf_delta_win is not None
            oracle_conf = (
                best_disc.conf_delta_win if best_disc.disc_delta_win > 0.0 else 0.0
            )
            chosen_conf = (
                0.0 if chosen.op_kind == "continue" else float(chosen.conf_delta_win)  # type: ignore[arg-type]
            )
            confirmed_lift_obs.append((cid, chosen_conf))
            paired_confirmed_regret_obs.append((cid, oracle_conf - chosen_conf))

    return {
        "pairwise_accuracy": correct_pairs / total_pairs if total_pairs > 0 else 0.0,
        "weighted_pairwise_accuracy": (
            weighted_correct / total_weight if total_weight > 0 else 0.0
        ),
        "n_pairs": total_pairs,
        "wr_lift": cluster_ci_95(lift_obs, n_boot=n_boot),
        "oracle_regret": cluster_ci_95(oracle_regret_obs, n_boot=n_boot),
        "oof_ranker_g2_hit_rate": cluster_ci_95(oof_g2_hits, n_boot=n_boot),
        "confirmed_wr_lift": cluster_ci_95(confirmed_lift_obs, n_boot=n_boot),
        "paired_confirmed_regret": cluster_ci_95(
            paired_confirmed_regret_obs, n_boot=n_boot
        ),
    }


def evaluate_ranker_on_windows(
    windows: Sequence[OpportunityWindow],
    weights_i32: Sequence[int],
    n_boot: int = 2000,
    *,
    allow_incomplete: bool = False,
) -> dict[str, object]:
    """Evaluate quantized i32 ranker on a set of windows (pairwise acc, WR lift, regret)."""
    validate_windows(windows, allow_incomplete=allow_incomplete)
    cluster_map = build_cluster_map(windows)
    metrics = _evaluate_window_predictions(
        [(w, weights_i32) for w in windows],
        cluster_map,
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )
    return {
        "pairwise_accuracy": metrics["pairwise_accuracy"],
        "weighted_pairwise_accuracy": metrics["weighted_pairwise_accuracy"],
        "n_pairs": metrics["n_pairs"],
        "expected_wr_lift": metrics["wr_lift"],
        "oracle_regret": metrics["oracle_regret"],
        "oof_ranker_g2_hit_rate": metrics["oof_ranker_g2_hit_rate"],
    }


def cross_validate_ranker(
    windows: Sequence[OpportunityWindow],
    n_features: int,
    n_folds: int = 5,
    l2: float = 10.0,
    n_boot: int = 2000,
    *,
    allow_incomplete: bool = False,
) -> dict[str, object]:
    """Run leak-free connected-cluster CV and evaluate exact i32 quantized predictions out-of-fold."""
    folds = make_grouped_folds(
        windows, n_folds=n_folds, allow_incomplete=allow_incomplete
    )
    cluster_map = build_cluster_map(windows)
    oof_predictions: list[tuple[OpportunityWindow, list[int]]] = []
    for train_w, val_w in folds:
        w_float = fit_pairwise_ranker(
            train_w,
            n_features=n_features,
            l2=l2,
            allow_incomplete=allow_incomplete,
        )
        w_i32 = quantize_weights(w_float)
        for w in val_w:
            oof_predictions.append((w, w_i32))

    metrics = _evaluate_window_predictions(
        oof_predictions,
        cluster_map,
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )
    return {
        "n_folds": len(folds),
        "group_by": "connected_game_seed",
        "l2": l2,
        "pairwise_accuracy": metrics["pairwise_accuracy"],
        "weighted_pairwise_accuracy": metrics["weighted_pairwise_accuracy"],
        "n_pairs": metrics["n_pairs"],
        "held_out_wr_lift": metrics["wr_lift"],
        "held_out_confirmed_wr_lift": metrics["confirmed_wr_lift"],
        "held_out_paired_confirmed_regret": metrics["paired_confirmed_regret"],
        "held_out_oracle_regret": metrics["oracle_regret"],
        "oof_ranker_g2_hit_rate": metrics["oof_ranker_g2_hit_rate"],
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
    if ci.ci_low is None or ci.ci_high is None:
        return (
            f"{fmt.format(ci.estimate * 100.0)} "
            f"[95% cluster CI: unavailable] "
            f"(n={ci.n_windows} windows, {ci.n_games} clusters)"
        )
    return (
        f"{fmt.format(ci.estimate * 100.0)} "
        f"[95% cluster CI: {fmt.format(ci.ci_low * 100.0)}, {fmt.format(ci.ci_high * 100.0)}] "
        f"(n={ci.n_windows} windows, {ci.n_games} clusters)"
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


def _combine_g2_go_flags(flags: Sequence[bool | None]) -> bool | None:
    if any(f is False for f in flags):
        return False
    if all(f is True for f in flags):
        return True
    return None


def analyze_dataset(
    feature_names: Sequence[str],
    windows: Sequence[OpportunityWindow],
    *,
    n_folds: int = 5,
    l2: float = 10.0,
    threshold: float = G2_DELTA_THRESHOLD,
    n_boot: int = 2000,
    allow_incomplete: bool = False,
) -> dict[str, object]:
    """Run full unbiased G2 Opportunity Ceiling + leak-free G3 Additive Ranker analysis."""
    validate_windows(windows, allow_incomplete=allow_incomplete)
    rate_status = _dataset_rate_completeness(windows, allow_incomplete=allow_incomplete)
    cluster_map = build_cluster_map(windows)
    n_clusters = len(set(cluster_map.values()))

    g2_all = compute_g2_opportunity_ceiling(
        windows,
        threshold=threshold,
        op_kind_filter=None,
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )
    g2_strike = compute_g2_opportunity_ceiling(
        windows,
        threshold=threshold,
        op_kind_filter="strike",
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )
    g2_defend = compute_g2_opportunity_ceiling(
        windows,
        threshold=threshold,
        op_kind_filter="defend",
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )
    g2_expand = compute_g2_opportunity_ceiling(
        windows,
        threshold=threshold,
        op_kind_filter="expand",
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )

    # Gate overall G2 GO on non-exploratory complete data + CI lower bound for ALL, STRIKE, and DEFEND.
    g2_go_met = (
        None
        if rate_status["exploratory"]
        else _combine_g2_go_flags(
            (
                g2_all["g2_go_met"],  # type: ignore[arg-type]
                g2_strike["g2_go_met"],  # type: ignore[arg-type]
                g2_defend["g2_go_met"],  # type: ignore[arg-type]
            )
        )
    )

    cv = cross_validate_ranker(
        windows,
        n_features=len(feature_names),
        n_folds=n_folds,
        l2=l2,
        n_boot=n_boot,
        allow_incomplete=allow_incomplete,
    )

    full_w_float = fit_pairwise_ranker(
        windows,
        n_features=len(feature_names),
        l2=l2,
        allow_incomplete=allow_incomplete,
    )
    full_w_i32 = quantize_weights(full_w_float)
    full_eval = evaluate_ranker_on_windows(
        windows, full_w_i32, n_boot=n_boot, allow_incomplete=allow_incomplete
    )

    paired_regret_ci: ClusterCI = cv["held_out_paired_confirmed_regret"]  # type: ignore[assignment]

    neural_withheld_reasons: list[str] = []
    if allow_incomplete:
        neural_withheld_reasons.append("exploratory_allow_incomplete")
    if rate_status["incomplete_windows"]:
        neural_withheld_reasons.append(
            f"incomplete_windows({rate_status['incomplete_windows']})"
        )
    if rate_status["missing_op_took_windows"]:
        neural_withheld_reasons.append(
            f"missing_op_took_windows({rate_status['missing_op_took_windows']})"
        )
    if g2_all["missing_split_windows"]:
        neural_withheld_reasons.append(
            f"missing_split_windows({g2_all['missing_split_windows']})"
        )
    if not g2_all["has_split_salt_confirmation"] or paired_regret_ci.n_windows == 0:
        neural_withheld_reasons.append("no_split_salt_confirmation")
    elif (
        paired_regret_ci.n_games < MIN_CI_CLUSTERS
        or paired_regret_ci.ci_low is None
        or paired_regret_ci.ci_high is None
    ):
        neural_withheld_reasons.append(
            f"unavailable_paired_ci(n_clusters={paired_regret_ci.n_games})"
        )

    confirmed_regret: float | None = None
    neural_warranted: bool | None = None
    if g2_all["has_split_salt_confirmation"] and paired_regret_ci.n_windows > 0:
        confirmed_regret = max(0.0, paired_regret_ci.estimate)
        if (
            not neural_withheld_reasons
            and paired_regret_ci.ci_low is not None
            and paired_regret_ci.ci_low >= NEURAL_REGRET_THRESHOLD
        ):
            neural_warranted = True

    return {
        "n_windows": len(windows),
        "n_games": n_clusters,
        "n_clusters": n_clusters,
        "exploratory": rate_status["exploratory"],
        "incomplete_windows": rate_status["incomplete_windows"],
        "missing_finished_windows": rate_status["missing_finished_windows"],
        "missing_op_took_windows": rate_status["missing_op_took_windows"],
        "feature_names": list(feature_names),
        "feat_scale": FEAT_SCALE,
        "score_unit": "log_odds_milli",
        "g2_go_met": g2_go_met,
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
        "neural_confirmation_withheld_reasons": neural_withheld_reasons,
    }


def _fmt_verdict(
    flag: bool | None, withheld_reasons: Sequence[str] | None = None
) -> str:
    if flag is True:
        return "CONFIRMED GO (True)"
    if withheld_reasons:
        return f"NOT CONFIRMED (None; withheld: {', '.join(withheld_reasons)})"
    return "NOT CONFIRMED (None; inspect rates & CIs)"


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
        description="Analyze unbiased G2 Opportunity Ceiling and fit readable additive i32 op ranker."
    )
    ap.add_argument("input_path", help="Counterfactual CSV or JSONL from op_opportunity_bench")
    ap.add_argument(
        "--format",
        choices=("csv", "jsonl"),
        default=None,
        help="Input format (auto-detected from extension if omitted)",
    )
    ap.add_argument("--folds", type=int, default=5, help="Number of connected-cluster CV folds")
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
        help="Cluster bootstrap resamples for 95%% CIs (by connected (game_id, map_seed) cluster)",
    )
    ap.add_argument(
        "--allow-incomplete",
        action="store_true",
        help="Allow rows with finished_rate < 1.0 (rejected by default to avoid turn-cap loss bias)",
    )
    ap.add_argument(
        "--json-out",
        default=None,
        help="Optional path to write full machine-readable JSON report",
    )
    args = ap.parse_args(argv)

    feature_names, windows = load_dataset(
        args.input_path, fmt=args.format, allow_incomplete=args.allow_incomplete
    )
    if not windows:
        print("No opportunity windows loaded!", file=sys.stderr)
        return 1

    report = analyze_dataset(
        feature_names,
        windows,
        n_folds=args.folds,
        l2=args.l2,
        threshold=args.g2_threshold,
        n_boot=args.boot,
        allow_incomplete=args.allow_incomplete,
    )

    print(
        f"Loaded {report['n_windows']} opportunity windows across "
        f"{report['n_clusters']} connected (game_id, map_seed) clusters"
    )
    if report["exploratory"]:
        print(
            "NOTE: Exploratory mode (--allow-incomplete or incomplete/missing rates: "
            f"incomplete_windows={report['incomplete_windows']}, "
            f"missing_finished_windows={report['missing_finished_windows']}, "
            f"missing_op_took_windows={report['missing_op_took_windows']}) "
            "— confirmed verdicts withheld."
        )

    print(
        "\n=== G2 Opportunity Ceiling (Unbiased pos-neg, Threshold >= +{:.0f} pp, >= {} conf salts) ===".format(
            args.g2_threshold * 100.0, MIN_G2_CONF_SALTS
        )
    )
    g2_map: dict[str, dict[str, object]] = report["g2"]  # type: ignore[assignment]
    for label, key in (
        ("All Ops", "all"),
        ("Offense (Strike)", "strike"),
        ("Defense (Defend)", "defend"),
        ("Expand (Economy)", "expand"),
    ):
        g2 = g2_map[key]
        print(
            f"  {label:<17} Split Coverage        : "
            f"{g2['eligible_windows']}/{g2['tested_windows']} tested windows "
            f"(excluded={g2['excluded_windows']}, missing_split={g2['missing_split_windows']}, "
            f"incomplete={g2['incomplete_windows']}, missing_op_took={g2['missing_op_took_windows']}, "
            f"refused_only={g2['refused_only_windows']})"
        )
        if g2["has_split_salt_confirmation"]:
            print(
                f"  {'':<17} Unbiased G2 Hit Rate  : {_fmt_ci_pct(g2['confirmed_hit_rate'], signed=True)}"  # type: ignore[arg-type]
            )
            print(
                f"  {'':<17} Confirmed Mean Lift   : {_fmt_ci_pct(g2['confirmed_lift'], signed=True)}"  # type: ignore[arg-type]
            )
            print(
                f"  {'':<17} G2 Gate (CI_lo>=30%)  : {_fmt_verdict(g2['g2_go_met'], g2['confirmation_withheld_reasons'])}"  # type: ignore[arg-type]
            )
        print(
            f"  {'':<17} Naive Oracle Hit Rate : {_fmt_ci_pct(g2['naive_hit_rate'])}"  # type: ignore[arg-type]
        )
        print(
            f"  {'':<17} Naive Oracle Lift     : {_fmt_ci_pct(g2['naive_lift'], signed=True)}"  # type: ignore[arg-type]
        )
    overall_reasons = (
        ["exploratory"]
        if report["exploratory"]
        else [
            f"{k}:{','.join(g2_map[k]['confirmation_withheld_reasons'])}"  # type: ignore[arg-type]
            for k in ("all", "strike", "defend")
            if g2_map[k]["confirmation_withheld_reasons"]
        ]
    )
    print(
        f"  Overall G2 GO (all & strike & defend CI_lo >= 30%): "
        f"{_fmt_verdict(report['g2_go_met'], overall_reasons)}"  # type: ignore[arg-type]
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
    paired_regret_ci: ClusterCI = cv["held_out_paired_confirmed_regret"]  # type: ignore[assignment]
    if report["remaining_confirmed_regret"] is not None:
        print(
            f"  Remaining Confirmed Regret  : {report['remaining_confirmed_regret'] * 100.0:.2f} pp "
            f"(paired: {_fmt_ci_pct(paired_regret_ci, signed=True)})"
        )
    neural = report["neural_challenger_warranted"]
    neural_reasons: list[str] = report["neural_confirmation_withheld_reasons"]  # type: ignore[assignment]
    if neural is True:
        neural_str = "CONFIRMED (95% cluster CI_lo >= +3.0 pp confirmed regret headroom)"
    elif neural_reasons:
        neural_str = f"NOT CONFIRMED (None; withheld: {', '.join(neural_reasons)})"
    else:
        neural_str = "NOT CONFIRMED (None; inspect confirmed regret & CIs)"
    print(f"  Neural Challenger Warranted : {neural_str}")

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
