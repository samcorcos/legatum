#!/usr/bin/env python3
"""Faction-rule ablation: lists a faction's rules, validates runs, and writes the paired report.

  python3 -I tools/sim/ablate_report.py rules <faction>
      One line per rule of the faction: `<name> <strength|drawback>` (parsed from the
      `faction_rules!` table in crates/core/src/experiments.rs, the single source).

  python3 -I tools/sim/ablate_report.py validate --control RUN [--seed S] [--games N]
      Verify that RUN is a complete, compliant six-player random-all-factions Hard control run
      (`--players 6 --random-all-factions --difficulty hard`, no `--rule-off`).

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
  inconclusive: the CI includes 0 but |delta| >= 1 pp (too few games to say).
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

FORBIDDEN_FLAGS = frozenset({
    "--all-factions",
    "--factions",
    "--rotate-factions",
    "--include-faction",
    "--exclude-faction",
    "--exclude-factions",
    "--mirror",
    "--duel-matrix",
    "--duel-opponent",
    "--proxy",
    "--rotate-proxy",
    "--proxy-version",
    "--proxy-start",
    "--difficulty-rotation",
    "--strategy-matchups",
    "--strategies",
    "--replay",
    "--replay-export",
    "--tape-in",
    "--training",
    "--retrain",
})

SLICE_ONLY_FLAGS = frozenset({
    "--rule-off",
    "--label",
    "--out-dir",
    "--out",
    "--status-file",
    "--threads",
    "--seed",
    "--games",
    "--tape-out",
    "--decision-trace",
    "--archive",
    "--archive-dir",
    "--export-replays",
    "--analyze",
})

SETUP_CONFIG_KEYS = (
    "width",
    "height",
    "turn_limit",
    "legacy_all_war",
    "barbarians",
    "ai_alliances",
    "deals",
    "blitz",
    "industry",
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
}


@dataclass
class ValidatedRun:
    path: str
    role: str
    games: dict
    config_signature: tuple
    commit: str | None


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
    if not os.path.isdir(run):
        raise ValueError(f"run directory does not exist: {run}")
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
    if isinstance(value, bool):
        raise ValueError(f"{label} must be an integer, got boolean {value!r}")
    if isinstance(value, int):
        return value
    if isinstance(value, str) and value.isdigit():
        return int(value)
    raise ValueError(f"{label} must be a non-negative integer, got {value!r}")


def _parse_sim_command(command, context):
    if not isinstance(command, list) or len(command) < 2 or not all(isinstance(tok, str) and tok for tok in command):
        raise ValueError(f"{context}: missing or invalid meta.command (expected non-empty legatum-sim argv list)")
    flags = {}
    i = 1
    while i < len(command):
        tok = command[i]
        if not tok.startswith("--"):
            raise ValueError(f"{context}: unexpected positional argument {tok!r} in meta.command")
        if "=" in tok:
            flag, val = tok.split("=", 1)
            flags.setdefault(flag, []).append(val)
            i += 1
        else:
            flag = tok
            if i + 1 < len(command) and not command[i + 1].startswith("--"):
                flags.setdefault(flag, []).append(command[i + 1])
                i += 2
            else:
                flags.setdefault(flag, []).append(None)
                i += 1
    return flags


def _parse_rule_off_flag(values, context):
    rules = []
    for v in values:
        if v is None or not v.strip():
            raise ValueError(f"{context}: --rule-off requires a rule name")
        for part in v.split(","):
            name = part.strip()
            if name:
                rules.append(name)
    return sorted(set(rules))


def _lineup(game):
    players = sorted(game["players"], key=lambda p: p["id"])
    return tuple((p["id"], p["faction"], p.get("team"), p.get("difficulty")) for p in players)


def _setup_signature(meta, first_setup, flags):
    experiments = first_setup.get("rule_experiments") or {}
    if not isinstance(experiments, dict):
        raise ValueError("meta.first_setup.rule_experiments must be an object")
    other_experiments = tuple(
        sorted((k, json.dumps(v, sort_keys=True)) for k, v in experiments.items() if k != "faction_rules_off")
    )
    setup_fields = tuple((k, first_setup.get(k)) for k in SETUP_CONFIG_KEYS)
    cli_items = []
    for flag, vals in sorted(flags.items()):
        if flag in SLICE_ONLY_FLAGS:
            continue
        if flag == "--difficulty":
            norm = tuple(v.lower() if isinstance(v, str) else v for v in vals)
        elif flag == "--brain":
            norm = tuple(v.lower() if isinstance(v, str) else v for v in vals)
            if norm == (REQUIRED_BRAIN,):
                continue
        else:
            norm = tuple(vals)
        cli_items.append((flag, norm))
    return (
        meta.get("brain"),
        meta.get("safety_cap"),
        meta.get("turn_limit"),
        meta.get("rival_search"),
        bool(meta.get("deals", False)),
        setup_fields,
        other_experiments,
        tuple(cli_items),
    )


def load_run(run, *, role, expected_rule=None, expected_seed=None, expected_games=None):
    """Load and validate a compliant 6-player random-all-factions Hard ablation run."""
    paths = _find_report_paths(run)
    games = {}
    run_sig = None
    run_commit = None
    has_commit = False
    report_count = 0

    for path in paths:
        data = _read_json(path)
        if not (isinstance(data, dict) and {"meta", "summary", "games"} <= data.keys()):
            continue
        report_count += 1
        context = f"{role} ({os.path.basename(path)})"

        meta = data.get("meta")
        if not isinstance(meta, dict) or not meta:
            raise ValueError(f"{context}: missing or empty meta; cannot verify benchmark compliance")

        flags = _parse_sim_command(meta.get("command"), context)

        forbidden = sorted(FORBIDDEN_FLAGS & flags.keys())
        if forbidden:
            raise ValueError(f"{context}: non-compliant benchmark flag(s) {', '.join(forbidden)}")

        if meta.get("all_factions"):
            raise ValueError(f"{context}: meta.all_factions is true (must use --random-all-factions)")
        if meta.get("proxy") is not None:
            raise ValueError(f"{context}: proxy benchmark run is not valid for faction ablation")
        if meta.get("difficulty_rotation") is not None:
            raise ValueError(f"{context}: difficulty_rotation run is not valid for faction ablation")
        if meta.get("strategy_matchups") or meta.get("strategies"):
            raise ValueError(f"{context}: strategy-biased run is not valid for faction ablation")

        if "--random-all-factions" not in flags or any(v is not None for v in flags["--random-all-factions"]):
            raise ValueError(f"{context}: missing --random-all-factions in meta.command")

        players_vals = flags.get("--players")
        if players_vals != [str(REQUIRED_PLAYERS)]:
            raise ValueError(
                f"{context}: meta.command must specify --players {REQUIRED_PLAYERS} (got {players_vals!r})"
            )

        diff_vals = flags.get("--difficulty")
        if not diff_vals or any(not isinstance(v, str) or v.lower() != "hard" for v in diff_vals):
            raise ValueError(
                f"{context}: meta.command must specify --difficulty hard (got {diff_vals!r})"
            )

        brain = meta.get("brain")
        if brain != REQUIRED_BRAIN:
            raise ValueError(f"{context}: meta.brain must be {REQUIRED_BRAIN!r} (got {brain!r})")
        brain_vals = flags.get("--brain")
        if brain_vals and any(not isinstance(v, str) or v.lower() != REQUIRED_BRAIN for v in brain_vals):
            raise ValueError(f"{context}: meta.command --brain must be {REQUIRED_BRAIN!r} (got {brain_vals!r})")

        cmd_rules_off = _parse_rule_off_flag(flags.get("--rule-off", []), context)
        expected_rules_off = [] if expected_rule is None else [expected_rule]
        if cmd_rules_off != expected_rules_off:
            raise ValueError(
                f"{context}: meta.command --rule-off mismatch: expected {expected_rules_off!r}, got {cmd_rules_off!r}"
            )

        declared_games = _parse_int(meta.get("games"), f"{context}: meta.games")
        if declared_games <= 0:
            raise ValueError(f"{context}: meta.games must be positive, got {declared_games}")
        first_seed = _parse_int(meta.get("first_seed"), f"{context}: meta.first_seed")

        if "--games" in flags:
            cmd_games = _parse_int(flags["--games"][-1], f"{context}: --games")
            if cmd_games != declared_games:
                raise ValueError(f"{context}: meta.games ({declared_games}) != --games ({cmd_games})")
        if "--seed" in flags:
            cmd_seed = _parse_int(flags["--seed"][-1], f"{context}: --seed")
            if cmd_seed != first_seed:
                raise ValueError(f"{context}: meta.first_seed ({first_seed}) != --seed ({cmd_seed})")

        first_setup = meta.get("first_setup")
        if not isinstance(first_setup, dict):
            raise ValueError(f"{context}: missing or invalid meta.first_setup")
        if "seed" in first_setup and _parse_int(first_setup["seed"], f"{context}: first_setup.seed") != first_seed:
            raise ValueError(
                f"{context}: meta.first_setup.seed ({first_setup['seed']!r}) != meta.first_seed ({first_seed})"
            )

        setup_players = first_setup.get("players")
        if not isinstance(setup_players, list) or len(setup_players) != REQUIRED_PLAYERS:
            got_n = len(setup_players) if isinstance(setup_players, list) else type(setup_players).__name__
            raise ValueError(
                f"{context}: meta.first_setup.players must have {REQUIRED_PLAYERS} players (got {got_n})"
            )
        setup_factions = []
        for idx, p in enumerate(setup_players):
            if not isinstance(p, dict):
                raise ValueError(f"{context}: meta.first_setup.players[{idx}] is not an object")
            if p.get("is_human"):
                raise ValueError(f"{context}: meta.first_setup.players[{idx}] is human (must be AI-only)")
            if p.get("difficulty") != REQUIRED_DIFFICULTY:
                raise ValueError(
                    f"{context}: meta.first_setup.players[{idx}] difficulty is {p.get('difficulty')!r}, "
                    f"expected {REQUIRED_DIFFICULTY!r}"
                )
            fac = p.get("faction")
            if not isinstance(fac, str) or not fac:
                raise ValueError(f"{context}: meta.first_setup.players[{idx}] has missing faction")
            setup_factions.append(fac)
        if len(set(setup_factions)) != REQUIRED_PLAYERS:
            raise ValueError(f"{context}: meta.first_setup.players factions are not distinct: {setup_factions}")

        setup_experiments = first_setup.get("rule_experiments") or {}
        if not isinstance(setup_experiments, dict):
            raise ValueError(f"{context}: meta.first_setup.rule_experiments must be an object")
        setup_rules_off = setup_experiments.get("faction_rules_off") or []
        if not isinstance(setup_rules_off, list) or sorted(setup_rules_off) != expected_rules_off:
            raise ValueError(
                f"{context}: meta.first_setup.rule_experiments.faction_rules_off mismatch: "
                f"expected {expected_rules_off!r}, got {setup_rules_off!r}"
            )

        sig = _setup_signature(meta, first_setup, flags)
        source = meta.get("source")
        commit = source.get("commit") if isinstance(source, dict) else None
        if run_sig is None:
            run_sig = sig
            run_commit = commit
            has_commit = True
        else:
            if sig != run_sig:
                raise ValueError(f"{context}: slice settings differ from earlier slice in {role}")
            if has_commit and commit != run_commit:
                raise ValueError(
                    f"{context}: slice source.commit ({commit!r}) differs from earlier slice ({run_commit!r})"
                )

        raw_games = data.get("games")
        if not isinstance(raw_games, list):
            raise ValueError(f"{context}: games must be a list")
        if len(raw_games) != declared_games:
            raise ValueError(
                f"{context}: incomplete slice: meta.games={declared_games}, found {len(raw_games)} game record(s)"
            )

        slice_seeds = set()
        expected_slice_seeds = {str(first_seed + i) for i in range(declared_games)}
        for idx, raw_game in enumerate(raw_games):
            if not isinstance(raw_game, dict):
                raise ValueError(f"{context}: games[{idx}] is not an object")
            if raw_game.get("panic") or raw_game.get("outcome") == "panic":
                raise ValueError(f"{context}: incomplete run: game seed {raw_game.get('seed')!r} panicked")
            if raw_game.get("mirrored"):
                raise ValueError(f"{context}: mirrored game seed {raw_game.get('seed')!r} is not compliant")
            seed_int = _parse_int(raw_game.get("seed"), f"{context}: games[{idx}].seed")
            seed = str(seed_int)
            if seed not in expected_slice_seeds:
                raise ValueError(
                    f"{context}: game seed {seed} outside declared range {first_seed}..{first_seed + declared_games - 1}"
                )
            if seed in slice_seeds or seed in games:
                raise ValueError(f"{context}: duplicate seed {seed}")
            slice_seeds.add(seed)

            players = raw_game.get("players")
            if not isinstance(players, list) or len(players) != REQUIRED_PLAYERS:
                got_n = len(players) if isinstance(players, list) else type(players).__name__
                raise ValueError(
                    f"{context}: game seed {seed} must have {REQUIRED_PLAYERS} players (got {got_n})"
                )
            seat_ids = []
            seat_factions = []
            winners = set(raw_game.get("winner_players") or [])
            enriched_players = []
            for p_idx, player in enumerate(players):
                if not isinstance(player, dict):
                    raise ValueError(f"{context}: game seed {seed} players[{p_idx}] is not an object")
                pid = player.get("id")
                if isinstance(pid, bool) or not isinstance(pid, int):
                    raise ValueError(f"{context}: game seed {seed} players[{p_idx}] has invalid id {pid!r}")
                fac = player.get("faction")
                if not isinstance(fac, str) or not fac:
                    raise ValueError(f"{context}: game seed {seed} seat {pid} has missing faction")
                diff = player.get("difficulty")
                if diff != REQUIRED_DIFFICULTY:
                    raise ValueError(
                        f"{context}: game seed {seed} seat {pid} difficulty is {diff!r}, expected {REQUIRED_DIFFICULTY!r}"
                    )
                p_brain = player.get("brain")
                if p_brain is not None and p_brain != REQUIRED_BRAIN:
                    raise ValueError(
                        f"{context}: game seed {seed} seat {pid} brain is {p_brain!r}, expected {REQUIRED_BRAIN!r}"
                    )
                seat_ids.append(pid)
                seat_factions.append(fac)
                enriched = dict(player)
                enriched["won"] = pid in winners
                enriched_players.append(enriched)
            if sorted(seat_ids) != list(range(REQUIRED_PLAYERS)):
                raise ValueError(
                    f"{context}: game seed {seed} seat ids must be 0..{REQUIRED_PLAYERS - 1}, got {sorted(seat_ids)}"
                )
            if len(set(seat_factions)) != REQUIRED_PLAYERS:
                raise ValueError(f"{context}: game seed {seed} factions are not distinct: {seat_factions}")

            game_copy = dict(raw_game)
            game_copy["players"] = enriched_players
            games[seed] = game_copy

        if slice_seeds != expected_slice_seeds:
            missing = sorted(expected_slice_seeds - slice_seeds, key=int)
            raise ValueError(
                f"{context}: incomplete slice seed coverage: missing {len(missing)} seed(s) "
                f"(e.g. {', '.join(missing[:5])})"
            )

        first_game = games[str(first_seed)]
        first_game_factions = [p["faction"] for p in sorted(first_game["players"], key=lambda p: p["id"])]
        if first_game_factions != setup_factions:
            raise ValueError(
                f"{context}: meta.first_setup.players {setup_factions} != seed {first_seed} lineup {first_game_factions}"
            )

    if report_count == 0 or not games:
        raise ValueError(f"{role}: no sim reports under {run}")

    sorted_seeds = sorted(int(s) for s in games)
    contiguous_seeds = {str(sorted_seeds[0] + i) for i in range(len(sorted_seeds))}
    if set(games.keys()) != contiguous_seeds:
        missing = sorted(contiguous_seeds - set(games.keys()), key=int)
        raise ValueError(
            f"{role}: non-contiguous seed range {sorted_seeds[0]}..{sorted_seeds[-1]} "
            f"({len(games)} games; missing seeds e.g. {', '.join(missing[:5])})"
        )

    if expected_games is not None and len(games) != expected_games:
        raise ValueError(f"{role}: expected {expected_games} games, found {len(games)}")
    if expected_seed is not None and expected_games is not None:
        want_seeds = {str(expected_seed + i) for i in range(expected_games)}
        actual_seeds = set(games.keys())
        if actual_seeds != want_seeds:
            missing = sorted(want_seeds - actual_seeds, key=int)
            extra = sorted(actual_seeds - want_seeds, key=int)
            raise ValueError(
                f"{role}: seed coverage mismatch for {expected_seed}..{expected_seed + expected_games - 1}: "
                f"missing {len(missing)}, unexpected {len(extra)}"
            )
    elif expected_seed is not None and sorted_seeds[0] != expected_seed:
        raise ValueError(f"{role}: first seed mismatch: expected {expected_seed}, found {sorted_seeds[0]}")

    return ValidatedRun(path=run, role=role, games=games, config_signature=run_sig, commit=run_commit)


def validate_pair(control_run, arm_run, rule_name):
    """Verify that control and arm runs share identical settings, seeds, and per-seed lineups."""
    if control_run.commit != arm_run.commit:
        raise ValueError(
            f"arm '{rule_name}': engine commit mismatch (control={control_run.commit!r}, arm={arm_run.commit!r})"
        )
    if control_run.config_signature != arm_run.config_signature:
        raise ValueError(
            f"arm '{rule_name}': run configuration differs from control outside --rule-off"
        )

    control_seeds = set(control_run.games.keys())
    arm_seeds = set(arm_run.games.keys())
    if control_seeds != arm_seeds:
        missing = sorted(control_seeds - arm_seeds, key=int)
        extra = sorted(arm_seeds - control_seeds, key=int)
        parts = []
        if missing:
            parts.append(f"missing {len(missing)} control seed(s) (e.g. {', '.join(missing[:5])})")
        if extra:
            parts.append(f"unexpected {len(extra)} extra seed(s) (e.g. {', '.join(extra[:5])})")
        raise ValueError(f"arm '{rule_name}': seed pair mismatch vs control: {'; '.join(parts)}")

    for seed in sorted(control_seeds, key=int):
        before = _lineup(control_run.games[seed])
        after = _lineup(arm_run.games[seed])
        if before != after:
            raise ValueError(
                f"arm '{rule_name}': lineup/seat assignment mismatch on seed {seed}: "
                f"control={before}, arm={after}"
            )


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
    "mongols_commerce", "mongols_keshig", "mongols_no_terrain",
    "sparta_veterans", "sparta_no_wounds", "sparta_phalanx", "sparta_premium",
    "athens_lyceum", "athens_ruins", "athens_weak_markets", "aztecs_flower_wars",
    "aztecs_no_horses",
}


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
    if rule.endswith("_goal") and rule != "germany_goal":
        turns = [(g.get("telemetry") or {}).get("faction_goal_turns", {}).get(str(p["id"])) for g, p in rows.values()]
        got = [t for t in turns if t is not None]
        return f"first scores median T{median(got):.0f} ({100 * len(got) // n}% of seats ever hold it)" if got else "never scored"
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
    if rule == "germany_goal":
        turns = [(g.get("telemetry") or {}).get("faction_goal_turns", {}).get(str(p["id"])) for g, p in rows.values()]
        got = [t for t in turns if t is not None]
        return f"first scores median T{median(got):.0f} ({100 * len(got) // n}% of seats ever hold it)" if got else "never scored"
    if rule == "germany_industry_projects":
        used = [sum(((g.get("telemetry") or {}).get("germany_project_city_turns") or {}).values()) for g, _ in rows.values()]
        share = 100 * sum(1 for u in used if u) // n
        return f"no first-turn telemetry; used in {share}% of games ({statistics.mean(used):.1f} city-turns per game, all Germany seats)"
    return "n/a (no telemetry)"


def report(args):
    c = census()
    faction_key = args.faction.lower()
    if faction_key not in FACTION_NAMES:
        raise ValueError(f"unknown faction {args.faction!r} (valid: {', '.join(sorted(FACTION_NAMES))})")
    faction = FACTION_NAMES[faction_key]
    table = {n: (f, k) for n, f, k in rule_table()}

    expected_seed = _parse_int(args.seed, "--seed") if args.seed is not None else None
    expected_games = _parse_int(args.games, "--games") if args.games is not None else None
    if expected_games is not None and expected_games <= 0:
        raise ValueError(f"--games must be positive, got {expected_games}")

    control_run = load_run(
        args.control,
        role="control",
        expected_rule=None,
        expected_seed=expected_seed,
        expected_games=expected_games,
    )
    control = control_run.games

    arms = []
    seen_rules = set()
    for spec in args.arm:
        name, sep, run = spec.partition("=")
        if not sep or not run:
            raise ValueError(f"invalid --arm {spec!r} (expected RULE=RUN)")
        if name not in table or table[name][0] != faction_key:
            raise ValueError(f"{name} is not a {faction_key} rule (see `ablate_report.py rules {faction_key}`)")
        if name in seen_rules:
            raise ValueError(f"duplicate --arm for rule {name!r}")
        seen_rules.add(name)
        arm_run = load_run(
            run,
            role=f"arm '{name}'",
            expected_rule=name,
            expected_seed=expected_seed,
            expected_games=expected_games,
        )
        validate_pair(control_run, arm_run, name)
        arms.append((name, run, arm_run.games))

    sorted_seeds = sorted((int(s) for s in control.keys()))
    first_seed = expected_seed if expected_seed is not None else sorted_seeds[0]
    last_seed = sorted_seeds[-1]
    total_games = len(control)

    control_rate, control_n = c.rate(control, faction)
    observed_pct = 100.0 * control_n / total_games
    if control_n == 0:
        appearance_note = (
            f"{faction} observed in 0 of {total_games:,} games (0.0%; no observed appearances — "
            "win share, paired delta, and 95% CI are unavailable)."
        )
    else:
        appearance_note = (
            f"{faction} observed in {control_n:,} of {total_games:,} games ({observed_pct:.1f}%)."
        )

    lines = [
        f"# {faction} rule ablation ({args.date})",
        "",
        "Every faction rule must move its faction's win share: switching a strength off lowers it, switching a "
        "drawback off raises it (designer, 2026-11-05). Paired census: six-empire Hard AI-only games drawing "
        "six distinct civilizations randomly from the full roster (`--players 6 --random-all-factions "
        "--difficulty hard`, no forced or excluded civilizations), the same seeds and seat assignments in "
        f"every arm (first seed {first_seed}), win share per observed {faction} seat, the difference taken "
        f"per paired game where {faction} appears (rule off minus control) with a 95% bootstrap interval "
        "over those observed games ([census.py](../../../../tools/sim/census.py)). The AI reads the switched "
        "rules too, so it never plans around a rule that is off.",
        "",
        f"Engine commit `{args.commit}`; each arm {total_games:,} games per run; {appearance_note}",
        "",
        "| rule | kind | share (control to off) | delta, pp (95% CI) | first applies | verdict |",
        "|---|---|---|---|---|---|",
    ]
    notes = []
    growth_rows = []
    for name, run, games in arms:
        kind = table[name][1]
        if control_n == 0:
            lines.append(
                f"| `{name}` | {kind} | n/a (0 appearances) | n/a (0 paired seats) | n/a | **unobserved** |"
            )
            notes.append(f"- `{name}`: 0 paired observed seats, {len(games)} games, run `{run}`")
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
        "(significant in the wrong direction), **inconclusive** (the CI includes 0 but |delta| is 1 pp or more: "
        "too few games), **unobserved** (0 observed appearances of the faction across the paired games; no win "
        f"share, delta, or CI). Only games in which {faction} is drawn (about 6/13 of games in a six-player "
        "full-roster draw, at most one seat per game) contribute to the estimate and its 95% bootstrap interval.",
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
    v.add_argument("--seed", default=None)
    v.add_argument("--games", type=int, default=None)
    p = sub.add_parser("report")
    p.add_argument("--faction", required=True)
    p.add_argument("--control", required=True)
    p.add_argument("--arm", action="append", required=True, metavar="RULE=RUN")
    p.add_argument("--out", required=True)
    p.add_argument("--commit", default="unknown")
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
            if games is not None and games <= 0:
                raise ValueError(f"--games must be positive, got {games}")
            load_run(args.control, role="control", expected_rule=None, expected_seed=seed, expected_games=games)
        else:
            report(args)
    except ValueError as exc:
        sys.exit(f"ablate_report: {exc}")


if __name__ == "__main__":
    main()
