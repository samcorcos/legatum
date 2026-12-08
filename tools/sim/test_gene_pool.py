#!/usr/bin/env python3
"""Unit tests for tools/sim/gene_pool.py and per-faction paired reporting in summarize_matrix.py."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import gene_pool as gp  # noqa: E402
import summarize_matrix as sm  # noqa: E402


class GenePoolTest(unittest.TestCase):
    def test_pilot_manifest_validates_and_emits_2x2_portable_arms(self) -> None:
        manifest = gp.load_manifest()
        arms = gp.build_arm_params(manifest)
        self.assertEqual(len(arms), 4)
        pairs = {(a["faction"], a["gene"]) for a in arms}
        self.assertEqual(
            pairs,
            {
                ("Byzantium", "walls_garrison_value"),
                ("Byzantium", "war_commit_ratio"),
                ("Rome", "walls_garrison_value"),
                ("Rome", "war_commit_ratio"),
            },
        )
        for arm in arms:
            params = arm["ai_params"]
            self.assertEqual(params["schema"], 1)
            self.assertEqual(list(params["faction_overrides"].keys()), [arm["faction"]])
            self.assertEqual(
                params["faction_overrides"][arm["faction"]],
                {arm["gene"]: arm["challenger_value"]},
            )

    def test_emit_arms_cli_writes_schema1_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out_dir = Path(tmp) / "arms"
            rc = gp.main(["emit-arms", "--out-dir", str(out_dir)])
            self.assertEqual(rc, 0)
            files = sorted(out_dir.glob("*.json"))
            self.assertEqual(len(files), 4)
            loaded = json.loads(files[0].read_text(encoding="utf-8"))
            self.assertEqual(loaded["schema"], 1)

    def test_holm_bonferroni_step_down_monotonicity(self) -> None:
        adj = sm.holm_bonferroni_adjust([0.04, 0.01, 0.03])
        # Sorted: 0.01 * 3 = 0.03, 0.03 * 2 = 0.06, 0.04 * 1 = 0.04 -> monotone 0.06
        self.assertAlmostEqual(adj[1], 0.03)
        self.assertAlmostEqual(adj[2], 0.06)
        self.assertAlmostEqual(adj[0], 0.06)
        self.assertEqual(sm.holm_bonferroni_adjust([]), [])

    def test_stage1_and_stage2_decision_and_inconclusive_rules(self) -> None:
        manifest = gp.load_manifest()
        s1 = gp.evaluate_stage1(
            manifest,
            [
                {"arm_id": "a", "faction": "Byzantium", "gene": "walls_garrison_value", "pairs": 240, "gained": 20, "lost": 12, "vp_share_delta_pp": 0.5},
                {"arm_id": "b", "faction": "Rome", "gene": "war_commit_ratio", "pairs": 240, "gained": 10, "lost": 9, "vp_share_delta_pp": 0.1},
                {"arm_id": "c", "faction": "Rome", "gene": "walls_garrison_value", "pairs": 100, "gained": 20, "lost": 5, "vp_share_delta_pp": 1.0},
            ],
        )
        self.assertEqual([r["verdict"] for r in s1], ["ADVANCE", "DROP", "INCOMPLETE"])

        s2 = gp.evaluate_stage2(
            manifest,
            [
                # Strong confirmed winner + held-out checkpoint improvement -> PROMOTE + expand_pool=True
                {
                    "arm_id": "a", "faction": "Byzantium", "gene": "walls_garrison_value",
                    "pairs": 600, "gained": 55, "lost": 25, "vp_share_delta_pp": 1.2,
                    "guards_passed": True, "held_out_checkpoint_improved": True,
                },
                # Hit cap (1200) without resolving MWE/significance -> INCONCLUSIVE
                {
                    "arm_id": "b", "faction": "Rome", "gene": "war_commit_ratio",
                    "pairs": 1200, "gained": 60, "lost": 48, "vp_share_delta_pp": 0.2,
                    "guards_passed": True, "held_out_checkpoint_improved": False,
                },
                # Regression guard failed -> REJECT_REGRESSION
                {
                    "arm_id": "c", "faction": "Rome", "gene": "walls_garrison_value",
                    "pairs": 600, "gained": 50, "lost": 20, "vp_share_delta_pp": 0.8,
                    "guards_passed": False, "held_out_checkpoint_improved": True,
                },
            ],
        )
        self.assertTrue(s2["expand_pool"])
        verdicts = {r["arm_id"]: r["verdict"] for r in s2["finalists"]}
        self.assertEqual(verdicts["a"], "PROMOTE")
        self.assertEqual(verdicts["b"], "INCONCLUSIVE")
        self.assertEqual(verdicts["c"], "REJECT_REGRESSION")

    def test_summarize_matrix_reports_per_faction_flips_and_vp_delta(self) -> None:
        base = {
            1: {
                "seed": 1, "index": 0,
                "players": [
                    {"id": 0, "faction": "Byzantium", "won": False, "vp": 4, "rank": 2, "alive": True},
                    {"id": 1, "faction": "Rome", "won": True, "vp": 6, "rank": 1, "alive": True},
                ],
            }
        }
        cand = {
            1: {
                "seed": 1, "index": 0,
                "players": [
                    {"id": 0, "faction": "Byzantium", "won": True, "vp": 7, "rank": 1, "alive": True},
                    {"id": 1, "faction": "Rome", "won": False, "vp": 3, "rank": 2, "alive": True},
                ],
            }
        }
        md = sm.summarize(base, cand, "base", "cand")
        self.assertIn("Flips (McNemar)", md)
        self.assertIn("VP Share Δ", md)
        self.assertIn("+1/-0 (`p=1.000`)", md)
        self.assertIn("+30.00 pp", md)


if __name__ == "__main__":
    unittest.main()
