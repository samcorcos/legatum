"""Stdlib unittest suite for the Legatum RL Spike 3 BC pipeline (SCHEMA_VERSION = 3)."""

from __future__ import annotations

import ast
import contextlib
import io
import json
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

_THIS_DIR = Path(__file__).resolve().parent
if str(_THIS_DIR) not in sys.path:
    sys.path.insert(0, str(_THIS_DIR))

import model  # noqa: E402
import train_bc  # noqa: E402


class TestColabNotebook(unittest.TestCase):
    """Validate tools/rl/Legatum_BC_Colab.ipynb structure, rollout integration, and syntax."""

    def setUp(self) -> None:
        self.nb_path = _THIS_DIR / "Legatum_BC_Colab.ipynb"
        self.nb = json.loads(self.nb_path.read_text(encoding="utf-8"))

    def test_nbformat_v4_and_metadata(self) -> None:
        self.assertEqual(self.nb.get("nbformat"), 4)
        self.assertGreaterEqual(self.nb.get("nbformat_minor", 0), 0)
        self.assertIn("cells", self.nb)
        self.assertGreaterEqual(len(self.nb["cells"]), 6)
        self.assertIn("kernelspec", self.nb.get("metadata", {}))

    def test_expected_workflow_and_live_rollout_present(self) -> None:
        all_source = "\n".join("".join(cell.get("source", [])) for cell in self.nb["cells"])
        for needle in (
            "nvidia-smi",
            "samcorcos/legatum",
            'os.path.exists("crates/rl/Cargo.toml")',
            "cargo build --release -p legatum-rl",
            "liblegatum_rl.so",
            "bench_vec_env.py",
            "train_bc.py",
            "LegatumPolicyValueNet",
            "--export-int8",
            "LegatumVecEnv(",
            "MAP_HEIGHT",
            "MAP_WIDTH",
            "env.reset(",
            "env.step(",
            "select_masked_flat_actions",
            "assert turn_after > turn_before",
        ):
            self.assertIn(needle, all_source, f"Expected {needle!r} in Colab notebook")
        # Ensure we never unpack env.reset() (which returns None)
        self.assertNotIn("= env.reset(", all_source)

    def _cell_source(self, cell_id: str) -> str:
        return next("".join(c["source"]) for c in self.nb["cells"] if c["metadata"].get("id") == cell_id)

    def _run_hardware_cell(self, cuda: bool) -> mock.Mock:
        torch_stub = mock.MagicMock(__version__="stub")
        torch_stub.cuda.is_available.return_value = cuda
        with mock.patch.dict(sys.modules, {"torch": torch_stub}), mock.patch(
            "subprocess.check_output", return_value="stub GPU"
        ) as smi, contextlib.redirect_stdout(io.StringIO()):
            exec(self._cell_source("cell-1-hardware"), {})
        return smi

    def test_hardware_cell_stops_without_cuda(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "No CUDA GPU"):
            self._run_hardware_cell(cuda=False)
        self._run_hardware_cell(cuda=True).assert_called_once()

    def test_training_and_inference_require_cuda(self) -> None:
        code = "\n".join("".join(c["source"]) for c in self.nb["cells"] if c["cell_type"] == "code")
        self.assertIn('"--device", "cuda"', code)
        self.assertIn('device = torch.device("cuda")', self._cell_source("cell-6-eval"))
        self.assertNotIn('else "cpu"', code)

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


class TestModelActionContract(unittest.TestCase):
    """Validate SCHEMA_VERSION = 3 matches crates/rl/src/{encoder,action}.rs byte-for-byte."""

    def test_exact_action_shape_contract(self) -> None:
        cfg = model.ModelConfig()
        cfg.validate()
        self.assertEqual(cfg.schema_version, 3)
        self.assertEqual((cfg.map_height, cfg.map_width, cfg.spatial_c), (32, 48, 32))
        self.assertEqual((model.MAP_HEIGHT, model.MAP_WIDTH, model.SPATIAL_C), (32, 48, 32))
        self.assertEqual(cfg.global_dim, 194)
        self.assertEqual(cfg.research_actions, 51)
        self.assertEqual((cfg.max_cities, cfg.city_actions), (16, 8))
        self.assertEqual((cfg.max_rivals, cfg.diplo_actions), (7, 4))
        self.assertEqual((cfg.max_units, cfg.unit_actions), (32, 10))
        self.assertEqual(cfg.action_dim, 56)
        self.assertEqual(model.ACTION_DIM, 1 + 16 + 7 + 32)
        self.assertEqual(len(model.CITY_ACTION_NAMES), 8)
        self.assertEqual(len(model.DIPLO_ACTION_NAMES), 4)
        self.assertEqual(len(model.UNIT_ACTION_NAMES), 10)

    def test_spatial_row_major_orientation_sentinels(self) -> None:
        """Verify flat row-major tile indices 31, 32, 48 land at (0,31), (0,32), (1,0)."""
        flat = [0.0] * (model.MAP_HEIGHT * model.MAP_WIDTH * model.SPATIAL_C)
        sentinels = [
            (31, 3, 1.25, 0, 31),  # row 0, col 31
            (32, 7, 2.50, 0, 32),  # row 0, col 32 (would wrap to row 1 if width were 32!)
            (48, 11, 3.75, 1, 0),  # row 1, col 0
        ]
        for tile_idx, ch, val, _, _ in sentinels:
            flat[tile_idx * model.SPATIAL_C + ch] = val

        hwc = model.reshape_flat_spatial_to_hwc(flat)
        self.assertEqual((len(hwc), len(hwc[0]), len(hwc[0][0])), (32, 48, 32))

        chw = model.hwc_to_chw(hwc)
        self.assertEqual((len(chw), len(chw[0]), len(chw[0][0])), (32, 32, 48))

        for _, ch, val, expected_h, expected_w in sentinels:
            self.assertEqual(hwc[expected_h][expected_w][ch], val)
            self.assertEqual(chw[ch][expected_h][expected_w], val)

    def test_pack_flat_actions_layout(self) -> None:
        research = [7, -1]
        economy = [[c % 8 for c in range(16)], [0] * 16]
        diplomacy = [[r % 4 for r in range(7)], [1] * 7]
        tactics = [[u % 10 for u in range(32)], [9] * 32]
        packed = model.pack_flat_actions(research, economy, diplomacy, tactics)
        self.assertEqual(len(packed), 2)
        self.assertEqual(len(packed[0]), 56)
        self.assertEqual(packed[0][0], 7)
        self.assertEqual(packed[0][1:17], economy[0])
        self.assertEqual(packed[0][17:24], diplomacy[0])
        self.assertEqual(packed[0][24:56], tactics[0])
        self.assertEqual(packed[1][0], -1)
        self.assertEqual(packed[1][24:56], [9] * 32)

    def test_invalid_config_rejected(self) -> None:
        with self.assertRaises(ValueError):
            model.ModelConfig(schema_version=1).validate()
        with self.assertRaises(ValueError):
            model.ModelConfig(map_height=48, map_width=32).validate()
        with self.assertRaises(ValueError):
            model.ModelConfig(diplo_actions=5).validate()
        with self.assertRaises(ValueError):
            model.ModelConfig(value_activation="relu").validate()
        with self.assertRaises(ValueError):
            model.ModelConfig(num_res_blocks=0).validate()


class TestGameIdSplit(unittest.TestCase):
    """Validate leak-free game_id grouped train/val splitting."""

    def test_zero_game_id_overlap(self) -> None:
        game_ids = [100 + (i // 5) for i in range(50)]
        train_idx, val_idx = train_bc.split_indices_by_game_id(game_ids, val_split=0.2, seed=42)
        self.assertGreater(len(train_idx), 0)
        self.assertGreater(len(val_idx), 0)
        self.assertEqual(len(train_idx) + len(val_idx), len(game_ids))
        self.assertEqual(set(train_idx) & set(val_idx), set())

        train_games = {game_ids[i] for i in train_idx}
        val_games = {game_ids[i] for i in val_idx}
        self.assertEqual(train_games & val_games, set())
        self.assertEqual(len(train_games) + len(val_games), 10)

    def test_fewer_than_two_games_raises_value_error(self) -> None:
        with self.assertRaises(ValueError):
            train_bc.split_indices_by_game_id([], val_split=0.2, seed=42)
        with self.assertRaises(ValueError):
            train_bc.split_indices_by_game_id([7001], val_split=0.2, seed=42)
        with self.assertRaises(ValueError):
            train_bc.split_indices_by_game_id([7001, 7001, 7001, 7001], val_split=0.2, seed=42)

    def test_invalid_val_split_raises_value_error(self) -> None:
        with self.assertRaises(ValueError):
            train_bc.split_indices_by_game_id([1, 2, 3, 4], val_split=0.0, seed=42)
        with self.assertRaises(ValueError):
            train_bc.split_indices_by_game_id([1, 2, 3, 4], val_split=1.0, seed=42)


class TestShardRoundTripStdlib(unittest.TestCase):
    """Validate `.lbc` v2 binary shard read/write using stdlib struct/zlib only."""

    def _assert_roundtrip(self, compressed: bool) -> None:
        header, shard = train_bc.make_synthetic_shard_stdlib(
            num_samples=4, num_games=2, seed=123, compressed=compressed
        )
        with tempfile.TemporaryDirectory() as tmpdir:
            path = Path(tmpdir) / f"test_{'z' if compressed else 'raw'}.lbc"
            train_bc.write_lbc_shard(path, shard, header)
            self.assertTrue(path.exists())
            self.assertGreater(path.stat().st_size, 16)

            rt_header, rt_shard = train_bc.read_lbc_shard(path, as_numpy=False)
            self.assertEqual(rt_header, header)
            self.assertEqual(len(rt_shard["spatial"]), 4)
            self.assertEqual(len(rt_shard["spatial"][0]), 32)
            self.assertEqual(len(rt_shard["spatial"][0][0]), 48)
            self.assertEqual(len(rt_shard["spatial"][0][0][0]), 32)
            self.assertEqual(len(rt_shard["global_obs"][0]), 194)
            self.assertEqual(len(rt_shard["mask_research"][0]), 51)
            self.assertEqual((len(rt_shard["mask_economy"][0]), len(rt_shard["mask_economy"][0][0])), (16, 8))
            self.assertEqual((len(rt_shard["mask_diplomacy"][0]), len(rt_shard["mask_diplomacy"][0][0])), (7, 4))
            self.assertEqual((len(rt_shard["mask_tactics"][0]), len(rt_shard["mask_tactics"][0][0])), (32, 10))
            self.assertEqual(rt_shard["mask_research"], shard["mask_research"])
            self.assertEqual(rt_shard["mask_economy"], shard["mask_economy"])
            self.assertEqual(rt_shard["mask_diplomacy"], shard["mask_diplomacy"])
            self.assertEqual(rt_shard["mask_tactics"], shard["mask_tactics"])
            self.assertEqual(rt_shard["target_research"], shard["target_research"])
            self.assertEqual(rt_shard["target_economy"], shard["target_economy"])
            self.assertEqual(rt_shard["target_diplomacy"], shard["target_diplomacy"])
            self.assertEqual(rt_shard["target_tactics"], shard["target_tactics"])
            self.assertEqual(rt_shard["game_id"], shard["game_id"])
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
            bad.write_bytes(b"LBC10000")
            with self.assertRaises(ValueError):
                train_bc.read_lbc_shard(bad, as_numpy=False)

    def test_cli_write_smoke_shard(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            out_path = Path(tmpdir) / "cli_smoke.lbc"
            rc = train_bc.main(["--write-smoke-shard", str(out_path), "--smoke-samples", "4"])
            self.assertEqual(rc, 0)
            hdr, data = train_bc.read_lbc_shard(out_path, as_numpy=False)
            self.assertEqual(hdr.num_samples, 4)
            self.assertEqual((hdr.map_height, hdr.map_width), (32, 48))
            self.assertEqual(len(set(data["game_id"])), 4)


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
        # Draw/unfinished labels (0.5) must be excluded from binary ROC-AUC
        self.assertAlmostEqual(
            train_bc.compute_roc_auc([0.1, 0.9, 0.2, 0.8], [0.0, 1.0, 0.5, 0.5]), 1.0
        )
        self.assertIsNone(train_bc.compute_roc_auc([0.2, 0.8], [0.5, 0.5]))

    def test_preallocated_lbc_shard_loading(self) -> None:
        if not train_bc.NUMPY_AVAILABLE:
            self.skipTest("NumPy is not installed; skipping multi-shard loader test.")
        import numpy as np

        with tempfile.TemporaryDirectory() as tmpdir:
            p1 = Path(tmpdir) / "s0.lbc"
            p2 = Path(tmpdir) / "s1.lbc"
            h1, d1 = train_bc.make_synthetic_shard_stdlib(num_samples=4, num_games=2, seed=1)
            h2, d2 = train_bc.make_synthetic_shard_stdlib(num_samples=6, num_games=3, seed=2)
            train_bc.write_lbc_shard(p1, d1, h1)
            train_bc.write_lbc_shard(p2, d2, h2)

            hdr, merged = train_bc.load_shard_files([p1, p2], spatial_fp16=False)
            self.assertEqual(hdr.num_samples, 10)
            self.assertEqual(merged["spatial"].dtype, np.float32)
            self.assertEqual(merged["spatial"].shape[0], 10)

            hdr16, merged16 = train_bc.load_shard_files([p1, p2], spatial_fp16=True)
            self.assertEqual(hdr16.num_samples, 10)
            self.assertEqual(merged16["spatial"].dtype, np.float16)
            self.assertTrue(
                np.allclose(merged["spatial"], merged16["spatial"].astype(np.float32), atol=1e-2)
            )


@unittest.skipUnless(
    model.TORCH_AVAILABLE,
    "PyTorch is not installed in this environment; skipping torch forward/backward/training tests.",
)
class TestPyTorchPipeline(unittest.TestCase):
    """Full PyTorch forward, masked loss, flat packing, backward, INT8 export, and smoke training."""

    def test_param_budget_and_forward_shapes(self) -> None:
        import torch

        net = model.LegatumPolicyValueNet()
        n_params = net.count_parameters()
        self.assertGreaterEqual(n_params, 400_000)
        self.assertLessEqual(n_params, 800_000)

        spatial = torch.zeros(2, 32, 48, 32)
        # Verify row-major tile sentinels survive NHWC -> NCHW permute
        flat = torch.zeros(32 * 48 * 32)
        flat[31 * 32 + 3] = 1.25
        flat[32 * 32 + 7] = 2.50
        flat[48 * 32 + 11] = 3.75
        spatial[0] = flat.view(32, 48, 32)
        conv_in = spatial.permute(0, 3, 1, 2)
        self.assertEqual(tuple(conv_in.shape), (2, 32, 32, 48))
        self.assertAlmostEqual(float(conv_in[0, 3, 0, 31]), 1.25)
        self.assertAlmostEqual(float(conv_in[0, 7, 0, 32]), 2.50)
        self.assertAlmostEqual(float(conv_in[0, 11, 1, 0]), 3.75)

        global_obs = torch.randn(2, 194)
        out = net(spatial, global_obs)
        self.assertEqual(tuple(out["research"].shape), (2, 51))
        self.assertEqual(tuple(out["economy"].shape), (2, 16, 8))
        self.assertEqual(tuple(out["diplomacy"].shape), (2, 7, 4))
        self.assertEqual(tuple(out["tactics"].shape), (2, 32, 10))
        self.assertEqual(tuple(out["value"].shape), (2,))
        self.assertTrue(bool(((out["value"] >= 0.0) & (out["value"] <= 1.0)).all()))

        flat_act = model.select_masked_flat_actions(
            out,
            torch.ones(2, 51, dtype=torch.bool),
            torch.ones(2, 16, 8, dtype=torch.bool),
            torch.ones(2, 7, 4, dtype=torch.bool),
            torch.ones(2, 32, 10, dtype=torch.bool),
        )
        self.assertEqual(tuple(flat_act.shape), (2, 56))
        self.assertEqual(flat_act.dtype, torch.int32)

    def test_entity_aligned_spatial_gather_forward_and_export(self) -> None:
        import torch

        cfg = model.ModelConfig(entity_aligned=True)
        net = model.LegatumPolicyValueNet(cfg)
        spatial = torch.randn(2, 32, 48, 32)
        global_obs = torch.randn(2, 194)
        city_tiles = torch.full((2, 16), -1, dtype=torch.int32)
        city_tiles[0, 0] = 0
        city_tiles[0, 1] = 48 * 5 + 7
        unit_tiles = torch.full((2, 32), -1, dtype=torch.int32)
        unit_tiles[:, 0] = 48 * 2 + 3

        out = net(spatial, global_obs, city_tiles=city_tiles, unit_tiles=unit_tiles)
        self.assertEqual(tuple(out["economy"].shape), (2, 16, 8))
        self.assertEqual(tuple(out["tactics"].shape), (2, 32, 10))
        self.assertEqual(tuple(out["value"].shape), (2,))
        with tempfile.TemporaryDirectory() as tmpdir:
            info = model.export_quantized_weights(net, Path(tmpdir) / "ea.lqw")
            self.assertLess(info["quantized_bytes"], 3_000_000)

    def test_masked_cross_entropy_and_backward(self) -> None:
        import torch

        net = model.LegatumPolicyValueNet()
        spatial = torch.randn(3, 32, 48, 32)
        global_obs = torch.randn(3, 194)
        out = net(spatial, global_obs)

        mask_res = torch.zeros(3, 51, dtype=torch.bool)
        mask_res[0, [1, 2]] = True
        mask_res[1, [5, 6]] = True
        target_res = torch.tensor([1, 5, -1], dtype=torch.long)

        mask_eco = torch.zeros(3, 16, 8, dtype=torch.bool)
        mask_eco[:, :2, [0, 3]] = True
        target_eco = torch.full((3, 16), -1, dtype=torch.long)
        target_eco[:, :2] = 3

        mask_dip = torch.zeros(3, 7, 4, dtype=torch.bool)
        mask_dip[:, :, [0, 2]] = True
        target_dip = torch.zeros(3, 7, dtype=torch.long)
        target_dip[:, -1] = -1

        mask_tac = torch.zeros(3, 32, 10, dtype=torch.bool)
        mask_tac[:, :4, [0, 7]] = True
        target_tac = torch.full((3, 32), -1, dtype=torch.long)
        target_tac[:, :4] = 7

        loss = (
            model.masked_cross_entropy(out["research"], target_res, mask_res)
            + model.masked_cross_entropy(out["economy"], target_eco, mask_eco)
            + model.masked_cross_entropy(out["diplomacy"], target_dip, mask_dip)
            + model.masked_cross_entropy(out["tactics"], target_tac, mask_tac)
            + out["value_logit"].pow(2).mean()
        )
        self.assertTrue(torch.isfinite(loss))
        loss.backward()
        grad_norms = [p.grad.norm().item() for p in net.parameters() if p.grad is not None]
        self.assertGreater(len(grad_norms), 0)
        self.assertTrue(all(g == g for g in grad_norms))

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
            self.assertEqual(manifest["format"], "LQW2")
            self.assertEqual(manifest["schema_version"], 3)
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
            self.assertGreaterEqual(summary["train_games"], 1)
            self.assertGreaterEqual(summary["val_games"], 1)
            self.assertTrue((Path(tmpdir) / "best.pt").exists())
            self.assertTrue((Path(tmpdir) / "policy_value_int8.lqw").exists())

    def test_export_int8_rejects_stale_best_when_no_improvement_in_run(self) -> None:
        if not train_bc.NUMPY_AVAILABLE:
            self.skipTest("NumPy is not installed; skipping stale best.pt regression test.")
        with tempfile.TemporaryDirectory() as tmpdir:
            stale_best = Path(tmpdir) / "best.pt"
            stale_best.write_bytes(b"stale-checkpoint-from-previous-run")
            args = train_bc.build_arg_parser().parse_args(
                [
                    "--smoke-test",
                    "--smoke-samples",
                    "32",
                    "--epochs",
                    "0",
                    "--batch-size",
                    "16",
                    "--out-dir",
                    tmpdir,
                    "--export-int8",
                ]
            )
            with self.assertRaises(RuntimeError):
                train_bc.train(args)
            self.assertFalse((Path(tmpdir) / "policy_value_int8.lqw").exists())


if __name__ == "__main__":
    unittest.main()
