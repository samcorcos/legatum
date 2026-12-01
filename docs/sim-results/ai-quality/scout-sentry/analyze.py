#!/usr/bin/env python3
"""Paired summary of scout_sentry rows (issue #524). Standard library only.

    python3 analyze.py primary.jsonl.gz heldout.jsonl.gz > summary.json
    python3 analyze.py primary.jsonl.gz heldout.jsonl.gz --md   # the tables in results.md

Pairs the `off` and `on` rows of each seed and reports the mean of (off - on) with a
seed-level percentile bootstrap (10,000 resamples, fixed seed). A seed where either arm has
`panicked: true` is listed and left out of every figure. Nothing here is fitted.
"""
import gzip
import json
import random
import sys

BASE, TEST = "on", "off"
RESAMPLES = 10_000
CHECKPOINTS = ["40", "80", "120", "160", "200"]


def load(path):
    arms = {}
    for line in gzip.open(path, "rt") if path.endswith(".gz") else open(path):
        row = json.loads(line)
        arms.setdefault(row["arm"], {})[row["seed"]] = row
    seeds = sorted(set(arms[BASE]) & set(arms[TEST]))
    assert len(seeds) == len(arms[BASE]) == len(arms[TEST]), "unpaired rows"
    rows = [(arms[BASE][s], arms[TEST][s]) for s in seeds]
    panicked = [a["seed"] for a, b in rows if a.get("panicked") or b.get("panicked")]
    return [(a, b) for a, b in rows if a["seed"] not in panicked], panicked


def interval(diffs, rng):
    n = len(diffs)
    means = sorted(sum(rng.choices(diffs, k=n)) / n for _ in range(RESAMPLES))
    return [means[int(0.025 * RESAMPLES)], means[int(0.975 * RESAMPLES) - 1]]


def paired(pairs, value, rng):
    """Mean per arm and paired difference over pairs where `value` exists in both arms."""
    kept = [(value(a), value(b)) for a, b in pairs]
    kept = [(a, b) for a, b in kept if a is not None and b is not None]
    if not kept:
        return {"pairs": 0}
    diffs = [b - a for a, b in kept]
    lo, hi = interval(diffs, rng)
    n = len(kept)
    return {
        "pairs": n,
        BASE: round(sum(a for a, _ in kept) / n, 4),
        TEST: round(sum(b for _, b in kept) / n, 4),
        "diff": round(sum(diffs) / n, 4),
        "ci95": [round(lo, 4), round(hi, 4)],
        "test_higher": sum(d > 0 for d in diffs),
        "test_lower": sum(d < 0 for d in diffs),
    }


def at(turn, field):
    """A checkpoint field, only while the seat is alive at that checkpoint."""

    def value(row):
        c = row["checkpoints"].get(turn)
        if c is None or not c["alive"]:
            return None
        if field == "rival_share":
            return 100.0 * c["rivals_with_known_city"] / c["rivals"] if c["rivals"] else None
        if field == "city_share":
            real = c["rival_cities_real"]
            return 100.0 * c["rival_cities_known"] / real if real else None
        return c[field]

    return value


def share(num, den):
    return lambda row: 100.0 * row[num] / row[den] if row[den] else None


def summarize(pairs, panicked):
    rng = random.Random(524)
    out = {"pairs": len(pairs), "panicked_seeds_excluded": panicked}
    metrics = {
        "scout_turns": lambda r: r["scout_turns"],
        "skip_share_pct": share("scout_skip_turns", "scout_turns"),
        "parked_share_pct": share("scout_parked_turns", "scout_turns"),
        "longest_skip_streak": lambda r: r["longest_skip_streak"],
        "scouts_owned": lambda r: r["scouts_owned"],
        "cities_lost": lambda r: r["cities_lost"],
        "cities_taken": lambda r: r["cities_taken"],
        "end_cities": lambda r: r["end_cities"],
        "eliminated_pct": lambda r: 100.0 * (r["eliminated_turn"] is not None),
        "finished_pct": lambda r: 100.0 * r["finished"],
        "win_pct": lambda r: 100.0 * r["won"],
        "vp_share_pct": share("vp", "total_vp"),
        "rivals_ever_known": lambda r: len(r["rival_first_known"]),
    }
    for name, value in metrics.items():
        out[name] = paired(pairs, value, rng)
    for turn in CHECKPOINTS:
        for field in ["explored_pct", "rival_share", "city_share", "own_cities"]:
            out[f"t{turn}_{field}"] = paired(pairs, at(turn, field), rng)
    factions = {}
    for a, b in pairs:
        factions.setdefault(a["faction"], []).append((a, b))
    out["by_faction"] = {
        f: {
            "pairs": len(ps),
            "parked_share_pct_on": round(
                sum(share("scout_parked_turns", "scout_turns")(a) or 0 for a, _ in ps) / len(ps), 2
            ),
            "t120_explored_diff": paired(ps, at("120", "explored_pct"), rng).get("diff"),
            "win_on": sum(a["won"] for a, _ in ps),
            "win_off": sum(b["won"] for _, b in ps),
        }
        for f, ps in sorted(factions.items())
    }
    return out


LABELS = [
    ("scout_turns", "Scout-turns (turns x live Scouts)"),
    ("skip_share_pct", "Scout-turns ending in a skip order (%)"),
    ("parked_share_pct", "Scout-turns in a skip streak of 10+ turns (%)"),
    ("longest_skip_streak", "Longest skip streak (turns)"),
    ("scouts_owned", "Scouts owned over the game"),
    ("rivals_ever_known", "Rivals with a city ever seen (of 5)"),
    ("cities_lost", "Cities lost"),
    ("cities_taken", "Cities taken"),
    ("end_cities", "Cities at the end"),
    ("eliminated_pct", "Eliminated (%)"),
    ("win_pct", "Won (%)"),
    ("vp_share_pct", "Share of all VP at the end (%)"),
]
FIELDS = [
    ("explored_pct", "Map explored (%)"),
    ("rival_share", "Rivals with a known city (%)"),
    ("city_share", "Rival cities known (%)"),
    ("own_cities", "Own cities"),
]


def line(label, m):
    lo, hi = m["ci95"]
    return (
        f"| {label} | {m['pairs']} | {m[BASE]:.2f} | {m[TEST]:.2f} | {m['diff']:+.2f} "
        f"| {lo:+.2f} to {hi:+.2f} | {m['test_higher']} / {m['test_lower']} |"
    )


HEAD = (
    "| {} | Pairs | Sentry on | Sentry off | Off minus on | 95% interval | Pairs higher / lower with off |\n"
    "| --- | ---: | ---: | ---: | ---: | --- | ---: |"
)


def markdown(result):
    out = []
    for name, s in result.items():
        excluded = ", ".join(map(str, s["panicked_seeds_excluded"])) or "none"
        out += [f"## {name}: {s['pairs']} pairs (excluded seeds: {excluded})", ""]
        out += ["### Whole game", "", HEAD.format("Measure")]
        out += [line(label, s[key]) for key, label in LABELS]
        out += ["", "### At fixed turns (pairs where the seat is alive in both games)", ""]
        out += [HEAD.format("Turn, measure")]
        for turn in CHECKPOINTS:
            out += [line(f"{turn}: {label}", s[f"t{turn}_{field}"]) for field, label in FIELDS]
        out += ["", "### By faction of the measured seat", ""]
        out += ["| Faction | Pairs | Parked share, sentry on (%) | Turn-120 explored, off minus on | Wins on | Wins off |"]
        out += ["| --- | ---: | ---: | ---: | ---: | ---: |"]
        for f, v in s["by_faction"].items():
            out.append(
                f"| {f} | {v['pairs']} | {v['parked_share_pct_on']:.2f} | {v['t120_explored_diff']:+.2f} "
                f"| {v['win_on']} | {v['win_off']} |"
            )
        out.append("")
    return "\n".join(out)


def main():
    args = [a for a in sys.argv[1:] if a != "--md"]
    result = {}
    for path in args:
        name = path.rsplit("/", 1)[-1].removesuffix(".gz").removesuffix(".jsonl")
        result[name] = summarize(*load(path))
    if "--md" in sys.argv:
        print(markdown(result))
    else:
        json.dump(result, sys.stdout, indent=1)
        print()


if __name__ == "__main__":
    main()
