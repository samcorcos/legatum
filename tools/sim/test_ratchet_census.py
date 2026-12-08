#!/usr/bin/env python3
"""Unit tests for tools/sim/ratchet_census.py."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet_census as rc  # noqa: E402


def _make_game(seed: int, factions: list[str], winner_idx: int, alive_mask: list[bool]) -> dict:
    players = []
    for idx, fac in enumerate(factions):
        alive = alive_mask[idx]
        players.append(
            {
                "id": idx,
                "faction": fac,
                "alive": alive,
                "vp": 10 if idx == winner_idx else 3,
                "cities": 8 if idx == winner_idx else (4 if alive else 0),
                "cities_at_turns": {"50": 3, "100": 4},
                "techs": 40 if alive else 12,
                "buildings_completed": 45 if alive else 5,
                "cities_captured": 3 if idx == winner_idx else 1,
                "cities_lost": 1 if alive else 3,
                "wars_declared": 2,
                "eliminated_turn": None if alive else 45,
            }
        )
    return {"seed": seed, "turns": 220, "winner_players": [winner_idx], "players": players}


class RatchetCensusTests(unittest.TestCase):
    def test_seed_block_rotation_is_disjoint(self) -> None:
        self.assertEqual(rc.seed_start_for_block(0), 1_210_001)
        self.assertEqual(rc.seed_start_for_block(1), 1_310_001)
        with self.assertRaises(ValueError):
            rc.seed_start_for_block(-1)

    def test_wilson_and_mcnemar(self) -> None:
        lo, hi = rc.wilson_ci(85, 768)
        self.assertGreater(lo, 8.9)
        self.assertLess(hi, 13.6)
        self.assertAlmostEqual(rc.mcnemar_two_sided_p(10, 10), 1.0, places=6)
        self.assertLess(rc.mcnemar_two_sided_p(20, 4), 0.002)

    def test_summarize_select_and_paired_diff(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            shard = Path(tmp) / "ai-bench-shard-0"
            shard.mkdir()
            base_games = [
                _make_game(1, ["Egypt", "Byzantium", "Mongols"], 0, [True, True, False]),
                _make_game(2, ["Egypt", "Byzantium", "Mongols"], 0, [True, False, True]),
                _make_game(3, ["Egypt", "India", "Germany"], 1, [True, True, True]),
            ]
            cand_games = [
                _make_game(1, ["Egypt", "Byzantium", "Mongols"], 1, [True, True, False]),
                _make_game(2, ["Egypt", "Byzantium", "Mongols"], 0, [True, True, True]),
                _make_game(3, ["Egypt", "India", "Germany"], 1, [True, True, True]),
            ]
            (shard / "base_00.json").write_text(json.dumps({"games": base_games}), encoding="utf-8")
            (shard / "cand_00.json").write_text(json.dumps({"games": cand_games}), encoding="utf-8")

            loaded_base = rc.load_games(tmp, "base")
            loaded_cand = rc.load_games(tmp, "cand")
            rows = rc.summarize_single(loaded_base)
            self.assertEqual(rows[0]["faction"], "India")

            nxt = rc.select_next_targets(rows, active={"Byzantium"}, cooldown={"Germany"}, limit=2)
            self.assertEqual([r["faction"] for r in nxt], ["Mongols", "Egypt"])

            paired = rc.paired_target_report(loaded_base, loaded_cand, "Byzantium")
            self.assertEqual(paired["seats"], 2)
            self.assertEqual(paired["base_wins"], 0)
            self.assertEqual(paired["cand_wins"], 1)
            self.assertEqual(paired["gained"], 1)
            self.assertEqual(paired["lost"], 0)
            self.assertEqual(paired["non_target_games"], 1)
            self.assertEqual(paired["non_target_diffs"], 0)


if __name__ == "__main__":
    unittest.main()
