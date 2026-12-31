#!/usr/bin/env python3
"""Human-Playtest Checkpoint & Proxy-vs-Normal Benchmark Runner and Reporter (#1104).

Complements 6p Normal FFA benchmarks by evaluating Normal AI against:
  1. Proxy-vs-Normal lobbies (`legatum-sim --proxy ... --difficulty hard`), reporting
     Proxy win rate, Normal stop rate, Proxy survival rate, median win turns, and
     paired baseline-vs-candidate deltas with exact two-sided McNemar p-values.
  2. Curated checkpoint scenarios cut from recorded games
     (`tools/sim/fixtures/human-checkpoints.json`) via `legatum-sim scenario`,
     reporting per-checkpoint and per-category Normal hold/win rates and paired deltas.
     Normal plays the scenario's seat, which in most checkpoints is the side the human played.
  3. Recorded human games (`tools/sim/fixtures/human-games/`, `human_replay.py`): the human's
     recorded orders, and a scripted stand-in for them, against the AI under test from turn 1,
     plus Normal in the human's seat racing the human's city count.

A paired run ends with `Gate: PASS` or `Gate: FAIL` (exit code 1) by the rule in `gate()`.

Subcommands:
  run     Execute legatum-sim for proxy and/or checkpoints and write summary.json + report.md.
  report  Generate report.md (and optional summary.json) from existing legatum-sim JSON outputs.
"""

from __future__ import annotations

import argparse
import glob
import json
import math
import os
import statistics
import subprocess
import tempfile
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent.parent
DEFAULT_MANIFEST = SCRIPT_DIR / "fixtures" / "human-checkpoints.json"

sys.path.insert(0, str(SCRIPT_DIR))
from summarize_matrix import mcnemar_two_sided_p  # noqa: E402
import human_replay  # noqa: E402

DEFAULT_GAMES = human_replay.DEFAULT_GAMES
ALPHA = 0.05  # McNemar significance for a checkpoint or proxy regression


def gate(report: dict[str, Any]) -> list[str]:
    """Reasons a paired run fails; empty means PASS.

    - proxy: the candidate panics, or Normal stops the proxy less often with McNemar p < ALPHA;
    - checkpoints: pooled, or any category (`defense` included), loses more runs than it gains
      with McNemar p < ALPHA;
    - replay: `human_replay.verdict` (a recorded conquest lands more often, the human seat is
      countered less often, or Normal in the human seat founds fewer cities, beyond the margins).
    """
    fails = []
    proxy = report.get("proxy")
    if proxy and "gate_verdict" in proxy:
        if proxy["gate_verdict"] != "OK":
            fails.append(f"proxy: {proxy['gate_verdict']} ({proxy['gate_reason']})")
        flips = proxy["hard_stop_flips"]
        if flips["lost"] > flips["gained"] and flips["mcnemar_p"] < ALPHA:
            fails.append(
                f"proxy: Normal stop rate {proxy['hard_stop_delta_pp']:+.1f} points "
                f"(McNemar p = {flips['mcnemar_p']:.3f})"
            )
    cps = report.get("checkpoints")
    if cps and "flips" in cps:
        groups = [("pooled", cps["flips"])] + [
            (f"category {name}", {k: roll[k] for k in ("gained", "lost", "mcnemar_p")})
            for name, roll in cps["by_category"].items()
        ]
        for name, f in groups:
            if f["lost"] > f["gained"] and f["mcnemar_p"] < ALPHA:
                fails.append(
                    f"checkpoints {name}: {f['lost']} runs lost vs {f['gained']} gained "
                    f"(McNemar p = {f['mcnemar_p']:.3f})"
                )
    if report.get("replay"):
        fails += human_replay.verdict(report["replay"])
    return fails


def gate_text(report: dict[str, Any], paired: bool) -> str:
    if not paired:
        return "Gate: no verdict (single arm; pass --cand-bin or --cand-params for a paired run)"
    fails = gate(report)
    if not fails:
        return "Gate: PASS"
    return "Gate: FAIL\n" + "\n".join(f"- {f}" for f in fails)


def wilson_ci95(wins: int, n: int) -> tuple[float, float]:
    """95% Wilson score interval as (lo, hi) in [0, 1]."""
    if n <= 0:
        return (0.0, 0.0)
    z = 1.959964
    p = wins / n
    den = 1.0 + z * z / n
    center = (p + z * z / (2.0 * n)) / den
    radius = z * math.sqrt(max(0.0, p * (1.0 - p) / n + z * z / (4.0 * n * n))) / den
    return (max(0.0, center - radius), min(1.0, center + radius))


def median_or_none(values: list[float | int]) -> float | None:
    return float(statistics.median(values)) if values else None


def load_manifest(
    path: Path,
    *,
    smoke_only: bool = False,
    category: str | None = None,
    split: str | None = None,
    ids: list[str] | None = None,
) -> dict[str, Any]:
    data = json.loads(path.read_text(encoding="utf-8"))
    checkpoints = list(data.get("checkpoints", []))
    if smoke_only:
        checkpoints = [c for c in checkpoints if c.get("smoke")]
    if category:
        checkpoints = [c for c in checkpoints if c.get("category") == category]
    if split:
        checkpoints = [c for c in checkpoints if c.get("split") == split]
    if ids:
        wanted = set(ids)
        checkpoints = [c for c in checkpoints if c["id"] in wanted]
        found = {c["id"] for c in checkpoints}
        missing = sorted(wanted - found)
        if missing:
            raise ValueError(f"Unknown checkpoint id(s) in manifest: {', '.join(missing)}")
    return {
        "version": data.get("version", 1),
        "description": data.get("description", ""),
        "categories": data.get("categories", {}),
        "checkpoints": checkpoints,
    }


def _normalize_setup_protocol(setup: dict[str, Any]) -> dict[str, Any]:
    """Normalize GameSetup fields serialized by legatum-sim, excluding per-game seed/factions."""
    norm: dict[str, Any] = {
        "legacy_all_war": False,
        "barbarians": False,
        "ai_alliances": False,
        "deals": False,
        "rule_experiments": {},
    }
    for k, v in setup.items():
        if k in ("seed", "players"):
            continue
        norm[k] = v
    players = setup.get("players")
    if isinstance(players, list):
        norm["player_count"] = len(players)
        norm["player_seats"] = [
            {
                "team": p.get("team"),
                "is_human": bool(p.get("is_human", False)),
                "difficulty": p.get("difficulty"),
            }
            for p in players
            if isinstance(p, dict)
        ]
    else:
        norm["player_count"] = None
        norm["player_seats"] = None
    return norm


_PER_SHARD_CLI_FLAGS_WITH_VALUE = {
    "--seed",
    "--games",
    "--out-dir",
    "--label",
    "--threads",
    "--tape-out",
    "--out",
    "--json",
    "--status-file",
}


def _normalize_command_treatment(command: Any) -> list[str] | None:
    """Normalize RunMeta.command for within-arm treatment comparison.

    Drops argv[0] and per-shard varying flags (`--seed`, `--games`, `--out-dir`,
    `--label`, `--threads`, etc.) while keeping all treatment flags such as
    `--legacy-hard`, `--ai-params`, `--search`, etc.
    """
    if not isinstance(command, list) or not command:
        return None
    args = [str(x) for x in command[1:]]
    kept: list[str] = []
    i = 0
    while i < len(args):
        tok = args[i]
        if tok in _PER_SHARD_CLI_FLAGS_WITH_VALUE:
            i += 2
            continue
        if any(tok.startswith(f"{flag}=") for flag in _PER_SHARD_CLI_FLAGS_WITH_VALUE):
            i += 1
            continue
        kept.append(tok)
        i += 1
    return kept


def _extract_meta_treatment(meta: dict[str, Any], payload: dict[str, Any] | None = None) -> dict[str, Any]:
    """Extract treatment-defining fields that must stay constant across shards of one arm."""
    top_ai_params = payload.get("ai_params") if isinstance(payload, dict) else None
    top_opp_params = payload.get("opponent_params") if isinstance(payload, dict) else None
    return {
        "brain": meta.get("brain"),
        "ai_params": top_ai_params if top_ai_params is not None else meta.get("ai_params"),
        "opponent_params": top_opp_params if top_opp_params is not None else meta.get("opponent_params"),
        "search": meta.get("search"),
        "command_treatment": _normalize_command_treatment(meta.get("command")),
    }


def _extract_shard_opponent_brains(file_games: list[dict[str, Any]]) -> list[str]:
    """Return sorted distinct non-proxy opponent brain prefixes in a shard."""
    prefixes: set[str] = set()
    for g in file_games:
        if _is_panic(g):
            continue
        proxy_seat = detect_proxy_seat(g)
        for p in g.get("players") or []:
            if int(p["id"]) == proxy_seat:
                continue
            brain = p.get("brain")
            if brain is not None:
                prefixes.add(str(brain).split(":", 1)[0])
    return sorted(prefixes)


def _command_has_random_all_factions(command: Any) -> bool:
    """Return True if RunMeta.command includes `--random-all-factions`; missing means False."""
    return isinstance(command, list) and any(str(tok) == "--random-all-factions" for tok in command)


def _extract_meta_protocol(meta: dict[str, Any]) -> dict[str, Any]:
    """Extract protocol-relevant fields from legatum-sim RunMeta."""
    proxy = meta.get("proxy")
    proxy_proto = None
    if isinstance(proxy, dict):
        proxy_proto = {
            "seat": proxy.get("seat"),
            "rotate": proxy.get("rotate"),
            "difficulty": proxy.get("difficulty"),
            "start": proxy.get("start"),
            "version": proxy.get("version"),
            "opening": proxy.get("opening"),
        }
    setup = meta.get("first_setup")
    setup_proto = _normalize_setup_protocol(setup) if isinstance(setup, dict) else None
    return {
        "proxy": proxy_proto,
        "proxy_version": meta.get("proxy_version"),
        "difficulty_rotation": meta.get("difficulty_rotation"),
        "strategies": meta.get("strategies") or [],
        "strategy_matchups": bool(meta.get("strategy_matchups", False)),
        "all_factions": bool(meta.get("all_factions", False)),
        "random_all_factions": _command_has_random_all_factions(meta.get("command")),
        "safety_cap": meta.get("safety_cap"),
        "turn_limit": meta.get("turn_limit"),
        "first_setup": setup_proto,
    }


def _proxy_lobby_info(
    games: dict[int, dict[str, Any]],
    protocol: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Derive lobby size and roster type from RunMeta protocol and/or game records."""
    player_count: int | None = None
    if isinstance(protocol, dict):
        first_setup = protocol.get("first_setup")
        if isinstance(first_setup, dict) and isinstance(first_setup.get("player_count"), int):
            player_count = int(first_setup["player_count"])

    observed_counts = {
        len(g.get("players") or [])
        for g in games.values()
        if not _is_panic(g) and isinstance(g.get("players"), list)
    }
    if len(observed_counts) > 1:
        raise ValueError(
            f"Inconsistent player counts across proxy games: {sorted(observed_counts)}"
        )
    if observed_counts:
        observed = next(iter(observed_counts))
        if player_count is not None and player_count != observed:
            raise ValueError(
                f"Proxy metadata player_count ({player_count}) does not match games ({observed})"
            )
        if player_count is None:
            player_count = observed

    if isinstance(protocol, dict):
        random_all = bool(protocol.get("random_all_factions", False))
        if random_all:
            roster_type = "random_all_factions"
        elif protocol.get("all_factions"):
            roster_type = "all_factions"
        else:
            roster_type = "legacy_default"
    else:
        random_all = None
        roster_type = "unknown"

    return {
        "player_count": player_count,
        "random_all_factions": random_all,
        "roster_type": roster_type,
    }


def load_proxy_run(path_or_dir: Path, prefix: str | None = None) -> dict[str, Any]:
    """Load legatum-sim proxy games + run metadata, verifying shard seed coverage."""
    if path_or_dir.is_file():
        paths = [path_or_dir]
    elif path_or_dir.is_dir():
        pattern = f"{prefix}_*.json" if prefix else "*.json"
        paths = [Path(p) for p in sorted(glob.glob(str(path_or_dir / pattern)))]
        if not paths:
            raise ValueError(f"No JSON files matching {pattern!r} in {path_or_dir}")
    else:
        raise ValueError(f"Proxy input path does not exist: {path_or_dir}")

    games: dict[int, dict[str, Any]] = {}
    metas: list[dict[str, Any]] = []
    protocols: list[dict[str, Any]] = []
    treatments: list[dict[str, Any]] = []
    shard_opp_brains: list[list[str]] = []
    planned_seeds: set[int] = set()
    has_planned_seeds = False

    for path in paths:
        payload = json.loads(path.read_text(encoding="utf-8"))
        file_games = payload.get("games")
        if not isinstance(file_games, list):
            raise ValueError(f"Missing games list in {path.name}")
        file_seed_set: set[int] = set()
        for g in file_games:
            seed = int(g["seed"])
            if seed in games:
                raise ValueError(f"Duplicate seed {seed} in {path.name}")
            games[seed] = g
            file_seed_set.add(seed)

        opp_brains = _extract_shard_opponent_brains(file_games)
        if opp_brains:
            if shard_opp_brains and opp_brains != shard_opp_brains[0]:
                raise ValueError(
                    f"Inconsistent opponent treatment across shards in {path.name}: "
                    f"opponent brains {opp_brains} != {shard_opp_brains[0]}"
                )
            shard_opp_brains.append(opp_brains)

        meta = payload.get("meta")
        if isinstance(meta, dict):
            metas.append(meta)
            proto = _extract_meta_protocol(meta)
            if protocols and proto != protocols[0]:
                raise ValueError(
                    f"Inconsistent proxy protocol across shards in {path.name}: "
                    f"{proto} != {protocols[0]}"
                )
            protocols.append(proto)

            treatment = _extract_meta_treatment(meta, payload)
            if treatments and treatment != treatments[0]:
                raise ValueError(
                    f"Inconsistent opponent treatment across shards in {path.name}: "
                    f"{treatment} != {treatments[0]}"
                )
            treatments.append(treatment)

            first_seed_raw = meta.get("first_seed")
            expected_count = meta.get("games")
            if first_seed_raw is not None and expected_count is not None:
                has_planned_seeds = True
                first_seed = int(first_seed_raw)
                expected = set(range(first_seed, first_seed + int(expected_count)))
                if file_seed_set != expected:
                    missing = sorted(expected - file_seed_set)
                    extra = sorted(file_seed_set - expected)
                    raise ValueError(
                        f"Incomplete planned seed coverage in {path.name}: "
                        f"missing {len(missing)}, extra {len(extra)}"
                    )
                planned_seeds.update(expected)

    if metas and len(metas) != len(paths):
        raise ValueError(f"Some proxy shard files in {path_or_dir} are missing run metadata")

    return {
        "games": games,
        "metas": metas,
        "protocol": protocols[0] if protocols else None,
        "planned_seeds": sorted(planned_seeds) if has_planned_seeds else None,
    }


def load_proxy_games(path_or_dir: Path, prefix: str | None = None) -> dict[int, dict[str, Any]]:
    """Backwards-compatible helper returning only the seed->game dict."""
    return load_proxy_run(path_or_dir, prefix=prefix)["games"]


def detect_proxy_seat(game: dict[str, Any]) -> int:
    telemetry = game.get("telemetry") or {}
    proxy_meta = telemetry.get("proxy")
    if isinstance(proxy_meta, dict) and proxy_meta.get("seat") is not None:
        return int(proxy_meta["seat"])
    players = game.get("players") or []
    proxy_players = [
        p for p in players if str(p.get("brain", "")).lower().startswith("proxy")
    ]
    if len(proxy_players) == 1:
        return int(proxy_players[0]["id"])
    raise ValueError(
        f"Seed {game.get('seed')}: unable to identify unique proxy seat "
        f"(found {len(proxy_players)} proxy brain entries)"
    )


def _proxy_identity(game: dict[str, Any], proxy_seat: int) -> dict[str, Any]:
    """Extract per-game Proxy identity (version, brain, opponent difficulties) for protocol checks."""
    telemetry = game.get("telemetry") or {}
    proxy_meta = telemetry.get("proxy") if isinstance(telemetry.get("proxy"), dict) else {}
    players = game.get("players") or []
    proxy_player = next((p for p in players if int(p["id"]) == proxy_seat), None)
    if proxy_player is None:
        raise ValueError(f"Seed {game.get('seed')}: proxy seat {proxy_seat} not in players list")

    proxy_brain = proxy_meta.get("benchmark_brain") or proxy_player.get("brain")
    proxy_version = proxy_meta.get("proxy_version")
    opp_difficulties = tuple(
        (int(p["id"]), str(p.get("difficulty", "")))
        for p in players
        if int(p["id"]) != proxy_seat
    )
    return {
        "proxy_seat": proxy_seat,
        "proxy_version": proxy_version,
        "proxy_brain": str(proxy_brain) if proxy_brain is not None else None,
        "player_count": len(players),
        "opp_difficulties": opp_difficulties,
    }


def _is_panic(game: dict[str, Any]) -> bool:
    return bool(game.get("panic")) or str(game.get("outcome", "")).lower() == "panic"


def _winner_players(game: dict[str, Any]) -> list[int]:
    if "winner_players" in game and game["winner_players"] is not None:
        return [int(x) for x in game["winner_players"]]
    return [int(p["id"]) for p in (game.get("players") or []) if p.get("won")]


def _validate_hard_opponents(game: dict[str, Any], proxy_seat: int) -> None:
    players = game.get("players") or []
    non_hard = [
        (int(p["id"]), p.get("difficulty"))
        for p in players
        if int(p["id"]) != proxy_seat and str(p.get("difficulty") or "").lower() != "hard"
    ]
    if non_hard:
        raise ValueError(
            f"Seed {game.get('seed')}: Proxy-vs-Normal benchmark requires Normal opponents "
            f"(found non-Normal seat(s): {non_hard})"
        )


def _seed_coverage_summary(seeds: list[int]) -> dict[str, Any]:
    if not seeds:
        return {
            "seed_coverage_contiguous": True,
            "missing_seed_gaps": 0,
            "missing_seed_sample": [],
        }
    unique = sorted(set(seeds))
    missing_count = (unique[-1] - unique[0] + 1) - len(unique)
    sample: list[int] = []
    if missing_count > 0:
        for prev, nxt in zip(unique, unique[1:]):
            if nxt > prev + 1:
                take = min(nxt - prev - 1, 10 - len(sample))
                sample.extend(range(prev + 1, prev + 1 + take))
                if len(sample) >= 10:
                    break
    return {
        "seed_coverage_contiguous": missing_count == 0,
        "missing_seed_gaps": missing_count,
        "missing_seed_sample": sample,
    }


def _classify_proxy_game(game: dict[str, Any]) -> dict[str, Any]:
    proxy_seat = detect_proxy_seat(game)
    _validate_hard_opponents(game, proxy_seat)
    players = game.get("players") or []
    proxy_player = next((p for p in players if int(p["id"]) == proxy_seat), None)
    if proxy_player is None:
        raise ValueError(f"Seed {game.get('seed')}: proxy seat {proxy_seat} not in players list")

    outcome = str(game.get("outcome", "")).lower()
    winners = _winner_players(game)
    turns = int(game.get("turns", 0))
    stalled = outcome in ("stalled", "unfinished")
    draw = (not stalled) and (outcome == "draw" or not winners)
    proxy_win = (not stalled) and (not draw) and (proxy_seat in winners)
    hard_stop = (not stalled) and (not draw) and bool(winners) and (proxy_seat not in winners)
    return {
        "proxy_seat": proxy_seat,
        "faction": str(proxy_player.get("faction", "Unknown")),
        "proxy_alive": bool(proxy_player.get("alive", False)),
        "turns": turns,
        "stalled": stalled,
        "draw": draw,
        "proxy_win": proxy_win,
        "hard_stop": hard_stop,
    }


def summarize_proxy_arm(
    games: dict[int, dict[str, Any]],
    *,
    protocol: dict[str, Any] | None = None,
) -> dict[str, Any]:
    lobby = _proxy_lobby_info(games, protocol)
    seeds = sorted(games)
    scored = panics = stalls = draws = 0
    proxy_wins = hard_stops = proxy_survived = 0
    proxy_win_turns: list[int] = []
    hard_win_turns: list[int] = []
    by_faction: dict[str, list[int]] = defaultdict(lambda: [0, 0, 0])  # [n, proxy_wins, hard_stops]

    for seed in seeds:
        g = games[seed]
        if _is_panic(g):
            panics += 1
            continue
        scored += 1
        info = _classify_proxy_game(g)
        fac = info["faction"]
        by_faction[fac][0] += 1
        if info["proxy_alive"]:
            proxy_survived += 1
        if info["stalled"]:
            stalls += 1
        elif info["draw"]:
            draws += 1
        elif info["proxy_win"]:
            proxy_wins += 1
            proxy_win_turns.append(info["turns"])
            by_faction[fac][1] += 1
        elif info["hard_stop"]:
            hard_stops += 1
            hard_win_turns.append(info["turns"])
            by_faction[fac][2] += 1

    proxy_wr = (proxy_wins / scored) if scored else 0.0
    hard_stop_rate = (hard_stops / scored) if scored else 0.0
    survival_rate = (proxy_survived / scored) if scored else 0.0

    coverage = _seed_coverage_summary(seeds)
    return {
        "player_count": lobby["player_count"],
        "random_all_factions": lobby["random_all_factions"],
        "roster_type": lobby["roster_type"],
        "total_games": len(seeds),
        "scored": scored,
        "panics": panics,
        "stalls": stalls,
        "draws": draws,
        "proxy_wins": proxy_wins,
        "proxy_win_rate": proxy_wr,
        "proxy_win_ci95": list(wilson_ci95(proxy_wins, scored)),
        "hard_stops": hard_stops,
        "hard_stop_rate": hard_stop_rate,
        "hard_stop_ci95": list(wilson_ci95(hard_stops, scored)),
        "proxy_survived": proxy_survived,
        "proxy_survival_rate": survival_rate,
        "proxy_median_win_turn": median_or_none(proxy_win_turns),
        "hard_median_win_turn": median_or_none(hard_win_turns),
        "seed_coverage_contiguous": coverage["seed_coverage_contiguous"],
        "missing_seed_gaps": coverage["missing_seed_gaps"],
        "missing_seed_sample": coverage["missing_seed_sample"],
        "by_faction": {
            fac: {"games": v[0], "proxy_wins": v[1], "hard_stops": v[2]}
            for fac, v in sorted(by_faction.items())
        },
    }


def compare_proxy_arms(
    base_games: dict[int, dict[str, Any]],
    cand_games: dict[int, dict[str, Any]],
    *,
    base_protocol: dict[str, Any] | None = None,
    cand_protocol: dict[str, Any] | None = None,
    base_planned_seeds: list[int] | None = None,
    cand_planned_seeds: list[int] | None = None,
) -> dict[str, Any]:
    if (base_protocol is None) != (cand_protocol is None):
        raise ValueError("Run metadata missing from one arm; cannot validate proxy protocol")
    if base_protocol is not None and cand_protocol is not None and base_protocol != cand_protocol:
        raise ValueError(
            f"Proxy benchmark protocol mismatch between baseline and candidate: "
            f"{base_protocol} != {cand_protocol}"
        )
    if base_planned_seeds is not None and cand_planned_seeds is not None:
        if base_planned_seeds != cand_planned_seeds:
            raise ValueError("Planned seed ranges differ between baseline and candidate")

    if set(base_games) != set(cand_games):
        only_b = sorted(set(base_games) - set(cand_games))
        only_c = sorted(set(cand_games) - set(base_games))
        raise ValueError(
            f"Unpaired proxy seeds: {len(only_b)} baseline-only, {len(only_c)} candidate-only"
        )
    seeds = sorted(base_games)
    if not seeds:
        raise ValueError("No proxy games found to compare")

    paired_base_games: dict[int, dict[str, Any]] = {}
    paired_cand_games: dict[int, dict[str, Any]] = {}
    hard_gained = 0
    hard_lost = 0
    proxy_gained = 0
    proxy_lost = 0
    base_panics = 0
    cand_panics = 0

    for seed in seeds:
        bg, cg = base_games[seed], cand_games[seed]
        bp, cp = _is_panic(bg), _is_panic(cg)
        base_panics += int(bp)
        cand_panics += int(cp)
        if bp or cp:
            continue

        b_seat = detect_proxy_seat(bg)
        c_seat = detect_proxy_seat(cg)
        if b_seat != c_seat:
            raise ValueError(f"Seed {seed}: proxy seat mismatch ({b_seat} vs {c_seat})")

        b_ident = _proxy_identity(bg, b_seat)
        c_ident = _proxy_identity(cg, c_seat)
        if b_ident != c_ident:
            raise ValueError(
                f"Seed {seed}: proxy protocol/identity mismatch ({b_ident} vs {c_ident})"
            )

        b_roster = [(int(p["id"]), str(p.get("faction", ""))) for p in (bg.get("players") or [])]
        c_roster = [(int(p["id"]), str(p.get("faction", ""))) for p in (cg.get("players") or [])]
        if b_roster != c_roster:
            raise ValueError(f"Seed {seed}: roster mismatch between baseline and candidate")

        paired_base_games[seed] = bg
        paired_cand_games[seed] = cg

        b_info = _classify_proxy_game(bg)
        c_info = _classify_proxy_game(cg)

        if c_info["hard_stop"] and not b_info["hard_stop"]:
            hard_gained += 1
        elif b_info["hard_stop"] and not c_info["hard_stop"]:
            hard_lost += 1

        if c_info["proxy_win"] and not b_info["proxy_win"]:
            proxy_gained += 1
        elif b_info["proxy_win"] and not c_info["proxy_win"]:
            proxy_lost += 1

    # Paired summaries use the exact same valid-pair population as McNemar.
    paired_base = summarize_proxy_arm(paired_base_games, protocol=base_protocol)
    paired_cand = summarize_proxy_arm(paired_cand_games, protocol=cand_protocol)
    # Per-arm descriptive summaries retain all non-panic games for each arm individually.
    base_descriptive = summarize_proxy_arm(base_games, protocol=base_protocol)
    cand_descriptive = summarize_proxy_arm(cand_games, protocol=cand_protocol)
    player_count = (
        base_descriptive["player_count"]
        if base_descriptive["player_count"] is not None
        else cand_descriptive["player_count"]
    )

    paired_scored = len(paired_base_games)
    if cand_panics > 0:
        gate_verdict = "FAIL"
        gate_reason = f"candidate panicked on {cand_panics} game(s)"
    elif base_panics > 0:
        gate_verdict = "INVALID"
        gate_reason = f"baseline panicked on {base_panics} game(s)"
    elif paired_scored == 0:
        gate_verdict = "INVALID"
        gate_reason = "no valid paired games"
    else:
        gate_verdict = "OK"
        gate_reason = "all paired games completed without panics"

    coverage = _seed_coverage_summary(seeds)
    return {
        "player_count": player_count,
        "random_all_factions": base_descriptive["random_all_factions"],
        "roster_type": base_descriptive["roster_type"],
        "seeds": [seeds[0], seeds[-1]],
        "total_seeds": len(seeds),
        "seed_coverage_contiguous": coverage["seed_coverage_contiguous"],
        "missing_seed_gaps": coverage["missing_seed_gaps"],
        "missing_seed_sample": coverage["missing_seed_sample"],
        "paired_scored": paired_scored,
        "base_panics": base_panics,
        "cand_panics": cand_panics,
        "gate_valid": gate_verdict == "OK",
        "gate_verdict": gate_verdict,
        "gate_reason": gate_reason,
        "paired_baseline": paired_base,
        "paired_candidate": paired_cand,
        "baseline_descriptive": base_descriptive,
        "candidate_descriptive": cand_descriptive,
        "hard_stop_delta_pp": (paired_cand["hard_stop_rate"] - paired_base["hard_stop_rate"]) * 100.0,
        "proxy_wr_delta_pp": (paired_cand["proxy_win_rate"] - paired_base["proxy_win_rate"]) * 100.0,
        "proxy_survival_delta_pp": (
            paired_cand["proxy_survival_rate"] - paired_base["proxy_survival_rate"]
        ) * 100.0,
        "hard_stop_flips": {
            "gained": hard_gained,
            "lost": hard_lost,
            "mcnemar_p": mcnemar_two_sided_p(hard_gained, hard_lost),
        },
        "proxy_win_flips": {
            "gained": proxy_gained,
            "lost": proxy_lost,
            "mcnemar_p": mcnemar_two_sided_p(proxy_gained, proxy_lost),
        },
    }


def _load_checkpoint_file(directory: Path, checkpoint_id: str) -> dict[str, Any]:
    path = directory / f"{checkpoint_id}-baseline.json"
    if not path.is_file():
        raise ValueError(f"Missing checkpoint result file: {path}")
    return json.loads(path.read_text(encoding="utf-8"))


def _has_assisted_told(val: Any) -> bool:
    """Return True if a scenario `told` field indicates objective assistance.

    `crates/sim/src/scenario_told.rs` records both unassisted planner switches
    `[turn, "plan ..."]` and assisted directives `[turn, "told ..."]` in `told`.
    Only unassisted `"plan ..."` entries (or empty/absent `told`) are permitted.
    """
    if val is None or val is False or val == "" or val == []:
        return False
    if isinstance(val, list):
        for entry in val:
            if (
                isinstance(entry, (list, tuple))
                and len(entry) == 2
                and isinstance(entry[0], int)
                and isinstance(entry[1], str)
                and entry[1].startswith("plan ")
            ):
                continue
            return True
        return False
    return True


def _index_checkpoint_runs(data: dict[str, Any], checkpoint_id: str, arm_label: str) -> dict[int, dict[str, Any]]:
    results = data.get("results")
    if not isinstance(results, list) or not results:
        raise ValueError(f"Checkpoint {checkpoint_id!r} ({arm_label}): results list is missing or empty")
    expected_runs = data.get("runs")
    if expected_runs is not None and len(results) != int(expected_runs):
        raise ValueError(
            f"Checkpoint {checkpoint_id!r} ({arm_label}): expected {expected_runs} runs, "
            f"found {len(results)}"
        )
    if _has_assisted_told(data.get("told")):
        raise ValueError(
            f"Checkpoint {checkpoint_id!r} ({arm_label}): assisted 'told' scenario run "
            f"({data.get('told')!r}) is not allowed in unassisted Normal checkpoint reports"
        )
    by_run: dict[int, dict[str, Any]] = {}
    for row in results:
        if "run" not in row:
            raise ValueError(f"Checkpoint {checkpoint_id!r} ({arm_label}): result row missing 'run'")
        run_id = int(row["run"])
        if run_id in by_run:
            raise ValueError(f"Checkpoint {checkpoint_id!r} ({arm_label}): duplicate run id {run_id}")
        if _has_assisted_told(row.get("told")):
            raise ValueError(
                f"Checkpoint {checkpoint_id!r} ({arm_label}) run {run_id}: assisted 'told' run "
                f"({row.get('told')!r}) is not allowed in unassisted Normal checkpoint reports"
            )
        by_run[run_id] = row
    return by_run


def _checkpoint_protocol(data: dict[str, Any], checkpoint_id: str, arm_label: str) -> dict[str, Any]:
    scenario = data.get("scenario")
    if not isinstance(scenario, dict):
        raise ValueError(f"Checkpoint {checkpoint_id!r} ({arm_label}): missing scenario metadata")
    actual_id = scenario.get("id")
    if actual_id != checkpoint_id:
        raise ValueError(
            f"Checkpoint {checkpoint_id!r} ({arm_label}): scenario.id mismatch ({actual_id!r})"
        )
    difficulty = data.get("difficulty")
    if not isinstance(difficulty, str) or difficulty.lower() != "hard":
        raise ValueError(
            f"Checkpoint {checkpoint_id!r} ({arm_label}): Normal checkpoint report requires Normal "
            f"difficulty, found {difficulty!r}"
        )
    return {
        "id": actual_id,
        "revision": scenario.get("revision"),
        "state_hash": scenario.get("state_hash"),
        "seat": scenario.get("seat"),
        "faction": scenario.get("faction"),
        "difficulty": difficulty,
    }


def _is_scenario_win(run_row: dict[str, Any]) -> bool:
    return str(run_row.get("outcome", "")).lower() == "won"


def _rollup_single_checkpoints(items: list[dict[str, Any]]) -> dict[str, Any]:
    runs = sum(x["runs"] for x in items)
    wins = sum(x["wins"] for x in items)
    return {
        "checkpoints": len(items),
        "total_runs": runs,
        "wins": wins,
        "pooled_win_rate": (wins / runs) if runs else 0.0,
        "checkpoint_mean_win_rate": sum(x["win_rate"] for x in items) / len(items),
        "mean_score": sum(x["mean_score"] * x["runs"] for x in items) / runs if runs else 0.0,
    }


def _rollup_paired_checkpoints(items: list[dict[str, Any]]) -> dict[str, Any]:
    runs = sum(x["runs"] for x in items)
    b_wins = sum(x["base_wins"] for x in items)
    c_wins = sum(x["cand_wins"] for x in items)
    gained = sum(x["gained"] for x in items)
    lost = sum(x["lost"] for x in items)
    base_cp_mean = sum(x["base_win_rate"] for x in items) / len(items)
    cand_cp_mean = sum(x["cand_win_rate"] for x in items) / len(items)
    return {
        "checkpoints": len(items),
        "runs": runs,
        "base_wins": b_wins,
        "cand_wins": c_wins,
        "pooled_base_win_rate": (b_wins / runs) if runs else 0.0,
        "pooled_cand_win_rate": (c_wins / runs) if runs else 0.0,
        "win_delta_pp": ((c_wins - b_wins) / runs * 100.0) if runs else 0.0,
        "checkpoint_mean_base_win_rate": base_cp_mean,
        "checkpoint_mean_cand_win_rate": cand_cp_mean,
        "checkpoint_mean_win_delta_pp": (cand_cp_mean - base_cp_mean) * 100.0,
        "gained": gained,
        "lost": lost,
        "mcnemar_p": mcnemar_two_sided_p(gained, lost),
    }


def summarize_checkpoint_arm(
    directory: Path,
    manifest: dict[str, Any],
) -> dict[str, Any]:
    if not manifest["checkpoints"]:
        raise ValueError("Manifest contains no checkpoints to summarize")
    entries = []
    by_category: dict[str, list[dict[str, Any]]] = defaultdict(list)
    by_split: dict[str, list[dict[str, Any]]] = defaultdict(list)

    for cp in manifest["checkpoints"]:
        data = _load_checkpoint_file(directory, cp["id"])
        _checkpoint_protocol(data, cp["id"], "arm")
        by_run = _index_checkpoint_runs(data, cp["id"], "arm")
        results = [by_run[k] for k in sorted(by_run)]
        n = len(results)
        wins = sum(1 for r in results if _is_scenario_win(r))
        scores = [float(r.get("score", 0)) for r in results]
        entry = {
            "id": cp["id"],
            "title": (data.get("scenario") or {}).get("title", cp["id"]),
            "category": cp["category"],
            "split": cp["split"],
            "runs": n,
            "wins": wins,
            "win_rate": (wins / n) if n else 0.0,
            "win_ci95": list(wilson_ci95(wins, n)),
            "mean_score": (sum(scores) / n) if n else 0.0,
        }
        entries.append(entry)
        by_category[cp["category"]].append(entry)
        by_split[cp["split"]].append(entry)

    overall = _rollup_single_checkpoints(entries)
    return {
        "checkpoints_found": len(entries),
        "checkpoints_expected": len(manifest["checkpoints"]),
        "total_runs": overall["total_runs"],
        "total_wins": overall["wins"],
        "pooled_win_rate": overall["pooled_win_rate"],
        "checkpoint_mean_win_rate": overall["checkpoint_mean_win_rate"],
        "by_split": {s: _rollup_single_checkpoints(items) for s, items in sorted(by_split.items())},
        "by_category": {c: _rollup_single_checkpoints(items) for c, items in sorted(by_category.items())},
        "checkpoints": entries,
    }


def compare_checkpoint_arms(
    base_dir: Path,
    cand_dir: Path,
    manifest: dict[str, Any],
) -> dict[str, Any]:
    if not manifest["checkpoints"]:
        raise ValueError("Manifest contains no checkpoints to compare")

    paired_entries = []
    by_category: dict[str, list[dict[str, Any]]] = defaultdict(list)
    by_split: dict[str, list[dict[str, Any]]] = defaultdict(list)

    for cp in manifest["checkpoints"]:
        cid = cp["id"]
        base_data = _load_checkpoint_file(base_dir, cid)
        cand_data = _load_checkpoint_file(cand_dir, cid)

        base_proto = _checkpoint_protocol(base_data, cid, "baseline")
        cand_proto = _checkpoint_protocol(cand_data, cid, "candidate")
        if base_proto != cand_proto:
            raise ValueError(
                f"Checkpoint {cid!r}: metadata mismatch between baseline and candidate "
                f"({base_proto} != {cand_proto})"
            )

        b_by_run = _index_checkpoint_runs(base_data, cid, "baseline")
        c_by_run = _index_checkpoint_runs(cand_data, cid, "candidate")
        if set(b_by_run) != set(c_by_run):
            only_b = sorted(set(b_by_run) - set(c_by_run))
            only_c = sorted(set(c_by_run) - set(b_by_run))
            raise ValueError(
                f"Checkpoint {cid!r}: run sets differ between arms "
                f"({len(only_b)} baseline-only, {len(only_c)} candidate-only)"
            )
        run_ids = sorted(b_by_run)

        b_wins = c_wins = gained = lost = 0
        b_scores: list[float] = []
        c_scores: list[float] = []
        for r_idx in run_ids:
            br, cr = b_by_run[r_idx], c_by_run[r_idx]
            if (br.get("seed") is None) != (cr.get("seed") is None):
                raise ValueError(f"Checkpoint {cid!r} run {r_idx}: seed missing in one arm")
            if br.get("seed") is not None and str(br["seed"]) != str(cr["seed"]):
                raise ValueError(
                    f"Checkpoint {cid!r} run {r_idx}: seed mismatch "
                    f"({br['seed']} vs {cr['seed']})"
                )
            bw = _is_scenario_win(br)
            cw = _is_scenario_win(cr)
            b_wins += int(bw)
            c_wins += int(cw)
            if cw and not bw:
                gained += 1
            elif bw and not cw:
                lost += 1
            b_scores.append(float(br.get("score", 0)))
            c_scores.append(float(cr.get("score", 0)))

        n = len(run_ids)
        entry = {
            "id": cid,
            "title": (base_data.get("scenario") or {}).get("title", cid),
            "category": cp["category"],
            "split": cp["split"],
            "runs": n,
            "base_wins": b_wins,
            "cand_wins": c_wins,
            "base_win_rate": b_wins / n,
            "cand_win_rate": c_wins / n,
            "win_delta_pp": (c_wins - b_wins) / n * 100.0,
            "base_mean_score": sum(b_scores) / n,
            "cand_mean_score": sum(c_scores) / n,
            "score_delta": (sum(c_scores) - sum(b_scores)) / n,
            "gained": gained,
            "lost": lost,
            "mcnemar_p": mcnemar_two_sided_p(gained, lost),
        }
        paired_entries.append(entry)
        by_category[cp["category"]].append(entry)
        by_split[cp["split"]].append(entry)

    overall = _rollup_paired_checkpoints(paired_entries)
    return {
        "checkpoints_paired": len(paired_entries),
        "total_paired_runs": overall["runs"],
        "total_base_wins": overall["base_wins"],
        "total_cand_wins": overall["cand_wins"],
        "pooled_base_win_rate": overall["pooled_base_win_rate"],
        "pooled_cand_win_rate": overall["pooled_cand_win_rate"],
        "win_delta_pp": overall["win_delta_pp"],
        "checkpoint_mean_base_win_rate": overall["checkpoint_mean_base_win_rate"],
        "checkpoint_mean_cand_win_rate": overall["checkpoint_mean_cand_win_rate"],
        "checkpoint_mean_win_delta_pp": overall["checkpoint_mean_win_delta_pp"],
        "flips": {
            "gained": overall["gained"],
            "lost": overall["lost"],
            "mcnemar_p": overall["mcnemar_p"],
        },
        "by_split": {s: _rollup_paired_checkpoints(items) for s, items in sorted(by_split.items())},
        "by_category": {c: _rollup_paired_checkpoints(items) for c, items in sorted(by_category.items())},
        "checkpoints": paired_entries,
    }


def _fmt_turn(val: float | None) -> str:
    return f"T{val:g}" if val is not None else "—"


def _fmt_pct_ci(rate: float, ci: list[float]) -> str:
    return f"{rate * 100:.1f}% ({ci[0] * 100:.1f}–{ci[1] * 100:.1f}%)"


def _roster_label(roster_type: str | None) -> str:
    if roster_type == "random_all_factions":
        return "random full roster (--random-all-factions)"
    if roster_type == "all_factions":
        return "cyclic all-factions (--all-factions)"
    if roster_type == "legacy_default":
        return "legacy default roster"
    return "unspecified roster (no run metadata)"


def _format_proxy_protocol(proxy: dict[str, Any]) -> str:
    players = proxy.get("player_count")
    players_txt = f"{players} players" if players is not None else "unknown players"
    return f"{players_txt}, {_roster_label(proxy.get('roster_type'))}"


def build_coverage(
    report: dict[str, Any],
    *,
    split: str | None = None,
    category: str | None = None,
    ids: list[str] | None = None,
    smoke: bool = False,
    source: str = "run",
) -> dict[str, Any]:
    """Summarize which gate parts ran, whether paired, counts, active filters, and Proxy protocol."""
    all_parts = ("replay", "checkpoints", "proxy")
    parts_run = [p for p in all_parts if report.get(p)]
    parts_missing = [p for p in all_parts if p not in parts_run]

    observed_splits: set[str] = set()
    replay_cov = None
    replay = report.get("replay")
    if isinstance(replay, dict):
        cells = replay.get("cells") or []
        game_ids = sorted({str(c["game"]) for c in cells if "game" in c})
        r_splits = sorted({str(c["split"]) for c in cells if "split" in c})
        observed_splits.update(r_splits)
        run_counts = sorted({int(c["runs"]) for c in cells if "runs" in c})
        replay_cov = {
            "paired": bool(replay.get("paired", False)),
            "games": len(game_ids),
            "splits": r_splits,
            "runs_per_game_mode": run_counts[0] if len(run_counts) == 1 else run_counts,
        }

    cp_cov = None
    ck = report.get("checkpoints")
    if isinstance(ck, dict):
        c_splits = sorted((ck.get("by_split") or {}).keys())
        observed_splits.update(c_splits)
        if "checkpoints_paired" in ck:
            cp_cov = {
                "paired": True,
                "checkpoints": int(ck["checkpoints_paired"]),
                "runs": int(ck["total_paired_runs"]),
                "splits": c_splits,
            }
        else:
            cp_cov = {
                "paired": False,
                "checkpoints": int(ck.get("checkpoints_found", 0)),
                "runs": int(ck.get("total_runs", 0)),
                "splits": c_splits,
            }

    proxy_cov = None
    proxy = report.get("proxy")
    if isinstance(proxy, dict):
        if "paired_scored" in proxy:
            proxy_cov = {
                "paired": True,
                "scored": int(proxy["paired_scored"]),
                "total": int(proxy["total_seeds"]),
                "seeds": proxy.get("seeds"),
                "player_count": proxy.get("player_count"),
                "random_all_factions": proxy.get("random_all_factions"),
                "roster_type": proxy.get("roster_type"),
            }
        else:
            proxy_cov = {
                "paired": False,
                "scored": int(proxy.get("scored", 0)),
                "total": int(proxy.get("total_games", 0)),
                "player_count": proxy.get("player_count"),
                "random_all_factions": proxy.get("random_all_factions"),
                "roster_type": proxy.get("roster_type"),
            }

    part_cov = {"replay": replay_cov, "checkpoints": cp_cov, "proxy": proxy_cov}
    parts_compared = [p for p in parts_run if part_cov[p] and part_cov[p]["paired"]]
    parts_baseline_only = [p for p in parts_run if part_cov[p] and not part_cov[p]["paired"]]
    ids_list = list(ids) if ids else None
    return {
        "source": source,
        "parts_run": parts_run,
        "parts_compared": parts_compared,
        "parts_baseline_only": parts_baseline_only,
        "parts_missing": parts_missing,
        "split_filter": split,
        "category_filter": category,
        "ids_filter": ids_list,
        "splits_observed": sorted(observed_splits),
        "smoke": bool(smoke),
        "filtered": bool(split or category or ids_list or smoke),
        "replay": replay_cov,
        "checkpoints": cp_cov,
        "proxy": proxy_cov,
    }


def coverage_text(cov: dict[str, Any]) -> str:
    """Format the suite coverage summary printed directly above the gate verdict."""
    compared = cov["parts_compared"]
    baseline_only = cov["parts_baseline_only"]
    missing = cov["parts_missing"]
    mixed_paired = bool(compared and baseline_only)

    if mixed_paired:
        shown = ", ".join(f"`{p}`" for p in compared)
        notes = [f"{len(compared)}/3 parts compared"]
        notes.append("baseline only, not judged: " + ", ".join(f"`{p}`" for p in baseline_only))
        if missing:
            notes.append("missing: " + ", ".join(f"`{p}`" for p in missing))
        if cov.get("filtered"):
            notes.append("filtered")
        part_line = f"- **Parts compared:** {shown} ({'; '.join(notes)})"
    else:
        shown = ", ".join(f"`{p}`" for p in cov["parts_run"]) if cov["parts_run"] else "none"
        notes = [f"{len(cov['parts_run'])}/3 parts"]
        if missing:
            notes.append("missing: " + ", ".join(f"`{p}`" for p in missing))
        if cov.get("filtered"):
            notes.append("filtered")
        part_line = f"- **Parts run:** {shown} ({'; '.join(notes)})"

    split_filter = cov.get("split_filter")
    obs_splits = cov.get("splits_observed") or []
    if split_filter:
        split_txt = f"`{split_filter}`"
    elif obs_splits:
        split_txt = "`all` (" + ", ".join(f"`{s}`" for s in obs_splits) + ")"
    else:
        split_txt = "`all`"

    filter_bits = [f"**Split:** {split_txt}"]
    if cov.get("category_filter"):
        filter_bits.append(f"**Category:** `{cov['category_filter']}`")
    if cov.get("ids_filter"):
        filter_bits.append(f"**IDs:** `{','.join(cov['ids_filter'])}`")
    if cov.get("source") == "report":
        if cov.get("smoke"):
            filter_bits.append("**Smoke flag:** `yes` (selected on this invocation)")
        else:
            filter_bits.append("**Smoke flag:** `not set` (not verified from saved inputs)")
    else:
        filter_bits.append(f"**Smoke:** `{'yes' if cov.get('smoke') else 'no'}`")

    def _status_note(part_data: dict[str, Any]) -> str:
        return " (baseline only, not judged)" if (mixed_paired and not part_data.get("paired")) else ""

    lines = [
        "## Coverage",
        "",
        part_line,
        "- " + " | ".join(filter_bits),
    ]
    rc = cov.get("replay")
    if rc:
        r_splits = ", ".join(f"`{s}`" for s in rc["splits"]) if rc["splits"] else "none"
        rpm = rc["runs_per_game_mode"]
        rpm_txt = f"{rpm}" if isinstance(rpm, int) else "/".join(str(x) for x in rpm)
        lines.append(
            f"- **Recorded games (replay):** {rc['games']} game(s) "
            f"(splits: {r_splits}), {rpm_txt} runs/game-mode{_status_note(rc)}"
        )
    else:
        lines.append("- **Recorded games (replay):** not run")

    cc = cov.get("checkpoints")
    if cc:
        c_splits = ", ".join(f"`{s}`" for s in cc["splits"]) if cc["splits"] else "none"
        lines.append(
            f"- **Checkpoints:** {cc['checkpoints']} checkpoint(s) "
            f"(splits: {c_splits}), {cc['runs']} run(s){_status_note(cc)}"
        )
    else:
        lines.append("- **Checkpoints:** not run")

    pc = cov.get("proxy")
    if pc:
        seed_note = ""
        if pc.get("seeds") and len(pc["seeds"]) == 2:
            seed_note = f" (seeds `{pc['seeds'][0]}..{pc['seeds'][1]}`)"
        lines.append(
            f"- **Proxy:** {pc['scored']}/{pc['total']} game(s){seed_note}, "
            f"protocol: `{_format_proxy_protocol(pc)}`{_status_note(pc)}"
        )
    else:
        lines.append("- **Proxy:** not run")
    return "\n".join(lines)


def render_markdown(
    report: dict[str, Any],
    *,
    baseline_label: str = "baseline",
    candidate_label: str | None = None,
) -> str:
    lines = ["# Human-Playtest & Proxy-vs-Normal Benchmark Report", ""]
    if candidate_label:
        lines.append(f"- **Baseline:** `{baseline_label}`")
        lines.append(f"- **Candidate:** `{candidate_label}`")
    else:
        lines.append(f"- **Arm:** `{baseline_label}`")
    lines.append("")

    proxy = report.get("proxy")
    if proxy:
        lines.extend([
            "## 1. Proxy-vs-Normal Benchmark",
            "",
            f"**Protocol:** `{_format_proxy_protocol(proxy)}`.",
            "",
        ])
        if proxy.get("player_count") == 6 and proxy.get("roster_type") == "random_all_factions":
            lines.extend([
                "> **Calibration note:** Six-player random-roster Proxy runs use a different lobby "
                "size and full-roster draw from the historical eight-player baseline; never "
                "compare rates across protocols.",
                "",
            ])
        elif proxy.get("player_count") == 8 or proxy.get("roster_type") == "legacy_default":
            lines.extend([
                "> **Historical protocol note:** Legacy eight-player / non-random Proxy outputs "
                "are kept for historical reading only; do not compare against six-player "
                "random-roster runs or use them as a new acceptance gate.",
                "",
            ])
        if "paired_baseline" in proxy and "paired_candidate" in proxy:
            b, c = proxy["paired_baseline"], proxy["paired_candidate"]
            hf = proxy["hard_stop_flips"]
            lines.extend([
                f"**Gate status: {proxy['gate_verdict']}** ({proxy['gate_reason']}).",
                "",
            ])
            if not proxy.get("seed_coverage_contiguous", True):
                lines.extend([
                    f"> **Coverage note:** discontinuous seed coverage — "
                    f"`{proxy['missing_seed_gaps']}` missing seed(s) in "
                    f"`{proxy['seeds'][0]}..{proxy['seeds'][1]}` "
                    f"(e.g. `{proxy['missing_seed_sample']}`).",
                    "",
                ])
            lines.extend([
                f"Valid paired games: `{proxy['paired_scored']}` / `{proxy['total_seeds']}` total "
                f"(seeds `{proxy['seeds'][0]}..{proxy['seeds'][1]}`, "
                f"panics: base `{proxy['base_panics']}`, cand `{proxy['cand_panics']}`). "
                "Paired counts and deltas below use only the identical non-panic pair set; "
                "higher **Normal stop rate** and lower **Proxy win rate** favor Normal AI.",
                "",
                "| Metric (paired valid set) | Baseline | Candidate | Delta |",
                "|---|---:|---:|---:|",
                f"| **Normal stop rate** | {b['hard_stops']}/{b['scored']} ({_fmt_pct_ci(b['hard_stop_rate'], b['hard_stop_ci95'])}) | "
                f"{c['hard_stops']}/{c['scored']} ({_fmt_pct_ci(c['hard_stop_rate'], c['hard_stop_ci95'])}) | "
                f"**{proxy['hard_stop_delta_pp']:+.1f} pp** |",
                f"| **Proxy win rate** | {b['proxy_wins']}/{b['scored']} ({_fmt_pct_ci(b['proxy_win_rate'], b['proxy_win_ci95'])}) | "
                f"{c['proxy_wins']}/{c['scored']} ({_fmt_pct_ci(c['proxy_win_rate'], c['proxy_win_ci95'])}) | "
                f"{proxy['proxy_wr_delta_pp']:+.1f} pp |",
                f"| **Normal stop flips (McNemar)** | — | +{hf['gained']} / -{hf['lost']} | `p = {hf['mcnemar_p']:.4f}` |",
                f"| **Proxy survival rate** | {b['proxy_survived']}/{b['scored']} ({b['proxy_survival_rate'] * 100:.1f}%) | "
                f"{c['proxy_survived']}/{c['scored']} ({c['proxy_survival_rate'] * 100:.1f}%) | "
                f"{proxy['proxy_survival_delta_pp']:+.1f} pp |",
                f"| **Median win turn (Proxy / Normal)** | {_fmt_turn(b['proxy_median_win_turn'])} / {_fmt_turn(b['hard_median_win_turn'])} | "
                f"{_fmt_turn(c['proxy_median_win_turn'])} / {_fmt_turn(c['hard_median_win_turn'])} | — |",
                f"| **Stalls / Draws** | {b['stalls']} / {b['draws']} | {c['stalls']} / {c['draws']} | — |",
                "",
            ])
            if proxy["base_panics"] > 0 or proxy["cand_panics"] > 0:
                bd = proxy["baseline_descriptive"]
                cd = proxy["candidate_descriptive"]
                lines.extend([
                    f"_Descriptive per-arm rates (all non-panic games in each arm): "
                    f"baseline Normal stop {bd['hard_stops']}/{bd['scored']} ({bd['hard_stop_rate'] * 100:.1f}%), "
                    f"candidate Normal stop {cd['hard_stops']}/{cd['scored']} ({cd['hard_stop_rate'] * 100:.1f}%)._",
                    "",
                ])
        else:
            if not proxy.get("seed_coverage_contiguous", True):
                lines.extend([
                    f"> **Coverage note:** discontinuous seed coverage — "
                    f"`{proxy['missing_seed_gaps']}` missing seed(s) "
                    f"(e.g. `{proxy['missing_seed_sample']}`).",
                    "",
                ])
            lines.extend([
                f"Games: `{proxy['scored']}` scored / `{proxy['total_games']}` total (panics: `{proxy['panics']}`).",
                "",
                "| Metric | Value |",
                "|---|---:|",
                f"| **Normal stop rate** | {proxy['hard_stops']}/{proxy['scored']} ({_fmt_pct_ci(proxy['hard_stop_rate'], proxy['hard_stop_ci95'])}) |",
                f"| **Proxy win rate** | {proxy['proxy_wins']}/{proxy['scored']} ({_fmt_pct_ci(proxy['proxy_win_rate'], proxy['proxy_win_ci95'])}) |",
                f"| **Proxy survival rate** | {proxy['proxy_survived']}/{proxy['scored']} ({proxy['proxy_survival_rate'] * 100:.1f}%) |",
                f"| **Median win turn (Proxy / Normal)** | {_fmt_turn(proxy['proxy_median_win_turn'])} / {_fmt_turn(proxy['hard_median_win_turn'])} |",
                f"| **Stalls / Draws** | {proxy['stalls']} / {proxy['draws']} |",
                "",
            ])

    ck = report.get("checkpoints")
    if ck:
        lines.extend(["## 2. Human-Playtest Checkpoint Suite", ""])
        if "checkpoints_paired" in ck:
            flips = ck["flips"]
            lines.extend([
                f"Paired checkpoints: `{ck['checkpoints_paired']}` (`{ck['total_paired_runs']}` paired runs). "
                f"Run-weighted pooled hold/win rate: **{ck['total_base_wins']}/{ck['total_paired_runs']} "
                f"({ck['pooled_base_win_rate'] * 100:.1f}%) → {ck['total_cand_wins']}/{ck['total_paired_runs']} "
                f"({ck['pooled_cand_win_rate'] * 100:.1f}%)** "
                f"(**{ck['win_delta_pp']:+.1f} pp**, flips `+{flips['gained']} / -{flips['lost']}`, McNemar `p = {flips['mcnemar_p']:.4f}`).",
                "",
                f"_Descriptive equal-weighted checkpoint average: "
                f"{ck['checkpoint_mean_base_win_rate'] * 100:.1f}% → {ck['checkpoint_mean_cand_win_rate'] * 100:.1f}% "
                f"({ck['checkpoint_mean_win_delta_pp']:+.1f} pp)._",
                "",
                "| Split | Checkpoints | Runs | Pooled Base WR | Pooled Cand WR | Delta | Flips (McNemar) |",
                "|---|---:|---:|---:|---:|---:|---:|",
            ])
            split_order = [s for s in ("held_out", "train") if s in ck["by_split"]] + [
                s for s in sorted(ck["by_split"]) if s not in ("held_out", "train")
            ]
            for sp in split_order:
                row = ck["by_split"][sp]
                lines.append(
                    f"| `{sp}` | {row['checkpoints']} | {row['runs']} | "
                    f"{row['base_wins']}/{row['runs']} ({row['pooled_base_win_rate'] * 100:.1f}%) | "
                    f"{row['cand_wins']}/{row['runs']} ({row['pooled_cand_win_rate'] * 100:.1f}%) | "
                    f"{row['win_delta_pp']:+.1f} pp | +{row['gained']}/-{row['lost']} (`p={row['mcnemar_p']:.3f}`) |"
                )
            lines.extend([
                "",
                "| Category | Checkpoints | Runs | Pooled Base WR | Pooled Cand WR | Delta | Flips (McNemar) |",
                "|---|---:|---:|---:|---:|---:|---:|",
            ])
            for cat, row in ck["by_category"].items():
                lines.append(
                    f"| `{cat}` | {row['checkpoints']} | {row['runs']} | "
                    f"{row['pooled_base_win_rate'] * 100:.1f}% | "
                    f"{row['pooled_cand_win_rate'] * 100:.1f}% | {row['win_delta_pp']:+.1f} pp | "
                    f"+{row['gained']}/-{row['lost']} (`p={row['mcnemar_p']:.3f}`) |"
                )
            lines.extend([
                "",
                "| Checkpoint | Category | Split | Runs | Base WR | Cand WR | Δ WR | Δ Score |",
                "|---|---|---|---:|---:|---:|---:|---:|",
            ])
            for item in ck["checkpoints"]:
                lines.append(
                    f"| `{item['id']}` | `{item['category']}` | `{item['split']}` | {item['runs']} | "
                    f"{item['base_win_rate'] * 100:.1f}% | {item['cand_win_rate'] * 100:.1f}% | "
                    f"{item['win_delta_pp']:+.1f} pp | {item['score_delta']:+.1f} |"
                )
            lines.append("")
        else:
            lines.extend([
                f"Checkpoints: `{ck['checkpoints_found']}/{ck['checkpoints_expected']}` "
                f"(`{ck['total_runs']}` runs). Run-weighted pooled hold/win rate: "
                f"**{ck['total_wins']}/{ck['total_runs']} ({ck['pooled_win_rate'] * 100:.1f}%)** "
                f"_(descriptive equal-weighted checkpoint average: {ck['checkpoint_mean_win_rate'] * 100:.1f}%)_.",
                "",
                "| Split | Checkpoints | Runs | Pooled WR | Mean Score |",
                "|---|---:|---:|---:|---:|",
            ])
            split_order = [s for s in ("held_out", "train") if s in ck["by_split"]] + [
                s for s in sorted(ck["by_split"]) if s not in ("held_out", "train")
            ]
            for sp in split_order:
                row = ck["by_split"][sp]
                lines.append(
                    f"| `{sp}` | {row['checkpoints']} | {row['total_runs']} | "
                    f"{row['wins']}/{row['total_runs']} ({row['pooled_win_rate'] * 100:.1f}%) | {row['mean_score']:.0f} |"
                )
            lines.extend([
                "",
                "| Category | Checkpoints | Runs | Pooled WR | Mean Score |",
                "|---|---:|---:|---:|---:|",
            ])
            for cat, row in ck["by_category"].items():
                lines.append(
                    f"| `{cat}` | {row['checkpoints']} | {row['total_runs']} | "
                    f"{row['pooled_win_rate'] * 100:.1f}% | {row['mean_score']:.0f} |"
                )
            lines.extend([
                "",
                "| Checkpoint | Category | Split | Runs | Win/Hold Rate | Mean Score |",
                "|---|---|---|---:|---:|---:|",
            ])
            for item in ck["checkpoints"]:
                lines.append(
                    f"| `{item['id']}` | `{item['category']}` | `{item['split']}` | {item['runs']} | "
                    f"{item['wins']}/{item['runs']} ({item['win_rate'] * 100:.1f}%) | {item['mean_score']:.0f} |"
                )
            lines.append("")

    if report.get("replay"):
        lines.extend([human_replay.render(report["replay"], baseline_label, candidate_label), ""])

    return "\n".join(lines)


def resolve_sim_bin(explicit: str | None) -> Path:
    if explicit:
        path = Path(explicit)
        if not path.is_file():
            raise FileNotFoundError(f"legatum-sim binary not found: {path}")
        return path
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", str(REPO_ROOT / "target")))
    candidate = target_dir / "release" / "legatum-sim"
    if candidate.is_file():
        return candidate
    raise FileNotFoundError(
        f"legatum-sim binary not found at {candidate}. Build with "
        "`cargo build --release -p legatum-sim --bin legatum-sim` or pass --sim-bin."
    )


def _run_proxy_arm(
    sim_bin: Path,
    out_dir: Path,
    *,
    label: str,
    proxy_version: int,
    games: int,
    seed: int,
    threads: int | None,
    ai_params: Path | None,
) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(sim_bin),
        "--proxy", "0",
        "--rotate-proxy",
        "--proxy-version", str(proxy_version),
        "--difficulty", "hard",
        "--players", "6",
        "--random-all-factions",
        "--games", str(games),
        "--seed", str(seed),
        "--out-dir", str(out_dir),
        "--label", label,
    ]
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    if ai_params is not None:
        cmd.extend(["--ai-params", str(ai_params)])
    subprocess.run(cmd, cwd=str(REPO_ROOT), check=True)
    matches = sorted(out_dir.glob(f"*{label}.json"))
    if not matches:
        raise FileNotFoundError(f"Expected legatum-sim JSON output for label {label!r} in {out_dir}")
    return matches[-1]


def _run_checkpoints_arm(
    sim_bin: Path,
    out_dir: Path,
    manifest: dict[str, Any],
    *,
    runs: int,
    threads: int | None,
    ai_params: Path | None,
) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    # Each simulator expands "current" with its compiled rules number, then
    # validates the saved state and its recorded hash. Never retry a failed load.
    # scenario uses clap's try_parse_from, so help exits 1 on stderr.
    probe = subprocess.run(
        [str(sim_bin), "scenario", "--help"], cwd=str(REPO_ROOT),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    if "Usage: scenario" not in probe.stdout:
        raise ValueError(f"cannot read scenario options from {sim_bin}: {probe.stdout}")
    supports_fixture = "--fixture" in probe.stdout.split()
    sys.path.insert(0, str(REPO_ROOT / "tools/gates"))
    from scenario import master_rules_version, state_save_version
    # Keep the original same-version path for binaries predating --fixture.
    version = None if supports_fixture else master_rules_version(REPO_ROOT, "HEAD")
    if not supports_fixture and version is None:
        raise ValueError("cannot read the rules version for checkpoint scenarios")
    for cp in manifest["checkpoints"]:
        scenario_path = REPO_ROOT / cp["path"]
        cmd = [
            str(sim_bin),
            "scenario",
            str(scenario_path),
            "--runs", str(runs),
            "--difficulty", "hard",
            "--out", str(out_dir),
        ]
        if threads is not None:
            cmd.extend(["--threads", str(threads)])
        if ai_params is not None:
            cmd.extend(["--ai-params", str(ai_params)])
        doc = json.loads(scenario_path.read_text(encoding="utf-8"))
        marker = state_save_version(doc["state"], version)
        if supports_fixture and marker == "current":
            cmd.append("--fixture")
        with tempfile.TemporaryDirectory() as tmp:
            position = Path(tmp) / scenario_path.name
            position.write_text(json.dumps(doc), encoding="utf-8")
            cmd[2] = str(position)
            subprocess.run(cmd, cwd=str(REPO_ROOT), check=True)
    return out_dir


def cmd_run(args: argparse.Namespace) -> int:
    manifest = load_manifest(
        Path(args.manifest),
        smoke_only=args.smoke,
        category=args.category,
        split=args.split,
        ids=args.ids.split(",") if args.ids else None,
    )
    proxy_games = 2 if (args.smoke and args.proxy_games is None) else (args.proxy_games or 16)
    cp_runs = 2 if (args.smoke and args.runs is None) else (args.runs or 16)

    paired = bool(args.cand_bin or args.cand_params)
    base_bin = resolve_sim_bin(args.base_bin or args.sim_bin)
    cand_bin = resolve_sim_bin(args.cand_bin or args.base_bin or args.sim_bin) if paired else None
    base_params = Path(args.base_params) if args.base_params else None
    cand_params = Path(args.cand_params) if args.cand_params else None

    out_root = Path(args.out)
    out_root.mkdir(parents=True, exist_ok=True)
    report: dict[str, Any] = {}

    if args.mode in ("all", "proxy"):
        base_proxy_json = _run_proxy_arm(
            base_bin,
            out_root / "proxy" / "base",
            label="base-proxy",
            proxy_version=args.proxy_version,
            games=proxy_games,
            seed=args.seed,
            threads=args.threads,
            ai_params=base_params,
        )
        base_run = load_proxy_run(base_proxy_json)
        if paired and cand_bin is not None:
            cand_proxy_json = _run_proxy_arm(
                cand_bin,
                out_root / "proxy" / "cand",
                label="cand-proxy",
                proxy_version=args.proxy_version,
                games=proxy_games,
                seed=args.seed,
                threads=args.threads,
                ai_params=cand_params,
            )
            cand_run = load_proxy_run(cand_proxy_json)
            report["proxy"] = compare_proxy_arms(
                base_run["games"],
                cand_run["games"],
                base_protocol=base_run["protocol"],
                cand_protocol=cand_run["protocol"],
                base_planned_seeds=base_run["planned_seeds"],
                cand_planned_seeds=cand_run["planned_seeds"],
            )
        else:
            report["proxy"] = summarize_proxy_arm(base_run["games"], protocol=base_run["protocol"])

    if args.mode in ("all", "replay"):
        # --ids names checkpoints or games; in --mode all it selects checkpoints only.
        games = human_replay.load_games(
            Path(args.games), split=args.split,
            ids=args.ids.split(",") if args.ids and args.mode == "replay" else None,
        )
        salts = 4 if (args.smoke and args.replay_salts is None) else (args.replay_salts or 64)
        base_rb = human_replay.resolve_replay_bin(args.base_replay_bin, base_bin)
        base_dir = human_replay.run_arm(
            base_rb, out_root / "replay" / "base", games, label="base",
            salts=salts, params=base_params, threads=args.threads,
        )
        cand_dir = None
        if paired and cand_bin is not None:
            cand_rb = human_replay.resolve_replay_bin(args.cand_replay_bin, cand_bin)
            cand_dir = human_replay.run_arm(
                cand_rb, out_root / "replay" / "cand", games, label="cand",
                salts=salts, params=cand_params, threads=args.threads,
            )
        report["replay"] = human_replay.summarize(base_dir, cand_dir, games)

    if args.mode in ("all", "checkpoints"):
        base_cp_dir = _run_checkpoints_arm(
            base_bin,
            out_root / "checkpoints" / "base",
            manifest,
            runs=cp_runs,
            threads=args.threads,
            ai_params=base_params,
        )
        if paired and cand_bin is not None:
            cand_cp_dir = _run_checkpoints_arm(
                cand_bin,
                out_root / "checkpoints" / "cand",
                manifest,
                runs=cp_runs,
                threads=args.threads,
                ai_params=cand_params,
            )
            report["checkpoints"] = compare_checkpoint_arms(base_cp_dir, cand_cp_dir, manifest)
        else:
            report["checkpoints"] = summarize_checkpoint_arm(base_cp_dir, manifest)

    report["coverage"] = build_coverage(
        report,
        split=args.split,
        category=args.category,
        ids=args.ids.split(",") if args.ids else None,
        smoke=args.smoke,
        source="run",
    )
    md = render_markdown(
        report,
        baseline_label=args.baseline_label,
        candidate_label=args.candidate_label if paired else None,
    )
    report["gate"] = gate(report) if paired else None
    md += "\n\n" + coverage_text(report["coverage"]) + "\n\n" + gate_text(report, paired)
    (out_root / "summary.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (out_root / "report.md").write_text(md + "\n", encoding="utf-8")
    sys.stdout.write(md + "\n")
    return 1 if paired and report["gate"] else 0


def _validate_report_arms(args: argparse.Namespace) -> bool:
    """Validate report CLI arm pairs before loading files; return whether run is paired."""
    parts = (
        ("proxy", bool(args.proxy_base), bool(args.proxy_cand)),
        ("checkpoints", bool(args.checkpoints_base), bool(args.checkpoints_cand)),
        ("replay", bool(args.replay_base), bool(args.replay_cand)),
    )
    orphans = [name for name, has_base, has_cand in parts if has_cand and not has_base]
    if orphans:
        flags = ", ".join(f"--{name}-cand (missing --{name}-base)" for name in orphans)
        raise ValueError(f"Orphan candidate flag(s) without baseline: {flags}")

    supplied = [(name, has_cand) for name, has_base, has_cand in parts if has_base]
    if not supplied:
        raise SystemExit("Provide at least one of --proxy-base, --checkpoints-base or --replay-base")

    paired_parts = [name for name, has_cand in supplied if has_cand]
    unpaired_parts = [name for name, has_cand in supplied if not has_cand]
    if paired_parts and unpaired_parts:
        raise ValueError(
            "Cannot mix paired and single-arm parts in one report "
            f"(paired: {', '.join(paired_parts)}; baseline-only: {', '.join(unpaired_parts)}). "
            "Pass matching --<part>-cand for every supplied part, or omit all candidate flags "
            "for a single-arm report."
        )
    return bool(paired_parts)


def cmd_report(args: argparse.Namespace) -> int:
    paired = _validate_report_arms(args)

    manifest = load_manifest(
        Path(args.manifest),
        smoke_only=args.smoke,
        category=args.category,
        split=args.split,
        ids=args.ids.split(",") if args.ids else None,
    )
    report: dict[str, Any] = {}

    if args.proxy_base:
        base_run = load_proxy_run(Path(args.proxy_base), prefix=args.proxy_base_prefix)
        if args.proxy_cand:
            cand_run = load_proxy_run(Path(args.proxy_cand), prefix=args.proxy_cand_prefix)
            report["proxy"] = compare_proxy_arms(
                base_run["games"],
                cand_run["games"],
                base_protocol=base_run["protocol"],
                cand_protocol=cand_run["protocol"],
                base_planned_seeds=base_run["planned_seeds"],
                cand_planned_seeds=cand_run["planned_seeds"],
            )
        else:
            report["proxy"] = summarize_proxy_arm(base_run["games"], protocol=base_run["protocol"])

    if args.checkpoints_base:
        base_dir = Path(args.checkpoints_base)
        if args.checkpoints_cand:
            report["checkpoints"] = compare_checkpoint_arms(
                base_dir, Path(args.checkpoints_cand), manifest
            )
        else:
            report["checkpoints"] = summarize_checkpoint_arm(base_dir, manifest)

    if args.replay_base:
        games = human_replay.load_games(Path(args.games), split=args.split)
        report["replay"] = human_replay.summarize(
            Path(args.replay_base), Path(args.replay_cand) if args.replay_cand else None, games
        )

    report["coverage"] = build_coverage(
        report,
        split=args.split,
        category=args.category,
        ids=args.ids.split(",") if args.ids else None,
        smoke=args.smoke,
        source="report",
    )
    md = render_markdown(
        report,
        baseline_label=args.baseline_label,
        candidate_label=args.candidate_label if paired else None,
    )
    report["gate"] = gate(report) if paired else None
    md += "\n\n" + coverage_text(report["coverage"]) + "\n\n" + gate_text(report, paired)
    if args.json:
        Path(args.json).parent.mkdir(parents=True, exist_ok=True)
        Path(args.json).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.md:
        Path(args.md).parent.mkdir(parents=True, exist_ok=True)
        Path(args.md).write_text(md + "\n", encoding="utf-8")
    sys.stdout.write(md + "\n")
    return 1 if paired and report["gate"] else 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = parser.add_subparsers(dest="command", required=True)

    def add_common_filters(p: argparse.ArgumentParser) -> None:
        p.add_argument("--manifest", default=str(DEFAULT_MANIFEST), help="Checkpoint manifest JSON")
        p.add_argument("--smoke", action="store_true", help="Run smoke subset (2 proxy games, 2 runs on smoke checkpoints)")
        p.add_argument("--category", choices=["stop_leader", "defense", "timing_push"], default=None)
        p.add_argument("--split", choices=["train", "held_out"], default=None)
        p.add_argument("--ids", default=None, help="Comma-separated checkpoint IDs to include")
        p.add_argument("--baseline-label", default="baseline")
        p.add_argument("--candidate-label", default="candidate")

    p_run = sub.add_parser("run", help="Run legatum-sim proxy and/or checkpoints and emit report")
    add_common_filters(p_run)
    p_run.add_argument("--mode", choices=["all", "proxy", "checkpoints", "replay"], default="all")
    p_run.add_argument("--out", required=True, help="Output directory for raw runs, summary.json, and report.md")
    p_run.add_argument("--sim-bin", default=None, help="Path to legatum-sim binary (single-arm or default base)")
    p_run.add_argument("--base-bin", default=None, help="Baseline legatum-sim binary")
    p_run.add_argument("--cand-bin", default=None, help="Candidate legatum-sim binary (enables paired mode)")
    p_run.add_argument("--base-params", default=None, help="Optional --ai-params JSON for baseline arm")
    p_run.add_argument("--cand-params", default=None, help="Optional --ai-params JSON for candidate arm (enables paired mode)")
    p_run.add_argument("--proxy-version", type=int, default=7, choices=[6, 7])
    p_run.add_argument("--proxy-games", type=int, default=None, help="Proxy-vs-Normal games (default 16, or 2 with --smoke)")
    p_run.add_argument("--runs", type=int, default=None, help="Runs per checkpoint scenario (default 16, or 2 with --smoke)")
    p_run.add_argument("--seed", type=int, default=1, help="Starting seed for Proxy-vs-Normal games")
    p_run.add_argument("--threads", type=int, default=None, help="Worker threads passed to legatum-sim")
    p_run.add_argument("--games", default=str(DEFAULT_GAMES), help="Recorded human games manifest")
    p_run.add_argument("--replay-salts", type=int, default=None, help="Runs per recorded game and mode (default 64, or 4 with --smoke)")
    p_run.add_argument("--base-replay-bin", default=None, help="Baseline hill_suite (default: examples/hill_suite beside the baseline legatum-sim)")
    p_run.add_argument("--cand-replay-bin", default=None, help="Candidate hill_suite (default: beside the candidate legatum-sim)")
    p_run.set_defaults(func=cmd_run)

    p_rep = sub.add_parser("report", help="Summarize existing legatum-sim proxy and/or checkpoint outputs")
    add_common_filters(p_rep)
    p_rep.add_argument("--proxy-base", default=None, help="Baseline proxy JSON file or directory of shards")
    p_rep.add_argument("--proxy-cand", default=None, help="Candidate proxy JSON file or directory of shards")
    p_rep.add_argument("--proxy-base-prefix", default=None, help="Shard filename prefix when --proxy-base is a dir")
    p_rep.add_argument("--proxy-cand-prefix", default=None, help="Shard filename prefix when --proxy-cand is a dir")
    p_rep.add_argument("--checkpoints-base", default=None, help="Directory of baseline <id>-baseline.json files")
    p_rep.add_argument("--checkpoints-cand", default=None, help="Directory of candidate <id>-baseline.json files")
    p_rep.add_argument("--games", default=str(DEFAULT_GAMES), help="Recorded human games manifest")
    p_rep.add_argument("--replay-base", default=None, help="Directory of baseline replay JSONL files")
    p_rep.add_argument("--replay-cand", default=None, help="Directory of candidate replay JSONL files")
    p_rep.add_argument("--json", default=None, help="Optional path to write summary JSON")
    p_rep.add_argument("--md", default=None, help="Optional path to write Markdown report")
    p_rep.set_defaults(func=cmd_report)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    sys.exit(main())
