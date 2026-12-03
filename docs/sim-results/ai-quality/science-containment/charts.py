#!/usr/bin/env python3
"""Draw the charts for this measurement; needs Matplotlib and Pillow.

Usage: charts.py OUTPUT_DIR
Reads summary.json and the checksummed rows beside this file. Writes differences.png, cases.png,
wars-by-turn.png and wars-by-turn.gif (the same curves revealed turn by turn).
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
SETS = {name: f"{title} seeds {s['seeds'][0]}-{s['seeds'][1]}"
        for (name, s), title in zip(summary['sets'].items(), ('Public', 'Held-out'))}
COLORS = {'off': '#6b7280', 'on': '#c2410c'}
MARK = summary['case_turn']
MEASURES = [('wars_declared', 'Wars the seat declared'),
            ('wars_declared_on_athens', 'Wars the seat declared on Athens'),
            ('wars_declared_while_at_war', 'Wars declared while already at war'),
            ('wars_declared_on_seat', 'Wars declared on the seat'),
            ('cities_founded', 'Cities the seat founded'),
            ('captures_of_seat_cities', 'Captures of a seat-owned city'),
            ('cities_at_end', "Seat's cities at end"),
            ('athens_cities_at_end', "Athens's cities at end")]
CASES = [('all', 'All games'),
         ('athens_wide_not_science_leader', 'Athens wide,\nnot Science leader'),
         ('athens_science_leader_not_wide', 'Athens Science leader,\nnot wide'),
         ('athens_wide', 'Athens wide'),
         ('athens_science_leader', 'Athens Science leader'),
         ('athens_neither', 'Athens neither'),
         ('sparta_rival', 'Sparta is a rival'),
         ('sparta_declared_on_seat_before_mark', f'Sparta declared on\nthe seat before turn {MARK}')]
TITLE = f"science_containment, rules {summary['rules_version']}, commit {summary['measured_commit'][:9]}"

fig, axes = plt.subplots(1, 2, figsize=(12.5, 5), sharey=True, sharex=True)
for ax, (name, title) in zip(axes, SETS.items()):
    m = summary['sets'][name]['cases']['all']['metrics']
    for i, (key, _) in enumerate(MEASURES):
        lo, hi = m[key]['paired_bootstrap_95']
        ax.plot([lo, hi], [i, i], color='#1f2937', lw=2)
        ax.plot(m[key]['on_minus_off_mean'], i, 'o', color=COLORS['on'], ms=8)
    ax.axvline(0, color='#9ca3af', lw=1, ls='--')
    ax.set_yticks(range(len(MEASURES)), [label for _, label in MEASURES])
    ax.set_title(f"{title}: {summary['sets'][name]['pairs']} pairs")
    ax.set_xlabel('On minus off, mean per game (95% paired-seed interval)')
axes[0].invert_yaxis()
fig.suptitle(f'On minus off: {TITLE}')
fig.tight_layout()
fig.savefig(OUT / 'differences.png', dpi=130)
plt.close(fig)

fig, axes = plt.subplots(1, 2, figsize=(12.5, 5.6), sharey=True, sharex=True)
for ax, (name, title) in zip(axes, SETS.items()):
    c = summary['sets'][name]['cases']
    for i, (key, _) in enumerate(CASES):
        w = c[key]['win']
        if not w['finished_pairs']:
            continue
        lo, hi = w['paired_bootstrap_95_pp']
        ax.plot([lo, hi], [i, i], color='#1f2937', lw=2)
        ax.plot(w['on_minus_off_pp'], i, 'o', color=COLORS['on'], ms=8)
        ax.annotate(f"{w['finished_pairs']} pairs: {w['off_wins']} to {w['on_wins']} wins", (hi, i), xytext=(6, 0),
                    textcoords='offset points', va='center', fontsize=8)
    ax.axvline(0, color='#9ca3af', lw=1, ls='--')
    ax.set_yticks(range(len(CASES)), [label for _, label in CASES], fontsize=8)
    ax.set_title(title)
    ax.set_xlabel('Seat win rate, on minus off, points (95% paired-seed interval)')
    ax.set_xlim(-6, 24)
axes[0].invert_yaxis()
fig.suptitle(f'Seat wins by case (case read from the off-arm game): {TITLE}')
fig.tight_layout()
fig.savefig(OUT / 'cases.png', dpi=130)
plt.close(fig)


def declarations(name):
    """Turns of the wars the seat declared, per arm: all of them, and those on Athens."""
    turns = {(arm, kind): [] for arm in COLORS for kind in ('all', 'athens')}
    with gzip.open(HERE / f'games-{name}.jsonl.gz', 'rt') as f:
        for r in map(json.loads, f):
            for turn, kind, other, _ in r['wars']:
                if kind == 'declared':
                    turns[(r['arm'], 'all')].append(turn)
                    if other == r['athens_seat']:
                        turns[(r['arm'], 'athens')].append(turn)
    return {k: sorted(v) for k, v in turns.items()}


data = {name: declarations(name) for name in SETS}
LAST = max(t for d in data.values() for v in d.values() for t in v)
TOP = max(len(v) for d in data.values() for v in d.values()) * 1.05


def draw(until):
    fig, axes = plt.subplots(1, 2, figsize=(12.5, 5), sharey=True)
    for ax, (name, title) in zip(axes, SETS.items()):
        for arm in ('off', 'on'):
            for kind, style, text in (('all', '-', 'all wars declared'), ('athens', '--', 'on Athens')):
                xs = [t for t in data[name][(arm, kind)] if t <= until]
                ax.step([0] + xs + [until], [0] + list(range(1, len(xs) + 1)) + [len(xs)], where='post',
                        color=COLORS[arm], lw=2, ls=style, label=f'{arm}, {text}: {len(xs)}')
        ax.axvline(MARK, color='#9ca3af', lw=1, ls=':')
        ax.set_xlim(0, LAST + 5)
        ax.set_ylim(0, TOP)
        ax.set_title(title)
        ax.set_xlabel('Turn')
        ax.legend(loc='upper left', title=f'Through turn {until}')
    axes[0].set_ylabel(f"Wars the seat declared, {summary['sets']['public']['pairs']} games per arm")
    fig.suptitle(f'Cumulative wars declared by the seat (dotted: turn {MARK}): {TITLE}')
    fig.tight_layout()
    return fig


fig = draw(LAST)
fig.savefig(OUT / 'wars-by-turn.png', dpi=130)
plt.close(fig)
frames = []
for until in list(range(10, LAST, 10)) + [LAST]:
    fig = draw(until)
    fig.canvas.draw()
    frames.append(Image.frombytes('RGBA', fig.canvas.get_width_height(), bytes(fig.canvas.buffer_rgba())).convert('P', palette=Image.ADAPTIVE))
    plt.close(fig)
frames[0].save(OUT / 'wars-by-turn.gif', save_all=True, append_images=frames[1:],
               duration=[120] * (len(frames) - 1) + [4000], loop=0)
