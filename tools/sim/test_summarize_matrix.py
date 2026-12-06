#!/usr/bin/env python3
"""Unit tests for tools/sim/summarize_matrix.py."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from summarize_matrix import load_prefix, mcnemar_two_sided_p, summarize


def make_game(seed: int, faction: str, won: bool, vp: int, rank: int, alive: bool, ms: list[int]) -> dict:
    return {
        "seed": str(seed),
        "panic": False,
        "players": [
            {
                "id": 0,
                "faction": faction,
                "brain": "scripted+search",
                "won": won,
                "vp": vp,
                "rank": rank,
                "alive": alive,
                "decision_ms": ms,
                "search_events": [1],
            },
            {
                "id": 1,
                "faction": "Rome",
                "brain": "scripted",
                "won": not won,
                "vp": 10,
                "rank": 2 if won else 1,
                "alive": True,
                "decision_ms": [1],
                "search_events": [],
            },
        ],
    }


class SummarizeMatrixTest(unittest.TestCase):
    def test_mcnemar_exact(self) -> None:
        self.assertAlmostEqual(mcnemar_two_sided_p(0, 0), 1.0)
        self.assertAlmostEqual(mcnemar_two_sided_p(5, 5), 1.0)
        # 6 vs 0 -> 2 * (0.5 ** 6) = 0.03125
        self.assertAlmostEqual(mcnemar_two_sided_p(6, 0), 0.03125)

    def test_summarize_paired_shards(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "base_00.json").write_text(
                json.dumps(
                    {
                        "games": [
                            make_game(1, "Mongols", True, 12, 1, True, [5, 10]),
                            make_game(2, "Athens", False, 6, 3, False, [4, 8]),
                            make_game(3, "Athens", False, 7, 2, True, [6, 12]),
                        ]
                    }
                )
            )
            (d / "cand_00.json").write_text(
                json.dumps(
                    {
                        "games": [
                            make_game(1, "Mongols", True, 12, 1, True, [8, 20]),
                            make_game(2, "Athens", True, 12, 1, True, [10, 30]),
                            make_game(3, "Athens", True, 11, 1, True, [9, 25]),
                        ]
                    }
                )
            )
            base = load_prefix(tmp, "base")
            cand = load_prefix(tmp, "cand")
            md = summarize(base, cand, "master", "v62")
            self.assertIn("1/3 (33.33%)", md)
            self.assertIn("3/3 (100.00%)", md)
            self.assertIn("+200.0% rel", md)
            self.assertIn("+2 / -0", md)
            self.assertIn("| Athens | 2 |", md)
            self.assertIn("| Mongols | 1 |", md)


if __name__ == "__main__":
    unittest.main()
