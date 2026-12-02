#!/usr/bin/env python3
"""Leader-counter-research paired measurement: raw rows -> compact per-game table -> results.

  analyze.py compact RAW_DIR   # raw/*.jsonl from run.sh, checked against raw.sha256 -> games.csv.gz
  analyze.py report            # games.csv.gz -> summary.json, tables.md, charts/*.png
  analyze.py tables            # summary.json -> tables.md only

Standard library only, except matplotlib for the charts (skipped if it is missing).
Every interval is a paired bootstrap over seeds: 10,000 resamples, fixed generator seed.
"""
import csv, gzip, hashlib, io, json, random, statistics, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
BLOCKS = ["seat-primary", "seat-heldout", "all-primary", "all-heldout"]
POINTS = ["50", "100", "150", "175", "end"]
FIELDS = ["alive", "vp", "era", "science", "techs", "cities", "libraries", "universities", "labs"]
HEAD = ["block", "arm", "seed", "seat", "panicked", "end_turn", "finished", "won",
        "eliminated_turn", "state_hash"] + [f"{f}@{p}" for p in POINTS for f in FIELDS]
BOOT, BOOT_SEED = 10_000, 367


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
            row = [block, r["arm"], r["seed"], r["seat"], 0, r["end_turn"], int(r["finished"]),
                   int(r["won"]), "" if r["eliminated_turn"] is None else r["eliminated_turn"],
                   r["state_hash"]]
            for p in POINTS:
                seats = r["end"] if p == "end" else r["checkpoints"].get(p)
                for f in FIELDS:
                    # A game that ended before the checkpoint has no standing there: empty cell.
                    row.append("" if seats is None else "|".join(str(int(s[f])) for s in seats))
            w.writerow(row)
    with open(HERE / "games.csv.gz", "wb") as fh:
        with gzip.GzipFile(fileobj=fh, mode="wb", mtime=0, filename="") as gz:
            gz.write(out.getvalue().encode())


def load():
    games = {}
    with gzip.open(HERE / "games.csv.gz", "rt") as fh:
        for r in csv.DictReader(fh):
            for k in list(r):
                if "@" in k:
                    r[k] = [int(x) for x in r[k].split("|")] if r[k] else None
            games[(r["block"], r["arm"], int(r["seed"]))] = r
    return games


def boot(deltas, rng):
    n = len(deltas)
    means = sorted(sum(deltas[rng.randrange(n)] for _ in range(n)) / n for _ in range(BOOT))
    return [means[int(0.025 * BOOT)], means[int(0.975 * BOOT) - 1]]


def paired(pairs, metric, rng):
    """Mean off, mean on and mean paired difference over pairs where both arms have a value."""
    vals = [(metric(a), metric(b)) for a, b in pairs]
    vals = [(a, b) for a, b in vals if a is not None and b is not None]
    if not vals:
        return {"n": 0}
    d = [b - a for a, b in vals]
    return {"n": len(vals), "off": statistics.fmean(a for a, _ in vals),
            "on": statistics.fmean(b for _, b in vals), "delta": statistics.fmean(d),
            "ci95": boot(d, rng), "up": sum(x > 0 for x in d), "down": sum(x < 0 for x in d)}


def trailing(g, p):
    """Seats alive at point p whose VP is below the highest VP among living seats."""
    if g[f"alive@{p}"] is None:
        return None
    alive = [i for i, a in enumerate(g[f"alive@{p}"]) if a]
    top = max(g[f"vp@{p}"][i] for i in alive)
    return [i for i in alive if g[f"vp@{p}"][i] < top]


def mean_trailing(field, p):
    def f(g):
        t = trailing(g, p)
        return statistics.fmean(g[f"{field}@{p}"][i] for i in t) if t else None
    return f


def era_gap(p):
    def f(g):
        t = trailing(g, p)
        if not t:
            return None
        top = max(e for e, a in zip(g[f"era@{p}"], g[f"alive@{p}"]) if a)
        return statistics.fmean(top - g[f"era@{p}"][i] for i in t)
    return f


def vp_spread(p):
    def f(g):
        if g[f"alive@{p}"] is None:
            return None
        vp = [v for v, a in zip(g[f"vp@{p}"], g[f"alive@{p}"]) if a]
        return max(vp) - min(vp)
    return f


def top2_gap(p):
    def f(g):
        if g[f"alive@{p}"] is None:
            return None
        vp = sorted((v for v, a in zip(g[f"vp@{p}"], g[f"alive@{p}"]) if a), reverse=True)
        return vp[0] - vp[1] if len(vp) > 1 else None
    return f


def seat_value(field, p):
    def f(g):
        s = int(g["seat"])
        if g[f"alive@{p}"] is None or not g[f"alive@{p}"][s]:
            return None
        return g[f"{field}@{p}"][s]
    return f


def vp_share(g):
    total = sum(g["vp@end"])
    return g["vp@end"][int(g["seat"])] / total if total else 0.0


def report():
    games = load()
    rng = random.Random(BOOT_SEED)
    summary = {"bootstrap": {"resamples": BOOT, "seed": BOOT_SEED}, "blocks": {}}
    for block in BLOCKS:
        seeds = sorted({s for b, _, s in games if b == block})
        rows = [(games[(block, "off", s)], games[(block, "on", s)]) for s in seeds]
        panics = [[int(a["seed"]), arm] for a, b in rows for arm, g in (("off", a), ("on", b))
                  if g["panicked"] == "1"]
        pairs = [(a, b) for a, b in rows if a["panicked"] == "0" and b["panicked"] == "0"]
        out = {"seeds": [seeds[0], seeds[-1]], "games_per_arm": len(seeds), "panics": panics,
               "pairs": len(pairs),
               "identical_end_state": sum(a["state_hash"] == b["state_hash"] for a, b in pairs),
               "first_difference": {}}
        # First recorded point at which the two arms' standings differ: how early the gene bites.
        for a, b in pairs:
            first = next((p for p in POINTS
                          if any(a[f"{f}@{p}"] != b[f"{f}@{p}"] for f in FIELDS)), "none")
            out["first_difference"][first] = out["first_difference"].get(first, 0) + 1
        for arm, idx in (("off", 0), ("on", 1)):
            gs = [p[idx] for p in pairs]
            out[arm] = {
                "seat_wins": sum(int(g["won"]) for g in gs),
                "finished": sum(int(g["finished"]) for g in gs),
                "seat_eliminated": sum(g["eliminated_turn"] != "" for g in gs),
                "seats_dead_at_end": sum(g["alive@end"].count(0) for g in gs),
                "games_past": {p: sum(g[f"alive@{p}"] is not None for g in gs) for p in POINTS[:-1]},
            }
        m = {"seat_win": paired(pairs, lambda g: int(g["won"]), rng),
             "seat_vp_share": paired(pairs, vp_share, rng),
             "end_turn": paired(pairs, lambda g: int(g["end_turn"]), rng)}
        for p in POINTS[1:]:
            m[f"trailing_science@{p}"] = paired(pairs, mean_trailing("science", p), rng)
            m[f"trailing_techs@{p}"] = paired(pairs, mean_trailing("techs", p), rng)
            m[f"trailing_era_gap@{p}"] = paired(pairs, era_gap(p), rng)
            m[f"trailing_libraries@{p}"] = paired(pairs, mean_trailing("libraries", p), rng)
            m[f"trailing_universities@{p}"] = paired(pairs, mean_trailing("universities", p), rng)
            m[f"vp_spread@{p}"] = paired(pairs, vp_spread(p), rng)
            m[f"top2_gap@{p}"] = paired(pairs, top2_gap(p), rng)
            m[f"seat_science@{p}"] = paired(pairs, seat_value("science", p), rng)
            m[f"seat_techs@{p}"] = paired(pairs, seat_value("techs", p), rng)
            m[f"seat_libraries@{p}"] = paired(pairs, seat_value("libraries", p), rng)
            m[f"seat_universities@{p}"] = paired(pairs, seat_value("universities", p), rng)
        out["metrics"] = m
        summary["blocks"][block] = out
    # The off arm does not depend on --all-seats, so both modes must replay it exactly.
    summary["off_arm_replays"] = {}
    for name in ("primary", "heldout"):
        seeds = sorted({s for b, _, s in games if b == f"seat-{name}"})
        same = sum(games[(f"seat-{name}", "off", s)]["state_hash"]
                   == games[(f"all-{name}", "off", s)]["state_hash"] for s in seeds)
        summary["off_arm_replays"][name] = [same, len(seeds)]
    (HERE / "summary.json").write_text(json.dumps(summary, indent=1, sort_keys=True) + "\n")
    tables(summary)
    charts(summary)


def cell(x):
    if x["n"] == 0:
        return "n/a | n/a | n/a | 0"
    return (f"{x['off']:.3f} | {x['on']:.3f} | {x['delta']:+.3f} "
            f"[{x['ci95'][0]:+.3f}, {x['ci95'][1]:+.3f}] | {x['n']}")


def tables(s):
    L = ["<!-- Generated by analyze.py report; do not edit by hand. -->", ""]
    L += ["## Runs", "", "| Block | Seeds | Games per arm | Panics | Pairs analysed | "
          "Pairs ending in the same state | Seat wins off | Seat wins on | "
          "Seat eliminated off | Seat eliminated on | Finished off | Finished on |",
          "|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for b in BLOCKS:
        x = s["blocks"][b]
        L.append(f"| {b} | {x['seeds'][0]}-{x['seeds'][1]} | {x['games_per_arm']} | "
                 f"{len(x['panics'])} | {x['pairs']} | {x['identical_end_state']} | "
                 f"{x['off']['seat_wins']} | {x['on']['seat_wins']} | "
                 f"{x['off']['seat_eliminated']} | {x['on']['seat_eliminated']} | "
                 f"{x['off']['finished']} | {x['on']['finished']} |")
    L += ["", "## First recorded point where the two arms' standings differ", "",
          "| Block | " + " | ".join(POINTS) + " | never |", "|---|" + "---|" * (len(POINTS) + 1)]
    for b in BLOCKS:
        fd = s["blocks"][b]["first_difference"]
        L.append(f"| {b} | " + " | ".join(str(fd.get(p, 0)) for p in POINTS + ["none"]) + " |")
    L += ["", "## Games still running at each checkpoint (off / on)", "",
          "| Block | " + " | ".join(f"T{p}" for p in POINTS[:-1]) + " |",
          "|---|" + "---|" * (len(POINTS) - 1)]
    for b in BLOCKS:
        x = s["blocks"][b]
        L.append(f"| {b} | " + " | ".join(
            f"{x['off']['games_past'][p]} / {x['on']['games_past'][p]}" for p in POINTS[:-1]) + " |")
    for b in BLOCKS:
        L += ["", f"## {b}", "", "| Metric | Off | On | On minus off [95% interval] | Pairs |",
              "|---|---|---|---|---|"]
        for k, v in s["blocks"][b]["metrics"].items():
            if b.startswith("all") and k.startswith("seat_") and "@" in k:
                continue
            L.append(f"| {k} | {cell(v)} |")
    shown = [(b, k, v) for b in BLOCKS for k, v in s["blocks"][b]["metrics"].items()
             if v["n"] and not (b.startswith("all") and k.startswith("seat_") and "@" in k)]
    clear = [(b, k, v) for b, k, v in shown if v["ci95"][0] > 0 or v["ci95"][1] < 0]
    L += ["", "## Intervals that exclude zero", "",
          f"{len(clear)} of the {len(shown)} intervals above exclude zero. Nothing here is "
          "corrected for the number of comparisons.", "",
          "| Block | Metric | On minus off [95% interval] | Same metric in the other seed block |",
          "|---|---|---|---|"]
    for b, k, v in clear:
        mode, name = b.split("-")
        o = s["blocks"][f"{mode}-{'heldout' if name == 'primary' else 'primary'}"]["metrics"][k]
        L.append(f"| {b} | {k} | {v['delta']:+.3f} [{v['ci95'][0]:+.3f}, {v['ci95'][1]:+.3f}] | "
                 f"{o['delta']:+.3f} [{o['ci95'][0]:+.3f}, {o['ci95'][1]:+.3f}] |")
    (HERE / "tables.md").write_text("\n".join(L) + "\n")


def charts(s):
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except ImportError:
        print("matplotlib missing: charts skipped")
        return
    (HERE / "charts").mkdir(exist_ok=True)
    panels = [("trailing_science", "Trailing seats' Science per turn"),
              ("trailing_techs", "Technologies per trailing seat"),
              ("vp_spread", "VP spread among living seats"),
              ("top2_gap", "VP gap between first and second")]
    for mode, title in (("all", "every seat runs the gene"), ("seat", "one measured seat runs the gene")):
        fig, axes = plt.subplots(1, 4, figsize=(17, 4.2))
        for ax, (key, label) in zip(axes, panels):
            for name, colour, off in (("primary", "#1f6f8b", -0.06), ("heldout", "#c8553d", 0.06)):
                m = s["blocks"][f"{mode}-{name}"]["metrics"]
                xs = [i + off for i in range(len(POINTS) - 1)]
                ds = [m[f"{key}@{p}"] for p in POINTS[1:]]
                ax.errorbar(xs, [d["delta"] for d in ds],
                            yerr=[[d["delta"] - d["ci95"][0] for d in ds],
                                  [d["ci95"][1] - d["delta"] for d in ds]],
                            fmt="o", color=colour, capsize=4, label=name)
            ax.axhline(0, color="#444", lw=0.8)
            ax.set_xticks(range(len(POINTS) - 1))
            ax.set_xticklabels([f"T{p}" if p != "end" else "end" for p in POINTS[1:]])
            ax.set_title(label, fontsize=10)
            ax.set_ylabel("on minus off (paired mean, 95% interval)", fontsize=8)
        axes[0].legend(fontsize=8)
        fig.suptitle(f"leader_counter_research on vs off, {title} (300 pairs per block)")
        fig.tight_layout()
        fig.savefig(HERE / "charts" / f"{mode}-deltas.png", dpi=110)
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
