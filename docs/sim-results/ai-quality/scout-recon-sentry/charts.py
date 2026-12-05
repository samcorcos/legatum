#!/usr/bin/env python3
"""Draw the charts for this measurement; needs Matplotlib and Pillow.

Usage: charts.py OUTPUT_DIR
Reads summary.json beside this file. Writes differences.png, knowledge-by-turn.png and
knowledge-by-turn.gif (the same curves revealed checkpoint by checkpoint).
"""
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
SETS = {'public': 'Public seeds', 'heldout': 'Held-out seeds'}
COLORS = {'off': '#6b7280', 'on': '#c2410c'}
TURNS = [40, 80, 120, 160, 200]
MEASURES = [('skip_share_pct', 'Scout-turns ending in a skip (points)'),
            ('parked_share_pct', 'Scout-turns parked 10+ turns (points)'),
            ('t120_explored_pct', 'Map explored at turn 120 (points)'),
            ('t120_city_share', 'Rival cities known at turn 120 (points)'),
            ('win_pct', 'Games won (points)'),
            ('eliminated_pct', 'Games eliminated (points)'),
            ('vp_share_pct', 'Share of all VP at the end (points)'),
            ('cities_lost', 'Cities lost (count)'),
            ('end_cities', 'Cities at the end (count)')]
TITLE = (f"{summary['gene']} on minus off, rules {summary['rules_version']}, "
         f"commit {summary['measured_commit'][:9]}")


def label(name):
    s = summary['sets'][name]
    return f"{SETS[name]} {s['seeds'][0]}-{s['seeds'][1]}: {s['pairs']} pairs"


fig, axes = plt.subplots(1, 2, figsize=(13, 5), sharey=True, sharex=True)
for ax, name in zip(axes, SETS):
    m = summary['sets'][name]['metrics']
    for i, (key, _) in enumerate(MEASURES):
        lo, hi = m[key]['ci95']
        ax.plot([lo, hi], [i, i], color='#1f2937', lw=2)
        ax.plot(m[key]['diff'], i, 'o', color=COLORS['on'], ms=8)
    ax.axvline(0, color='#9ca3af', lw=1, ls='--')
    ax.set_yticks(range(len(MEASURES)), [text for _, text in MEASURES])
    ax.invert_yaxis()
    ax.set_title(label(name))
    ax.set_xlabel('On minus off, mean per game (95% paired-seed interval)')
fig.suptitle(TITLE)
fig.tight_layout()
fig.savefig(OUT / 'differences.png', dpi=130)
plt.close(fig)

PANELS = [('explored_pct', 'Map explored in the seat\'s own view (%)'),
          ('city_share', 'Rival cities known in the seat\'s own view (%)')]
top = {field: max(summary['sets'][n]['metrics'][f't{t}_{field}'][a]
                  for n in SETS for t in TURNS for a in COLORS) for field, _ in PANELS}


def knowledge(shown):
    fig, axes = plt.subplots(2, 2, figsize=(12, 8), sharex=True)
    for row, (field, ylabel) in zip(axes, PANELS):
        for ax, name in zip(row, SETS):
            m = summary['sets'][name]['metrics']
            for arm, color in COLORS.items():
                ax.plot(TURNS[:shown], [m[f't{t}_{field}'][arm] for t in TURNS[:shown]], 'o-',
                        color=color, lw=2.5, label=f'gene {arm}')
            ax.set_xlim(30, 210)
            ax.set_xticks(TURNS)
            ax.set_ylim(0, top[field] * 1.1)
            ax.set_title(label(name))
            ax.set_ylabel(ylabel)
            ax.grid(alpha=0.25)
            ax.legend(loc='upper left')
    for ax in axes[1]:
        ax.set_xlabel('Turn (pairs where the seat is alive in both games)')
    fig.suptitle(TITLE.replace(' on minus off', ' off and on'))
    fig.tight_layout()
    return fig


fig = knowledge(len(TURNS))
fig.savefig(OUT / 'knowledge-by-turn.png', dpi=130)
plt.close(fig)

frames = []
for shown in range(1, len(TURNS) + 1):
    fig = knowledge(shown)
    fig.canvas.draw()
    frames.append(Image.frombytes('RGBA', fig.canvas.get_width_height(),
                                  bytes(fig.canvas.buffer_rgba())).convert('P', palette=Image.ADAPTIVE))
    plt.close(fig)
frames[0].save(OUT / 'knowledge-by-turn.gif', save_all=True, append_images=frames[1:],
               duration=[700] * (len(frames) - 1) + [3000], loop=0)
