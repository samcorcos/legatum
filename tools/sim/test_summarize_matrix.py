#!/usr/bin/env python3
"""Unit tests for tools/sim/summarize_matrix.py."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from summarize_matrix import load_prefix, mcnemar_two_sided_p, plan_shard_seeds, summarize


def make_game(
    seed: int,
    search_seat: int | None,
    factions: list[str],
    winner_seat: int,
    ms: list[int],
    index: int = 0,
) -> dict:
    players = []
    for pid, fac in enumerate(factions):
        is_search = search_seat is not None and pid == search_seat
        won = pid == winner_seat
        players.append(
            {
                "id": pid,
                "faction": fac,
                "brain": "scripted+search" if is_search else "scripted",
                "won": won,
                "vp": 12 if won else 6,
                "rank": 1 if won else 2,
                "alive": True,
                "decision_ms": ms if is_search else [1],
                "search_events": [1] if is_search else [],
            }
        )
    return {"seed": str(seed), "index": index, "panic": False, "players": players}


class SummarizeMatrixTest(unittest.TestCase):
    def test_mcnemar_exact_and_large_n_no_overflow(self) -> None:
        self.assertAlmostEqual(mcnemar_two_sided_p(0, 0), 1.0)
        self.assertAlmostEqual(mcnemar_two_sided_p(5, 5), 1.0)
        self.assertAlmostEqual(mcnemar_two_sided_p(6, 0), 0.03125)
        # Configured upper bound: 16 shards * 100 games = 1,600 discordant pairs.
        p_large_tie = mcnemar_two_sided_p(800, 800)
        self.assertGreater(p_large_tie, 0.99)
        self.assertLessEqual(p_large_tie, 1.0)
        p_large_sig = mcnemar_two_sided_p(850, 750)
        self.assertGreater(p_large_sig, 0.0)
        self.assertLess(p_large_sig, 0.02)

    def test_plain_vs_search_both_orders_match_rotated_seat(self) -> None:
        # Baseline is plain Normal (search_seat=None), candidate rotates seat 0 -> seat 1 -> seat 2.
        factions = ["Mongols", "Athens", "Rome"]
        base = {
            1: make_game(1, None, factions, winner_seat=1, ms=[5], index=0),
            2: make_game(2, None, factions, winner_seat=1, ms=[5], index=1),
            3: make_game(3, None, factions, winner_seat=0, ms=[5], index=2),
        }
        cand = {
            1: make_game(1, 0, factions, winner_seat=0, ms=[10], index=0),
            2: make_game(2, 1, factions, winner_seat=1, ms=[10], index=1),
            3: make_game(3, 2, factions, winner_seat=2, ms=[10], index=2),
        }
        md_plain_vs_search = summarize(base, cand, "plain", "search", expected_seeds=[1, 2, 3])
        self.assertIn("1/3 (33.33%)", md_plain_vs_search)
        self.assertIn("3/3 (100.00%)", md_plain_vs_search)
        self.assertIn("+2 / -0", md_plain_vs_search)

        # Reverse order: search baseline vs plain candidate.
        md_search_vs_plain = summarize(cand, base, "search", "plain", expected_seeds=[1, 2, 3])
        self.assertIn("3/3 (100.00%)", md_search_vs_plain)
        self.assertIn("1/3 (33.33%)", md_search_vs_plain)
        self.assertIn("+0 / -2", md_search_vs_plain)

    def test_stock_tactical_events_do_not_select_an_experimental_seat(self) -> None:
        factions = ["Athens", "Sparta", "Rome"]
        base = make_game(1, None, factions, winner_seat=1, ms=[5])
        candidate = make_game(1, None, factions, winner_seat=0, ms=[5])
        base["players"][1]["search_events"] = [{"kind": "joint_tactics"}]
        candidate["players"][0]["search_events"] = [{"kind": "joint_tactics"}]

        report = summarize({1: base}, {1: candidate}, "base", "candidate")
        self.assertIn("| Sparta | 1 | 1/1 (100.0%) | 0/1 (0.0%) |", report)

    def test_explicit_search_seats_still_need_to_match(self) -> None:
        factions = ["Athens", "Sparta", "Rome"]
        base = make_game(1, 1, factions, winner_seat=1, ms=[5])
        candidate = make_game(1, 2, factions, winner_seat=2, ms=[5])
        base["players"][0]["search_events"] = [{"kind": "joint_tactics"}]
        candidate["players"][0]["search_events"] = [{"kind": "joint_tactics"}]

        with self.assertRaisesRegex(ValueError, r"mismatched search seat \(1 vs 2\)"):
            summarize({1: base}, {1: candidate}, "base", "candidate")

    def test_reports_without_brain_labels_still_infer_search_from_events(self) -> None:
        factions = ["Athens", "Sparta", "Rome"]
        base = make_game(1, None, factions, winner_seat=0, ms=[5])
        candidate = make_game(1, 1, factions, winner_seat=1, ms=[5])
        for game in (base, candidate):
            for player in game["players"]:
                del player["brain"]

        report = summarize({1: base}, {1: candidate}, "base", "candidate")
        self.assertIn("0/1 (0.00%)", report)
        self.assertIn("1/1 (100.00%)", report)

    def test_missing_shards_and_duplicate_seeds_fail(self) -> None:
        factions = ["Mongols", "Rome"]
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "base_00.json").write_text(
                json.dumps({"games": [make_game(10, 0, factions, 0, [5])]})
            )
            with self.assertRaisesRegex(ValueError, "Missing base shard"):
                load_prefix(tmp, "base", expected_shards=2)

            (d / "base_01.json").write_text(
                json.dumps({"games": [make_game(10, 0, factions, 0, [5])]})
            )
            with self.assertRaisesRegex(ValueError, "Duplicate seed 10"):
                load_prefix(tmp, "base", expected_shards=2)

    def test_panic_record_handled_before_reading_players(self) -> None:
        factions = ["Mongols", "Rome"]
        base = {
            1: make_game(1, 0, factions, 0, [5]),
            2: {"seed": "2", "panic": True},
        }
        cand = {
            1: make_game(1, 0, factions, 0, [8]),
            2: make_game(2, 0, factions, 0, [8]),
        }
        md = summarize(base, cand, "base", "cand", expected_seeds=[1, 2])
        self.assertIn("`1` scored / `2` total", md)
        self.assertIn("panics: base `1`, cand `0`", md)

    def test_roster_mismatch_fails(self) -> None:
        base = {1: make_game(1, 0, ["Mongols", "Rome"], 0, [5])}
        cand = {1: make_game(1, 0, ["Mongols", "Athens"], 0, [5])}
        with self.assertRaisesRegex(ValueError, "roster mismatch"):
            summarize(base, cand, "base", "cand", expected_seeds=[1])

    def test_high_u64_seeds_and_overflow_rejection(self) -> None:
        high = 18446744073709551614
        plan = plan_shard_seeds(high, shards=2, games_per_shard=1)
        self.assertEqual(plan[0]["seed"], "18446744073709551614")
        self.assertEqual(plan[1]["seed"], "18446744073709551615")
        with self.assertRaisesRegex(ValueError, "exceeds u64::MAX"):
            plan_shard_seeds(high, shards=1, games_per_shard=3)
        with self.assertRaisesRegex(ValueError, "seed_start must be"):
            plan_shard_seeds(-1, shards=1, games_per_shard=1)

    def test_zero_baseline_wins_shows_na_rel_and_all_factions_note(self) -> None:
        factions = ["Mongols", "Rome"]
        base = {1: make_game(1, 0, factions, winner_seat=1, ms=[5])}
        cand = {1: make_game(1, 0, factions, winner_seat=0, ms=[8])}
        md = summarize(base, cand, "base", "cand", expected_seeds=[1], all_factions=True)
        self.assertIn("0/1 (0.00%)", md)
        self.assertIn("1/1 (100.00%)", md)
        self.assertIn("n/a rel (+100.00 pp)", md)
        self.assertNotIn("+0.0% rel", md)
        self.assertIn("same 7-opponent lineup", md)

    def test_plain_vs_plain_rotate_factions_counts_all_seats_per_faction(self) -> None:
        # Both arms are plain Normal with --rotate-factions: Rome shifts 0 -> 1 -> 2,
        # matching index % 3. Plain-vs-plain omits the single-seat headline win rate
        # (which would silently track Rome alone) and counts every seat appearance.
        rotations = [
            ["Rome", "Sparta", "Egypt"],
            ["Egypt", "Rome", "Sparta"],
            ["Sparta", "Egypt", "Rome"],
        ]
        base = {
            i + 1: make_game(i + 1, None, rot, winner_seat=0, ms=[4], index=i)
            for i, rot in enumerate(rotations)
        }
        cand = {
            i + 1: make_game(i + 1, None, rot, winner_seat=i, ms=[4], index=i)
            for i, rot in enumerate(rotations)
        }
        md = summarize(base, cand, "base", "cand", expected_seeds=[1, 2, 3])
        self.assertNotIn("| **Win rate** |", md)
        self.assertIn("Full-lobby plain-vs-plain (all seats)", md)
        self.assertIn("| Faction | Seat appearances | Baseline | Candidate | Delta |", md)
        self.assertIn("| Rome | 3 | 1/3 (33.3%) | 3/3 (100.0%) | +66.7 pp |", md)
        self.assertIn("| Sparta | 3 | 1/3 (33.3%) | 0/3 (0.0%) | -33.3 pp |", md)
        self.assertIn("| Egypt | 3 | 1/3 (33.3%) | 0/3 (0.0%) | -33.3 pp |", md)

    def test_plain_vs_plain_duplicate_factions_report_seat_appearances(self) -> None:
        roster = ["Rome", "Rome", "Egypt"]
        base = {1: make_game(1, None, roster, winner_seat=2, ms=[4], index=0)}
        cand = {1: make_game(1, None, roster, winner_seat=0, ms=[4], index=0)}
        md = summarize(base, cand, "base", "cand", expected_seeds=[1])
        self.assertIn("| Faction | Seat appearances | Baseline | Candidate | Delta |", md)
        self.assertIn("duplicate factions in a roster contribute one seat appearance per seat per game", md)
        self.assertIn("| Rome | 2 | 0/2 (0.0%) | 1/2 (50.0%) | +50.0 pp |", md)
        self.assertIn("| Egypt | 1 | 1/1 (100.0%) | 0/1 (0.0%) | -100.0 pp |", md)

    def test_parallel_load_prefix_matches_sequential_and_drops_unused_telemetry(self) -> None:
        factions = ["Mongols", "Rome"]
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            g0 = make_game(101, 0, factions, 0, [5], index=0)
            g0["telemetry"] = {"large_blob": "x" * 1024}
            g0["players"][0]["plan_events"] = [{"turn": 1}]
            g1 = make_game(102, 1, factions, 1, [7], index=1)
            g1["telemetry"] = {"large_blob": "y" * 1024}
            (d / "base_00.json").write_text(json.dumps({"games": [g0]}))
            (d / "base_01.json").write_text(json.dumps({"games": [g1]}))

            seq = load_prefix(tmp, "base", expected_shards=2, workers=1)
            par = load_prefix(tmp, "base", expected_shards=2, workers=2)
            self.assertEqual(seq, par)
            self.assertNotIn("telemetry", par[101])
            self.assertNotIn("plan_events", par[101]["players"][0])
            self.assertEqual(par[101]["players"][0]["search_events"], [1])
            self.assertNotIn("search_events", par[101]["players"][1])


if __name__ == "__main__":
    unittest.main()
