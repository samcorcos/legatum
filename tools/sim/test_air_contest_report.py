#!/usr/bin/env python3
"""Unit tests for tools/sim/air_contest_report.py."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import air_contest_report as acr


def _row(arm: str, salt: int, won: bool, *, landed: int, inter: int, lost: int, fighters: int) -> dict:
    return {
        "arm": arm,
        "salt": salt,
        "seat_won": won,
        "seat_cities": 5,
        "cities": [5, 3, 3, 0],
        "air": [landed, inter, 0, 0, fighters, fighters],
        "air_contest": {
            "seat_air_power_turn": 150,
            "seat_strikes_ordered": landed + inter,
            "seat_bombers_max": 5,
            "seat_bombers_lost": lost,
            "seat_bombers_lost_with_city": 0,
            "seat_duel_damage_taken": 100 * inter,
            "seat_duel_damage_dealt": 6 * inter,
            "seat_captures_after_air_power": 2 if won else 0,
            "ai_fighters_lost": 0,
            "ai_fighters_max": fighters,
            "ai_fighter_turns": fighters * 10,
            "air_turns": 10,
            "ai_oil_supplied": 100,
            "ai_oil_spare": 20,
            "ai_player_turns": 50,
            "ai_air_power_turn": {"1": 160},
        },
    }


class AirContestReportTests(unittest.TestCase):
    def test_pairs_arms_by_salt_and_pools_flips(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            rows = []
            for salt in range(1, 5):
                rows.append(_row("control", salt, True, landed=100, inter=0, lost=0, fighters=0))
                rows.append(_row("guard", salt, salt == 1, landed=10, inter=10, lost=4, fighters=6))
            (Path(d) / "air-x-build.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            s = acr.summarize(list(Path(d).glob("*.jsonl")), "control")
        guard = s["pooled"]["guard"]
        self.assertEqual((guard["base_only"], guard["cand_only"]), (3, 0))
        self.assertAlmostEqual(guard["p"], 0.25)
        self.assertAlmostEqual(guard["intercept_pct"], 50.0)
        self.assertAlmostEqual(guard["fighters_avg"], 6.0)
        self.assertAlmostEqual(guard["duel_taken"], 100.0)
        self.assertAlmostEqual(guard["air_power_lag"], 10.0)
        self.assertAlmostEqual(guard["air_power_never_pct"], 50.0)
        self.assertAlmostEqual(s["pooled"]["control"]["wr"], 100.0)
        self.assertIn("**Pooled**", acr.render(s, "t"))

    def test_missing_control_arm_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "g.jsonl").write_text(
                json.dumps(_row("guard", 1, False, landed=1, inter=1, lost=0, fighters=1)) + "\n",
                encoding="utf-8",
            )
            with self.assertRaises(ValueError):
                acr.summarize(list(Path(d).glob("*.jsonl")), "control")


if __name__ == "__main__":
    unittest.main()
