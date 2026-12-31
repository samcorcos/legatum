#!/usr/bin/env python3
"""Recorded-human-game replay: the public gate for Normal AI against a real early conqueror.

Each game in `tools/sim/fixtures/human-games/` is a recorded game the human won, checked in as
orders only (the human seat's orders and where its own units stood, the starting position, seat
labels anonymised). `crates/sim/examples/hill_suite.rs --game` plays it on this engine in three
modes, every AI seat playing the arm under test:

  hybrid  the human's recorded orders, translated to the live game (Normal fills in an order that no
          longer applies). Turns 1 to 60.
  storm   Normal with the scripted rusher in the human seat, declaring on the recorded first victim
          on the recorded war turn and marching every unit on it. Turns 1 to 60. The stand-in for
          the human once recorded orders stop fitting.
  race    Normal (the arm) in the human seat from turn 1 to 100: its cities against the human's.

Per run, from the AI's side:
  conquest  the human seat took any city by the recorded first capture + GRACE turns (hybrid, storm)
  counter   the human seat lost a city by the window's end (hybrid, storm)
  cities    the human seat's cities at the start of turn 100 (race)

The pass rule is in `verdict()`; `human_bench.py` prints it.
"""

from __future__ import annotations

import json
import math
import subprocess
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent.parent
DEFAULT_GAMES = SCRIPT_DIR / "fixtures" / "human-games" / "manifest.json"

GRACE = 10  # turns after the recorded first capture that still count as the conquest landing
WINDOW = 60  # last turn played in hybrid and storm
RACE_END = 100
# A candidate fails a replay metric when it moves the metric the wrong way by more than its
# margin, or when the paired interval (Z standard errors) of the move lies wholly on the wrong
# side. Margins are about twice the A/A spread measured between disjoint salt ranges of the same
# build (README); Z = 2.5 keeps the chance that one of the five pooled rows fails a neutral change
# near 3%. With the checkpoint and Proxy tests the whole gate fails a neutral change roughly 10%
# of the time: a tripwire, so rerun on fresh salts (--salt-start) before acting on a lone FAIL.
MARGIN = {"conquest": 5.0, "counter": 10.0, "cities": 0.7}  # points, points, cities at turn 100
Z = 2.5


def load_games(
    path: Path,
    split: str | None = None,
    ids: list[str] | None = None,
    category: str | None = "early",
) -> list[dict[str, Any]]:
    manifest = json.loads(path.read_text(encoding="utf-8"))
    out = []
    for g in manifest["games"]:
        if category is not None and g.get("category", "early") != category:
            continue
        if split and g["split"] != split:
            continue
        if ids and g["id"] not in ids:
            continue
        file = path.parent / g["path"]
        data = json.loads(file.read_text(encoding="utf-8"))
        if data.get("format") != "legatum-human-game" or data.get("id") != g["id"]:
            raise ValueError(f"{file}: not the recorded game {g['id']!r}")
        out.append({**g, "file": file, "recorded": data["recorded"]})
    if not out:
        raise ValueError("no recorded games selected")
    return out


def resolve_replay_bin(explicit: str | None, sim_bin: Path | None) -> Path:
    if explicit:
        path = Path(explicit)
    elif sim_bin is not None:
        path = sim_bin.parent / "examples" / "hill_suite"
    else:
        path = REPO_ROOT / "target" / "release" / "examples" / "hill_suite"
    if not path.is_file():
        raise FileNotFoundError(
            f"hill_suite not found at {path}. Build with "
            "`cargo build --release -p legatum-sim --example hill_suite` or pass --replay-bin."
        )
    return path


def _modes(game: dict[str, Any]) -> list[tuple[str, list[str]]]:
    rec = game["recorded"]
    modes = [("hybrid", ["--mode", "hybrid", "--end", str(WINDOW)])]
    if rec.get("victim") is not None and rec.get("war_on_victim") is not None:
        modes.append(("storm", [
            "--mode", "storm", "--end", str(WINDOW),
            "--victim", str(rec["victim"]), "--war-turn", str(rec["war_on_victim"]),
        ]))
    modes.append(("race", ["--mode", "hard", "--seat-arm", "on", "--end", str(RACE_END)]))
    return modes


def run_arm(
    replay_bin: Path,
    out_dir: Path,
    games: list[dict[str, Any]],
    *,
    label: str,
    salts: int,
    salt_start: int = 0,
    params: Path | None = None,
    threads: int | None = None,
) -> Path:
    """Play every game and mode for one arm; one JSONL per game and mode in out_dir."""
    out_dir.mkdir(parents=True, exist_ok=True)
    arm = f"{label}={params}" if params else label
    for g in games:
        for mode, extra in _modes(g):
            cmd = [
                str(replay_bin), "--game", str(g["file"]), "--arms", arm,
                "--salts", str(salts), "--salt-start", str(salt_start),
                "--out", str(out_dir / f"{g['id']}.{mode}.jsonl"), *extra,
            ]
            if threads:
                cmd += ["--threads", str(threads)]
            subprocess.run(cmd, cwd=str(REPO_ROOT), check=True, stderr=subprocess.DEVNULL)
    return out_dir


def _rows(path: Path) -> dict[int, dict[str, Any]]:
    rows = {}
    with path.open(encoding="utf-8") as f:
        for line in f:
            r = json.loads(line)
            rows[int(r["salt"])] = r
    return rows


def run_metrics(row: dict[str, Any], mode: str, recorded: dict[str, Any]) -> dict[str, float]:
    if mode == "race":
        at = row.get("seat_cities_at") or {}
        return {"cities": float(at.get(str(RACE_END), row["seat_cities"]))}
    deadline = (recorded.get("first_capture") or WINDOW) + GRACE
    return {
        "conquest": float(any(c[0] <= deadline for c in row["captures"])),
        "counter": float(bool(row["losses"])),
    }


# For each metric: +1 when a higher value is better for the AI, -1 when lower is better.
DIRECTION = {"conquest": -1, "counter": +1, "cities": +1}


def _paired(diffs: list[float]) -> tuple[float, float]:
    n = len(diffs)
    mean = sum(diffs) / n
    if n < 2:
        return mean, float("inf")
    var = sum((d - mean) ** 2 for d in diffs) / (n - 1)
    return mean, math.sqrt(var / n)


def summarize(base_dir: Path, cand_dir: Path | None, games: list[dict[str, Any]]) -> dict[str, Any]:
    """Per game, mode and metric: base rate, candidate rate, paired difference and its 95% interval."""
    cells = []
    pooled: dict[tuple[str, str, str], list[tuple[float, float]]] = {}
    for g in games:
        for mode, _ in _modes(g):
            name = f"{g['id']}.{mode}.jsonl"
            base = _rows(base_dir / name)
            cand = _rows(cand_dir / name) if cand_dir else base
            if set(base) != set(cand):
                raise ValueError(f"{name}: salts differ between arms")
            per: dict[str, list[tuple[float, float]]] = {}
            for s in sorted(base):
                b = run_metrics(base[s], mode, g["recorded"])
                c = run_metrics(cand[s], mode, g["recorded"])
                for k in b:
                    per.setdefault(k, []).append((b[k], c[k]))
                    for split in (g["split"], "all"):
                        pooled.setdefault((split, mode, k), []).append((b[k], c[k]))
            for k, pairs in per.items():
                cells.append(_cell(g["id"], g["split"], mode, k, pairs))
    totals = [_cell("pooled", split, mode, k, pairs) for (split, mode, k), pairs in sorted(pooled.items())]
    return {"cells": cells, "pooled": totals, "paired": cand_dir is not None}


def _cell(gid: str, split: str, mode: str, metric: str, pairs: list[tuple[float, float]]) -> dict[str, Any]:
    n = len(pairs)
    base = sum(b for b, _ in pairs) / n
    cand = sum(c for _, c in pairs) / n
    diff, se = _paired([c - b for b, c in pairs])
    scale = 100.0 if metric != "cities" else 1.0
    return {
        "game": gid, "split": split, "mode": mode, "metric": metric, "runs": n,
        "base": base * scale, "cand": cand * scale,
        "diff": diff * scale, "ci": [(diff - Z * se) * scale, (diff + Z * se) * scale],
    }


def verdict(summary: dict[str, Any]) -> list[str]:
    """Reasons the candidate fails (empty: PASS). Judged on the pooled `all` rows per mode and metric."""
    if not summary["paired"]:
        return []
    fails = []
    for row in summary["pooled"]:
        if row["split"] != "all":
            continue
        worse = -DIRECTION[row["metric"]] * row["diff"]  # > 0 means worse for the AI
        lo, hi = row["ci"]
        worse_ci_lo = lo if DIRECTION[row["metric"]] < 0 else -hi  # lower bound of `worse`
        if worse > MARGIN[row["metric"]] or (worse > 0 and worse_ci_lo > 0):
            unit = "cities" if row["metric"] == "cities" else "points"
            fails.append(
                f"replay {row['mode']} {row['metric']}: {row['base']:.1f} -> {row['cand']:.1f} "
                f"({row['diff']:+.1f} {unit}, interval {lo:+.1f} to {hi:+.1f})"
            )
    return fails


def render(summary: dict[str, Any], baseline: str, candidate: str | None) -> str:
    head = f"| game | split | mode | metric | runs | {baseline} |"
    rule = "|---|---|---|---|---:|---:|"
    if candidate:
        head += f" {candidate} | diff (±{Z} SE) |"
        rule += "---:|---|"
    lines = ["## Recorded human games (replay)", "",
             "conquest: the human seat takes a city by the recorded first capture + "
             f"{GRACE} turns (lower is better for the AI). counter: the human seat loses a city "
             f"by turn {WINDOW} (higher is better). cities: Normal in the human seat, cities at "
             f"turn {RACE_END} (higher is better). Rates in %.", "", head, rule]
    for r in summary["cells"] + summary["pooled"]:
        line = f"| {r['game']} | {r['split']} | {r['mode']} | {r['metric']} | {r['runs']} | {r['base']:.1f} |"
        if candidate:
            line += f" {r['cand']:.1f} | {r['diff']:+.1f} ({r['ci'][0]:+.1f} to {r['ci'][1]:+.1f}) |"
        lines.append(line)
    return "\n".join(lines)
