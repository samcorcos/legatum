#!/usr/bin/env python3
"""Charts for the vp_hold_contain_coalition measurement (not committed; hosted with the PR).

Usage: charts.py OUT_DIR
Reads the committed rows and summary.json beside this script. Needs Matplotlib and Pillow.
"""
import gzip
import json
import pathlib
import sys

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.animation import FuncAnimation, PillowWriter

HERE = pathlib.Path(__file__).resolve().parent
OUT = pathlib.Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)
SETS = ['all-public', 'all-heldout', 'seat-public', 'seat-heldout']
LABELS = ['every seat\npublic', 'every seat\nheld-out', 'one seat\npublic', 'one seat\nheld-out']
OFF, ON = '#7a7a7a', '#c0392b'
summary = json.loads((HERE / 'summary.json').read_text())


def pairs(name):
    out = {}
    for line in gzip.open(HERE / f'games-{name}.jsonl.gz', 'rt'):
        row = json.loads(line)
        out.setdefault(row['seed'], {})[row['arm']] = row
    return [out[s] for s in sorted(out)]


def bars(measures, title, path):
    fig, axes = plt.subplots(1, len(measures), figsize=(5.2 * len(measures), 4.4))
    for ax, m in zip(axes, measures):
        off = [summary[s]['measures'][m]['off'] for s in SETS]
        on = [summary[s]['measures'][m]['on'] for s in SETS]
        x = range(len(SETS))
        ax.bar([i - 0.2 for i in x], off, 0.4, color=OFF, label='gene off (shipped)')
        ax.bar([i + 0.2 for i in x], on, 0.4, color=ON, label='gene on')
        for i, (a, b) in enumerate(zip(off, on)):
            ax.text(i - 0.2, a, f'{a:.0f}', ha='center', va='bottom', fontsize=9)
            ax.text(i + 0.2, b, f'{b:.0f}', ha='center', va='bottom', fontsize=9)
        ax.set_xticks(list(x), LABELS, fontsize=9)
        ax.set_title(f'{m}\n(of 300 games per set)', fontsize=10)
        ax.set_ylim(0, max(off + on) * 1.3)
        ax.legend(fontsize=8, loc='upper right')
    fig.suptitle(title, fontsize=12)
    fig.tight_layout()
    fig.savefig(path, dpi=130)
    plt.close(fig)


def forest(path):
    names = ['First hold broken', 'First holder wins the game', 'Holds broken per game',
             'First hold: rivals that declared or joined war on the holder',
             'First hold: new alliances between rivals', 'First hold: holder cities captured',
             'Seat wins']
    fig, ax = plt.subplots(figsize=(10, 6.5))
    colors = ['#1f4e79', '#5b9bd5', '#b8860b', '#e3b341']
    for j, s in enumerate(SETS):
        for i, n in enumerate(names):
            m = summary[s]['measures'][n]
            y = i + (j - 1.5) * 0.18
            ax.plot([m['lo'], m['hi']], [y, y], color=colors[j], lw=2)
            ax.plot(m['diff'], y, 'o', color=colors[j], label=LABELS[j].replace('\n', ', ') if i == 0 else None)
    ax.axvline(0, color='black', lw=0.8)
    ax.set_yticks(range(len(names)), names, fontsize=9)
    ax.invert_yaxis()
    ax.set_xlabel('gene on minus gene off, per game (95% paired-seed bootstrap interval)')
    ax.set_title('vp_hold_contain_coalition: paired differences, 300 pairs per set')
    ax.legend(fontsize=9)
    fig.tight_layout()
    fig.savefig(path, dpi=130)
    plt.close(fig)


def gif(path):
    data = pairs('all-public') + pairs('all-heldout')
    cum = {'off': [0], 'on': [0]}
    for p in data:
        for arm in cum:
            h = p[arm]['holds']
            cum[arm].append(cum[arm][-1] + int(bool(h) and h[0]['outcome'] == 'broken'))
    fig, ax = plt.subplots(figsize=(8, 4.5))
    frames = list(range(0, len(data) + 1, 12)) + [len(data)] * 12

    def draw(n):
        ax.clear()
        ax.plot(range(n + 1), cum['off'][:n + 1], color=OFF, lw=2, label=f"gene off: {cum['off'][n]} first holds broken")
        ax.plot(range(n + 1), cum['on'][:n + 1], color=ON, lw=2, label=f"gene on: {cum['on'][n]} first holds broken")
        ax.set_xlim(0, len(data))
        ax.set_ylim(0, max(cum['off'][-1], cum['on'][-1]) * 1.1 + 1)
        ax.axvline(300, color='black', lw=0.6, ls=':')
        ax.set_xlabel('paired games played (public seeds, then held-out seeds), every seat plays the arm')
        ax.set_ylabel('first victory holds broken (cumulative)')
        ax.set_title(f'vp_hold_contain_coalition on and off: game {n} of {len(data)}')
        ax.legend(loc='upper left')

    FuncAnimation(fig, draw, frames=frames).save(path, writer=PillowWriter(fps=8))
    plt.close(fig)


bars(['First hold broken', 'First holder wins the game'], 'What happens to the first victory hold', OUT / 'first-hold.png')
bars(['First hold: rivals that declared or joined war on the holder', 'First hold: new alliances between rivals'],
     'What the rivals did while the first hold ran', OUT / 'rival-reaction.png')
forest(OUT / 'differences.png')
gif(OUT / 'first-holds-broken.gif')
