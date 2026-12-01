#!/usr/bin/env python3
"""Byzantium capital-defence paired measurement: raw rows -> compact per-game table -> results.

  analyze.py compact RAW_DIR   # raw/*.jsonl from run.sh, checked against raw.sha256 -> games.csv.gz
  analyze.py report            # games.csv.gz -> summary.json, tables.md, charts/*.png
  analyze.py tables            # summary.json -> tables.md only

Standard library only, except matplotlib for the charts (skipped if it is missing).
Every interval is a paired bootstrap over seeds: 10,000 resamples, fixed generator seed.
"""
import csv, gzip, hashlib, io, json, random, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
BLOCKS = ["primary", "heldout"]
POINTS = ["50", "100", "150", "200", "250", "end"]
FIELDS = ["alive", "vp", "total_vp", "cities", "founded", "army", "holds_capital", "guards",
          "hostile_near", "walls", "at_war"]
GAME = ["end_turn", "finished", "won", "eliminated_turn", "capital_lost_turn", "fall_turn",
        "fall_captor", "fall_cities", "refuges", "first_war_turn", "first_near_turn", "war_turns",
        "near_turns", "held_turns", "guard_sum", "near_guard_sum", "cities_lost", "cities_taken",
        "diverged_turn", "state_hash"]
HEAD = ["block", "arm", "seed", "seat", "panicked"] + GAME + [f"{f}@{p}" for p in POINTS for f in FIELDS]
BOOT, BOOT_SEED = 10_000, 482
BY_TURN = [50, 100, 150, 200, 250]


def opt(x):
    return "" if x is None else x


def compact(raw_dir):
    raw_dir = Path(raw_dir)
    out = io.StringIO()
    w = csv.writer(out, lineterminator="\n")
    w.writerow(HEAD)
    # The committed manifest is the reference and is never rewritten: a replay that does not
    # reproduce the measured rows stops here.
    want = dict(reversed(line.split("  ")) for line in
                (HERE / "raw.sha256").read_text().splitlines())
    for block in BLOCKS:
        path = raw_dir / f"{block}.jsonl"
        data = path.read_bytes()
        got = hashlib.sha256(data).hexdigest()
        if got != want[f"{block}.jsonl"]:
            sys.exit(f"{path}: sha256 {got} does not match raw.sha256; nothing written")
        for line in data.decode().splitlines():
            r = json.loads(line)
            if r.get("panicked"):
                w.writerow([block, r["arm"], r["seed"], "", 1] + [""] * (len(HEAD) - 5))
                continue
            fall = r["fall"] or {}
            # The off arm is the baseline and carries no diverged_turn; an on game that never
            # diverged carries null. Both become an empty cell.
            row = [block, r["arm"], r["seed"], r["seat"], 0, r["end_turn"], int(r["finished"]),
                   int(r["won"]), opt(r["eliminated_turn"]), opt(r["capital_lost_turn"]),
                   opt(fall.get("turn")), fall.get("captor_faction", ""), opt(fall.get("cities")),
                   len(r["refuge_turns"]), opt(r["first_war_turn"]), opt(r["first_near_turn"]),
                   r["war_turns"], r["near_turns"], r["held_turns"], r["guard_sum"],
                   r["near_guard_sum"], r["cities_lost"], r["cities_taken"],
                   opt(r.get("diverged_turn")), r["state_hash"]]
            for p in POINTS:
                s = r["end"] if p == "end" else r["checkpoints"].get(p)
                # A game that ended before the checkpoint has no standing there: empty cells.
                row += ["" if s is None else int(s[f]) for f in FIELDS]
            w.writerow(row)
    with open(HERE / "games.csv.gz", "wb") as fh:
        with gzip.GzipFile(fileobj=fh, mode="wb", mtime=0, filename="") as gz:
            gz.write(out.getvalue().encode())


def load():
    games = {}
    with gzip.open(HERE / "games.csv.gz", "rt") as fh:
        for r in csv.DictReader(fh):
            g = {}
            for k, v in r.items():
                if k in ("block", "arm", "state_hash", "fall_captor"):
                    g[k] = v
                else:
                    g[k] = None if v == "" else int(v)
            games[(r["block"], r["arm"], int(r["seed"]))] = g
    return games


def paired(pairs, f, rng):
    """Mean of f over each arm and the paired difference, over pairs where f is defined in both."""
    vals = [(f(a), f(b)) for a, b in pairs]
    vals = [(x, y) for x, y in vals if x is not None and y is not None]
    n = len(vals)
    if n == 0:
        return {"n": 0}
    d = [y - x for x, y in vals]
    boots = sorted(sum(d[rng.randrange(n)] for _ in range(n)) / n for _ in range(BOOT))
    return {"n": n, "off": sum(x for x, _ in vals) / n, "on": sum(y for _, y in vals) / n,
            "delta": sum(d) / n, "ci95": [boots[int(0.025 * BOOT)], boots[int(0.975 * BOOT) - 1]]}


def lost_by(t):
    # Counted on every pair: a game that ended before turn t without the loss counts as not lost.
    return lambda g: int(g["capital_lost_turn"] is not None and g["capital_lost_turn"] < t)


def at(field, p):
    return lambda g: g[f"{field}@{p}"]


def share(g):
    return 100.0 * g["vp@end"] / g["total_vp@end"] if g["total_vp@end"] else None


def per_turn(num, den):
    return lambda g: g[num] / g[den] if g[den] else None


METRICS = {
    "won_pct": lambda g: 100 * g["won"],
    "eliminated_pct": lambda g: 100 * int(g["eliminated_turn"] is not None),
    "capital_lost_pct": lambda g: 100 * int(g["capital_lost_turn"] is not None),
    "empire_fell_pct": lambda g: 100 * int(g["fall_turn"] is not None),
    **{f"capital_lost_before_T{t}_pct": (lambda t: lambda g: 100 * lost_by(t)(g))(t) for t in BY_TURN},
    "capital_lost_turn_both_lost": lambda g: g["capital_lost_turn"],
    "turns_holding_capital": lambda g: g["held_turns"],
    "end_turn": lambda g: g["end_turn"],
    "vp_share_end_pct": share,
    "vp_end": at("vp", "end"),
    "cities_end": at("cities", "end"),
    "cities_founded_end": at("founded", "end"),
    "army_end": at("army", "end"),
    "cities_lost": lambda g: g["cities_lost"],
    "cities_taken": lambda g: g["cities_taken"],
    "turns_at_war": lambda g: g["war_turns"],
    "turns_hostile_near_capital": lambda g: g["near_turns"],
    "guards_per_held_turn": per_turn("guard_sum", "held_turns"),
    "guards_per_threatened_turn": per_turn("near_guard_sum", "near_turns"),
    **{f"{f}@{p}": at(f, p) for p in POINTS[:-1] for f in ("cities", "army", "guards", "walls", "vp")},
}
# Shown in the README chart, in this order.
KEY = ["won_pct", "eliminated_pct", "capital_lost_pct", "capital_lost_before_T100_pct",
       "capital_lost_before_T150_pct", "capital_lost_before_T200_pct", "vp_share_end_pct"]
KEY2 = ["guards_per_held_turn", "guards_per_threatened_turn", "cities_end", "cities_founded_end",
        "cities_taken", "army_end"]


def report():
    games = load()
    rng = random.Random(BOOT_SEED)
    summary = {"bootstrap": {"resamples": BOOT, "seed": BOOT_SEED}, "blocks": {}}
    for block in BLOCKS:
        seeds = sorted({s for b, _, s in games if b == block})
        panics = [s for s in seeds if games[(block, "off", s)]["panicked"] or games[(block, "on", s)]["panicked"]]
        pairs = [(games[(block, "off", s)], games[(block, "on", s)]) for s in seeds if s not in panics]
        out = {"seeds": [seeds[0], seeds[-1]], "games_per_arm": len(seeds), "panics": panics,
               "pairs": len(pairs)}
        for i, arm in enumerate(("off", "on")):
            gs = [p[i] for p in pairs]
            captors = {}
            for g in gs:
                if g["fall_turn"] is not None:
                    captors[g["fall_captor"]] = captors.get(g["fall_captor"], 0) + 1
            out[arm] = {
                "won": sum(g["won"] for g in gs),
                "eliminated": sum(g["eliminated_turn"] is not None for g in gs),
                "capital_lost": sum(g["capital_lost_turn"] is not None for g in gs),
                "empire_fell": sum(g["fall_turn"] is not None for g in gs),
                "refuge_games": sum(g["refuges"] > 0 for g in gs),
                "finished": sum(g["finished"] for g in gs),
                "threatened_games": sum(g["near_turns"] > 0 for g in gs),
                "games_past": {p: sum(g[f"alive@{p}"] is not None for g in gs) for p in POINTS[:-1]},
                "captors": dict(sorted(captors.items())),
                # Share of all pairs that have not lost the capital before turn t.
                "kept_curve": [sum(1 - lost_by(t)(g) for g in gs) for t in range(0, 501, 10)],
            }
        div = [b["diverged_turn"] for _, b in pairs]
        out["identical_games"] = sum(d is None for d in div)
        out["diverged_before"] = {str(t): sum(d is not None and d < t for d in div) for t in BY_TURN}
        # Off outcome by on outcome, same seed.
        out["capital_lost_off_by_on"] = {
            f"{'lost' if x else 'kept'}_{'lost' if y else 'kept'}": sum(
                (a["capital_lost_turn"] is not None) == x and (b["capital_lost_turn"] is not None) == y
                for a, b in pairs) for x in (0, 1) for y in (0, 1)}
        out["metrics"] = {k: paired(pairs, f, rng) for k, f in METRICS.items()}
        # Pairs where no hostile army came near the capital in the off arm: the subgroup is fixed
        # by the baseline alone, so both arms are compared on the same seeds.
        safe = [(a, b) for a, b in pairs if a["near_turns"] == 0]
        out["safe_in_off"] = {
            "pairs": len(safe), "identical_games": sum(b["diverged_turn"] is None for _, b in safe),
            "metrics": {k: paired(safe, METRICS[k], rng) for k in
                        ("won_pct", "cities_end", "cities_founded_end", "cities_taken", "army_end",
                         "vp_share_end_pct", "guards_per_held_turn")}}
        summary["blocks"][block] = out
    (HERE / "summary.json").write_text(json.dumps(summary, indent=1, sort_keys=True) + "\n")
    tables(summary)
    charts(summary)


def cell(x):
    if x["n"] == 0:
        return "n/a | n/a | n/a | 0"
    return (f"{x['off']:.3f} | {x['on']:.3f} | {x['delta']:+.3f} "
            f"[{x['ci95'][0]:+.3f}, {x['ci95'][1]:+.3f}] | {x['n']}")


def tables(s):
    B = s["blocks"]
    L = ["<!-- Generated by analyze.py report; do not edit by hand. -->", ""]
    L += ["## Runs", "", "| Block | Seeds | Games per arm | Panics | Pairs analysed | "
          "Pairs that are the same game | Finished off / on |", "|---|---|---|---|---|---|---|"]
    for b in BLOCKS:
        x = B[b]
        L.append(f"| {b} | {x['seeds'][0]}-{x['seeds'][1]} | {x['games_per_arm']} | "
                 f"{len(x['panics'])} | {x['pairs']} | {x['identical_games']} | "
                 f"{x['off']['finished']} / {x['on']['finished']} |")
    L += ["", "## Byzantium's outcomes, counts of games (off / on)", "",
          "| Block | Won | Lost its capital | Empire collapsed (`CapitalFell`) | Eliminated | "
          "Heir took refuge | Hostile army ever near the capital |", "|---|---|---|---|---|---|---|"]
    for b in BLOCKS:
        o, n = B[b]["off"], B[b]["on"]
        L.append(f"| {b} | " + " | ".join(f"{o[k]} / {n[k]}" for k in (
            "won", "capital_lost", "empire_fell", "eliminated", "refuge_games", "threatened_games")) + " |")
    L += ["", "## Capital lost, off arm by on arm, same seed", "",
          "| Block | Kept in both | Kept off, lost on | Lost off, kept on | Lost in both |",
          "|---|---|---|---|---|"]
    for b in BLOCKS:
        c = B[b]["capital_lost_off_by_on"]
        L.append(f"| {b} | {c['kept_kept']} | {c['kept_lost']} | {c['lost_kept']} | {c['lost_lost']} |")
    L += ["", "## Pairs whose two games had already diverged before a turn", "",
          "| Block | " + " | ".join(f"T{t}" for t in BY_TURN) + " | ever |",
          "|---|" + "---|" * (len(BY_TURN) + 1)]
    for b in BLOCKS:
        x = B[b]
        L.append(f"| {b} | " + " | ".join(str(x["diverged_before"][str(t)]) for t in BY_TURN)
                 + f" | {x['pairs'] - x['identical_games']} |")
    L += ["", "## Games still running at each checkpoint (off / on)", "",
          "| Block | " + " | ".join(f"T{p}" for p in POINTS[:-1]) + " |",
          "|---|" + "---|" * (len(POINTS) - 1)]
    for b in BLOCKS:
        x = B[b]
        L.append(f"| {b} | " + " | ".join(
            f"{x['off']['games_past'][p]} / {x['on']['games_past'][p]}" for p in POINTS[:-1]) + " |")
    L += ["", "## Who took the capital when the empire collapsed (off / on)", "",
          "| Captor | " + " | ".join(BLOCKS) + " |", "|---|" + "---|" * len(BLOCKS)]
    for f in sorted({f for b in BLOCKS for a in ("off", "on") for f in B[b][a]["captors"]}):
        L.append(f"| {f} | " + " | ".join(
            f"{B[b]['off']['captors'].get(f, 0)} / {B[b]['on']['captors'].get(f, 0)}" for b in BLOCKS) + " |")
    for b in BLOCKS:
        L += ["", f"## {b}", "", "| Metric | Off | On | On minus off [95% interval] | Pairs |",
              "|---|---|---|---|---|"]
        L += [f"| {k} | {cell(v)} |" for k, v in B[b]["metrics"].items()]
    for b in BLOCKS:
        x = B[b]["safe_in_off"]
        L += ["", f"## {b}: pairs with no hostile army near the capital in the off arm "
              f"({x['pairs']} pairs, {x['identical_games']} the same game)", "",
              "| Metric | Off | On | On minus off [95% interval] | Pairs |", "|---|---|---|---|---|"]
        L += [f"| {k} | {cell(v)} |" for k, v in x["metrics"].items()]
    shown = [(b, k, v) for b in BLOCKS for k, v in B[b]["metrics"].items() if v["n"]]
    clear = [(b, k, v) for b, k, v in shown if v["ci95"][0] > 0 or v["ci95"][1] < 0]
    L += ["", "## Intervals that exclude zero", "",
          f"{len(clear)} of the {len(shown)} intervals in the two all-pairs tables exclude zero. "
          "Nothing here is corrected for the number of comparisons.", "",
          "| Block | Metric | On minus off [95% interval] | Same metric in the other seed block |",
          "|---|---|---|---|"]
    for b, k, v in clear:
        o = B["heldout" if b == "primary" else "primary"]["metrics"][k]
        L.append(f"| {b} | {k} | {v['delta']:+.3f} [{v['ci95'][0]:+.3f}, {v['ci95'][1]:+.3f}] | "
                 f"{o['delta']:+.3f} [{o['ci95'][0]:+.3f}, {o['ci95'][1]:+.3f}] |")
    (HERE / "tables.md").write_text("\n".join(L) + "\n")


COLOURS = {"primary": "#1f6f8b", "heldout": "#c8553d"}


def charts(s):
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except ImportError:
        print("matplotlib missing: charts skipped")
        return
    (HERE / "charts").mkdir(exist_ok=True)
    B = s["blocks"]
    fig, axes = plt.subplots(1, 2, figsize=(12, 4.4), sharey=True)
    for ax, b in zip(axes, BLOCKS):
        n = B[b]["pairs"]
        xs = list(range(0, 501, 10))
        ax.step(xs, [100 * v / n for v in B[b]["off"]["kept_curve"]], where="post",
                color="#555", label="off (built-in genes)")
        ax.step(xs, [100 * v / n for v in B[b]["on"]["kept_curve"]], where="post",
                color=COLOURS[b], label="on (byz_capital_existential=1)")
        ax.set_title(f"{b}: seeds {B[b]['seeds'][0]}-{B[b]['seeds'][1]} ({n} pairs)", fontsize=10)
        ax.set_xlabel("turn")
        ax.set_xlim(0, 350)
        ax.set_ylim(0, 100)
        ax.legend(fontsize=8)
    axes[0].set_ylabel("% of games: capital not lost before this turn")
    fig.suptitle("Byzantium still holding Constantinople, gene off vs on (all-Hard, six seats)")
    fig.tight_layout()
    fig.savefig(HERE / "charts" / "capital-kept.png", dpi=110)
    plt.close(fig)

    fig, axes = plt.subplots(1, 2, figsize=(13, 4.6))
    for ax, keys, unit in ((axes[0], KEY, "percentage points"), (axes[1], KEY2, "count")):
        for b, off in (("primary", 0.12), ("heldout", -0.12)):
            ms = [B[b]["metrics"][k] for k in keys]
            ys = [len(keys) - 1 - i + off for i in range(len(keys))]
            ax.errorbar([m["delta"] for m in ms], ys,
                        xerr=[[m["delta"] - m["ci95"][0] for m in ms],
                              [m["ci95"][1] - m["delta"] for m in ms]],
                        fmt="o", color=COLOURS[b], capsize=4, label=b)
        ax.axvline(0, color="#444", lw=0.8)
        ax.set_yticks(range(len(keys)))
        ax.set_yticklabels(list(reversed(keys)), fontsize=8)
        ax.set_xlabel(f"on minus off, {unit} (paired mean, 95% interval)", fontsize=8)
        ax.legend(fontsize=8)
    fig.suptitle("byz_capital_existential on vs off, Byzantium's seat (300 pairs per block)")
    fig.tight_layout()
    fig.savefig(HERE / "charts" / "paired-deltas.png", dpi=110)
    plt.close(fig)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "compact":
        compact(sys.argv[2])
    elif len(sys.argv) == 2 and sys.argv[1] == "report":
        report()
    elif len(sys.argv) == 2 and sys.argv[1] == "tables":
        tables(json.loads((HERE / "summary.json").read_text()))
    else:
        sys.exit(__doc__)
