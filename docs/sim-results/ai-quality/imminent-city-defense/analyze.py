#!/usr/bin/env python3
"""Paired on/off summary of `imminent_city_defense`; needs Python 3 and NumPy.

Usage: analyze.py [INPUT_DIR [OUTPUT_DIR]]   (both default to this directory)
Verifies the inputs against SHA256SUMS first, then writes summary.json and results.md.
The resampling unit is the paired seed, never a single assault.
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
MEASURED = 'fbc333b1f5dc5af297597ad6507b9a044babdfdc'
RULES_VERSION = 72
SETS = {'public': range(7101, 7401), 'heldout': range(9101, 9401)}
ARMS = ('off', 'on')
COHORTS = ('visible_within_two', 'visible_longer', 'unseen_at_start', 'left_censored')
OUTCOMES = ('lost_to_attacker', 'other_ownership_end', 'peace', 'right_censored')
EARLY = 120  # the published `late_city_assaults` window starts here; earlier turns are "early"
RESAMPLES, BOOT_SEED = 20000, 366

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
            assert r['mismatches'] == 0
            assert r['late_city_assaults']['version'] == 1
            assert r['late_city_assaults']['from_turn'] == 1
    return by


def measure(r):
    lca = r['late_city_assaults']
    ep, bare = lca['episodes'], lca['losses_without_assault']
    lost_ep = [e for e in ep if e['outcome'] == 'lost_to_attacker']
    m = {
        'cities_lost': r['lost'],
        'cities_lost_before_120': sum(e['end'] < EARLY for e in lost_ep) + sum(t < EARLY for t, _, _ in bare),
        'lost_a_city_before_120': int(r['first_lost'] is not None and r['first_lost'] < EARLY),
        'capital_lost': int(r['capital_lost'] is not None),
        'eliminated': int(not r['alive']),
        'cities_at_end': r['cities_end'],
        'vp_share': r['vp_share'],
        'assaults': len(ep),
        'assaults_lost': len(lost_ep),
        'assaults_right_censored': sum(e['outcome'] == 'right_censored' for e in ep),
        'losses_without_assault': len(bare),
        'unaccounted_losses': r['lost'] - len(lost_ep) - len(bare),
    }
    for c in COHORTS:
        for label, keep in (('', lambda e: True), ('_before_120', lambda e: e['start'] < EARLY),
                            ('_from_120', lambda e: e['start'] >= EARLY)):
            sel = [e for e in ep if e['cohort'] == c and keep(e)]
            m[f'{c}{label}_assaults'] = len(sel)
            m[f'{c}{label}_lost'] = sum(e['outcome'] == 'lost_to_attacker' for e in sel)
    return m


def interval(values, index):
    return [float(x) for x in np.quantile(values[index].mean(axis=1), [0.025, 0.975])]


def summarize(name, by, rng):
    seeds = list(SETS[name])
    n = len(seeds)
    index = rng.integers(0, n, size=(RESAMPLES, n))
    table = {a: [measure(by[(a, s)]) for s in seeds] for a in ARMS}
    for a in ARMS:  # every lost city is exactly one assault that took it or one bare loss
        assert all(m.pop('unaccounted_losses') == 0 for m in table[a])
    metrics = {}
    for key in table['off'][0]:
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
            'cohort_outcomes': {c: {o: sum(e['cohort'] == c and e['outcome'] == o for g in games
                                           for e in g['late_city_assaults']['episodes'])
                                    for o in OUTCOMES} for c in COHORTS},
        }
    identical = sum(
        {k: v for k, v in by[('off', s)].items() if k != 'arm'}
        == {k: v for k, v in by[('on', s)].items() if k != 'arm'} for s in seeds)
    return {'seeds': [seeds[0], seeds[-1]], 'pairs': n, 'pairs_with_identical_rows': identical,
            'win': win, 'arms': arms, 'metrics': metrics}


def fmt(x):
    return f'{x:.0f}' if float(x).is_integer() else f'{x:.3f}'


def row(label, m, lower_is_better=True):
    lo, hi = m['paired_bootstrap_95']
    return (f"| {label} | {fmt(m['off_total'])} | {fmt(m['on_total'])} | {m['on_minus_off_mean']:+.3f} "
            f"| {lo:+.3f} to {hi:+.3f} | {m['pairs_on_lower']} / {m['pairs_equal']} / {m['pairs_on_higher']} |")


def report(summary):
    out = ['# Imminent city defense on and off: tables',
           '',
           f'Generated by `analyze.py` from the checksummed rows. Measured commit `{MEASURED}`, '
           f'rules version {RULES_VERSION}. "off" is `imminent_city_defense=0` (shipped), "on" is `=1`.',
           'Totals are sums over 300 games per arm (VP share: sum of per-game shares). The difference is the '
           'mean per-game on minus off; the interval is a 95% percentile interval from '
           f'{RESAMPLES} paired-seed bootstrap resamples (seed {BOOT_SEED}). "Pairs" counts seeds where on is '
           'lower / equal / higher than off.', '']
    for name, s in summary['sets'].items():
        w, m = s['win'], s['metrics']
        lo, hi = w['paired_bootstrap_95_pp']
        out += [f"## {name} seeds {s['seeds'][0]}-{s['seeds'][1]}", '',
                f"- Games: {s['pairs']} pairs; finished off {s['arms']['off']['finished']}, on {s['arms']['on']['finished']}; "
                f"mean end turn off {s['arms']['off']['mean_end_turn']:.1f}, on {s['arms']['on']['mean_end_turn']:.1f}.",
                f"- Pairs whose two rows are identical in every kept field: {s['pairs_with_identical_rows']} of {s['pairs']}.",
                f"- Seat wins among the {w['finished_pairs']} pairs where both games finished: off {w['off_wins']}, on {w['on_wins']} "
                f"(off only {w['off_only_wins']}, on only {w['on_only_wins']}); on minus off {w['on_minus_off_pp']:+.2f} points, "
                f"interval {lo:+.2f} to {hi:+.2f}.", '',
                '| Per-game measure | Off total | On total | On minus off (mean) | 95% interval | Pairs lower / equal / higher |',
                '| --- | ---: | ---: | ---: | --- | --- |',
                row('Cities lost', m['cities_lost']),
                row('Cities lost to an enemy before turn 120', m['cities_lost_before_120']),
                row('Games with a city lost before turn 120', m['lost_a_city_before_120']),
                row('Games with the capital lost', m['capital_lost']),
                row('Games eliminated', m['eliminated']),
                row('Cities at end', m['cities_at_end']),
                row('VP share', m['vp_share']),
                row('City assaults (all turns)', m['assaults']),
                row('Assaults that took the city', m['assaults_lost']),
                row('Assaults still open at the end (right-censored)', m['assaults_right_censored']),
                row('Enemy captures or razes with no assault record', m['losses_without_assault']),
                '',
                '| Warning cohort | Window | Off assaults | Off lost | On assaults | On lost | Lost, on minus off (mean) | 95% interval |',
                '| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |']
        for c in COHORTS:
            for label, text in (('_before_120', 'turns 1-119'), ('_from_120', 'turn 120 on'), ('', 'all turns')):
                a, l = m[f'{c}{label}_assaults'], m[f'{c}{label}_lost']
                lo, hi = l['paired_bootstrap_95']
                out.append(f"| `{c}` | {text} | {fmt(a['off_total'])} | {fmt(l['off_total'])} | {fmt(a['on_total'])} "
                           f"| {fmt(l['on_total'])} | {l['on_minus_off_mean']:+.3f} | {lo:+.3f} to {hi:+.3f} |")
        out.append('')
    return '\n'.join(out)


rng = np.random.default_rng(BOOT_SEED)
summary = {'measured_commit': MEASURED, 'rules_version': RULES_VERSION, 'numpy_version': np.__version__,
           'bootstrap_resamples': RESAMPLES, 'bootstrap_seed': BOOT_SEED, 'turn_cap': 700,
           'early_window_ends_before_turn': EARLY,
           'inputs_sha256': dict(reversed(l.split()) for l in (HERE / 'SHA256SUMS').read_text().splitlines()),
           'sets': {name: summarize(name, load(name), rng) for name in SETS}}
DEST.mkdir(parents=True, exist_ok=True)
(DEST / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
(DEST / 'results.md').write_text(report(summary))
print(report(summary))
