#!/usr/bin/env python3
"""Paired summary of the scout_recon_before_passive_sentry rows (issue #524). Standard library only.

    python3 analyze.py IN_DIR OUT_DIR    # reads games-{public,heldout}.jsonl.gz, writes summary.json
    python3 analyze.py IN_DIR --md       # prints the tables in results.md

Pairs the `off` and `on` rows of each seed and reports the mean of (on - off) with a seed-level
percentile bootstrap (10,000 resamples, fixed seed). A seed where either arm has `panicked: true`
is listed and left out of every figure. Nothing here is fitted.
"""
import gzip
import json
from pathlib import Path
import random
import sys

MEASURED = 'c92c4d4c5003901e851351fba8104c764c0fc963'
RULES_VERSION = 85
GENE = 'scout_recon_before_passive_sentry'
SETS = {'public': [52401, 52700], 'heldout': [152401, 152700]}
BASE, TEST = 'off', 'on'
RESAMPLES = 10_000
CHECKPOINTS = ['40', '80', '120', '160', '200']


def load(path):
    arms = {}
    with gzip.open(path, 'rt') as f:
        for line in f:
            row = json.loads(line)
            assert row['seed'] not in arms.setdefault(row['arm'], {}), 'duplicate row'
            arms[row['arm']][row['seed']] = row
    assert set(arms) == {BASE, TEST}, 'unexpected arms'
    seeds = sorted(arms[BASE])
    assert seeds == sorted(arms[TEST]), 'unpaired rows'
    rows = [(arms[BASE][s], arms[TEST][s]) for s in seeds]
    panicked = [a['seed'] for a, b in rows if a.get('panicked') or b.get('panicked')]
    for a, b in rows:
        if a['seed'] not in panicked:
            assert a['seat'] == b['seat'] == a['seed'] % 6 and a['faction'] == b['faction']
    return seeds, [(a, b) for a, b in rows if a['seed'] not in panicked], panicked


def interval(diffs, rng):
    n = len(diffs)
    means = sorted(sum(rng.choices(diffs, k=n)) / n for _ in range(RESAMPLES))
    return [means[int(0.025 * RESAMPLES)], means[int(0.975 * RESAMPLES) - 1]]


def paired(pairs, value, rng):
    """Mean per arm and paired difference over pairs where `value` exists in both arms."""
    kept = [(value(a), value(b)) for a, b in pairs]
    kept = [(a, b) for a, b in kept if a is not None and b is not None]
    if not kept:
        return {'pairs': 0}
    diffs = [b - a for a, b in kept]
    lo, hi = interval(diffs, rng)
    n = len(kept)
    return {
        'pairs': n,
        BASE: round(sum(a for a, _ in kept) / n, 4),
        TEST: round(sum(b for _, b in kept) / n, 4),
        'diff': round(sum(diffs) / n, 4),
        'ci95': [round(lo, 4), round(hi, 4)],
        'on_higher': sum(d > 0 for d in diffs),
        'on_lower': sum(d < 0 for d in diffs),
    }


def at(turn, field):
    """A checkpoint field, only while the seat is alive at that checkpoint."""

    def value(row):
        c = row['checkpoints'].get(turn)
        if c is None or not c['alive']:
            return None
        if field == 'rival_share':
            return 100.0 * c['rivals_with_known_city'] / c['rivals'] if c['rivals'] else None
        if field == 'city_share':
            real = c['rival_cities_real']
            return 100.0 * c['rival_cities_known'] / real if real else None
        return c[field]

    return value


def share(num, den):
    return lambda row: 100.0 * row[num] / row[den] if row[den] else None


METRICS = {
    'scout_turns': lambda r: r['scout_turns'],
    'skip_share_pct': share('scout_skip_turns', 'scout_turns'),
    'parked_share_pct': share('scout_parked_turns', 'scout_turns'),
    'longest_skip_streak': lambda r: r['longest_skip_streak'],
    'scouts_owned': lambda r: r['scouts_owned'],
    'rivals_ever_known': lambda r: len(r['rival_first_known']),
    'cities_lost': lambda r: r['cities_lost'],
    'cities_taken': lambda r: r['cities_taken'],
    'end_cities': lambda r: r['end_cities'],
    'eliminated_pct': lambda r: 100.0 * (r['eliminated_turn'] is not None),
    'win_pct': lambda r: 100.0 * r['won'],
    'vp_share_pct': share('vp', 'total_vp'),
}


def summarize(seeds, pairs, panicked):
    rng = random.Random(524)
    out = {
        'seeds': [seeds[0], seeds[-1]],
        'pairs': len(pairs),
        'panicked_seeds_excluded': panicked,
        'counts': {
            arm: {
                'won': sum(p[i]['won'] for p in pairs),
                'eliminated': sum(p[i]['eliminated_turn'] is not None for p in pairs),
                'unfinished_seeds': [p[i]['seed'] for p in pairs if not p[i]['finished']],
                'drawn_seeds': [p[i]['seed'] for p in pairs if p[i]['drawn']],
            }
            for i, arm in enumerate((BASE, TEST))
        },
        'won_only_off': sum(a['won'] and not b['won'] for a, b in pairs),
        'won_only_on': sum(b['won'] and not a['won'] for a, b in pairs),
        'same_final_state_hash': sum(a['state_hash'] == b['state_hash'] for a, b in pairs),
        'same_scout_skip_turns': sum(
            (a['scout_turns'], a['scout_skip_turns']) == (b['scout_turns'], b['scout_skip_turns'])
            for a, b in pairs
        ),
    }
    out['metrics'] = {name: paired(pairs, value, rng) for name, value in METRICS.items()}
    for turn in CHECKPOINTS:
        for field in ['explored_pct', 'rival_share', 'city_share', 'own_cities']:
            out['metrics'][f't{turn}_{field}'] = paired(pairs, at(turn, field), rng)
    return out


LABELS = [
    ('scout_turns', 'Scout-turns (turns x live Scouts)'),
    ('skip_share_pct', 'Scout-turns ending in a skip order (%)'),
    ('parked_share_pct', 'Scout-turns in a skip streak of 10+ turns (%)'),
    ('longest_skip_streak', 'Longest skip streak (turns)'),
    ('scouts_owned', 'Scouts owned over the game'),
    ('rivals_ever_known', 'Rivals with a city ever seen (of 5)'),
    ('cities_lost', 'Cities lost'),
    ('cities_taken', 'Cities taken'),
    ('end_cities', 'Cities at the end'),
    ('eliminated_pct', 'Eliminated (%)'),
    ('win_pct', 'Won (%)'),
    ('vp_share_pct', 'Share of all VP at the end (%)'),
]
FIELDS = [
    ('explored_pct', 'Map explored (%)'),
    ('rival_share', 'Rivals with a known city (%)'),
    ('city_share', 'Rival cities known (%)'),
    ('own_cities', 'Own cities'),
]
HEAD = (
    '| {} | Pairs | Gene off | Gene on | On minus off | 95% interval | Pairs higher / lower with on |\n'
    '| --- | ---: | ---: | ---: | ---: | --- | ---: |'
)


def line(label, m):
    lo, hi = m['ci95']
    return (
        f"| {label} | {m['pairs']} | {m[BASE]:.2f} | {m[TEST]:.2f} | {m['diff']:+.2f} "
        f"| {lo:+.2f} to {hi:+.2f} | {m['on_higher']} / {m['on_lower']} |"
    )


def markdown(result):
    out = []
    for name, s in result['sets'].items():
        m = s['metrics']
        excluded = ', '.join(map(str, s['panicked_seeds_excluded'])) or 'none'
        out += [f"## {name}: seeds {s['seeds'][0]} to {s['seeds'][1]}, {s['pairs']} pairs "
                f"(excluded seeds: {excluded})", '']
        c = s['counts']
        out += [
            f"Wins: {c['off']['won']} off, {c['on']['won']} on; won only with the gene off in "
            f"{s['won_only_off']} pairs, only with it on in {s['won_only_on']}. Eliminated: "
            f"{c['off']['eliminated']} off, {c['on']['eliminated']} on. Pairs whose two games end "
            f"in the same state hash: {s['same_final_state_hash']}. Pairs with the same Scout-turn "
            f"and skip counts: {s['same_scout_skip_turns']}. Drawn games (finished with no winner, counted "
            f"as not won): off {c['off']['drawn_seeds'] or 'none'}, on {c['on']['drawn_seeds'] or 'none'}. "
            f"Games stopped unfinished at the turn cap: off {c['off']['unfinished_seeds'] or 'none'}, "
            f"on {c['on']['unfinished_seeds'] or 'none'}.",
            '',
        ]
        out += ['### Whole game', '', HEAD.format('Measure')]
        out += [line(label, m[key]) for key, label in LABELS]
        out += ['', '### At fixed turns (pairs where the seat is alive in both games)', '']
        out += [HEAD.format('Turn, measure')]
        for turn in CHECKPOINTS:
            out += [line(f'{turn}: {label}', m[f't{turn}_{field}']) for field, label in FIELDS]
        out.append('')
    return '\n'.join(out)


def main():
    args = [a for a in sys.argv[1:] if a != '--md']
    src = Path(args[0])
    result = {'measured_commit': MEASURED, 'rules_version': RULES_VERSION, 'gene': GENE, 'sets': {}}
    for name, (first, last) in SETS.items():
        seeds, pairs, panicked = load(src / f'games-{name}.jsonl.gz')
        assert seeds == list(range(first, last + 1)), f'{name}: unexpected seeds'
        result['sets'][name] = summarize(seeds, pairs, panicked)
    if '--md' in sys.argv:
        print(markdown(result))
    else:
        Path(args[1], 'summary.json').write_text(json.dumps(result, indent=1) + '\n')


if __name__ == '__main__':
    main()
