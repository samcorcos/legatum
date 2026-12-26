"""Unit tests for tools/sim/train_op_ranker_nn.py.

  python3 -m unittest tools/sim/test_train_op_ranker_nn.py -v
"""

from __future__ import annotations

import csv
import importlib.util
import io
import json
import os
import tempfile
import unittest
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location(
    "train_op_ranker_nn", os.path.join(HERE, "train_op_ranker_nn.py")
)
assert SPEC is not None and SPEC.loader is not None
mod = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(mod)


class RustIntegerArithmeticTests(unittest.TestCase):
    def test_rust_div_i64_truncates_toward_zero(self):
        # Negative values must truncate toward 0 (unlike Python's floor division //).
        self.assertEqual(mod.rust_div_i64(-1023, 1024), 0)
        self.assertEqual(mod.rust_div_i64(-1024, 1024), -1)
        self.assertEqual(mod.rust_div_i64(-2047, 1024), -1)
        self.assertEqual(mod.rust_div_i64(-2048, 1024), -2)
        self.assertEqual(mod.rust_div_i64(1023, 1024), 0)
        self.assertEqual(mod.rust_div_i64(1024, 1024), 1)
        self.assertEqual(mod.rust_div_i64(0, 1024), 0)

    def test_rust_div_i64_rejects_non_positive_divisor_and_overflow(self):
        with self.assertRaises(ValueError):
            mod.rust_div_i64(10, 0)
        with self.assertRaises(ValueError):
            mod.rust_div_i64(10, -5)
        with self.assertRaises(OverflowError):
            mod.rust_div_i64(1 << 63, 1024)


class SchemaAndSplitTests(unittest.TestCase):
    def test_load_csv_exact_schema_and_rejects_fog_unsafe_columns(self):
        with tempfile.TemporaryDirectory() as tmp:
            good_csv = os.path.join(tmp, "good.csv")
            with open(good_csv, "w", newline="", encoding="utf-8") as fh:
                w = csv.writer(fh)
                w.writerow(["game_id", "position_id", "op_kind", "army_ratio", "target_walled", "delta_win"])
                for g in range(6):
                    for op, ar, dw in [("strike", 400, 0.08), ("defend", -200, -0.02), ("continue", 0, 0.0)]:
                        w.writerow([f"g{g}", "t40", op, ar, 0, dw])

            ds = mod.load_counterfactual_csv([good_csv])
            self.assertEqual(ds.feature_names, ("army_ratio", "target_walled"))
            self.assertEqual(ds.op_kinds, ("strike", "defend", "continue"))
            self.assertEqual(len(ds.rows), 18)

            # Fog-unsafe feature column must be rejected hard.
            bad_csv = os.path.join(tmp, "bad.csv")
            with open(bad_csv, "w", newline="", encoding="utf-8") as fh:
                w = csv.writer(fh)
                w.writerow(["game_id", "position_id", "op_kind", "hidden_enemy_gold", "delta_win"])
                w.writerow(["g0", "t10", "strike", 500, 0.05])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([bad_csv])

    def test_leak_free_game_grouped_splits_and_determinism(self):
        ds = mod.generate_synthetic_dataset(n_games=30, positions_per_game=3, seed=7)
        tr1, va1, te1 = mod.split_dataset_by_group(ds, val_frac=0.2, test_frac=0.2, seed=11)
        tr2, va2, te2 = mod.split_dataset_by_group(ds, val_frac=0.2, test_frac=0.2, seed=11)

        g_tr = {r.game_id for r in tr1.rows}
        g_va = {r.game_id for r in va1.rows}
        g_te = {r.game_id for r in te1.rows}
        self.assertTrue(g_tr.isdisjoint(g_va))
        self.assertTrue(g_tr.isdisjoint(g_te))
        self.assertTrue(g_va.isdisjoint(g_te))
        self.assertEqual(len(g_tr) + len(g_va) + len(g_te), 30)

        # Split must be 100% deterministic across calls.
        self.assertEqual(tr1.groups, tr2.groups)
        self.assertEqual(va1.groups, va2.groups)
        self.assertEqual(te1.groups, te2.groups)

    def test_train_test_csv_overlap_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            p1 = os.path.join(tmp, "train.csv")
            p2 = os.path.join(tmp, "test.csv")
            for path, games in [(p1, ["g0", "g1", "g2"]), (p2, ["g2", "g3"])]:
                with open(path, "w", newline="", encoding="utf-8") as fh:
                    w = csv.writer(fh)
                    w.writerow(["game_id", "position_id", "op_kind", "army_ratio", "delta_win"])
                    for g in games:
                        w.writerow([g, "p0", "strike", 300, 0.05])
                        w.writerow([g, "p0", "continue", 0, 0.0])
            with self.assertRaises(ValueError):
                mod.main(["--train", p1, "--test", p2, "--epochs", "5"])


class QuantizedMonotoneAndDistillationTests(unittest.TestCase):
    def test_monotone_quantized_mlp_bit_exact_and_monotone_in_i64(self):
        ds = mod.generate_synthetic_dataset(n_games=36, positions_per_game=2, seed=19)
        train_ds, val_ds, test_ds = mod.split_dataset_by_group(ds, val_frac=0.2, test_frac=0.2, seed=19)
        mono = mod.parse_monotone_spec("army_ratio:+,target_distance:-", train_ds.feature_names)

        report, neural_export, distilled = mod.run_pipeline(
            train_ds=train_ds,
            val_ds=val_ds,
            test_ds=test_ds,
            hidden=[12, 6],
            monotone_spec=mono,
            backend="stdlib",
            epochs=25,
            seed=19,
            n_boot=50,
        )

        # Bit-for-bit golden & test-row check + tight float-vs-quantized fidelity.
        self.assertEqual(report["verification"]["golden_mismatches"], 0)
        self.assertEqual(report["verification"]["bit_exact_mismatches"], 0)
        self.assertEqual(report["verification"]["bit_exact_test_rows_checked"], len(test_ds.rows))
        self.assertLess(report["verification"]["max_float_vs_quant_err_bps"], 25.0)
        self.assertGreater(len(neural_export["golden"]), 0)
        for g in neural_export["golden"]:
            self.assertEqual(mod.eval_quantized_mlp_single_i64(neural_export, g["x"]), g["score_bps"])
            self.assertEqual(mod.eval_quantized_mlp_rust_sim_i64(neural_export, g["x"]), g["score_bps"])

        # Exact i64 monotonicity verified both structurally and empirically.
        self.assertEqual(report["verification"]["monotone_check"]["violations"], 0)
        self.assertEqual(report["verification"]["monotone_check"]["monotone_features"], 2)

        # Candidate.terms exact additive identity verified on every test row.
        for row in test_ds.rows:
            score_bps, terms = mod.eval_readable_single_i64(distilled, row.op_kind, row.features_i32)
            self.assertEqual(sum(v for _, v in terms), score_bps)
            self.assertEqual(terms[0][0], f"op_bias:{row.op_kind}")

        # Both models should achieve strong positive counterfactual lift over 0-lift continue baseline.
        self.assertGreater(report["models"]["neural_challenger_i32"]["policy_lift_pp"], 5.0)
        self.assertGreater(report["models"]["distilled_readable_i32"]["policy_lift_pp"], 5.0)

    def test_float_features_and_delta_scale_csv_loading(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "float_bps.csv")
            with open(path, "w", newline="", encoding="utf-8") as fh:
                w = csv.writer(fh)
                w.writerow(["game_id", "position_id", "op_kind", "army_ratio", "delta_win"])
                w.writerow(["g0", "p0", "strike", "0.5", "800"])
                w.writerow(["g0", "p0", "continue", "0.0", "0"])
            ds = mod.load_counterfactual_csv([path], float_features=True, delta_scale=10000.0)
            self.assertEqual(ds.rows[0].features_i32, (500,))
            self.assertAlmostEqual(ds.rows[0].delta_win, 0.08)

    def test_rfc_q4_distillation_verdict_logic(self):
        # Case 1: Neural beats best readable by +4.0 pp AND distillation loses 75% (>50%) -> reopen prescreen.
        v_reopen = mod.compute_distillation_verdict(
            direct_metrics={"policy_lift_pp": 5.0},
            neural_metrics={"policy_lift_pp": 10.0},
            distilled_metrics={"policy_lift_pp": 6.0},
            agreement={"top1_agreement_pct": 62.0, "pairwise_agreement_pct": 70.0, "pairwise_diff_r2": 0.45},
            neural_vs_distilled_ci=(4.0, 2.5, 5.5),
            neural_vs_direct_ci=(5.0, 3.2, 6.8),
        )
        self.assertTrue(v_reopen["reopen_2026_12_08_prescreen"])
        self.assertAlmostEqual(v_reopen["distillation_gap_pp"], 4.0)
        self.assertAlmostEqual(v_reopen["distillation_loss_fraction"], 0.8)

        # Case 2: Neural beats direct by +4.0 pp, but distillation retains 75% (gap only +1.0 pp) -> keep readable!
        v_keep = mod.compute_distillation_verdict(
            direct_metrics={"policy_lift_pp": 5.0},
            neural_metrics={"policy_lift_pp": 9.0},
            distilled_metrics={"policy_lift_pp": 8.0},
            agreement={"top1_agreement_pct": 92.0, "pairwise_agreement_pct": 94.0, "pairwise_diff_r2": 0.91},
            neural_vs_distilled_ci=(1.0, -0.2, 2.2),
            neural_vs_direct_ci=(4.0, 2.4, 5.6),
        )
        self.assertFalse(v_keep["reopen_2026_12_08_prescreen"])
        self.assertAlmostEqual(v_keep["distillation_gap_pp"], 1.0)
        self.assertIn("KEEP_READABLE", v_keep["recommendation"])

    def test_smoke_test_cli_and_exports_end_to_end(self):
        with tempfile.TemporaryDirectory() as tmp:
            rep_path = os.path.join(tmp, "report.json")
            nn_path = os.path.join(tmp, "neural.json")
            rd_path = os.path.join(tmp, "readable.json")
            rs_nn = os.path.join(tmp, "op_ranker_nn_weights.rs")
            rs_rd = os.path.join(tmp, "op_ranker_readable_weights.rs")

            buf = io.StringIO()
            with redirect_stdout(buf):
                rc = mod.main(
                    [
                        "--smoke-test",
                        "--epochs",
                        "20",
                        "--out-report",
                        rep_path,
                        "--out-neural",
                        nn_path,
                        "--out-readable",
                        rd_path,
                        "--out-rust-neural",
                        rs_nn,
                        "--out-rust-readable",
                        rs_rd,
                    ]
                )
            self.assertEqual(rc, 0)
            out = buf.getvalue()
            self.assertIn("DISTILLATION & CONSENSUS RFC Q4 REPORT", out)

            with open(rep_path, encoding="utf-8") as fh:
                rep = json.load(fh)
            with open(nn_path, encoding="utf-8") as fh:
                nn_exp = json.load(fh)
            with open(rd_path, encoding="utf-8") as fh:
                rd_exp = json.load(fh)

            self.assertTrue(rep["splits"]["leak_free_verified"])
            self.assertEqual(rep["verification"]["golden_mismatches"], 0)
            self.assertEqual(len(nn_exp["layers"]), 3)
            self.assertEqual(rd_exp["mode"], "distilled_from_neural")

            with open(rs_nn, encoding="utf-8") as fh:
                rs_nn_src = fh.read()
            with open(rs_rd, encoding="utf-8") as fh:
                rs_rd_src = fh.read()
            self.assertIn("pub const TRAINED_RULES_VERSION: u32 = 167;", rs_nn_src)
            self.assertIn("pub const GOLDEN:", rs_nn_src)
            self.assertIn("pub const OP_WEIGHTS:", rs_rd_src)
            self.assertIn("pub const OP_BIAS_BPS:", rs_rd_src)

    @unittest.skipUnless(mod.HAS_TORCH, "PyTorch not installed in this environment")
    def test_torch_backend_parity_and_quantization(self):
        ds = mod.generate_synthetic_dataset(n_games=30, positions_per_game=2, seed=23)
        train_ds, val_ds, test_ds = mod.split_dataset_by_group(ds, val_frac=0.2, test_frac=0.2, seed=23)
        mono = mod.parse_monotone_spec("army_ratio:+", train_ds.feature_names)
        report, neural_export, _ = mod.run_pipeline(
            train_ds=train_ds,
            val_ds=val_ds,
            test_ds=test_ds,
            hidden=[16, 8],
            monotone_spec=mono,
            backend="torch",
            amp="auto",
            epochs=15,
            seed=23,
            n_boot=25,
        )
        self.assertEqual(report["trainer"]["backend"], "torch")
        self.assertEqual(report["verification"]["golden_mismatches"], 0)
        self.assertEqual(report["verification"]["monotone_check"]["violations"], 0)
        self.assertGreater(len(neural_export["golden"]), 0)


if __name__ == "__main__":
    unittest.main()
