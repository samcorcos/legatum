#!/usr/bin/env python3
"""Tables for the assembly-capture paired acceptance measurement (#472).

analyze.py paired-games.jsonl.gz [--json summary.json] > results.md
Standard library only. Every seat plays the arm's genes ("on" is what a default-on Hard AI
would be). Intervals: Wilson 95% for shares; percentile bootstrap over whole pairs
(4,000 resamples, seed 472) for paired mean differences.
"""
import gzip
import json
import math
import random
import sys
from collections import defaultdict

BLOCKS = ["public", "heldout"]
CAPTURE = 7  # assembly_trace stage: capture available (gene on: the capture order was issued)


def wilson(k, n):
    if n == 0:
        return (0.0, 0.0)
    z = 1.959963984540054
    p = k / n
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return (max(0.0, c - h), min(1.0, c + h))


def pct(k, n):
    if n == 0:
        return "0/0"
    lo, hi = wilson(k, n)
    return f"{k}/{n} ({100 * k / n:.1f}%, 95% CI {100 * lo:.1f}% to {100 * hi:.1f}%)"


def boot(diffs, rng, reps=4000):
    n = len(diffs)
    if n == 0:
        return (0.0, 0.0, 0.0)
    means = sorted(sum(rng.choices(diffs, k=n)) / n for _ in range(reps))
    return (sum(diffs) / n, means[int(reps * 0.025)], means[int(reps * 0.975) - 1])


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


def first_offer(r):
    return min(((t, p, c) for t, p, c, st in r["zero_hp"] if st == CAPTURE), default=None)


def analyse(ps, label, s, w, rng):
    n = len(ps)
    seeds = sorted(ps)
    w(f"## {label}: {n} pairs\n")
    s["pairs"] = n
    if seeds:
        s["seeds"] = [seeds[0][1], seeds[-1][1]] if label != "Both blocks" else None
    fin = sum(v[a]["finished"] for v in ps.values() for a in ("baseline", "candidate"))
    mism = sum(v[a]["mismatches"] for v in ps.values() for a in ("baseline", "candidate"))
    s["games_finished"] = fin
    played = [k for k, v in ps.items() if not v["candidate"].get("copied")]
    s["pairs_both_played"] = len(played)
    w(f"Pairs with both games played: {len(played)}; pairs whose gene-off game offered no capture, so the gene-on game is that game copied: {n - len(played)}.\n")
    w(f"Games finished before the 700-turn cap: {fin} of {2 * n}; replay mismatches: {mism}.\n")

    # Reach.
    offered = [k for k, v in ps.items() if v["baseline"]["stages"][CAPTURE]]
    fired = [k for k, v in ps.items() if v["candidate"]["stages"][CAPTURE]]
    off_turns = sum(v["baseline"]["stages"][CAPTURE] for v in ps.values())
    on_orders = sum(v["candidate"]["stages"][CAPTURE] for v in ps.values())
    waiting = sum(sum(v["baseline"]["stages"]) for v in ps.values())
    s["games_capture_available_off"] = len(offered)
    s["games_capture_ordered_on"] = len(fired)
    s["capture_orders_on"] = on_orders
    w("### Reach\n")
    w(f"- Gene off: games where an assembling operation could have taken its empty 0 HP target at least once: {pct(len(offered), n)}; {off_turns} of {waiting} waiting seat-turns.")
    w(f"- Gene on: games where the capture order was issued at least once: {pct(len(fired), n)}; {on_orders} orders in all ({on_orders / n:.3f} a game).\n")

    # What each issued order did (gene on).
    orders = took = 0
    tempo, later_other, never, held_on, held_off = [], 0, 0, 0, 0
    seen = set()
    for k, v in ps.items():
        c_on, b = v["candidate"], v["baseline"]
        cap_on = {(t, city, to) for t, city, _, to in c_on["captures"]}
        owner_on = dict((c, o) for c, o in c_on["target_owner_end"])
        owner_off = dict((c, o) for c, o in b["target_owner_end"])
        for t, p, c, st in c_on["zero_hp"]:
            if st != CAPTURE:
                continue
            orders += 1
            took += (t, c, p) in cap_on
            if (k, p, c) in seen:
                continue
            seen.add((k, p, c))
            held_on += owner_on.get(c) == p
            held_off += owner_off.get(c) == p
            # Gene off: when did this seat take the same city, if at all?
            later = [bt for bt, city, _, to in b["captures"] if city == c and to == p and bt >= t]
            other = [bt for bt, city, _, to in b["captures"] if city == c and to != p and bt >= t]
            if later and (not other or min(later) <= min(other)):
                tempo.append(min(later) - t)
            elif other:
                later_other += 1
            else:
                never += 1
    eps = len(seen)
    w("### Every capture order (gene on)\n")
    w("Cities, VP and winner are the ordering seat's at game end; gene off → gene on.\n")
    w("| Seed | Turn | Seat | Faction | Took the city that turn | Gene off: same seat took it | Held at end | Cities | VP | Won |")
    w("| ---: | ---: | ---: | --- | --- | --- | --- | --- | --- | --- |")
    for k in sorted(ps):
        b, c = ps[k]["baseline"], ps[k]["candidate"]
        for t, p, city, st in c["zero_hp"]:
            if st != CAPTURE:
                continue
            took_now = any(ct == t and cc == city and to == p for ct, cc, _, to in c["captures"])
            later = [bt for bt, cc, _, to in b["captures"] if cc == city and to == p and bt >= t]
            off_owner = dict((x, o) for x, o in b["target_owner_end"]).get(city)
            on_owner = dict((x, o) for x, o in c["target_owner_end"]).get(city)
            yn = lambda x: "yes" if x else "no"
            (bc, bv, _), (cc_, cv, _) = b["standings"][p], c["standings"][p]
            w(f"| {k[1]} | {t} | {p} | {b['factions'][p]} | {yn(took_now)} | "
              f"{f'{min(later) - t} turn(s) later' if later else 'never'} | {yn(off_owner == p)} → {yn(on_owner == p)} | "
              f"{bc} → {cc_} | {bv} → {cv} | {yn(p in b['winners'])} → {yn(p in c['winners'])} |")
    w("")
    s["orders"] = orders
    s["orders_took_city_same_turn"] = took
    s["episodes"] = eps
    s["episode_gene_off_same_seat_took_later"] = len(tempo)
    s["episode_gene_off_tempo_turns"] = sorted(tempo)
    s["episode_gene_off_other_took_first"] = later_other
    s["episode_gene_off_never_taken"] = never
    s["episode_held_at_end_on"] = held_on
    s["episode_held_at_end_off"] = held_off
    w("### What the capture did (gene on)\n")
    w(f"- Capture orders that took the city the same turn: {pct(took, orders)}.")
    w(f"- Distinct seat-and-target episodes with an order: {eps}. In the paired gene-off game the same seat took that city later in {len(tempo)} "
      f"(turns later: median {sorted(tempo)[len(tempo) // 2] if tempo else 0}, mean {sum(tempo) / len(tempo) if tempo else 0:.1f}, max {max(tempo) if tempo else 0}), "
      f"another empire took it first in {later_other}, and nobody took it in {never}.")
    w(f"- The capturing seat held that city at game end in {held_on} of {eps} episodes with the gene on and {held_off} with it off.\n")

    # Divergence.
    diverged = [k for k, v in ps.items() if outcome(v["baseline"]) != outcome(v["candidate"])]
    unexplained = [k for k in played if k not in offered and (
        outcome(ps[k]["baseline"]) != outcome(ps[k]["candidate"])
        or ps[k]["baseline"]["zero_hp"] != ps[k]["candidate"]["zero_hp"]
        or ps[k]["baseline"]["stages"] != ps[k]["candidate"]["stages"])]
    unoffered_played = sum(1 for k in played if k not in offered)
    winner = [k for k in diverged if ps[k]["baseline"]["winners"] != ps[k]["candidate"]["winners"]]
    s["pairs_diverged"] = len(diverged)
    s["pairs_diverged_without_offer"] = len(unexplained)
    s["pairs_winner_changed"] = len(winner)
    w("### Gene on against gene off, same seeds\n")
    w(f"- Pairs with any different final standing, winner or end turn: {pct(len(diverged), n)}.")
    w(f"- Played pairs with no capture available in the gene-off game that differ in any way (outcome or trace): {len(unexplained)} of {unoffered_played} (must be 0: the gene acts only on an offered capture).")
    w(f"- Pairs with a different winner: {len(winner)}.\n")

    # The first seat offered the capture, all pairs (unoffered pairs count 0) and offered pairs only.
    meas = {"Final cities": [], "Final VP": [], "Alive at end": [], "Won": []}
    end_turn = []
    off_k = []
    for k in sorted(ps):
        b, c = ps[k]["baseline"], ps[k]["candidate"]
        end_turn.append(c["end_turn"] - b["end_turn"])
        f = first_offer(b)
        if f is None:
            for m in meas.values():
                m.append(0)
            continue
        off_k.append(len(end_turn) - 1)
        _, p, _ = f
        (bc, bv, ba), (cc, cv, ca) = b["standings"][p], c["standings"][p]
        meas["Final cities"].append(cc - bc)
        meas["Final VP"].append(cv - bv)
        meas["Alive at end"].append(int(ca) - int(ba))
        meas["Won"].append(int(p in c["winners"]) - int(p in b["winners"]))
    w("### The first seat offered the capture: gene on minus gene off\n")
    w(f"| Measure | All {n} pairs (unoffered = 0) | 95% interval | {len(off_k)} offered pairs | 95% interval |")
    w("| --- | ---: | --- | ---: | --- |")
    s["first_offered_seat"] = {}
    for name, d in meas.items():
        m, lo, hi = boot(d, rng)
        sub = [d[i] for i in off_k]
        m2, lo2, hi2 = boot(sub, rng)
        s["first_offered_seat"][name] = {"all": [m, lo, hi], "offered": [m2, lo2, hi2]}
        w(f"| {name} | {m:+.4f} | {lo:+.4f} to {hi:+.4f} | {m2:+.3f} | {lo2:+.3f} to {hi2:+.3f} |")
    m, lo, hi = boot(end_turn, rng)
    s["end_turn_diff"] = [m, lo, hi]
    mean_off = sum(v["baseline"]["end_turn"] for v in ps.values()) / n
    mean_on = sum(v["candidate"]["end_turn"] for v in ps.values()) / n
    s["end_turn_mean"] = [mean_off, mean_on]
    w("")
    w(f"Game length: mean end turn {mean_off:.1f} off, {mean_on:.1f} on; paired difference {m:+.2f} turns ({lo:+.2f} to {hi:+.2f}).\n")

    # Pillar 8: wins per faction appearance, every seat.
    apps = defaultdict(int)
    wins = {"baseline": defaultdict(int), "candidate": defaultdict(int)}
    per_pair = {}
    diffs = []
    for k in sorted(ps):
        b = ps[k]["baseline"]
        facs = b["factions"]
        for f in facs:
            apps[f] += 1
        d = defaultdict(int)
        for arm in ("baseline", "candidate"):
            for p in ps[k][arm]["winners"]:
                wins[arm][facs[p]] += 1
                d[facs[p]] += 1 if arm == "candidate" else -1
        diffs.append(d)
    for f in apps:
        per_pair[f] = [d.get(f, 0) for d in diffs]
    w("### Wins per faction appearance (pillar 8)\n")
    w("| Faction | Games | Win share off | Win share on | Wins on minus off | 95% interval (wins per 100 pairs) |")
    w("| --- | ---: | ---: | ---: | ---: | --- |")
    s["factions"] = {}
    for f in sorted(apps):
        a = apps[f]
        wo, wn = wins["baseline"][f], wins["candidate"][f]
        d = per_pair[f]
        m, lo, hi = boot(d, rng, reps=2000)
        s["factions"][f] = {"games": a, "wins_off": wo, "wins_on": wn, "diff_per_100": [100 * m, 100 * lo, 100 * hi]}
        w(f"| {f} | {a} | {100 * wo / a:.1f}% | {100 * wn / a:.1f}% | {wn - wo:+d} | {100 * lo:+.2f} to {100 * hi:+.2f} |")
    ratios = {}
    for arm in ("baseline", "candidate"):
        shares = {f: wins[arm][f] / apps[f] for f in apps}
        best = max(shares, key=shares.get)
        worst = min(shares, key=shares.get)
        ratios[arm] = (best, shares[best], worst, shares[worst], shares[best] / shares[worst] if shares[worst] else float("inf"))
    s["pillar8"] = {arm: list(r) for arm, r in ratios.items()}
    w("")
    for arm, name in (("baseline", "off"), ("candidate", "on")):
        best, bs, worst, ws, r = ratios[arm]
        w(f"- Gene {name}: best {best} {100 * bs:.1f}%, worst {worst} {100 * ws:.1f}%, ratio {r:.2f}x.")
    w("")


def main():
    path = sys.argv[1]
    json_out = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    pairs = load(path)
    rng = random.Random(472)
    summary, out = {}, []
    for block in BLOCKS:
        ps = {k: v for k, v in pairs.items() if k[0] == block}
        if ps:
            summary[block] = {}
            analyse(ps, f"{block} seeds {min(k[1] for k in ps)} to {max(k[1] for k in ps)}", summary[block], out.append, rng)
    summary["both"] = {}
    analyse(pairs, "Both blocks", summary["both"], out.append, rng)
    print("\n".join(out))
    if json_out:
        with open(json_out, "w") as f:
            json.dump(summary, f, indent=2, sort_keys=True)
            f.write("\n")


main()
