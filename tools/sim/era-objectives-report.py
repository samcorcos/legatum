#!/usr/bin/env python3
"""World Age card measures from sim reports (`telemetry.vp_race`), for one or more arms.

  tools/sim/era-objectives-report.py NAME=report.json[.gz] [NAME=report.json[.gz] ...]   # markdown on stdout

The first arm is the control. Per arm: game length and outcomes; the share of empires that scored
each Age; for every Age and card kind, the games that drew it, the empires that had it open, how
many scored it, how long after the reveal, how many paid a later Age's dearer price, and the VP
it gave; the same pooled by kind and VP value; and the exposure after paying: for every card
scored, whether the payer lost a city (to a capture or a sack) or was eliminated in the next
20 turns, against the same share for the rivals alive at that turn that had not scored the card
by the end of the window. With `objective_seek` 0 no AI pays a card, so only capture cards score
and the arm shows what a game looks like with the cards ignored. Standard library only.
"""
import gzip
import json
import statistics
import sys
from collections import defaultdict

KINDS = ["Tribute", "Treatise", "Triumph", "Levy", "Emigration", "Open Gates", "Humble the mighty", "Breach"]
WINDOW = 20


def load(path):
    opener = gzip.open if path.endswith(".gz") else open
    with opener(path, "rt") as f:
        return json.load(f)


def pct(a, b):
    return f"{100 * a / b:.0f}%" if b else "-"


def pctile(xs, q):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(q * len(xs)))] if xs else 0


def med(xs):
    return f"{statistics.median(xs):.0f}" if xs else "-"


def new_card():
    # games drawn, empires with the Age open, scored, waits, paid in a later Age, VP
    return {"games": 0, "open": 0, "scored": 0, "waits": [], "later": 0, "vp": 0}


def new_exposure():
    return {"n": 0, "lost": 0, "dead": 0, "others": 0, "others_lost": 0, "others_dead": 0}


def analyse(report):
    games = report["games"]
    out = {"games": len(games)}
    lengths = [g["turns"] for g in games]
    out["length"] = (statistics.median(lengths), pctile(lengths, 0.1), pctile(lengths, 0.9)) if lengths else (0, 0, 0)
    outcomes = defaultdict(int)
    for g in games:
        outcomes[g["outcome"]] += 1
    out["outcomes"] = dict(outcomes)
    era = defaultdict(lambda: [0, 0])  # entrants, scored
    same_turn = [0, 0]  # empire-turns with 2+ Ages scored, Age scores
    scores_per_empire = []
    vp_per_empire = []
    cards = defaultdict(new_card)  # (era, kind) -> measures
    exposure = defaultdict(new_exposure)  # kind -> measures (whole windows only)
    open_treatises = 0
    for g in games:
        vr = g["telemetry"].get("vp_race") or {}
        drawn = {int(e): c for e, c in vr.get("cards", {}).items()}
        for e, c in drawn.items():
            cards[(e, c["kind"])]["games"] += 1
        for seat, eras in vr.get("eras", {}).items():
            turns = defaultdict(int)
            n_scored = 0
            for e, r in eras.items():
                e = int(e)
                era[e][0] += 1
                if e in drawn:
                    cards[(e, drawn[e]["kind"])]["open"] += 1
                if r.get("scored") is not None:
                    era[e][1] += 1
                    n_scored += 1
                    turns[r["scored"]] += 1
            for t, n in turns.items():
                same_turn[1] += n
                if n >= 2:
                    same_turn[0] += 1
            scores_per_empire.append(n_scored)
        vp_by_seat = defaultdict(int)
        for s in vr.get("card_scores", []):
            c = cards[(s["era"], s["kind"])]
            c["scored"] += 1
            c["waits"].append(s["wait"])
            c["later"] += s["paid_in"] > s["era"]
            c["vp"] += s["vp"]
            vp_by_seat[s["seat"]] += s["vp"]
            # A window the game cut short would undercount losses for payers and rivals alike;
            # only whole windows are compared.
            if s["window"] >= WINDOW:
                x = exposure[s["kind"]]
                x["n"] += 1
                x["lost"] += s["lost_city"]
                x["dead"] += s["eliminated"]
                x["others"] += s["others"]
                x["others_lost"] += s["others_lost_city"]
                x["others_dead"] += s["others_eliminated"]
        for seat in vr.get("eras", {}):
            vp_per_empire.append(vp_by_seat.get(int(seat), 0))
        open_treatises += len(vr.get("treatises_open", []))
    out.update(era=dict(era), same_turn=same_turn, cards=dict(cards), exposure=dict(exposure),
               open_treatises=open_treatises,
               mean_scores=statistics.mean(scores_per_empire) if scores_per_empire else 0,
               mean_vp=statistics.mean(vp_per_empire) if vp_per_empire else 0)
    return out


def card_row(c):
    games = c["games"]
    return [str(games), str(c["open"]), str(c["scored"]), pct(c["scored"], c["open"]), med(c["waits"]),
            f"{pctile(c['waits'], 0.1)} / {pctile(c['waits'], 0.9)}" if c["waits"] else "-",
            pct(c["later"], c["scored"]), str(c["vp"]), f"{c['vp'] / games:.2f}" if games else "-"]


CARD_HEAD = "Games drawn | Empires with it open | Scored | Share | Median turns after reveal | p10 / p90 | Paid at a later Age's price | VP | VP per game"


def pooled(cards, want):
    total = new_card()
    for key, c in cards.items():
        if want(key):
            for k in ("games", "open", "scored", "later", "vp"):
                total[k] += c[k]
            total["waits"] += c["waits"]
    return total


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    arms = []
    for a in argv:
        name, _, path = a.partition("=")
        arms.append((name, analyse(load(path))))
    print("# World Age cards\n")
    print("| Arm | Games | Median length (p10 / p90) | Outcomes | Ages scored per empire | Card VP per empire | Empire-turns with 2+ Ages scored | Treatises never finished |")
    print("|---|---:|---|---|---:|---:|---:|---:|")
    for name, a in arms:
        m, lo, hi = a["length"]
        oc = ", ".join(f"{k} {v}" for k, v in sorted(a["outcomes"].items()))
        total = a["same_turn"][1]
        print(f"| {name} | {a['games']} | {m:.0f} ({lo} / {hi}) | {oc} | {a['mean_scores']:.2f} | {a['mean_vp']:.2f} | {a['same_turn'][0]} of {total} scores | {a['open_treatises']} |")
    print("\n## Share of empires that scored each Age\n")
    eras = sorted({e for _, a in arms for e in a["era"]})
    print("| Arm | " + " | ".join(f"Age {e}" for e in eras) + " | All |")
    print("|---|" + "---:|" * (len(eras) + 1))
    for name, a in arms:
        cells = []
        te = ts = 0
        for e in eras:
            n, s = a["era"].get(e, [0, 0])
            te += n
            ts += s
            cells.append(f"{pct(s, n)} ({s}/{n})")
        print(f"| {name} | " + " | ".join(cells) + f" | {pct(ts, te)} |")
    for name, a in arms:
        print(f"\n## {name}: every Age and card\n")
        print("| Age | Card | " + CARD_HEAD + " |")
        print("|---|---|" + "---:|" * 9)
        for (e, kind) in sorted(a["cards"], key=lambda k: (k[0], KINDS.index(k[1]) if k[1] in KINDS else 99)):
            print(f"| {e} | {kind} | " + " | ".join(card_row(a["cards"][(e, kind)])) + " |")
        print(f"\n## {name}: by card and VP value\n")
        print("| Card | VP | " + CARD_HEAD + " |")
        print("|---|---:|" + "---:|" * 9)
        for kind in KINDS:
            for vp, want in ((1, lambda e: e < 6), (2, lambda e: e >= 6)):
                c = pooled(a["cards"], lambda key: key[1] == kind and want(key[0]))
                if c["games"]:
                    print(f"| {kind} | {vp} | " + " | ".join(card_row(c)) + " |")
        print(f"\n## {name}: exposure in the {WINDOW} turns after a card is scored\n")
        print("Only windows the game played out in full. Rivals: the empires alive at that turn that had not scored the same card by the end of the window.\n")
        print("| Card | Scores | Payer lost a city | Rivals lost a city | Payer eliminated | Rivals eliminated |")
        print("|---|---:|---:|---:|---:|---:|")
        total = new_exposure()
        for kind in KINDS + ["All paid cards", "All cards"]:
            if kind == "All paid cards":
                x = new_exposure()
                for k, v in a["exposure"].items():
                    if k not in ("Humble the mighty", "Breach"):
                        for f in x:
                            x[f] += v[f]
            elif kind == "All cards":
                x = total
            else:
                x = a["exposure"].get(kind)
                if not x:
                    continue
                for f in total:
                    total[f] += x[f]
            if not x["n"]:
                continue
            print(f"| {kind} | {x['n']} | {pct(x['lost'], x['n'])} | {pct(x['others_lost'], x['others'])} | "
                  f"{pct(x['dead'], x['n'])} | {pct(x['others_dead'], x['others'])} |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
