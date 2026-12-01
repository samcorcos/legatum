#!/usr/bin/env python3
"""Draw the charts for this measurement; needs Matplotlib and Pillow.

Usage: charts.py OUTPUT_DIR
Reads summary.json and the checksummed rows beside this file. Writes differences.png,
losses-by-turn.png and losses-by-turn.gif (the same curve revealed turn by turn).
"""
import gzip
import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from PIL import Image

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)
summary = json.loads((HERE / 'summary.json').read_text())
SETS = {'public': 'Public seeds 7101-7400', 'heldout': 'Held-out seeds 9101-9400'}
COLORS = {'off': '#6b7280', 'on': '#c2410c'}
MEASURES = [('cities_lost', 'Cities lost'),
            ('cities_lost_before_120', 'Cities lost to an enemy before turn 120'),
            ('visible_within_two_lost', 'Short-warning assaults that took the city'),
            ('capital_lost', 'Games with the capital lost'),
            ('eliminated', 'Games eliminated'),
            ('cities_at_end', 'Cities at end')]

fig, axes = plt.subplots(1, 2, figsize=(12, 4.6), sharey=True, sharex=True)
for ax, (name, title) in zip(axes, SETS.items()):
    m = summary['sets'][name]['metrics']
    for i, (key, _) in enumerate(MEASURES):
        lo, hi = m[key]['paired_bootstrap_95']
        mid = m[key]['on_minus_off_mean']
        ax.plot([lo, hi], [i, i], color='#1f2937', lw=2)
        ax.plot(mid, i, 'o', color=COLORS['on'], ms=8)
    ax.axvline(0, color='#9ca3af', lw=1, ls='--')
    ax.set_yticks(range(len(MEASURES)), [label for _, label in MEASURES])
    ax.invert_yaxis()
    ax.set_title(f'{title}: 300 pairs')
    ax.set_xlabel('On minus off, mean per game (95% paired-seed interval)')
fig.suptitle(f"imminent_city_defense on minus off, rules {summary['rules_version']}, "
             f"commit {summary['measured_commit'][:9]}")
fig.tight_layout()
fig.savefig(OUT / 'differences.png', dpi=130)
plt.close(fig)


def losses(name):
    """Cumulative enemy captures and razes of the seat's cities by turn, per arm."""
    turns = {'off': [], 'on': []}
    with gzip.open(HERE / f'games-{name}.jsonl.gz', 'rt') as f:
        for r in map(json.loads, f):
            lca = r['late_city_assaults']
            turns[r['arm']] += [e['end'] for e in lca['episodes'] if e['outcome'] == 'lost_to_attacker']
            turns[r['arm']] += [t for t, _, _ in lca['losses_without_assault']]
    return {a: sorted(v) for a, v in turns.items()}


data = {name: losses(name) for name in SETS}
LAST = max(t for d in data.values() for v in d.values() for t in v)


def draw(until):
    fig, axes = plt.subplots(1, 2, figsize=(12, 4.6), sharey=True)
    for ax, (name, title) in zip(axes, SETS.items()):
        for arm in ('off', 'on'):
            xs = [t for t in data[name][arm] if t <= until]
            ax.step([0] + xs + [until], [0] + list(range(1, len(xs) + 1)) + [len(xs)], where='post',
                    color=COLORS[arm], lw=2, label=f'{arm}: {len(xs)} cities')
        ax.axvline(120, color='#9ca3af', lw=1, ls='--')
        ax.set_xlim(0, LAST + 5)
        ax.set_ylim(0, max(len(v) for d in data.values() for v in d.values()) * 1.05)
        ax.set_title(title)
        ax.set_xlabel('Turn')
        ax.legend(loc='upper left', title=f'Through turn {until}')
    axes[0].set_ylabel('Cities taken by enemies, 300 games per arm')
    fig.suptitle('Cumulative city losses, imminent_city_defense off and on (dashed: turn 120)')
    fig.tight_layout()
    return fig


fig = draw(LAST)
fig.savefig(OUT / 'losses-by-turn.png', dpi=130)
plt.close(fig)
frames = []
for until in list(range(10, LAST, 10)) + [LAST]:
    fig = draw(until)
    fig.canvas.draw()
    frames.append(Image.frombytes('RGBA', fig.canvas.get_width_height(), bytes(fig.canvas.buffer_rgba())).convert('P', palette=Image.ADAPTIVE))
    plt.close(fig)
frames[0].save(OUT / 'losses-by-turn.gif', save_all=True, append_images=frames[1:],
               duration=[120] * (len(frames) - 1) + [4000], loop=0)
