#!/usr/bin/env python3
"""Paired on/off summary of `science_containment`; needs Python 3 and NumPy.

Usage: analyze.py [INPUT_DIR [OUTPUT_DIR]]   (both default to this directory)
Verifies the inputs against SHA256SUMS first, then writes summary.json and results.md.
The resampling unit is the paired seed, never a single war or city.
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
MEASURED = 'a05984842c9b6e9d3d4d99c327d8d0fb8e52caf9'
RULES_VERSION = 77
SETS = {'public': range(7701, 8001), 'heldout': range(9701, 10001)}
ARMS = ('off', 'on')
PLAYERS = 6
MARK = 100  # the turn the Athens cases and the "early" window are read at
WIDE_CITIES = 5  # Athens counts as wide with at least this many cities at the start of turn MARK
RESAMPLES, BOOT_SEED = 20000, 599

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
        assert (a['seat'], a['athens_seat'], a['factions']) == (b['seat'], b['athens_seat'], b['factions'])
        for r in (a, b):
            assert r['seat'] == s % PLAYERS and r['seat'] != r['athens_seat']
            assert r['factions'][r['athens_seat']] == 'Athens' and r['factions'].count('Athens') == 1
            assert str(MARK) in r['science_at'], f'seed {s}: ended before turn {MARK}'
            # A living seat starts every played turn on some number of fronts.
            assert sum(r['front_turns']) <= r['end_turn'] - 1
            assert (sum(r['front_turns']) == r['end_turn'] - 1) or not r['alive']
            assert r['athens_war_turns'] <= sum(r['front_turns'][1:])
            assert all(w[1] in ('declared', 'declared_on', 'joined', 'joined_against', 'peace') for w in r['wars'])
    return by


def measure(r):
    athens = r['athens_seat']
    declared = [w for w in r['wars'] if w[1] == 'declared']
    rivals = [i for i in range(PLAYERS) if i != r['seat']]
    sci = r['science_at'][str(MARK)]
    return {
        'wars_declared': len(declared),
        'wars_declared_before_mark': sum(w[0] < MARK for w in declared),
        'wars_declared_on_athens': sum(w[2] == athens for w in declared),
        'wars_declared_on_athens_before_mark': sum(w[2] == athens and w[0] < MARK for w in declared),
        'declared_war_on_athens': int(any(w[2] == athens for w in declared)),
        'wars_declared_while_at_war': sum(w[3] >= 1 for w in declared),
        'wars_declared_on_athens_while_at_war': sum(w[2] == athens and w[3] >= 1 for w in declared),
        'wars_declared_on_seat': sum(w[1] == 'declared_on' for w in r['wars']),
        'wars_joined_by_alliance': sum(w[1] == 'joined' for w in r['wars']),
        'turns_at_war_with_athens': r['athens_war_turns'],
        'turns_on_two_or_more_fronts': r['front_turns'][2] + r['front_turns'][3],
        'turns_at_war': sum(r['front_turns'][1:]),
        'cities_founded': len(r['founded']),
        'cities_founded_before_mark': sum(t < MARK for t in r['founded']),
        'cities_captured_by_seat': len(r['captured']),
        'cities_captured_from_athens': sum(owner == athens for _, owner in r['captured']),
        'captures_of_seat_cities': len(r['lost']),
        'eliminated': int(not r['alive']),
        'cities_at_end': r['cities_end'],
        'vp_share': r['vp_share'],
        'seat_science_at_mark': sci[r['seat']],
        'athens_science_at_mark': sci[athens],
        'athens_cities_at_mark': r['cities_at'][str(MARK)][athens],
        'athens_minus_best_other_rival_science_at_mark': sci[athens] - max(sci[i] for i in rivals if i != athens),
        'athens_eliminated': int(not r['athens_alive']),
        'athens_cities_at_end': r['athens_cities_end'],
        'athens_won': int(r['finished'] and athens in r['winners']),
    }


def cases(off):
    """Which cases a seed is in, read from the off-arm game only so both arms share the grouping."""
    athens, seat = off['athens_seat'], off['seat']
    sci, cities = off['science_at'][str(MARK)], off['cities_at'][str(MARK)]
    rivals = [i for i in range(PLAYERS) if i != seat]
    leads = sci[athens] > 0 and sci[athens] == max(sci[i] for i in rivals) and sci[athens] > sci[seat]
    wide = cities[athens] >= WIDE_CITIES
    sparta = off['factions'].index('Sparta') if 'Sparta' in off['factions'] else None
    sparta_rival = sparta is not None and sparta != seat
    return {
        'all': True,
        'athens_wide': wide,
        'athens_science_leader': leads,
        'athens_wide_not_science_leader': wide and not leads,
        'athens_science_leader_not_wide': leads and not wide,
        'athens_neither': not wide and not leads,
        'sparta_rival': sparta_rival,
        'sparta_declared_on_seat_before_mark': sparta_rival and any(
            w[1] == 'declared_on' and w[2] == sparta and w[0] < MARK for w in off['wars']),
        'no_sparta_rival': not sparta_rival,
    }


def interval(values, index):
    return [float(x) for x in np.quantile(values[index].mean(axis=1), [0.025, 0.975])]


def paired(off, on, rng):
    diff = on - off
    index = rng.integers(0, len(diff), size=(RESAMPLES, len(diff)))
    return {
        'off_total': float(off.sum()), 'on_total': float(on.sum()),
        'off_mean': float(off.mean()), 'on_mean': float(on.mean()),
        'on_minus_off_mean': float(diff.mean()),
        'paired_bootstrap_95': interval(diff, index),
        'pairs_on_lower': int((diff < 0).sum()), 'pairs_equal': int((diff == 0).sum()),
        'pairs_on_higher': int((diff > 0).sum()),
    }


def win_block(by, seeds, rng):
    done = [s for s in seeds if all(by[(a, s)]['finished'] for a in ARMS)]
    wins = {a: np.array([int(by[(a, s)]['won']) for s in done], dtype=float) for a in ARMS}
    out = {'pairs': len(seeds), 'finished_pairs': len(done),
           'off_wins': int(wins['off'].sum()), 'on_wins': int(wins['on'].sum()),
           'off_only_wins': int(((wins['off'] == 1) & (wins['on'] == 0)).sum()),
           'on_only_wins': int(((wins['off'] == 0) & (wins['on'] == 1)).sum())}
    if done:
        p = paired(wins['off'], wins['on'], rng)
        out['on_minus_off_pp'] = p['on_minus_off_mean'] * 100
        out['paired_bootstrap_95_pp'] = [x * 100 for x in p['paired_bootstrap_95']]
    return out


CASE_METRICS = ('wars_declared', 'wars_declared_on_athens', 'wars_declared_while_at_war',
                'turns_on_two_or_more_fronts', 'cities_founded', 'captures_of_seat_cities', 'vp_share')


def summarize(name, by, rng):
    seeds = list(SETS[name])
    table = {a: {s: measure(by[(a, s)]) for s in seeds} for a in ARMS}
    member = {s: cases(by[('off', s)]) for s in seeds}
    out_cases = {}
    for case in member[seeds[0]]:
        sel = [s for s in seeds if member[s][case]]
        block = {'pairs': len(sel), 'win': win_block(by, sel, rng), 'metrics': {}}
        for key in (table['off'][seeds[0]] if case == 'all' else CASE_METRICS):
            if sel:
                off, on = (np.array([table[a][s][key] for s in sel], dtype=float) for a in ARMS)
                block['metrics'][key] = paired(off, on, rng)
        out_cases[case] = block
    arms = {}
    for a in ARMS:
        games = [by[(a, s)] for s in seeds]
        arms[a] = {'games': len(games), 'finished': sum(g['finished'] for g in games),
                   'unfinished_seeds': [g['seed'] for g in games if not g['finished']],
                   'mean_end_turn': sum(g['end_turn'] for g in games) / len(games)}
    same = lambda s, keys: all(by[('off', s)][k] == by[('on', s)][k] for k in keys)
    fields = [k for k in by[('off', seeds[0])] if k != 'arm']
    early = lambda r: [w for w in r['wars'] if w[0] < MARK]
    return {'seeds': [seeds[0], seeds[-1]], 'pairs': len(seeds),
            'pairs_with_identical_rows': sum(same(s, fields) for s in seeds),
            'pairs_identical_before_mark': sum(
                early(by[('off', s)]) == early(by[('on', s)])
                and by[('off', s)]['science_at'][str(MARK)] == by[('on', s)]['science_at'][str(MARK)]
                and by[('off', s)]['cities_at'][str(MARK)] == by[('on', s)]['cities_at'][str(MARK)]
                for s in seeds),
            'arms': arms, 'cases': out_cases}


def fmt(x):
    return f'{x:.0f}' if float(x).is_integer() else f'{x:.3f}'


LABELS = {
    'wars_declared': 'Wars the seat declared',
    'wars_declared_before_mark': f'Wars the seat declared before turn {MARK}',
    'wars_declared_on_athens': 'Wars the seat declared on Athens',
    'wars_declared_on_athens_before_mark': f'Wars the seat declared on Athens before turn {MARK}',
    'declared_war_on_athens': 'Games where the seat declared war on Athens',
    'wars_declared_while_at_war': 'Wars the seat declared while already at war',
    'wars_declared_on_athens_while_at_war': 'Wars the seat declared on Athens while already at war',
    'wars_declared_on_seat': 'Wars declared on the seat',
    'wars_joined_by_alliance': 'Wars the seat joined through an Alliance',
    'turns_at_war_with_athens': 'Turns started at war with a living Athens',
    'turns_on_two_or_more_fronts': 'Turns started at war with two or more rivals',
    'turns_at_war': 'Turns started at war with at least one rival',
    'cities_founded': 'Cities the seat founded',
    'cities_founded_before_mark': f'Cities the seat founded before turn {MARK}',
    'cities_captured_by_seat': 'Captures of a city by the seat',
    'cities_captured_from_athens': 'Captures of an Athens-owned city by the seat',
    'captures_of_seat_cities': "Captures of a seat-owned city by a rival",
    'eliminated': 'Games where the seat was eliminated',
    'cities_at_end': "Seat's cities at end",
    'vp_share': "Seat's VP share",
    'seat_science_at_mark': f"Seat's Science per turn at turn {MARK}",
    'athens_science_at_mark': f"Athens's Science per turn at turn {MARK}",
    'athens_cities_at_mark': f"Athens's cities at turn {MARK}",
    'athens_minus_best_other_rival_science_at_mark': f"Athens's Science minus the best other rival's at turn {MARK}",
    'athens_eliminated': 'Games where Athens was eliminated',
    'athens_cities_at_end': "Athens's cities at end",
    'athens_won': 'Games Athens won',
}
CASE_LABELS = {
    'all': 'All games',
    'athens_wide': f'Athens wide (at least {WIDE_CITIES} cities at turn {MARK})',
    'athens_science_leader': f"Athens Science leader (highest rival Science at turn {MARK}, above the seat's)",
    'athens_wide_not_science_leader': 'Athens wide, not Science leader',
    'athens_science_leader_not_wide': 'Athens Science leader, not wide',
    'athens_neither': 'Athens neither wide nor Science leader',
    'sparta_rival': 'Sparta is a rival',
    'sparta_declared_on_seat_before_mark': f'Sparta declared war on the seat before turn {MARK}',
    'no_sparta_rival': 'Sparta is not a rival',
}


def row(label, m):
    lo, hi = m['paired_bootstrap_95']
    return (f"| {label} | {fmt(m['off_total'])} | {fmt(m['on_total'])} | {m['on_minus_off_mean']:+.3f} "
            f"| {lo:+.3f} to {hi:+.3f} | {m['pairs_on_lower']} / {m['pairs_equal']} / {m['pairs_on_higher']} |")


def win_text(w):
    if not w['finished_pairs']:
        return 'no finished pairs'
    lo, hi = w['paired_bootstrap_95_pp']
    return (f"off {w['off_wins']}, on {w['on_wins']} (off only {w['off_only_wins']}, on only {w['on_only_wins']}); "
            f"{w['on_minus_off_pp']:+.2f} points, {lo:+.2f} to {hi:+.2f}")


def report(summary):
    out = ['# Science containment on and off: tables',
           '',
           f'Generated by `analyze.py` from the checksummed rows. Measured commit `{MEASURED}`, '
           f'rules version {RULES_VERSION}. "off" is `science_containment=0` (shipped), "on" is `=1`.',
           'Totals are sums over the games of one arm (VP share: sum of per-game shares). The difference is the '
           'mean per-game on minus off; the interval is a 95% percentile interval from '
           f'{RESAMPLES} paired-seed bootstrap resamples (seed {BOOT_SEED}). "Pairs" counts seeds where on is '
           'lower / equal / higher than off. "The seat" is the one empire that plays the arm. A turn count is of '
           'turns the living seat started in that state. A case is read from the off-arm game of the seed, so '
           'both arms of a pair are always in the same case.', '']
    for name, s in summary['sets'].items():
        c = s['cases']
        out += [f"## {name} seeds {s['seeds'][0]}-{s['seeds'][1]}", '',
                f"- Games: {s['pairs']} pairs; finished off {s['arms']['off']['finished']}, on {s['arms']['on']['finished']}; "
                f"mean end turn off {s['arms']['off']['mean_end_turn']:.1f}, on {s['arms']['on']['mean_end_turn']:.1f}.",
                f"- Pairs whose two rows are identical in every field: {s['pairs_with_identical_rows']} of {s['pairs']}. "
                f"Pairs with the same war events before turn {MARK} and the same Science and city counts at turn {MARK}: "
                f"{s['pairs_identical_before_mark']} of {s['pairs']}.",
                f"- Seat wins among the {c['all']['win']['finished_pairs']} pairs where both games finished: {win_text(c['all']['win'])}.",
                '',
                '| Per-game measure | Off total | On total | On minus off (mean) | 95% interval | Pairs lower / equal / higher |',
                '| --- | ---: | ---: | ---: | --- | --- |']
        out += [row(LABELS[k], m) for k, m in c['all']['metrics'].items()]
        out += ['', '### Cases', '',
                '| Case | Pairs | Seat wins (finished pairs): off, on; on minus off, 95% interval |',
                '| --- | ---: | --- |']
        out += [f"| {CASE_LABELS[k]} | {b['pairs']} | {win_text(b['win'])} |" for k, b in c.items()]
        for k, b in c.items():
            if k == 'all' or not b['pairs']:
                continue
            out += ['', f"#### {CASE_LABELS[k]}: {b['pairs']} pairs", '',
                    '| Per-game measure | Off total | On total | On minus off (mean) | 95% interval | Pairs lower / equal / higher |',
                    '| --- | ---: | ---: | ---: | --- | --- |']
            out += [row(LABELS[m], b['metrics'][m]) for m in CASE_METRICS]
        out.append('')
    return '\n'.join(out)


if __name__ == '__main__':
    rng = np.random.default_rng(BOOT_SEED)
    summary = {'measured_commit': MEASURED, 'rules_version': RULES_VERSION, 'numpy_version': np.__version__,
               'bootstrap_resamples': RESAMPLES, 'bootstrap_seed': BOOT_SEED, 'turn_cap': 700,
               'case_turn': MARK, 'wide_athens_min_cities': WIDE_CITIES,
               'inputs_sha256': dict(reversed(l.split()) for l in (HERE / 'SHA256SUMS').read_text().splitlines()),
               'sets': {name: summarize(name, load(name), rng) for name in SETS}}
    DEST.mkdir(parents=True, exist_ok=True)
    (DEST / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    (DEST / 'results.md').write_text(report(summary))
    print(report(summary))
