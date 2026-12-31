#!/usr/bin/env python3
"""Recorded-rush gate: replay real early conquests against a Normal change.

    tools/ai-quality/rush_replays.py CELLS.json --bin RUSH_LADDER --arm base --arm NAME:gene=v,...
                                     [--salts 32] [--turns 60] [--grace 5] [--out DIR]

CELLS.json lists recorded games in which a human seat took an AI city early (kept outside Git:
they are player recordings). Each cell: `tape` (the recording's inner `tape` JSON), `human` and
`victim` seats, `war` (first turn the two were at war) and `capture` (the recorded capture turn).

Each cell is played on its recorded lobby and map with `rush_ladder --mode rush --tape`: the
human's seat plays Normal with the scripted rusher on top (`legatum_wasm::rusher`), declaring on the
recorded victim at the recorded war turn and storming its nearest city; every seat plays the
arm's genes (`--all 1`, so the victim and its neighbours carry the change). Salts reseed every
brain and the dice, the same way in every arm, so arms are paired run for run.

Per arm: how often the victim loses a city by the recorded capture turn plus `--grace`, how often
it loses its capital by `--turns`, and the paired difference from the first arm. A change passes
the gate when it does not make the recorded rush succeed more often.
"""

import argparse
import json
import math
import os
import subprocess


def run(cell, arm, args):
    label = arm.split(":", 1)[0]
    out = os.path.join(args.out, f"{os.path.basename(cell['tape'])}.{label}.jsonl")
    cmd = [
        args.bin, "--arm", arm, "--all", "1", "--mode", "rush", "--tape", cell["tape"],
        "--observe", str(cell["victim"]), "--rusher", str(cell["human"]),
        "--war-turn", str(cell["war"]), "--games", str(args.salts), "--turns", str(args.turns),
        "--out", out,
    ]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    rows = {}
    with open(out) as f:
        for line in f:
            g = json.loads(line)
            rows[g["seed"]] = g
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cells")
    ap.add_argument("--bin", required=True)
    ap.add_argument("--arm", action="append", required=True)
    ap.add_argument("--salts", type=int, default=32)
    ap.add_argument("--turns", type=int, default=60)
    ap.add_argument("--grace", type=int, default=5)
    ap.add_argument("--out", default="/tmp/rush_replays")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    cells = json.load(open(args.cells))
    # outcome[arm][(cell, salt)] = (lost a city by the deadline, lost the capital)
    outcome = {a: {} for a in args.arm}
    per_cell = []
    for i, cell in enumerate(cells):
        line = [f"{cell.get('hf', '?')}>{cell.get('vf', '?')} T{cell['capture']}"]
        for arm in args.arm:
            rows = run(cell, arm, args)
            hits = 0
            for seed, g in rows.items():
                lost = g["first_lost"] is not None and g["first_lost"] <= cell["capture"] + args.grace
                outcome[arm][(i, seed)] = (lost, g["capital_lost"] is not None)
                hits += lost
            line.append(f"{hits}/{len(rows)}")
        per_cell.append("  ".join(line))
    print("per cell (recorded rush > victim, recorded capture turn; city lost by deadline per arm):")
    for line in per_cell:
        print("  " + line)
    base = outcome[args.arm[0]]
    print(f"{'arm':28s} {'runs':>5s} {'city lost':>9s} {'capital lost':>12s} {'diff pp':>8s} {'+/-':>5s} {'b/c':>7s}")
    for arm in args.arm:
        o = outcome[arm]
        keys = sorted(set(o) & set(base))
        n = len(keys)
        lost = sum(o[k][0] for k in keys) / n
        cap = sum(o[k][1] for k in keys) / n
        b = sum(1 for k in keys if o[k][0] and not base[k][0])
        c = sum(1 for k in keys if base[k][0] and not o[k][0])
        se = math.sqrt(max(b + c - (b - c) ** 2 / n, 0)) / n
        print(f"{arm.split(':', 1)[0]:28s} {n:5d} {lost:9.1%} {cap:12.1%} {(b - c) / n * 100:+8.2f} {se * 100:5.2f} {b:3d}/{c:<3d}")


if __name__ == "__main__":
    main()
