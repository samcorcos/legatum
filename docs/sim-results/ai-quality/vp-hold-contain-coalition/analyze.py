#!/usr/bin/env python3
"""Paired analysis of the vp_hold_contain_coalition measurement.

Usage: analyze.py [IN_DIR [OUT_DIR]]
Reads games-{all,seat}-{public,heldout}.jsonl.gz from IN_DIR (default: this directory), checks
them against SHA256SUMS, and writes results.md and summary.json to OUT_DIR (default: IN_DIR).
Differences are on minus off per seed, with a 95% paired-seed bootstrap interval (10,000
resamples, fixed generator seed).
"""
import gzip
import hashlib
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
IN = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
OUT = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else IN
SETS = [(scope, rng) for scope in ('all', 'seat') for rng in ('public', 'heldout')]
GAMES = 300


def load(scope, rng):
    name = f'games-{scope}-{rng}.jsonl.gz'
    want = dict(line.split()[::-1] for line in (HERE / 'SHA256SUMS').read_text().splitlines())
    data = (IN / name).read_bytes()
    assert hashlib.sha256(data).hexdigest() == want[name], f'{name}: checksum differs'
    pairs = {}
    for line in gzip.decompress(data).decode().splitlines():
        row = json.loads(line)
        assert row['scope'] == scope
        pairs.setdefault(row['seed'], {})[row['arm']] = row
    assert len(pairs) == GAMES and all(set(p) == {'off', 'on'} for p in pairs.values())
    return [pairs[s] for s in sorted(pairs)]


def first(row):
    return row['holds'][0] if row['holds'] else None


def holder_won(row):
    h = first(row)
    return h is not None and row['winner_team'] == h['team']


# name -> per-game number (None is not allowed: every measure is defined for every game).
MEASURES = {
    'Games finished': lambda r: float(r['finished']),
    'Games with a victory hold': lambda r: float(bool(r['holds'])),
    'First hold broken': lambda r: float(bool(r['holds']) and first(r)['outcome'] == 'broken'),
    'First holder wins the game': lambda r: float(holder_won(r)),
    'Holds per game': lambda r: float(len(r['holds'])),
    'Holds broken per game': lambda r: float(sum(h['outcome'] == 'broken' for h in r['holds'])),
    'Game length (turns)': lambda r: float(r['end_turn']),
    'First hold: rivals that declared or joined war on the holder':
        lambda r: float(first(r)['new_enemies']) if r['holds'] else 0.0,
    'First hold: rivals ever at War with the holder':
        lambda r: float(first(r)['enemies_ever']) if r['holds'] else 0.0,
    'First hold: new alliances between rivals':
        lambda r: float(first(r)['rival_alliances_new']) if r['holds'] else 0.0,
    'First hold: holder cities captured':
        lambda r: float(first(r)['cities_lost']) if r['holds'] else 0.0,
    'Seat wins': lambda r: float(r['seat_won']),
    'Seat VP share': lambda r: r['seat_vp_share'],
}
TOTALS = {'Game length (turns)', 'Seat VP share'}  # shown as means, the rest as sums


def interval(diff, rng):
    idx = rng.integers(0, len(diff), size=(10_000, len(diff)))
    lo, hi = np.percentile(diff[idx].mean(axis=1), [2.5, 97.5])
    return float(diff.mean()), float(lo), float(hi)


summary, lines = {}, ['# vp_hold_contain_coalition: paired results', '']
for scope, rng_name in SETS:
    pairs = load(scope, rng_name)
    gen = np.random.default_rng(607)
    same_start = sum(p['off']['first_hold_hash'] == p['on']['first_hold_hash'] for p in pairs)
    identical = sum(
        {k: v for k, v in p['off'].items() if k != 'arm'} == {k: v for k, v in p['on'].items() if k != 'arm'}
        for p in pairs)
    winner_changed = sum(p['off']['winner_team'] != p['on']['winner_team'] for p in pairs)
    block = {'pairs': len(pairs), 'same_first_hold_state': same_start, 'identical_pairs': identical,
             'winner_changed': winner_changed, 'measures': {}}
    lines += [f'## Scope `{scope}`, {rng_name} seeds ({pairs[0]["off"]["seed"]}-{pairs[-1]["off"]["seed"]})', '',
              f'- Pairs: {len(pairs)}. Same state when the first hold started: {same_start}. '
              f'Identical rows in both arms: {identical}. Different winner: {winner_changed}.', '',
              '| Measure | Off | On | On minus off per game (95% interval) |', '| --- | ---: | ---: | --- |']
    for name, f in MEASURES.items():
        off = np.array([f(p['off']) for p in pairs])
        on = np.array([f(p['on']) for p in pairs])
        mean, lo, hi = interval(on - off, gen)
        block['measures'][name] = {'off': float(off.sum()), 'on': float(on.sum()), 'diff': mean, 'lo': lo, 'hi': hi}
        if name in TOTALS:
            shown = f'{off.mean():.3f} | {on.mean():.3f}'
        else:
            shown = f'{off.sum():.0f} | {on.sum():.0f}'
        lines.append(f'| {name} | {shown} | {mean:+.3f} ({lo:+.3f} to {hi:+.3f}) |')
    # Outcome of the first hold, off arm against on arm (same hold in both arms).
    table = {}
    for p in pairs:
        if p['off']['holds'] and p['on']['holds']:
            key = f"{first(p['off'])['outcome']}->{first(p['on'])['outcome']}"
            table[key] = table.get(key, 0) + 1
    block['first_hold_outcome_off_to_on'] = dict(sorted(table.items()))
    lines += ['', 'First hold outcome, off -> on: ' + ', '.join(f'{k} {v}' for k, v in sorted(table.items())) + '.', '']
    summary[f'{scope}-{rng_name}'] = block

(OUT / 'results.md').write_text('\n'.join(lines))
(OUT / 'summary.json').write_text(json.dumps(summary, indent=1, sort_keys=True) + '\n')
print('\n'.join(lines))
