#!/usr/bin/env python3
"""Unit tests for tools/sim/air_bench.py."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import air_bench as ab


def _row(salt: int, won: bool, *, sb: int = 2, af: int = 1, strikes: int = 10, inter: int = 2) -> dict:
    return {
        "salt": salt,
        "seat_won": won,
        "air": [strikes, inter, 0, 0, af, af],
        "air_detail": {
            "seat_bombers_built": sb,
            "seat_fighters_built": 0,
            "seat_first_bomber_turn": 160,
            "ai_bombers_built": 0,
            "ai_fighters_built": af,
            "ai_air_defence_built": 1,
        },
    }


class AirBenchTests(unittest.TestCase):
    def test_role_flags_isolate_seats(self) -> None:
        self.assertEqual(ab.role_flags("defense"), ["--mode", "hybrid", "--seat-arm", "off"])
        self.assertEqual(ab.role_flags("offense"), ["--mode", "hard", "--seat-arm", "only"])
        self.assertEqual(ab.role_flags("all"), ["--mode", "hard", "--seat-arm", "on"])

    def test_isolated_roles_reject_distinct_candidate_binary(self) -> None:
        base = Path("/tmp/base/hill_suite")
        cand = Path("/tmp/cand/hill_suite")
        with self.assertRaises(ValueError):
            ab.validate_isolation("defense", base, cand)
        with self.assertRaises(ValueError):
            ab.validate_isolation("offense", base, cand)
        # Same binary (with different params) or `all` integration mode is allowed.
        ab.validate_isolation("defense", base, base)
        ab.validate_isolation("all", base, cand)

    def test_paired_summary_and_leave_one_out(self) -> None:
        games = [
            {"id": "g1-build", "source": "g1", "stage": "build", "split": "held_out"},
            {"id": "g2-build", "source": "g2", "stage": "build", "split": "held_out"},
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b, c = root / "base", root / "cand"
            b.mkdir()
            c.mkdir()
            # g1: 8/10 -> 2/10 (-60pp); g2: 6/10 -> 4/10 (-20pp)
            (b / "g1-build.jsonl").write_text("".join(json.dumps(_row(s, s < 8)) + "\n" for s in range(10)))
            (c / "g1-build.jsonl").write_text("".join(json.dumps(_row(s, s < 2, af=3, inter=6)) + "\n" for s in range(10)))
            (b / "g2-build.jsonl").write_text("".join(json.dumps(_row(s, s < 6)) + "\n" for s in range(10)))
            (c / "g2-build.jsonl").write_text("".join(json.dumps(_row(s, s < 4, af=2, inter=4)) + "\n" for s in range(10)))
            s = ab.summarize_paired(b, c, games, role="defense")
            self.assertAlmostEqual(s["base_wr"], 70.0)
            self.assertAlmostEqual(s["cand_wr"], 30.0)
            self.assertAlmostEqual(s["delta_pp"], -40.0)
            self.assertEqual(s["leave_one_out"]["dropped_source"], "g1")
            self.assertAlmostEqual(s["leave_one_out"]["delta_pp"], -20.0)
            self.assertTrue(s["leave_one_out"]["direction_holds"])
            self.assertLess(s["mcnemar_p"], 0.01)

    def test_all_role_stays_descriptive_and_omits_directional_verdict(self) -> None:
        games = [
            {"id": "g1-build", "source": "g1", "stage": "build", "primary_for": "defense", "split": "held_out"},
            {"id": "g2-build", "source": "g2", "stage": "build", "primary_for": "defense", "split": "held_out"},
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b, c = root / "base", root / "cand"
            b.mkdir()
            c.mkdir()
            for g in games:
                (b / f"{g['id']}.jsonl").write_text("".join(json.dumps(_row(s, s < 5)) + "\n" for s in range(10)))
                (c / f"{g['id']}.jsonl").write_text("".join(json.dumps(_row(s, s < 6)) + "\n" for s in range(10)))
            s = ab.summarize_paired(b, c, games, role="all")
            self.assertEqual(s["scope"], "descriptive")
            self.assertNotIn("leave_one_out", s)
            md = ab.render_markdown(s)
            self.assertIn("Descriptive / Diagnostic", md)
            self.assertNotIn("Leave-one-out", md)


if __name__ == "__main__":
    unittest.main()
