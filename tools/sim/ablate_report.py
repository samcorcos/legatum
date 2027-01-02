#!/usr/bin/env python3
"""Faction-rule ablation: lists a faction's rules, validates runs, and writes the paired report.

  python3 -I tools/sim/ablate_report.py rules <faction>
      One line per rule of the faction: `<name> <strength|drawback>` (parsed from the
      `faction_rules!` table in crates/core/src/experiments.rs, the single source).

  python3 -I tools/sim/ablate_report.py validate --control RUN [--commit SHA] [--seed S] [--games N]
      Verify that RUN is a complete, compliant six-player random-all-factions Normal control run
      with clean checkout provenance (`source.commit` 40-char hex, `source.worktree_dirty: false`).

  python3 -I tools/sim/ablate_report.py report --faction germany --control RUN \
      --arm RULE=RUN [--arm RULE=RUN ...] --out README.md [--commit SHA] [--seed S] [--games N]
      Each RUN holds slice-*/out/*.json(.gz) (or *.json(.gz)) from `tools/sim/ablate.sh`
      (or paired `legatum-sim --players 6 --random-all-factions --difficulty hard` runs).
      The paired difference, its bootstrap interval and the win rate per observed seat come from
      tools/sim/census.py.

Verdict, for the faction's win share with the rule off against the control (paired by seed):
  strength: pays when removing it lowers the share with the 95% CI excluding 0.
  drawback: pays when removing it raises the share with the CI excluding 0.
  backwards: significant in the wrong direction.
  dead: the CI includes 0 and |delta| < 1 pp.
  inconclusive: the CI includes 0 with |delta| >= 1 pp, or fewer than MIN_PAIRED_SEATS (20)
    paired observed seats (no bootstrap CI computed).
  unobserved: 0 observed appearances of the faction across the paired games.
"""

import argparse
from dataclasses import dataclass
import glob
import gzip
import importlib.util
import json
import os
import re
import statistics
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
EXPERIMENTS = os.path.join(ROOT, "crates", "core", "src", "experiments.rs")
CENSUS = os.path.join(ROOT, "tools", "sim", "census.py")

REQUIRED_PLAYERS = 6
REQUIRED_DIFFICULTY = "Hard"
REQUIRED_BRAIN = "scripted"
MIN_PAIRED_SEATS = 20

FULL_SHA_RE = re.compile(r"^[0-9a-f]{40}$")
COMMIT_PREFIX_RE = re.compile(r"^[0-9a-f]{7,40}$")

DISALLOWED_FLAGS = frozenset({
    "--all-factions", "--factions", "--rotate-factions", "--include-faction",
    "--mirror", "--duel-matrix", "--proxy", "--difficulty-rotation",
    "--strategies", "--strategy-matchups",
})

SLICE_ONLY_FLAGS = frozenset({
    "--rule-off", "--label", "--out-dir", "--out", "--status-file", "--threads",
    "--seed", "--games", "--tape-out", "--decision-trace", "--archive",
    "--archive-dir", "--export-replays", "--analyze",
})

SETUP_CONFIG_KEYS = (
    "width", "height", "turn_limit", "legacy_all_war", "barbarians",
    "ai_alliances", "deals", "industry",
)

# Faction names as the sim writes them (`players[].faction`).
FACTION_NAMES = {
    "switzerland": "Switzerland",
    "india": "India",
    "byzantium": "Byzantium",
    "germany": "Germany",
    "celts": "Celts",
    "mongols": "Mongols",
    "sparta": "Sparta",
    "athens": "Athens",
    "aztecs": "Aztecs",
    "egypt": "Egypt",
    "rome": "Rome",
    "russia": "Russia",
    "inca": "Inca",
    "mali": "Mali",
}


@dataclass
class ValidatedRun:
    path: str
    role: str
    games: dict
    config_signature: tuple
    commit: str


def _require(cond, msg):
    if not cond:
        raise ValueError(msg)


def rule_table(path=EXPERIMENTS):
    """[(name, faction, kind)] in declaration order, from the faction_rules! macro call."""
    with open(path) as source:
        text = source.read()
    block = text.split("faction_rules! {", 1)[1].split("\n}\n", 1)[0]
    rows = re.findall(r'\w+\s*(?:=\s*\d+\s*)?=>\s*\("([a-z0-9_]+)",\s*(\w+),\s*(Strength|Drawback)\)', block)
    return [(n, f.lower(), k.lower()) for n, f, k in rows]


def census():
    spec = importlib.util.spec_from_file_location("census", CENSUS)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def verdict(kind, delta, lo, hi):
    """Verdict word for a paired difference `delta` (off minus control, pp) with CI [lo, hi]."""
    if lo <= 0 <= hi:
        return "dead" if abs(delta) < 1 else "inconclusive"
    lowers = hi < 0
    return "pays" if lowers == (kind == "strength") else "backwards"


def _read_json(path):
    opener = gzip.open if path.endswith(".gz") else open
    with opener(path, "rt") as f:
        return json.load(f)


def _find_report_paths(run):
    _require(os.path.isdir(run), f"run directory does not exist: {run}")
    slice_paths = sorted(
        glob.glob(os.path.join(run, "slice-*", "out", "*.json.gz"))
        + glob.glob(os.path.join(run, "slice-*", "out", "*.json"))
    )
    if slice_paths:
        return slice_paths
    return sorted(
        glob.glob(os.path.join(run, "*.json.gz"))
        + glob.glob(os.path.join(run, "*.json"))
    )


def _parse_int(value, label):
    if isinstance(value, int) and not isinstance(value, bool):
        _require(value >= 0, f"{label} must be non-negative, got {value!r}")
        return value
    if isinstance(value, str) and value.isdigit():
        return int(value)
    raise ValueError(f"{label} must be a non-negative integer, got {value!r}")


def _parse_sim_command(command, context):
    _require(
        isinstance(command, list) and len(command) >= 2 and all(isinstance(t, str) and t for t in command),
        f"{context}: missing or invalid meta.command",
    )
    flags, i = {}, 1
    while i < len(command):
        tok = command[i]
        _require(tok.startswith("--"), f"{context}: unexpected positional argument {tok!r} in meta.command")
        if "=" in tok:
            flag, val = tok.split("=", 1)
            flags.setdefault(flag, []).append(val)
            i += 1
        elif i + 1 < len(command) and not command[i + 1].startswith("--"):
            flags.setdefault(tok, []).append(command[i + 1])
            i += 2
        else:
            flags.setdefault(tok, []).append(None)
            i += 1
    return flags


def _parse_rule_off(values, context):
    rules = []
    for v in values:
        _require(isinstance(v, str) and v.strip(), f"{context}: --rule-off requires a rule name")
        rules.extend(part.strip() for part in v.split(",") if part.strip())
    return sorted(set(rules))


def _validate_provenance(meta, context):
    source = meta.get("source")
    _require(isinstance(source, dict), f"{context}: missing meta.source provenance")
    commit = source.get("commit")
    _require(
        isinstance(commit, str) and FULL_SHA_RE.match(commit),
        f"{context}: missing or invalid meta.source.commit ({commit!r}; expected 40-char git SHA)",
    )
    dirty = source.get("worktree_dirty")
    _require(
        dirty is False,
        f"{context}: meta.source.worktree_dirty is {dirty!r} (clean checkout provenance required)",
    )
    return commit


def _config_signature(data, meta, first_setup, flags):
    experiments = first_setup.get("rule_experiments") or {}
    other_exp = tuple(
        sorted((k, json.dumps(v, sort_keys=True)) for k, v in experiments.items() if k != "faction_rules_off")
    )
    cli_items = []
    for flag, vals in sorted(flags.items()):
        if flag in SLICE_ONLY_FLAGS:
            continue
        norm = tuple(v.lower() if isinstance(v, str) else v for v in vals) if flag in ("--difficulty", "--brain") else tuple(vals)
        if flag == "--brain" and norm == (REQUIRED_BRAIN,):
            continue
        cli_items.append((flag, norm))
    return (
        meta.get("brain"),
        meta.get("safety_cap"),
        meta.get("turn_limit"),
        meta.get("rival_search"),
        bool(meta.get("deals", False)),
        tuple((k, first_setup.get(k)) for k in SETUP_CONFIG_KEYS),
        other_exp,
        tuple(cli_items),
        json.dumps(data.get("ai_params"), sort_keys=True),
    )


def _lineup(game):
    return tuple((p["id"], p["faction"], p.get("team"), p.get("difficulty")) for p in sorted(game["players"], key=lambda p: p["id"]))


def _validate_game(raw_game, expected_seeds, seen_seeds, context):
    _require(isinstance(raw_game, dict), f"{context}: game record must be an object")
    _require(not raw_game.get("panic") and raw_game.get("outcome") != "panic",
             f"{context}: incomplete run: game seed {raw_game.get('seed')!r} panicked")
    _require(not raw_game.get("mirrored"), f"{context}: mirrored game seed {raw_game.get('seed')!r} is not compliant")
    seed = str(_parse_int(raw_game.get("seed"), f"{context}: game.seed"))
    _require(seed in expected_seeds, f"{context}: game seed {seed} outside slice seed range")
    _require(seed not in seen_seeds, f"{context}: duplicate seed {seed}")

    players = raw_game.get("players")
    _require(isinstance(players, list) and len(players) == REQUIRED_PLAYERS,
             f"{context}: game seed {seed} must have {REQUIRED_PLAYERS} players")
    winners = set(raw_game.get("winner_players") or [])
    enriched, ids, factions = [], [], []
    for p in players:
        _require(isinstance(p, dict), f"{context}: game seed {seed} player record must be an object")
        pid = p.get("id")
        _require(isinstance(pid, int) and not isinstance(pid, bool), f"{context}: game seed {seed} invalid seat id {pid!r}")
        fac = p.get("faction")
        _require(isinstance(fac, str) and fac, f"{context}: game seed {seed} seat {pid} missing faction")
        _require(p.get("difficulty") == REQUIRED_DIFFICULTY,
                 f"{context}: game seed {seed} seat {pid} difficulty is {p.get('difficulty')!r}, expected {REQUIRED_DIFFICULTY!r}")
        _require(p.get("brain") in (None, REQUIRED_BRAIN),
                 f"{context}: game seed {seed} seat {pid} brain is {p.get('brain')!r}, expected {REQUIRED_BRAIN!r}")
        ids.append(pid)
        factions.append(fac)
        enriched.append({**p, "won": pid in winners})
    _require(sorted(ids) == list(range(REQUIRED_PLAYERS)), f"{context}: game seed {seed} seat ids must be 0..5")
    _require(len(set(factions)) == REQUIRED_PLAYERS, f"{context}: game seed {seed} factions are not distinct")
    return seed, {**raw_game, "players": enriched}


def load_run(run, *, role, expected_rule=None, expected_commit=None, expected_seed=None, expected_games=None):
    """Load and validate a compliant 6-player random-all-factions Normal ablation run."""
    games, run_sig, run_commit, reports = {}, None, None, 0
    expected_rules_off = [] if expected_rule is None else [expected_rule]

    for path in _find_report_paths(run):
        data = _read_json(path)
        if not (isinstance(data, dict) and {"meta", "summary", "games"} <= data.keys()):
            continue
        reports += 1
        context = f"{role} ({os.path.basename(path)})"
        meta = data.get("meta")
        _require(isinstance(meta, dict) and meta, f"{context}: missing or empty meta")

        flags = _parse_sim_command(meta.get("command"), context)
        bad_flags = sorted(DISALLOWED_FLAGS & flags.keys())
        _require(not bad_flags, f"{context}: non-compliant benchmark flag(s) {', '.join(bad_flags)}")
        _require(not meta.get("all_factions") and meta.get("proxy") is None
                 and meta.get("difficulty_rotation") is None
                 and not meta.get("strategy_matchups") and not meta.get("strategies"),
                 f"{context}: non-compliant run mode in meta")
        _require("--random-all-factions" in flags and all(v is None for v in flags["--random-all-factions"]),
                 f"{context}: missing --random-all-factions in meta.command")
        _require(flags.get("--players") == [str(REQUIRED_PLAYERS)],
                 f"{context}: meta.command must specify --players {REQUIRED_PLAYERS} (got {flags.get('--players')!r})")
        diff_vals = flags.get("--difficulty")
        # `hard` is the old name of `normal`. On builds from before 2026-12-31 `normal` meant Easy;
        # the seat check below rejects those.
        _require(diff_vals and all(isinstance(v, str) and v.lower() in ("hard", "normal") for v in diff_vals),
                 f"{context}: meta.command must specify --difficulty normal or hard (got {diff_vals!r})")
        _require(meta.get("brain") == REQUIRED_BRAIN,
                 f"{context}: meta.brain must be {REQUIRED_BRAIN!r} (got {meta.get('brain')!r})")
        _require(_parse_rule_off(flags.get("--rule-off", []), context) == expected_rules_off,
                 f"{context}: meta.command --rule-off mismatch (expected {expected_rules_off!r})")

        commit = _validate_provenance(meta, context)
        declared_games = _parse_int(meta.get("games"), f"{context}: meta.games")
        _require(declared_games > 0, f"{context}: meta.games must be positive")
        first_seed = _parse_int(meta.get("first_seed"), f"{context}: meta.first_seed")
        if "--games" in flags:
            _require(_parse_int(flags["--games"][-1], f"{context}: --games") == declared_games,
                     f"{context}: meta.games disagrees with --games")
        if "--seed" in flags:
            _require(_parse_int(flags["--seed"][-1], f"{context}: --seed") == first_seed,
                     f"{context}: meta.first_seed disagrees with --seed")

        first_setup = meta.get("first_setup")
        _require(isinstance(first_setup, dict), f"{context}: missing or invalid meta.first_setup")
        if "seed" in first_setup:
            _require(_parse_int(first_setup["seed"], f"{context}: first_setup.seed") == first_seed,
                     f"{context}: meta.first_setup.seed disagrees with meta.first_seed")
        setup_players = first_setup.get("players")
        _require(isinstance(setup_players, list) and len(setup_players) == REQUIRED_PLAYERS,
                 f"{context}: meta.first_setup.players must have {REQUIRED_PLAYERS} players")
        setup_factions = []
        for p in setup_players:
            _require(isinstance(p, dict) and not p.get("is_human") and p.get("difficulty") == REQUIRED_DIFFICULTY
                     and isinstance(p.get("faction"), str) and p["faction"],
                     f"{context}: meta.first_setup.players must be 6 Normal AI seats")
            setup_factions.append(p["faction"])
        _require(len(set(setup_factions)) == REQUIRED_PLAYERS, f"{context}: meta.first_setup.players not distinct")

        setup_exp = first_setup.get("rule_experiments") or {}
        _require(isinstance(setup_exp, dict), f"{context}: meta.first_setup.rule_experiments must be an object")
        setup_rules_off = setup_exp.get("faction_rules_off") or []
        _require(isinstance(setup_rules_off, list) and sorted(setup_rules_off) == expected_rules_off,
                 f"{context}: meta.first_setup.rule_experiments.faction_rules_off mismatch (expected {expected_rules_off!r})")

        sig = _config_signature(data, meta, first_setup, flags)
        if run_sig is None:
            run_sig, run_commit = sig, commit
        else:
            _require(sig == run_sig, f"{context}: slice settings differ from earlier slice in {role}")
            _require(commit == run_commit, f"{context}: slice commit ({commit}) differs from earlier slice ({run_commit})")

        raw_games = data.get("games")
        _require(isinstance(raw_games, list) and len(raw_games) == declared_games,
                 f"{context}: incomplete slice (meta.games={declared_games}, found {len(raw_games) if isinstance(raw_games, list) else type(raw_games).__name__})")
        expected_slice_seeds = {str(first_seed + i) for i in range(declared_games)}
        slice_seeds = set()
        for raw_game in raw_games:
            seed, game = _validate_game(raw_game, expected_slice_seeds, games, context)
            slice_seeds.add(seed)
            games[seed] = game
        _require(slice_seeds == expected_slice_seeds, f"{context}: incomplete slice seed coverage")
        first_game_factions = [p["faction"] for p in sorted(games[str(first_seed)]["players"], key=lambda p: p["id"])]
        _require(first_game_factions == setup_factions,
                 f"{context}: meta.first_setup.players disagrees with seed {first_seed} lineup")

    _require(reports > 0 and games, f"{role}: no sim reports under {run}")
    if expected_commit is not None:
        _require(FULL_SHA_RE.match(expected_commit), f"{role}: --commit must be a 40-char git SHA, got {expected_commit!r}")
        _require(run_commit == expected_commit,
                 f"{role}: recorded commit {run_commit} does not match expected HEAD {expected_commit}")

    sorted_seeds = sorted(int(s) for s in games)
    contiguous = {str(sorted_seeds[0] + i) for i in range(len(sorted_seeds))}
    _require(set(games.keys()) == contiguous,
             f"{role}: non-contiguous seed range {sorted_seeds[0]}..{sorted_seeds[-1]} ({len(games)} games)")
    if expected_games is not None:
        _require(len(games) == expected_games, f"{role}: expected {expected_games} games, found {len(games)}")
    if expected_seed is not None and expected_games is not None:
        want = {str(expected_seed + i) for i in range(expected_games)}
        _require(set(games.keys()) == want,
                 f"{role}: seed coverage mismatch for {expected_seed}..{expected_seed + expected_games - 1}")
    elif expected_seed is not None:
        _require(sorted_seeds[0] == expected_seed,
                 f"{role}: first seed mismatch: expected {expected_seed}, found {sorted_seeds[0]}")

    return ValidatedRun(path=run, role=role, games=games, config_signature=run_sig, commit=run_commit)


def validate_pair(control_run, arm_run, rule_name):
    """Verify that control and arm runs share identical provenance, settings, seeds, and per-seed lineups."""
    _require(control_run.commit == arm_run.commit,
             f"arm '{rule_name}': commit mismatch (control={control_run.commit}, arm={arm_run.commit})")
    _require(control_run.config_signature == arm_run.config_signature,
             f"arm '{rule_name}': run configuration differs from control outside --rule-off")
    _require(set(control_run.games.keys()) == set(arm_run.games.keys()),
             f"arm '{rule_name}': seed pair mismatch vs control")
    for seed in sorted(control_run.games.keys(), key=int):
        before, after = _lineup(control_run.games[seed]), _lineup(arm_run.games[seed])
        _require(before == after,
                 f"arm '{rule_name}': lineup/seat assignment mismatch on seed {seed}: control={before}, arm={after}")


def seats(games, faction):
    """{seed: seat record} of the faction's seats (at most one per game in a 6-player random draw)."""
    out = {}
    for seed, g in games.items():
        for p in g["players"]:
            if p["faction"] == faction:
                out[seed] = (g, p)
    return out


def median(xs):
    return statistics.median(xs) if xs else None


def german_growth(games):
    """Mean cities and population at T60/T120 across German seats with a recorded turn."""
    rows = seats(games, "Germany")
    out = {}
    for turn in (60, 120):
        samples = []
        for game, player in rows.values():
            flow = (game.get("telemetry") or {}).get("empire_flow", {}).get(str(player["id"]), {})
            cities = flow.get("city_count_by_turn", {}).get(str(turn))
            population = flow.get("population_by_turn", {}).get(str(turn))
            if cities is not None and population is not None:
                samples.append((cities, population))
        out[turn] = (len(samples), *(statistics.mean(values) for values in zip(*samples))) if samples else (0, None, None)
    return out


ALWAYS_ON = {
    "swiss_tolls", "swiss_interest", "swiss_cheap_buys", "swiss_redoubt",
    "swiss_unit_upkeep", "swiss_capture_bounty", "india_food", "india_network", "india_close_cities",
    "india_corruption", "byzantium_tagmatic",
    "celts_barbarian_peace", "mongols_moves",
    "mongols_silk_road", "mongols_keshig", "mongols_no_terrain",
    "sparta_veterans", "sparta_no_wounds", "sparta_phalanx", "sparta_premium",
    "athens_lyceum", "athens_ruins", "athens_weak_markets", "aztecs_flower_wars",
    "aztecs_no_horses",
}


def great_deed_turn(game, seat):
    """The turn `seat` finished the mission that asks for its great deed, or None."""
    slots = (game["telemetry"].get("missions") or {}).get("slots", [])
    return next((s.get("completed") for s in slots if s["seat"] == seat and s.get("great_deed")), None)


def first_applies(rule, games, faction):
    """What telemetry says about when a rule first applies, from the control run's faction seats."""
    rows = seats(games, faction)
    n = len(rows)
    if not n:
        return "n/a"
    if rule in ("germany_ruhr_production", "germany_industry_food"):
        tech = "BronzeWorking" if rule == "germany_industry_food" else "IronWorking"
        turns = [
            (g.get("telemetry") or {}).get("research_turns", {}).get(str(p["id"]), {}).get(tech)
            for g, p in rows.values()
        ]
        got = [t for t in turns if t is not None]
        label = "Bronze Working" if rule == "germany_industry_food" else "Iron Working"
        return f"{label}, median T{median(got):.0f} ({100 * len(got) // n}% of seats reach it)" if got else "never researched"
    if rule == "germany_double_supply":
        return "from the first revealed strategic deposit"
    if rule.endswith("_goal"):
        turns = [great_deed_turn(g, p["id"]) for g, p in rows.values()]
        got = [t for t in turns if t is not None]
        return f"great deed's mission done median T{median(got):.0f} ({100 * len(got) // n}% of seats)" if got else "never done"
    if rule in ("celts_sack", "celts_no_keep"):
        sacks = [(g.get("telemetry") or {}).get("celts_razes", {}).get(str(p["id"]), 0) for g, p in rows.values()]
        return f"first capture; {100 * sum(1 for x in sacks if x) // n}% of seats sack at least once ({statistics.mean(sacks):.1f} per seat)"
    if rule == "sparta_capture_heal":
        return "first city capture"
    if rule == "mongols_no_walls":
        ends = [(g.get("telemetry") or {}).get("era_entries", {}).get(str(p["id"]), {}).get("2") for g, p in rows.values()]
        got = [t for t in ends if t is not None]
        return f"T1, ends on entering the Medieval era (median T{median(got):.0f})" if got else "T1, never ends"
    if rule in ALWAYS_ON:
        return "T1 (always on)"
    if rule == "germany_industry_projects":
        # Only Gold and Science convert Production at Germany's higher rates.
        projects = ((g.get("telemetry") or {}).get("germany_project_city_turns") or {} for g, _ in rows.values())
        used = [p.get("Gold", 0) + p.get("Science", 0) for p in projects]
        share = 100 * sum(1 for u in used if u) // n
        return f"no first-turn telemetry; used in {share}% of games ({statistics.mean(used):.1f} city-turns per game, all Germany seats)"
    return "n/a (no telemetry)"


def report(args):
    c = census()
    faction_key = args.faction.lower()
    _require(faction_key in FACTION_NAMES, f"unknown faction {args.faction!r} (valid: {', '.join(sorted(FACTION_NAMES))})")
    faction = FACTION_NAMES[faction_key]
    table = {n: (f, k) for n, f, k in rule_table()}

    expected_seed = _parse_int(args.seed, "--seed") if args.seed is not None else None
    expected_games = _parse_int(args.games, "--games") if args.games is not None else None
    if expected_games is not None:
        _require(expected_games > 0, f"--games must be positive, got {expected_games}")

    control_run = load_run(
        args.control, role="control", expected_rule=None, expected_seed=expected_seed, expected_games=expected_games
    )
    if args.commit is not None:
        _require(
            isinstance(args.commit, str) and COMMIT_PREFIX_RE.match(args.commit) and control_run.commit.startswith(args.commit),
            f"--commit {args.commit!r} does not match validated artifact commit {control_run.commit}",
        )
    control = control_run.games

    arms, seen_rules = [], set()
    for spec in args.arm:
        name, sep, run = spec.partition("=")
        _require(sep and run, f"invalid --arm {spec!r} (expected RULE=RUN)")
        _require(name in table and table[name][0] == faction_key,
                 f"{name} is not a {faction_key} rule (see `ablate_report.py rules {faction_key}`)")
        _require(name not in seen_rules, f"duplicate --arm for rule {name!r}")
        seen_rules.add(name)
        arm_run = load_run(
            run, role=f"arm '{name}'", expected_rule=name, expected_seed=expected_seed, expected_games=expected_games
        )
        validate_pair(control_run, arm_run, name)
        arms.append((name, run, arm_run.games))

    sorted_seeds = sorted(int(s) for s in control)
    first_seed, last_seed, total_games = sorted_seeds[0], sorted_seeds[-1], len(control)
    control_rate, control_n = c.rate(control, faction)
    if control_n == 0:
        appearance_note = (
            f"{faction} observed in 0 of {total_games:,} games (0.0%; no observed appearances — "
            "win share, paired delta, and 95% CI are unavailable)."
        )
    else:
        appearance_note = f"{faction} observed in {control_n:,} of {total_games:,} games ({100.0 * control_n / total_games:.1f}%)."

    lines = [
        f"# {faction} rule ablation ({args.date})",
        "",
        "Every faction rule must move its faction's win share: switching a strength off lowers it, switching a "
        "drawback off raises it (designer, 2026-11-05). Paired census: six-empire Normal AI-only games drawing "
        "six distinct civilizations randomly from the full roster (`--players 6 --random-all-factions "
        "--difficulty hard`, no forced or excluded civilizations), the same seeds and seat assignments in "
        f"every arm (first seed {first_seed}), win share per observed {faction} seat, the difference taken "
        f"per paired game where {faction} appears (rule off minus control) with a 95% bootstrap interval "
        "over those observed games ([census.py](../../../../tools/sim/census.py)). The AI reads the switched "
        "rules too, so it never plans around a rule that is off.",
        "",
        f"Recorded clean checkout commit `{control_run.commit}` (run-time git status; not proof of compiled "
        f"binary identity); each arm {total_games:,} games per run; {appearance_note}",
        "",
        "| rule | kind | share (control to off) | delta, pp (95% CI) | first applies | verdict |",
        "|---|---|---|---|---|---|",
    ]
    notes, growth_rows = [], []
    for name, run, games in arms:
        kind = table[name][1]
        if control_n == 0:
            lines.append(f"| `{name}` | {kind} | n/a (0 appearances) | n/a (0 paired seats) | n/a | **unobserved** |")
            notes.append(f"- `{name}`: 0 paired observed seats, {len(games)} games, run `{run}`")
        elif control_n < MIN_PAIRED_SEATS:
            rate_off, _ = c.rate(games, faction)
            delta = 100.0 * (rate_off - control_rate)
            lines.append(
                f"| `{name}` | {kind} | {100 * control_rate:.2f}% to {100 * rate_off:.2f}% | "
                f"{delta:+.2f} (no CI; n={control_n} < {MIN_PAIRED_SEATS}) | "
                f"{first_applies(name, control, faction)} | **inconclusive** |"
            )
            notes.append(f"- `{name}`: {control_n} paired observed seats, {len(games)} games, run `{run}`")
        else:
            rate_off, _ = c.rate(games, faction)
            delta, (lo, hi), n = c.paired(control, games, faction)
            word = verdict(kind, delta, lo, hi)
            lines.append(
                f"| `{name}` | {kind} | {100 * control_rate:.2f}% to {100 * rate_off:.2f}% | "
                f"{delta:+.2f} [{lo:+.2f}, {hi:+.2f}] | {first_applies(name, control, faction)} | **{word}** |"
            )
            notes.append(f"- `{name}`: {n} paired observed seats, {len(games)} games, run `{run}`")
        if faction_key == "germany" and name == "germany_industry_food":
            on_growth, off_growth = german_growth(control), german_growth(games)
            for turn in (60, 120):
                on_n, on_cities, on_pop = on_growth[turn]
                off_n, off_cities, off_pop = off_growth[turn]
                growth_rows.append(
                    f"| T{turn} | {on_cities:.2f} ({on_n}) | {off_cities:.2f} ({off_n}) | "
                    f"{on_pop:.2f} ({on_n}) | {off_pop:.2f} ({off_n}) |"
                    if on_n and off_n else f"| T{turn} | n/a | n/a | n/a | n/a |"
                )
    lines += [
        "",
        "Verdicts: **pays** (a strength whose removal costs share, or a drawback whose removal raises it, "
        "with the CI excluding 0), **dead** (the CI includes 0 and |delta| < 1 pp), **backwards** "
        "(significant in the wrong direction), **inconclusive** (the CI includes 0 with |delta| >= 1 pp, or "
        f"fewer than {MIN_PAIRED_SEATS} paired observed seats: below {MIN_PAIRED_SEATS} games each game shifts "
        "win share by >5 pp and tiny resamples can collapse to degenerate bounds, so no CI is reported), "
        "**unobserved** (0 observed appearances across the paired games; no win share, delta, or CI). Only "
        f"games in which {faction} is drawn (about 6/13 of games in a six-player full-roster draw, at most one "
        "seat per game) contribute to the estimate and its 95% bootstrap interval.",
        "",
        "## Runs",
        "",
        f"- control: `{args.control}`",
        *notes,
        "",
        f"Seeds {first_seed}..{last_seed} ({total_games:,} games per run), "
        "`legatum-sim --players 6 --random-all-factions --difficulty hard`, arms differ only by `--rule-off`.",
        "",
    ]
    if growth_rows:
        lines += [
            "## German cities and population",
            "",
            "Means across German seats with a post-resolution sample; parenthesized counts are the sampled seats.",
            "",
            "| turn | cities, rule on | cities, rule off | population, rule on | population, rule off |",
            "|---|---:|---:|---:|---:|",
            *growth_rows,
            "",
        ]
    with open(args.out, "w") as f:
        f.write("\n".join(lines))
    print("\n".join(lines))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("rules")
    r.add_argument("faction")
    v = sub.add_parser("validate")
    v.add_argument("--control", required=True)
    v.add_argument("--commit", default=None)
    v.add_argument("--seed", default=None)
    v.add_argument("--games", type=int, default=None)
    p = sub.add_parser("report")
    p.add_argument("--faction", required=True)
    p.add_argument("--control", required=True)
    p.add_argument("--arm", action="append", required=True, metavar="RULE=RUN")
    p.add_argument("--out", required=True)
    p.add_argument("--commit", default=None)
    p.add_argument("--seed", default=None)
    p.add_argument("--games", type=int, default=None)
    p.add_argument("--date", default="")
    args = ap.parse_args()
    try:
        if args.cmd == "rules":
            rows = [(n, k) for n, f, k in rule_table() if f == args.faction.lower()]
            if not rows:
                valid = sorted({f for _, f, _ in rule_table()})
                sys.exit(f"no rules for faction {args.faction!r} (valid: {', '.join(valid)})")
            for n, k in rows:
                print(n, k)
        elif args.cmd == "validate":
            seed = _parse_int(args.seed, "--seed") if args.seed is not None else None
            games = _parse_int(args.games, "--games") if args.games is not None else None
            if games is not None:
                _require(games > 0, f"--games must be positive, got {games}")
            load_run(
                args.control, role="control", expected_rule=None,
                expected_commit=args.commit, expected_seed=seed, expected_games=games,
            )
        else:
            report(args)
    except ValueError as exc:
        sys.exit(f"ablate_report: {exc}")


if __name__ == "__main__":
    main()
