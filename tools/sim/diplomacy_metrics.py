#!/usr/bin/env python3
"""Diplomacy system measure on simulated games (issue 2071, decision 2026-12-16).

Reads legatum-sim run reports whose games carry `telemetry.balance` (one row of every
empire's public standing and wars per 5 turns) and prints, per arm:

- dead time: turns played after the eventual winner stays at 0.8 or above on a win
  predictor fitted on the pooled games (5-fold by seed, per 30-turn bucket);
- favourite conversion: how often the first team to be the 0.5 favourite for 10 turns wins;
- second-enemy lag: turns from becoming that favourite to facing two or more enemy teams;
- war scale: what the next 30 turns cost a team that starts facing 2, or 3 or more, enemy teams;
- limits: game length, early eliminations, the spread of wins by faction.

Usage:
  diplomacy_metrics.py --arm base base_*.json --arm cand cand_*.json

With two arms the seeds they share are also compared pairwise. Needs numpy.
"""

import argparse
import collections
import json
import statistics

import numpy as np

NUM = ["vp", "cities", "population", "science", "gold", "army_strength", "techs"]


def load(paths, arm):
    games = []
    for path in paths:
        with open(path) as f:
            report = json.load(f)
        for g in report["games"]:
            rows = (g.get("telemetry") or {}).get("balance") or []
            if len(rows) < 8:
                continue
            team_of = {p["player"]: p["team"] for p in rows[0]["players"]}
            teams = sorted(set(team_of.values()))
            series = []
            for row in rows:
                d = {t: dict.fromkeys(NUM, 0.0) for t in teams}
                alive = dict.fromkeys(teams, False)
                wars = {t: set() for t in teams}
                for p in row["players"]:
                    t = p["team"]
                    if not p["alive"]:
                        continue
                    alive[t] = True
                    for k in NUM:
                        d[t][k] += max(float(p[k]), 0.0)
                    wars[t] |= {team_of[e] for e in p["wars"] if team_of[e] != t}
                series.append((row["turn"], d, alive, wars))
            games.append(
                {
                    "arm": arm,
                    "seed": str(g["seed"]),
                    "win": g.get("winner_team"),
                    "turns": g["turns"],
                    "teams": teams,
                    "T": series,
                    "factions": g.get("winner_factions") or [],
                    "elim": [e.get("turn", 0) for e in g.get("eliminations") or []],
                }
            )
    return games


def feats(d, alive, t):
    live = [x for x in d if alive[x]]
    v = []
    for k in NUM:
        tot = sum(d[x][k] for x in live) or 1.0
        best = max([d[x][k] for x in live if x != t] or [0])
        v += [d[t][k] / tot * len(live), (d[t][k] - best) / (tot / len(live))]
    return v


def fit(Z, y, l2=3.0):
    A = np.hstack([np.ones((len(Z), 1)), Z])
    w = np.zeros(A.shape[1])
    R = np.eye(A.shape[1]) * l2
    R[0, 0] = 0
    for _ in range(40):
        p = 1 / (1 + np.exp(-np.clip(A @ w, -30, 30)))
        W = p * (1 - p) + 1e-6
        w = w + np.linalg.solve(A.T @ (A * W[:, None]) + R, A.T @ (y - p) - R @ w)
    return w


def predict(games):
    """Win chance per (game, turn, team), normalised over the living teams of that turn."""
    rows, meta = [], []
    seeds = sorted({g["seed"] for g in games})
    fold_of = {s: i % 5 for i, s in enumerate(seeds)}
    for gi, g in enumerate(games):
        for turn, d, alive, _ in g["T"]:
            if turn < 10:
                continue
            for t in g["teams"]:
                if alive[t]:
                    rows.append(feats(d, alive, t))
                    meta.append((gi, turn, t))
    X = np.array(rows)
    gi = np.array([m[0] for m in meta])
    tn = np.array([m[1] for m in meta])
    y = np.array([1.0 if games[a]["win"] == c else 0.0 for a, _, c in meta])
    lab = np.array([games[a]["win"] is not None for a in gi])
    fold = np.array([fold_of[games[a]["seed"]] for a in gi])
    Z = (X - X.mean(0)) / (X.std(0) + 1e-9)
    bucket = np.minimum(tn // 30, 6)
    raw = np.zeros(len(X))
    for k in range(5):
        for b in range(7):
            train = (fold != k) & lab & (bucket == b)
            test = (fold == k) & (bucket == b)
            if test.sum() and train.sum() > 50:
                raw[test] = np.hstack([np.ones((test.sum(), 1)), Z[test]]) @ fit(Z[train], y[train])
    groups = collections.defaultdict(list)
    for i, (a, b, _) in enumerate(meta):
        groups[(a, b)].append(i)
    prob = {}
    for ii in groups.values():
        e = np.exp(raw[ii] - raw[ii].max())
        for i, p in zip(ii, e / e.sum()):
            prob[meta[i]] = float(p)
    return prob


def enemies(row, t):
    _, _, alive, wars = row
    return len([e for e in wars[t] if alive.get(e)])


def measure(games, prob, offset):
    out = collections.defaultdict(list)
    for a, g in enumerate(games, start=offset):
        T = g["T"]
        turns = [r[0] for r in T if r[0] >= 10]
        out["length"].append(g["turns"])
        out["early_elims"].append(sum(1 for t in g["elim"] if t and t < 100))
        if g["win"] is not None:
            decided = g["turns"]
            for t in reversed(turns):
                if prob.get((a, t, g["win"]), 0) >= 0.8:
                    decided = t
                else:
                    break
            out["dead"].append((g["seed"], g["turns"] - decided))
            out["decided"].append(decided)
            for f in g["factions"]:
                out["wins"].append(f)
        # The first team to be the 0.5 favourite for 10 turns (three rows in a row).
        fav = None
        for i in range(len(turns) - 2):
            for t in g["teams"]:
                if all(prob.get((a, turns[i + j], t), 0) >= 0.5 for j in range(3)):
                    fav = (turns[i], t)
                    break
            if fav:
                break
        if fav:
            turn0, t = fav
            if g["win"] is not None:
                out["fav_won"].append(g["win"] == t)
            lag = next((r[0] - turn0 for r in T if r[0] >= turn0 and r[2][t] and enemies(r, t) >= 2), None)
            out["lag"].append(lag)
            out["fav_turn"].append(turn0)
        # War scale: a team starts facing n enemy teams and still does two rows later.
        by_turn = {r[0]: r for r in T}
        for t in g["teams"]:
            prev = 0
            for i, row in enumerate(T):
                if not row[2][t]:
                    break
                n = enemies(row, t)
                later = T[i : i + 3]
                if (
                    n > prev
                    and n >= 2
                    and row[0] >= 15
                    and len(later) == 3
                    and all(enemies(x, t) >= n for x in later)
                    and row[0] + 30 in by_turn
                ):
                    after = by_turn[row[0] + 30]
                    c0 = row[1][t]["cities"]
                    c1 = after[1][t]["cities"] if after[2][t] else 0
                    if c0 > 0:
                        out[f"scale{min(n, 3)}"].append((c1 < c0, c1 / c0))
                prev = n
    return out


def med(xs):
    return statistics.median(xs) if xs else float("nan")


def report(name, m):
    dead = [d for _, d in m["dead"]]
    print(f"\n== {name}: {len(m['length'])} games, {len(dead)} with a winner ==")
    print(f"  game length         median {med(m['length']):.0f}")
    if dead:
        n = len(dead)
        print(
            f"  dead turns          median {med(dead):.0f}  mean {sum(dead) / n:.1f}  "
            f"30 or more: {100 * sum(d >= 30 for d in dead) / n:.0f}%"
        )
        print(
            f"  decided turn        median {med(m['decided']):.0f}  by T100: "
            f"{100 * sum(d <= 100 for d in m['decided']) / n:.0f}%  by T150: "
            f"{100 * sum(d <= 150 for d in m['decided']) / n:.0f}%"
        )
    if m["fav_won"]:
        print(
            f"  favourite converts  {100 * sum(m['fav_won']) / len(m['fav_won']):.0f}% "
            f"(n={len(m['fav_won'])}, favourite from median T{med(m['fav_turn']):.0f})"
        )
    if m["lag"]:
        got = [x for x in m["lag"] if x is not None]
        print(
            f"  second-enemy lag    median {med(got):.0f} turns (n={len(got)}); within 20: "
            f"{100 * sum(x <= 20 for x in got) / len(m['lag']):.0f}%; never: "
            f"{100 * (len(m['lag']) - len(got)) / len(m['lag']):.0f}%"
        )
    for n, label in ((2, "two enemy teams"), (3, "three or more")):
        e = m[f"scale{n}"]
        if e:
            print(
                f"  facing {label:16s} n={len(e):4d}  lose a city {100 * sum(x[0] for x in e) / len(e):.0f}%  "
                f"cities x{med([x[1] for x in e]):.2f} after 30 turns"
            )
    print(f"  eliminated before T100: {sum(m['early_elims']) / max(len(m['length']), 1):.2f} per game")
    wins = collections.Counter(m["wins"])
    if wins:
        top, low = wins.most_common(1)[0], wins.most_common()[-1]
        print(f"  wins by faction     most {top[0]} {top[1]}, fewest (of winners) {low[0]} {low[1]}, {len(wins)} factions won")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--arm", nargs="+", action="append", metavar=("NAME", "REPORT"), required=True)
    args = ap.parse_args()
    arms = [(a[0], load(a[1:], a[0])) for a in args.arm]
    pooled = [g for _, games in arms for g in games]
    prob = predict(pooled)
    offset, results = 0, {}
    for name, games in arms:
        results[name] = measure(games, prob, offset)
        report(name, results[name])
        offset += len(games)
    if len(arms) == 2:
        (a, _), (b, _) = arms
        da, db = dict(results[a]["dead"]), dict(results[b]["dead"])
        shared = sorted(set(da) & set(db))
        if shared:
            less = sum(db[s] < da[s] for s in shared)
            more = sum(db[s] > da[s] for s in shared)
            print(
                f"\n== paired on {len(shared)} seeds with a winner in both arms: {b} has fewer dead turns in "
                f"{less}, more in {more}, mean change {sum(db[s] - da[s] for s in shared) / len(shared):+.1f} =="
            )


if __name__ == "__main__":
    main()
