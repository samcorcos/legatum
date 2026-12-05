#!/usr/bin/env python3
"""Draw the charts for this measurement; needs Matplotlib and Pillow.

Usage: charts.py OUTPUT_DIR
Reads summary.json and the checksummed rows beside this file. Writes differences.png,
front-turns.png, declarations-by-turn.png and declarations-by-turn.gif (the same curves
revealed turn by turn).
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
TAG = f"rules {summary['rules_version']}, commit {summary['measured_commit'][:9]}"
MEASURES = [('declared', 'Wars the seat declared'),
            ('declared_at_2_plus', 'Wars declared while already on 2+ fronts'),
            ('declared_on', 'Wars declared on the seat'),
            ('peaces', 'Peaces between the seat and a rival'),
            ('peaces_at_2_plus', 'Peaces while on 2+ fronts'),
            ('reached_3_fronts', 'Games that reached 3+ fronts'),
            ('cities_lost', 'Cities the seat lost'),
            ('cities_captured', 'Cities the seat captured'),
            ('eliminated', 'Games eliminated'),
            ('cities_at_end', 'Cities at end')]

fig, axes = plt.subplots(1, 2, figsize=(12, 5.2), sharey=True, sharex=True)
for ax, (name, title) in zip(axes, SETS.items()):
    m = summary['sets'][name]['metrics']
    for i, (key, _) in enumerate(MEASURES):
        lo, hi = m[key]['paired_bootstrap_95']
        ax.plot([lo, hi], [i, i], color='#1f2937', lw=2)
        ax.plot(m[key]['on_minus_off_mean'], i, 'o', color=COLORS['on'], ms=8)
    ax.axvline(0, color='#9ca3af', lw=1, ls='--')
    ax.set_yticks(range(len(MEASURES)), [label for _, label in MEASURES])
    ax.invert_yaxis()
    ax.set_title(f'{title}: 300 pairs')
    ax.set_xlabel('On minus off, mean per game (95% paired-seed interval)')
fig.suptitle(f'multifront_war_cap on minus off, {TAG}')
fig.tight_layout()
fig.savefig(OUT / 'differences.png', dpi=130)
plt.close(fig)

fig, axes = plt.subplots(1, 2, figsize=(12, 4.6), sharey=True)
LABELS = ['0', '1', '2', '3', '4 or more']
for ax, (name, title) in zip(axes, SETS.items()):
    for k, arm in enumerate(('off', 'on')):
        turns = summary['sets'][name]['arms'][arm]['front_turns']
        share = [100 * t / sum(turns) for t in turns]
        bars = ax.bar([i + (k - 0.5) * 0.4 for i in range(5)], share, 0.4, color=COLORS[arm],
                      label=f'{arm}: {sum(turns)} seat-turns')
        ax.bar_label(bars, [str(t) for t in turns], fontsize=8)
    ax.set_xticks(range(5), LABELS)
    ax.set_title(title)
    ax.set_xlabel('Fronts at the start of the turn')
    ax.legend()
axes[0].set_ylabel("Share of the arm's living seat-turns (%)")
fig.suptitle(f'Turns the measured seat started on each number of fronts (bar labels: seat-turns), {TAG}')
fig.tight_layout()
fig.savefig(OUT / 'front-turns.png', dpi=130)
plt.close(fig)


def declarations(name):
    """Turns of the wars the seat declared, per arm: all of them and those opened on 2+ fronts."""
    turns = {(a, k): [] for a in ('off', 'on') for k in ('all', 'at_2_plus')}
    with gzip.open(HERE / f'games-{name}.jsonl.gz', 'rt') as f:
        for r in map(json.loads, f):
            for turn, _, fronts in r['wars']['declared']:
                turns[(r['arm'], 'all')].append(turn)
                if fronts >= 2:
                    turns[(r['arm'], 'at_2_plus')].append(turn)
    return {k: sorted(v) for k, v in turns.items()}


data = {name: declarations(name) for name in SETS}
LAST = max(t for d in data.values() for v in d.values() for t in v)
ROWS = (('all', 'Wars the seat declared'), ('at_2_plus', 'while already on 2+ fronts'))


def draw(until):
    fig, axes = plt.subplots(2, 2, figsize=(12, 7.4), sharex=True, sharey='row')
    for j, (name, title) in enumerate(SETS.items()):
        for i, (kind, label) in enumerate(ROWS):
            ax = axes[i][j]
            for arm in ('off', 'on'):
                xs = [t for t in data[name][(arm, kind)] if t <= until]
                ax.step([0] + xs + [until], [0] + list(range(1, len(xs) + 1)) + [len(xs)],
                        where='post', color=COLORS[arm], lw=2, label=f'{arm}: {len(xs)}')
            ax.set_xlim(0, LAST + 5)
            ax.set_ylim(0, max(len(d[(a, kind)]) for d in data.values() for a in ('off', 'on')) * 1.05 + 1)
            ax.set_title(f'{title}: {label}' if i else title)
            if i == 0:
                ax.set_ylabel('Wars declared, 300 games per arm')
            ax.legend(loc='upper left', title=f'Through turn {until}')
        axes[1][j].set_xlabel('Turn')
    axes[1][0].set_ylabel('Wars declared on 2+ fronts, 300 games per arm')
    axes[1][0].set_title('Of those, declared while already on 2+ fronts')
    axes[1][1].set_title('Of those, declared while already on 2+ fronts')
    fig.suptitle(f'Cumulative wars the measured seat declared, multifront_war_cap off and on, {TAG}')
    fig.tight_layout()
    return fig


fig = draw(LAST)
fig.savefig(OUT / 'declarations-by-turn.png', dpi=130)
plt.close(fig)
frames = []
for until in list(range(10, LAST, 10)) + [LAST]:
    fig = draw(until)
    fig.canvas.draw()
    frames.append(Image.frombytes('RGBA', fig.canvas.get_width_height(), bytes(fig.canvas.buffer_rgba())).convert('P', palette=Image.ADAPTIVE))
    plt.close(fig)
frames[0].save(OUT / 'declarations-by-turn.gif', save_all=True, append_images=frames[1:],
               duration=[120] * (len(frames) - 1) + [4000], loop=0)
