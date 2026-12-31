#!/usr/bin/env python3
"""Unit tests for tools/sim/human_bench.py and tools/sim/fixtures/human-checkpoints.json."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import human_bench as hb


class FixtureInputs(unittest.TestCase):
    manifest = {"checkpoints": [{"path": "scenarios/opening-race.json"}]}

    def run_arm(self, binary, out):
        hb._run_checkpoints_arm(Path(binary), out, self.manifest, runs=1, threads=1, ai_params=None)

    def test_each_simulator_expands_the_same_fixture(self):
        for candidate in (207, 208, 212):
            versions = {"base": 207, "cand": candidate}
            loaded = []

            def simulate(cmd, **kwargs):
                if cmd[2] == "--help":
                    self.assertEqual(kwargs["stderr"], subprocess.STDOUT)
                    return subprocess.CompletedProcess(cmd, 1, stdout="Usage: scenario [OPTIONS]\n  --fixture")
                self.assertTrue(kwargs["check"])
                self.assertIn("--fixture", cmd)
                doc = json.loads(Path(cmd[2]).read_text())
                from scenario import state_save_version
                marker = state_save_version(doc["state"], versions[cmd[0]])
                self.assertEqual(marker, "current")
                doc["state"]["data"] = json.loads(doc["state"]["data"])
                loaded.append(doc)

            with (
                self.subTest(candidate=candidate),
                tempfile.TemporaryDirectory() as tmp,
                mock.patch.object(hb.subprocess, "run", side_effect=simulate),
            ):
                for binary in versions:
                    self.run_arm(binary, Path(tmp) / binary)
                self.assertEqual([d["state"]["data"].pop("save_version") for d in loaded], [207, candidate])
                self.assertEqual(loaded[0], loaded[1])

    def test_incompatible_state_aborts_without_retry(self):
        help_result = subprocess.CompletedProcess([], 1, stdout="Usage: scenario --fixture")
        error = subprocess.CalledProcessError(1, ["sim", "scenario"], stderr="invalid saved game")
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(
            hb.subprocess, "run", side_effect=[help_result, error]
        ) as run:
            with self.assertRaises(subprocess.CalledProcessError):
                self.run_arm("sim", Path(tmp))
            self.assertTrue(run.call_args.kwargs["check"])
            self.assertEqual(run.call_count, 2)

    def test_legacy_simulator_uses_temporary_numeric_position(self):
        def read_position(cmd, **kwargs):
            if cmd[2] == "--help":
                return subprocess.CompletedProcess(cmd, 1, stdout="Usage: scenario --runs")
            self.assertNotIn("--fixture", cmd)
            position = Path(cmd[2])
            self.assertNotEqual(position, hb.REPO_ROOT / "scenarios/opening-race.json")
            data = json.loads(position.read_text())["state"]
            self.assertEqual(data["encoding"], "json")
            self.assertIsInstance(json.loads(data["data"])["save_version"], int)

        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(hb, "subprocess") as process:
            process.run.side_effect = read_position
            self.run_arm("sim", Path(tmp))
            self.assertEqual(process.run.call_count, 2)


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
    command: list[str] | None = None,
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
    meta: dict = {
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
    }
    if command is not None:
        meta["command"] = command
    return {
        "meta": meta,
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
        # Seed 2: identical Normal win in both arms.
        # On the valid pair set (seed 2 only), both arms have 1/1 Normal stop -> 0.0 pp delta,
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
            with self.assertRaisesRegex(ValueError, "requires Normal difficulty"):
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
            self.assertIn("Proxy-vs-Normal Benchmark", md_text)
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
        with self.assertRaisesRegex(ValueError, "requires Normal opponents"):
            hb.compare_proxy_arms({1: base_g}, {1: cand_g})
        with self.assertRaisesRegex(ValueError, "requires Normal opponents"):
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
            with self.assertRaisesRegex(ValueError, "requires Normal difficulty"):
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
                    p["brain"] = "scripted@standard"
            p1 = make_proxy_payload([g1], first_seed=1)
            p1["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--seed", "1", "--games", "1"]
            p2 = make_proxy_payload([g2], first_seed=2)
            p2["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--legacy-hard", "all", "--seed", "2", "--games", "1"]
            (mixed_dir / "shard_0.json").write_text(json.dumps(p1))
            (mixed_dir / "shard_1.json").write_text(json.dumps(p2))

            with self.assertRaisesRegex(ValueError, "Inconsistent opponent treatment across shards"):
                hb.load_proxy_run(mixed_dir)

            # Intentional baseline (plain Normal) vs candidate (all shards --legacy-hard) is allowed.
            base_dir = root / "base"
            cand_dir = root / "cand"
            base_dir.mkdir()
            cand_dir.mkdir()
            b1 = make_proxy_payload([make_proxy_game(1, 0, 0)], first_seed=1)
            b1["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--seed", "1", "--games", "1"]
            c1_g = make_proxy_game(1, 0, 1)
            for p in c1_g["players"]:
                if p["id"] != 0:
                    p["brain"] = "scripted@standard"
            c1 = make_proxy_payload([c1_g], first_seed=1)
            c1["meta"]["command"] = ["legatum-sim", "--proxy", "0", "--difficulty", "hard", "--legacy-hard", "all", "--seed", "1", "--games", "1"]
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

    def test_run_proxy_arm_selects_six_players_random_all_factions(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out_dir = Path(tmp) / "proxy"
            captured: list[list[str]] = []

            def fake_run(cmd: list[str], cwd: str, check: bool) -> None:
                captured.append(cmd)
                self.assertTrue(check)
                (out_dir / "2026-12-29-base-proxy.json").write_text("{}", encoding="utf-8")

            with mock.patch.object(hb.subprocess, "run", side_effect=fake_run):
                result = hb._run_proxy_arm(
                    Path("/fake/legatum-sim"),
                    out_dir,
                    label="base-proxy",
                    proxy_version=7,
                    games=16,
                    seed=1,
                    threads=4,
                    ai_params=None,
                )
            self.assertEqual(result.name, "2026-12-29-base-proxy.json")
            self.assertEqual(len(captured), 1)
            cmd = captured[0]
            self.assertIn("--random-all-factions", cmd)
            idx = cmd.index("--players")
            self.assertEqual(cmd[idx + 1], "6")
            self.assertNotIn("8", cmd)
            self.assertEqual(cmd[cmd.index("--proxy") + 1], "0")
            self.assertIn("--rotate-proxy", cmd)
            self.assertEqual(cmd[cmd.index("--proxy-version") + 1], "7")
            self.assertEqual(cmd[cmd.index("--difficulty") + 1], "hard")
            self.assertEqual(cmd[cmd.index("--games") + 1], "16")
            self.assertEqual(cmd[cmd.index("--seed") + 1], "1")

    def test_six_player_random_proxy_protocol_refusals_and_historical_reading(self) -> None:
        six_a = ["Egypt", "Rome", "Russia", "Inca", "Athens", "Sparta"]
        six_b = ["Egypt", "Rome", "Russia", "Inca", "Sparta", "Athens"]  # crossed lineup
        cmd_6p = [
            "legatum-sim", "--proxy", "0", "--rotate-proxy", "--proxy-version", "7",
            "--difficulty", "hard", "--players", "6", "--random-all-factions",
            "--games", "12", "--seed", "1",
        ]
        cmd_8p = [
            "legatum-sim", "--proxy", "0", "--rotate-proxy", "--proxy-version", "7",
            "--difficulty", "hard", "--players", "8", "--games", "12", "--seed", "1",
        ]

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # 1. Valid 6-player random-roster paired run across 2 full seat rotations (12 games).
            games_6p_base = [
                make_proxy_game(i, proxy_seat=(i - 1) % 6, winner_seat=(i % 6), factions=six_a)
                for i in range(1, 13)
            ]
            games_6p_cand = [
                make_proxy_game(i, proxy_seat=(i - 1) % 6, winner_seat=(i % 6), factions=six_a)
                for i in range(1, 13)
            ]
            f_6b = root / "base_6p.json"
            f_6c = root / "cand_6p.json"
            f_6b.write_text(json.dumps(make_proxy_payload(
                games_6p_base, first_seed=1, player_count=6, command=cmd_6p
            )))
            f_6c.write_text(json.dumps(make_proxy_payload(
                games_6p_cand, first_seed=1, player_count=6, command=cmd_6p
            )))
            r_6b = hb.load_proxy_run(f_6b)
            r_6c = hb.load_proxy_run(f_6c)
            self.assertTrue(r_6b["protocol"]["random_all_factions"])
            self.assertEqual(r_6b["protocol"]["first_setup"]["player_count"], 6)
            comp_6p = hb.compare_proxy_arms(
                r_6b["games"], r_6c["games"],
                base_protocol=r_6b["protocol"], cand_protocol=r_6c["protocol"],
                base_planned_seeds=r_6b["planned_seeds"], cand_planned_seeds=r_6c["planned_seeds"],
            )
            self.assertEqual(comp_6p["player_count"], 6)
            self.assertTrue(comp_6p["random_all_factions"])
            self.assertEqual(comp_6p["roster_type"], "random_all_factions")
            self.assertEqual(comp_6p["hard_stop_flips"]["gained"], 0)
            self.assertEqual(comp_6p["hard_stop_flips"]["lost"], 0)
            md_6p = hb.render_markdown({"proxy": comp_6p}, baseline_label="base", candidate_label="cand")
            self.assertIn("6 players, random full roster (--random-all-factions)", md_6p)
            self.assertIn("never compare rates across protocols", md_6p)

            # 2. Historical 8-seat file (including missing `command`) still loads and reports.
            games_8p = [
                make_proxy_game(i, proxy_seat=(i - 1) % 8, winner_seat=(i % 8))
                for i in range(1, 13)
            ]
            f_8_nocommand = root / "hist_8p.json"
            f_8_nocommand.write_text(json.dumps(make_proxy_payload(
                games_8p, first_seed=1, player_count=8, command=None
            )))
            r_8 = hb.load_proxy_run(f_8_nocommand)
            self.assertFalse(r_8["protocol"]["random_all_factions"])
            self.assertEqual(r_8["protocol"]["first_setup"]["player_count"], 8)
            single_8 = hb.summarize_proxy_arm(r_8["games"], protocol=r_8["protocol"])
            self.assertEqual(single_8["player_count"], 8)
            self.assertFalse(single_8["random_all_factions"])
            self.assertEqual(single_8["roster_type"], "legacy_default")
            md_8 = hb.render_markdown({"proxy": single_8}, baseline_label="hist-8p")
            self.assertIn("8 players, legacy default roster", md_8)
            self.assertIn("Historical protocol note", md_8)

            # 3. Refuse 6 against 8 (with metadata and without metadata).
            f_8_cmd = root / "cand_8p.json"
            f_8_cmd.write_text(json.dumps(make_proxy_payload(
                games_8p, first_seed=1, player_count=8, command=cmd_8p
            )))
            r_8_cmd = hb.load_proxy_run(f_8_cmd)
            with self.assertRaisesRegex(ValueError, "Proxy benchmark protocol mismatch"):
                hb.compare_proxy_arms(
                    r_6b["games"], r_8_cmd["games"],
                    base_protocol=r_6b["protocol"], cand_protocol=r_8_cmd["protocol"],
                    base_planned_seeds=r_6b["planned_seeds"], cand_planned_seeds=r_8_cmd["planned_seeds"],
                )
            with self.assertRaisesRegex(ValueError, "proxy protocol/identity mismatch"):
                hb.compare_proxy_arms(r_6b["games"], r_8_cmd["games"])

            # 4. Refuse 6-player random against 6-player non-random (missing flag in command).
            f_6_norand = root / "cand_6p_norand.json"
            f_6_norand.write_text(json.dumps(make_proxy_payload(
                games_6p_cand, first_seed=1, player_count=6,
                command=["legatum-sim", "--proxy", "0", "--players", "6"],
            )))
            r_6_norand = hb.load_proxy_run(f_6_norand)
            self.assertFalse(r_6_norand["protocol"]["random_all_factions"])
            with self.assertRaisesRegex(ValueError, "Proxy benchmark protocol mismatch"):
                hb.compare_proxy_arms(
                    r_6b["games"], r_6_norand["games"],
                    base_protocol=r_6b["protocol"], cand_protocol=r_6_norand["protocol"],
                    base_planned_seeds=r_6b["planned_seeds"], cand_planned_seeds=r_6_norand["planned_seeds"],
                )

            # 5. Refuse mixed shards within one arm (one random-all-factions, one not).
            mixed_dir = root / "mixed_proto_shards"
            mixed_dir.mkdir()
            (mixed_dir / "shard_0.json").write_text(json.dumps(make_proxy_payload(
                [make_proxy_game(1, 0, 1, factions=six_a)], first_seed=1, player_count=6, command=cmd_6p
            )))
            (mixed_dir / "shard_1.json").write_text(json.dumps(make_proxy_payload(
                [make_proxy_game(2, 1, 2, factions=six_a)], first_seed=2, player_count=6,
                command=["legatum-sim", "--proxy", "0", "--players", "6"],
            )))
            with self.assertRaisesRegex(ValueError, "Inconsistent proxy protocol across shards"):
                hb.load_proxy_run(mixed_dir)

            # 6. Refuse crossed lineup (same 6 seats and seeds, different faction order).
            games_6p_crossed_lineup = [
                make_proxy_game(i, proxy_seat=(i - 1) % 6, winner_seat=(i % 6), factions=six_b)
                for i in range(1, 13)
            ]
            f_6_crossed_lineup = root / "cand_6p_crossed_lineup.json"
            f_6_crossed_lineup.write_text(json.dumps(make_proxy_payload(
                games_6p_crossed_lineup, first_seed=1, player_count=6, command=cmd_6p
            )))
            r_6_cl = hb.load_proxy_run(f_6_crossed_lineup)
            with self.assertRaisesRegex(ValueError, "roster mismatch"):
                hb.compare_proxy_arms(
                    r_6b["games"], r_6_cl["games"],
                    base_protocol=r_6b["protocol"], cand_protocol=r_6_cl["protocol"],
                    base_planned_seeds=r_6b["planned_seeds"], cand_planned_seeds=r_6_cl["planned_seeds"],
                )

            # 7. Refuse crossed seed (shifted seed range).
            games_6p_crossed_seed = [
                make_proxy_game(i, proxy_seat=(i - 1) % 6, winner_seat=(i % 6), factions=six_a)
                for i in range(2, 14)
            ]
            f_6_crossed_seed = root / "cand_6p_crossed_seed.json"
            f_6_crossed_seed.write_text(json.dumps(make_proxy_payload(
                games_6p_crossed_seed, first_seed=2, player_count=6, command=cmd_6p
            )))
            r_6_cs = hb.load_proxy_run(f_6_crossed_seed)
            with self.assertRaisesRegex(ValueError, "Planned seed ranges differ"):
                hb.compare_proxy_arms(
                    r_6b["games"], r_6_cs["games"],
                    base_protocol=r_6b["protocol"], cand_protocol=r_6_cs["protocol"],
                    base_planned_seeds=r_6b["planned_seeds"], cand_planned_seeds=r_6_cs["planned_seeds"],
                )
            with self.assertRaisesRegex(ValueError, "Unpaired proxy seeds"):
                hb.compare_proxy_arms(r_6b["games"], r_6_cs["games"])

    def test_coverage_prints_parts_counts_split_smoke_and_proxy_protocol_above_gate(self) -> None:
        six = ["Egypt", "Rome", "Russia", "Inca", "Athens", "Sparta"]
        cmd_6p = [
            "legatum-sim", "--proxy", "0", "--rotate-proxy", "--proxy-version", "7",
            "--difficulty", "hard", "--players", "6", "--random-all-factions",
            "--games", "2", "--seed", "1",
        ]
        manifest = {
            "version": 1,
            "categories": {},
            "checkpoints": [
                {"id": "cp-t", "path": "t.json", "category": "stop_leader", "split": "train", "smoke": True},
                {"id": "cp-h", "path": "h.json", "category": "defense", "split": "held_out", "smoke": False},
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest_path = root / "manifest.json"
            manifest_path.write_text(json.dumps(manifest))

            p_base = root / "p_base.json"
            p_cand = root / "p_cand.json"
            games = [
                make_proxy_game(1, 0, 1, factions=six),
                make_proxy_game(2, 1, 2, factions=six),
            ]
            p_base.write_text(json.dumps(make_proxy_payload(games, first_seed=1, player_count=6, command=cmd_6p)))
            p_cand.write_text(json.dumps(make_proxy_payload(games, first_seed=1, player_count=6, command=cmd_6p)))

            # Case A: smoke + train + proxy-only partial run prints exact scope above Gate: PASS.
            md_partial = root / "partial.md"
            json_partial = root / "partial.json"
            rc = hb.main([
                "report",
                "--manifest", str(manifest_path),
                "--smoke",
                "--split", "train",
                "--proxy-base", str(p_base),
                "--proxy-cand", str(p_cand),
                "--md", str(md_partial),
                "--json", str(json_partial),
            ])
            self.assertEqual(rc, 0)
            text_p = md_partial.read_text(encoding="utf-8")
            self.assertIn("## Coverage", text_p)
            self.assertIn("`proxy` (1/3 parts; missing: `replay`, `checkpoints`; filtered)", text_p)
            self.assertIn("**Split:** `train` | **Smoke flag:** `yes` (selected on this invocation)", text_p)
            self.assertIn("2/2 game(s) (seeds `1..2`), protocol: `6 players, random full roster (--random-all-factions)`", text_p)
            self.assertLess(text_p.index("## Coverage"), text_p.index("Gate: PASS"))
            parsed_p = json.loads(json_partial.read_text(encoding="utf-8"))
            self.assertEqual(parsed_p["coverage"]["parts_run"], ["proxy"])
            self.assertEqual(parsed_p["coverage"]["parts_missing"], ["replay", "checkpoints"])
            self.assertTrue(parsed_p["coverage"]["smoke"])
            self.assertTrue(parsed_p["coverage"]["filtered"])
            self.assertEqual(parsed_p["coverage"]["split_filter"], "train")
            self.assertEqual(parsed_p["proxy"]["player_count"], 6)
            self.assertEqual(parsed_p["proxy"]["roster_type"], "random_all_factions")

            # Case B: full 3-part run (replay + checkpoints + 6p random proxy).
            cp_b, cp_c = root / "cp_b", root / "cp_c"
            cp_b.mkdir()
            cp_c.mkdir()
            for cid, title in (("cp-t", "Train"), ("cp-h", "Held")):
                (cp_b / f"{cid}-baseline.json").write_text(json.dumps(make_checkpoint_json(
                    cid, title, [("Won", 400), ("Lost", 100)]
                )))
                (cp_c / f"{cid}-baseline.json").write_text(json.dumps(make_checkpoint_json(
                    cid, title, [("Won", 400), ("Lost", 100)]
                )))

            games_manifest = root / "games_manifest.json"
            g_file = root / "g1.json"
            g_file.write_text(json.dumps({
                "format": "legatum-human-game",
                "id": "g1",
                "recorded": {"first_capture": 25, "victim": 3, "war_on_victim": 20},
            }))
            games_manifest.write_text(json.dumps({
                "games": [{"id": "g1", "path": "g1.json", "split": "train", "category": "early"}]
            }))
            rep_b, rep_c = root / "rep_b", root / "rep_c"
            for d in (rep_b, rep_c):
                d.mkdir()
                rows = "".join(json.dumps(_replay_row(s, cities_t100=6)) + "\n" for s in range(4))
                (d / "g1.hybrid.jsonl").write_text(rows)
                (d / "g1.storm.jsonl").write_text(rows)
                (d / "g1.race.jsonl").write_text(rows)

            md_full = root / "full.md"
            json_full = root / "full.json"
            rc_full = hb.main([
                "report",
                "--manifest", str(manifest_path),
                "--games", str(games_manifest),
                "--proxy-base", str(p_base),
                "--proxy-cand", str(p_cand),
                "--checkpoints-base", str(cp_b),
                "--checkpoints-cand", str(cp_c),
                "--replay-base", str(rep_b),
                "--replay-cand", str(rep_c),
                "--md", str(md_full),
                "--json", str(json_full),
            ])
            self.assertEqual(rc_full, 0)
            text_f = md_full.read_text(encoding="utf-8")
            self.assertIn("`replay`, `checkpoints`, `proxy` (3/3 parts)", text_f)
            self.assertIn("**Split:** `all` (`held_out`, `train`) | **Smoke flag:** `not set` (not verified from saved inputs)", text_f)
            self.assertIn("**Recorded games (replay):** 1 game(s) (splits: `train`), 4 runs/game-mode", text_f)
            self.assertIn("**Checkpoints:** 2 checkpoint(s) (splits: `held_out`, `train`), 4 run(s)", text_f)
            self.assertIn("**Proxy:** 2/2 game(s) (seeds `1..2`), protocol: `6 players, random full roster (--random-all-factions)`", text_f)
            self.assertLess(text_f.index("## Coverage"), text_f.index("Gate: PASS"))

            # Active --category and --ids filters must be shown and marked filtered (never full scope).
            md_filtered = root / "filtered.md"
            rc_filtered = hb.main([
                "report",
                "--manifest", str(manifest_path),
                "--games", str(games_manifest),
                "--category", "defense",
                "--ids", "cp-h",
                "--proxy-base", str(p_base),
                "--proxy-cand", str(p_cand),
                "--checkpoints-base", str(cp_b),
                "--checkpoints-cand", str(cp_c),
                "--replay-base", str(rep_b),
                "--replay-cand", str(rep_c),
                "--md", str(md_filtered),
            ])
            self.assertEqual(rc_filtered, 0)
            text_filt = md_filtered.read_text(encoding="utf-8")
            self.assertIn("`replay`, `checkpoints`, `proxy` (3/3 parts; filtered)", text_filt)
            self.assertIn("**Category:** `defense`", text_filt)
            self.assertIn("**IDs:** `cp-h`", text_filt)
            self.assertIn("**Smoke flag:** `not set` (not verified from saved inputs)", text_filt)

            # Run-mode coverage reports exact Smoke yes/no, and programmatic mixed coverage
            # counts only compared parts and labels baseline-only parts as not judged.
            run_cov = hb.build_coverage(
                {"proxy": hb.summarize_proxy_arm({1: games[0]}), "checkpoints": hb.compare_checkpoint_arms(cp_b, cp_c, manifest)},
                smoke=False,
                source="run",
            )
            run_cov_txt = hb.coverage_text(run_cov)
            self.assertIn("**Parts compared:** `checkpoints` (1/3 parts compared; baseline only, not judged: `proxy`; missing: `replay`)", run_cov_txt)
            self.assertIn("**Smoke:** `no`", run_cov_txt)
            self.assertIn("(baseline only, not judged)", run_cov_txt)

            # Case C: mixed paired/unpaired parts must be rejected before loading data
            # for ALL THREE omitted candidates (proxy, checkpoints, replay).
            for missing_part, args_mixed in (
                (
                    "proxy",
                    [
                        "report",
                        "--manifest", str(root / "nonexistent-manifest.json"),
                        "--proxy-base", str(root / "missing-proxy.json"),
                        "--checkpoints-base", str(cp_b),
                        "--checkpoints-cand", str(cp_c),
                        "--replay-base", str(rep_b),
                        "--replay-cand", str(rep_c),
                    ],
                ),
                (
                    "checkpoints",
                    [
                        "report",
                        "--manifest", str(root / "nonexistent-manifest.json"),
                        "--proxy-base", str(p_base),
                        "--proxy-cand", str(p_cand),
                        "--checkpoints-base", str(root / "missing-cp"),
                        "--replay-base", str(rep_b),
                        "--replay-cand", str(rep_c),
                    ],
                ),
                (
                    "replay",
                    [
                        "report",
                        "--manifest", str(root / "nonexistent-manifest.json"),
                        "--proxy-base", str(p_base),
                        "--proxy-cand", str(p_cand),
                        "--checkpoints-base", str(cp_b),
                        "--checkpoints-cand", str(cp_c),
                        "--replay-base", str(root / "missing-replay"),
                    ],
                ),
            ):
                with self.assertRaisesRegex(
                    ValueError,
                    rf"Cannot mix paired and single-arm parts.*baseline-only: {missing_part}",
                ):
                    hb.main(args_mixed)

            # Reject orphan candidate flags before loading any files.
            for orphan_args in (
                ["report", "--manifest", str(root / "nonexistent.json"), "--proxy-cand", str(root / "missing.json")],
                ["report", "--manifest", str(root / "nonexistent.json"), "--proxy-base", str(root / "missing.json"), "--checkpoints-cand", str(root / "missing")],
                ["report", "--manifest", str(root / "nonexistent.json"), "--checkpoints-base", str(root / "missing"), "--replay-cand", str(root / "missing")],
            ):
                with self.assertRaisesRegex(ValueError, "Orphan candidate flag"):
                    hb.main(orphan_args)

            # Single-arm-only multi-part report remains valid (no verdict).
            md_single = root / "single.md"
            rc_single = hb.main([
                "report",
                "--manifest", str(manifest_path),
                "--games", str(games_manifest),
                "--proxy-base", str(p_base),
                "--checkpoints-base", str(cp_b),
                "--replay-base", str(rep_b),
                "--md", str(md_single),
            ])
            self.assertEqual(rc_single, 0)
            text_s = md_single.read_text(encoding="utf-8")
            self.assertIn("`replay`, `checkpoints`, `proxy` (3/3 parts)", text_s)
            self.assertIn("Gate: no verdict", text_s)

            # Legitimate paired subset (checkpoints + proxy, no replay) remains valid.
            md_subset = root / "subset.md"
            rc_subset = hb.main([
                "report",
                "--manifest", str(manifest_path),
                "--proxy-base", str(p_base),
                "--proxy-cand", str(p_cand),
                "--checkpoints-base", str(cp_b),
                "--checkpoints-cand", str(cp_c),
                "--md", str(md_subset),
            ])
            self.assertEqual(rc_subset, 0)
            text_sub = md_subset.read_text(encoding="utf-8")
            self.assertIn("`checkpoints`, `proxy` (2/3 parts; missing: `replay`)", text_sub)
            self.assertIn("Gate: PASS", text_sub)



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
