#!/usr/bin/env python3
"""Paired faction census helpers: load cloud runs, win share per seat, paired difference by seed.

Used by ablate_report.py. Standard library only.

- load(run): {seed: game} from every sim report under <run>/slice-*/out/*.json(.gz) (the layout
  `tools/cloud/run-batch.sh` downloads). Each player record gains `won`: its id is among the
  game's `winner_players`.
- rate(games, faction): (win share per seat of the faction, as a fraction; seats).
- paired(control, games, faction): (difference in percentage points, (low, high) 95% bootstrap
  interval, paired seats). Per seed both runs seat the faction in, the faction's win share in that
  game (rule off minus control); the interval resamples those games (BOOTSTRAP draws, fixed RNG
  seed, so a report is reproducible). Raises ValueError when no seed pairs up.
"""

import glob
import gzip
import json
import os
import random

BOOTSTRAP = 2000
RNG_SEED = 3700001


def _read(path):
    opener = gzip.open if path.endswith(".gz") else open
    with opener(path, "rt") as f:
        return json.load(f)


def load(run):
    paths = sorted(
        glob.glob(os.path.join(run, "slice-*", "out", "*.json.gz"))
        + glob.glob(os.path.join(run, "slice-*", "out", "*.json"))
    )
    games = {}
    for path in paths:
        data = _read(path)
        # The sim also writes other JSON (status, tapes); keep only reports.
        if not (isinstance(data, dict) and {"meta", "summary", "games"} <= data.keys()):
            continue
        for game in data["games"]:
            winners = set(game.get("winner_players") or [])
            for player in game["players"]:
                player["won"] = player["id"] in winners
            games[str(game["seed"])] = game
    if not games:
        raise SystemExit(f"census: no sim reports under {run}")
    return games


def _share(game, faction):
    """The faction's win share in one game (wins over its seats), or None if it has no seat."""
    seats = [p for p in game["players"] if p["faction"] == faction]
    return sum(p["won"] for p in seats) / len(seats) if seats else None


def rate(games, faction):
    seats = [p for g in games.values() for p in g["players"] if p["faction"] == faction]
    return (sum(p["won"] for p in seats) / len(seats) if seats else 0.0), len(seats)


def paired(control, games, faction):
    diffs = []
    for seed in sorted(control.keys() & games.keys()):
        before, after = _share(control[seed], faction), _share(games[seed], faction)
        if before is not None and after is not None:
            diffs.append(after - before)
    if not diffs:
        raise ValueError(f"no game seats {faction} under the same seed in both runs")
    n = len(diffs)
    rng = random.Random(RNG_SEED)
    means = sorted(sum(rng.choices(diffs, k=n)) / n for _ in range(BOOTSTRAP))
    low, high = means[int(BOOTSTRAP * 0.025)], means[int(BOOTSTRAP * 0.975) - 1]
    return 100 * sum(diffs) / n, (100 * low, 100 * high), n
