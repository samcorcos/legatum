#!/usr/bin/env python3
"""Unit tests for tools/sim/fit_op_ranker.py (Phase 2 G2/G3 pipeline)."""

from __future__ import annotations

import csv
import io
import json
import random
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fit_op_ranker as fpr  # noqa: E402


_UNSET: object = object()


def _make_row(
    *,
    game_id: str,
    map_seed: int,
    turn: int,
    seat: int,
    op_kind: str,
    target_id: int,
    features: tuple[int, ...],
    incumbent_won: float,
    cand_won: float,
    disc_delta_win: float | None | object = _UNSET,
    conf_delta_win: float | None = None,
    salts: int = 4,
    finished_rate: float | None = 1.0,
    op_took: float | None | object = _UNSET,
) -> fpr.CandidateRow:
    delta = cand_won - incumbent_won
    disc: float | None = delta if disc_delta_win is _UNSET else disc_delta_win  # type: ignore[assignment]
    took: float | None = (
        (0.0 if op_kind == "continue" else 1.0) if op_took is _UNSET else op_took  # type: ignore[assignment]
    )
    return fpr.CandidateRow(
        game_id=game_id,
        map_seed=map_seed,
        source_kind="selfplay",
        turn=turn,
        seat=seat,
        faction="Mongols",
        op_kind=op_kind,
        target_id=target_id,
        op_buy=0,
        salts=salts,
        features=features,
        incumbent_won=incumbent_won,
        cand_won=cand_won,
        delta_win=delta,
        disc_delta_win=disc,
        conf_delta_win=conf_delta_win,
        t20_captured=0.0,
        t20_retained=0.0,
        finished_rate=finished_rate,
        op_took=took,
    )


def _write_csv(path: Path, feature_names: list[str], windows: list[fpr.OpportunityWindow]) -> None:
    cols = [
        "game_id",
        "map_seed",
        "source_kind",
        "turn",
        "seat",
        "faction",
        "op_kind",
        "target_id",
        "op_buy",
        "salts",
        *feature_names,
        "incumbent_won",
        "cand_won",
        "delta_win",
        "disc_delta_win",
        "conf_delta_win",
        "finished_rate",
        "t20_captured",
        "t20_retained",
        "op_took",
    ]
    with path.open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(cols)
        for win in windows:
            for c in win.candidates:
                w.writerow(
                    [
                        c.game_id,
                        c.map_seed,
                        c.source_kind,
                        c.turn,
                        c.seat,
                        c.faction,
                        c.op_kind,
                        c.target_id,
                        c.op_buy,
                        c.salts,
                        *c.features,
                        f"{c.incumbent_won:.6f}",
                        f"{c.cand_won:.6f}",
                        f"{c.delta_win:.6f}",
                        "" if c.disc_delta_win is None else f"{c.disc_delta_win:.6f}",
                        "" if c.conf_delta_win is None else f"{c.conf_delta_win:.6f}",
                        "" if c.finished_rate is None else f"{c.finished_rate:.6f}",
                        f"{c.t20_captured:.6f}",
                        f"{c.t20_retained:.6f}",
                        "" if c.op_took is None else f"{c.op_took:.6f}",
                    ]
                )


def _write_jsonl(
    path: Path, feature_names: list[str], windows: list[fpr.OpportunityWindow]
) -> None:
    with path.open("w", encoding="utf-8") as fh:
        for win in windows:
            for c in win.candidates:
                obj: dict[str, object] = {
                    "game_id": c.game_id,
                    "map_seed": c.map_seed,
                    "source_kind": c.source_kind,
                    "turn": c.turn,
                    "seat": c.seat,
                    "faction": c.faction,
                    "op_kind": c.op_kind,
                    "target_id": c.target_id,
                    "op_buy": c.op_buy,
                    "salts": c.salts,
                    "incumbent_won": c.incumbent_won,
                    "cand_won": c.cand_won,
                    "delta_win": c.delta_win,
                    "disc_delta_win": c.disc_delta_win,
                    "conf_delta_win": c.conf_delta_win,
                    "finished_rate": c.finished_rate,
                    "t20_captured": c.t20_captured,
                    "t20_retained": c.t20_retained,
                    "op_took": c.op_took,
                }
                for name, val in zip(feature_names, c.features):
                    obj[name] = val
                fh.write(json.dumps(obj) + "\n")


class TestFitOpRanker(unittest.TestCase):
    def test_connected_component_folds_and_clusters_never_split_game_or_seed(self) -> None:
        # Two different files (save_a, save_b) share map_seed=1000, and each game has 2 seats
        # across 3 turns. Connected components must keep both files and all seats together.
        windows: list[fpr.OpportunityWindow] = []
        specs = [
            ("save_a", 1000),
            ("save_b", 1000),
            ("g1", 1001),
            ("g2", 1002),
            ("g3", 1003),
        ]
        for gid, seed in specs:
            for seat in (0, 1):
                for turn in (20, 40, 60):
                    r0 = _make_row(
                        game_id=gid,
                        map_seed=seed,
                        turn=turn,
                        seat=seat,
                        op_kind="continue",
                        target_id=-1,
                        features=(0, 0),
                        incumbent_won=0.2,
                        cand_won=0.2,
                    )
                    r1 = _make_row(
                        game_id=gid,
                        map_seed=seed,
                        turn=turn,
                        seat=seat,
                        op_kind="strike",
                        target_id=1,
                        features=(1000, 500),
                        incumbent_won=0.2,
                        cand_won=0.4,
                    )
                    windows.append(fpr.OpportunityWindow(gid, seed, turn, seat, (r0, r1)))

        cluster_map = fpr.build_cluster_map(windows)
        self.assertEqual(cluster_map[("save_a", 1000)], cluster_map[("save_b", 1000)])
        self.assertEqual(len(set(cluster_map.values())), 4)

        folds = fpr.make_grouped_folds(windows, n_folds=4)
        self.assertEqual(len(folds), 4)
        seen_val = 0
        for tr, va in folds:
            self.assertTrue({w.game_id for w in tr}.isdisjoint({w.game_id for w in va}))
            self.assertTrue({w.map_seed for w in tr}.isdisjoint({w.map_seed for w in va}))
            # save_a and save_b must always land on the same side of every split.
            va_gids = {w.game_id for w in va}
            self.assertEqual("save_a" in va_gids, "save_b" in va_gids)
            seen_val += len(va)
        self.assertEqual(seen_val, len(windows))

        # Bootstrap CI clusters must also count 4 connected clusters, not 5 game_ids.
        g2 = fpr.compute_g2_opportunity_ceiling(windows, threshold=0.10, n_boot=200)
        self.assertEqual(g2["naive_hit_rate"].n_games, 4)

    def test_random_null_unbiased_g2_centers_at_zero_and_never_triggers_go(self) -> None:
        # Pure i.i.d. Bernoulli(0.25) noise across 60 games at both 4 and 16 salts:
        # unbiased (pos - neg) hit rate centers near 0% and verdict stays None (never True).
        for salts in (4, 16):
            rng = random.Random(20261225 + salts)
            half = salts // 2
            windows: list[fpr.OpportunityWindow] = []
            for g in range(60):
                for turn in (40, 80):
                    inc = [1 if rng.random() < 0.25 else 0 for _ in range(salts)]
                    inc_w = sum(inc) / float(salts)
                    cands = [
                        _make_row(
                            game_id=f"null_{g}",
                            map_seed=8000 + g,
                            turn=turn,
                            seat=0,
                            op_kind="continue",
                            target_id=-1,
                            features=(0, 0, 0),
                            incumbent_won=inc_w,
                            cand_won=inc_w,
                            disc_delta_win=0.0,
                            conf_delta_win=0.0,
                            salts=salts,
                        )
                    ]
                    arm_specs = [
                        ("strike", 1, (1000, 0, 0)),
                        ("strike", 2, (1000, 0, 0)),
                        ("strike", 3, (1000, 0, 0)),
                        ("defend", 10, (0, 1000, 0)),
                        ("defend", 11, (0, 1000, 0)),
                        ("expand", -1, (0, 0, 1000)),
                    ]
                    for kind, tid, feats in arm_specs:
                        cur = [1 if rng.random() < 0.25 else 0 for _ in range(salts)]
                        deltas = [cur[s] - inc[s] for s in range(salts)]
                        disc_dw = sum(deltas[0::2]) / float(half)
                        conf_dw = sum(deltas[1::2]) / float(half)
                        cands.append(
                            _make_row(
                                game_id=f"null_{g}",
                                map_seed=8000 + g,
                                turn=turn,
                                seat=0,
                                op_kind=kind,
                                target_id=tid,
                                features=feats,
                                incumbent_won=inc_w,
                                cand_won=sum(cur) / float(salts),
                                disc_delta_win=disc_dw,
                                conf_delta_win=conf_dw,
                                salts=salts,
                            )
                        )
                    windows.append(
                        fpr.OpportunityWindow(f"null_{g}", 8000 + g, turn, 0, tuple(cands))
                    )

            report = fpr.analyze_dataset(
                ["f_op_is_strike", "f_op_is_defend", "f_op_is_expand"],
                windows,
                n_folds=5,
                l2=10.0,
                n_boot=500,
            )
            g2_all = report["g2"]["all"]
            g2_strike = report["g2"]["strike"]
            g2_defend = report["g2"]["defend"]

            self.assertTrue(g2_all["has_split_salt_confirmation"])
            self.assertGreater(g2_all["raw_confirmed_hit_rate"].estimate, 0.10)
            self.assertLess(abs(g2_all["confirmed_hit_rate"].estimate), 0.12)
            self.assertIsNone(g2_all["g2_go_met"])
            self.assertIsNone(g2_strike["g2_go_met"])
            self.assertIsNone(g2_defend["g2_go_met"])
            self.assertIsNone(report["g2_go_met"])

    def test_planted_effect_never_false_no_go_including_partial_windows(self) -> None:
        # 1. Partial-window (+20 pp in 50% of windows, truly meeting RFC >= 30% bar) across
        # multiple seeds at 16 and 24 salts: verdict must NEVER be False (always True or None).
        for salts in (16, 24):
            half = salts // 2
            base_p = 1.0 / 6.0
            for seed_idx in range(5):
                rng = random.Random(30000 + salts * 100 + seed_idx)
                windows: list[fpr.OpportunityWindow] = []
                for g in range(80):
                    for turn in (40, 80):
                        has_effect = (g % 2) == 0
                        lift = 0.20 if has_effect else 0.0
                        inc = [1 if rng.random() < base_p else 0 for _ in range(salts)]
                        inc_w = sum(inc) / float(salts)
                        cands = [
                            _make_row(
                                game_id=f"part_{g}",
                                map_seed=22000 + g,
                                turn=turn,
                                seat=0,
                                op_kind="continue",
                                target_id=-1,
                                features=(0, 0),
                                incumbent_won=inc_w,
                                cand_won=inc_w,
                                disc_delta_win=0.0,
                                conf_delta_win=0.0,
                                salts=salts,
                            )
                        ]
                        arm_specs = [
                            ("strike", 1, (1000, 0), base_p + lift),
                            ("strike", 2, (1000, 0), base_p),
                            ("defend", 10, (0, 1000), base_p + lift),
                            ("defend", 11, (0, 1000), base_p),
                        ]
                        for kind, tid, feats, p_arm in arm_specs:
                            cur = [1 if rng.random() < p_arm else 0 for _ in range(salts)]
                            deltas = [cur[s] - inc[s] for s in range(salts)]
                            disc_dw = sum(deltas[0::2]) / float(half)
                            conf_dw = sum(deltas[1::2]) / float(half)
                            cands.append(
                                _make_row(
                                    game_id=f"part_{g}",
                                    map_seed=22000 + g,
                                    turn=turn,
                                    seat=0,
                                    op_kind=kind,
                                    target_id=tid,
                                    features=feats,
                                    incumbent_won=inc_w,
                                    cand_won=sum(cur) / float(salts),
                                    disc_delta_win=disc_dw,
                                    conf_delta_win=conf_dw,
                                    salts=salts,
                                )
                            )
                        windows.append(
                            fpr.OpportunityWindow(
                                f"part_{g}", 22000 + g, turn, 0, tuple(cands)
                            )
                        )

                for key in (None, "strike", "defend"):
                    g2 = fpr.compute_g2_opportunity_ceiling(
                        windows, threshold=0.10, op_kind_filter=key, n_boot=200
                    )
                    self.assertIsNot(g2["g2_go_met"], False)

        # 2. Full-window (+20 pp in 100% of windows): never False at 4 salts; True at 24 salts.
        for salts, require_true in ((4, False), (24, True)):
            rng = random.Random(9001 + salts)
            half = salts // 2
            base_p = 1.0 / 6.0
            lift = 0.20
            windows = []
            for g in range(120):
                for turn in (40, 80):
                    inc = [1 if rng.random() < base_p else 0 for _ in range(salts)]
                    inc_w = sum(inc) / float(salts)
                    cands = [
                        _make_row(
                            game_id=f"pl_{g}",
                            map_seed=12000 + g,
                            turn=turn,
                            seat=0,
                            op_kind="continue",
                            target_id=-1,
                            features=(0, 0),
                            incumbent_won=inc_w,
                            cand_won=inc_w,
                            disc_delta_win=0.0,
                            conf_delta_win=0.0,
                            salts=salts,
                        )
                    ]
                    arm_specs = [
                        ("strike", 1, (1000, 0), base_p + lift),
                        ("strike", 2, (1000, 0), base_p),
                        ("defend", 10, (0, 1000), base_p + lift),
                        ("defend", 11, (0, 1000), base_p),
                    ]
                    for kind, tid, feats, p_arm in arm_specs:
                        cur = [1 if rng.random() < p_arm else 0 for _ in range(salts)]
                        deltas = [cur[s] - inc[s] for s in range(salts)]
                        disc_dw = sum(deltas[0::2]) / float(half)
                        conf_dw = sum(deltas[1::2]) / float(half)
                        cands.append(
                            _make_row(
                                game_id=f"pl_{g}",
                                map_seed=12000 + g,
                                turn=turn,
                                seat=0,
                                op_kind=kind,
                                target_id=tid,
                                features=feats,
                                incumbent_won=inc_w,
                                cand_won=sum(cur) / float(salts),
                                disc_delta_win=disc_dw,
                                conf_delta_win=conf_dw,
                                salts=salts,
                            )
                        )
                    windows.append(
                        fpr.OpportunityWindow(f"pl_{g}", 12000 + g, turn, 0, tuple(cands))
                    )

            report = fpr.analyze_dataset(
                ["f_op_is_strike", "f_op_is_defend"],
                windows,
                n_folds=4,
                l2=10.0,
                n_boot=400,
            )
            for key in ("all", "strike", "defend"):
                verdict = report["g2"][key]["g2_go_met"]
                self.assertIsNot(verdict, False)
                if require_true:
                    self.assertIs(verdict, True)
            self.assertIsNot(report["g2_go_met"], False)
            if require_true:
                self.assertIs(report["g2_go_met"], True)

    def test_g2_gate_requires_ci_lower_bound_on_both_strike_and_defend(self) -> None:
        # 20 games: strong true Strike opportunities (16/20 -> 80%, CI_low >= 30%)
        # but weak Defend opportunities (0/20 -> 0%, CI_low == 0%).
        windows: list[fpr.OpportunityWindow] = []
        for g in range(20):
            strike_good = g < 16
            r_cont = _make_row(
                game_id=f"g{g}",
                map_seed=100 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 0),
                incumbent_won=0.20,
                cand_won=0.20,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=16,
            )
            r_strike = _make_row(
                game_id=f"g{g}",
                map_seed=100 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=7,
                features=(1000, 0),
                incumbent_won=0.20,
                cand_won=0.50 if strike_good else 0.35,
                disc_delta_win=0.30,
                conf_delta_win=0.30 if strike_good else 0.0,
                salts=16,
            )
            r_defend = _make_row(
                game_id=f"g{g}",
                map_seed=100 + g,
                turn=40,
                seat=0,
                op_kind="defend",
                target_id=2,
                features=(0, 1000),
                incumbent_won=0.20,
                cand_won=0.20,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=16,
            )
            windows.append(
                fpr.OpportunityWindow(
                    f"g{g}", 100 + g, 40, 0, (r_cont, r_defend, r_strike)
                )
            )

        report = fpr.analyze_dataset(
            ["f_op_is_strike", "f_op_is_defend"], windows, n_folds=5, n_boot=400
        )
        self.assertIs(report["g2"]["all"]["g2_go_met"], True)
        self.assertIs(report["g2"]["strike"]["g2_go_met"], True)
        self.assertIsNone(report["g2"]["defend"]["g2_go_met"])
        # Overall gate must not confirm GO when defend misses CI_low >= 30%.
        self.assertIsNone(report["g2_go_met"])

        # Now make defend also meet CI_low >= 30% across the same 20 games -> overall gate passes.
        windows_both: list[fpr.OpportunityWindow] = []
        for g, w in enumerate(windows):
            r_cont, _, r_strike = w.candidates
            def_good = g < 16
            r_def_strong = _make_row(
                game_id=w.game_id,
                map_seed=w.map_seed,
                turn=w.turn,
                seat=w.seat,
                op_kind="defend",
                target_id=2,
                features=(0, 1000),
                incumbent_won=0.20,
                cand_won=0.50 if def_good else 0.20,
                disc_delta_win=0.30 if def_good else 0.0,
                conf_delta_win=0.30 if def_good else 0.0,
                salts=16,
            )
            windows_both.append(
                fpr.OpportunityWindow(
                    w.game_id, w.map_seed, w.turn, w.seat, (r_cont, r_def_strong, r_strike)
                )
            )

        report_both = fpr.analyze_dataset(
            ["f_op_is_strike", "f_op_is_defend"], windows_both, n_folds=5, n_boot=400
        )
        self.assertTrue(report_both["g2"]["strike"]["g2_go_met"])
        self.assertTrue(report_both["g2"]["defend"]["g2_go_met"])
        self.assertTrue(report_both["g2_go_met"])

    def test_validation_rejects_bad_continue_incomplete_and_refused_ops(self) -> None:
        r_strike = _make_row(
            game_id="bad",
            map_seed=1,
            turn=20,
            seat=0,
            op_kind="strike",
            target_id=1,
            features=(1000,),
            incumbent_won=0.2,
            cand_won=0.6,
            disc_delta_win=0.4,
            conf_delta_win=0.4,
        )
        # 0 continue rows -> ValueError.
        with self.assertRaises(ValueError):
            fpr.validate_windows([fpr.OpportunityWindow("bad", 1, 20, 0, (r_strike,))])

        # 2 continue rows -> ValueError.
        r_cont = _make_row(
            game_id="bad",
            map_seed=1,
            turn=20,
            seat=0,
            op_kind="continue",
            target_id=-1,
            features=(0,),
            incumbent_won=0.2,
            cand_won=0.2,
            disc_delta_win=0.0,
            conf_delta_win=0.0,
        )
        with self.assertRaises(ValueError):
            fpr.validate_windows([fpr.OpportunityWindow("bad", 1, 20, 0, (r_cont, r_cont))])

        # Incomplete row (finished_rate < 1.0) -> ValueError by default, allowed with flag.
        r_inc = _make_row(
            game_id="inc",
            map_seed=2,
            turn=20,
            seat=0,
            op_kind="strike",
            target_id=1,
            features=(1000,),
            incumbent_won=0.2,
            cand_won=0.6,
            disc_delta_win=0.4,
            conf_delta_win=0.4,
            finished_rate=0.75,
        )
        w_inc = fpr.OpportunityWindow("inc", 2, 20, 0, (r_cont, r_inc))
        with self.assertRaises(ValueError):
            fpr.validate_windows([w_inc])
        fpr.validate_windows([w_inc], allow_incomplete=True)

        # Refused alternative (op_took=0.0) must not count as a tested opportunity.
        refused_windows: list[fpr.OpportunityWindow] = []
        for g in range(4):
            rc = _make_row(
                game_id=f"ref_{g}",
                map_seed=400 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0,),
                incumbent_won=0.2,
                cand_won=0.2,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
            )
            rs_refused = _make_row(
                game_id=f"ref_{g}",
                map_seed=400 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=1,
                features=(1000,),
                incumbent_won=0.2,
                cand_won=0.9,
                disc_delta_win=0.7,
                conf_delta_win=0.7,
                op_took=0.0,
            )
            refused_windows.append(
                fpr.OpportunityWindow(f"ref_{g}", 400 + g, 40, 0, (rc, rs_refused))
            )
        g2_ref = fpr.compute_g2_opportunity_ceiling(refused_windows, threshold=0.10, n_boot=100)
        self.assertEqual(g2_ref["naive_hit_rate"].n_windows, 0)
        self.assertFalse(g2_ref["has_split_salt_confirmation"])

    def test_linear_ranker_recovers_separable_ground_truth_low_regret(self) -> None:
        # Synthetic linearly separable ground truth over force ratio, walls, and city VP.
        # Continue uses all-zero features and zero win-rate delta.
        rng = random.Random(12345)
        feature_names = ["f_op_is_strike", "f_force_ratio", "f_target_walls", "f_target_vp_value"]
        windows: list[fpr.OpportunityWindow] = []

        for g in range(25):
            for seat in (0, 1):
                turn = 40
                r_cont = _make_row(
                    game_id=f"lin_{g}",
                    map_seed=5000 + g,
                    turn=turn,
                    seat=seat,
                    op_kind="continue",
                    target_id=-1,
                    features=(0, 0, 0, 0),
                    incumbent_won=0.30,
                    cand_won=0.30,
                    disc_delta_win=0.0,
                    conf_delta_win=0.0,
                    salts=16,
                )
                cands = [r_cont]
                for tid in range(3):
                    fr = rng.randint(400, 2000)
                    walls = rng.choice([0, 1000])
                    vp = rng.randint(200, 1500)
                    true_dw = (
                        -0.30
                        + 0.35 * (fr / 1000.0)
                        - 0.28 * (walls / 1000.0)
                        + 0.18 * (vp / 1000.0)
                    )
                    true_dw = max(-0.30, min(0.60, true_dw))
                    cands.append(
                        _make_row(
                            game_id=f"lin_{g}",
                            map_seed=5000 + g,
                            turn=turn,
                            seat=seat,
                            op_kind="strike",
                            target_id=tid + 1,
                            features=(1000, fr, walls, vp),
                            incumbent_won=0.30,
                            cand_won=0.30 + true_dw,
                            disc_delta_win=true_dw,
                            conf_delta_win=true_dw,
                            salts=16,
                        )
                    )
                windows.append(
                    fpr.OpportunityWindow(f"lin_{g}", 5000 + g, turn, seat, tuple(cands))
                )

        report = fpr.analyze_dataset(
            feature_names, windows, n_folds=5, l2=1.0, n_boot=300
        )
        cv = report["cv"]
        self.assertGreater(cv["pairwise_accuracy"], 0.92)
        self.assertGreater(cv["held_out_wr_lift"].estimate, 0.15)
        self.assertLess(cv["held_out_oracle_regret"].estimate, 0.02)
        self.assertIsNone(report["neural_challenger_warranted"])

        w_i32 = report["full_fit"]["weights_i32"]
        self.assertGreater(w_i32[1], 0)
        self.assertLess(w_i32[2], 0)
        self.assertGreater(w_i32[3], 0)

    def test_nonlinear_xor_triggers_high_regret_neural_signal(self) -> None:
        # Pure XOR interaction cannot be separated by an additive linear ranker.
        feature_names = ["f_x1", "f_x2"]
        windows: list[fpr.OpportunityWindow] = []
        combos = [(0, 0, -0.20), (1000, 0, 0.40), (0, 1000, 0.40), (1000, 1000, -0.20)]
        for g in range(12):
            r_cont = _make_row(
                game_id=f"xor_{g}",
                map_seed=7000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(500, 500),
                incumbent_won=0.25,
                cand_won=0.25,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            cands = [r_cont]
            for idx, (x1, x2, dw) in enumerate(combos):
                cands.append(
                    _make_row(
                        game_id=f"xor_{g}",
                        map_seed=7000 + g,
                        turn=40,
                        seat=0,
                        op_kind="strike",
                        target_id=idx + 1,
                        features=(x1, x2),
                        incumbent_won=0.25,
                        cand_won=0.25 + dw,
                        disc_delta_win=dw,
                        conf_delta_win=dw,
                        salts=4,
                    )
                )
            windows.append(fpr.OpportunityWindow(f"xor_{g}", 7000 + g, 40, 0, tuple(cands)))

        report = fpr.analyze_dataset(
            feature_names, windows, n_folds=4, l2=1.0, n_boot=200
        )
        self.assertGreater(report["remaining_confirmed_regret"], 0.10)
        self.assertTrue(report["neural_challenger_warranted"])

    def test_csv_jsonl_roundtrip_and_cli(self) -> None:
        feature_names = ["f_op_is_strike", "f_force_ratio"]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(4):
            r0 = _make_row(
                game_id=f"rt_{g}",
                map_seed=900 + g,
                turn=20,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 1000),
                incumbent_won=0.5,
                cand_won=0.5,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            r1 = _make_row(
                game_id=f"rt_{g}",
                map_seed=900 + g,
                turn=20,
                seat=0,
                op_kind="strike",
                target_id=3,
                features=(1000, 1800),
                incumbent_won=0.5,
                cand_won=1.0,
                disc_delta_win=0.5,
                conf_delta_win=0.5,
                salts=4,
            )
            windows.append(fpr.OpportunityWindow(f"rt_{g}", 900 + g, 20, 0, (r0, r1)))

        with tempfile.TemporaryDirectory() as tmp:
            csv_path = Path(tmp) / "data.csv"
            jsonl_path = Path(tmp) / "data.jsonl"
            json_out = Path(tmp) / "report.json"

            _write_csv(csv_path, feature_names, windows)
            _write_jsonl(jsonl_path, feature_names, windows)

            f_csv, w_csv = fpr.load_dataset(csv_path)
            f_jsonl, w_jsonl = fpr.load_dataset(jsonl_path)
            self.assertEqual(f_csv, feature_names)
            self.assertEqual(f_jsonl, feature_names)
            self.assertEqual(len(w_csv), 4)
            self.assertEqual(len(w_jsonl), 4)
            self.assertEqual(w_csv, w_jsonl)

            buf = io.StringIO()
            with redirect_stdout(buf):
                rc = fpr.main(
                    [
                        str(csv_path),
                        "--folds",
                        "4",
                        "--boot",
                        "100",
                        "--json-out",
                        str(json_out),
                    ]
                )
            self.assertEqual(rc, 0)
            out_text = buf.getvalue()
            self.assertIn("G2 Opportunity Ceiling", out_text)
            self.assertIn("OP_RANKER_WEIGHTS", out_text)
            saved = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertEqual(saved["n_windows"], 4)
            self.assertEqual(saved["n_clusters"], 4)

    def test_weak_inputs_and_exact_i64_sum_then_divide(self) -> None:
        # Exact i64 sum-then-divide matching Rust value_fn.rs:304-310.
        self.assertEqual(fpr.score_candidate_i32((999,), (-1,)), 0)
        self.assertEqual(fpr.score_candidate_i32((500,), (-1500,)), -750)
        self.assertEqual(fpr.score_candidate_i32((-999,), (1,)), 0)
        # Sum-then-divide accumulates (-500 + -500) / 1000 = -1 (NOT 0 + 0 = 0).
        self.assertEqual(fpr.score_candidate_i32((500, 500), (-1, -1)), -1)
        self.assertEqual(fpr.score_candidate_i32((600, 600), (1, 1)), 1)
        # Large integer values divide accurately without float rounding loss.
        self.assertEqual(fpr.rust_div_i64(-(10**18 + 999), 1000), -(10**15))

        # Fewer than 2 clusters -> CI bounds and SE must be None.
        single_ci = fpr.cluster_ci_95([("only_cluster", 0.5), ("only_cluster", 1.0)], n_boot=200)
        self.assertAlmostEqual(single_ci.estimate, 0.75, places=6)
        self.assertIsNone(single_ci.ci_low)
        self.assertIsNone(single_ci.ci_high)
        self.assertIsNone(single_ci.se_cluster)

        # Fewer than 2 confirmation salts (salts=2 -> only 1 confirmation salt):
        # G2 confirmation and neural_challenger_warranted must both be unavailable (None),
        # never falling back to biased oracle regret.
        feature_names = ["f_op_is_strike", "f_force_ratio"]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(6):
            r0 = _make_row(
                game_id=f"s2_{g}",
                map_seed=300 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 800),
                incumbent_won=0.0,
                cand_won=0.0,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=2,
            )
            r1 = _make_row(
                game_id=f"s2_{g}",
                map_seed=300 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=5,
                features=(1000, 1800 if g < 4 else 500),
                incumbent_won=0.0,
                cand_won=1.0 if g < 4 else 0.0,
                disc_delta_win=1.0 if g < 4 else 0.0,
                conf_delta_win=1.0 if g < 4 else 0.0,
                salts=2,
            )
            windows.append(fpr.OpportunityWindow(f"s2_{g}", 300 + g, 40, 0, (r0, r1)))

        report = fpr.analyze_dataset(
            feature_names, windows, n_folds=3, l2=1.0, n_boot=200
        )
        self.assertFalse(report["g2"]["all"]["has_split_salt_confirmation"])
        self.assertIsNone(report["g2"]["all"]["g2_go_met"])
        self.assertIsNone(report["g2_go_met"])
        self.assertIsNone(report["remaining_confirmed_regret"])
        self.assertIsNone(report["neural_challenger_warranted"])
        self.assertAlmostEqual(
            report["g2"]["all"]["naive_hit_rate"].estimate, 4.0 / 6.0, places=6
        )

    def test_paired_confirmed_regret_matches_eligible_windows_and_confirmation_salts(
        self,
    ) -> None:
        # Case 1 (ChatGPT counterexample): each game has 2 windows:
        # - turn 40 has a tested strike (+0.50 in both halves) that the OOF ranker always picks;
        # - turn 80 has only a refused alternative (op_took=0.0).
        # Unconditional CV lift is 0.25, while G2 ceiling on eligible windows is 0.50,
        # yet paired confirmed regret on the SAME eligible windows & confirmation salts is 0.00!
        feature_names = ["f_op_is_strike", "f_signal"]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(8):
            c40 = _make_row(
                game_id=f"p_{g}",
                map_seed=11000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 0),
                incumbent_won=0.25,
                cand_won=0.25,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            s40 = _make_row(
                game_id=f"p_{g}",
                map_seed=11000 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=1,
                features=(1000, 1000),
                incumbent_won=0.25,
                cand_won=0.75,
                disc_delta_win=0.50,
                conf_delta_win=0.50,
                salts=4,
            )
            windows.append(fpr.OpportunityWindow(f"p_{g}", 11000 + g, 40, 0, (c40, s40)))

            c80 = _make_row(
                game_id=f"p_{g}",
                map_seed=11000 + g,
                turn=80,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 0),
                incumbent_won=0.25,
                cand_won=0.25,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            s80_ref = _make_row(
                game_id=f"p_{g}",
                map_seed=11000 + g,
                turn=80,
                seat=0,
                op_kind="strike",
                target_id=2,
                features=(1000, 1000),
                incumbent_won=0.25,
                cand_won=0.75,
                disc_delta_win=0.50,
                conf_delta_win=0.50,
                salts=4,
                op_took=0.0,
            )
            windows.append(fpr.OpportunityWindow(f"p_{g}", 11000 + g, 80, 0, (c80, s80_ref)))

        report = fpr.analyze_dataset(feature_names, windows, n_folds=4, l2=1.0, n_boot=200)
        self.assertAlmostEqual(report["g2"]["all"]["confirmed_lift"].estimate, 0.50, places=6)
        self.assertAlmostEqual(report["cv"]["held_out_wr_lift"].estimate, 0.25, places=6)
        self.assertAlmostEqual(
            report["cv"]["held_out_confirmed_wr_lift"].estimate, 0.50, places=6
        )
        self.assertAlmostEqual(report["remaining_confirmed_regret"], 0.0, places=6)
        self.assertIsNone(report["neural_challenger_warranted"])

        # Case 2: differing salt halves (disc=+0.50, conf=+0.10 -> delta_win=+0.30).
        # Perfect OOF ranker must have 0.00 paired confirmed regret on confirmation salts!
        diff_windows: list[fpr.OpportunityWindow] = []
        for g in range(8):
            c0 = _make_row(
                game_id=f"d_{g}",
                map_seed=12000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 0),
                incumbent_won=0.20,
                cand_won=0.20,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            s0 = _make_row(
                game_id=f"d_{g}",
                map_seed=12000 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=1,
                features=(1000, 1000),
                incumbent_won=0.20,
                cand_won=0.50,
                disc_delta_win=0.50,
                conf_delta_win=0.10,
                salts=4,
            )
            diff_windows.append(fpr.OpportunityWindow(f"d_{g}", 12000 + g, 40, 0, (c0, s0)))

        rep_diff = fpr.analyze_dataset(
            feature_names, diff_windows, n_folds=4, l2=1.0, n_boot=200
        )
        self.assertAlmostEqual(
            rep_diff["cv"]["held_out_confirmed_wr_lift"].estimate, 0.10, places=6
        )
        self.assertAlmostEqual(rep_diff["remaining_confirmed_regret"], 0.0, places=6)
        self.assertIsNone(rep_diff["neural_challenger_warranted"])

    def test_strict_csv_rejects_blank_discovery_missing_rates_and_nan(self) -> None:
        base_header = [
            "game_id",
            "map_seed",
            "source_kind",
            "turn",
            "seat",
            "faction",
            "op_kind",
            "target_id",
            "op_buy",
            "salts",
            "f_op_is_strike",
            "incumbent_won",
            "cand_won",
            "delta_win",
            "disc_delta_win",
            "conf_delta_win",
            "finished_rate",
            "t20_captured",
            "t20_retained",
            "op_took",
        ]
        with tempfile.TemporaryDirectory() as tmp:
            # Blank disc_delta_win + positive conf_delta_win must NEVER confirm G2.
            p_nodisc = Path(tmp) / "nodisc.csv"
            with p_nodisc.open("w", encoding="utf-8", newline="") as fh:
                w = csv.writer(fh)
                w.writerow(base_header)
                for g in range(4):
                    w.writerow(
                        [f"g{g}", 10 + g, "selfplay", 40, 0, "Rome", "continue", -1, 0, 4, 0, 0.2, 0.2, 0.0, "", 0.0, 1.0, 0.0, 0.0, 0.0]
                    )
                    w.writerow(
                        [f"g{g}", 10 + g, "selfplay", 40, 0, "Rome", "strike", 1, 0, 4, 1000, 0.2, 0.7, 0.5, "", 0.5, 1.0, 0.0, 0.0, 1.0]
                    )
            _, wins_nd = fpr.load_dataset(p_nodisc)
            g2_nd = fpr.compute_g2_opportunity_ceiling(wins_nd, n_boot=100)
            self.assertFalse(g2_nd["has_split_salt_confirmation"])
            self.assertIsNone(g2_nd["g2_go_met"])

            # Missing finished_rate / op_took rejected by default, allowed with --allow-incomplete
            # while preserving None missingness (never coerced to 1.0 / accepted).
            p_miss = Path(tmp) / "miss.csv"
            with p_miss.open("w", encoding="utf-8", newline="") as fh:
                w = csv.writer(fh)
                w.writerow(base_header)
                w.writerow(["g0", 10, "selfplay", 40, 0, "Rome", "continue", -1, 0, 4, 0, 0.2, 0.2, 0.0, 0.0, 0.0, "", 0.0, 0.0, ""])
                w.writerow(["g0", 10, "selfplay", 40, 0, "Rome", "strike", 1, 0, 4, 1000, 0.2, 0.7, 0.5, 0.5, 0.5, "", 0.0, 0.0, ""])
            with self.assertRaises(ValueError):
                fpr.load_dataset(p_miss)
            _, wins_legacy = fpr.load_dataset(p_miss, allow_incomplete=True)
            self.assertEqual(len(wins_legacy), 1)
            for row in wins_legacy[0].candidates:
                self.assertIsNone(row.finished_rate)
                self.assertIsNone(row.op_took)
                self.assertFalse(row.is_complete)
                self.assertFalse(row.is_tested_alternative)
            with self.assertRaises(ValueError):
                fpr.validate_windows(wins_legacy, allow_incomplete=False)

            # NaN in finished_rate, op_took, or disc_delta_win always rejected.
            for idx, (disc_v, fin_v, took_v) in enumerate(
                [("nan", "1.0", "1.0"), ("0.5", "nan", "1.0"), ("0.5", "1.0", "nan"), ("0.5", "1.2", "1.0")]
            ):
                p_nan = Path(tmp) / f"nan_{idx}.csv"
                with p_nan.open("w", encoding="utf-8", newline="") as fh:
                    w = csv.writer(fh)
                    w.writerow(base_header)
                    w.writerow(["g0", 10, "selfplay", 40, 0, "Rome", "continue", -1, 0, 4, 0, 0.2, 0.2, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0])
                    w.writerow(["g0", 10, "selfplay", 40, 0, "Rome", "strike", 1, 0, 4, 1000, 0.2, 0.7, 0.5, disc_v, 0.5, fin_v, 0.0, 0.0, took_v])
                with self.assertRaises(ValueError):
                    fpr.load_dataset(p_nan)

    def test_legacy_allow_incomplete_preserves_missingness_and_withholds_verdicts_cli_and_json(
        self,
    ) -> None:
        # ChatGPT repro: 10 independent games, NO finished_rate or op_took anywhere,
        # strike & defend both +0.50 in both halves. Under --allow-incomplete, missingness is
        # preserved, descriptive point estimates remain visible, and all confirmed verdicts
        # (g2_go_met, neural_challenger_warranted) stay None in both CLI and JSON output.
        feature_names = ["f_op_is_strike", "f_op_is_defend"]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(10):
            rc = _make_row(
                game_id=f"leg_{g}",
                map_seed=31000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 0),
                incumbent_won=0.20,
                cand_won=0.20,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
                finished_rate=None,
                op_took=None,
            )
            rs = _make_row(
                game_id=f"leg_{g}",
                map_seed=31000 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=1,
                features=(1000, 0),
                incumbent_won=0.20,
                cand_won=0.70,
                disc_delta_win=0.50,
                conf_delta_win=0.50,
                salts=4,
                finished_rate=None,
                op_took=None,
            )
            rd = _make_row(
                game_id=f"leg_{g}",
                map_seed=31000 + g,
                turn=40,
                seat=0,
                op_kind="defend",
                target_id=2,
                features=(0, 1000),
                incumbent_won=0.20,
                cand_won=0.70,
                disc_delta_win=0.50,
                conf_delta_win=0.50,
                salts=4,
                finished_rate=None,
                op_took=None,
            )
            windows.append(
                fpr.OpportunityWindow(f"leg_{g}", 31000 + g, 40, 0, (rc, rd, rs))
            )

        with tempfile.TemporaryDirectory() as tmp:
            csv_path = Path(tmp) / "legacy.csv"
            json_out = Path(tmp) / "legacy_report.json"
            _write_csv(csv_path, feature_names, windows)

            # Strict load must reject missing finished_rate / op_took.
            with self.assertRaises(ValueError):
                fpr.load_dataset(csv_path)

            # Exploratory load preserves None on every row.
            _, loaded = fpr.load_dataset(csv_path, allow_incomplete=True)
            self.assertEqual(len(loaded), 10)
            for w in loaded:
                for row in w.candidates:
                    self.assertIsNone(row.finished_rate)
                    self.assertIsNone(row.op_took)
                    self.assertFalse(row.is_complete)
                    self.assertFalse(row.is_tested_alternative)

            buf = io.StringIO()
            with redirect_stdout(buf):
                rc_code = fpr.main(
                    [
                        str(csv_path),
                        "--allow-incomplete",
                        "--folds",
                        "5",
                        "--boot",
                        "200",
                        "--json-out",
                        str(json_out),
                    ]
                )
            self.assertEqual(rc_code, 0)
            out_text = buf.getvalue()
            self.assertIn("Exploratory mode", out_text)
            self.assertIn("incomplete=10", out_text)
            self.assertIn("missing_op_took=10", out_text)
            self.assertIn("NOT CONFIRMED", out_text)
            self.assertNotIn("CONFIRMED GO", out_text)

            saved = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertTrue(saved["exploratory"])
            self.assertEqual(saved["incomplete_windows"], 10)
            self.assertEqual(saved["missing_finished_windows"], 10)
            self.assertEqual(saved["missing_op_took_windows"], 10)
            self.assertIsNone(saved["g2_go_met"])
            self.assertIsNone(saved["neural_challenger_warranted"])
            for key in ("all", "strike", "defend"):
                s = saved["g2"][key]
                self.assertAlmostEqual(s["confirmed_hit_rate"]["estimate"], 1.0, places=6)
                self.assertEqual(s["incomplete_windows"], 10)
                self.assertEqual(s["missing_op_took_windows"], 10)
                self.assertTrue(s["exploratory"])
                self.assertIsNone(s["g2_go_met"])

    def test_mixed_completeness_missing_splits_withholds_g2_go_cli_and_json(
        self,
    ) -> None:
        # ChatGPT repro on the default strict path: 2 complete split-salt windows (+0.50 in both
        # halves for strike & defend) + 8 tested windows missing discovery values.
        # Descriptive estimates stay visible for the 2 retained windows, exclusions are reported
        # per slice, and confirmed verdicts (g2_go_met, neural_challenger_warranted) stay None.
        feature_names = ["f_op_is_strike", "f_op_is_defend"]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(10):
            has_disc = g < 2
            rc = _make_row(
                game_id=f"mix_{g}",
                map_seed=32000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 0),
                incumbent_won=0.20,
                cand_won=0.20,
                disc_delta_win=0.0 if has_disc else None,
                conf_delta_win=0.0,
                salts=4,
            )
            rs = _make_row(
                game_id=f"mix_{g}",
                map_seed=32000 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=1,
                features=(1000, 0),
                incumbent_won=0.20,
                cand_won=0.70,
                disc_delta_win=0.50 if has_disc else None,
                conf_delta_win=0.50,
                salts=4,
            )
            rd = _make_row(
                game_id=f"mix_{g}",
                map_seed=32000 + g,
                turn=40,
                seat=0,
                op_kind="defend",
                target_id=2,
                features=(0, 1000),
                incumbent_won=0.20,
                cand_won=0.70,
                disc_delta_win=0.50 if has_disc else None,
                conf_delta_win=0.50,
                salts=4,
            )
            windows.append(
                fpr.OpportunityWindow(f"mix_{g}", 32000 + g, 40, 0, (rc, rd, rs))
            )

        with tempfile.TemporaryDirectory() as tmp:
            csv_path = Path(tmp) / "mixed.csv"
            json_out = Path(tmp) / "mixed_report.json"
            _write_csv(csv_path, feature_names, windows)

            buf = io.StringIO()
            with redirect_stdout(buf):
                rc_code = fpr.main(
                    [
                        str(csv_path),
                        "--folds",
                        "5",
                        "--boot",
                        "200",
                        "--json-out",
                        str(json_out),
                    ]
                )
            self.assertEqual(rc_code, 0)
            out_text = buf.getvalue()
            self.assertIn("2/10 tested windows", out_text)
            self.assertIn("excluded=8, missing_split=8", out_text)
            self.assertIn("missing_split_windows(8)", out_text)
            self.assertNotIn("CONFIRMED GO", out_text)

            saved = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertFalse(saved["exploratory"])
            self.assertIsNone(saved["g2_go_met"])
            self.assertIsNone(saved["neural_challenger_warranted"])
            for key in ("all", "strike", "defend"):
                s = saved["g2"][key]
                self.assertEqual(s["tested_windows"], 10)
                self.assertEqual(s["eligible_windows"], 2)
                self.assertEqual(s["excluded_windows"], 8)
                self.assertEqual(s["missing_split_windows"], 8)
                self.assertEqual(s["incomplete_windows"], 0)
                self.assertEqual(s["missing_op_took_windows"], 0)
                self.assertAlmostEqual(s["confirmed_hit_rate"]["estimate"], 1.0, places=6)
                self.assertIn("missing_split_windows(8)", s["confirmation_withheld_reasons"])
                self.assertIsNone(s["g2_go_met"])

    def test_one_eligible_cluster_withholds_neural_challenger_confirmation(self) -> None:
        # Case A (ChatGPT exact repro): 1 eligible cluster with +0.50 paired confirmed regret
        # and 9 clusters without discovery. Point estimate stays descriptive (~0.50), CI bounds
        # are None, and neural_challenger_warranted must stay None in both Python and CLI/JSON.
        feature_names = ["f_x1", "f_x2"]
        combos = [(0, 0, -0.20), (1000, 0, 0.50), (0, 1000, 0.50), (1000, 1000, -0.20)]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(10):
            has_disc = g == 0
            rc = _make_row(
                game_id=f"one_{g}",
                map_seed=33000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(500, 500),
                incumbent_won=0.25,
                cand_won=0.25,
                disc_delta_win=0.0 if has_disc else None,
                conf_delta_win=0.0,
                salts=4,
            )
            cands = [rc]
            for idx, (x1, x2, dw) in enumerate(combos):
                cands.append(
                    _make_row(
                        game_id=f"one_{g}",
                        map_seed=33000 + g,
                        turn=40,
                        seat=0,
                        op_kind="strike",
                        target_id=idx + 1,
                        features=(x1, x2),
                        incumbent_won=0.25,
                        cand_won=0.25 + dw,
                        disc_delta_win=dw if has_disc else None,
                        conf_delta_win=dw,
                        salts=4,
                    )
                )
            windows.append(
                fpr.OpportunityWindow(f"one_{g}", 33000 + g, 40, 0, tuple(cands))
            )

        with tempfile.TemporaryDirectory() as tmp:
            csv_path = Path(tmp) / "one_cluster.csv"
            json_out = Path(tmp) / "one_cluster.json"
            _write_csv(csv_path, feature_names, windows)

            buf = io.StringIO()
            with redirect_stdout(buf):
                rc_code = fpr.main(
                    [
                        str(csv_path),
                        "--folds",
                        "5",
                        "--l2",
                        "1.0",
                        "--boot",
                        "200",
                        "--json-out",
                        str(json_out),
                    ]
                )
            self.assertEqual(rc_code, 0)
            out_text = buf.getvalue()
            self.assertIn("95% cluster CI: unavailable", out_text)
            self.assertIn("NOT CONFIRMED", out_text)

            saved = json.loads(json_out.read_text(encoding="utf-8"))
            paired = saved["cv"]["held_out_paired_confirmed_regret"]
            self.assertEqual(paired["n_games"], 1)
            self.assertIsNone(paired["ci_low"])
            self.assertIsNone(paired["ci_high"])
            self.assertIsNotNone(saved["remaining_confirmed_regret"])
            self.assertGreaterEqual(saved["remaining_confirmed_regret"], 0.49)
            self.assertIsNone(saved["neural_challenger_warranted"])

        # Case B (isolated 1-eligible-cluster with ZERO missing splits): cluster 0 has valid
        # splits and high XOR regret; clusters 1..3 have only refused alternatives (op_took=0.0).
        # Even with missing_split_windows == 0, unavailable paired CI withholds confirmation.
        iso_windows: list[fpr.OpportunityWindow] = []
        for g in range(4):
            rc = _make_row(
                game_id=f"iso_{g}",
                map_seed=34000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(500, 500),
                incumbent_won=0.25,
                cand_won=0.25,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            cands = [rc]
            for idx, (x1, x2, dw) in enumerate(combos):
                cands.append(
                    _make_row(
                        game_id=f"iso_{g}",
                        map_seed=34000 + g,
                        turn=40,
                        seat=0,
                        op_kind="strike",
                        target_id=idx + 1,
                        features=(x1, x2),
                        incumbent_won=0.25,
                        cand_won=0.25 + dw,
                        disc_delta_win=dw,
                        conf_delta_win=dw,
                        salts=4,
                        op_took=1.0 if g == 0 else 0.0,
                    )
                )
            iso_windows.append(
                fpr.OpportunityWindow(f"iso_{g}", 34000 + g, 40, 0, tuple(cands))
            )

        iso_rep = fpr.analyze_dataset(
            feature_names, iso_windows, n_folds=4, l2=1.0, n_boot=200
        )
        self.assertEqual(iso_rep["g2"]["all"]["missing_split_windows"], 0)
        self.assertEqual(iso_rep["cv"]["held_out_paired_confirmed_regret"].n_games, 1)
        self.assertIsNone(iso_rep["cv"]["held_out_paired_confirmed_regret"].ci_low)
        self.assertIsNone(iso_rep["cv"]["held_out_paired_confirmed_regret"].ci_high)
        self.assertGreaterEqual(iso_rep["remaining_confirmed_regret"], 0.49)
        self.assertIsNone(iso_rep["neural_challenger_warranted"])
        self.assertIn(
            "unavailable_paired_ci(n_clusters=1)",
            iso_rep["neural_confirmation_withheld_reasons"],
        )

        # Case C: n_boot=0 (CI bounds unavailable even with multiple clusters) also withholds.
        noboot_windows: list[fpr.OpportunityWindow] = []
        for g in range(6):
            rc = _make_row(
                game_id=f"nb_{g}",
                map_seed=35000 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(500, 500),
                incumbent_won=0.25,
                cand_won=0.25,
                disc_delta_win=0.0,
                conf_delta_win=0.0,
                salts=4,
            )
            cands = [rc]
            for idx, (x1, x2, dw) in enumerate(combos):
                cands.append(
                    _make_row(
                        game_id=f"nb_{g}",
                        map_seed=35000 + g,
                        turn=40,
                        seat=0,
                        op_kind="strike",
                        target_id=idx + 1,
                        features=(x1, x2),
                        incumbent_won=0.25,
                        cand_won=0.25 + dw,
                        disc_delta_win=dw,
                        conf_delta_win=dw,
                        salts=4,
                    )
                )
            noboot_windows.append(
                fpr.OpportunityWindow(f"nb_{g}", 35000 + g, 40, 0, tuple(cands))
            )
        nb_rep = fpr.analyze_dataset(
            feature_names, noboot_windows, n_folds=3, l2=1.0, n_boot=0
        )
        self.assertGreaterEqual(nb_rep["remaining_confirmed_regret"], 0.49)
        self.assertIsNone(nb_rep["cv"]["held_out_paired_confirmed_regret"].ci_low)
        self.assertIsNone(nb_rep["neural_challenger_warranted"])
        self.assertEqual(nb_rep["feat_scale"], fpr.FEAT_SCALE)
        self.assertEqual(nb_rep["score_unit"], "log_odds_milli")

    def test_shared_cross_language_golden_vectors(self) -> None:
        # Shared cross-language golden vectors matching Rust `crates/ai/src/op_ranker.rs::tests`
        # and Python `tools/sim/test_train_op_ranker_nn.py::test_shared_cross_language_golden_vectors`.
        n = len(fpr.DEFAULT_FEATURE_NAMES)
        self.assertEqual(n, 23)

        # 1. Ten 999s with +1 -> sum-then-divide = +9 (per-term sum would wrongly give 0).
        f1 = [999] * 10 + [0] * (n - 10)
        w1 = [1] * 10 + [0] * (n - 10)
        self.assertEqual(fpr.score_candidate_i32(f1, w1, bias=0), 9)

        # 2. Ten 999s with -1 -> sum-then-divide = -9 (truncation toward zero).
        w2 = [-1] * 10 + [0] * (n - 10)
        self.assertEqual(fpr.score_candidate_i32(f1, w2, bias=0), -9)

        # 3. Expand [1000, 1999, 501] with [-2, 1, 2] -> (-2000 + 1999 + 1002) / 1000 = +1.
        f3 = [0] * n
        w3 = [0] * n
        f3[2], f3[20], f3[21] = 1000, 1999, 501
        w3[2], w3[20], w3[21] = -2, 1, 2
        self.assertEqual(fpr.score_candidate_i32(f3, w3, bias=0), 1)

        # 4. Defend negative truncation toward zero + explicit bias: -17 + (-3750 / 1000) = -20.
        f4 = [0] * n
        w4 = [0] * n
        f4[1], f4[17] = 1000, 750
        w4[1], w4[17] = -3, -1
        self.assertEqual(fpr.score_candidate_i32(f4, w4, bias=-17), -20)

        # 5. Full 23-feature mixed-sign Strike vector -> 353755 / 1000 = 353.
        f5 = [
            1000, 0, 0, 1000, 1375, 400, 500, -333, 1250, 250, 760, 420,
            1000, 650, 600, 1000, 500, 0, 0, 0, 0, 0, 0,
        ]
        w5 = [
            120, -45, 30, -80, 215, -175, -90, 140, 55, -110, 85, -130,
            95, -60, 75, 40, -25, 110, -65, 90, -50, -70, 35,
        ]
        self.assertEqual(fpr.score_candidate_i32(f5, w5, bias=0), 353)

        # 6. Large i64 accumulator preventing i32 overflow: 25 + 4_000_000_000 / 1000 = 4_000_025.
        f6 = [0] * n
        w6 = [0] * n
        f6[2], f6[20] = 1000, 1000
        w6[2], w6[20] = 2_000_000, 2_000_000
        self.assertEqual(fpr.score_candidate_i32(f6, w6, bias=25), 4_000_025)

        # 7. Exact i64 boundary vector (turn-200 Expand with i32::MAX bias and weights):
        # 2_147_483_647 + (2_147_483_647 * 1000 + 2_147_483_647 * 1000) / 1000 = 6_442_450_941.
        f7 = [0] * n
        w7 = [0] * n
        f7[2], f7[22] = 1000, 1000
        w7[2], w7[22] = 2_147_483_647, 2_147_483_647
        self.assertEqual(
            fpr.score_candidate_i32(f7, w7, bias=2_147_483_647), 6_442_450_941
        )

        # 8. Shared intercept winner parity (Continue vs Expand with bias=10, w[2]=-5):
        # Continue scores 10, Expand scores 5 -> Continue wins (matching Rust & train_op_ranker_nn.py).
        w8 = [0] * n
        w8[2] = -5
        f_cont = tuple([0] * n)
        f_exp_list = [0] * n
        f_exp_list[2] = 1000
        f_exp = tuple(f_exp_list)
        self.assertEqual(fpr.score_candidate_i32(f_cont, w8, bias=10), 10)
        self.assertEqual(fpr.score_candidate_i32(f_exp, w8, bias=10), 5)
        win = fpr.OpportunityWindow(
            "bias_parity",
            1,
            20,
            0,
            (
                _make_row(
                    game_id="bias_parity",
                    map_seed=1,
                    turn=20,
                    seat=0,
                    op_kind="continue",
                    target_id=-1,
                    features=f_cont,
                    incumbent_won=0.5,
                    cand_won=0.5,
                ),
                _make_row(
                    game_id="bias_parity",
                    map_seed=1,
                    turn=20,
                    seat=0,
                    op_kind="expand",
                    target_id=-1,
                    features=f_exp,
                    incumbent_won=0.5,
                    cand_won=0.5,
                ),
            ),
        )
        self.assertEqual(fpr.select_candidate_i32(win, w8, bias=10).op_kind, "continue")


if __name__ == "__main__":
    unittest.main()
