"""Tests for ablate_report.py: the rule table, the verdict words and every rule's first-applies cell.

  python3 -I tools/sim/test_ablate_report.py
"""

import gzip
import importlib.util
import json
import os
import tempfile
import types
import unittest
from unittest.mock import patch

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ablate_report", os.path.join(HERE, "ablate_report.py"))
ar = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ar)


def games_for(faction):
    """Two games with the faction seated at id 0 and the telemetry every cell reads."""
    out = {}
    for seed, goal in ((1, 90), (2, None)):
        telemetry = {
            "research_turns": {"0": {"IronWorking": 40 + seed}},
            "faction_goal_turns": {"0": goal} if goal else {},
            "germany_project_city_turns": {"Gold": seed},
            "celts_razes": {"0": seed},
            "era_entries": {"0": {"2": 60 + seed}},
        }
        out[seed] = {"players": [{"id": 0, "faction": faction, "won": False}], "telemetry": telemetry}
    return out


class RuleTable(unittest.TestCase):
    def test_every_faction_has_a_goal_and_the_names_are_unique(self):
        rows = ar.rule_table()
        names = [n for n, _, _ in rows]
        self.assertEqual(len(names), len(set(names)))
        for faction in ar.FACTION_NAMES:
            kinds = [k for n, f, k in rows if f == faction]
            self.assertTrue(kinds, faction)
            self.assertIn(f"{faction}_goal" if faction != "switzerland" else "swiss_goal", [n for n, f, _ in rows if f == faction])
        self.assertEqual({k for _, _, k in rows}, {"strength", "drawback"})

    def test_germany_has_the_current_rules(self):
        germany = [n for n, f, _ in ar.rule_table() if f == "germany"]
        self.assertEqual(
            germany,
            ["germany_ruhr_production", "germany_industry_food", "germany_double_supply", "germany_industry_projects", "germany_goal", "germany_panzer"],
        )


class Verdicts(unittest.TestCase):
    def test_strength(self):
        self.assertEqual(ar.verdict("strength", -2.0, -3.0, -1.0), "pays")
        self.assertEqual(ar.verdict("strength", 2.0, 1.0, 3.0), "backwards")
        self.assertEqual(ar.verdict("strength", -0.4, -1.3, 0.5), "dead")
        self.assertEqual(ar.verdict("strength", -1.5, -3.0, 0.2), "inconclusive")

    def test_drawback(self):
        self.assertEqual(ar.verdict("drawback", 3.4, 2.2, 4.6), "pays")
        self.assertEqual(ar.verdict("drawback", -3.0, -4.0, -1.0), "backwards")
        self.assertEqual(ar.verdict("drawback", 0.2, -0.6, 1.0), "dead")


class FirstApplies(unittest.TestCase):
    def test_every_rule_has_a_cell_without_raising(self):
        for name, faction, _ in ar.rule_table():
            cell = ar.first_applies(name, games_for(ar.FACTION_NAMES[faction]), ar.FACTION_NAMES[faction])
            self.assertTrue(cell, name)

    def test_the_foundry_cell_reads_iron_working(self):
        cell = ar.first_applies("germany_ruhr_production", games_for("Germany"), "Germany")
        self.assertIn("Iron Working", cell)
        self.assertIn("T42", cell)  # median of 41 and 43


class GermanGrowth(unittest.TestCase):
    def test_samples_city_count_and_population_only_when_both_exist(self):
        games = games_for("Germany")
        games[1]["telemetry"]["empire_flow"] = {"0": {
            "city_count_by_turn": {"60": 2, "120": 4},
            "population_by_turn": {"60": 5, "120": 13},
        }}
        games[2]["telemetry"]["empire_flow"] = {"0": {
            "city_count_by_turn": {"60": 4},
            "population_by_turn": {"60": 9},
        }}
        self.assertEqual(ar.german_growth(games), {60: (2, 3, 7), 120: (1, 4, 13)})


class ReportCli(unittest.TestCase):
    def test_larger_census_game_count_is_numeric_for_report_formatting(self):
        argv = ["ablate_report.py", "report", "--faction", "germany", "--control", "control",
                "--arm", "germany_industry_food=off", "--out", "report.md", "--games", "16384"]
        with patch("sys.argv", argv), patch.object(ar, "report") as report:
            ar.main()
        self.assertEqual(report.call_args.args[0].games, 16384)


def write_run(root, name, germany_wins):
    """A cloud run with one slice: one game per seed, Germany at seat 0, winning on the given seeds."""
    games = [{"seed": str(seed), "winner_players": [0] if seed in germany_wins else [1],
              "players": [{"id": 0, "faction": "Germany"}, {"id": 1, "faction": "Rome"}],
              "telemetry": {"faction_goal_turns": {}}}
             for seed in range(1, 11)]
    out = os.path.join(root, name, "slice-0", "out")
    os.makedirs(out)
    with gzip.open(os.path.join(out, "report-s0.json.gz"), "wt") as f:
        json.dump({"meta": {}, "summary": {}, "games": games}, f)
    with open(os.path.join(out, "status.json"), "w") as f:
        json.dump({"state": "done"}, f)
    return os.path.join(root, name)


class Report(unittest.TestCase):
    def test_runs_with_no_seed_in_common_cannot_be_paired(self):
        census = ar.census()
        with tempfile.TemporaryDirectory() as root:
            control = census.load(write_run(root, "control", {1}))
            other = {str(int(seed) + 100): game for seed, game in control.items()}
            with self.assertRaises(ValueError):
                census.paired(control, other, "Germany")

    def test_writes_the_report_from_two_runs_with_the_census_helpers(self):
        self.assertTrue(os.path.exists(ar.CENSUS), ar.CENSUS)
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", {1, 2, 3, 4, 5, 6})
            off = write_run(root, "off", set())
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(faction="germany", control=control, arm=[f"germany_goal={off}"],
                                         out=out, commit="abc", seed=1, games=10, date="2026-12-02")
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        self.assertIn("| `germany_goal` | strength | 60.00% to 0.00% | -60.00 [", text)
        self.assertIn("10 paired seats, 10 games", text)

    def test_the_paired_interval_brackets_the_difference(self):
        c = ar.census()
        with tempfile.TemporaryDirectory() as root:
            control, off = c.load(write_run(root, "control", {1, 2, 3, 4, 5, 6})), c.load(write_run(root, "off", set()))
        self.assertEqual(c.rate(control, "Germany"), (0.6, 10))
        delta, (lo, hi), n = c.paired(control, off, "Germany")
        self.assertEqual((round(delta, 6), n), (-60.0, 10))
        self.assertLessEqual(lo, delta)
        self.assertLessEqual(delta, hi)
        self.assertLess(hi, 0)


if __name__ == "__main__":
    unittest.main()
