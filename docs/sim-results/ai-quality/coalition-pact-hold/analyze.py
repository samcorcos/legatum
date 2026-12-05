#!/usr/bin/env python3
"""Paired on/off tables from the committed per-game rows.

Usage: analyze.py [IN_DIR [OUT_DIR]]   (both default to this directory)
Writes results.md and summary.json. Differences are on minus off per seed, with a 95% paired-seed
bootstrap interval (10,000 resamples, fixed seed).
"""
import gzip
import json
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
IN = sys.argv[1] if len(sys.argv) > 1 else HERE
OUT = sys.argv[2] if len(sys.argv) > 2 else IN
SETS = [('public', 77000), ('heldout', 91000)]


def load(name):
    pairs = {}
    with gzip.open(os.path.join(IN, f'games-{name}.jsonl.gz'), 'rt') as f:
        for line in f:
            r = json.loads(line)
            pairs.setdefault(r['seed'], {})[r['arm']] = r
    return [pairs[s] for s in sorted(pairs)]


def count(r, result):
    return sum(1 for h in r['holds'] if h[3] == result)


MEASURES = [
    ('Holds started', lambda r: len(r['holds'])),
    ('Holds broken', lambda r: count(r, 'broken')),
    ('Holds completed', lambda r: count(r, 'completed')),
    ('First hold broken', lambda r: int(bool(r['holds']) and r['holds'][0][3] == 'broken')),
    ('Game length (turns)', lambda r: r['turns']),
    ('War starts', lambda r: r['war_starts']),
    ('City captures', lambda r: r['city_captures']),
    ('Empires eliminated', lambda r: r['eliminations']),
]


def interval(diffs):
    rng = random.Random(901)
    n = len(diffs)
    means = sorted(sum(rng.choices(diffs, k=n)) / n for _ in range(10000))
    return means[249], means[9749]


summary = {}
lines = ['# Pact members at War strike a holding target: paired results', '']
for name, first in SETS:
    pairs = load(name)
    n = len(pairs)
    diverged = sum(
        1 for p in pairs
        if any(p['on'][k] != p['off'][k] for k in ('turns', 'winner_team', 'city_captures', 'war_starts', 'holds'))
    )
    winner = sum(1 for p in pairs if p['on']['winner_team'] != p['off']['winner_team'])
    s = {'games': n, 'first_seed': first, 'pairs_that_differ': diverged, 'different_winner': winner, 'measures': {}}
    lines += [f'## {name} seeds ({first} to {first + n - 1}, {n} pairs)', '',
              f'{diverged} of {n} pairs differ in length, winner, captures, wars or holds; {winner} have a different winner.', '',
              '| Measure | Off | On | On minus off per game (95% interval) |', '| --- | ---: | ---: | --- |']
    for label, f in MEASURES:
        off = [f(p['off']) for p in pairs]
        on = [f(p['on']) for p in pairs]
        lo, hi = interval([a - b for a, b in zip(on, off)])
        d = (sum(on) - sum(off)) / n
        s['measures'][label] = {'off': sum(off), 'on': sum(on), 'diff_per_game': round(d, 4), 'ci95': [round(lo, 4), round(hi, 4)]}
        lines.append(f'| {label} | {sum(off)} | {sum(on)} | {d:+.3f} ({lo:+.3f} to {hi:+.3f}) |')
    for arm in ('off', 'on'):
        started = sum(len(p[arm]['holds']) for p in pairs)
        broken = sum(count(p[arm], 'broken') for p in pairs)
        s[f'break_rate_{arm}'] = round(broken / started, 4)
    lines += ['', f"Hold break rate: off {s['break_rate_off']:.1%}, on {s['break_rate_on']:.1%} of holds started.", '']
    summary[name] = s

open(os.path.join(OUT, 'results.md'), 'w').write('\n'.join(lines))
json.dump(summary, open(os.path.join(OUT, 'summary.json'), 'w'), indent=1, sort_keys=True)
open(os.path.join(OUT, 'summary.json'), 'a').write('\n')
print('\n'.join(lines))
