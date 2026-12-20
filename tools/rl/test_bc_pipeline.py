"""Stdlib unittest suite for the Legatum RL Spike 3 BC pipeline."""

from __future__ import annotations

import ast
import json
import struct
import sys
import tempfile
import unittest
from pathlib import Path

_THIS_DIR = Path(__file__).resolve().parent
if str(_THIS_DIR) not in sys.path:
    sys.path.insert(0, str(_THIS_DIR))

import model  # noqa: E402
import train_bc  # noqa: E402


class TestColabNotebook(unittest.TestCase):
    """Validate tools/rl/Legatum_BC_Colab.ipynb structure and code syntax."""

    def setUp(self) -> None:
        self.nb_path = _THIS_DIR / "Legatum_BC_Colab.ipynb"
        self.nb = json.loads(self.nb_path.read_text(encoding="utf-8"))

    def test_nbformat_v4_and_metadata(self) -> None:
        self.assertEqual(self.nb.get("nbformat"), 4)
        self.assertGreaterEqual(self.nb.get("nbformat_minor", 0), 0)
        self.assertIn("cells", self.nb)
        self.assertGreaterEqual(len(self.nb["cells"]), 6)
        self.assertIn("kernelspec", self.nb.get("metadata", {}))

    def test_expected_workflow_steps_present(self) -> None:
        all_source = "\n".join("".join(cell.get("source", [])) for cell in self.nb["cells"])
        for needle in (
            "nvidia-smi",
            "samcorcos/legatum",
            "cargo build --release -p legatum-rl",
            "liblegatum_rl.so",
            "bench_vec_env.py",
            "train_bc.py",
            "LegatumPolicyValueNet",
            "--export-int8",
        ):
            self.assertIn(needle, all_source, f"Expected {needle!r} in Colab notebook")

    def test_code_cells_are_valid_python(self) -> None:
        code_cells = [c for c in self.nb["cells"] if c.get("cell_type") == "code"]
        self.assertGreaterEqual(len(code_cells), 6)
        for idx, cell in enumerate(code_cells):
            lines = [
                line
                for line in cell.get("source", [])
                if not line.lstrip().startswith(("!", "%"))
            ]
            src = "".join(lines)
            try:
                ast.parse(src)
            except SyntaxError as exc:
                self.fail(f"Code cell {idx} failed AST parse: {exc}")


class TestModelSchemaConstants(unittest.TestCase):
    """Validate locked Spike 2 / Spike 3 tensor shapes and config validation."""

    def test_locked_schema(self) -> None:
        cfg = model.ModelConfig()
        cfg.validate()
        self.assertEqual((cfg.spatial_h, cfg.spatial_w, cfg.spatial_c), (48, 32, 32))
        self.assertEqual(cfg.global_dim, 192)
        self.assertEqual(cfg.num_techs, 50)
        self.assertEqual(cfg.num_economy_actions, 80)
        self.assertEqual((cfg.num_rivals, cfg.num_diplomacy_actions), (7, 5))
        self.assertEqual(model.DIPLOMACY_ACTIONS, ("noop", "war", "peace", "alliance", "accept"))
        self.assertEqual(cfg.tactics_out_dim, 16)

        spatial_cfg = model.ModelConfig(tactics_mode="spatial")
        spatial_cfg.validate()
        self.assertEqual(spatial_cfg.tactics_out_dim, 48 * 32)

    def test_invalid_config_rejected(self) -> None:
        with self.assertRaises(ValueError):
            model.ModelConfig(tactics_mode="invalid").validate()
        with self.assertRaises(ValueError):
            model.ModelConfig(value_activation="relu").validate()
        with self.assertRaises(ValueError):
            model.ModelConfig(num_res_blocks=0).validate()


class TestShardRoundTripStdlib(unittest.TestCase):
    """Validate `.lbc` binary shard read/write using stdlib struct/zlib only."""

    def _assert_roundtrip(self, compressed: bool) -> None:
        header, shard = train_bc.make_synthetic_shard_stdlib(
            num_samples=4, seed=123, compressed=compressed
        )
        with tempfile.TemporaryDirectory() as tmpdir:
            path = Path(tmpdir) / f"test_{'z' if compressed else 'raw'}.lbc"
            train_bc.write_lbc_shard(path, shard, header)
            self.assertTrue(path.exists())
            self.assertGreater(path.stat().st_size, 16)

            rt_header, rt_shard = train_bc.read_lbc_shard(path, as_numpy=False)
            self.assertEqual(rt_header, header)
            self.assertEqual(len(rt_shard["spatial"]), 4)
            self.assertEqual(len(rt_shard["spatial"][0]), 48)
            self.assertEqual(len(rt_shard["spatial"][0][0]), 32)
            self.assertEqual(len(rt_shard["spatial"][0][0][0]), 32)
            self.assertEqual(len(rt_shard["global_obs"][0]), 192)
            self.assertEqual(rt_shard["mask_research"], shard["mask_research"])
            self.assertEqual(rt_shard["mask_economy"], shard["mask_economy"])
            self.assertEqual(rt_shard["mask_diplomacy"], shard["mask_diplomacy"])
            self.assertEqual(rt_shard["mask_tactics"], shard["mask_tactics"])
            self.assertEqual(rt_shard["target_research"], shard["target_research"])
            self.assertEqual(rt_shard["target_economy"], shard["target_economy"])
            self.assertEqual(rt_shard["target_diplomacy"], shard["target_diplomacy"])
            self.assertEqual(rt_shard["target_tactics"], shard["target_tactics"])
            # Float32 round-trip check
            for a, b in zip(rt_shard["win_label"], shard["win_label"]):
                self.assertAlmostEqual(a, b, places=6)
            for a, b in zip(rt_shard["global_obs"][0][:10], shard["global_obs"][0][:10]):
                self.assertAlmostEqual(a, b, places=5)

    def test_compressed_roundtrip(self) -> None:
        self._assert_roundtrip(compressed=True)

    def test_uncompressed_roundtrip(self) -> None:
        self._assert_roundtrip(compressed=False)

    def test_corrupt_magic_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            bad = Path(tmpdir) / "bad.lbc"
            bad.write_bytes(b"NOPE0000")
            with self.assertRaises(ValueError):
                train_bc.read_lbc_shard(bad, as_numpy=False)

    def test_cli_write_smoke_shard(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            out_path = Path(tmpdir) / "cli_smoke.lbc"
            rc = train_bc.main(["--write-smoke-shard", str(out_path), "--smoke-samples", "4"])
            self.assertEqual(rc, 0)
            hdr, _ = train_bc.read_lbc_shard(out_path, as_numpy=False)
            self.assertEqual(hdr.num_samples, 4)


class TestMetricsStdlib(unittest.TestCase):
    """Validate pure-Python Brier score and ROC-AUC helpers."""

    def test_brier_score(self) -> None:
        self.assertAlmostEqual(train_bc.compute_brier_score([1.0, 0.0], [1.0, 0.0]), 0.0)
        self.assertAlmostEqual(train_bc.compute_brier_score([0.5, 0.5], [1.0, 0.0]), 0.25)

    def test_roc_auc(self) -> None:
        self.assertAlmostEqual(
            train_bc.compute_roc_auc([0.1, 0.2, 0.8, 0.9], [0.0, 0.0, 1.0, 1.0]), 1.0
        )
        self.assertAlmostEqual(
            train_bc.compute_roc_auc([0.9, 0.8, 0.2, 0.1], [0.0, 0.0, 1.0, 1.0]), 0.0
        )
        self.assertAlmostEqual(
            train_bc.compute_roc_auc([0.5, 0.5, 0.5, 0.5], [0.0, 0.0, 1.0, 1.0]), 0.5
        )
        self.assertIsNone(train_bc.compute_roc_auc([0.2, 0.8], [1.0, 1.0]))


@unittest.skipUnless(
    model.TORCH_AVAILABLE,
    "PyTorch is not installed in this environment; skipping torch forward/backward/training tests.",
)
class TestPyTorchPipeline(unittest.TestCase):
    """Full PyTorch forward, masked loss, backward, INT8 export, and smoke training."""

    def test_param_budget_and_forward_shapes(self) -> None:
        import torch

        net = model.LegatumPolicyValueNet()
        n_params = net.count_parameters()
        self.assertGreaterEqual(n_params, 400_000)
        self.assertLessEqual(n_params, 800_000)

        spatial = torch.randn(2, 48, 32, 32)
        global_obs = torch.randn(2, 192)
        out = net(spatial, global_obs)
        self.assertEqual(tuple(out["research"].shape), (2, 50))
        self.assertEqual(tuple(out["economy"].shape), (2, 80))
        self.assertEqual(tuple(out["diplomacy"].shape), (2, 7, 5))
        self.assertEqual(tuple(out["tactics"].shape), (2, 16))
        self.assertEqual(tuple(out["value"].shape), (2,))
        self.assertTrue(bool(((out["value"] >= 0.0) & (out["value"] <= 1.0)).all()))

    def test_spatial_tactics_head(self) -> None:
        import torch

        net = model.LegatumPolicyValueNet(model.ModelConfig(tactics_mode="spatial"))
        out = net(torch.randn(2, 48, 32, 32), torch.randn(2, 192))
        self.assertEqual(tuple(out["tactics"].shape), (2, 48 * 32))

    def test_masked_cross_entropy_and_backward(self) -> None:
        import torch

        net = model.LegatumPolicyValueNet()
        spatial = torch.randn(3, 48, 32, 32)
        global_obs = torch.randn(3, 192)
        out = net(spatial, global_obs)

        mask_res = torch.zeros(3, 50, dtype=torch.bool)
        mask_res[0, [1, 2]] = True
        mask_res[1, [5, 6]] = True
        # Row 2 has all-False mask and target -1 -> must not produce NaN
        target_res = torch.tensor([1, 5, -1], dtype=torch.long)

        loss_res = model.masked_cross_entropy(out["research"], target_res, mask_res)
        self.assertTrue(torch.isfinite(loss_res))

        # Verify diplomacy 3D masked cross-entropy
        mask_dip = torch.zeros(3, 7, 5, dtype=torch.bool)
        mask_dip[:, :, 0] = True
        mask_dip[:, :, 2] = True
        target_dip = torch.zeros(3, 7, dtype=torch.long)
        target_dip[:, -1] = -1
        loss_dip = model.masked_cross_entropy(out["diplomacy"], target_dip, mask_dip)
        self.assertTrue(torch.isfinite(loss_dip))

        total = loss_res + loss_dip + out["value_logit"].pow(2).mean()
        total.backward()
        grad_norms = [p.grad.norm().item() for p in net.parameters() if p.grad is not None]
        self.assertGreater(len(grad_norms), 0)
        self.assertTrue(all(g == g for g in grad_norms))  # no NaNs

    def test_export_quantized_weights(self) -> None:
        net = model.LegatumPolicyValueNet()
        with tempfile.TemporaryDirectory() as tmpdir:
            out_file = Path(tmpdir) / "weights.lqw"
            info = model.export_quantized_weights(net, out_file)
            self.assertTrue(out_file.exists())
            self.assertLess(info["quantized_bytes"], 3_000_000)
            raw = out_file.read_bytes()
            self.assertEqual(raw[:4], model.QUANTIZED_WEIGHTS_MAGIC)
            manifest_len = struct.unpack("<I", raw[4:8])[0]
            manifest = json.loads(raw[8 : 8 + manifest_len].decode("utf-8"))
            self.assertEqual(manifest["format"], "LQW1")
            self.assertGreater(len(manifest["tensors"]), 10)

    def test_smoke_train_end_to_end(self) -> None:
        if not train_bc.NUMPY_AVAILABLE:
            self.skipTest("NumPy is not installed; skipping smoke-test training.")
        with tempfile.TemporaryDirectory() as tmpdir:
            args = train_bc.build_arg_parser().parse_args(
                [
                    "--smoke-test",
                    "--smoke-samples",
                    "64",
                    "--epochs",
                    "2",
                    "--batch-size",
                    "16",
                    "--out-dir",
                    tmpdir,
                    "--export-int8",
                ]
            )
            summary = train_bc.train(args)
            self.assertEqual(len(summary["history"]), 2)
            self.assertTrue((Path(tmpdir) / "best.pt").exists())
            self.assertTrue((Path(tmpdir) / "policy_value_int8.lqw").exists())


if __name__ == "__main__":
    unittest.main()
