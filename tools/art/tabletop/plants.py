"""More kinds of tree for the pack `trees`, with shrubs, dry grass and small low stones: python3 tools/art/tabletop/plants.py

The six trees the pack began with keep their corners and their paint. Everything here is drawn from numbers. The leaves take their
dabs from the paint of those six, whose brush they must match, and get a colour of their own. Run again, it gives the same files."""
from pathlib import Path
import numpy as np
from PIL import Image
import json
from pack import CORNER, pack

HERE = Path(__file__).resolve()
OUT = HERE.parents[3] / 'assets/tabletop/trees'
FIRST = ('oakA', 'oakB', 'oakC', 'oakD', 'firA', 'firB')
SIDE = 1024
# The strip of the sheet that the six leave free: eight patches side by side.
TOP, TALL, WIDE, BLEED = 858, 162, 128, 5
PATCHES = 'poplar pine olive spruce lime straw stone bark'.split()


def old():
    """The six trees as the pack has them, and their sheet."""
    m = json.loads((OUT / 'manifest.json').read_text())
    v, i = np.fromfile(OUT / 'mesh.v', CORNER), np.fromfile(OUT / 'mesh.i', '<u2')
    def level(l):
        (a, n), (b, k) = l['corners'], l['indices']
        c = v[a:a + n]
        return {'pos': c['pos'].astype(float), 'normal': c['normal'] / 127, 'open': c['open'] / 127,
                'uv': c['uv'] / 65535, 'tris': i[b:b + k].reshape(-1, 3).astype(int), 'extra': c['extra']}
    return {n: [level(l) for l in m['models'][n]['levels']] for n in FIRST}, Image.open(OUT / 'paint.webp').convert('RGB')


def swell(p, salt):
    """Smooth noise about 0 at places in space."""
    q = np.floor(p).astype(np.int64)
    t = p - q
    t = t * t * (3 - 2 * t)
    out = 0
    for k in range(8):
        o = np.array([k & 1, k >> 1 & 1, k >> 2])
        h = ((q + o) * [374761393, 668265263, 1274126177]).sum(1) + salt * 2246822519
        h = (h ^ h >> 13) * 1103515245 & 0xffffffff
        w = np.where(o, t, 1 - t).prod(1)
        out = out + w * ((h ^ h >> 16) & 0xffff) / 65535
    return out - .5


def ball(n):
    """An icosahedron, each side cut in n."""
    g = (1 + 5 ** .5) / 2
    v = np.array([(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g), (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)], float)
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    at, tris = {}, []
    def corner(p):
        p = p / np.linalg.norm(p)
        return at.setdefault(tuple(p.round(6)), len(at))
    for a, b, c in f:
        a, b, c = v[a], v[b], v[c]
        row = [[corner(a + (b - a) * i / n + (c - a) * j / n) for j in range(n - i + 1)] for i in range(n + 1)]
        for i in range(n):
            for j in range(n - i):
                tris.append((row[i][j], row[i + 1][j], row[i][j + 1]))
                if j < n - i - 1:
                    tris.append((row[i + 1][j], row[i + 1][j + 1], row[i][j + 1]))
    return np.array(list(at)), np.array(tris)


def patch(name, u, v):
    """A place on a patch of the sheet, both from 0 to 1."""
    k = PATCHES.index(name)
    return np.stack([(k * WIDE + BLEED + np.clip(u, 0, 1) * (WIDE - 2 * BLEED)) / SIDE, (TOP + BLEED + np.clip(v, 0, 1) * (TALL - 2 * BLEED)) / SIDE], 1)


def faced(pos, tris):
    """Triangles that all face out, as pack.py wants them, and the way each corner looks."""
    n = np.zeros_like(pos)
    cross = -np.cross(pos[tris[:, 1]] - pos[tris[:, 0]], pos[tris[:, 2]] - pos[tris[:, 0]])
    for k in range(3):
        np.add.at(n, tris[:, k], cross)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)


def crown(lobes, paint, cut, salt, rough=.12, dark=.38):
    """One crown over many lobes (middle, reach): from the middle of them all each corner goes out to the farthest lobe."""
    d, tris = ball(cut)
    tris = tris[:, [0, 2, 1]]
    lobes = [(np.array(c, float), np.array(r, float) * np.ones(3)) for c, r in lobes]
    middle = np.mean([c for c, _ in lobes], 0)
    far = np.zeros(len(d))
    for c, r in lobes:
        o, w = (middle - c) / r, d / r
        a, b, k = (w * w).sum(1), (w * o).sum(1), (o * o).sum() - 1
        in_ = b * b - a * k
        far = np.maximum(far, np.where(in_ > 0, (-b + np.sqrt(np.maximum(in_, 0))) / a, 0))
    # Directions no lobe lies in take a little of what is round them.
    far = np.maximum(far, .5 * np.median(far))
    far = far * (1 + rough * 2 * swell(d * 2.6 + salt, salt))
    pos = middle + d * far[:, None]
    n = faced(pos, tris)
    # Leaves scatter light, so a crown is shaded softer than its shape.
    n = n * .85 + d * .35
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    low, high = pos[:, 2].min(), pos[:, 2].max()
    up = (pos[:, 2] - low) / (high - low)
    dent = far / far.max()
    open_ = np.clip(dark + (1 - dark) * (.62 * up + .38 * (d[:, 2] * .5 + .5)) * (.55 + .45 * dent) * 1.15, .25, 1)
    # The paint goes on from six sides, turned another way on each, so that no crown looks folded or stretched.
    turn = np.arange(5) * .4 * np.pi + salt
    sides = np.concatenate([[[0, 0, 1.]], np.stack([.95 * np.cos(turn), .95 * np.sin(turn), np.full(5, .3)], 1)])
    out = []
    side = (d[tris].sum(1) @ sides.T).argmax(1)
    for k in np.unique(side):
        used, own = np.unique(tris[side == k], return_inverse=True)
        a = np.cross(sides[k], [np.cos(k + salt), np.sin(k + salt), .5])
        a /= np.linalg.norm(a)
        b = np.cross(sides[k], a) / np.linalg.norm(sides[k])
        flat = pos[used] @ np.stack([a, b], 1)
        flat = (flat - (flat.min(0) + flat.max(0)) / 2) / max(np.ptp(flat[:, 0]) / (WIDE - 2 * BLEED), np.ptp(flat[:, 1]) / (TALL - 2 * BLEED))
        uv = patch(paint, .5 + flat[:, 0] / (WIDE - 2 * BLEED), .5 + flat[:, 1] / (TALL - 2 * BLEED))
        out.append(dict(pos=pos[used], normal=n[used], open=open_[used], uv=uv, tris=own.reshape(-1, 3)))
    return join(*out)


def stem(foot, top, r0, r1, sides=5, shade='brown'):
    """A trunk or a bough, open at both ends."""
    foot, top = np.array(foot, float), np.array(top, float)
    way = (top - foot) / np.linalg.norm(top - foot)
    a = np.cross(way, [0, 1, 0] if abs(way[1]) < .9 else [1, 0, 0])
    a /= np.linalg.norm(a)
    b = np.cross(way, a)
    t = np.arange(sides) * 2 * np.pi / sides
    ring = np.cos(t)[:, None] * a + np.sin(t)[:, None] * b
    pos = np.concatenate([foot + ring * r0, top + ring * r1])
    k = np.arange(sides)
    j = (k + 1) % sides
    tris = np.concatenate([np.stack([k, j, k + sides], 1), np.stack([j, j + sides, k + sides], 1)])
    n = np.concatenate([ring, ring])
    if ((-np.cross(pos[tris[:, 1]] - pos[tris[:, 0]], pos[tris[:, 2]] - pos[tris[:, 0]])) * n[tris].sum(1)).sum() < 0:
        tris = tris[:, [0, 2, 1]]
    row = {'brown': 0, 'pale': 1, 'grey': 2}[shade]
    uv = patch('bark', np.tile(np.abs(k / sides * 2 - 1), 2), (row + .12 + .76 * np.repeat([1, 0], sides)) / 3)
    return dict(pos=pos, normal=n, open=np.repeat([.8, .45], sides), uv=uv, tris=tris)


def blades(paint, count, high, wide, salt, u=(0, 1), droop=.5):
    """A clump of grass: narrow blades that lean out of one foot, their light that of the ground."""
    luck = np.random.default_rng(salt)
    pos, uv, tris = [], [], []
    for k in range(count):
        a, h = 2.4 * k + luck.uniform(0, .8), high * luck.uniform(.6, 1)
        out = np.array([np.cos(a), np.sin(a), 0])
        side = np.array([-out[1], out[0], 0]) * wide * .5
        foot = out * luck.uniform(.1, .5)
        lean = droop * h * luck.uniform(.5, 1.1)
        n = len(pos)
        pos += [foot - side, foot + side, foot + out * lean + [0, 0, h]]
        x = u[0] + (u[1] - u[0]) * luck.uniform(.1, .9)
        uv += [(x - .04, 1), (x + .04, 1), (x, 0)]
        tris += [(n, n + 1, n + 2)]
    pos, tris, uv = np.array(pos), np.array(tris), np.array(uv)
    a, b, c = (pos[tris[:, k]] for k in range(3))
    turn = -np.cross(b - a, c - a)[:, 2] < 0
    tris[turn] = tris[turn][:, [0, 2, 1]]
    n = np.tile([0., 0, 1], (len(pos), 1))
    extra = np.zeros((len(pos), 4), 'u1')
    extra[:, 2] = np.tile([150, 150, 20], count)
    return dict(pos=pos, normal=n, open=np.ones(len(pos)), uv=patch(paint, uv[:, 0], uv[:, 1]), tris=tris, extra=extra)


def stones(salt, count, wide, cut=1):
    """A few low stones, half in the ground: flat enough that nobody takes them for a deposit."""
    luck = np.random.default_rng(salt)
    all_ = []
    for k in range(count):
        d, tris = ball(cut)
        tris = tris[:, [0, 2, 1]]
        r = wide * (1 if k == 0 else luck.uniform(.25, .6))
        a = luck.uniform(0, 6.28)
        at = np.array([np.cos(a), np.sin(a), 0]) * (0 if k == 0 else wide * luck.uniform(1, 1.9))
        size = np.array([r, r * luck.uniform(.6, .85), r * luck.uniform(.42, .55)])
        p = d * size * (1 + .42 * swell(d * 1.3 + 9 * k, salt + k))[:, None]
        # Broken faces: whatever stands out past a few planes is cut off.
        for _ in range(4):
            w = luck.normal(size=3)
            w /= np.linalg.norm(w)
            over = np.maximum((p / size) @ w - .74, 0)
            p -= over[:, None] * w * size
        c, s = np.cos(a), np.sin(a)
        p = p @ np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]]) + at + [0, 0, .06 * r]
        # Each face has corners of its own, so that edges are edges.
        flat = p[tris].reshape(-1, 3)
        order = np.arange(len(flat)).reshape(-1, 3)
        keep = p[tris][:, :, 2].max(1) > -.05
        order = order[keep]
        used = np.unique(order)
        new = np.zeros(len(flat), int)
        new[used] = np.arange(len(used))
        soft = faced(p, tris)[tris].reshape(-1, 3)
        n = faced(flat, np.arange(len(flat)).reshape(-1, 3)) * .75 + soft * .25
        flat, n = flat[used], n[used] / np.linalg.norm(n[used], axis=1, keepdims=True)
        u = (np.arctan2(flat[:, 1] - at[1], flat[:, 0] - at[0]) / np.pi * .5 + .5) * .8 + .1
        extra = np.zeros((len(flat), 4), 'u1')
        # The earth has crept up their feet.
        extra[:, 2] = np.clip(1 - flat[:, 2] / (.3 * r), 0, 1) * 230
        all_.append(dict(pos=flat, normal=n, open=np.clip(.55 + flat[:, 2] / r, .5, 1), uv=patch('stone', u, np.clip(1 - flat[:, 2] / (.6 * wide), .05, .95)), tris=new[order], extra=extra))
    return join(*all_)


def join(*parts):
    n, tris = 0, []
    for p in parts:
        tris.append(p['tris'] + n)
        n += len(p['pos'])
        p.setdefault('extra', np.zeros((len(p['pos']), 4), 'u1'))
    out = {k: np.concatenate([p[k] for p in parts]) for k in ('pos', 'normal', 'open', 'uv', 'extra')}
    return out | {'tris': np.concatenate(tris)}


def palm(fine):
    tip = np.array([0.85, 0.25, 13.2])
    trunk = stem([0, 0, -0.3], tip, 0.48, 0.28, 5 if fine else 3)
    parts = [trunk]
    for k in range(13 if fine else 9):
        angle = 2.4 * k
        d = np.array([np.cos(angle), np.sin(angle), 0])
        side = np.array([-d[1], d[0], 0])
        length = 5.6 - 0.15 * k
        rise = 1.55 + 0.18 * k

        def p(t, w):
            return (
                tip + d * length * t + side * w + [0, 0, rise * 2 * t - (rise + 2.7 - 0.41 * k) * t * t - 0.35 * abs(w)]
            )

        v = [p(0, 0), p(0.44, -0.92), p(0.44, 0.92), p(1, 0)]
        tri = [[0, 1, 2], [1, 3, 2]]
        if fine:
            v += [p(0.72, -0.74), p(0.72, 0.74), p(0.44, 0), p(0.72, 0)]
            tri = [[0, 1, 6], [0, 6, 2], [1, 4, 6], [6, 4, 7], [6, 7, 5], [2, 6, 5], [4, 3, 7], [7, 3, 5]]
        v = np.array(v)
        tri = np.array(tri)[:, ::-1]
        parts.append(
            dict(
                pos=v,
                normal=faced(v, tri),
                open=np.clip(0.8 + 0.055 * (v[:, 2] - 13), 0.44, 1),
                uv=patch("lime", 0.5 + 0.43 * ((v - tip) @ side), (v - tip) @ d / length),
                tris=tri,
            )
        )
    return join(*parts)


def trees():
    """Every new model, near and far copy."""
    out = {}
    def two(name, near, far):
        out[name] = [near, far]
    # A poplar or a birch: tall and narrow, on a pale stem.
    lobes = [((0, 0, 5.4), (1.9, 1.8, 2.7)), ((.5, .2, 8.4), (2.2, 2.1, 3.1)), ((-.4, -.3, 11.2), (1.8, 1.7, 3.)), ((.1, .1, 13.6), (1.1, 1.1, 2.1))]
    two('poplar', join(crown(lobes, 'poplar', 4, 3, .2), stem((0, 0, -.3), (0, 0, 4.4), .42, .3, 5, 'pale')),
        join(crown(lobes, 'poplar', 1, 3, .05), stem((0, 0, -.3), (0, 0, 4.4), .42, .3, 3, 'pale')))
    # A pine with a bare stem and a flat top.
    lobes = [((-1.8, .6, 9.2), (2.9, 2.7, 1.45)), ((1.9, -.8, 9.9), (2.9, 2.6, 1.5)), ((.3, 1.7, 10.6), (2.5, 2.3, 1.35)), ((0, -1.6, 9.), (2.3, 2.1, 1.2))]
    trunk = lambda n: [stem((.5, 0, -.3), (-.3, .2, 5.6), .5, .36, n), stem((-.3, .2, 5.5), (.4, 0, 9.3), .36, .2, n)]
    two('pine', join(crown(lobes, 'pine', 4, 11, .2, .3), *trunk(5), stem((-.2, .2, 6.2), (-2.1, .7, 8.6), .22, .12, 4)), join(crown(lobes, 'pine', 1, 11, .05, .3), *trunk(3)))
    # An olive: low, wide and in two.
    lobes = [((-1.6, .3, 4.2), (2.5, 2.3, 1.9)), ((1.7, -.5, 4.7), (2.4, 2.3, 2.)), ((.2, 1.1, 5.6), (1.8, 1.7, 1.4)), ((.4, -1.7, 3.9), (1.7, 1.5, 1.3))]
    two('olive', join(crown(lobes, 'olive', 4, 23, .22), stem((.2, 0, -.3), (-1., .2, 3.1), .55, .3, 5, 'grey'), stem((.2, 0, .5), (1.3, -.3, 3.2), .4, .22, 4, 'grey')),
        join(crown(lobes, 'olive', 1, 23, .05), stem((.1, 0, -.3), (0, 0, 3.1), .55, .3, 3, 'grey')))
    # A spruce in tiers, taller and thinner than the pack's firs.
    def spruce(n, cut):
        tiers = [((0, 0, 2.9), (3.1, 3., 1.5)), ((.2, 0, 5.4), (2.7, 2.7, 1.6)), ((-.1, .1, 8.), (2.2, 2.2, 1.6)), ((.1, 0, 10.6), (1.65, 1.65, 1.6)), ((0, 0, 13.), (1.1, 1.1, 1.6)), ((0, 0, 15.2), (.55, .55, 1.5))]
        parts = []
        for k, (c, r) in enumerate(tiers[::1 if n else 2]):
            sides = 8 if n else 5
            t = np.arange(sides) * 2 * np.pi / sides + .5 * k
            wave = 1 + .16 * np.cos(np.arange(sides) * np.pi) if n else np.ones(sides)
            rx = r[0] * wave * (1 if n else 1.15)
            low, top = c[2] - .55 * r[2], c[2] + (1.5 if n else 2.9) * r[2]
            pos = np.concatenate([np.stack([c[0] + np.cos(t) * rx, c[1] + np.sin(t) * rx, low - .32 * (wave - 1) * r[0]], 1), [[c[0], c[1], top]]])
            tris = np.array([(j, (j + 1) % sides, sides) for j in range(sides)])
            tris = np.concatenate([tris[:, [1, 0, 2]]])
            out_ = np.stack([np.cos(t) * .85, np.sin(t) * .85, np.full(sides, .5)], 1)
            nrm = np.concatenate([out_, [[0, 0, 1.]]])
            nrm /= np.linalg.norm(nrm, axis=1, keepdims=True)
            u = np.concatenate([np.abs(((t / np.pi) % 2) - 1), [.5]])
            v = np.concatenate([np.full(sides, min(.97, 1 - (low - 1) / 17)), [max(.03, 1 - top / 17.6)]])
            parts.append(dict(pos=pos, normal=nrm, open=np.concatenate([np.full(sides, .85), [.5 if k < len(tiers) - 1 else 1]]), uv=patch('spruce', u, v), tris=tris))
        return join(*parts, stem((0, 0, -.3), (0, 0, 2.8), .45, .35, 5 if n else 3))
    two('spruce', spruce(1, 0), spruce(0, 0))
    # A great spreading lime or elm, the tallest of the leafy trees.
    lobes = [((-2.6, .4, 7.2), (3.3, 3.1, 2.9)), ((2.7, -.9, 7.8), (3.2, 3., 3.)), ((.3, 2.5, 8.6), (3., 2.8, 2.8)), ((0, -2.3, 7.), (2.9, 2.7, 2.6)), ((.2, .1, 11.), (3., 2.9, 2.9))]
    two('lime', join(crown(lobes, 'lime', 4, 31, .2), stem((0, 0, -.3), (0, 0, 5.2), .75, .5)), join(crown(lobes, 'lime', 1, 31, .05), stem((0, 0, -.3), (0, 0, 5.2), .75, .5, 3)))
    # A young tree, and a dead one.
    lobes = [((0, 0, 3.4), (1.5, 1.4, 1.6)), ((.3, .2, 4.8), (1.2, 1.1, 1.3))]
    two('young', join(crown(lobes, 'lime', 2, 41, .2), stem((0, 0, -.2), (0, 0, 2.3), .2, .14, 4)), join(crown(lobes, 'lime', 1, 41, .05), stem((0, 0, -.2), (0, 0, 2.3), .2, .14, 3)))
    bare = lambda n: join(stem((0, 0, -.3), (.3, .1, 4.6), .5, .32, n, 'grey'), stem((.3, .1, 4.4), (-.3, .3, 8.6), .32, .07, n, 'grey'), stem((.25, .1, 3.8), (2.3, -.7, 6.7), .22, .05, n, 'grey'),
                          stem((.2, .1, 5.2), (-1.9, .9, 7.4), .2, .05, n, 'grey'), stem((0, .2, 6.6), (.9, 1.3, 8.3), .13, .04, n, 'grey'))
    two('snag', bare(5), bare(3))
    # Shrubs.
    lobes = [((-.6, .1, .7), (1.2, 1.1, 1.05)), ((.7, -.2, .8), (1.15, 1.1, 1.2)), ((.1, .7, .6), (1.1, 1., .95)), ((.1, -.7, .5), (1.1, .9, .8))]
    two('shrubA', crown(lobes, 'poplar', 2, 51, .3, .55), crown(lobes, 'poplar', 1, 51, .1, .55))
    lobes = [((-.9, 0, .45), (1.2, 1.1, .72)), ((.2, .5, .6), (1.3, 1.1, .85)), ((1., -.3, .4), (1.1, 1., .65)), ((.1, -.8, .4), (1.1, .9, .6))]
    two('shrubB', crown(lobes, 'lime', 2, 61, .3, .55), crown(lobes, 'lime', 1, 61, .1, .55))
    # Tall dry grass, and stones.
    for name, n, high, wide, salt in (('strawA', 14, 2.5, .3, 5), ('strawB', 10, 1.9, .34, 8)):
        two(name, blades('straw', n, high, wide, salt), blades('straw', n // 2, high, 2 * wide, salt))
    for name, n, wide, salt in (('stonesA', 4, 1.15, 13), ('stonesB', 3, .85, 29), ('stonesC', 6, .62, 37)):
        two(name, stones(salt, n, wide), stones(salt, 1, wide * 1.15))
    two("palm", palm(True), palm(False))
    return out


def dabs(sheet, box):
    """The brush of the first trees' own leaves, about 1."""
    x, y = box
    # Half as large again as the patch, for crowns that are small on it.
    own = sheet.crop((x, y, x + WIDE * 3 // 2, y + TALL * 3 // 2)).resize((WIDE, TALL), Image.Resampling.LANCZOS)
    own = np.asarray(own, float).mean(2)
    return own / own.mean()


def painted(sheet):
    """The sheet with the new patches on its free strip."""
    out = np.asarray(sheet, float).copy()
    y, x = np.mgrid[0:TALL, 0:WIDE]
    down = y / TALL
    leaf = dabs(sheet, (440, 60))
    needle = dabs(sheet, (460, 370))
    luck = np.random.default_rng(1)
    def lay(name, rgb):
        k = PATCHES.index(name)
        out[TOP:TOP + TALL, k * WIDE:(k + 1) * WIDE] = np.clip(rgb, 0, 255)
    def leaves(top, low, brush, force):
        c = np.array(top) + (np.array(low) - top) * down[..., None] ** 1.2
        d = np.clip(1 + force * (brush - 1), .45, 1.8)[..., None]
        # Pale dabs lean to yellow and dark ones to blue, as the painter mixed them.
        return c * d * np.stack([1 + .10 * (d[..., 0] - 1), np.ones_like(down), 1 - .25 * (d[..., 0] - 1)], 2)
    lay('poplar', leaves((132, 143, 92), (124, 136, 86), leaf, 1.))
    lay('pine', leaves((92, 111, 78), (84, 103, 74), leaf, 1.1))
    lay('olive', leaves((130, 136, 106), (120, 127, 98), leaf, .95))
    lay('spruce', leaves((106, 126, 102), (62, 82, 72), needle, 1.3))
    lay('lime', leaves((112, 128, 78), (104, 120, 74), leaf, 1.05))
    streak = luck.uniform(.82, 1.18, WIDE)[None, :, None]
    lay('straw', (np.array([222, 200, 140]) + (np.array([166, 146, 92]) - [222, 200, 140]) * down[..., None]) * streak)
    p = np.stack([x.ravel(), y.ravel(), 0 * x.ravel()], 1).astype(float)
    n = (.5 * swell(p / 22, 3) + .32 * swell(p / 9, 4) + .22 * swell(p / 3.5, 5)).reshape(TALL, WIDE)
    lichen = np.clip((swell(p / 13, 9).reshape(TALL, WIDE) - .12) * 6, 0, 1)[..., None]
    rock = np.array([164, 157, 140]) * (1 + .75 * n)[..., None]
    lay('stone', rock * (1 - .35 * lichen) + np.array([150, 150, 104]) * .35 * lichen)
    grain = (.5 * swell(p * [1 / 3, 1 / 26, 1], 6) + .4 * swell(p * [1 / 7, 1 / 40, 1], 7)).reshape(TALL, WIDE)[..., None]
    tone = np.array([[104, 84, 62], [196, 188, 168], [134, 122, 104]])[np.minimum(y * 3 // TALL, 2)]
    bark = tone * (1 + .9 * grain)
    scar = (swell(p * [1 / 9, 1 / 3, 1], 8).reshape(TALL, WIDE) > .24) & (y * 3 // TALL == 1)
    lay('bark', np.where(scar[..., None], [92, 84, 74], bark))
    return Image.fromarray(out.round().astype('u1'))


if __name__ == '__main__':
    first, sheet = old()
    pack(OUT, first | trees(), painted(sheet))
