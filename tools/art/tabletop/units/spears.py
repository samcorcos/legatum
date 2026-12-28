"""Rebuild the Legionary, the Phalangite and the Spartan Hoplite from their packs as first shipped.

    python3 tools/art/tabletop/units/spears.py [--out DIR] [unit ...]     write the packs
    python3 tools/art/tabletop/units/spears.py --check                    make them again and compare

It needs NumPy, Pillow and the repository's history. The bodies, their bones and their clips come from the pack at SOURCE. What was
rough on them (armour, helmets, skirts, greaves, crest and weapons) is left out and made new here, as smooth skins over the old
shape, each with its own clean patch of the sheet. Units are map units: x east, y south, z up; a soldier fights towards +y.
Same bytes with NumPy 1.26 and Pillow 10.2."""
import argparse, hashlib, io, json, subprocess, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/art/tabletop'))
from idle import joints, made  # noqa: E402

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
SHEET, OLD = np.array([1536, 1280]), np.array([1536, 1024])
FREE = [(1282, 514, 252, 508), (2, 1026, 1532, 252)]  # x, y, width, height of what the old sheet leaves empty
CHEST, SKIRT = [1, 2, 3, 4, 7, 13], [1, 10, 16]
STEEL, BRASS, BRONZE = (160, 164, 172), (186, 134, 54), (168, 121, 54)
LINEN, RED, CRIMSON = (214, 197, 160), (166, 34, 28), (126, 19, 18)
LEATHER, WOOD, IRON, SKIN = (112, 66, 38), (150, 92, 48), (150, 152, 158), (198, 134, 90)


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def bump(x, at, wide):
    return np.exp(-((x - at) / wide) ** 2)


# --- Reading a pack ----------------------------------------------------------------


class Mesh:
    def __init__(self, v, f, h):
        self.v, self.f, self.h = v.copy(), f.copy(), h.copy()

    def pick(self, triangles):
        used, f = np.unique(self.f[triangles], return_inverse=True)
        return Mesh(self.v[used], f.reshape(-1, 3), self.h[used])

    def bones(self):
        return set(self.h[np.arange(len(self.h)), self.h[:, 4:].argmax(1)].tolist())


def islands(mesh):
    """The joined parts. Corners at one place count as one."""
    g = np.unique(mesh.v['p'].round(4), axis=0, return_inverse=True)[1].ravel()
    f, label = g[mesh.f], np.arange(g.max() + 1)
    while True:
        low = label.copy()
        np.minimum.at(low, f, label[f].min(1, keepdims=True).repeat(3, 1))
        low = low[low]
        if (low == label).all():
            break
        label = low
    of = label[f[:, 0]]
    return [mesh.pick(of == j) for j in np.unique(of)]


def read(unit_):
    def git(file):
        return subprocess.check_output(['git', 'show', f'{SOURCE}:assets/tabletop/unit-{unit_}/{file}'], cwd=ROOT)

    m = json.loads(git('manifest.json'))
    v, f = np.frombuffer(git('mesh.v'), CORNER), np.frombuffer(git('mesh.i'), '<u2').astype(int)
    h = np.frombuffer(git('skin.v'), 'u1').reshape(-1, 8)
    levels = []
    for row in m['models'][unit_]['levels']:
        (a, n), (b, k) = row['corners'], row['indices']
        levels.append(islands(Mesh(v[a:a + n], f[b:b + k].reshape(-1, 3), h[a:a + n])))
    poses = np.frombuffer(git('poses.f32'), '<f4').reshape(-1, m['bones'], 3, 4).astype(float)
    return m, levels, poses, np.asarray(Image.open(io.BytesIO(git('paint.webp'))).convert('RGB')).astype(float)


def points(meshes, many=9):
    """Places spread over some parts, with the shares of the bones there."""
    s = np.array([(i, j, many - i - j) for i in range(many + 1) for j in range(many + 1 - i)]) / many
    return np.concatenate([(s @ m.v['p'][m.f].astype(float)).reshape(-1, 3) for m in meshes])


# --- Making parts ------------------------------------------------------------------


class Sheet:
    """New patches of paint. Each is named once and used by all three levels."""

    def __init__(self, old):
        self.rgb = np.zeros((SHEET[1], SHEET[0], 3))
        self.rgb[:] = (120, 100, 78)
        self.rgb[:OLD[1]] = old
        self.done = np.zeros(old.shape[:2], bool)
        self.free = list(FREE)
        self.boxes = {}

    def patch(self, name, w, h, paint):
        """`paint` takes u and v from 0 to 1, and gives colours."""
        if name not in self.boxes:
            fits = [(min(q[2] - w, q[3] - h), k) for k, q in enumerate(self.free) if w <= q[2] and h <= q[3]]
            if not fits:
                raise SystemExit(f'no room for {name}')
            x, y, wide, high = self.free.pop(min(fits)[1])
            if wide - w > high - h:
                self.free += [(x + w, y, wide - w, high), (x, y + h, w, high - h)]
            else:
                self.free += [(x, y + h, wide, high - h), (x + w, y, wide - w, h)]
            v, u = np.mgrid[0:h, 0:w].astype(float)
            u, v = np.clip((u - 3.5) / (w - 8), 0, 1), np.clip((v - 3.5) / (h - 8), 0, 1)
            self.rgb[y:y + h, x:x + w] = np.clip(paint(u, v), 0, 255)
            self.boxes[name] = x, y, w, h
        return self.boxes[name]


def grid(P, box, us=None, vs=None, inside=None, open_=112, flip=False, gloss=0):
    """A skin over a grid of places, rows by columns, its paint from a patch. It faces away from `inside`."""
    P = np.asarray(P, float)
    r, c = P.shape[:2]
    us, vs = np.linspace(0, 1, c) if us is None else us, np.linspace(0, 1, r) if vs is None else vs
    v = np.zeros(r * c, CORNER)
    v['p'] = P.reshape(-1, 3)
    x, y, w, h = box
    u, q = np.meshgrid(us, vs)
    v['uv'] = np.rint(np.stack([x + 4 + u.ravel() * (w - 8), y + 4 + q.ravel() * (h - 8)], 1) / SHEET * 65535)
    j = np.arange(r * c).reshape(r, c)
    a, b, d, e = j[:-1, :-1].ravel(), j[:-1, 1:].ravel(), j[1:, :-1].ravel(), j[1:, 1:].ravel()
    f = np.concatenate([np.stack([a, b, d], 1), np.stack([b, e, d], 1)])
    p = v['p'].astype(float).round(4)
    n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    keep = np.linalg.norm(n, axis=1) > 1e-6
    f, n = f[keep], n[keep]
    g = np.unique(p, axis=0, return_inverse=True)[1].ravel()
    total = np.zeros((g.max() + 1, 3))
    for k in range(3):
        np.add.at(total, g[f[:, k]], n)
    n = unit(total[g])
    away = p - (p.mean(0) if inside is None else np.asarray(inside).reshape(-1, 3)[0 if np.size(inside) == 3 else slice(None)])
    if ((n * away).sum() < 0) != flip:
        n = -n
    else:
        f = f[:, ::-1]  # In these axes a triangle's cross product points inward.
    v['n'][:, :3] = np.rint(127 * n)
    v['n'][:, 3] = np.broadcast_to(np.asarray(open_, float).reshape(-1, 1) if np.ndim(open_) else open_, (r, c)).ravel()
    v['extra'][:, 1] = gloss
    return Mesh(v, f, np.zeros((len(v), 8), 'u1')).pick(slice(None))


def held(mesh, bone):
    mesh.h[:], mesh.h[:, 0], mesh.h[:, 4] = 0, bone, 255
    return mesh


def hang(mesh, donors, near=8):
    """Hang a new part on the bones of the old corners next to it."""
    p = np.concatenate([d.v['p'] for d in donors]).astype(float)
    h = np.concatenate([d.h for d in donors])
    full = np.zeros((len(p), 32))
    for k in range(4):
        np.add.at(full, (np.arange(len(p)), h[:, k]), h[:, 4 + k] / 255)
    d = np.sqrt(((mesh.v['p'][:, None].astype(float) - p[None]) ** 2).sum(-1)).round(4)
    who = np.argsort(d, 1, kind='stable')[:, :near]
    w = 1 / (np.take_along_axis(d, who, 1) + .25) ** 2
    s = (full[who] * w[..., None]).sum(1) / w.sum(1, keepdims=True)
    best = np.argsort(-s.round(6), 1, kind='stable')[:, :4]
    s = np.take_along_axis(s, best, 1)
    s = np.floor(255 * s / s.sum(1, keepdims=True))
    s[:, 0] += 255 - s.sum(1)
    mesh.h[:, :4], mesh.h[:, 4:] = np.where(s > 0, best, 0), s
    return mesh


def frame(front, side=0., ahead=0.):
    """Places from (to his left, ahead, up). `front` is which way he looks, `side` and `ahead` where his middle lies."""
    f = np.array([*front, 0.]) / np.hypot(*front)
    s = np.array([f[1], -f[0], 0])
    return lambda x, y, z: np.multiply.outer(x + side, s) + np.multiply.outer(y + ahead, f) + np.multiply.outer(z, [0, 0, 1.])


def shell(at, rows, n, power=2.3):
    """A closed skin round an upright middle from rows of (height, half width, ahead, behind). Column 0 is his back."""
    a = np.linspace(-np.pi, np.pi, n + 1)
    a[-1] = -np.pi
    c, s = np.cos(a), np.sin(a)
    bulge = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power)
    out = []
    for z, wide, front, back in rows:
        mid = (front - back) / 2
        out.append(at(wide * s * bulge, mid + (front + back) / 2 * c * bulge, np.full(n + 1, z)))
    return np.array(out)


def between(rows, z):
    """The rows' own numbers at other heights."""
    r = np.array(rows, float)
    r = r[np.argsort(r[:, 0])]
    return np.array([[x, *(np.interp(x, r[:, 0], r[:, k]) for k in range(1, r.shape[1]))] for x in z])


def tube(points_, radii, sides, box, turn=0., us=None):
    """A round or cornered rod along a line of places, closed at both ends. Its length runs down the patch."""
    p, r = np.asarray(points_, float), np.asarray(radii, float)
    way = unit(p[-1] - p[0])
    x = unit(np.cross(way, [0, 0, 1.] if abs(way[2]) < .9 else [0, 1., 0]))
    y = np.cross(way, x)
    a = np.linspace(0, 2 * np.pi, sides + 1) + turn
    a[-1] = a[0]
    r = r if r.ndim == 2 else np.stack([r, r], 1)
    ring = p[:, None] + r[:, :1, None] * np.cos(a)[None, :, None] * x + r[:, 1:, None] * np.sin(a)[None, :, None] * y
    along = np.linalg.norm(p - p[0], axis=1)
    return grid(ring, box, us=us, vs=along / along[-1], inside=np.repeat(p, sides + 1, 0), open_=122)


# --- Paint -------------------------------------------------------------------------


def noise(seed, shape, cells):
    rng = np.random.default_rng(seed)
    small = rng.random((cells[0] + 1, cells[1] + 1))
    small[:, -1] = small[:, 0]
    y, x = (np.linspace(0, c - 1e-6, s) for c, s in zip(cells, shape))
    i, j = y.astype(int), x.astype(int)
    s, t = (y - i)[:, None], (x - j)[None]
    s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
    return ((small[i][:, j] * (1 - t) + small[i][:, j + 1] * t) * (1 - s) +
            (small[i + 1][:, j] * (1 - t) + small[i + 1][:, j + 1] * t) * s)


def tone(colour, light):
    """A paint made lighter towards white and darker towards its own deep shade."""
    c, k = np.array(colour, float), np.asarray(light, float)[..., None]
    return np.where(k > 1, c + (255 - c) * (1 - np.exp(-(k - 1) * .9)), c * np.maximum(k, 0) ** np.array([.92, 1.04, 1.1]))


def mix(a, b, t):
    t = np.asarray(t, float)[..., None]
    return a * (1 - t) + np.asarray(b, float) * t


def metal(colour, seed, wear=.12):
    """Worn metal: lit from above, with soft blotches."""
    def paint(u, v):
        n = noise(seed, u.shape, (6, 8)) * .6 + noise(seed + 1, u.shape, (22, 30)) * .4
        return tone(colour, 1.2 - .42 * v + wear * 3 * (n - .5))
    return paint


def plates(edges, middle=True, seed=3, rivets=0):
    """Steel bands, one over the next: bright along the top, dark where the band above ends."""
    def paint(u, v):
        n = noise(seed, u.shape, (5, 12)) * .5 + noise(seed + 1, u.shape, (18, 70)) * .5
        k = np.clip(np.searchsorted(edges, v.ravel(), 'right').reshape(v.shape) - 1, 0, len(edges) - 2)
        low, high = np.array(edges)[k], np.array(edges)[k + 1]
        t = (v - low) / (high - low)
        light = 1.2 - .5 * t + .42 * bump(t, .84, .08) - .75 * bump(t, 1., .08) - .5 * bump(t, 0, .13) + .3 * (n - .5)
        out = tone(STEEL, light)
        if middle:  # Buckles down the front, and a seam behind.
            out = mix(out, tone(STEEL, .3), bump(u, .5, .0035))
            for q in (.472, .528):
                out = mix(out, tone(BRASS, 1.05 - .5 * np.abs(t - .5)), (np.abs(u - q) < .011) & (np.abs(t - .5) < .25))
            out = mix(out, tone(LEATHER, .8), (np.abs(u - .5) < .018) & (np.abs(t - .5) < .1))
        if rivets:
            d = np.hypot((u * rivets % 1 - .5) * .9, (t - .45) * 1.)
            out = mix(out, tone(BRASS, 1.25 - d), smooth(d, .15, .10))
        return out
    return paint


def cloth(colour, folds, seed, hem=0, band=None, soft=1.):
    """Hanging cloth, each fold light on its crest and deep between."""
    def paint(u, v):
        n = noise(seed, u.shape, (3, 24)) * .6 + noise(seed + 1, u.shape, (12, 60)) * .4
        fold = .5 + .5 * np.cos(2 * np.pi * folds * u)
        out = tone(colour, 1 - soft * (.5 - .3 * v - .42 * fold ** .8) + .16 * (n - .5))
        if hem:
            out = mix(out, tone(band or colour, .75 + .3 * fold), np.abs(v - .9) < hem)
        return out
    return paint


def strips(many, colour, tip, gap, seed, start=.7):
    """Stiff strips side by side, with a stud and a metal end."""
    def paint(u, v):
        t = u * many % 1
        edge = np.minimum(t, 1 - t)
        n = noise(seed, u.shape, (8, many)) * .5 + noise(seed + 1, u.shape, (30, many * 5)) * .5
        out = tone(colour, .86 + .22 * smooth(edge, .06, .3) + .18 * (n - .5) + .1 * v - .35 * bump(v, 0, .12))
        end = smooth(v, start, start + .03)
        out = mix(out, tone(tip, 1.12 - .5 * np.abs(v - .82) + .14 * (n - .5)), end)
        out = mix(out, tone(tip, .5), bump(v, start + .01, .014))
        stud = np.hypot(t - .5, (v - start + .2) * 2.)
        out = mix(out, tone(tip, 1.2 - 1.8 * stud), smooth(stud, .15, .11))
        return mix(out, tone(gap, .34), smooth(edge, .075, .045))
    return paint


def leather(seed, colour=LEATHER, studs=0):
    def paint(u, v):
        n = noise(seed, u.shape, (4, 30)) * .5 + noise(seed + 1, u.shape, (9, 80)) * .5
        out = tone(colour, 1. + .22 * (n - .5) - .4 * bump(v, 0, .12) - .5 * bump(v, 1, .12) + .15 * bump(v, .2, .08))
        if studs:
            d = np.hypot((u * studs % 1 - .5) * 1.6, (v - .5) * 1.4)
            out = mix(out, tone(BRASS, 1.2 - .9 * d), smooth(d, .34, .27))
        return out
    return paint


def rod(bands, seed):
    """A shaft: (share of the length where it starts, colour), grain along it."""
    def paint(u, v):
        n = noise(seed, u.shape, (14, 9)) * .4 + noise(seed + 1, u.shape, (5, 18)) * .6
        out = np.zeros((*u.shape, 3))
        for start, colour in bands:
            out[v >= start] = tone(colour, 1. + .26 * (n - .5))[v >= start]
        for start, _ in bands[1:]:
            out = mix(out, out * .5, bump(v, start, .004))
        return out
    return paint


# --- The three soldiers' kit --------------------------------------------------------


def torso(at, rows, level, sheet, name, w, h, paint, edges=None):
    """The chest and back, neck to hips. With `edges` each band stands a little over the next."""
    top, low = max(r[0] for r in rows), min(r[0] for r in rows)
    n = [26, 16, 10][level]
    if edges is None or level == 2:
        v = np.linspace(0, 1, [8, 6, 5][level])
        out = between(rows, top + (low - top) * v)
    else:
        v, lift = [], []
        for a, b in zip(edges, edges[1:]):
            v += [a + .004, b - .004]
            lift += [-.04, .17]
        v[0], v[-1] = 0, 1
        out = between(rows, top + (low - top) * np.array(v))
        out[:, 1:] += np.array(lift)[:, None]
    return grid(shell(at, out, n), sheet.patch(name, w, h, paint), vs=v, inside=at(0., 0., (top + low) / 2), gloss=90 if edges else 0)


def over_shoulder(at, left, spans, depth, drop, reach, level, box, paint_rows, lift=.16, bend=0):
    """Bands that lie over a shoulder from chest to back. Each span runs outward from share a to share b of the shoulder."""
    out = []
    x0, x1, z0, z1, ahead = reach
    for k, (a, b) in enumerate(spans):
        rows = []
        for t, up in ((a, .02), (b, lift)) if level < 2 else ((a, 0), (b, .1)):
            f = np.radians(np.linspace(-1, 1, [11, 7, 5][level]) * (96 - bend * t))
            x = x0 + (x1 - x0) * t
            z = z0 + (z1 - z0) * t ** 1.7
            d, h = depth[0] + (depth[1] - depth[0]) * t + up, drop[0] + (drop[1] - drop[0]) * t
            spread = np.sin(f) * (np.abs(np.sin(f)) ** 2 + np.abs(np.cos(f)) ** 2.6) ** -.2
            rows.append(at(left * (x + .10 * (1 - np.cos(f))), ahead + d * spread, z + up - h * (1 - np.cos(f))))
        out.append(grid(np.array(rows), box, vs=paint_rows[k], inside=at(left * (x0 * .4 + x1 * .3), ahead, z1 - 3.), gloss=90 if bend else 0))
    return out


def skirt(at, rows, level, box, folds, deep, columns, legs, room=.3):
    """Cloth or strips from waist to thigh. `deep` is how far each fold stands out. It hangs over
    whatever of the legs would come through it."""
    n = columns[level]
    a = np.linspace(0, 1, n + 1)
    P = shell(at, rows if level < 2 else [rows[0], rows[-1]], n, 2.15)
    mid = at(0., 0., 0.) * [1, 1, 0]
    way = unit((P - mid) * [1, 1, 0])
    out = np.linalg.norm((P - mid)[..., :2], axis=2)[:, :-1]
    under = points(legs, 12) - mid
    angle, reach = np.arctan2(under[:, 0], under[:, 1]), np.hypot(under[:, 0], under[:, 1])
    own = np.arctan2(way[..., 0], way[..., 1])[:, :-1]
    most = out.copy()
    for i, k in np.ndindex(out.shape):
        near = (np.abs(np.angle(np.exp(1j * (angle - own[i, k])))) < max(.16, 3.6 / n)) & (np.abs(under[:, 2] - P[i, k, 2]) < 1.1)
        if near.any():
            most[i, k] = max(out[i, k], reach[near].max() + room + abs(deep))
    push = np.maximum.accumulate(most - out, 0)
    for _ in range(max(n // 16, 1)):
        push = np.maximum(push, (np.roll(push, 1, 1) + np.roll(push, -1, 1)) / 2 * .97)
    push = np.c_[push, push[:, 0]]
    P = P + way * push[..., None]
    wave = np.cos(2 * np.pi * folds * a) if n >= 3 * folds else np.zeros(n + 1)
    share = np.linspace(.25, 1, len(P))[:, None]
    P = P + way * (deep * share * wave)[..., None]
    return grid(P, box, inside=at(0., 0., rows[0][0]))


def dome(at, level, hem, box, wide, front, back, top, crown, flare=0.):
    """A helmet's bowl. `hem` gives the height of its edge for the share of the way from his brow (0) to his nape (1)."""
    n = [24, 14, 9][level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    a[-1] = -np.pi
    behind = np.abs(np.abs(a) - np.pi) / np.pi  # 1 at the brow here, for column 0 is the nape.
    edge = np.array([hem(1 - b) for b in behind])
    P, steps = [], np.linspace(0, 1, [8, 5, 4][level])
    for t in steps:
        z = top + (edge - top) * t
        q = np.clip((z - crown) / (top - crown), 0, 1)
        r = np.sqrt(np.maximum(1 - q ** 2.2, 0)) if t else np.zeros(n + 1)
        y = np.where(np.cos(a) > 0, front, back) * np.cos(a) * r
        out = flare * smooth(t, .78, 1) * smooth(1 - behind, .45, .9)
        P.append(at(wide * np.sin(a) * r * (1 + .10 * out / max(flare, 1)), y - out, z))
    return grid(np.array(P), box, vs=steps, inside=at(0., 0., crown), open_=120, gloss=120)


def cheek(at, left, level, box, rows):
    """A hinged guard over the cheek: rows of (height, out, behind, ahead, how far its front edge turns in)."""
    if level == 2:
        rows = [rows[0], rows[-1]]
    P = [at(left * np.array([x, x + .12, x - turn]), np.array([a, (a + b) / 2, b]), np.full(3, z)) for z, x, a, b, turn in rows]
    return grid(np.array(P), box, inside=at(0., 0., rows[0][0]), open_=118, gloss=110)


def band(at, level, box, turn, wide, front, back, z, high, thick):
    """A rim round the brow from side to side."""
    a = np.radians(np.linspace(-turn, turn, [13, 9, 5][level]))
    y = np.where(np.cos(a) > 0, front, back) * np.cos(a)
    P = [at((wide + o) * np.sin(a), y + o * np.cos(a), np.full(len(a), z + h))
         for o, h in ((0, high / 2), (thick, high * .2), (thick, -high * .3), (0, -high / 2))]
    return grid(np.array(P), box, inside=at(0., 0., z), open_=122, gloss=120)


def comb(at, level, box, centre, inner, outer, start, stop, thick):
    """A crest that stands along the middle of the head. Angles run from ahead (0) over the top (90) to behind."""
    a = np.radians(np.linspace(start, stop, [17, 10, 6][level]))
    t = np.linspace(0, 1, len(a))
    y0, z0 = centre
    ry, rz = inner(t)
    high = outer(t)
    rows = []
    for x, h in ((-thick * .45, 0), (-thick, .55), (-thick * .35, 1), (thick * .35, 1), (thick, .55), (thick * .45, 0)):
        rows.append(at(np.full(len(a), x), y0 + (ry + high * h) * np.cos(a), z0 + (rz + high * h) * np.sin(a)))
    P = np.array(rows).transpose(1, 0, 2)
    mid = at(np.zeros(len(a)), y0 + (ry + high * .4) * np.cos(a), z0 + (rz + high * .4) * np.sin(a))
    return grid(P, box, inside=np.repeat(mid, 6, 0), us=[0, .5, .96, 1, .5, 0], open_=122)


def greave(level, box, leg, knee, ankle, toe, bone, sides=(12, 8, 6)):
    """Bronze round a shin, drawn over whatever of the old leg is under it."""
    way = unit(ankle - knee)
    ahead = unit(toe - way * (way @ toe))
    side = np.cross(way, ahead)
    n = sides[level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    long = np.linalg.norm(ankle - knee)
    q = leg - knee
    along = q @ way / long
    q = q - np.multiply.outer(q @ way, way)
    angle, reach = np.arctan2(q @ side, q @ ahead), np.linalg.norm(q, axis=1)
    ts = np.linspace(-.13, .86, [8, 5, 4][level])
    R = []
    for t in ts:
        r = np.empty(n)
        for k in range(n):
            near = (np.abs(along - t) < .07) & (np.abs(np.angle(np.exp(1j * (angle - a[k])))) < .45)
            r[k] = np.quantile(reach[near], .9) if near.any() else 1.2
        R.append(r)
    R = np.array(R)
    for _ in range(2):
        R = (np.roll(R, 1, 1) + 2 * R + np.roll(R, -1, 1)) / 4
        R[1:-1] = (R[:-2] + 2 * R[1:-1] + R[2:]) / 4
    c = np.cos(a[:-1])
    R = np.clip(R, 1.0, 2.05) + .12 + .10 * np.maximum(c, 0) ** 6  # A ridge down the shin.
    R += .34 * np.maximum(c, 0) ** 2 * bump(ts, 0, .09)[:, None]  # The kneecap.
    R[-1] += .1
    R[0] -= .22
    R = np.c_[R, R[:, 0]]
    P = knee + (ts * long)[:, None, None] * way + R[..., None] * (np.cos(a)[:, None] * ahead + np.sin(a)[:, None] * side)
    P[0] += -way * (.7 * np.maximum(np.cos(a), 0))[:, None]
    # A lip inside the upper rim, down to the calf, so that no gap shows past the knee.
    lip = knee + way * (.10 * long) + (P[0] - knee - np.multiply.outer((P[0] - knee) @ way, way)) * .5
    skin = grid(np.r_[lip[None], P], box, vs=np.r_[0, np.linspace(0, 1, len(P))], inside=(knee + ankle) / 2, open_=116, gloss=110)
    return held(skin, bone)


def bared(part, knee, ankle, bone):
    """A leg without the part that its greave hides, which would show through as he walks."""
    way = ankle - knee
    t = (part.v['p'] - knee) @ way / (way @ way)
    stiff = (part.h[:, 4:] * (part.h[:, :4] == bone)).sum(1) > 200
    return part.pick(~((t > .24) & (t < .74) & stiff)[part.f].all(1))


def greave_paint(seed):
    base = metal(BRONZE, seed, .1)

    def paint(u, v):
        out = base(u, v)
        c = np.cos(2 * np.pi * (u - .5))
        out = mix(out, tone(BRONZE, 1.35), .6 * bump(c, 1, .012) * smooth(v, .22, .3))
        ring = np.hypot((u - .5) * 4.2, (v - .13) * 7)
        out = mix(out, tone(BRONZE, .52), .8 * bump(ring, .82, .09))
        out = mix(out, tone(BRONZE, 1.3), .6 * bump(ring, .3, .25))
        for q in (.02, .975):
            out = mix(out, tone(BRONZE, 1.3), bump(v, q, .018))
        out = mix(out, tone(BRONZE, .5), .8 * bump(v, .94, .01))
        return mix(out, tone(BRONZE, .4), bump(np.minimum(u, 1 - u), 0, .02))
    return paint


def helmet_paint(seed):
    base = metal(BRONZE, seed, .12)

    def paint(u, v):
        out = base(u, v * .8)
        for q in (.5, .93):
            out = mix(out, tone(BRONZE, .5), .75 * bump(v, q + .02, .012))
            out = mix(out, tone(BRONZE, 1.32), .7 * bump(v, q, .018))
        return mix(out, tone(BRONZE, .62), .6 * bump(v, 1, .03))
    return paint


def cheek_paint(u, v):
    out = metal(BRONZE, 61, .1)(u, v)
    edge = np.minimum(np.minimum(u, 1 - u), np.minimum(v, 1 - v))
    out = mix(out, tone(BRONZE, .5), .8 * bump(edge, .11, .025))
    return mix(out, tone(BRONZE, 1.3), smooth(edge, .08, .04))


def hair_paint(colour, holder):
    def paint(u, v):
        n = noise(71, u.shape, (90, 3)) * .6 + noise(72, u.shape, (40, 5)) * .4
        out = tone(colour, .55 + .75 * n + .22 * u)
        out = mix(out, tone(BRONZE, 1.1 + .3 * np.cos(v * 180)), smooth(u, holder + .02, holder - .02))
        return mix(out, tone(colour, .25), bump(u, holder + .03, .025)) if holder else out
    return paint


def ribs_paint(u, v):
    r = .5 + .5 * np.cos(2 * np.pi * 26 * v)
    out = tone(BRONZE, .55 + .7 * r * smooth(u, .05, .3))
    return mix(out, tone(BRONZE, 1.3), smooth(u, .84, .9))


def linen_chest(u, v):
    """A linen cuirass, moulded lightly like a chest. u .5 is the breastbone."""
    n = noise(31, u.shape, (6, 14)) * .5 + noise(32, u.shape, (26, 80)) * .5
    x = (u - .5) * 13.  # About units to his left.
    y = v * 9.
    front = smooth(np.abs(x), 3.6, 2.8)
    light = 1.03 - .14 * v + .16 * (n - .5)
    light -= front * .34 * bump(x, 0, .13) * smooth(y, .8, 1.6)
    for s in (-1, 1):
        light -= front * .36 * bump(y - 3.7 + .28 * (np.abs(x) - 1.5) ** 2, 0, .16) * smooth(s * x, .05, .3)
        light += front * .12 * bump(np.hypot((s * x - 1.6), (y - 2.6) * 1.2), 0, 1.)
    for q in (5.0, 6.1):
        light -= front * .22 * bump(y, q, .11) * smooth(np.abs(x), 1.9, 1.3)
    out = tone(LINEN, light)
    seam = bump(np.abs(x), 3.9, .10)
    out = mix(out, tone(LEATHER, .8), .7 * seam)
    out = mix(out, tone(RED, .9), smooth(y, .75, .6))
    belt = smooth(np.abs(v - .925), .062, .052)
    out = mix(out, leather(33)(u, np.clip((v - .865) / .12, 0, 1)), belt)
    return mix(out, tone(BRASS, 1.15), (np.abs(x) < .42) & (np.abs(v - .925) < .055))


def flap_paint(u, v):
    """A shoulder flap: linen with a red edge and studs."""
    n = noise(41, u.shape, (6, 20))
    edge = np.minimum(v, 1 - v)
    end = np.minimum(u, 1 - u)
    out = tone(LINEN, 1.05 + .14 * (n - .5))
    out = mix(out, tone(RED, 1.), smooth(np.minimum(edge, end * 5), .2, .14))
    for q in (.09, .91, .24, .76):
        d = np.hypot((u - q) * 4.6, (v - .5) * 1.)
        out = mix(out, tone(BRASS, 1.25 - d), smooth(d, .17, .12))
    return out


def scarf(at, level, box, ring, thick, knot=None):
    """Cloth wound round the neck, and its knot in front."""
    z, wide, front, back, dip = ring
    n, m = [16, 10, 7][level], [6, 4, 3][level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    a[-1] = -np.pi
    c = np.cos(a)
    mid = at(wide * np.sin(a), np.where(c > 0, front, back) * c, z - dip * (1 + c) / 2)
    out = unit((mid - mid[:-1].mean(0)) * [1, 1, 0])
    b = np.linspace(0, 2 * np.pi, m + 1)
    b[-1] = 0
    P = np.array([mid + thick * np.cos(q) * out + thick * .85 * np.sin(q) * np.array([0, 0, 1.]) for q in b])
    made = [grid(P, box, inside=np.tile(mid, (m + 1, 1)))]
    if knot:
        x, y, z = knot
        for s in (-1, 1):
            P = np.array([at(x + s * w + np.array([-h, 0, h]), y + np.array([0, .28, 0]) + o, np.full(3, z - d))
                          for w, h, o, d in ((.0, .55, .0, 0), (.25, .4, .22, .7), (.6, .75, .12, 2.6))])
            made.append(grid(P, box, inside=at(x, y - 2., z - 1)))
    return made


# --- The old parts that stay --------------------------------------------------------


def repaint(sheet, old, parts, change):
    """Paint kept parts again, texel by texel. `change` gets place, direction, hollow and old colour."""
    done = sheet.done  # What a part covers is never painted over by the rim of another.
    for m in parts:
        p, n = m.v['p'].astype(float), m.v['n'][:, :3] / 127.
        g = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
        e = np.unique(np.sort(g[m.f[:, [0, 1, 1, 2, 2, 0]]].reshape(-1, 2), 1), axis=0)
        place = np.zeros((g.max() + 1, 3))
        place[g] = p
        way = np.zeros_like(place)
        np.add.at(way, g, n)
        way = unit(way)
        d = place[e[:, 0]] - place[e[:, 1]]
        far = np.maximum(np.linalg.norm(d, axis=1), 1e-3)
        sticks, many = np.zeros(len(place)), np.zeros(len(place))
        for s, k in ((1, 0), (-1, 1)):
            np.add.at(sticks, e[:, k], s * (d * way[e[:, k]]).sum(1) / far)
            np.add.at(many, e[:, k], 1)
        sticks = (sticks / np.maximum(many, 1))[g]  # Above 0 on a crest, below in a hollow.
        spot = m.v['uv'] / 65535. * OLD
        for t in m.f:
            q = spot[t]
            low, high = np.maximum(np.floor(q.min(0)) - 3, 0).astype(int), np.minimum(np.ceil(q.max(0)) + 4, OLD).astype(int)
            y, x = np.mgrid[low[1]:high[1], low[0]:high[0]] + .5
            (ax, ay), (bx, by), (cx, cy) = q
            area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            if abs(area) < 1e-3:
                continue
            b = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / area
            c = ((y - ay) * (bx - ax) - (x - ax) * (by - ay)) / area
            w = np.stack([1 - b - c, b, c], -1)
            rim = 2.2 / max(np.sqrt(abs(area)), 1.)
            inside = (w > -.001).all(-1)
            here = (w > -min(rim, .6)).all(-1) & (inside | ~done[low[1]:high[1], low[0]:high[0]])
            if not here.any():
                continue
            w = np.clip(w[here], 0, 1)
            w /= w.sum(-1, keepdims=True)
            yy, xx = np.nonzero(here)
            yy, xx = yy + low[1], xx + low[0]
            sheet.rgb[yy, xx] = np.clip(change(w @ p[t], unit(w @ n[t]), w @ sticks[t], old[yy, xx]), 0, 255)
            done[yy[inside[here]], xx[inside[here]]] = True


def light_of(rgb):
    return rgb @ np.array([.3, .59, .11])


def tan(p, n, sticks, old):
    """Skin with the orange taken out, and no soot in its hollows. Sleeves keep their red."""
    l, red = light_of(old), smooth(old[:, 1] / np.maximum(old[:, 0], 1), .50, .42)
    return mix(tone(SKIN, .52 + .5 * np.clip(l / 128, .25, 1.35) + .5 * np.clip(sticks, -.3, .2)), old * 1.05, red)


def head(p, n, sticks, old):
    """The face as it was painted, lighter. Eyes, brows and hair stay dark."""
    l = light_of(old)
    skin = (old[:, 0] > 1.15 * old[:, 1]) & (old[:, 1] > 1.1 * old[:, 2]) & (old[:, 1] > .5 * old[:, 0])
    return mix(old, tone(SKIN, .14 + .88 * np.clip(l / 112, 0, 1.12)), skin * smooth(l, 30, 60))


def shaven(p, n, sticks, old):
    """The Legionary's face lost its mouth and chin when it was first made light."""
    x, y = (p - [.49, -.31, 0]) @ [.848, -.53, 0], (p - [.49, -.31, 0]) @ [.53, .848, 0]
    out, front = head(p, n, sticks, old), smooth(y, 1.5, 2.1)
    out = out * (1 - .16 * front * smooth(p[:, 2], 37.1, 36.6))[:, None]
    out = mix(out, (104, 48, 36), .85 * front * bump(p[:, 2], 36.45 + .05 * np.abs(x), .13) * smooth(np.abs(x), .85, .6))
    return mix(out, tone(SKIN, .55), .6 * front * bump(p[:, 2], 36.0, .14) * smooth(np.abs(x), .6, .3))


def sandal(p, n, sticks, old):
    l = light_of(old)
    k = smooth(l, 88, 135)
    return mix(tone(LEATHER, .72 + .5 * np.clip(sticks * 3 + .3, 0, 1)), tone(SKIN, .55 + .5 * np.clip(l / 130, 0, 1.2)), k)


def cloak_red(p, n, sticks, old):
    """Deep crimson: its folds come from the shape, not from the old blotches."""
    l = np.clip(light_of(old) / 58, .5, 1.35)
    return tone(CRIMSON, .80 + 1.5 * np.clip(sticks, -.28, .15) + .20 * (l - 1) + .10 * n[:, 2])


def bronze_old(p, n, sticks, old):
    l = light_of(old)
    dark = smooth(l, 62, 40)
    out = tone(BRONZE, .90 + .8 * np.clip(sticks, -.35, .22) + .2 * n[:, 2] + .3 * np.clip((l - 110) / 60, -1, 1))
    ahead = (p - [.4, -.5, 0]) @ [.53, .848, 0]
    return mix(out, (30, 20, 14), dark * smooth(ahead, .8, 1.4))  # The eyes. Behind, the dark was the old crest's.


def tilted(parts, head, about_, degrees, front):
    """Lift the chin of what is on the head."""
    a = np.radians(degrees)
    s = np.array([front[1], -front[0], 0]) / np.hypot(*front)
    k = np.array([[0, -s[2], s[1]], [s[2], 0, -s[0]], [-s[1], s[0], 0]])
    r = np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k
    up = r @ np.array([*front, 0])
    r = r if up[2] > 0 else r.T
    for m in parts:
        w = (m.h[:, 4:] * (m.h[:, :4] == head)).sum(1, keepdims=True) / 255.
        p = m.v['p'].astype(float)
        m.v['p'] = p + w * ((p - about_) @ r.T + about_ - p)
        n = m.v['n'][:, :3] / 127.
        m.v['n'][:, :3] = np.rint(127 * unit(n + w * (n @ r.T - n)))
    return parts


def level_thrust(poses, clip, joint, tip, degrees):
    """Raise the point of a spear at the blow, by a turn of the wrist that holds it."""
    out = poses.copy()
    for i in range(clip['count']):
        share = min(smooth(i, 16, 24), smooth(i, 42, 32))
        if share <= 0:
            continue
        row = clip['first'] + i
        way = poses[row, 19, :, :3] @ tip
        axis = unit(np.cross(way, [0, 0, 1.]))
        a = np.radians(degrees * float(share))
        k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
        r = np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k
        wrist = poses[row, 15, :, :3] @ joint + poses[row, 15, :, 3]
        for b in (15, 19):
            out[row, b] = np.c_[r @ poses[row, b, :, :3], r @ (poses[row, b, :, 3] - wrist) + wrist]
    return out


# --- Each soldier --------------------------------------------------------------------


def legionary(parts, J, level, sheet, old):
    chest, face = frame((-.2, 1), 0, -.4), frame((.53, .848), .58, .55)
    bones = [p.bones() for p in parts]
    low = [p.v['p'][:, 2].min() for p in parts]
    sword = [p.v['p'][:, 0].max() < -5 for p in parts]
    coat = [p for p, b, z in zip(parts, bones, low) if b <= {*CHEST} and z > 21.5]
    kilt = [p for p, b, z, s in zip(parts, bones, low, sword) if b <= {*SKIRT} and z > 14 and not s]
    gone = coat + kilt + [p for p, b in zip(parts, bones) if b in ({6}, {19})]
    keep = [p for p in parts if not any(p is g for g in gone)]
    new = []
    edges = [0, .13, .27, .40, .53, .66, .79, .90, 1.]
    rows = [(34.0, 2.6, 1.9, 2.8), (32.8, 4.0, 2.9, 3.6), (31., 4.9, 3.7, 4.1), (28.5, 5.0, 4.0, 4.1), (25.5, 4.75, 3.85, 3.75),
            (23.2, 5.0, 4.1, 4.0), (22.4, 5.25, 4.3, 4.3)]
    new.append(torso(chest, rows, level, sheet, 'lorica', 400, 176, plates(edges), edges))
    spans = [(0, .27), (.24, .50), (.47, .74), (.71, 1.)]
    for s in (-1, 1):
        box = sheet.patch('shoulder', 250, 130, plates([0, .25, .5, .75, 1], False, 7, 7))
        new += over_shoulder(chest, s, spans, (3.7, 3.45), (3.6, 3.0), (2.0, 7.5, 34.5, 30.9, -.5), level, box,
                             [(k / 4 + .004, k / 4 + .246) for k in range(4)], bend=34)
    belt = [(24.5, 4.95, 4.05, 3.95), (24.3, 5.2, 4.3, 4.2), (23.2, 5.25, 4.35, 4.25), (23.0, 5.0, 4.1, 4.0)]
    new.append(grid(shell(chest, belt if level < 2 else belt[1:3], [22, 14, 9][level]),
                    sheet.patch('belt', 250, 26, leather(12, LEATHER, 24)), inside=chest(0., 0., 23.7)))
    new = [hang(m, coat) for m in new]
    thighs = [p for p in keep if p.bones() & {10, 16}]
    cloth_rows = [(22.6, 4.7, 3.7, 3.9), (19.6, 5.6, 4.6, 4.7), (17., 6.2, 5.4, 5.1), (14.7, 6.5, 5.7, 5.3)]
    new.append(hang(skirt(chest, cloth_rows, level, sheet.patch('kilt', 330, 100, cloth(RED, 18, 21, .035, CRIMSON)), 18, .26, [54, 28, 12], thighs), kilt))
    strap = sheet.patch('strap', 40, 110, strips(1, LEATHER, BRASS, LEATHER, 23))
    for k in range(4) if level < 2 else ():
        x = -1.95 + 1.3 * k
        P = np.array([chest(x * w + np.array([-.48, 0, .48]), np.full(3, y) - .06 * x * x + [0, .1, 0], np.full(3, z))
                      for z, y, w in ((23.4, 4.5, 1), (21, 5.0, 1.05), (18.2, 5.75, 1.12), (16.2, 6.1, 1.18))[::1 if level == 0 else 3]])
        new.append(hang(grid(P, strap, inside=chest(x, 0., 20.)), kilt))
    hem = lambda b: 38.6 - .8 * smooth(b, .2, .4) - 2.45 * smooth(b, .45, .8)  # noqa: E731
    bowl = sheet.patch('helmet', 250, 110, helmet_paint(51))
    guard = sheet.patch('cheek', 60, 76, cheek_paint)
    helm = [dome(face, level, hem, bowl, 2.72, 2.85, 2.75, 41.7, 38.4, 1.5),
            band(face, level, sheet.patch('brow', 250, 20, metal(BRASS, 53)), 104, 2.7, 2.82, 2.7, 38.65, .7, .42)]
    helm += [cheek(face, s, level, guard, [(38.4, 2.62, -.9, 1.3, .15), (37.0, 2.5, -.8, 1.55, .3), (35.9, 2.3, -.4, 2.35, .75), (34.9, 1.9, .3, 2.2, .8)])
             for s in (-1, 1)]
    helm = [held(m, 6) for m in helm]
    tilted([p for p in keep if p.bones() <= {5, 6}] + helm, 6, J['Head'], 9, (.53, .848))
    wool = sheet.patch('scarf', 200, 50, cloth((206, 184, 146), 9, 27, soft=.45))
    new += [hang(m, coat) for m in scarf(chest, level, wool, (34.5, 2.35, 2.5, 2.4, .7), .72, (.1, 3.0, 33.4))]
    butt, tip = np.array([-7.034, 2.336, 2.548]), np.array([-11.911, 3.197, 49.672])
    way = unit(tip - butt)
    pole = sheet.patch('pilum', 56, 248, rod([(0, IRON), (.028, (176, 112, 54)), (.725, (150, 92, 42)), (.795, (104, 106, 114)), (.97, (178, 180, 186))], 81))
    t = np.array([0, 1.3, 1.31, 34.9, 35.3, 38.2, 38.6, 46.7, 47., 48.7])
    r = np.array([.3, .5, .5, .5, .85, .85, .27, .2, .42, .02])
    new.append(held(tube(butt + t[:, None] * way, r, [6, 5, 4][level], pole), 19))
    shield = [p for p in keep if p.bones() == {20}]
    out = np.array([.29, .96, .02])

    def board(p, n, sticks, old_):
        """The back of the shield: three layers of planks behind a hide rim, a grip across."""
        q = p - np.array([9.1, 6.9, 23.4])
        x, z = q @ [.95, -.29, .08], q @ [-.08, 0, 1.]
        plank = np.abs((z / 2.3) % 1 - .5) * 2
        wood = tone((164, 112, 66), .95 + .1 * np.sin(2.4 * np.floor(z / 2.3)) + .05 * np.sin(z * 11 + .3 * x) - .42 * smooth(plank, .9, 1.))
        wood = mix(wood, tone(LEATHER, .8), smooth(np.abs(np.abs(x) - 3.9), .42, .34))
        wood = mix(wood, tone(BRASS, .9), smooth(np.maximum(np.abs(x) / 6.1, np.abs(z) / 10.6), .925, .94))
        face_ = old_ * 1.04 + 2
        return np.where(((n @ out) < -.3)[:, None], wood, face_)

    repaint(sheet, old, shield, board)
    if level < 2:  # The grip, across the back where his hand is.
        m, x, z = np.array([9.1, 6.9, 23.4]), np.array([.95, -.29, .08]), np.array([-.08, 0, 1.])
        ends = [m + x * s * 5.3 - out * d for s, d in ((-1, .55), (-.6, .95), (.6, .95), (1, .55))]
        new.append(held(tube(ends, [.32] * 4, 4, sheet.patch('grip', 24, 60, leather(29, (138, 92, 52)))), 20))
    return keep, new + helm


def phalangite(parts, J, level, sheet, old):
    chest, face = frame((-.7, .7), .3, -1.3), frame((.407, .914), 1.39, .45)
    bones = [p.bones() for p in parts]
    low = [p.v['p'][:, 2].min() for p in parts]
    coat = [p for p, b, z in zip(parts, bones, low) if b <= {*CHEST} and z > 16]
    kilt = [p for p, b, z in zip(parts, bones, low) if b <= {*SKIRT} and z > 12 and b != {1}]
    shins = [p for p, b in zip(parts, bones) if b in ({17}, {11})]
    gone = coat + kilt + shins + [p for p, b in zip(parts, bones) if b in ({6}, {19})]
    keep = [p for p in parts if not any(p is g for g in gone)]
    rows = [(32.4, 2.4, 2.0, 2.4), (31.2, 3.7, 3.1, 3.4), (29.6, 4.5, 3.75, 3.8), (27., 4.7, 3.95, 3.85), (24., 4.4, 3.7, 3.6), (21.6, 4.7, 4.0, 3.9)]
    new = [torso(chest, rows, level, sheet, 'linen', 400, 230, linen_chest)]
    for s in (-1, 1):
        flap = sheet.patch('flap', 250, 60, flap_paint)
        new += over_shoulder(chest, s, [(0, 1)], (3.75, 3.85), (2.7, 3.3), (1.9, 4.5, 32.5, 31.0, -.1), level, flap, [(0, 1)], .12)
    red = sheet.patch('scarf', 200, 50, cloth(RED, 11, 27, soft=.6))
    new += scarf(chest, level, red, (32.5, 2.45, 2.65, 2.4, 1.), .85)
    thighs = [p for p in keep if p.bones() & {10, 16}]
    low_rows = [(22.3, 4.45, 3.7, 3.7), (20.0, 5.2, 4.4, 4.4), (16.9, 5.95, 5.1, 5.05)]
    top_rows = [(22.5, 4.65, 3.9, 3.9), (21.3, 5.2, 4.4, 4.4), (19.4, 5.75, 4.95, 4.9)]
    lower = sheet.patch('strips', 420, 90, strips(20, LINEN, BRONZE, LEATHER, 23, .84))
    upper = sheet.patch('strips2', 420, 66, strips(20, (150, 96, 52), BRONZE, (70, 40, 26), 25))
    many = [60, 20, 10]
    new = [hang(m, coat) for m in new]
    new += [hang(skirt(chest, q, level, b, 20, -.09, many, thighs, room), kilt) for q, b, room in ((low_rows, lower, .7), (top_rows, upper, .95))]
    cloth_rows = [(19.6, 5.0, 4.2, 4.3), (16.8, 5.75, 4.85, 4.95), (13.8, 6.4, 5.35, 5.45)]
    new.append(hang(skirt(chest, cloth_rows, level, sheet.patch('kilt', 330, 80, cloth(RED, 18, 21, .035, CRIMSON)), 18, .24, [54, 24, 10], thighs), kilt))
    shin = sheet.patch('greave', 150, 150, greave_paint(91))
    for side, bone in (('l', 11), ('r', 17)):
        leg = points([p for p in parts if p.bones() & {bone} and p.bones() <= {bone - 1, bone, bone + 1} and not p.bones() == {bone + 1}])
        toe = {'l': (.25, 1., 0), 'r': (-.95, .3, 0)}[side]
        keep = [bared(p, J[f'calf_{side}'], J[f'foot_{side}'], bone) if bone in p.bones() and level < 2 else p for p in keep]
        new.append(greave(level, shin, leg, J[f'calf_{side}'], J[f'foot_{side}'], np.array(toe), bone))
    hem = lambda b: 36.2 - .5 * smooth(b, .2, .4) - 2.1 * smooth(b, .45, .8)  # noqa: E731
    helm = [dome(face, level, hem, sheet.patch('helmet', 250, 110, helmet_paint(51)), 2.78, 2.95, 2.95, 39.0, 35.9, .7),
            band(face, level, sheet.patch('brow', 250, 20, metal(BRASS, 53)), 108, 2.74, 2.9, 2.9, 36.25, .7, .32),
            comb(face, level, sheet.patch('comb', 40, 250, ribs_paint), (0, 36.0), lambda t: (2.8, 2.85), lambda t: 1.35 * np.sin(np.pi * np.clip(t * .86 + .10, 0, 1)) ** .5, 28, 196, .3)]
    helm += [cheek(face, s, level, sheet.patch('cheek', 60, 76, cheek_paint),
                   [(35.9, 2.66, -.9, 1.3, .15), (34.5, 2.56, -.8, 1.5, .3), (33.3, 2.35, -.4, 2.1, .65), (32.4, 1.95, .3, 2.0, .75)]) for s in (-1, 1)]
    helm = [held(m, 6) for m in helm]
    tilted([p for p in keep if p.bones() <= {5, 6}] + helm, 6, J['Head'], 11, (.407, .914))
    butt, tip = np.array([-6.329, -12.063, .016]), np.array([-3.444, 29.139, 61.36])  # Where the old pike was.
    way, long = unit(tip - butt), np.linalg.norm(tip - butt)
    t = np.array([0, 1.6, 1.7, long - 6.2, long - 5.6, long - 4.6, long - 3.2, long])
    r = np.array([[.12] * 2, [.6] * 2, [.56] * 2, [.46] * 2, [.55] * 2, [.4] * 2, [.95, .3], [.02] * 2])
    pole = sheet.patch('pike', 56, 248, rod([(0, BRONZE), (.024, (142, 82, 46)), (.915, IRON), (.925, (186, 188, 194))], 81))
    new.append(held(tube(butt + t[:, None] * way, r, [6, 5, 4][level], pole), 19))

    def shield(p, n, sticks, old_):
        l = light_of(old_)
        return tone(BRONZE, .58 + .5 * np.clip(l / 95, .3, 1.7) + .1 * n[:, 2])

    repaint(sheet, old, [p for p in keep if p.bones() == {20}], shield)
    return keep, new + helm


def spartan_hoplite(parts, J, level, sheet, old):
    face = frame((.53, .848), .65, .3)
    bones = [p.bones() for p in parts]
    shins = [p for p, b in zip(parts, bones) if b in ({17}, {11})]
    crest = [p for p, b in zip(parts, bones) if b == {6} and p.v['p'][:, 2].max() > 43]
    gone = shins + crest + [p for p, b in zip(parts, bones) if b == {19}]
    keep = [p for p in parts if not any(p is g for g in gone)]
    new = []
    shin = sheet.patch('greave', 150, 150, greave_paint(91))
    for side, bone in (('l', 11), ('r', 17)):
        leg = points([p for p in parts if p.bones() & {bone} and p.bones() <= {bone - 1, bone, bone + 1} and not p.bones() == {bone + 1}])
        toe = {'l': (.25, 1., 0), 'r': (-.6, .8, 0)}[side]
        keep = [bared(p, J[f'calf_{side}'], J[f'foot_{side}'], bone) if bone in p.bones() and level < 2 else p for p in keep]
        new.append(greave(level, shin, leg, J[f'calf_{side}'], J[f'foot_{side}'], np.array(toe), bone))
    plume = comb(face, level, sheet.patch('crest', 100, 248, hair_paint((134, 20, 18), .16)), (-.25, 38.0), lambda t: (2.75 + .5 * smooth(t, .6, 1), 3.25),
                 lambda t: 1.3 + 2.4 * smooth(t, 0, .35) - .9 * smooth(t, .75, 1), 38, 222, .62)
    helm = [held(plume, 6)]
    heads = [p for p in keep if p.bones() <= {5, 6}]
    repaint(sheet, old, [p for p in heads if p.bones() == {6}], bronze_old)
    tilted(heads + helm, 6, J['Head'], 7, (.53, .848))
    repaint(sheet, old, [p for p, b in zip(parts, bones) if b in ({1, 4}, {3, 4, 7}) and len(p.f) > 15 and np.ptp(p.v['p'][:, 0]) > 11], cloak_red)
    butt, tip = np.array([-6.874, 2.602, 1.399]), np.array([-11.645, 3.443, 47.49])
    way = unit(tip - butt)
    t = np.array([0, 1.4, 1.5, 38.2, 38.6, 40., 40.4, 42.8, 46.7])
    r = np.array([[.12] * 2, [.62] * 2, [.5] * 2, [.5] * 2, [.66] * 2, [.62] * 2, [.4] * 2, [1.0, .3], [.02] * 2])
    pole = sheet.patch('spear', 56, 248, rod([(0, BRONZE), (.032, (126, 74, 44)), (.82, BRONZE), (.865, (196, 160, 92))], 81))
    new.append(held(tube(butt + t[:, None] * way, r, [6, 5, 4][level], pole), 19))
    return keep, new + helm


UNITS = {'legionary': (legionary, None), 'phalangite': (phalangite, -.75), 'spartan-hoplite': (spartan_hoplite, None)}


def build(name, folder):
    make, rest = UNITS[name]
    listed, levels, poses, old = read(name)
    J = joints(np.concatenate([poses[listed['clips'][c]['first']:][:listed['clips'][c]['count']] for c in ('march', 'strike')]))
    sheet = Sheet(old)
    files, rows, corners, indices, used = {k: b'' for k in ('mesh.v', 'mesh.i', 'skin.v')}, [], 0, 0, []
    for level, parts in enumerate(levels):
        keep, new = make(parts, J, level, sheet, old)
        limbs = [p for p in keep if p.bones() & set(range(5, 19)) and not p.bones() & {1, 3} and p.bones() not in ({6}, {8})]
        feet = [p for p in limbs if p.bones() & {12, 18} and p.v['p'][:, 2].max() < 8.5]
        repaint(sheet, old, feet, sandal)
        repaint(sheet, old, [p for p in limbs if not any(p is q for q in feet) and not p.bones() <= {5, 6}], tan)
        repaint(sheet, old, [p for p in limbs if p.bones() <= {5, 6}], shaven if name == 'legionary' else head)
        for p in limbs:
            if p.bones() <= {5, 6}:  # No soot under the brim.
                p.v['n'][:, 3] = np.maximum(p.v['n'][:, 3], 96)
        used += keep
        for m in keep:
            m.v['uv'] = np.rint(m.v['uv'] * (OLD / SHEET))
        n = sum(len(m.v) for m in keep + new)
        at = np.cumsum([0] + [len(m.v) for m in keep + new])
        f = np.concatenate([m.f + k for m, k in zip(keep + new, at)])
        rows.append({'corners': [corners, n], 'indices': [indices, f.size]})
        corners, indices = corners + n, indices + f.size
        files['mesh.v'] += b''.join(m.v.tobytes() for m in keep + new)
        files['skin.v'] += b''.join(m.h.tobytes() for m in keep + new)
        files['mesh.i'] += f.astype('<u2').tobytes()
    # What no part uses any more goes plain, and takes no room in the file.
    taken = np.zeros(old.shape[:2], bool)
    for m in used:
        q = m.v['uv'] / 65535. * SHEET
        for t in m.f:
            low, high = np.floor(q[t].min(0)).astype(int) - 3, np.ceil(q[t].max(0)).astype(int) + 4
            taken[max(low[1], 0):high[1], max(low[0], 0):high[0]] = True
    for _, (x, y, w, h) in sheet.boxes.items():
        taken[y:y + h, x:x + w] = True
    sheet.rgb[:OLD[1]][~taken] = (120, 100, 78)
    clip = listed['clips']['strike']
    if name != 'phalangite':
        poses = level_thrust(poses, clip, J['hand_r'], np.array([-.1, 0, 1.]), 13)
    picture = io.BytesIO()
    Image.fromarray(np.rint(sheet.rgb).clip(0, 255).astype('u1')).save(picture, 'WEBP', quality=90, method=6)
    files |= {'poses.f32': poses.astype('<f4').tobytes(), 'paint.webp': picture.getvalue()}
    p = np.frombuffer(files['mesh.v'], CORNER)['p']
    listed['models'][name] = {'high': round(float(p[:, 2].max()), 3), 'levels': rows, 'radius': round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}
    listed['paint'] = {'quality': 90, 'size': SHEET.tolist()}
    if rest is not None:
        listed['base']['rest'] = rest
    listed['sha256'] = {k: hashlib.sha256(d).hexdigest() for k, d in files.items()}
    files['manifest.json'] = (json.dumps(listed, sort_keys=True) + '\n').encode()
    for k, d in files.items():
        (folder / k).write_bytes(d)
    poses, listed = made(folder, name)  # The standing clip once more, for the weapon he leans on is new.
    files['poses.f32'], files['manifest.json'] = poses.tobytes(), (json.dumps(listed, sort_keys=True) + '\n').encode()
    print(name, [r['indices'][1] // 3 for r in rows], 'triangles', [r['corners'][1] for r in rows], 'corners', sum(map(len, files.values())), 'bytes')
    return files


def main():
    a = argparse.ArgumentParser()
    a.add_argument('units', nargs='*', default=[])
    a.add_argument('--out', type=Path, default=ROOT / 'assets/tabletop')
    a.add_argument('--check', action='store_true')
    a = a.parse_args()
    for name in a.units or UNITS:
        folder = a.out / f'unit-{name}'
        with tempfile.TemporaryDirectory() as t:
            files = build(name, Path(t))
        if a.check:
            if any((folder / k).read_bytes() != d for k, d in files.items()):
                raise SystemExit(f'{name}: the pack is not what this script makes')
            continue
        folder.mkdir(parents=True, exist_ok=True)
        for k, d in files.items():
            (folder / k).write_bytes(d)


if __name__ == '__main__':
    main()
