#!/usr/bin/env python3
"""Unit tests for tools/sim/human_bench.py and tools/sim/fixtures/human-checkpoints.json."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import human_bench as hb


def make_proxy_game(
    seed: int,
    proxy_seat: int,
    winner_seat: int | None,
    *,
    outcome: str = "vp",
    turns: int = 140,
    proxy_alive: bool = True,
    panic: str | None = None,
    proxy_version: int = 7,
    difficulty: str = "Hard",
    factions: list[str] | None = None,
) -> dict:
    factions = factions or [
        "Mongols", "Athens", "Rome", "Germany",
        "Sparta", "Switzerland", "India", "Celts",
    ]
    if panic is not None:
        return {
            "seed": str(seed),
            "outcome": "panic",
            "winner_players": [],
            "turns": 0,
            "players": [],
            "panic": panic,
        }
    players = []
    for pid, fac in enumerate(factions):
        is_proxy = pid == proxy_seat
        players.append({
            "id": pid,
            "faction": fac,
            "brain": f"proxy-v{proxy_version}" if is_proxy else "scripted",
            "difficulty": difficulty,
            "alive": proxy_alive if is_proxy else True,
            "vp": 10 if pid == winner_seat else 4,
        })
    return {
        "seed": str(seed),
        "outcome": outcome,
        "winner_players": [] if winner_seat is None else [winner_seat],
        "turns": turns,
        "players": players,
        "telemetry": {
            "proxy": {
                "seat": proxy_seat,
                "proxy_version": proxy_version,
                "benchmark_brain": f"proxy-v{proxy_version}",
            }
        },
        "panic": None,
    }


def make_proxy_payload(
    games: list[dict],
    *,
    first_seed: int = 1,
    proxy_version: int = 7,
    difficulty: str = "Hard",
    player_count: int = 8,
    width: int = 48,
    height: int = 32,
    deals: bool = True,
    rule_experiments: dict | None = None,
) -> dict:
    first_setup: dict = {
        "seed": str(first_seed),
        "width": width,
        "height": height,
        "players": [
            {"id": i, "team": i, "is_human": False, "difficulty": difficulty}
            for i in range(player_count)
        ],
        "turn_limit": None,
    }
    if deals:
        first_setup["deals"] = True
    if rule_experiments:
        first_setup["rule_experiments"] = rule_experiments
    return {
        "meta": {
            "games": len(games),
            "first_seed": str(first_seed),
            "brain": "proxy-vs-ai",
            "difficulty_rotation": None,
            "proxy": {
                "seat": 0,
                "rotate": True,
                "difficulty": difficulty,
                "start": "peace",
                "version": proxy_version,
                "opening": None,
            },
            "proxy_version": proxy_version,
            "strategies": [],
            "strategy_matchups": False,
            "safety_cap": 600,
            "turn_limit": None,
            "first_setup": first_setup,
        },
        "games": games,
    }


def make_checkpoint_json(
    checkpoint_id: str,
    title: str,
    outcomes_and_scores: list[tuple[str, int]],
    *,
    revision: int = 1,
    seat: int = 0,
    faction: str = "Athens",
    state_hash: str = "abc123",
    difficulty: str = "Hard",
    run_ids: list[int] | None = None,
    runs_declared: int | None = None,
) -> dict:
    ids = run_ids if run_ids is not None else list(range(len(outcomes_and_scores)))
    return {
        "version": 1,
        "scenario": {
            "id": checkpoint_id,
            "revision": revision,
            "title": title,
            "seat": seat,
            "faction": faction,
            "state_hash": state_hash,
        },
        "difficulty": difficulty,
        "runs": len(outcomes_and_scores) if runs_declared is None else runs_declared,
        "results": [
            {
                "run": run_id,
                "seed": str(1000 + run_id),
                "outcome": outcome,
                "score": score,
                "reason": outcome,
                "ended_turn": 150,
            }
            for run_id, (outcome, score) in zip(ids, outcomes_and_scores)
        ],
    }


class HumanBenchTest(unittest.TestCase):
    def test_manifest_entries_exist_and_match_ids(self) -> None:
        manifest = hb.load_manifest(hb.DEFAULT_MANIFEST)
        self.assertGreaterEqual(len(manifest["checkpoints"]), 8)
        smoke = hb.load_manifest(hb.DEFAULT_MANIFEST, smoke_only=True)
        self.assertGreaterEqual(len(smoke["checkpoints"]), 2)
        seen_ids = set()
        for cp in manifest["checkpoints"]:
            cid = cp["id"]
            self.assertNotIn(cid, seen_ids)
            seen_ids.add(cid)
            self.assertIn(cp["category"], ("stop_leader", "defense", "timing_push"))
            self.assertIn(cp["split"], ("train", "held_out"))
            scenario_path = hb.REPO_ROOT / cp["path"]
            self.assertTrue(scenario_path.is_file(), f"Missing scenario file: {scenario_path}")
            payload = json.loads(scenario_path.read_text(encoding="utf-8"))
            self.assertEqual(payload.get("id"), cid)

    def test_proxy_single_arm_metrics(self) -> None:
        games = {
            1: make_proxy_game(1, proxy_seat=0, winner_seat=0, turns=120, proxy_alive=True),
            2: make_proxy_game(2, proxy_seat=1, winner_seat=3, turns=160, proxy_alive=False),
            3: make_proxy_game(3, proxy_seat=2, winner_seat=4, turns=180, proxy_alive=True),
            4: make_proxy_game(4, proxy_seat=3, winner_seat=None, outcome="stalled", turns=600, proxy_alive=True),
            5: make_proxy_game(5, proxy_seat=4, winner_seat=None, panic="boom"),
        }
        summary = hb.summarize_proxy_arm(games)
        self.assertEqual(summary["total_games"], 5)
        self.assertEqual(summary["scored"], 4)
        self.assertEqual(summary["panics"], 1)
        self.assertEqual(summary["stalls"], 1)
        self.assertEqual(summary["proxy_wins"], 1)
        self.assertEqual(summary["hard_stops"], 2)
        self.assertAlmostEqual(summary["proxy_win_rate"], 0.25)
        self.assertAlmostEqual(summary["hard_stop_rate"], 0.50)
        self.assertAlmostEqual(summary["proxy_survival_rate"], 0.75)
        self.assertEqual(summary["proxy_median_win_turn"], 120.0)
        self.assertEqual(summary["hard_median_win_turn"], 170.0)

    def test_proxy_paired_comparison_and_mcnemar(self) -> None:
        base = {
            i: make_proxy_game(i, proxy_seat=i % 8, winner_seat=i % 8, turns=130)
            for i in range(1, 7)
        }
        cand = {
            i: make_proxy_game(i, proxy_seat=i % 8, winner_seat=(i + 1) % 8, turns=150, proxy_alive=False)
            for i in range(1, 7)
        }
        comp = hb.compare_proxy_arms(base, cand)
        self.assertEqual(comp["paired_scored"], 6)
        self.assertTrue(comp["gate_valid"])
        self.assertEqual(comp["gate_verdict"], "OK")
        self.assertAlmostEqual(comp["hard_stop_delta_pp"], 100.0)
        self.assertAlmostEqual(comp["proxy_wr_delta_pp"], -100.0)
        self.assertEqual(comp["hard_stop_flips"]["gained"], 6)
        self.assertEqual(comp["hard_stop_flips"]["lost"], 0)
        self.assertAlmostEqual(comp["hard_stop_flips"]["mcnemar_p"], 0.03125)

    def test_candidate_panic_uses_identical_valid_pair_population_and_fails_gate(self) -> None:
        # Seed 1: baseline Proxy win, candidate panics.
        # Seed 2: identical Hard win in both arms.
        # On the valid pair set (seed 2 only), both arms have 1/1 Hard stop -> 0.0 pp delta,
        # while the candidate panic explicitly marks the gate FAIL.
        base = {
            1: make_proxy_game(1, proxy_seat=0, winner_seat=0, turns=120),
            2: make_proxy_game(2, proxy_seat=1, winner_seat=2, turns=150),
        }
        cand = {
            1: make_proxy_game(1, proxy_seat=0, winner_seat=None, panic="candidate crash"),
            2: make_proxy_game(2, proxy_seat=1, winner_seat=2, turns=150),
        }
        comp = hb.compare_proxy_arms(base, cand)
        self.assertEqual(comp["paired_scored"], 1)
        self.assertEqual(comp["base_panics"], 0)
        self.assertEqual(comp["cand_panics"], 1)
        self.assertFalse(comp["gate_valid"])
        self.assertEqual(comp["gate_verdict"], "FAIL")
        self.assertAlmostEqual(comp["hard_stop_delta_pp"], 0.0)
        self.assertAlmostEqual(comp["proxy_wr_delta_pp"], 0.0)
        self.assertEqual(comp["hard_stop_flips"]["gained"], 0)
        self.assertEqual(comp["hard_stop_flips"]["lost"], 0)
        # Descriptive per-arm rates remain available separately.
        self.assertAlmostEqual(comp["baseline_descriptive"]["hard_stop_rate"], 0.5)
        self.assertAlmostEqual(comp["candidate_descriptive"]["hard_stop_rate"], 1.0)
        md = hb.render_markdown({"proxy": comp}, baseline_label="base", candidate_label="cand")
        self.assertIn("**Gate status: FAIL**", md)
        self.assertIn("+0.0 pp", md)
        self.assertIn("Descriptive per-arm rates", md)

    def test_proxy_paired_rejects_seed_seat_and_protocol_mismatches(self) -> None:
        base = {1: make_proxy_game(1, proxy_seat=0, winner_seat=0, proxy_version=7)}
        cand_seed = {2: make_proxy_game(2, proxy_seat=0, winner_seat=1, proxy_version=7)}
        with self.assertRaisesRegex(ValueError, "Unpaired proxy seeds"):
            hb.compare_proxy_arms(base, cand_seed)

        cand_seat = {1: make_proxy_game(1, proxy_seat=1, winner_seat=0, proxy_version=7)}
        with self.assertRaisesRegex(ValueError, "proxy seat mismatch"):
            hb.compare_proxy_arms(base, cand_seat)

        # Same seed, different Proxy version (v5 vs v7) must be rejected.
        cand_ver = {1: make_proxy_game(1, proxy_seat=0, winner_seat=1, proxy_version=5)}
        with self.assertRaisesRegex(ValueError, "proxy protocol/identity mismatch"):
            hb.compare_proxy_arms(base, cand_ver)

        # Offline loader + run metadata validation rejects protocol mismatch and missing planned seeds.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b_file = root / "base.json"
            c_file = root / "cand.json"
            b_file.write_text(json.dumps(make_proxy_payload(
                [make_proxy_game(1, 0, 0, proxy_version=7)], first_seed=1, proxy_version=7
            )))
            c_file.write_text(json.dumps(make_proxy_payload(
                [make_proxy_game(1, 0, 1, proxy_version=5)], first_seed=1, proxy_version=5
            )))
            b_run = hb.load_proxy_run(b_file)
            c_run = hb.load_proxy_run(c_file)
            with self.assertRaisesRegex(ValueError, "Proxy benchmark protocol mismatch"):
                hb.compare_proxy_arms(
                    b_run["games"],
                    c_run["games"],
                    base_protocol=b_run["protocol"],
                    cand_protocol=c_run["protocol"],
                    base_planned_seeds=b_run["planned_seeds"],
                    cand_planned_seeds=c_run["planned_seeds"],
                )

            incomplete = root / "incomplete.json"
            payload = make_proxy_payload([make_proxy_game(1, 0, 0)], first_seed=1)
            payload["meta"]["games"] = 2  # claims 2 planned games, only 1 present
            incomplete.write_text(json.dumps(payload))
            with self.assertRaisesRegex(ValueError, "Incomplete planned seed coverage"):
                hb.load_proxy_run(incomplete)

            # Real GameSetup mismatch: 48x32 with deals=True vs 64x40 with deals omitted (False).
            s_48_deals = root / "setup_48_deals.json"
            s_64_nodeals = root / "setup_64_nodeals.json"
            s_48_deals.write_text(json.dumps(make_proxy_payload(
                [make_proxy_game(1, 0, 0)], first_seed=1, width=48, height=32, deals=True
            )))
            s_64_nodeals.write_text(json.dumps(make_proxy_payload(
                [make_proxy_game(1, 0, 1)], first_seed=1, width=64, height=40, deals=False
            )))
            r1 = hb.load_proxy_run(s_48_deals)
            r2 = hb.load_proxy_run(s_64_nodeals)
            with self.assertRaisesRegex(ValueError, "Proxy benchmark protocol mismatch"):
                hb.compare_proxy_arms(
                    r1["games"],
                    r2["games"],
                    base_protocol=r1["protocol"],
                    cand_protocol=r2["protocol"],
                    base_planned_seeds=r1["planned_seeds"],
                    cand_planned_seeds=r2["planned_seeds"],
                )

    def test_checkpoints_reject_incomplete_duplicate_and_mismatched_pairs(self) -> None:
        manifest = {
            "version": 1,
            "categories": {},
            "checkpoints": [
                {"id": "cp-a", "path": "a.json", "category": "stop_leader", "split": "train"},
                {"id": "cp-b", "path": "b.json", "category": "defense", "split": "held_out"},
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b_dir = root / "base"
            c_dir = root / "cand"
            b_dir.mkdir()
            c_dir.mkdir()

            # 1. Missing checkpoint in both directories must fail (never silently skip).
            (b_dir / "cp-a-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-a", "A", [("Won", 400), ("Lost", 100)]
            )))
            (c_dir / "cp-a-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-a", "A", [("Won", 400), ("Won", 420)]
            )))
            with self.assertRaisesRegex(ValueError, "Missing checkpoint result file"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

            # 2. Duplicate run IDs must fail.
            (b_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "B", [("Won", 500), ("Lost", 200)], run_ids=[0, 0]
            )))
            (c_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "B", [("Won", 500), ("Won", 510)], run_ids=[0, 1]
            )))
            with self.assertRaisesRegex(ValueError, "duplicate run id 0"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

            # 3. Non-identical run sets (subset/superset) must fail rather than intersecting.
            (b_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "B", [("Won", 500), ("Lost", 200)], run_ids=[0, 1]
            )))
            (c_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "B", [("Won", 500)], run_ids=[0]
            )))
            with self.assertRaisesRegex(ValueError, "run sets differ"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

            # 4. Metadata mismatch (state_hash, revision, seat, or difficulty) must fail.
            (c_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "B", [("Won", 500), ("Won", 510)], state_hash="different_hash"
            )))
            with self.assertRaisesRegex(ValueError, "metadata mismatch"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

            (c_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "B", [("Won", 500), ("Won", 510)], difficulty="Normal"
            )))
            with self.assertRaisesRegex(ValueError, "requires Hard difficulty"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

    def test_checkpoints_unequal_runs_match_mcnemar_and_split_held_out(self) -> None:
        # 1 gain on a 1-run train checkpoint (+100 pp) + 3 losses on a 9-run held_out checkpoint (-33.3 pp).
        # Run-weighted pooled effect is -2/10 = -20.0 pp, matching flips +1/-3 (same sign as McNemar),
        # while the descriptive equal-weighted checkpoint average (+33.3 pp) is kept separate and
        # held_out vs train splits are reported distinctly.
        manifest = {
            "version": 1,
            "categories": {},
            "checkpoints": [
                {"id": "cp-train", "path": "t.json", "category": "stop_leader", "split": "train"},
                {"id": "cp-held", "path": "h.json", "category": "defense", "split": "held_out"},
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b_dir = root / "base"
            c_dir = root / "cand"
            b_dir.mkdir()
            c_dir.mkdir()
            (b_dir / "cp-train-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-train", "Train", [("Lost", 100)]
            )))
            (c_dir / "cp-train-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-train", "Train", [("Won", 400)]
            )))
            base_held = [("Won", 500)] * 6 + [("Lost", 200)] * 3
            cand_held = [("Won", 500)] * 3 + [("Lost", 200)] * 6
            (b_dir / "cp-held-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-held", "Held Out", base_held
            )))
            (c_dir / "cp-held-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-held", "Held Out", cand_held
            )))

            comp = hb.compare_checkpoint_arms(b_dir, c_dir, manifest)
            self.assertEqual(comp["total_paired_runs"], 10)
            self.assertEqual(comp["total_base_wins"], 6)
            self.assertEqual(comp["total_cand_wins"], 4)
            self.assertAlmostEqual(comp["win_delta_pp"], -20.0)
            self.assertEqual(comp["flips"]["gained"], 1)
            self.assertEqual(comp["flips"]["lost"], 3)
            # Headline delta and net flips agree in sign (both negative).
            self.assertLess(comp["win_delta_pp"], 0.0)
            self.assertLess(comp["flips"]["gained"] - comp["flips"]["lost"], 0)
            # Descriptive equal-weighted average is tracked separately.
            self.assertAlmostEqual(comp["checkpoint_mean_win_delta_pp"], (100.0 - 100.0 / 3.0) / 2.0)
            # held_out and train are reported separately.
            self.assertIn("held_out", comp["by_split"])
            self.assertIn("train", comp["by_split"])
            self.assertAlmostEqual(comp["by_split"]["held_out"]["win_delta_pp"], -100.0 / 3.0)
            self.assertEqual(comp["by_split"]["held_out"]["lost"], 3)
            self.assertAlmostEqual(comp["by_split"]["train"]["win_delta_pp"], 100.0)
            self.assertEqual(comp["by_split"]["train"]["gained"], 1)

            md = hb.render_markdown({"checkpoints": comp}, baseline_label="base", candidate_label="cand")
            self.assertIn("Run-weighted pooled hold/win rate", md)
            self.assertIn("-20.0 pp", md)
            self.assertIn("Descriptive equal-weighted checkpoint average", md)
            self.assertIn("| `held_out` |", md)
            self.assertIn("| `train` |", md)

    def test_checkpoints_paired_comparison_and_cli_report(self) -> None:
        manifest = {
            "version": 1,
            "categories": {},
            "checkpoints": [
                {"id": "cp-a", "path": "a.json", "category": "stop_leader", "split": "train"},
                {"id": "cp-b", "path": "b.json", "category": "defense", "split": "held_out"},
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b_dir = root / "base_cp"
            c_dir = root / "cand_cp"
            b_dir.mkdir()
            c_dir.mkdir()
            (b_dir / "cp-a-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-a", "Break Hold", [("Lost", 100), ("Lost", 120), ("Won", 400), ("Lost", 110)]
            )))
            (c_dir / "cp-a-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-a", "Break Hold", [("Won", 420), ("Won", 410), ("Won", 430), ("Lost", 130)]
            )))
            (b_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "Hold City", [("Won", 500), ("Lost", 200), ("Lost", 210), ("Lost", 190)]
            )))
            (c_dir / "cp-b-baseline.json").write_text(json.dumps(make_checkpoint_json(
                "cp-b", "Hold City", [("Won", 510), ("Won", 480), ("Won", 490), ("Won", 520)]
            )))

            comp = hb.compare_checkpoint_arms(b_dir, c_dir, manifest)
            self.assertEqual(comp["checkpoints_paired"], 2)
            self.assertEqual(comp["total_paired_runs"], 8)
            self.assertAlmostEqual(comp["pooled_base_win_rate"], 0.25)
            self.assertAlmostEqual(comp["pooled_cand_win_rate"], 0.875)
            self.assertAlmostEqual(comp["win_delta_pp"], 62.5)
            self.assertEqual(comp["flips"]["gained"], 5)
            self.assertEqual(comp["flips"]["lost"], 0)
            self.assertAlmostEqual(comp["flips"]["mcnemar_p"], 0.0625)

            # Test CLI `report` end-to-end with both proxy (with meta) and checkpoints.
            manifest_path = root / "manifest.json"
            manifest_path.write_text(json.dumps(manifest))
            p_base = root / "proxy_base.json"
            p_cand = root / "proxy_cand.json"
            p_base.write_text(json.dumps(make_proxy_payload([make_proxy_game(1, 0, 0)])))
            p_cand.write_text(json.dumps(make_proxy_payload([make_proxy_game(1, 0, 1)])))
            md_out = root / "report.md"
            json_out = root / "summary.json"

            rc = hb.main([
                "report",
                "--manifest", str(manifest_path),
                "--proxy-base", str(p_base),
                "--proxy-cand", str(p_cand),
                "--checkpoints-base", str(b_dir),
                "--checkpoints-cand", str(c_dir),
                "--baseline-label", "master",
                "--candidate-label", "cand",
                "--md", str(md_out),
                "--json", str(json_out),
            ])
            self.assertEqual(rc, 0)
            md_text = md_out.read_text(encoding="utf-8")
            self.assertIn("Proxy-vs-Hard Benchmark", md_text)
            self.assertIn("**Gate status: OK**", md_text)
            self.assertIn("Human-Playtest Checkpoint Suite", md_text)
            self.assertIn("+62.5 pp", md_text)
            parsed = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertIn("proxy", parsed)
            self.assertIn("checkpoints", parsed)

    def test_rejects_non_hard_proxy_opponents(self) -> None:
        base_g = make_proxy_game(1, 0, 0)
        cand_g = make_proxy_game(1, 0, 1)
        for g in (base_g, cand_g):
            for p in g["players"]:
                if p["id"] != 0:
                    p["difficulty"] = "Normal"
        with self.assertRaisesRegex(ValueError, "requires Hard opponents"):
            hb.compare_proxy_arms({1: base_g}, {1: cand_g})
        with self.assertRaisesRegex(ValueError, "requires Hard opponents"):
            hb.summarize_proxy_arm({1: base_g})

    def test_told_distinguishes_unassisted_plan_logs_and_rejects_missing_difficulty(self) -> None:
        manifest = {
            "schema": 1,
            "checkpoints": [
                {"id": "cp-a", "path": "x.json", "category": "defense", "split": "held_out", "smoke": True},
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            b_dir, c_dir = root / "base", root / "cand"
            b_dir.mkdir()
            c_dir.mkdir()
            # Unassisted `plan ...` tuple array in `told` must be accepted.
            base_payload = {
                "scenario": {"id": "cp-a", "title": "A", "revision": 1, "state_hash": "abc", "seat": 0, "faction": "Rome"},
                "difficulty": "Hard",
                "runs": 1,
                "results": [{
                    "run": 0, "seed": 100, "outcome": "lost", "score": 10,
                    "told": [[12, "plan Economy (Default)"], [20, "plan Campaign (Opportunity)"]],
                }],
            }
            cand_plan_only = {
                "scenario": {"id": "cp-a", "title": "A", "revision": 1, "state_hash": "abc", "seat": 0, "faction": "Rome"},
                "difficulty": "Hard",
                "runs": 1,
                "results": [{
                    "run": 0, "seed": 100, "outcome": "won", "score": 100,
                    "told": [[12, "plan Economy (Default)"]],
                }],
            }
            (b_dir / "cp-a-baseline.json").write_text(json.dumps(base_payload))
            (c_dir / "cp-a-baseline.json").write_text(json.dumps(cand_plan_only))
            comp = hb.compare_checkpoint_arms(b_dir, c_dir, manifest)
            self.assertEqual(comp["total_cand_wins"], 1)

            # Assisted `told ...` tuple entry must be rejected.
            cand_assisted = {
                "scenario": {"id": "cp-a", "title": "A", "revision": 1, "state_hash": "abc", "seat": 0, "faction": "Rome"},
                "difficulty": "Hard",
                "runs": 1,
                "results": [{
                    "run": 0, "seed": 100, "outcome": "won", "score": 100,
                    "told": [[12, "plan Economy (Default)"], [15, "told Capture(CityId(1))"]],
                }],
            }
            (c_dir / "cp-a-baseline.json").write_text(json.dumps(cand_assisted))
            with self.assertRaisesRegex(ValueError, "assisted 'told'"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

            # Missing or null difficulty must also be rejected.
            cand_no_diff = {
                "scenario": {"id": "cp-a", "title": "A", "revision": 1, "state_hash": "abc", "seat": 0, "faction": "Rome"},
                "runs": 1,
                "results": [{"run": 0, "seed": 100, "outcome": "won", "score": 100}],
            }
            (c_dir / "cp-a-baseline.json").write_text(json.dumps(cand_no_diff))
            with self.assertRaisesRegex(ValueError, "requires Hard difficulty"):
                hb.compare_checkpoint_arms(b_dir, c_dir, manifest)

    def test_discloses_discontinuous_and_sparse_seed_coverage(self) -> None:
        base = {1: make_proxy_game(1, 0, 0), 3: make_proxy_game(3, 1, 0)}
        cand = {1: make_proxy_game(1, 0, 1), 3: make_proxy_game(3, 1, 1)}
        comp = hb.compare_proxy_arms(base, cand)
        self.assertFalse(comp["seed_coverage_contiguous"])
        self.assertEqual(comp["missing_seed_gaps"], 1)
        self.assertEqual(comp["missing_seed_sample"], [2])
        md = hb.render_markdown({"proxy": comp}, baseline_label="base", candidate_label="cand")
        self.assertIn("discontinuous seed coverage", md)
        self.assertIn("[2]", md)

        # Single-arm Markdown also discloses discontinuous seed coverage.
        single = hb.summarize_proxy_arm(base)
        single_md = hb.render_markdown({"proxy": single}, baseline_label="base")
        self.assertIn("discontinuous seed coverage", single_md)

        # Sparse seeds (1 and 1_000_000_000) must work in O(1) memory without allocating the range.
        sparse_base = {1: make_proxy_game(1, 0, 0), 1_000_000_000: make_proxy_game(1_000_000_000, 1, 0)}
        sparse_cand = {1: make_proxy_game(1, 0, 1), 1_000_000_000: make_proxy_game(1_000_000_000, 1, 1)}
        sparse_comp = hb.compare_proxy_arms(sparse_base, sparse_cand)
        self.assertFalse(sparse_comp["seed_coverage_contiguous"])
        self.assertEqual(sparse_comp["missing_seed_gaps"], 999_999_998)
        self.assertEqual(sparse_comp["missing_seed_sample"], list(range(2, 12)))

    def test_rejects_mixed_opponent_treatment_across_shards_but_allows_arm_treatment_change(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            mixed_dir = root / "mixed_cand"
            mixed_dir.mkdir()
            g1 = make_proxy_game(1, 0, 0)
            g2 = make_proxy_game(2, 1, 0)
            for p in g2["players"]:
                if p["id"] != 1:
                    p["brain"] = "hard-v2-handoff:standard"
            p1 = make_proxy_payload([g1], first_seed=1)
            p1["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--seed", "1", "--games", "1"]
            p2 = make_proxy_payload([g2], first_seed=2)
            p2["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--hard-v2-handoff", "--seed", "2", "--games", "1"]
            (mixed_dir / "shard_0.json").write_text(json.dumps(p1))
            (mixed_dir / "shard_1.json").write_text(json.dumps(p2))

            with self.assertRaisesRegex(ValueError, "Inconsistent opponent treatment across shards"):
                hb.load_proxy_run(mixed_dir)

            # Intentional baseline (plain Hard) vs candidate (all shards --hard-v2-handoff) is allowed.
            base_dir = root / "base"
            cand_dir = root / "cand"
            base_dir.mkdir()
            cand_dir.mkdir()
            b1 = make_proxy_payload([make_proxy_game(1, 0, 0)], first_seed=1)
            b1["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--seed", "1", "--games", "1"]
            c1_g = make_proxy_game(1, 0, 1)
            for p in c1_g["players"]:
                if p["id"] != 0:
                    p["brain"] = "hard-v2-handoff:standard"
            c1 = make_proxy_payload([c1_g], first_seed=1)
            c1["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--hard-v2-handoff", "--seed", "1", "--games", "1"]
            (base_dir / "shard_0.json").write_text(json.dumps(b1))
            (cand_dir / "shard_0.json").write_text(json.dumps(c1))

            b_run = hb.load_proxy_run(base_dir)
            c_run = hb.load_proxy_run(cand_dir)
            comp = hb.compare_proxy_arms(
                b_run["games"], c_run["games"],
                base_protocol=b_run["protocol"], cand_protocol=c_run["protocol"],
                base_planned_seeds=b_run["planned_seeds"], cand_planned_seeds=c_run["planned_seeds"],
            )
            self.assertEqual(comp["gate_verdict"], "OK")
            self.assertAlmostEqual(comp["hard_stop_delta_pp"], 100.0)

            # Top-level resolved `ai_params` mismatch with identical CLI/name must fail.
            params_dir = root / "mixed_top_params"
            params_dir.mkdir()
            s1 = make_proxy_payload([make_proxy_game(1, 0, 0)], first_seed=1)
            s2 = make_proxy_payload([make_proxy_game(2, 1, 0)], first_seed=2)
            s1["meta"]["command"] = [
                "legatum-sim", "--proxy", "0", "--difficulty", "hard",
                "--ai-params", "/tmp/p.json", "--status-file", "/tmp/s1.json", "--seed", "1", "--games", "1",
            ]
            s2["meta"]["command"] = [
                "legatum-sim", "--proxy", "0", "--difficulty", "hard",
                "--ai-params", "/tmp/p.json", "--status-file", "/tmp/s2.json", "--seed", "2", "--games", "1",
            ]
            s1["ai_params"] = {"schema": 1, "name": "cand", "decisions": {"war_siege": 100}}
            s2["ai_params"] = {"schema": 1, "name": "cand", "decisions": {"war_siege": 200}}
            (params_dir / "shard_0.json").write_text(json.dumps(s1))
            (params_dir / "shard_1.json").write_text(json.dumps(s2))
            with self.assertRaisesRegex(ValueError, "Inconsistent opponent treatment across shards"):
                hb.load_proxy_run(params_dir)

            # Matching top-level `ai_params` with different `--status-file` paths must pass.
            s2["ai_params"] = {"schema": 1, "name": "cand", "decisions": {"war_siege": 100}}
            (params_dir / "shard_1.json").write_text(json.dumps(s2))
            ok_run = hb.load_proxy_run(params_dir)
            self.assertEqual(sorted(ok_run["games"]), [1, 2])



def _replay_row(salt: int, captures=(), losses=(), cities_t100: int | None = None) -> dict:
    row = {"salt": salt, "captures": [list(c) for c in captures], "losses": [list(c) for c in losses],
           "seat_cities": cities_t100 or 0}
    if cities_t100 is not None:
        row["seat_cities_at"] = {"100": cities_t100}
    return row


class HumanReplayTests(unittest.TestCase):
    def _write(self, d: Path, name: str, rows: list[dict]) -> None:
        d.mkdir(parents=True, exist_ok=True)
        (d / name).write_text("".join(json.dumps(r) + "\n" for r in rows))

    def _games(self) -> list[dict]:
        rec = {"first_capture": 25, "victim": 3, "war_on_victim": 20}
        return [{"id": "g", "split": "train", "recorded": rec}]

    def test_replay_fails_when_recorded_conquest_lands_more_often(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            n = 40
            for arm, hit in (("base", 2), ("cand", 30)):
                d = root / arm
                self._write(d, "g.hybrid.jsonl", [_replay_row(s, losses=[(50, 3, 1, "x")]) for s in range(n)])
                # Captured on T30: inside the recorded capture (25) + 10 grace turns.
                self._write(d, "g.storm.jsonl", [
                    _replay_row(s, captures=[(30, 3, 4, "y")] if s < hit else []) for s in range(n)
                ])
                self._write(d, "g.race.jsonl", [_replay_row(s, cities_t100=6) for s in range(n)])
            summary = hb.human_replay.summarize(root / "base", root / "cand", self._games())
            fails = hb.human_replay.verdict(summary)
            self.assertEqual(len(fails), 1)
            self.assertIn("storm conquest", fails[0])
            # A capture after the grace window does not count as the conquest landing.
            late = hb.human_replay.run_metrics(_replay_row(0, captures=[(36, 3, 4, "y")]), "storm",
                                                {"first_capture": 25})
            self.assertEqual(late["conquest"], 0.0)
            self.assertEqual(hb.gate({"replay": summary}), fails)

    def test_replay_passes_identical_arms_and_flags_fewer_race_cities(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for arm, cities in (("base", 6), ("cand", 5)):
                d = root / arm
                self._write(d, "g.hybrid.jsonl", [_replay_row(s) for s in range(20)])
                self._write(d, "g.storm.jsonl", [_replay_row(s) for s in range(20)])
                self._write(d, "g.race.jsonl", [_replay_row(s, cities_t100=cities) for s in range(20)])
            same = hb.human_replay.summarize(root / "base", root / "base", self._games())
            self.assertEqual(hb.human_replay.verdict(same), [])
            fewer = hb.human_replay.summarize(root / "base", root / "cand", self._games())
            fails = hb.human_replay.verdict(fewer)
            self.assertEqual(len(fails), 1)
            self.assertIn("race cities", fails[0])

    def test_checkpoint_category_regression_fails_gate(self) -> None:
        roll = {"gained": 0, "lost": 8, "mcnemar_p": hb.mcnemar_two_sided_p(0, 8)}
        report = {"checkpoints": {"flips": {"gained": 4, "lost": 4, "mcnemar_p": 1.0},
                                  "by_category": {"defense": roll}}}
        fails = hb.gate(report)
        self.assertEqual(len(fails), 1)
        self.assertIn("category defense", fails[0])
        self.assertEqual(hb.gate_text(report, paired=False).split(" (")[0], "Gate: no verdict")

    def test_checked_in_games_are_anonymised_orders_only(self) -> None:
        games = hb.human_replay.load_games(hb.DEFAULT_GAMES, category=None)
        self.assertGreaterEqual(sum(g["recorded"]["faction"] == "Rome" for g in games), 2)
        self.assertIn("held_out", {g["split"] for g in games})
        for g in games:
            raw = g["file"].read_text(encoding="utf-8")
            data = json.loads(raw)
            self.assertEqual(set(data), {"format", "version", "id", "seat", "recorded", "state", "turns"})
            for turn in data["turns"]:
                self.assertEqual(set(turn), {"turn", "orders", "seat"})
            state = json.loads(__import__("gzip").decompress(
                __import__("base64").b64decode(data["state"]["data"])).decode("utf-8"))
            seat = int(data["seat"])
            self.assertTrue(state["players"][seat]["alive"], f"{g['id']}: subject seat {seat} must be alive")
            seat_cities = sum(1 for c in state["cities"].values() if c["owner"] == seat)
            self.assertGreaterEqual(seat_cities, 1, f"{g['id']}: subject seat {seat} must own at least 1 city")
            self.assertGreaterEqual(len(data["turns"]), 1, f"{g['id']}: fixture must have recorded turns")
            names = {p["name"] for p in state["players"]} | {p["name"] for p in state["setup"]["players"]}
            for name in names:
                self.assertRegex(name, r"^(Player|AI) \d+$")
            text = raw + json.dumps(state)
            for needle in ("web-", "@", "/Users/", "/home/", "http", "coach"):
                self.assertNotIn(needle, text, f"{g['id']}: {needle!r}")


if __name__ == "__main__":
    unittest.main()
