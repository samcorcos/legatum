#!/usr/bin/env python3
"""Unit tests for tools/sim/fit_op_ranker.py (Phase 2 G2/G3 pipeline)."""

from __future__ import annotations

import csv
import io
import json
import random
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fit_op_ranker as fpr  # noqa: E402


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
    disc_delta_win: float | None = None,
    conf_delta_win: float | None = None,
    salts: int = 2,
) -> fpr.CandidateRow:
    delta = cand_won - incumbent_won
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
        disc_delta_win=delta if disc_delta_win is None else disc_delta_win,
        conf_delta_win=conf_delta_win,
        t20_captured=0.0,
        t20_retained=0.0,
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
        "t20_captured",
        "t20_retained",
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
                        f"{c.disc_delta_win:.6f}",
                        "" if c.conf_delta_win is None else f"{c.conf_delta_win:.6f}",
                        f"{c.t20_captured:.6f}",
                        f"{c.t20_retained:.6f}",
                    ]
                )


def _write_jsonl(path: Path, feature_names: list[str], windows: list[fpr.OpportunityWindow]) -> None:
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
                    "t20_captured": c.t20_captured,
                    "t20_retained": c.t20_retained,
                }
                for name, val in zip(feature_names, c.features):
                    obj[name] = val
                fh.write(json.dumps(obj) + "\n")


class TestFitOpRanker(unittest.TestCase):
    def test_grouped_folds_strictly_leak_free(self) -> None:
        windows: list[fpr.OpportunityWindow] = []
        for g in range(6):
            for seat in (0, 1):
                for turn in (20, 40, 60):
                    r0 = _make_row(
                        game_id=f"g{g}",
                        map_seed=1000 + g,
                        turn=turn,
                        seat=seat,
                        op_kind="continue",
                        target_id=-1,
                        features=(0, 0),
                        incumbent_won=0.2,
                        cand_won=0.2,
                    )
                    r1 = _make_row(
                        game_id=f"g{g}",
                        map_seed=1000 + g,
                        turn=turn,
                        seat=seat,
                        op_kind="strike",
                        target_id=1,
                        features=(1000, 500),
                        incumbent_won=0.2,
                        cand_won=0.4,
                    )
                    windows.append(
                        fpr.OpportunityWindow(f"g{g}", 1000 + g, turn, seat, (r0, r1))
                    )

        # Verify strict (game_id, map_seed, seat) grouping: all 3 turns of a seat stay in one fold.
        folds_gs = fpr.make_grouped_folds(windows, n_folds=5, group_by="game_seat")
        self.assertEqual(len(folds_gs), 5)
        seen_val = 0
        for tr, va in folds_gs:
            tr_keys = {w.game_seat_group for w in tr}
            va_keys = {w.game_seat_group for w in va}
            self.assertTrue(tr_keys.isdisjoint(va_keys))
            seen_val += len(va)
        self.assertEqual(seen_val, len(windows))

        # Verify coarser (game_id, map_seed) grouping: both seats of a game stay in one fold.
        folds_g = fpr.make_grouped_folds(windows, n_folds=3, group_by="game")
        self.assertEqual(len(folds_g), 3)
        for tr, va in folds_g:
            tr_games = {w.game_group for w in tr}
            va_games = {w.game_group for w in va}
            self.assertTrue(tr_games.isdisjoint(va_games))

    def test_g2_independent_confirmation_avoids_winners_curse(self) -> None:
        # 10 games: 4 have a TRUE confirmed >= +10 pp Strike opportunity,
        # 6 have noisy discovery wins that DO NOT confirm on independent confirmation salts.
        windows: list[fpr.OpportunityWindow] = []
        for g in range(10):
            is_true = g < 4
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
            )
            r_strike = _make_row(
                game_id=f"g{g}",
                map_seed=100 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=7,
                features=(1000, 1000),
                incumbent_won=0.20,
                cand_won=0.45 if is_true else 0.35,
                disc_delta_win=0.25 if is_true else 0.30,
                conf_delta_win=0.25 if is_true else 0.00,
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
            )
            windows.append(
                fpr.OpportunityWindow(
                    f"g{g}", 100 + g, 40, 0, (r_cont, r_defend, r_strike)
                )
            )

        g2_all = fpr.compute_g2_opportunity_ceiling(windows, threshold=0.10, n_boot=500)
        self.assertTrue(g2_all["has_split_salt_confirmation"])
        # Naive oracle sees 10/10 (100%), while split-salt confirmation catches the false positives -> 4/10 (40%).
        self.assertAlmostEqual(g2_all["naive_hit_rate"].estimate, 1.0, places=6)
        self.assertAlmostEqual(g2_all["confirmed_hit_rate"].estimate, 0.40, places=6)
        self.assertTrue(g2_all["g2_go_met"])
        self.assertAlmostEqual(g2_all["confirmed_lift"].estimate, 0.10, places=6)
        # Cluster CI must bracket estimate cleanly within [0, 1].
        ci = g2_all["confirmed_hit_rate"]
        self.assertLessEqual(ci.ci_low, ci.estimate)
        self.assertGreaterEqual(ci.ci_high, ci.estimate)
        self.assertGreaterEqual(ci.ci_low, 0.0)
        self.assertLessEqual(ci.ci_high, 1.0)

        # Defense subset has 0% hits.
        g2_def = fpr.compute_g2_opportunity_ceiling(
            windows, threshold=0.10, op_kind_filter="defend", n_boot=200
        )
        self.assertAlmostEqual(g2_def["confirmed_hit_rate"].estimate, 0.0, places=6)

    def test_linear_ranker_recovers_separable_ground_truth_low_regret(self) -> None:
        # Synthetic ground truth:
        #   true_delta = 0.30 * (force_ratio - 1.0) - 0.25 * walls + 0.15 * vp_value
        # (Continue has all zero features and delta = 0.0.)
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
                        )
                    )
                windows.append(
                    fpr.OpportunityWindow(f"lin_{g}", 5000 + g, turn, seat, tuple(cands))
                )

        report = fpr.analyze_dataset(
            feature_names, windows, n_folds=5, group_by="game", l2=1.0, n_boot=300
        )
        cv = report["cv"]
        # Held-out pairwise accuracy on linearly separable data should be very high (> 92%).
        self.assertGreater(cv["pairwise_accuracy"], 0.92)
        # Held-out expected WR lift should be strongly positive (> +15 pp).
        self.assertGreater(cv["held_out_wr_lift"].estimate, 0.15)
        # Remaining held-out regret should be tiny (< 2 pp), so neural challenger is NOT warranted.
        self.assertLess(cv["held_out_oracle_regret"].estimate, 0.02)
        self.assertFalse(report["neural_challenger_warranted"])

        # Sign check on learned quantized i32 weights: force_ratio > 0, walls < 0, vp > 0.
        w_i32 = report["full_fit"]["weights_i32"]
        self.assertGreater(w_i32[1], 0)
        self.assertLess(w_i32[2], 0)
        self.assertGreater(w_i32[3], 0)

    def test_nonlinear_xor_triggers_high_regret_neural_signal(self) -> None:
        # Pure XOR interaction cannot be captured by an additive linear ranker:
        # delta_win = +0.40 when (x1 XOR x2), else -0.20.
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
                    )
                )
            windows.append(fpr.OpportunityWindow(f"xor_{g}", 7000 + g, 40, 0, tuple(cands)))

        report = fpr.analyze_dataset(
            feature_names, windows, n_folds=4, group_by="game", l2=1.0, n_boot=200
        )
        # Confirmed oracle lift is +40 pp, linear ranker cannot separate XOR -> high regret -> neural warranted!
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
            self.assertEqual(saved["n_games"], 4)

    def test_single_salt_mode_and_i32_truncation_toward_zero(self) -> None:
        # Verify exact Rust integer truncation toward zero `(w * f) / 1000`.
        # (-1500 * 500) / 1000 = -750; (-1 * 999) / 1000 = 0 (NOT -1 as in Python //).
        self.assertEqual(fpr.score_candidate_i32((999,), (-1,)), 0)
        self.assertEqual(fpr.score_candidate_i32((500,), (-1500,)), -750)
        self.assertEqual(fpr.score_candidate_i32((-999,), (1,)), 0)

        # Single-salt dataset (conf_delta_win=None): split-salt confirmation is False,
        # but OOF ranker confirmation and oracle metrics still run cleanly.
        feature_names = ["f_op_is_strike", "f_force_ratio"]
        windows: list[fpr.OpportunityWindow] = []
        for g in range(6):
            r0 = _make_row(
                game_id=f"s1_{g}",
                map_seed=300 + g,
                turn=40,
                seat=0,
                op_kind="continue",
                target_id=-1,
                features=(0, 800),
                incumbent_won=0.0,
                cand_won=0.0,
                disc_delta_win=0.0,
                conf_delta_win=None,
                salts=1,
            )
            r1 = _make_row(
                game_id=f"s1_{g}",
                map_seed=300 + g,
                turn=40,
                seat=0,
                op_kind="strike",
                target_id=5,
                features=(1000, 1800 if g < 4 else 500),
                incumbent_won=0.0,
                cand_won=1.0 if g < 4 else 0.0,
                disc_delta_win=1.0 if g < 4 else 0.0,
                conf_delta_win=None,
                salts=1,
            )
            windows.append(fpr.OpportunityWindow(f"s1_{g}", 300 + g, 40, 0, (r0, r1)))

        report = fpr.analyze_dataset(
            feature_names, windows, n_folds=3, group_by="game_seat", l2=1.0, n_boot=200
        )
        self.assertFalse(report["g2"]["all"]["has_split_salt_confirmation"])
        self.assertIsNone(report["g2"]["all"]["g2_go_met"])
        self.assertIsNone(report["remaining_confirmed_regret"])
        self.assertAlmostEqual(
            report["g2"]["all"]["naive_hit_rate"].estimate, 4.0 / 6.0, places=6
        )


if __name__ == "__main__":
    unittest.main()
