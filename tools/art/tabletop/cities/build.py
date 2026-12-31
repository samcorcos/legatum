#!/usr/bin/env python3
"""Build the packs of the Ancient and the late cities of the 3D map: `assets/tabletop/town-{ancient,machine,world-war,modern,future}`.

    python3 tools/art/tabletop/cities/build.py [age ...]

`ancient_close` is not an age of its own: it is the Ancient town from close by (`close_kit.py`). `LIGHT` names the pack that such a
finer one grows out of (`out_of_light.py`), which has to be built first.

Each age is a module here with its paint (`WALLS`, `COLOURS`) and its `LOTS`: what stands on one plot, which the planner lays
along the streets (`crates/render/src/board/plan.rs`). A lot is (name, kind, half, make):
  kind  `block`   a building the planner picks by its height: tall in the centre, low at the edge
        `peak`    the one landmark of a city: `peak-0` to `peak-3`, by the city's size
        `park`, `garden`   open ground, a whole block or a quarter of one
        `works`   factories, together on one side of the city
        `house`, `green`   in the Ancient Age, whose houses stand along lanes and not on a grid; its `SQUARE` stands on the square
  half  FULL, HALF or QUARTER of `kit.py`, or any other for a `house` or a `green`. Nothing may stand out past it, trees and roofs too.
  make  make(mesh, dice): builds it. It is called once for the near copy and once for the far one, with the same dice.
Where one pack serves two ages, its `EARLY` lots stand only in the first and its `LATE` ones only in the second
(`chosen` in `towns.rs`). Its `LESS` lots stand only at the smaller of each two sizes, and its `MORE` ones only at the larger.
The city's Walls come from the packs these replaced: `rings/`."""
import importlib
import json
import os
import sys
from multiprocessing import Pool
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
from kit import FULL, HALF, QUARTER, Mesh, Sheet  # noqa: E402
from out_of_light import Colours, from_feet, from_surface  # noqa: E402
from pack import level_of, pack  # noqa: E402

PACKS = HERE.parents[3] / 'assets/tabletop'
# What each finer pack grows out of.
LIGHT = {'ancient_close': PACKS / 'town-ancient'}
AGES = ['ancient', 'ancient_close', 'machine', 'world_war', 'modern', 'future']
RINGS = {'ancient': 'ancient', 'machine': 'machine', 'world_war': 'modern', 'modern': 'contemporary', 'future': 'contemporary'}
# The most triangles a lot may have, near and far. A large city has some 25 halves of towers and 100 quarters.
MOST = {'peak': (900, 260), FULL: (420, 130), HALF: (190, 60), QUARTER: (62, 30), 'house': (600, 110), 'green': (110, 40)}


def ring(age, sheet, crop):
    """The wall and the gate of an age, with their paint moved to its place on the new sheet."""
    kept = np.load(HERE / 'rings' / f'{RINGS[age]}.npz')
    out = {}
    for name in ('wall', 'gate'):
        out[name] = []
        for level in '01':
            own = {k: kept[f'{name}{level}-{k}'] for k in ('pos', 'normal', 'open', 'uv', 'extra', 'tris')}
            x, y = own['uv'].T
            own['uv'] = np.stack([x * crop.width / sheet.size[0], (sheet.extra_at + y * crop.height) / sheet.size[1]], 1)
            out[name].append(own)
    return out


def close_model(job):
    """One model of a town from close by, by its name."""
    age, name = job
    art = importlib.import_module(age)
    from close_kit import Mesh as Fine
    make, kind = art.MODELS[name], art.Ring if name in ('wall', 'gate') else Fine
    # What is made alike comes out alike, and `pack` keeps it once: one tree of many names, or the same dressing of two houses.
    dice = ord(name[-1]) if '+' in name else list(art.MODELS.values()).index(make)
    mesh = kind(art.PAINT, np.random.default_rng([dice, 11]))
    make(mesh)
    level = mesh.level()
    # What stands for a lot, or for a piece of the Walls, grows out of its lighter copy, and everything else out of its own foot.
    light, dice = lighter(age, name.split('~')[0]) if '+' not in name else None, np.random.default_rng([dice, 12])
    colours = Colours(art.PAINT.image, Image.open(LIGHT[age] / 'paint.webp'))
    if light is None:
        level['start'] = from_feet(level, colours, dice)
    else:
        level['start'], points = from_surface(level, light, colours, dice)
        assert points < 0.8, f'{age} {name}: {points:.0%} of it would start as a point'
    return name, level


def lighter(age, name):
    """The nearest level of a model of the lighter pack, if it has one of this name."""
    models = json.loads((LIGHT[age] / 'manifest.json').read_text())['models']
    if name not in models:
        return None
    return level_of(LIGHT[age], name, 0)


def build_close(age, out):
    """The finer models, each with the outline of the lighter one of its name, so that a town can change one for the other."""
    art = importlib.import_module(age)
    with Pool(int(os.environ.get('WORKERS', 4))) as pool:
        models = {name: [level] for name, level in pool.map(close_model, [(age, name) for name in art.MODELS], 1)}
    light = json.loads((LIGHT[age] / 'manifest.json').read_text())
    halves = {lot['model']: lot['half'] for lot in light['lots']}
    assert set(halves) <= set(models), set(halves) - set(models)
    # Where a lot stands many times in one town, all but the first take another shape of the same outline: `lot~b` and on.
    halves |= {name: halves[name.split('~')[0]] for name in models if '~' in name and '+' not in name}
    for name, half in [*halves.items(), *((name, half) for name, half, *_ in art.FILL)]:
        pos = models[name][0]['pos']
        # The ends of beams stand out a little, and a tree between the houses spreads over its neighbours.
        low = pos if name in halves else pos[pos[:, 2] < 0.6]
        out_by = (np.abs(low[:, :2]).max(0) - half).max()
        assert out_by < 0.25, f'{age} {name} stands out past its plot by {out_by:.2f}'
        if name in halves:
            high = pos[:, 2].max() - light['models'][name.split('~')[0]]['high']
            assert abs(high) < 0.35, f'{age} {name} is {high:.2f} higher than its lighter copy'
    pack(out, models, art.PAINT.image, lossy=88, grows_from=LIGHT[age].name, fill=[dict(model=name, half=list(half), share=share, joins=name in art.JOINS) for name, half, share, _ in art.FILL if share] +
         [dict(model=name, half=list(half), share=share, street=True) for name, half, share in art.STREET])


def build(age, out):
    if age.endswith('_close'):
        return build_close(age, out)
    art = importlib.import_module(age)
    crop = Image.open(HERE / 'rings' / f'{RINGS[age]}.webp').convert('RGB')
    sheet = Sheet(art.WALLS, art.COLOURS, crop)
    models, lots = {}, []
    for k, (name, kind, half, make) in enumerate(art.LOTS):
        levels = []
        for far in (False, True):
            mesh = Mesh(sheet, far, getattr(art, 'LOW', 90))
            make(mesh, np.random.default_rng([k, 7]))
            levels.append(mesh.level())
        size = [len(level['tris']) for level in levels]
        free = kind in ('house', 'green')
        most = MOST[kind if kind == 'peak' or free else half]
        assert size[0] <= most[0] and size[1] <= most[1], f'{age} {name}: {size} triangles, at most {most}'
        reach = np.abs(np.concatenate([level['pos'] for level in levels])[:, :2]).max(0)
        assert (reach <= np.array(half) + 0.02).all(), f'{age} {name} stands out past its plot: {reach.round(2)}'
        assert len(name) < 16 and name not in models, name
        models[name] = levels if size[1] < size[0] else levels[:1]
        part = next((p for p in ('early', 'late', 'less', 'more') if name in getattr(art, p.upper(), ())), 'town')
        off = 9.0 if free and name != art.SQUARE else 0.0
        own = dict(model=name, part=part, half=list(half), house=kind in ('block', 'house'), **{'from': off})
        lots.append(own if free else own | dict(kind=kind))
    models |= ring(age, sheet, crop)
    pack(out, models, sheet.image, lossy=90, lots=lots)


if __name__ == '__main__':
    for age in sys.argv[1:] or AGES:
        build(age, PACKS / f'town-{age.replace("_", "-")}')
