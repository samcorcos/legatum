#!/usr/bin/env python3
"""Paired comparison of `rush_ladder --mode duel` runs (one arm per JSONL file).

    tools/ai-quality/rush_pair.py BASE.jsonl ARM.jsonl [ARM2.jsonl ...]

Games are paired by seed (the observed seat, its faction and the map match across arms). For
each arm, against the base: win rate difference with its paired standard error, VP share
difference with its standard error, seats eliminated before turn 50 (and by whom), seats with
Walls by turn 30, and mean cities on turns 50 and 100. One row per arm; the standard errors
are what a screen reads (see issue 844 review: 1,200 games to screen, 4,000 to confirm).
"""

import collections
import json
import math
import sys


def load(path):
    rows = {}
    with open(path) as f:
        for line in f:
            g = json.loads(line)
            rows[g["seed"]] = g
    return rows


def early(g):
    t = g.get("eliminated_turn")
    return t is not None and t < 50


def walled30(g):
    t = g.get("first_walls")
    return t is not None and t <= 30


def row(name, base, arm):
    seeds = sorted(set(base) & set(arm))
    n = len(seeds)
    if n == 0:
        return f"{name:16s} no shared seeds"
    a = [base[s] for s in seeds]
    c = [arm[s] for s in seeds]
    gain = sum(1 for x, y in zip(a, c) if y["won"] and not x["won"])
    loss = sum(1 for x, y in zip(a, c) if x["won"] and not y["won"])
    se = math.sqrt(max(gain + loss - (gain - loss) ** 2 / n, 0)) / n
    dv = [y["vp_share"] - x["vp_share"] for x, y in zip(a, c)]
    m = sum(dv) / n
    sv = math.sqrt(sum((v - m) ** 2 for v in dv) / max(n - 1, 1) / n)

    def mean(rows, key):
        return sum(r["cities_at"].get(key, 0) for r in rows) / n

    def rate(rows, f):
        return sum(1 for r in rows if f(r)) / n

    return (
        f"{name:16s} {n:5d} {rate(a, lambda r: r['won']):6.1%} {rate(c, lambda r: r['won']):6.1%} "
        f"{(gain - loss) / n * 100:+6.2f}±{se * 100:4.2f} {gain:3d}/{loss:<3d} "
        f"{m * 100:+6.2f}±{sv * 100:4.2f} "
        f"{sum(map(early, a)):4d}>{sum(map(early, c)):<4d} "
        f"{rate(a, walled30):5.1%}>{rate(c, walled30):<5.1%} "
        f"{mean(a, '50'):4.2f}>{mean(c, '50'):<4.2f} {mean(a, '100'):4.2f}>{mean(c, '100'):<4.2f}"
    )


def takers(rows):
    by = collections.Counter(r.get("eliminated_by") or "?" for r in rows.values() if early(r))
    return dict(by.most_common())


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    base = load(sys.argv[1])
    print(
        f"{'arm':16s} {'games':>5s} {'base':>6s} {'arm':>6s} {'win diff pp':>11s} {'+/-':>7s} "
        f"{'VP share pp':>11s} {'el<50':>9s} {'walls T30':>11s} {'cities T50':>9s} {'T100':>9s}"
    )
    print(f"base early eliminations by: {takers(base)}")
    for path in sys.argv[2:]:
        arm = load(path)
        name = path.rsplit("/", 1)[-1].removesuffix(".jsonl")
        print(row(name, base, arm))
        print(f"  {name} early eliminations by: {takers(arm)}")


if __name__ == "__main__":
    main()
