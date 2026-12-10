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
                ("Byzantium", "walls_near_enemy_bonus"),
                ("Byzantium", "war_commit_ratio"),
                ("Rome", "walls_near_enemy_bonus"),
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
        self.assertAlmostEqual(adj[1], 0.03)
        self.assertAlmostEqual(adj[2], 0.06)
        self.assertAlmostEqual(adj[0], 0.06)
        self.assertEqual(sm.holm_bonferroni_adjust([]), [])

    def test_stage1_and_stage2_decision_ci_bound_and_inconclusive_rules(self) -> None:
        manifest = gp.load_manifest()
        s1 = gp.evaluate_stage1(
            manifest,
            [
                {"arm_id": "byzantium__walls_near_enemy_bonus_150", "faction": "Byzantium", "gene": "walls_near_enemy_bonus", "pairs": 240, "gained": 20, "lost": 12, "vp_share_delta_pp": 0.5},
                {"arm_id": "rome__war_commit_ratio_140", "faction": "Rome", "gene": "war_commit_ratio", "pairs": 240, "gained": 10, "lost": 9, "vp_share_delta_pp": 0.1},
                {"arm_id": "rome__walls_near_enemy_bonus_150", "faction": "Rome", "gene": "walls_near_enemy_bonus", "pairs": 100, "gained": 20, "lost": 5, "vp_share_delta_pp": 1.0},
            ],
        )
        self.assertEqual([r["verdict"] for r in s1], ["ADVANCE", "DROP", "INCOMPLETE"])

        family_ids = [
            "byzantium__walls_near_enemy_bonus_150",
            "rome__war_commit_ratio_140",
            "rome__walls_near_enemy_bonus_150",
        ]
        s2 = gp.evaluate_stage2(
            manifest,
            [
                # Strong confirmed winner: +55/-20 over 600 (+5.83 pp, Holm CI lower > +1.5 pp) -> PROMOTE
                {
                    "arm_id": "byzantium__walls_near_enemy_bonus_150",
                    "faction": "Byzantium", "gene": "walls_near_enemy_bonus",
                    "pairs": 600, "gained": 55, "lost": 20, "vp_share_delta_pp": 1.2,
                    "guards_passed": True, "held_out_checkpoint_improved": True,
                    "seed_range": [70001, 70600],
                },
                # 1,200 pairs with +18/-0: point estimate is +1.50 pp, but Holm CI lower < +1.50 pp -> INCONCLUSIVE at cap
                {
                    "arm_id": "rome__war_commit_ratio_140",
                    "faction": "Rome", "gene": "war_commit_ratio",
                    "pairs": 1200, "gained": 18, "lost": 0, "vp_share_delta_pp": 0.4,
                    "guards_passed": True, "held_out_checkpoint_improved": False,
                    "seed_range": [71001, 72200],
                },
                # Regression guard failed -> REJECT_REGRESSION
                {
                    "arm_id": "rome__walls_near_enemy_bonus_150",
                    "faction": "Rome", "gene": "walls_near_enemy_bonus",
                    "pairs": 600, "gained": 55, "lost": 20, "vp_share_delta_pp": 0.8,
                    "guards_passed": False, "held_out_checkpoint_improved": True,
                    "seed_range": [73001, 73600],
                },
            ],
            stage1_finalist_ids=family_ids,
            stage1_seed_range=[60001, 60240],
        )
        self.assertTrue(s2["expand_pool"])
        verdicts = {r["arm_id"]: r["verdict"] for r in s2["finalists"]}
        self.assertEqual(verdicts["byzantium__walls_near_enemy_bonus_150"], "PROMOTE")
        self.assertEqual(verdicts["rome__war_commit_ratio_140"], "INCONCLUSIVE")
        self.assertEqual(verdicts["rome__walls_near_enemy_bonus_150"], "REJECT_REGRESSION")

    def test_stage2_rejects_undeclared_arms_string_bools_missing_evidence_cap_and_overlap(self) -> None:
        manifest = gp.load_manifest()
        valid_row = {
            "arm_id": "byzantium__walls_near_enemy_bonus_150",
            "faction": "Byzantium", "gene": "walls_near_enemy_bonus",
            "pairs": 600, "gained": 55, "lost": 20, "vp_share_delta_pp": 1.0,
            "guards_passed": True, "held_out_checkpoint_improved": True,
            "seed_range": [70001, 70600],
        }
        s1_ids = ["byzantium__walls_near_enemy_bonus_150"]
        s1_seeds = [60001, 60240]

        # Undeclared arm rejected
        bad_arm = dict(valid_row, arm_id="not-in-pilot")
        with self.assertRaisesRegex(ValueError, "Unknown or undeclared arm_id"):
            gp.evaluate_stage2(manifest, [bad_arm], stage1_finalist_ids=s1_ids, stage1_seed_range=s1_seeds)

        # String "false" for boolean guard rejected
        bad_bool = dict(valid_row, guards_passed="false")
        with self.assertRaisesRegex(ValueError, "explicit boolean"):
            gp.evaluate_stage2(manifest, [bad_bool], stage1_finalist_ids=s1_ids, stage1_seed_range=s1_seeds)

        # Missing vp_share_delta_pp rejected
        no_vp = dict(valid_row)
        del no_vp["vp_share_delta_pp"]
        with self.assertRaisesRegex(ValueError, "finite number"):
            gp.evaluate_stage2(manifest, [no_vp], stage1_finalist_ids=s1_ids, stage1_seed_range=s1_seeds)

        # Sample above cap (1200) rejected
        over_cap = dict(valid_row, pairs=1201, seed_range=[70001, 71201])
        with self.assertRaisesRegex(ValueError, "exceeds predeclared cap"):
            gp.evaluate_stage2(manifest, [over_cap], stage1_finalist_ids=s1_ids, stage1_seed_range=s1_seeds)

        # Impossible pair count vs seed_range ([1, 1] with 600 pairs) rejected
        bad_span = dict(valid_row, seed_range=[1, 1])
        with self.assertRaisesRegex(ValueError, "does not match pairs"):
            gp.evaluate_stage2(manifest, [bad_span], stage1_finalist_ids=s1_ids, stage1_seed_range=s1_seeds)

        # Omitted frozen Stage 1 finalist rejected (prevents Holm family shrinking)
        with self.assertRaisesRegex(ValueError, "frozen Stage 1 family"):
            gp.evaluate_stage2(
                manifest,
                [valid_row],
                stage1_finalist_ids=[
                    "byzantium__walls_near_enemy_bonus_150",
                    "rome__war_commit_ratio_140",
                ],
                stage1_seed_range=s1_seeds,
            )

        # Overlapping Stage 1 and Stage 2 seed ranges rejected
        with self.assertRaisesRegex(ValueError, "overlaps Stage 1"):
            gp.evaluate_stage2(
                manifest,
                [valid_row],
                stage1_finalist_ids=s1_ids,
                stage1_seed_range=[70500, 70740],
            )

        # CLI rejects bare list, missing Stage 1 fields, dropped finalists, overlapping seeds, and impossible spans.
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "s2.json"
            p.write_text(json.dumps([valid_row]))
            with self.assertRaisesRegex(ValueError, "must be an object"):
                gp.main(["evaluate", "--stage", "2", "--input", str(p)])

            p.write_text(json.dumps({"finalists": [valid_row]}))
            with self.assertRaisesRegex(ValueError, "missing required field"):
                gp.main(["evaluate", "--stage", "2", "--input", str(p)])

            p.write_text(json.dumps({
                "stage1_finalist_ids": s1_ids,
                "stage1_seed_range": s1_seeds,
                "finalists": [bad_span],
            }))
            with self.assertRaisesRegex(ValueError, "does not match pairs"):
                gp.main(["evaluate", "--stage", "2", "--input", str(p)])

        # Stage 1 seed range smaller than required screen size (240) must be rejected.
        with self.assertRaisesRegex(ValueError, "fewer than required Stage 1 screen size"):
            gp.evaluate_stage2(
                manifest,
                [valid_row],
                stage1_finalist_ids=s1_ids,
                stage1_seed_range=[1, 1],
            )

    def test_stage2_permutation_invariance_on_identical_finalists(self) -> None:
        manifest = gp.load_manifest()
        row_a = {
            "arm_id": "byzantium__walls_near_enemy_bonus_150",
            "faction": "Byzantium", "gene": "walls_near_enemy_bonus",
            "pairs": 600, "gained": 19, "lost": 1, "vp_share_delta_pp": 0.5,
            "guards_passed": True, "held_out_checkpoint_improved": False,
            "seed_range": [70001, 70600],
        }
        row_b = {
            "arm_id": "rome__war_commit_ratio_140",
            "faction": "Rome", "gene": "war_commit_ratio",
            "pairs": 600, "gained": 19, "lost": 1, "vp_share_delta_pp": 0.5,
            "guards_passed": True, "held_out_checkpoint_improved": False,
            "seed_range": [71001, 71600],
        }
        ids = [row_a["arm_id"], row_b["arm_id"]]
        fwd = gp.evaluate_stage2(manifest, [row_a, row_b], stage1_finalist_ids=ids, stage1_seed_range=[60001, 60240])
        rev = gp.evaluate_stage2(manifest, [row_b, row_a], stage1_finalist_ids=ids, stage1_seed_range=[60001, 60240])
        fwd_map = {r["arm_id"]: (r["verdict"], round(r["holm_ci_lower_pp"], 6)) for r in fwd["finalists"]}
        rev_map = {r["arm_id"]: (r["verdict"], round(r["holm_ci_lower_pp"], 6)) for r in rev["finalists"]}
        self.assertEqual(fwd_map, rev_map)
        self.assertEqual(fwd["finalists"][0]["verdict"], fwd["finalists"][1]["verdict"])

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
