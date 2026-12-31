#!/usr/bin/env python3
"""Unit tests for tools/sim/ratchet_census.py (#1160)."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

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
                "team": pid,
                "difficulty": "Hard",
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


def _write_shard(directory: Path, name: str, games: list[dict], *, flags: tuple[str, ...] = ()) -> None:
    (directory / name).write_text(
        json.dumps({"meta": {"command": ["legatum-sim", *flags]}, "games": games}),
        encoding="utf-8",
    )


class RatchetCensusTest(unittest.TestCase):
    def test_summarize_paired_is_descriptive_and_marks_coverage(self) -> None:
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
            self.assertEqual(meta["scored_games"], 3)
            self.assertEqual(meta["panics"], 0)
            self.assertFalse(meta["coverage_verified"])
            self.assertEqual([r["faction"] for r in rows], ["India", "Byzantium", "Egypt"])

            # Without expected_seeds, paired report explicitly labels coverage as partial/unverified.
            paired_unverified = rc.paired_target_report(base, cand, "Byzantium")
            self.assertFalse(paired_unverified["coverage_verified"])
            self.assertEqual(paired_unverified["seats"], 2)
            self.assertEqual(paired_unverified["gained"], 1)
            self.assertEqual(paired_unverified["lost"], 0)
            self.assertEqual(paired_unverified["non_target_games"], 1)
            self.assertEqual(paired_unverified["non_target_diffs"], 0)
            md_unv = rc.render_markdown(
                rows, "Ledger", "123", "abc", "1001..1003", {"Egypt"}, set(), paired=paired_unverified, meta=meta
            )
            self.assertIn("partial / unverified seed coverage", md_unv)
            self.assertIn("## Manual Triage Note", md_unv)
            self.assertNotIn("## Next Recommended Targets", md_unv)

            # With expected_seeds matching 1001..1003, coverage is verified.
            expected = rc.build_expected_seeds(1001, 3)
            paired_verified = rc.paired_target_report(base, cand, "Byzantium", expected_seeds=expected)
            self.assertTrue(paired_verified["coverage_verified"])
            md_ver = rc.render_markdown(
                rows, "Ledger", "123", "abc", "1001..1003", {"Egypt"}, set(), paired=paired_verified, meta=meta
            )
            self.assertIn("verified expected seeds", md_ver)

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

    def test_shared_seed_omission_rejected_when_expected_seeds_given(self) -> None:
        # Both arms omit seed 1002: equal-set check alone passes, but expected_seeds catches it.
        g1 = _make_game(1001, [(0, "Rome", True, 10, 6, None)], [0])
        g3 = _make_game(1003, [(0, "Rome", True, 10, 6, None)], [0])
        base = {1001: g1, 1003: g3}
        cand = {1001: g1, 1003: g3}
        expected = rc.build_expected_seeds(1001, 3)
        with self.assertRaisesRegex(ValueError, "missing 1 expected seed"):
            rc.summarize_single(cand, expected_seeds=expected)
        with self.assertRaisesRegex(ValueError, "missing 1 expected seed"):
            rc.paired_target_report(base, cand, "Rome", expected_seeds=expected)

    def test_incomplete_faction_coverage_flagged_even_at_1536_seats(self) -> None:
        rows = [{"faction": "Egypt", "n": 1536, "wr": 100.0}]
        meta = {"total_games": 1536, "scored_games": 1536, "panics": 0, "coverage_verified": True}
        status = rc.describe_sample_status(rows, meta, pooled_dirs=1)
        self.assertIn("descriptive only", status)
        self.assertIn("incomplete faction coverage (1/13)", status)
        self.assertIn("1536 < 3328 scored games", status)

    def test_selection_uses_named_factions_actual_seats_and_verified_provenance(self) -> None:
        rows = [{"faction": name, "n": 1536, "wr": 0.0} for name in sorted(rc.CENSUS_FACTIONS)]
        meta = {"scored_games": 3328, "coverage_verified": True, "census_lobbies": 3328, "random_lobbies": 3328}
        status = rc.describe_sample_status(rows, meta)
        self.assertIn("full-coverage sample (13/13 factions, 3328 games, >= 1536 seats/faction", status)
        pooled_status = rc.describe_sample_status(rows, meta, pooled_dirs=3)
        self.assertIn("descriptive only", pooled_status)
        self.assertIn("cross-dispatch provenance unverified", pooled_status)
        legacy = [row for row in rows if row["faction"] not in {"Inca", "Russia"}]
        self.assertIn("incomplete faction coverage (11/13)", rc.describe_sample_status(legacy, meta))

        rows[0]["n"] -= 1
        rows[1]["n"] += 1
        self.assertIn("1535 < 1536 seats/faction", rc.describe_sample_status(rows, meta))
        rows[0]["faction"] = "Unexpected"
        status = rc.describe_sample_status(rows, meta)
        self.assertIn("incomplete faction coverage (12/13)", status)
        self.assertIn("unexpected factions (Unexpected)", status)

    def test_random_draw_and_six_hard_ffa_seats_checked_from_artifacts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            players = [(i, faction, True, 6, 5, None) for i, faction in enumerate(sorted(rc.CENSUS_FACTIONS)[:8])]
            random = _make_game(1001, players[:6], [0])
            casual = _make_game(1002, players[:6], [0])
            casual["players"][0]["difficulty"] = "Normal"
            casual["players"][1]["team"] = 0
            legacy = _make_game(1003, players, [0])
            _write_shard(root, "cand_00.json", [random, casual], flags=("--random-all-factions",))
            _write_shard(root, "cand_01.json", [legacy], flags=("--all-factions",))
            rows, meta = rc.summarize_single(rc.load_games(str(root), "cand"))
            self.assertEqual(meta["scored_games"], 3)
            self.assertEqual(meta["random_lobbies"], 2)
            self.assertEqual(meta["census_lobbies"], 1)
            status = rc.describe_sample_status(rows, meta)
            self.assertIn("six-player Normal FFA roster not verified", status)
            self.assertIn("random all-faction draw not verified", status)

    def test_dispatch_defaults_to_six_player_randomized_census(self) -> None:
        with patch.object(rc.subprocess, "call", return_value=0) as call:
            self.assertEqual(rc.main(["dispatch", "--seed-block", "2"]), 0)
        args, = call.call_args.args
        self.assertIn("players=6", args)
        self.assertIn("random_all_factions=true", args)
        self.assertNotIn("all_factions=true", args)
        self.assertIn("difficulty=hard", args)
        self.assertIn("shards=16", args)
        self.assertIn("games_per_shard=100", args)
        self.assertIn("seed_start=1410001", args)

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
        self.assertEqual(meta["total_games"], 3)
        self.assertEqual(meta["scored_games"], 2)
        self.assertEqual(meta["panics"], 1)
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

    def test_incompatible_flags_and_multi_dir_pooling(self) -> None:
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
            with self.assertRaises(SystemExit):
                rc.main(["summarize", "--dir", str(d1), "--expected-seed-start", "1001"])

    def test_seed_blocks_and_stats(self) -> None:
        self.assertEqual(rc.seed_start_for_block(0), 1_210_001)
        self.assertEqual(rc.seed_start_for_block(2), 1_410_001)
        lo, hi = rc.wilson_ci(100, 1000)
        self.assertGreater(lo, 8.0)
        self.assertLess(hi, 12.2)
        self.assertAlmostEqual(rc.mcnemar_two_sided_p(10, 0), 2 * (0.5**10), places=9)


if __name__ == "__main__":
    unittest.main()
