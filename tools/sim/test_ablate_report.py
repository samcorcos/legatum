"""Tests for ablate_report.py and ablate.sh: rule table, verdicts, telemetry cells,
6-player random-all-factions validation, provenance checks, small-sample floor,
zero-appearance handling, failure cases, and dry-run plans.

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
COMMIT_A = "a" * 40
COMMIT_B = "b" * 40
HEAD_COMMIT = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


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
            "missions": {"slots": [{"seat": 0, "great_deed": True, "completed": goal}, {"seat": 0, "completed": 30}]},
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
    commit=COMMIT_A,
    worktree_dirty=False,
    source_override=None,
    deals=False,
    declared_games=None,
    meta_override=None,
    lineup_fn=None,
    panic_seeds=(),
    ai_params=None,
):
    """Build a synthetic legatum-sim report payload matching crates/sim/src/stats.rs::RunMeta."""
    seeds = list(seeds)
    first_seed = seeds[0]
    germany_seeds = set(seeds) if germany_seeds is None else set(germany_seeds)
    germany_wins = set(germany_wins)
    panic_seeds = set(panic_seeds)

    games = []
    first_lineup = None
    for idx, seed in enumerate(seeds):
        factions = list(lineup_fn(seed)) if lineup_fn is not None else lineup_for(
            seed, include_germany=(seed in germany_seeds), players=players_count
        )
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

        games.append({
            "index": idx,
            "seed": str(seed),
            "outcome": "victory",
            "winner_players": winners,
            "players": [
                {"id": i, "faction": fac, "team": i, "brain": "scripted", "difficulty": player_difficulty}
                for i, fac in enumerate(factions)
            ],
            "telemetry": {"missions": {"slots": []}},
            "panic": None,
        })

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

    first_setup = {
        "seed": str(first_seed),
        "width": 48,
        "height": 32,
        "players": [
            {"name": f"AI {i}", "faction": fac, "team": i, "is_human": False, "difficulty": player_difficulty}
            for i, fac in enumerate(first_lineup)
        ],
    }
    if deals:
        first_setup["deals"] = True
    if rule_off is not None:
        first_setup["rule_experiments"] = {"faction_rules_off": [rule_off]}

    source = {"commit": commit, "worktree_dirty": worktree_dirty} if source_override is None else source_override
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
        "source": source,
        "command": cmd,
        "first_setup": first_setup,
    }
    if deals:
        meta["deals"] = True
    if meta_override is not None:
        meta = meta_override(meta) if callable(meta_override) else meta_override

    payload = {"meta": meta, "summary": {}, "games": games}
    if ai_params is not None:
        payload["ai_params"] = ai_params
    return payload


def write_run(root, name, *, slices=None, seeds=range(1, 31), **kwargs):
    """Write a synthetic run directory with one or more slices under <root>/<name>/slice-<i>/out/."""
    if slices is None:
        slices = [make_slice_payload(seeds=seeds, **kwargs)]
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
    def test_every_faction_has_rules_and_the_names_are_unique(self):
        rows = ar.rule_table()
        names = [n for n, _, _ in rows]
        self.assertEqual(len(names), len(set(names)))
        for faction in ar.FACTION_NAMES:
            kinds = [k for n, f, k in rows if f == faction]
            self.assertTrue(kinds, faction)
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

    def test_german_project_bonus_counts_only_gold_and_science(self):
        games = games_for("Germany")
        games[1]["telemetry"]["germany_project_city_turns"] = {"Food": 12}
        games[2]["telemetry"]["germany_project_city_turns"] = {"Gold": 4, "Science": 2, "Food": 1}
        cell = ar.first_applies("germany_industry_projects", games, "Germany")
        self.assertIn("50% of games (3.0 city-turns per game", cell)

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

    def test_validate_subcommand_checks_commit_cleanliness_and_settings(self):
        with tempfile.TemporaryDirectory() as root:
            good = write_run(root, "good", seeds=range(1, 11), commit=COMMIT_A)
            stale = write_run(root, "stale", seeds=range(1, 11), commit=COMMIT_B)
            dirty = write_run(root, "dirty", seeds=range(1, 11), commit=COMMIT_A, worktree_dirty=True)
            bad_8p = write_run(root, "bad_8p", seeds=range(1, 11), players_count=8, commit=COMMIT_A)

            with patch("sys.argv", ["ablate_report.py", "validate", "--control", good, "--commit", COMMIT_A, "--seed", "1", "--games", "10"]):
                ar.main()
            for run, needle in ((stale, "commit"), (dirty, "dirty"), (bad_8p, "--players 6")):
                with patch("sys.argv", ["ablate_report.py", "validate", "--control", run, "--commit", COMMIT_A, "--seed", "1", "--games", "10"]):
                    with self.assertRaises(SystemExit) as ctx:
                        ar.main()
                self.assertIn(needle, str(ctx.exception))


class Report(unittest.TestCase):
    def test_runs_with_no_seed_in_common_cannot_be_paired(self):
        census = ar.census()
        with tempfile.TemporaryDirectory() as root:
            control = census.load(write_run(root, "control", seeds=range(1, 11), germany_wins={1}))
            other = {str(int(seed) + 100): game for seed, game in control.items()}
            with self.assertRaises(ValueError):
                census.paired(control, other, "Germany")

    def test_report_counts_only_observed_appearances_in_six_player_random_runs(self):
        self.assertTrue(os.path.exists(ar.CENSUS), ar.CENSUS)
        observed = set(range(1, 21))  # 20 of 30 games seat Germany
        wins = set(range(1, 13))      # 12 wins out of 20 observed = 60.00%, NOT 40.00% of 30
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 31), germany_seeds=observed, germany_wins=wins)
            off = write_run(root, "off", seeds=range(1, 31), rule_off="germany_goal", germany_seeds=observed, germany_wins=set())
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany", control=control, arm=[f"germany_goal={off}"],
                out=out, commit=COMMIT_A, seed=1, games=30, date="2026-12-29",
            )
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        self.assertIn("| `germany_goal` | strength | 60.00% to 0.00% | -60.00 [", text)
        self.assertIn("| **pays** |", text)
        self.assertIn("Germany observed in 20 of 30 games (66.7%).", text)
        self.assertIn("20 paired observed seats, 30 games", text)
        self.assertIn(f"`{COMMIT_A}`", text)
        self.assertIn("`legatum-sim --players 6 --random-all-factions --difficulty hard`", text)
        self.assertNotIn("eight-empire", text)
        self.assertNotIn("--players 8", text)

    def test_multi_slice_compliant_runs_pair_cleanly(self):
        observed = set(range(1, 21))
        with tempfile.TemporaryDirectory() as root:
            control = write_run(
                root,
                "control",
                slices=[
                    make_slice_payload(seeds=range(1, 16), germany_seeds=observed, germany_wins=set(range(1, 11))),
                    make_slice_payload(seeds=range(16, 31), germany_seeds=observed, germany_wins={16, 17}),
                ],
            )
            off = write_run(
                root,
                "off",
                slices=[
                    make_slice_payload(seeds=range(1, 31), rule_off="germany_goal", germany_seeds=observed, germany_wins=set()),
                ],
            )
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany", control=control, arm=[f"germany_goal={off}"],
                out=out, commit=None, seed=1, games=30, date="2026-12-29",
            )
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        self.assertIn("60.00% to 0.00%", text)
        self.assertIn("20 paired observed seats, 30 games", text)
        self.assertIn(f"`{COMMIT_A}`", text)

    def test_zero_appearances_is_handled_explicitly(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), germany_seeds=set(), germany_wins=set())
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal", germany_seeds=set(), germany_wins=set())
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany", control=control, arm=[f"germany_goal={off}"],
                out=out, commit=COMMIT_A, seed=1, games=10, date="2026-12-29",
            )
            with patch("builtins.print"):
                ar.report(args)
            with open(out) as f:
                text = f.read()
        self.assertIn("Germany observed in 0 of 10 games (0.0%; no observed appearances", text)
        self.assertIn("| `germany_goal` | strength | n/a (0 appearances) | n/a (0 paired seats) | n/a | **unobserved** |", text)
        self.assertNotIn("0.00% to 0.00%", text)

    def test_tiny_samples_report_inconclusive_without_bootstrap_interval(self):
        # 1 flipped win (would otherwise be -100 [-100,-100] pays), 1 unchanged (would otherwise be 0 [0,0] dead),
        # and 2 flipped wins (would otherwise be -100 [-100,-100] pays) must all be inconclusive with no CI.
        for label, observed, wins in (
            ("one_flip", {1}, {1}),
            ("one_unchanged", {1}, set()),
            ("two_flips", {1, 2}, {1, 2}),
        ):
            with self.subTest(label), tempfile.TemporaryDirectory() as root:
                control = write_run(root, "control", seeds=range(1, 11), germany_seeds=observed, germany_wins=wins)
                off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal", germany_seeds=observed, germany_wins=set())
                out = os.path.join(root, "README.md")
                args = types.SimpleNamespace(
                    faction="germany", control=control, arm=[f"germany_goal={off}"],
                    out=out, commit=COMMIT_A, seed=1, games=10, date="2026-12-29",
                )
                with patch("builtins.print"):
                    ar.report(args)
                with open(out) as f:
                    text = f.read()
            row = next(ln for ln in text.splitlines() if ln.startswith("| `germany_goal` |"))
            self.assertIn("**inconclusive**", row)
            self.assertNotIn("**pays**", row)
            self.assertNotIn("**dead**", row)
            self.assertNotIn("[", row, f"tiny sample must not print a bootstrap CI: {row}")
            self.assertIn(f"no CI; n={len(observed)} < {ar.MIN_PAIRED_SEATS}", row)

    def test_the_paired_interval_brackets_the_difference(self):
        c = ar.census()
        with tempfile.TemporaryDirectory() as root:
            control_run = ar.load_run(
                write_run(root, "control", seeds=range(1, 11), germany_wins={1, 2, 3, 4, 5, 6}),
                role="control",
                expected_seed=1,
                expected_games=10,
            )
            off_run = ar.load_run(
                write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal", germany_wins=set()),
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
    def _assert_report_rejected(self, root, control, off, pattern, *, seed=1, games=10, commit=COMMIT_A):
        out = os.path.join(root, "README.md")
        args = types.SimpleNamespace(
            faction="germany",
            control=control,
            arm=[f"germany_goal={off}"],
            out=out,
            commit=commit,
            seed=seed,
            games=games,
            date="2026-12-29",
        )
        with self.assertRaisesRegex(ValueError, pattern):
            ar.report(args)
        self.assertFalse(os.path.exists(out), "failed validation must not write a report")

    def test_rejects_empty_or_missing_metadata(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), meta_override={})
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "missing or empty meta")

    def test_rejects_null_or_missing_source_provenance(self):
        with tempfile.TemporaryDirectory() as root:
            null_c = write_run(root, "null_c", seeds=range(1, 11), commit=None, worktree_dirty=None)
            null_o = write_run(root, "null_o", seeds=range(1, 11), rule_off="germany_goal", commit=None, worktree_dirty=None)
            self._assert_report_rejected(root, null_c, null_o, "source\\.commit", commit=None)

            no_src_c = write_run(root, "no_src_c", seeds=range(1, 11), source_override={})
            no_src_o = write_run(root, "no_src_o", seeds=range(1, 11), rule_off="germany_goal", source_override={})
            self._assert_report_rejected(root, no_src_c, no_src_o, "source\\.commit", commit=None)

    def test_rejects_dirty_checkout_on_control_or_arm(self):
        with tempfile.TemporaryDirectory() as root:
            clean_c = write_run(root, "clean_c", seeds=range(1, 11), worktree_dirty=False)
            dirty_c = write_run(root, "dirty_c", seeds=range(1, 11), worktree_dirty=True)
            clean_o = write_run(root, "clean_o", seeds=range(1, 11), rule_off="germany_goal", worktree_dirty=False)
            dirty_o = write_run(root, "dirty_o", seeds=range(1, 11), rule_off="germany_goal", worktree_dirty=True)
            self._assert_report_rejected(root, dirty_c, clean_o, "worktree_dirty")
            self._assert_report_rejected(root, clean_c, dirty_o, "worktree_dirty")

    def test_rejects_mismatched_report_commit_label(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), commit=COMMIT_A)
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal", commit=COMMIT_A)
            self._assert_report_rejected(root, control, off, "--commit", commit="fffffffff")

    def test_rejects_non_six_player_control(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), players_count=8)
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "--players 6")

    def test_rejects_missing_random_all_factions(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), random_all_factions=False)
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "--random-all-factions")

    def test_rejects_pinned_or_all_factions_control(self):
        with tempfile.TemporaryDirectory() as root:
            pinned = write_run(root, "pinned", seeds=range(1, 11), extra_flags=("--include-faction", "germany"))
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal")
            self._assert_report_rejected(root, pinned, off, "--include-faction")

            cyclic = write_run(root, "cyclic", seeds=range(1, 11), extra_flags=("--all-factions",))
            self._assert_report_rejected(root, cyclic, off, "--all-factions")

    def test_rejects_levels_below_normal(self):
        with tempfile.TemporaryDirectory() as root:
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal")
            easy = write_run(root, "easy", seeds=range(1, 11), difficulty="easy", player_difficulty="Normal")
            self._assert_report_rejected(root, easy, off, "--difficulty normal or hard")
            # Before 2026-12-31 `normal` meant Easy, so the seats say "Normal", not "Hard".
            old = write_run(root, "old", seeds=range(1, 11), difficulty="normal", player_difficulty="Normal")
            self._assert_report_rejected(root, old, off, "must be 6 Normal AI seats")

    def test_accepts_difficulty_normal_with_normal_seats(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), difficulty="normal")
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal", difficulty="normal")
            out = os.path.join(root, "README.md")
            args = types.SimpleNamespace(
                faction="germany", control=control, arm=[f"germany_goal={off}"],
                out=out, commit=COMMIT_A, seed=1, games=10, date="2026-12-31",
            )
            with patch("builtins.print"):
                ar.report(args)
            self.assertTrue(os.path.exists(out))

    def test_rejects_control_with_rule_off_or_arm_with_wrong_rule_off(self):
        with tempfile.TemporaryDirectory() as root:
            bad_control = write_run(root, "bad_control", seeds=range(1, 11), rule_off="germany_goal")
            good_control = write_run(root, "good_control", seeds=range(1, 11))
            good_off = write_run(root, "good_off", seeds=range(1, 11), rule_off="germany_goal")
            wrong_off = write_run(root, "wrong_off", seeds=range(1, 11), rule_off="germany_panzer")
            self._assert_report_rejected(root, bad_control, good_off, "--rule-off mismatch")
            self._assert_report_rejected(root, good_control, wrong_off, "--rule-off mismatch")

    def test_rejects_incomplete_panicked_or_gapped_slice(self):
        with tempfile.TemporaryDirectory() as root:
            truncated = write_run(root, "truncated", slices=[make_slice_payload(seeds=range(1, 9), declared_games=10)])
            panicked = write_run(root, "panicked", slices=[make_slice_payload(seeds=range(1, 11), panic_seeds={5})])
            gapped = write_run(
                root,
                "gapped",
                slices=[make_slice_payload(seeds=range(1, 5)), make_slice_payload(seeds=range(8, 12))],
            )
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal")
            self._assert_report_rejected(root, truncated, off, "incomplete slice")
            self._assert_report_rejected(root, panicked, off, "panicked")
            self._assert_report_rejected(root, gapped, off, "non-contiguous seed range", seed=None, games=None)

    def test_rejects_missing_pairs_between_control_and_arm(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11))
            off = write_run(root, "off", seeds=range(1, 9), rule_off="germany_goal")
            self._assert_report_rejected(root, control, off, "seed pair mismatch", seed=None, games=None)

    def test_rejects_mismatched_lineup_or_seat_assignment_on_shared_seed(self):
        def swapped_seed_3(seed):
            facs = lineup_for(seed, include_germany=True, players=6)
            return [facs[1], facs[0], *facs[2:]] if seed == 3 else facs

        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11))
            off = write_run(root, "off", seeds=range(1, 11), rule_off="germany_goal", lineup_fn=swapped_seed_3)
            self._assert_report_rejected(root, control, off, "lineup/seat assignment mismatch on seed 3")

    def test_rejects_mismatched_commit_config_or_ai_params_between_arms(self):
        with tempfile.TemporaryDirectory() as root:
            control = write_run(root, "control", seeds=range(1, 11), commit=COMMIT_A, ai_params={"params": {"k": 1}})
            off_commit = write_run(root, "off_commit", seeds=range(1, 11), rule_off="germany_goal", commit=COMMIT_B, ai_params={"params": {"k": 1}})
            off_deals = write_run(root, "off_deals", seeds=range(1, 11), rule_off="germany_goal", commit=COMMIT_A, deals=True, ai_params={"params": {"k": 1}})
            off_params = write_run(root, "off_params", seeds=range(1, 11), rule_off="germany_goal", commit=COMMIT_A, ai_params={"params": {"k": 2}})
            self._assert_report_rejected(root, control, off_commit, "commit mismatch")
            self._assert_report_rejected(root, control, off_deals, "configuration differs")
            self._assert_report_rejected(root, control, off_params, "configuration differs")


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

        self.assertNotIn("--rule-off", control_lines[0])
        self.assertIn("--rule-off germany_goal", rule_lines[0])

    def test_dry_run_validates_control_provenance_commit_and_compatibility_upfront(self):
        with tempfile.TemporaryDirectory() as root:
            valid = write_run(root, "valid", seeds=range(1, 11), commit=HEAD_COMMIT, germany_seeds={1, 3, 5})
            stale = write_run(root, "stale", seeds=range(1, 11), commit="0" * 40)
            dirty = write_run(root, "dirty", seeds=range(1, 11), commit=HEAD_COMMIT, worktree_dirty=True)
            old_8p = write_run(root, "old_8p", seeds=range(1, 11), commit=HEAD_COMMIT, players_count=8)
            incomplete = write_run(root, "incomplete", slices=[make_slice_payload(seeds=range(1, 9), declared_games=10, commit=HEAD_COMMIT)])

            ok = self._run_ablate(
                "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--control-dir", valid
            )
            self.assertEqual(ok.returncode, 0, ok.stderr)
            self.assertNotIn("dry-run control:", ok.stdout)
            self.assertIn("dry-run germany_goal:", ok.stdout)
            self.assertIn("--players 6 --random-all-factions --difficulty hard", ok.stdout)

            for bad_dir, needle in (
                (stale, "commit"),
                (dirty, "worktree_dirty"),
                (old_8p, "--players 6"),
                (incomplete, "incomplete slice"),
            ):
                with self.subTest(needle=needle):
                    res = self._run_ablate(
                        "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--control-dir", bad_dir
                    )
                    self.assertNotEqual(res.returncode, 0)
                    self.assertIn(needle, res.stderr)
                    self.assertNotIn("dry-run germany_goal:", res.stdout)

    def test_dry_run_rejects_unignored_in_repo_out_runs_and_allows_external_or_gitignored(self):
        bad = self._run_ablate(
            "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--out-runs", "untracked-ablate-runs"
        )
        self.assertNotEqual(bad.returncode, 0)
        self.assertIn("--out-runs", bad.stderr)
        self.assertNotIn("dry-run control:", bad.stdout)

        ok_ignored = self._run_ablate(
            "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--out-runs", ".progress/ablate-dry-check"
        )
        self.assertEqual(ok_ignored.returncode, 0, ok_ignored.stderr)
        self.assertIn("dry-run control:", ok_ignored.stdout)

        with tempfile.TemporaryDirectory() as external_dir:
            ok_ext = self._run_ablate(
                "germany", "--dry-run", "--rules", "germany_goal", "--seed", "1", "--games", "10", "--out-runs", external_dir
            )
            self.assertEqual(ok_ext.returncode, 0, ok_ext.stderr)


if __name__ == "__main__":
    unittest.main()
