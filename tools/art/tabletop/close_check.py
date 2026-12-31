"""Check the finer copy of a unit, `unit-<name>-close`, against the unit's own pack.

  python3 tools/art/tabletop/close_check.py PACK_FOLDER [--light FOLDER]

The light pack is taken from assets/tabletop unless --light names it. Exit code 1 and a FAIL line for each fault."""
from multiprocessing import Pool
from pathlib import Path
import argparse, hashlib, json, sys
import numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, str(Path(__file__).parent))
from pack import CORNER, SKIN

BYTES = 2_000_000       # A pack file, by the repository's gate.
MEMORY = 32 << 20       # The whole pack on the graphics card, as close_units.rs has it.
TRIANGLES = {True: (40_000, 15_000), False: (55_000, 18_000)}  # On foot, then everything wider.
FOOT = 14.              # The widest base of somebody on foot.
OUTLINE = 0.35          # Map units that a part of the lighter copy's outline may move.
DETAIL = 1.             # And that new detail may stand out from it. It grows out little by little.
OWNER = 0.05            # Of the whole surface.
STEP = 0.1              # Map units to a pixel of the outlines compared.
GAP = 0.08              # Map units that corners in one place may part while their copy shows, less than a pixel.
STONE = 2.772           # The map leaves out the stone he stands on, so high (`rings::without_stone`).
SPECK = 0.3             # An area, in square map units, too small to count as a change of outline.


class Copy:
    def __init__(self, folder):
        self.folder, self.list = Path(folder), json.loads((Path(folder) / 'manifest.json').read_text())
        self.v = np.fromfile(self.folder / 'mesh.v', CORNER)
        self.i = np.fromfile(self.folder / 'mesh.i', '<u2').astype(int)
        self.skin = np.fromfile(self.folder / 'skin.v', SKIN)

    def level(self, model, k):
        level = self.list['models'][model]['levels'][k]
        (c, n), (i, m) = level['corners'], level['indices']
        m -= level.get('under', 0)
        return self.v[c:c + n], self.skin[c:c + n], self.i[i:i + m].reshape(-1, 3)


def on_stone(v, skin):
    """The corners of the stone: they hang wholly on the root and lie no higher than its top."""
    return ((skin['bones'] == 0) & (skin['weights'] == 255)).any(1) & (v['pos'][:, 2] < STONE + .03)


def bend(v, skin, pose):
    held = np.einsum('nk,nkij->nij', skin['weights'] / 255, pose[skin['bones']])
    return np.einsum('nij,nj->ni', held, np.c_[v['pos'], np.ones(len(v))])


def outline(p, tris, turn, lean, size):
    """The shape on a screen that looks down by `lean`, one pixel to STEP."""
    s, c = np.sin(turn), np.cos(turn)
    x, y = c * p[:, 0] - s * p[:, 1], s * p[:, 0] + c * p[:, 1]
    at = np.stack([x, y * np.sin(lean) - p[:, 2] * np.cos(lean)], 1) / STEP + size / 2
    image = Image.new('1', (size, size))
    draw = ImageDraw.Draw(image)
    for side in at[tris].reshape(-1, 6).tolist():
        draw.polygon(side, fill=1)
    return np.asarray(image)


DISC, WIDE = [[(y, x) for y in range(-12, 13) for x in range(-12, 13) if np.hypot(x, y) <= far / STEP + 1] for far in (OUTLINE, DETAIL)]  # A pixel more for rounding.


def beyond(one, two, reach):
    """How much of one outline, in square map units, lies further than so many pixels from the other."""
    y, x = np.nonzero(one & ~two)
    for dy, dx in reach if len(y) * STEP * STEP > SPECK else ():
        left = ~two[y + dy, x + dx]
        y, x = y[left], x[left]
    return len(y) * STEP * STEP


def compare(job):
    """The worst change of outline in one pose, seen from all round."""
    when, (p0, t0), copies = job
    size = int(2.2 * max(np.linalg.norm(p, axis=1).max() for p, _ in ((p0, t0), *copies)) / STEP) + 40
    worst = [(0., '')] * len(copies)
    for turn in range(0, 360, 60):
        a = outline(p0, t0, np.radians(turn), np.radians(50), size)
        for k, (p, t) in enumerate(copies):
            b = outline(p, t, np.radians(turn), np.radians(50), size)
            for area, what in ((beyond(b, a, WIDE), 'sticks out'), (beyond(a, b, DISC), 'is missing')):
                worst[k] = max(worst[k], (area, f'{when}, turned {turn}: {area:.1f} square units {what}'))
    return worst


def widest_gap(folder, level):
    """How far corners that lie in one place part on the way, in the copy that shows then: the coarser one until half way, then the finer.
    As `growth_of_unit` in models.wgsl moves them."""
    c, n = level['corners']
    to, start = (np.fromfile(folder / f, CORNER)[c:c + n] for f in ('mesh.v', 'from.v'))
    figure = ~on_stone(to, np.fromfile(folder / 'skin.v', SKIN)[c:c + n])
    to, start = to[figure], start[figure]
    coarser, late, worst = start['open'] < 0, start['extra'][:, 3] > 127, 0.
    for these, rest, times in ((coarser, start, (.2, .3, .4, .5)), (~coarser, to, (.5, .6, .7, .8))):
        place = np.unique(rest['pos'][these].round(3), axis=0, return_inverse=True)[1].reshape(-1)
        a, b = start['pos'][these], to['pos'][these]
        for done in times:
            alone = max(2 * done - 1, 0) if rest is start else min(2 * done, 1)
            by = np.where(late[these], alone, done)[:, None]
            at = a + (b - a) * by * by * (3 - 2 * by)
            low, high = np.full((place.max() + 1, 3), np.inf), np.full((place.max() + 1, 3), -np.inf)
            np.minimum.at(low, place, at)
            np.maximum.at(high, place, at)
            worst = max(worst, np.linalg.norm(high - low, axis=1).max())
    return worst


def left_of_stone(folder, level):
    """What the map would still show of the stone once it is taken out, and how far the soles are from its top, at the start and at the end."""
    (c, n), (i, m) = level['corners'], level['indices']
    sides = np.fromfile(folder / 'mesh.i', '<u2')[i:i + m].reshape(-1, 3).astype(int)
    to, start = (np.fromfile(folder / f, CORNER)[c:c + n] for f in ('mesh.v', 'from.v'))
    skin, was = (np.fromfile(folder / f, SKIN)[c:c + n] for f in ('skin.v', 'from.s'))
    kept = sides[~on_stone(to, skin)[sides].all(1)]
    low = [v['pos'][kept][..., 2].min() for v in (to, start)]
    root = []
    for v, held in ((to, skin), (start, was)):
        p = v['pos'][kept]
        some = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1) > 1e-4  # A point shows nowhere.
        root.append((((held['bones'] == 0) & (held['weights'] == 255)).any(1)[kept].all(1) & some).sum())
    return max(root), max(abs(z - STONE) for z in low)


def owner_share(v, tris):
    p = v['pos'][tris]
    area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
    return float((v['extra'][tris, 0].mean(1) / 255 * area).sum() / area.sum())


def check(folder, light=None):
    faults, folder = [], Path(folder)
    fail = faults.append
    name = folder.name
    if not (name.startswith('unit-') and name.endswith('-close')):
        return [f'{name}: the folder must be unit-<name>-close']
    unit = name.removesuffix('-close')
    light = Copy(light or Path(__file__).parents[3] / 'assets/tabletop' / unit)
    missing = [f for f in ('manifest.json', 'mesh.v', 'mesh.i', 'skin.v', 'from.v', 'from.s', 'paint.webp') if not (folder / f).exists()]
    if missing:
        return [f'missing files: {missing}']
    close = Copy(folder)
    own = close.list
    if own.get('poses_of') != unit:
        fail(f'poses_of must be "{unit}"')
    if extra := {'poses', 'round', 'clips', 'gait', 'base'} & set(own):
        fail(f'the manifest repeats {sorted(extra)}, which come from {unit}')
    if (folder / 'poses.f32').exists():
        fail('poses.f32 does not belong here')
    if own.get('bones') != light.list['bones']:
        return faults + [f'{own.get("bones")} bones, {unit} has {light.list["bones"]}']
    for file, sum_ in own['sha256'].items():
        if hashlib.sha256((folder / file).read_bytes()).hexdigest() != sum_:
            fail(f'{file} is not the one the manifest names')
    sizes = {f.name: f.stat().st_size for f in folder.iterdir()}
    for file, size in sizes.items():
        if size > BYTES:
            fail(f'{file} has {size:,} bytes, the most is {BYTES:,}')
    paint = Image.open(folder / 'paint.webp').size
    if list(paint) != own['paint']['size']:
        fail(f'the paint is {paint}, the manifest says {own["paint"]["size"]}')
    if own['format'] != 2 or own.get('grows_from') != unit:
        fail('the pack does not grow: write it again with pack.py')
    if (sizes['from.v'], sizes['from.s']) != (sizes['mesh.v'], sizes['skin.v']):
        fail('from.v and from.s do not fit the corners')
    memory = 2 * (sizes['mesh.v'] + sizes['skin.v']) + sizes['mesh.i'] + paint[0] * paint[1] * 16 // 3
    if memory > MEMORY:
        fail(f'{memory / 2**20:.0f} MB on the graphics card, the most is {MEMORY >> 20}')
    print(f'{name}: {sum(sizes.values()):,} bytes, {memory / 2**20:.1f} MB on the graphics card, paint {paint}')
    if len(close.skin) != len(close.v) or (close.skin['weights'].astype(int).sum(1) != 255).any() \
            or (close.skin['bones'] >= light.list['bones']).any():
        return faults + ['skin.v does not fit the corners or the bones']
    if set(own['models']) != set(light.list['models']):
        return faults + [f'models {sorted(own["models"])}, {unit} has {sorted(light.list["models"])}']
    if light.list.get('gait', {}).get('tracks'):
        fail('tracks have no way to run in a finer copy yet')
    most = TRIANGLES[light.list.get('base', {}).get('radius', 99) < FOOT]
    poses = np.fromfile(light.folder / 'poses.f32', '<f4').reshape(-1, light.list['bones'], 3, 4)
    rows = {'rest': 0}
    for clip, c in light.list.get('clips', {}).items():
        rows |= {f'{clip} {share:.0%}': c['first'] + round(share * (c['count'] - 1)) for share in (0, .25, .5, .75, 1)}
    for model, listed in own['models'].items():
        other = light.list['models'][model]
        for what in ('high', 'radius'):
            if abs(listed[what] - other[what]) >= OUTLINE:
                fail(f'{model}: {what} {listed[what]}, {unit} has {other[what]}')
        if len(listed['levels']) != 2:
            fail(f'{model}: {len(listed["levels"])} levels, it needs 2')
        v0, s0, t0 = light.level(model, 0)
        owner = owner_share(v0, t0)
        t0 = t0[~on_stone(v0, s0)[t0].all(1)]
        copies = []
        for k, limit in zip(range(len(listed['levels'])), most):
            v, s, t = close.level(model, k)
            share = owner_share(v, t)
            print(f'  {model} level {k}: {len(t):,} triangles, {len(v):,} corners, owner colour {share:.3f} ({unit} {owner:.3f})')
            gap = widest_gap(folder, listed['levels'][k])
            if gap > GAP:
                fail(f'{model} level {k}: corners that meet part by {gap:.2f} as it grows. Write it again with pack.py')
            left, off = left_of_stone(folder, listed['levels'][k])
            if left or off > OUTLINE:
                fail(f'{model} level {k}: {left} triangles of the stone would stay, and the soles are {off:.2f} from its top')
            if len(t) > limit:
                fail(f'{model} level {k}: {len(t):,} triangles, the most is {limit:,}')
            if abs(share - owner) > OWNER:
                fail(f'{model} level {k}: owner colour on {share:.0%} of it, {unit} has {owner:.0%}')
            copies.append((v, s, t[~on_stone(v, s)[t].all(1)]))
        jobs = [(when, (bend(v0, s0, poses[row]), t0), [(bend(v, s, poses[row]), t) for v, s, t in copies])
                for when, row in rows.items()]
        with Pool(4) as pool:
            found = pool.map(compare, jobs, chunksize=1)
        for k, own_level in enumerate(zip(*found)):
            area, where = max(own_level)
            if area > SPECK:
                fail(f'{model} level {k}: the outline changes. Worst at {where}')
    return faults


if __name__ == '__main__':
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('pack')
    ask.add_argument('--light')
    args = ask.parse_args()
    faults = check(args.pack, args.light)
    for fault in faults:
        print('FAIL', fault)
    print('PASS' if not faults else f'{len(faults)} faults')
    sys.exit(bool(faults))
