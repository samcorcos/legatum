#!/usr/bin/env python3
"""Blitz pass bars from a `legatum-sim --blitz` JSON report (docs/sim-results/blitz/README.md).

usage: blitz_bars.py report.json
"""
import json, sys, statistics as st, collections
d = json.load(open(sys.argv[1])); games = [g for g in d['games'] if not g.get('panic')]; n = len(games)
draws = 0; lead = collections.Counter(); caps = elim = war = small_win = 0; eras = []; margin = []
per = collections.defaultdict(list); fw = collections.Counter(); fs = collections.Counter(); early_end = 0
limit = max(g['turns'] for g in games); marks = sorted({max(1, limit * k // 100) for k in (33, 50, 67, 83)} | {limit - 1})
for g in games:
    rows = {b['turn']: {q['player']: q for q in b['players']} for b in g['telemetry']['balance']}
    wins = g.get('winner_players') or []
    if not wins: draws += 1
    win = wins[0] if wins else None
    if g['turns'] < limit: early_end += 1
    def leader(t):
        r = rows.get(t)
        if not r: return None
        return max(r, key=lambda k: (r[k]['vp'], r[k].get('score',0), r[k]['population']))
    for t in marks:
        if win is not None and leader(t) == win: lead[t] += 1
    cnt = lambda x: x if isinstance(x, int) else len(x)
    caps += cnt(g['city_captures']) > 0; elim += cnt(g['eliminations']) > 0
    war += any(p['wars_declared'] > 0 for p in g['players'])
    eras.append(g.get('max_era') or 0)
    last = rows[max(rows)]
    sc = sorted((q.get('score',0) for q in last.values()), reverse=True); margin.append(sc[0] / max(1, sc[1]))
    for p in g['players']:
        for k in ('cities', 'techs', 'population', 'buildings_completed', 'vp'): per[k].append(p[k])
        fs[p['faction']] += 1; fw[p['faction']] += p['id'] == win
        if p['id'] == win and p['cities'] <= 2: small_win += 1
q = lambda k: f"median {st.median(per[k])}, mean {st.mean(per[k]):.1f}"
pc = lambda x: f"{100*x/n:.1f}%"
print(f"games {n}; ended before turn {limit}: {pc(early_end)}")
print(f"draws {pc(draws)}; winner's score over second place, median {st.median(margin):.2f}")
print(f"cities {q('cities')}; technologies {q('techs')}; buildings {q('buildings_completed')}; citizens {q('population')}; vp {q('vp')}")
print(f"most advanced empire's era (0 Ancient): median {st.median(eras)}; games past Medieval {pc(sum(e > 2 for e in eras))}")
print(f"war declared {pc(war)}; city changed hands {pc(caps)}; elimination {pc(elim)}")
print("VP leader (score breaks ties) goes on to win: " + ", ".join(f"T{t} {pc(lead[t])}" for t in marks))
print(f"winner held 1 or 2 cities: {pc(small_win)}")
r = sorted(((fw[f] / fs[f], f, fs[f]) for f in fs), reverse=True)
print("faction win rate: " + ", ".join(f"{f} {100*x:.0f}%" for x, f, _ in r) + f"  (seats {min(s for *_, s in r)}-{max(s for *_, s in r)})")
print(f"best/worst {r[0][0]/max(r[-1][0],1e-9):.2f}x; without India {max(x for x,f,_ in r if f!='India')/max(min(x for x,f,_ in r if f!='India'),1e-9):.2f}x")
