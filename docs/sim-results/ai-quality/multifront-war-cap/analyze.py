#!/usr/bin/env python3
"""Paired on/off summary of `multifront_war_cap`; needs Python 3 and NumPy.

Usage: analyze.py [INPUT_DIR [OUTPUT_DIR]]   (both default to this directory)
Verifies the inputs against SHA256SUMS first, then writes summary.json and results.md.
The resampling unit is the paired seed, never a single war.
"""
import gzip
import hashlib
import json
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
SOURCE = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
DEST = Path(sys.argv[2]) if len(sys.argv) > 2 else HERE
MEASURED = 'e54e5e972a2c9e0bc274805db415b2d2b1c709b1'
RULES_VERSION = 75
SETS = {'public': range(7101, 7401), 'heldout': range(9101, 9401)}
ARMS = ('off', 'on')
TURN_CAP = 700
RESAMPLES, BOOT_SEED = 20000, 608

for line in (HERE / 'SHA256SUMS').read_text().splitlines():
    digest, name = line.split()
    actual = hashlib.sha256((SOURCE / name).read_bytes()).hexdigest()
    assert actual == digest, f'{name}: checksum {actual} is not the committed {digest}'


def load(name):
    with gzip.open(SOURCE / f'games-{name}.jsonl.gz', 'rt') as f:
        rows = [json.loads(line) for line in f]
    keys = [(r['arm'], r['seed']) for r in rows]
    assert len(keys) == len(set(keys)), 'duplicate arm/seed'
    assert set(keys) == {(a, s) for a in ARMS for s in SETS[name]}, 'incomplete or unexpected rows'
    by = dict(zip(keys, rows))
    for s in SETS[name]:
        a, b = by[('off', s)], by[('on', s)]
        assert (a['seat'], a['faction']) == (b['seat'], b['faction'])
        for r in (a, b):
            w = r['wars']
            assert r['mismatches'] == 0 and w['version'] == 1
            # The seat is counted on every turn it started alive, and on no other.
            assert sum(w['front_turns']) <= r['end_turn'] - 1
            assert not r['alive'] or sum(w['front_turns']) == r['end_turn'] - 1
            assert (w['max_fronts'] >= 4) == (w['front_turns'][4] > 0)
            for k in ('declared', 'declared_on', 'joined', 'joined_against', 'peaces'):
                assert all(fronts <= w['max_fronts'] for _, _, fronts in w[k])
    return by


# (key, label, lower is the direction #608 asks for: True / False / None for neither)
MEASURES = (
    ('declared', 'Wars the seat declared', None),
    ('declared_at_1_plus', '... while already on 1 or more fronts', None),
    ('declared_at_2_plus', '... while already on 2 or more fronts', True),
    ('declared_on', 'Wars declared on the seat', None),
    ('joined', "Wars the seat joined for an ally", None),
    ('joined_against', 'Teams that joined a war against the seat', None),
    ('peaces', 'Peaces between the seat and a rival', None),
    ('peaces_at_2_plus', '... while on 2 or more fronts', False),
    ('turns_alive', 'Turns the seat started alive', None),
    ('turns_at_2_plus', 'Turns started on 2 or more fronts', True),
    ('turns_at_3_plus', 'Turns started on 3 or more fronts', True),
    ('turns_at_4_plus', 'Turns started on 4 or more fronts', True),
    ('reached_3_fronts', 'Games that reached 3 or more fronts', True),
    ('reached_4_fronts', 'Games that reached 4 or more fronts', True),
    ('cities_lost', 'Cities the seat lost', True),
    ('cities_captured', 'Cities the seat captured', False),
    ('capital_lost', 'Games with the capital lost', True),
    ('eliminated', 'Games eliminated', True),
    ('cities_at_end', 'Cities at end', False),
    ('vp_share', 'VP share', False),
)


def measure(r):
    w = r['wars']
    ft = w['front_turns']
    return {
        'declared': len(w['declared']),
        'declared_at_1_plus': sum(f >= 1 for _, _, f in w['declared']),
        'declared_at_2_plus': sum(f >= 2 for _, _, f in w['declared']),
        'declared_on': len(w['declared_on']),
        'joined': len(w['joined']),
        'joined_against': len(w['joined_against']),
        'peaces': len(w['peaces']),
        'peaces_at_2_plus': sum(f >= 2 for _, _, f in w['peaces']),
        'turns_alive': sum(ft),
        'turns_at_2_plus': sum(ft[2:]),
        'turns_at_3_plus': sum(ft[3:]),
        'turns_at_4_plus': ft[4],
        'reached_3_fronts': int(w['max_fronts'] >= 3),
        'reached_4_fronts': int(w['max_fronts'] >= 4),
        'cities_lost': r['lost'],
        'cities_captured': r['captured'],
        'capital_lost': int(r['capital_lost'] is not None),
        'eliminated': int(not r['alive']),
        'cities_at_end': r['cities_end'],
        'vp_share': r['vp_share'],
    }


def interval(values, index):
    return [float(x) for x in np.quantile(values[index].mean(axis=1), [0.025, 0.975])]


def summarize(name, by, rng):
    seeds = list(SETS[name])
    n = len(seeds)
    index = rng.integers(0, n, size=(RESAMPLES, n))
    table = {a: [measure(by[(a, s)]) for s in seeds] for a in ARMS}
    metrics = {}
    for key, _, _ in MEASURES:
        off, on = (np.array([m[key] for m in table[a]], dtype=float) for a in ARMS)
        diff = on - off
        metrics[key] = {
            'off_total': float(off.sum()), 'on_total': float(on.sum()),
            'off_mean': float(off.mean()), 'on_mean': float(on.mean()),
            'on_minus_off_mean': float(diff.mean()),
            'paired_bootstrap_95': interval(diff, index),
            'pairs_on_lower': int((diff < 0).sum()), 'pairs_equal': int((diff == 0).sum()),
            'pairs_on_higher': int((diff > 0).sum()),
        }
    done = [s for s in seeds if all(by[(a, s)]['finished'] for a in ARMS)]
    wins = {a: np.array([int(by[(a, s)]['won']) for s in done]) for a in ARMS}
    diff = (wins['on'] - wins['off']).astype(float)
    win_index = rng.integers(0, len(done), size=(RESAMPLES, len(done)))
    win = {
        'estimand': 'seat win difference among pairs where both games finished',
        'finished_pairs': len(done), 'unfinished_pairs': n - len(done),
        'off_wins': int(wins['off'].sum()), 'on_wins': int(wins['on'].sum()),
        'off_only_wins': int(((wins['off'] == 1) & (wins['on'] == 0)).sum()),
        'on_only_wins': int(((wins['off'] == 0) & (wins['on'] == 1)).sum()),
        'on_minus_off_pp': float(diff.mean() * 100),
        'paired_bootstrap_95_pp': [x * 100 for x in interval(diff, win_index)],
    }
    arms = {}
    for a in ARMS:
        games = [by[(a, s)] for s in seeds]
        arms[a] = {
            'games': n, 'finished': sum(g['finished'] for g in games),
            'unfinished_seeds': [g['seed'] for g in games if not g['finished']],
            'mean_end_turn': sum(g['end_turn'] for g in games) / n,
            # Seat-turns started on 0, 1, 2, 3 and 4 or more fronts.
            'front_turns': [sum(g['wars']['front_turns'][i] for g in games) for i in range(5)],
            # Games by the most fronts the seat ever started a turn on (index 4 is 4 or more).
            'games_by_max_fronts': [sum(min(g['wars']['max_fronts'], 4) == i for g in games)
                                    for i in range(5)],
        }
    identical = sum(
        {k: v for k, v in by[('off', s)].items() if k != 'arm'}
        == {k: v for k, v in by[('on', s)].items() if k != 'arm'} for s in seeds)
    # Pairs the gene could not have touched before any turn on 2 fronts: the seat never started a
    # turn on 2 or more fronts in the off arm.
    never_two = sum(by[('off', s)]['wars']['max_fronts'] < 2 for s in seeds)
    return {'seeds': [seeds[0], seeds[-1]], 'pairs': n, 'pairs_with_identical_rows': identical,
            'pairs_off_never_on_2_fronts': never_two, 'win': win, 'arms': arms, 'metrics': metrics}


def fmt(x):
    return f'{x:.0f}' if float(x).is_integer() else f'{x:.3f}'


def row(label, m):
    lo, hi = m['paired_bootstrap_95']
    return (f"| {label} | {fmt(m['off_total'])} | {fmt(m['on_total'])} | {m['on_minus_off_mean']:+.3f} "
            f"| {lo:+.3f} to {hi:+.3f} | {m['pairs_on_lower']} / {m['pairs_equal']} / {m['pairs_on_higher']} |")


def report(summary):
    out = ['# Multi-front war cap on and off: tables',
           '',
           f'Generated by `analyze.py` from the checksummed rows. Measured commit `{MEASURED}`, '
           f'rules version {RULES_VERSION}. "off" is `multifront_war_cap=0` (shipped), "on" is `=1`, '
           'in the measured seat only.',
           'Totals are sums over 300 games per arm (VP share: sum of per-game shares). The difference is the '
           'mean per-game on minus off; the interval is a 95% percentile interval from '
           f'{RESAMPLES} paired-seed bootstrap resamples (seed {BOOT_SEED}). "Pairs" counts seeds where on is '
           'lower / equal / higher than off. A front is a rival team with a living empire at War with the '
           'seat; fronts are counted at the start of a turn, so "while already on N" excludes wars that '
           'began in the same turn.', '']
    for name, s in summary['sets'].items():
        w, m = s['win'], s['metrics']
        lo, hi = w['paired_bootstrap_95_pp']
        out += [f"## {name} seeds {s['seeds'][0]}-{s['seeds'][1]}", '',
                f"- Games: {s['pairs']} pairs; finished off {s['arms']['off']['finished']}, on {s['arms']['on']['finished']}; "
                f"mean end turn off {s['arms']['off']['mean_end_turn']:.1f}, on {s['arms']['on']['mean_end_turn']:.1f}.",
                f"- Pairs whose two rows are identical in every kept field: {s['pairs_with_identical_rows']} of {s['pairs']}.",
                f"- Pairs where the off seat never started a turn on 2 or more fronts: {s['pairs_off_never_on_2_fronts']} of {s['pairs']}.",
                f"- Seat wins among the {w['finished_pairs']} pairs where both games finished: off {w['off_wins']}, on {w['on_wins']} "
                f"(off only {w['off_only_wins']}, on only {w['on_only_wins']}); on minus off {w['on_minus_off_pp']:+.2f} points, "
                f"interval {lo:+.2f} to {hi:+.2f}.", '',
                '| Per-game measure | Off total | On total | On minus off (mean) | 95% interval | Pairs lower / equal / higher |',
                '| --- | ---: | ---: | ---: | --- | --- |']
        out += [row(label, m[key]) for key, label, _ in MEASURES]
        out += ['',
                '| Arm | Seat-turns on 0 fronts | 1 | 2 | 3 | 4 or more | Games whose most fronts was 0 | 1 | 2 | 3 | 4 or more |',
                '| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |']
        for a in ARMS:
            arm = s['arms'][a]
            out.append(f"| {a} | " + ' | '.join(str(x) for x in arm['front_turns'] + arm['games_by_max_fronts']) + ' |')
        out.append('')
    return '\n'.join(out)


rng = np.random.default_rng(BOOT_SEED)
summary = {'measured_commit': MEASURED, 'rules_version': RULES_VERSION, 'numpy_version': np.__version__,
           'bootstrap_resamples': RESAMPLES, 'bootstrap_seed': BOOT_SEED, 'turn_cap': TURN_CAP,
           'inputs_sha256': dict(reversed(l.split()) for l in (HERE / 'SHA256SUMS').read_text().splitlines()),
           'sets': {name: summarize(name, load(name), rng) for name in SETS}}
DEST.mkdir(parents=True, exist_ok=True)
(DEST / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
(DEST / 'results.md').write_text(report(summary))
print(report(summary))
