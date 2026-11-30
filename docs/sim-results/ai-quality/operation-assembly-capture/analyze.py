#!/usr/bin/env python3
"""Tables for the assembly-capture reach and paired-outcome measurement.

analyze.py paired-games.jsonl.gz [--json summary.json] > results-tables.md
Standard library only. Intervals: Wilson 95% for shares; percentile bootstrap (10,000
resamples of whole pairs, seed 472) for paired mean differences.
"""
import gzip
import json
import math
import random
import sys
from collections import defaultdict

STAGES = [
    "waiting, not assembling",
    "assembling, not at war with the target's team",
    "at war, target or its tile not visible or not the enemy's",
    "visible enemy target with HP left",
    "target at 0 HP, a military unit on its tile",
    "empty 0 HP target, no free adjacent melee land unit",
    "adjacent melee unit, none allowed to step in safely this turn",
    "capture available",
]
BLOCKS = ["discovery", "heldout"]


def wilson(k, n):
    if n == 0:
        return (0.0, 0.0)
    z = 1.959963984540054
    p = k / n
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return (max(0.0, c - h), min(1.0, c + h))


def boot(diffs, rng):
    n = len(diffs)
    means = sorted(sum(rng.choices(diffs, k=n)) / n for _ in range(10000))
    return (sum(diffs) / n, means[249], means[9749])


def pct(k, n):
    lo, hi = wilson(k, n)
    return f"{k}/{n} ({100 * k / n:.1f}%, 95% CI {100 * lo:.1f}% to {100 * hi:.1f}%)"


def load(path):
    opener = gzip.open if path.endswith(".gz") else open
    pairs = defaultdict(dict)
    with opener(path, "rt") as f:
        for line in f:
            r = json.loads(line)
            pairs[(r["block"], r["seed"])][r["arm"]] = r
    return {k: v for k, v in pairs.items() if len(v) == 2}


def outcome(r):
    return (r["standings"], r["winners"], r["end_turn"], r["finished"])


def main():
    path = sys.argv[1]
    json_out = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    pairs = load(path)
    summary = {}
    out = []
    w = out.append
    for block in BLOCKS:
        ps = {k[1]: v for k, v in pairs.items() if k[0] == block}
        if not ps:
            continue
        n = len(ps)
        s = summary[block] = {"pairs": n, "first_seed": min(ps), "last_seed": max(ps)}
        w(f"## {block}: seeds {min(ps)} to {max(ps)}, {n} pairs\n")

        # 1. Reach with the gene off (the shipped default).
        seat_turns = [0] * 8
        games_at = [0] * 8
        attacking = 0
        for v in ps.values():
            b = v["baseline"]
            attacking += b["attacking"]
            for i, x in enumerate(b["stages"]):
                seat_turns[i] += x
            deepest = max([i for i, x in enumerate(b["stages"]) if x], default=-1)
            for i in range(deepest + 1):
                games_at[i] += 1
        waiting = sum(seat_turns)
        s["baseline_stage_seat_turns"] = seat_turns
        s["baseline_games_reaching_stage"] = games_at
        s["baseline_attacking_seat_turns"] = attacking
        w("### Reach with the gene off\n")
        w(f"Operations waited on {waiting} seat-turns and attacked on {attacking}.\n")
        w("| Stage | Deepest precondition met | Waiting seat-turns | Share of waiting | Games reaching this stage or later |")
        w("| ---: | --- | ---: | ---: | ---: |")
        for i, name in enumerate(STAGES):
            w(f"| {i} | {name} | {seat_turns[i]} | {100 * seat_turns[i] / waiting:.2f}% | {games_at[i]} |")
        w("")
        reach = sorted(sd for sd, v in ps.items() if v["baseline"]["stages"][7])
        s["baseline_games_with_capture_available"] = len(reach)
        w(f"Games with at least one available capture: {pct(len(reach), n)}.\n")

        # Episodes: one seat waiting on one target at 0 HP.
        episodes = defaultdict(list)
        for sd, v in ps.items():
            for turn, player, target, stage in v["baseline"]["zero_hp"]:
                episodes[(sd, player, target)].append((turn, stage))
        open_eps = {k: e for k, e in episodes.items() if any(st == 7 for _, st in e)}
        waits = sorted(sum(1 for _, st in e if st == 7) for e in open_eps.values())
        s["baseline_episodes_zero_hp"] = len(episodes)
        s["baseline_episodes_capture_available"] = len(open_eps)
        s["baseline_capture_available_seat_turns_per_episode"] = waits
        w(
            f"A seat waited on a 0 HP target in {len(episodes)} seat-and-target episodes; the capture "
            f"was available in {len(open_eps)} of them, for {sum(waits)} seat-turns in total "
            f"(per episode: median {waits[len(waits) // 2] if waits else 0}, max {waits[-1] if waits else 0}).\n"
        )

        # 2. What the gene changed.
        diverged = sorted(sd for sd, v in ps.items() if outcome(v["baseline"]) != outcome(v["candidate"]))
        trace_only = sorted(
            sd
            for sd, v in ps.items()
            if outcome(v["baseline"]) == outcome(v["candidate"])
            and (v["baseline"]["stages"], v["baseline"]["zero_hp"]) != (v["candidate"]["stages"], v["candidate"]["zero_hp"])
        )
        unreached_diverged = [sd for sd in diverged + trace_only if sd not in reach]
        winner_changed = [sd for sd in diverged if ps[sd]["baseline"]["winners"] != ps[sd]["candidate"]["winners"]]
        s["pairs_final_outcome_differs"] = len(diverged)
        s["pairs_only_trace_differs"] = len(trace_only)
        s["pairs_differ_without_available_capture"] = len(unreached_diverged)
        s["pairs_winner_differs"] = len(winner_changed)
        w("### Gene on against gene off, same seeds\n")
        w(f"- Pairs with any different final standing, winner or end turn: {pct(len(diverged), n)}.")
        w(f"- Pairs with the same final outcome but a different operation trace: {len(trace_only)}.")
        w(f"- Pairs that differ in any way without an available capture in the gene-off game: {len(unreached_diverged)}.")
        identical_offered = [sd for sd in reach if sd not in diverged and sd not in trace_only]
        s["pairs_capture_available_but_identical"] = len(identical_offered)
        w(f"- Pairs with an available capture in the gene-off game and no difference of any kind: {len(identical_offered)}.")
        w(f"- Pairs with a different winner: {len(winner_changed)}.\n")

        # 3. The first seat offered a capture, in both arms.
        w("### The first seat offered a capture\n")
        w("Cities and VP are that seat's at the end of the game; gene off → gene on.\n")
        w("| Seed | Turn | Seat | Seat-turns offered (off) | Cities | VP | Alive | Won | Game end turn |")
        w("| ---: | ---: | ---: | ---: | --- | --- | --- | --- | --- |")
        d_cities, d_vp, d_won, d_end = [], [], [], []
        up = down = same = 0
        for sd in sorted(ps):
            b, c = ps[sd]["baseline"], ps[sd]["candidate"]
            first = min(((t, p) for t, p, _, st in b["zero_hp"] if st == 7), default=None)
            if first is None:
                d_cities.append(0)
                d_vp.append(0)
                d_won.append(0)
                d_end.append(0)
                continue
            turn, seat = first
            offered = sum(1 for _, p, _, st in b["zero_hp"] if st == 7 and p == seat)
            (bc, bv, ba), (cc, cv, ca) = b["standings"][seat], c["standings"][seat]
            bw, cw = seat in b["winners"], seat in c["winners"]
            d_cities.append(cc - bc)
            d_vp.append(cv - bv)
            d_won.append(int(cw) - int(bw))
            d_end.append(c["end_turn"] - b["end_turn"])
            up += cc > bc
            down += cc < bc
            same += cc == bc
            yn = lambda x: "yes" if x else "no"
            w(
                f"| {sd} | {turn} | {seat} | {offered} | {bc} → {cc} | {bv} → {cv} | {yn(ba)} → {yn(ca)} "
                f"| {yn(bw)} → {yn(cw)} | {b['end_turn']} → {c['end_turn']} |"
            )
        w("")
        rng = random.Random(472)
        s["first_offered_seat"] = {"more_cities": up, "fewer_cities": down, "same_cities": same}
        w(f"Of those {len(reach)} seats, {up} ended with more cities with the gene on, {down} with fewer and {same} with the same.\n")
        w(f"Paired mean difference (gene on minus gene off) over all {n} pairs; pairs without an offered capture count as 0:\n")
        w("| Measure | Mean difference | 95% bootstrap interval |")
        w("| --- | ---: | --- |")
        for name, d in [("Final cities", d_cities), ("Final VP", d_vp), ("Won", d_won), ("Game end turn", d_end)]:
            m, lo, hi = boot(d, rng)
            s["first_offered_seat"][name] = {"mean": m, "low": lo, "high": hi}
            w(f"| {name} | {m:+.4f} | {lo:+.4f} to {hi:+.4f} |")
        w("")
        if reach:
            w(f"The same differences over only the {len(reach)} pairs with an offered capture:\n")
            w("| Measure | Mean difference | 95% bootstrap interval |")
            w("| --- | ---: | --- |")
            for name, d in [("Final cities", d_cities), ("Final VP", d_vp), ("Won", d_won), ("Game end turn", d_end)]:
                dd = [x for sd, x in zip(sorted(ps), d) if sd in reach]
                m, lo, hi = boot(dd, rng)
                s["first_offered_seat"][name + " (offered pairs)"] = {"mean": m, "low": lo, "high": hi}
                w(f"| {name} | {m:+.3f} | {lo:+.3f} to {hi:+.3f} |")
            w("")
    print("\n".join(out))
    if json_out:
        with open(json_out, "w") as f:
            json.dump(summary, f, indent=2, sort_keys=True)
            f.write("\n")


main()
