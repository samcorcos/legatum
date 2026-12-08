#!/usr/bin/env python3
"""Unit tests for tools/sim/ratchet_census.py (#1160)."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet_census as rc  # noqa: E402


def _make_game(
    seed: int,
    players: list[tuple[int, str, bool, int, int, int | None]],
    winner_ids: list[int],
    *,
    turns: int = 200,
    panic: bool = False,
    c50: int | None = 3,
    c100: int | None = 5,
) -> dict:
    return {
        "seed": seed,
        "index": 0,
        "turns": turns,
        "panic": panic,
        "winner_players": winner_ids,
        "players": [
            {
                "id": pid,
                "faction": fac,
                "alive": alive,
                "vp": vp,
                "cities": cities,
                "techs": 40,
                "buildings_completed": 30,
                "cities_captured": 2,
                "cities_lost": 1,
                "wars_declared": 1,
                "eliminated_turn": elim_turn,
                "cities_at_turns": {"50": c50, "100": c100},
            }
            for pid, fac, alive, vp, cities, elim_turn in players
        ],
    }


def _write_shard(directory: Path, name: str, games: list[dict]) -> None:
    (directory / name).write_text(json.dumps({"games": games}), encoding="utf-8")


class RatchetCensusTest(unittest.TestCase):
    def test_summarize_paired_and_descriptive_suppression(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            shard0 = root / "ai-bench-shard-0"
            shard0.mkdir()
            base_games = [
                _make_game(
                    1001,
                    [(0, "Egypt", True, 10, 8, None), (1, "Byzantium", True, 5, 4, None)],
                    [0],
                ),
                _make_game(
                    1002,
                    [(0, "Egypt", True, 10, 8, None), (1, "Byzantium", False, 2, 0, 180)],
                    [0],
                ),
                _make_game(
                    1003,
                    [(0, "Egypt", True, 5, 5, None), (1, "India", True, 10, 9, None)],
                    [1],
                ),
            ]
            cand_games = [
                _make_game(
                    1001,
                    [(0, "Egypt", True, 6, 6, None), (1, "Byzantium", True, 10, 8, None)],
                    [1],
                ),
                _make_game(
                    1002,
                    [(0, "Egypt", True, 10, 8, None), (1, "Byzantium", True, 6, 5, None)],
                    [0],
                ),
                _make_game(
                    1003,
                    [(0, "Egypt", True, 5, 5, None), (1, "India", True, 10, 9, None)],
                    [1],
                ),
            ]
            _write_shard(shard0, "base_00.json", base_games)
            _write_shard(shard0, "cand_00.json", cand_games)

            base = rc.load_games(str(root), "base", expected_shards=1)
            cand = rc.load_games(str(root), "cand", expected_shards=1)
            rows, meta = rc.summarize_single(cand)
            self.assertEqual(meta, {"total_games": 3, "scored_games": 3, "panics": 0})
            self.assertEqual(rows[0]["faction"], "India")
            self.assertEqual(rows[1]["faction"], "Byzantium")
            self.assertEqual(rows[2]["faction"], "Egypt")

            paired = rc.paired_target_report(base, cand, "Byzantium")
            self.assertEqual(paired["seats"], 2)
            self.assertEqual(paired["base_wins"], 0)
            self.assertEqual(paired["cand_wins"], 1)
            self.assertEqual(paired["gained"], 1)
            self.assertEqual(paired["lost"], 0)
            self.assertEqual(paired["non_target_games"], 1)
            self.assertEqual(paired["non_target_diffs"], 0)
            self.assertEqual(paired["base_panics"], 0)
            self.assertEqual(paired["cand_panics"], 0)

            # Default threshold (1,536 seats) suppresses target recommendations on small samples.
            md_desc = rc.render_markdown(
                rows, "Ledger", "123", "abc", "1001..1003", {"Egypt"}, set(), paired=paired, meta=meta
            )
            self.assertIn("descriptive only", md_desc)
            self.assertNotIn("## Next Recommended Targets", md_desc)

            # When selection threshold is met, recommendations appear and exclude active/cooldown.
            md_sel = rc.render_markdown(
                rows,
                "Ledger",
                "123",
                "abc",
                "1001..1003",
                {"Egypt"},
                set(),
                paired=paired,
                meta=meta,
                min_selection_seats=1,
            )
            self.assertIn("selection-grade", md_sel)
            self.assertIn("## Next Recommended Targets", md_sel)
            nxt = rc.select_next_targets(rows, active={"Egypt"}, cooldown={"India"}, limit=3)
            self.assertEqual([r["faction"] for r in nxt], ["Byzantium"])

    def test_duplicate_seed_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            g = _make_game(1001, [(0, "Egypt", True, 10, 6, None)], [0])
            _write_shard(root, "cand_00.json", [g])
            _write_shard(root, "cand_01.json", [g])
            with self.assertRaisesRegex(ValueError, "Duplicate seed 1001"):
                rc.load_games(str(root), "cand")

    def test_incomplete_shards_and_unpaired_seeds_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            g1 = _make_game(1001, [(0, "Egypt", True, 10, 6, None)], [0])
            g2 = _make_game(1002, [(0, "Egypt", True, 10, 6, None)], [0])
            _write_shard(root, "base_00.json", [g1, g2])
            _write_shard(root, "cand_00.json", [g1])
            with self.assertRaisesRegex(ValueError, "Missing cand shard"):
                rc.load_games(str(root), "cand", expected_shards=2)
            base = rc.load_games(str(root), "base")
            cand = rc.load_games(str(root), "cand")
            with self.assertRaisesRegex(ValueError, "Unpaired seeds"):
                rc.paired_target_report(base, cand, "Egypt")

    def test_changed_roster_or_seat_order_rejected(self) -> None:
        base = {
            1001: _make_game(
                1001,
                [(0, "Egypt", True, 10, 6, None), (1, "Rome", True, 4, 3, None)],
                [0],
            )
        }
        reordered = {
            1001: _make_game(
                1001,
                [(1, "Rome", True, 4, 3, None), (0, "Egypt", True, 10, 6, None)],
                [0],
            )
        }
        with self.assertRaisesRegex(ValueError, "roster mismatch"):
            rc.paired_target_report(base, reordered, "Rome")

    def test_panics_handled_in_census_and_paired(self) -> None:
        base = {
            1001: _make_game(1001, [(0, "Rome", True, 8, 5, None)], [0]),
            1002: _make_game(1002, [], [], panic=True),
            1003: _make_game(1003, [(0, "Rome", True, 8, 5, None)], [0]),
        }
        cand = {
            1001: _make_game(1001, [(0, "Rome", True, 8, 5, None)], [0]),
            1002: _make_game(1002, [(0, "Rome", True, 8, 5, None)], [0]),
            1003: _make_game(1003, [], [], panic=True),
        }
        rows, meta = rc.summarize_single(cand)
        self.assertEqual(meta, {"total_games": 3, "scored_games": 2, "panics": 1})
        self.assertEqual(rows[0]["n"], 2)

        paired = rc.paired_target_report(base, cand, "Rome")
        self.assertEqual(paired["paired_games"], 3)
        self.assertEqual(paired["scored_games"], 1)
        self.assertEqual(paired["base_panics"], 1)
        self.assertEqual(paired["cand_panics"], 1)
        self.assertEqual(paired["seats"], 1)

    def test_early_ending_game_with_null_checkpoints(self) -> None:
        games = {
            1001: _make_game(
                1001,
                [(0, "Mongols", False, 1, 0, 35), (1, "Sparta", True, 10, 4, None)],
                [1],
                turns=40,
                c50=None,
                c100=None,
            ),
            1002: _make_game(
                1002,
                [(0, "Mongols", True, 10, 6, None), (1, "Sparta", True, 6, 4, None)],
                [0],
                turns=120,
                c50=3,
                c100=5,
            ),
        }
        rows, _ = rc.summarize_single(games)
        mon = next(r for r in rows if r["faction"] == "Mongols")
        self.assertEqual(mon["c50"], 3.0)
        self.assertEqual(mon["c50_n"], 1)
        self.assertEqual(mon["c100"], 5.0)
        self.assertEqual(mon["c100_n"], 1)
        md = rc.render_markdown(rows, "Test", None, None, "1001..1002", set(), set())
        self.assertIn("3.00 (1/2)", md)
        self.assertIn("5.00 (1/2)", md)

    def test_incompatible_prefix_and_target_faction_and_multi_dir_pooling(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            d1 = Path(tmp) / "d1"
            d2 = Path(tmp) / "d2"
            d1.mkdir()
            d2.mkdir()
            _write_shard(d1, "cand_00.json", [_make_game(1001, [(0, "Rome", True, 10, 5, None)], [0])])
            _write_shard(d2, "cand_00.json", [_make_game(2001, [(0, "Rome", True, 4, 3, None)], [])])
            pooled = rc.load_games([str(d1), str(d2)], "cand")
            self.assertEqual(sorted(pooled.keys()), [1001, 2001])

            with self.assertRaises(SystemExit):
                rc.main(["summarize", "--dir", str(d1), "--prefix", "base", "--target-faction", "Rome"])

    def test_seed_blocks_and_stats(self) -> None:
        self.assertEqual(rc.seed_start_for_block(0), 1_210_001)
        self.assertEqual(rc.seed_start_for_block(2), 1_410_001)
        lo, hi = rc.wilson_ci(100, 1000)
        self.assertGreater(lo, 8.0)
        self.assertLess(hi, 12.2)
        self.assertAlmostEqual(rc.mcnemar_two_sided_p(10, 0), 2 * (0.5**10), places=9)


if __name__ == "__main__":
    unittest.main()
