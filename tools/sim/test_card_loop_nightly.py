"""Tests for the card loop nightly: the shared split, contamination marks and score-only lookups. No simulation."""
import importlib.util
import json
import os
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    "card_loop_nightly", Path(__file__).with_name("card_loop_nightly.py")
)
nightly = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nightly)

SPLIT = {"train": ["mongols-ride-to-dyrrachium"], "held_out": ["germany-defend-essen"]}


class CardLoopNightlyTest(unittest.TestCase):
    def test_reads_the_scenario_gate_split(self):
        self.assertEqual(nightly.SPLIT.relative_to(nightly.ROOT).as_posix(),
                         "docs/sim-results/scenario-gate/split.json")
        split = nightly.load_split()
        lab = {p.stem for p in (nightly.ROOT / "scenarios/lab").glob("*.json")}
        self.assertTrue(lab <= set(split["train"]) | set(split["held_out"]),
                        "every Lab card must be in the scenario-gate split")

    def test_side(self):
        self.assertEqual(nightly.side("mongols-ride-to-dyrrachium", SPLIT), "train")
        self.assertEqual(nightly.side("germany-defend-essen", SPLIT), "held out")
        self.assertEqual(nightly.side("new-card", SPLIT), "not in split")

    def test_contaminated_runs_and_tasks_are_found_and_marked_once(self):
        with tempfile.TemporaryDirectory() as d:
            out = Path(d)
            for card in ("germany-defend-essen", "mongols-ride-to-dyrrachium"):
                (out / "runs/2026-11-09" / card).mkdir(parents=True)
            tasks = out / "tasks/2026-11-09"
            tasks.mkdir(parents=True)
            (tasks / "germany-defend-essen-t134.md").write_text("mode: write\n")
            (tasks / "mongols-ride-to-dyrrachium-t37.md").write_text("mode: write\n")
            dirty = nightly.contaminated(out, SPLIT)
            self.assertEqual([p.relative_to(out).as_posix() for p in dirty],
                             ["runs/2026-11-09/germany-defend-essen",
                              "tasks/2026-11-09/germany-defend-essen-t134.md"])
            nightly.mark_task(dirty[1])
            nightly.mark_task(dirty[1])
            text = dirty[1].read_text()
            self.assertEqual(text.count(nightly.CONTAMINATED), 1)
            self.assertTrue(text.endswith("mode: write\n"))

    def test_latest_search_takes_the_newest_day(self):
        with tempfile.TemporaryDirectory() as d:
            out = Path(d)
            for day, wins in (("2026-11-09", 50), ("2026-11-10", 40)):
                run = out / "runs" / day / "card-a"
                run.mkdir(parents=True)
                (run / "result.json").write_text(json.dumps({"line_fresh": {"wins": wins}}))
            (out / "tasks/2026-11-10").mkdir(parents=True)
            (out / "tasks/2026-11-10/card-a-t5.md").write_text("")
            res, task = nightly.latest_search(out, "card-a")
            self.assertEqual(res["line_fresh"]["wins"], 40)
            self.assertEqual(task.name, "card-a-t5.md")
            self.assertEqual(nightly.latest_search(out, "card-b"), (None, None))

    def test_task_prompt_uses_public_human_checkpoints(self):
        result = {
            "card": {"revision": 1},
            "hard": {"wins": 5, "n": 50, "score_sum": 100.0},
            "line_fresh": {"wins": 30, "n": 50, "score_sum": 400.0},
            "divergences": [{
                "turn": 12,
                "actor_text": "Warrior",
                "hard_order": "Hold",
                "line_order": "Attack",
                "choice": "Attack",
                "line_train_mean": 8.0,
                "without_train_mean": 4.0,
                "hard_passes": ["military"],
            }],
        }
        prompt = nightly.task_text(
            "mongols-ride-to-dyrrachium",
            result,
            "2026-12-08",
            nightly.ROOT / "docs/sim-results/card-loop/runs/2026-12-08/mongols-ride-to-dyrrachium/report.md",
        )
        self.assertIn("tools/sim/human_bench.py", prompt)
        self.assertNotIn("designer-seat", prompt)



class BinaryPathTest(unittest.TestCase):
    """The simulator is run from where cargo built it: CARGO_TARGET_DIR when set (relative to the repo root)."""

    def load(self, env):
        with patch.dict(os.environ, env, clear=False):
            if "CARGO_TARGET_DIR" not in env:
                os.environ.pop("CARGO_TARGET_DIR", None)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
        return module

    def test_default_target(self):
        self.assertEqual(self.load({}).BIN, nightly.ROOT / "target/release/legatum-sim")

    def test_absolute_cargo_target_dir(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.load({"CARGO_TARGET_DIR": d}).BIN, Path(d) / "release/legatum-sim")

    def test_relative_cargo_target_dir_is_under_the_repo_root(self):
        self.assertEqual(self.load({"CARGO_TARGET_DIR": "build/t1"}).BIN,
                         nightly.ROOT / "build/t1/release/legatum-sim")


if __name__ == "__main__":
    unittest.main()
