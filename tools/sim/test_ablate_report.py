"""Tests for ablate_report.py and ablate.sh: rule table, verdicts, telemetry cells,
6-player random-all-factions validation, zero-appearance handling, failure cases, and dry-run plans.

  python3 -I tools/sim/test_ablate_report.py
"""

import gzip
import importlib.util
import json
import os
import subprocess
import tempfile
import types
import unittest
from unittest.mock import patch

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
ABLATE_SH = os.path.join(HERE, "ablate.sh")
spec = importlib.util.spec_from_file_location("ablate_report", os.path.join(HERE, "ablate_report.py"))
ar = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ar)

ALL_FACTIONS = list(ar.FACTION_NAMES.values())
NON_GERMANY_FACTIONS = [f for f in ALL_FACTIONS if f != "Germany"]


def lineup_for(seed, *, include_germany=True, players=6):
    """Deterministic distinct-faction lineup of `players` seats for synthetic tests."""
    if include_germany:
        others = [NON_GERMANY_FACTIONS[(seed + i) % len(NON_GERMANY_FACTIONS)] for i in range(players - 1)]
        factions = ["Germany", *others]
        rot = seed % players
        return factions[-rot:] + factions[:-rot] if rot else factions
    return [NON_GERMANY_FACTIONS[(seed + i) % len(NON_GERMANY_FACTIONS)] for i in range(players)]


def games_for(faction):
    """Two compliant 6-player games with the faction seated at id 0 and the telemetry every cell reads."""
    others = [f for f in ALL_FACTIONS if f != faction][:5]
    out = {}
    for seed, goal in ((1, 90), (2, None)):
        telemetry = {
            "research_turns": {"0": {"IronWorking": 40 + seed}},
            "faction_goal_turns": {"0": goal} if goal else {},
            "germany_project_city_turns": {"Gold": seed},
            "celts_razes": {"0": seed},
            "era_entries": {"0": {"2": 60 + seed}},
        }
        players = [{"id": 0, "faction": faction, "team": 0, "difficulty": "Hard", "won": False}]
        players += [
            {"id": i, "faction": fac, "team": i, "difficulty": "Hard", "won": False}
            for i, fac in enumerate(others, start=1)
        ]
        out[seed] = {"players": players, "telemetry": telemetry}
    return out


def make_slice_payload(
    *,
    seeds,
    germany_seeds=None,
    germany_wins=(),
    rule_off=None,
    players_count=6,
    random_all_factions=True,
    difficulty="hard",
    player_difficulty="Hard",
    extra_flags=(),
    commit="abc123456",
    deals=False,
    declared_games=None,
    meta_override=None,
    lineup_fn=None,
    panic_seeds=(),
    mirrored_seeds=(),
    setup_rules_off_override=None,
):
    """Build a synthetic legatum-sim report payload matching crates/sim/src/stats.rs::RunMeta."""
    seeds = list(seeds)
    first_seed = seeds[0]
    if germany_seeds is None:
        germany_seeds = set(seeds)
    else:
        germany_seeds = set(germany_seeds)
    germany_wins = set(germany_wins)
    panic_seeds = set(panic_seeds)
    mirrored_seeds = set(mirrored_seeds)

    games = []
    first_lineup = None
    for idx, seed in enumerate(seeds):
        if lineup_fn is not None:
            factions = list(lineup_fn(seed))
        else:
            factions = lineup_for(seed, include_germany=(seed in germany_seeds), players=players_count)
        if idx == 0:
            first_lineup = factions

        if seed in panic_seeds:
            games.append({
                "index": idx,
                "seed": str(seed),
                "outcome": "panic",
                "winner_players": [],
                "players": [],
                "panic": "synthetic panic",
            })
            continue

        germany_id = next((i for i, f in enumerate(factions) if f == "Germany"), None)
        if germany_id is not None and seed in germany_wins:
            winners = [germany_id]
        else:
            winners = [next(i for i in range(len(factions)) if i != germany_id)]

        game = {
            "index": idx,
            "seed": str(seed),
            "outcome": "victory",
            "winner_players": winners,
            "players": [
                {
                    "id": i,
                    "faction": fac,
                    "team": i,
                    "brain": "scripted",
                    "difficulty": player_difficulty,
                }
                for i, fac in enumerate(factions)
            ],
            "telemetry": {"faction_goal_turns": {}},
            "panic": None,
        }
        if seed in mirrored_seeds:
            game["mirrored"] = True
        games.append(game)

    cmd = ["target/release/legatum-sim"]
    if players_count is not None:
        cmd += ["--players", str(players_count)]
    if random_all_factions:
        cmd += ["--random-all-factions"]
    if difficulty is not None:
        cmd += ["--difficulty", difficulty]
    cmd += [
        "--games", str(declared_games if declared_games is not None else len(seeds)),
        "--seed", str(first_seed),
        "--threads", "4",
        "--label", f"ablate-germany-{rule_off or 'control'}",
        "--out-dir", "/tmp/sim-out",
    ]
    if deals:
        cmd.append("--deals")
    cmd.extend(extra_flags)
    if rule_off is not None:
        cmd += ["--rule-off", rule_off]

    rule_experiments = {}
    eff_rules_off = setup_rules_off_override if setup_rules_off_override is not None else (
        [rule_off] if rule_off is not None else []
    )
    if eff_rules_off:
        rule_experiments["faction_rules_off"] = list(eff_rules_off)

    first_setup = {
        "seed": str(first_seed),
        "width": 48,
        "height": 32,
        "players": [
            {
                "name": f"AI {i}",
                "faction": fac,
                "team": i,
                "is_human": False,
                "difficulty": player_difficulty,
            }
            for i, fac in enumerate(first_lineup)
        ],
    }
    if deals:
        first_setup["deals"] = True
    if rule_experiments:
        first_setup["rule_experiments"] = rule_experiments

    meta = {
        "label": f"ablate-germany-{rule_off or 'control'}",
        "date": "2026-12-29",
        "started_at": "2026-12-29T00:00:00Z",
        "games": declared_games if declared_games is not None else len(seeds),
        "first_seed": str(first_seed),
        "threads": 4,
        "brain": "scripted",
        "difficulty_rotation": None,
        "proxy": None,
        "proxy_version": None,
        "strategies": [],
        "strategy_matchups": False,
        "safety_cap": 600,
        "turn_limit": None,
        "determinism": False,
        "wall_ms": 100,
        "source": {"commit": commit, "worktree_dirty": False},
        "command": cmd,
        "first_setup": first_setup,
    }
    if deals:
        meta["deals"] = True
    if meta_override is not None:
        meta = meta_override(meta) if callable(meta_override) else meta_override

    return {"meta": meta, "summary": {}, "games": games}


def write_run(root, name, *, slices=None, **kwargs):
    """Write a synthetic run directory with one or more slices under <root>/<name>/slice-<i>/out/."""
    if slices is None:
        slices = [make_slice_payload(seeds=range(1, 11), **kwargs)]
    run_dir = os.path.join(root, name)
    for idx, payload in enumerate(slices):
        out = os.path.join(run_dir, f"slice-{idx}", "out")
        os.makedirs(out, exist_ok=True)
        with gzip.open(os.path.join(out, f"report-s{idx}.json.gz"), "wt") as f:
            json.dump(payload, f)
        with open(os.path.join(out, "status.json"), "w") as f:
            json.dump({"state": "done"}, f)
    return run_dir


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

    def test_zero_appearances_returns_na(self):
        self.assertEqual(ar.first_applies("germany_goal", {}, "Germany"), "n/a")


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

    def test_validate_subcommand_accepts_compliant_control_and_rejects_bad_control(self):
        with tempfile.TemporaryDirectory() as root:
            good = write_run(root, "good", germany_seeds={1, 3, 5, 7, 9}, germany_wins={1, 3})
            bad = write_run(root, "bad", players_count=8, germany_seeds={1, 3})
            with patch("sys.argv", ["ablate_report.py", "validate", "--control", good, "--seed", "1", "--games", "10"]):
                ar.main()
            with patch("sys.argv", ["ablate_report.py", "validate", "--control", bad, "--seed", "1", "--games", "10"]):
                with self.assertRaises(SystemExit) as ctx:
                    ar.main()
            self.assertIn("--players 6", str(ctx.exception))


class Report(unittest.TestCase):
    def test_runs_with_no_seed_in_common_cannot_be_paired(self):
        census = ar.census()
        with tempfile.TemporaryDirectory() as root:
            control = census.load(write_run(root, "control", germany_wins={1}))
            other = {str(int(seed) + 100): game for seed, game in control.items()}
            with self.assertRaises(ValueError):
                census.paired(control, other, "Germany")

    def test_report_counts_only_observed_appearances_in_six_player_random_runs(self):
        self.assertTrue(os.path.exists(ar.CENSUS), ar.CENSUS)
        observed = {1, 2, 4, 6, 8, 10}  # 6 of 10 games seat Germany
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", germany_seeds=observed, germany_wins={1, 2, 4, 6})
            off = write_run(root, "off", rule_off="germany_goal", germany_seeds=observed, germany_wins=set())
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany",
                control=control,
                arm=[f"germany_goal={off}"],
                out=out,
                commit="abc123456",
                seed=1,
                games=10,
                date="2026-12-29",
            )
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        # 4 wins out of 6 observed appearances = 66.67%, NOT 40.00% out of 10 games.
        self.assertIn("| `germany_goal` | strength | 66.67% to 0.00% | -66.67 [", text)
        self.assertIn("Germany observed in 6 of 10 games (60.0%).", text)
        self.assertIn("6 paired observed seats, 10 games", text)
        self.assertIn("six-empire Hard AI-only games", text)
        self.assertIn("`legatum-sim --players 6 --random-all-factions --difficulty hard`", text)
        self.assertNotIn("eight-empire", text)
        self.assertNotIn("--players 8", text)

    def test_multi_slice_compliant_runs_pair_cleanly(self):
        observed = {1, 3, 6, 8, 10}
        with tempfile.TemporaryDirectory() as root:
            control = write_run(
                root,
                "control",
                slices=[
                    make_slice_payload(seeds=range(1, 6), germany_seeds=observed, germany_wins={1, 3}),
                    make_slice_payload(seeds=range(6, 11), germany_seeds=observed, germany_wins={6}),
                ],
            )
            off = write_run(
                root,
                "off",
                slices=[
                    make_slice_payload(seeds=range(1, 11), rule_off="germany_goal", germany_seeds=observed, germany_wins=set()),
                ],
            )
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany", control=control, arm=[f"germany_goal={off}"],
                out=out, commit="abc123456", seed=1, games=10, date="2026-12-29",
            )
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        self.assertIn("60.00% to 0.00%", text)
        self.assertIn("5 paired observed seats, 10 games", text)

    def test_zero_appearances_is_handled_explicitly(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", germany_seeds=set(), germany_wins=set())
            off = write_run(root, "off", rule_off="germany_goal", germany_seeds=set(), germany_wins=set())
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany", control=control, arm=[f"germany_goal={off}"],
                out=out, commit="abc123456", seed=1, games=10, date="2026-12-29",
            )
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        self.assertIn("Germany observed in 0 of 10 games (0.0%; no observed appearances", text)
        self.assertIn("| `germany_goal` | strength | n/a (0 appearances) | n/a (0 paired seats) | n/a | **unobserved** |", text)
        self.assertIn("0 paired observed seats, 10 games", text)
        self.assertNotIn("0.00% to 0.00%", text)

    def test_the_paired_interval_brackets_the_difference(self):
        c = ar.census()
        with tempfile.TemporaryDirectory() as root:
            control_run = ar.load_run(
                write_run(root, "control", germany_wins={1, 2, 3, 4, 5, 6}),
                role="control",
                expected_seed=1,
                expected_games=10,
            )
            off_run = ar.load_run(
                write_run(root, "off", rule_off="germany_goal", germany_wins=set()),
                role="arm 'germany_goal'",
                expected_rule="germany_goal",
                expected_seed=1,
                expected_games=10,
            )
        self.assertEqual(c.rate(control_run.games, "Germany"), (0.6, 10))
        delta, (lo, hi), n = c.paired(control_run.games, off_run.games, "Germany")
        self.assertEqual((round(delta, 6), n), (-60.0, 10))
        self.assertLessEqual(lo, delta)
        self.assertLessEqual(delta, hi)
        self.assertLess(hi, 0)


class ValidationRejections(unittest.TestCase):
    def _assert_report_rejected(self, root, control, off, pattern, *, seed=1, games=10):
        out = os.path.join(root, "README.md")
        args = types.SimpleNamespace(
            faction="germany",
            control=control,
            arm=[f"germany_goal={off}"],
            out=out,
            commit="abc123456",
            seed=seed,
            games=games,
            date="2026-12-29",
        )
        with self.assertRaisesRegex(ValueError, pattern):
            ar.report(args)
        self.assertFalse(os.path.exists(out), "failed validation must not write a report")

    def test_rejects_empty_or_missing_metadata(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", meta_override={})
            off = write_run(root, "off", rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "missing or empty meta")

    def test_rejects_non_six_player_control(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", players_count=8)
            off = write_run(root, "off", rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "--players 6")

    def test_rejects_missing_random_all_factions(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", random_all_factions=False)
            off = write_run(root, "off", rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "--random-all-factions")

    def test_rejects_pinned_or_all_factions_control(self):
        with tempfile.TemporaryDirectory() as root:
            pinned = write_run(root, "pinned", extra_flags=("--include-faction", "germany"))
            off = write_run(root, "off", rule_off="germany_goal")
            self._assert_report_rejected(root, pinned, off, "--include-faction")

            cyclic = write_run(root, "cyclic", extra_flags=("--all-factions",))
            self._assert_report_rejected(root, cyclic, off, "--all-factions")

    def test_rejects_non_hard_difficulty(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", difficulty="normal", player_difficulty="Normal")
            off = write_run(root, "off", rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "--difficulty hard")

    def test_rejects_control_with_rule_off_or_arm_with_wrong_rule_off(self):
        with tempfile.TemporaryDirectory() as root:
            bad_control = write_run(root, "bad_control", rule_off="germany_goal")
            good_control = write_run(root, "good_control")
            good_off = write_run(root, "good_off", rule_off="germany_goal")
            wrong_off = write_run(root, "wrong_off", rule_off="germany_panzer")
            self._assert_report_rejected(root, bad_control, good_off, "--rule-off mismatch")
            self._assert_report_rejected(root, good_control, wrong_off, "--rule-off mismatch")

    def test_rejects_incomplete_or_panicked_slice(self):
        with tempfile.TemporaryDirectory() as root:
            truncated = write_run(root, "truncated", slices=[make_slice_payload(seeds=range(1, 9), declared_games=10)])
            panicked = write_run(root, "panicked", slices=[make_slice_payload(seeds=range(1, 11), panic_seeds={5})])
            gapped = write_run(
                root,
                "gapped",
                slices=[
                    make_slice_payload(seeds=range(1, 5)),
                    make_slice_payload(seeds=range(8, 12)),
                ],
            )
            off = write_run(root, "off", rule_off="germany_goal")
            self._assert_report_rejected(root, truncated, off, "incomplete slice")
            self._assert_report_rejected(root, panicked, off, "panicked")
            self._assert_report_rejected(root, gapped, off, "non-contiguous seed range", seed=None, games=None)

    def test_rejects_missing_pairs_between_control_and_arm(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", slices=[make_slice_payload(seeds=range(1, 11))])
            off = write_run(root, "off", slices=[make_slice_payload(seeds=range(1, 9), rule_off="germany_goal")])
            self._assert_report_rejected(root, control, off, "seed pair mismatch", seed=None, games=None)

    def test_rejects_mismatched_lineup_or_seat_assignment_on_shared_seed(self):
        def swapped_seed_3(seed):
            facs = lineup_for(seed, include_germany=True, players=6)
            if seed == 3:
                return [facs[1], facs[0], *facs[2:]]
            return facs

        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control")
            off = write_run(root, "off", rule_off="germany_goal", lineup_fn=swapped_seed_3)
            self._assert_report_rejected(root, control, off, "lineup/seat assignment mismatch on seed 3")

    def test_rejects_mismatched_commit_or_extra_config_between_arms(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", commit="aaa111111")
            off_commit = write_run(root, "off_commit", rule_off="germany_goal", commit="bbb222222")
            off_deals = write_run(root, "off_deals", rule_off="germany_goal", commit="aaa111111", deals=True)
            self._assert_report_rejected(root, control, off_commit, "engine commit mismatch")
            self._assert_report_rejected(root, control, off_deals, "configuration differs from control")


class AblateDryRun(unittest.TestCase):
    def _run_ablate(self, *extra_args):
        return subprocess.run(
            ["bash", ABLATE_SH, *extra_args],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )

    def test_dry_run_emits_compliant_six_player_random_all_factions_commands_for_both_arms(self):
        res = self._run_ablate(
            "germany", "--dry-run", "--rules", "germany_goal", "--seed", "9311003", "--games", "128", "--threads", "2"
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        control_lines = [ln for ln in res.stdout.splitlines() if ln.startswith("dry-run control:")]
        rule_lines = [ln for ln in res.stdout.splitlines() if ln.startswith("dry-run germany_goal:")]
        self.assertEqual(len(control_lines), 1, res.stdout)
        self.assertEqual(len(rule_lines), 1, res.stdout)

        for line in (control_lines[0], rule_lines[0]):
            self.assertIn("--players 6 --random-all-factions --difficulty hard", line)
            self.assertIn("--games 128 --seed 9311003", line)
            self.assertNotIn("--players 8", line)
            self.assertNotIn("--all-factions", line)
            self.assertNotIn("--include-faction", line)
            self.assertNotIn("--factions", line)
            self.assertNotIn("--exclude-faction", line)

        self.assertNotIn("--rule-off", control_lines[0])
        self.assertIn("--rule-off germany_goal", rule_lines[0])

    def test_dry_run_reuses_valid_control_and_rejects_incompatible_or_incomplete_control(self):
        with tempfile.TemporaryDirectory() as root:
            valid = write_run(root, "valid", germany_seeds={1, 3, 5})
            old_8p = write_run(root, "old_8p", players_count=8)
            incomplete = write_run(root, "incomplete", slices=[make_slice_payload(seeds=range(1, 9), declared_games=10)])

            ok = self._run_ablate(
                "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--control-dir", valid
            )
            self.assertEqual(ok.returncode, 0, ok.stderr)
            self.assertNotIn("dry-run control:", ok.stdout)
            self.assertIn("dry-run germany_goal:", ok.stdout)
            self.assertIn("--players 6 --random-all-factions --difficulty hard", ok.stdout)

            bad_8p = self._run_ablate(
                "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--control-dir", old_8p
            )
            self.assertNotEqual(bad_8p.returncode, 0)
            self.assertIn("--players 6", bad_8p.stderr)
            self.assertNotIn("dry-run germany_goal:", bad_8p.stdout)

            bad_inc = self._run_ablate(
                "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--control-dir", incomplete
            )
            self.assertNotEqual(bad_inc.returncode, 0)
            self.assertIn("incomplete slice", bad_inc.stderr)
            self.assertNotIn("dry-run germany_goal:", bad_inc.stdout)


if __name__ == "__main__":
    unittest.main()
