"""Rework the 3D map's Arquebusier, Musketman and Rifleman from the packs they shipped with.

    python3 tools/art/tabletop/units/muskets.py [unit ...] [--out DIR]     (then, for the packs in the repository, roll.py and idle.py)

It needs NumPy, Pillow and the repository's history, and nothing else. Shapes, bones and joints come from the packs at SOURCE.
Every texel is painted anew from the place on the body that it covers, so all three levels agree. Units are map units:
x east, y south, z up; a figure faces +y and his right is -x. NumPy 1.26.4 and Pillow 10.2 give the committed bytes."""
import io
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/art/tabletop'))
import idle  # noqa: E402
from idle import BONES, about, at, onto, turned  # noqa: E402
from pack import pack  # noqa: E402
from roll import vector  # noqa: E402

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
SHEET = np.array([1536, 1024])
X, Y, Z = np.eye(3)
HEAD, GUN, SHOT = 6, 19, 20


# --- The shipped pack -----------------------------------------------------------

def load(unit):
    def read(file):
        return subprocess.check_output(['git', 'show', f'{SOURCE}:assets/tabletop/unit-{unit}/{file}'], cwd=ROOT)

    listed = json.loads(read('manifest.json'))
    v, f = np.frombuffer(read('mesh.v'), CORNER), np.frombuffer(read('mesh.i'), '<u2').astype(int)
    h = np.frombuffer(read('skin.v'), 'u1').reshape(-1, 2, 4)
    levels = []
    for row in listed['models'][unit]['levels']:
        (a, n), (b, m) = row['corners'], row['indices']
        c = v[a:a + n]
        levels.append({'pos': c['p'].astype(float), 'normal': c['n'][:, :3] / 127., 'open': c['n'][:, 3] / 127., 'uv': c['uv'] / 65535.,
                       'extra': c['extra'].copy(), 'tris': f[b:b + m].reshape(-1, 3), 'bones': h[a:a + n, 0].astype(int),
                       'weights': h[a:a + n, 1] / 255.})
    poses = np.frombuffer(read('poses.f32'), '<f4').reshape(-1, listed['bones'], 3, 4).astype(float)
    clips = {k: c for k, c in listed['clips'].items() if k != 'idle'}
    poses = poses[:max(c['first'] + c['count'] for c in clips.values())]
    paint = np.asarray(Image.open(io.BytesIO(read('paint.webp'))).convert('RGB')).astype(float)
    label(levels)
    for l in levels:
        l['bend'] = bend(l)
    return listed, clips, levels, poses, paint


def label(levels):
    """`part` of each triangle: which joined piece of the fine level it is, or lies nearest to on the coarser ones."""
    fine = levels[0]
    group = np.unique(fine['pos'].round(4), axis=0, return_inverse=True)[1].ravel()
    f, name = group[fine['tris']], np.arange(group.max() + 1)
    while True:
        low = name.copy()
        np.minimum.at(low, f, name[f].min(1, keepdims=True).repeat(3, 1))
        low = low[low]
        if (low == name).all():
            break
        name = low
    fine['part'] = np.unique(name[f[:, 0]], return_inverse=True)[1].ravel()
    middle = [np.c_[l['pos'][l['tris']].mean(1), 1.5 * l['normal'][l['tris']].mean(1)] for l in levels]
    for l, m in zip(levels[1:], middle[1:]):
        l['part'] = fine['part'][np.array([((middle[0] - p) ** 2).sum(1).argmin() for p in m])]


def bend(level):
    """How far each corner stands out from those round it, -1 in a fold to 1 on a ridge: where a brush leaves dark and light."""
    group = np.unique(level['pos'].round(4), axis=0, return_inverse=True)[1].ravel()
    f, many = group[level['tris']], group.max() + 1
    mean = lambda v, i: np.stack([np.bincount(i, v[:, k], many) for k in range(v.shape[1])], 1) / np.maximum(np.bincount(i, minlength=many), 1)[:, None]  # noqa: E731
    p, n = mean(level['pos'], group), mean(level['normal'], group)
    a, b = np.r_[f, f[:, [1, 2, 0]]].ravel(), np.r_[f[:, [1, 2, 0]], f].ravel()
    d = p[a] - p[b]
    out = mean(((d * n[a]).sum(1) / np.maximum(np.linalg.norm(d, axis=1), 1e-9))[:, None], a)
    return np.clip((out + mean(out[b], a))[group, 0] * 2.2, -1, 1)


def moved(level, corners, m):
    """Carry some corners, by a mask or a share each, with a 3 by 4 matrix."""
    s = np.asarray(corners, float)[:, None]
    n = level['normal'] * (1 - s) + level['normal'] @ m[:, :3].T * s
    level['pos'] = level['pos'] * (1 - s) + (level['pos'] @ m[:, :3].T + m[:, 3]) * s
    level['normal'] = n / np.linalg.norm(n, axis=1, keepdims=True)


def of_parts(level, parts):
    """A mask of the corners of some parts."""
    out = np.zeros(len(level['pos']), bool)
    out[level['tris'][np.isin(level['part'], parts)]] = True
    return out


# --- Paint ----------------------------------------------------------------------

class Texels:
    """Every texel that a level's triangles cover, with two more round each patch: its place and direction on the body, its part and
    the colour it had."""

    def __init__(self, level, paint, skip):
        f = level['tris'][~np.isin(level['part'], skip)]
        part = level['part'][~np.isin(level['part'], skip)]
        q = level['uv'][f] * SHEET - .5
        lo, hi = np.floor(q.min(1) - 2).astype(int), np.ceil(q.max(1) + 2).astype(int)
        wide, tall = (hi - lo + 1).T
        many = wide * tall
        t = np.repeat(np.arange(len(f)), many)
        step = np.arange(len(t)) - np.repeat(np.cumsum(many) - many, many)
        px, py = lo[t, 0] + step % wide[t], lo[t, 1] + step // wide[t]
        a, b, c = q[t, 0], q[t, 1], q[t, 2]
        cross = lambda u, v: u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]  # noqa: E731
        area = cross(b - a, c - a)
        ok = np.abs(area) > 1e-6
        p = np.c_[px, py].astype(float)
        area = np.where(ok, area, 1)
        w = np.stack([cross(c - b, p - b), cross(a - c, p - c), cross(b - a, p - a)], 1) / area[:, None]
        sides = np.stack([np.linalg.norm(c - b, axis=1), np.linalg.norm(a - c, axis=1), np.linalg.norm(b - a, axis=1)], 1)
        depth = (w * np.abs(area)[:, None] / np.maximum(sides, 1e-9)).min(1)  # How far inside, in texels.
        ok &= (depth > -2) & (px >= 0) & (py >= 0) & (px < SHEET[0]) & (py < SHEET[1])
        t, w, depth, spot = t[ok], w[ok], depth[ok], (py * SHEET[0] + px)[ok]
        order = np.lexsort((t, np.minimum(depth, 0), spot))  # The last of each spot is the one it lies in, or nearest to.
        last = order[np.r_[spot[order][1:] != spot[order][:-1], True]]
        t, w = t[last], np.clip(w[last], -.5, 1.5)
        self.spot, self.part = spot[last], part[t]
        self.p = np.einsum('ij,ijk->ik', w, level['pos'][f[t]])
        n = np.einsum('ij,ijk->ik', w, level['normal'][f[t]])
        self.n = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        self.bend = np.einsum('ij,ij->i', w, level['bend'][f[t]])
        self.old = paint.reshape(-1, 3)[self.spot]
        self.c = self.old.copy()

    def on(self, *parts):
        return np.isin(self.part, parts)

    def put(self, share, colour):
        s = np.clip(np.broadcast_to(share, len(self.c)), 0, 1)[:, None]
        self.c = self.c * (1 - s) + np.asarray(colour, float) * s

    def shade(self, share, by):
        self.c *= 1 + (np.broadcast_to(by, len(self.c)) - 1)[:, None] * np.asarray(share, float).reshape(-1, 1)


def soft(x, edge, width=.12):
    """0 below an edge and 1 above it."""
    t = np.clip((x - edge) / width + .5, 0, 1)
    return t * t * (3 - 2 * t)


def band(x, lo, hi, width=.12):
    return soft(x, lo, width) * (1 - soft(x, hi, width))


def cloudy(p, size):
    """Slow unevenness between -1 and 1, the same everywhere the same point is asked for."""
    q = p / size
    return (np.sin(q @ [2.1, 1.3, .7] + 1) + np.sin(q @ [-1.1, 2.3, 1.7] + 2) + np.sin(q @ [.9, -1.6, 2.6]) + np.sin(q @ [3.1, 2.2, -2.4])) / 4


def round_axis(p, a, b, front=Y):
    """Share of the way from a to b, the turn about that line from the front, and how far out."""
    along = (b - a) / np.linalg.norm(b - a)
    front = front - along * (front @ along)
    front /= np.linalg.norm(front)
    side = np.cross(along, front)
    d = p - a
    x, y = d @ side, d @ front
    return d @ along / np.linalg.norm(b - a), np.arctan2(x, y), np.hypot(x, y)


def panes(turn, count, cream, off=0.):
    """1 on the cream panes of a striped cloth, which take that share of it, and 1 along their edges."""
    t = (turn / (2 * np.pi) * count + off) % 1
    d = np.minimum(np.abs(t - .5), .5)
    return 1 - soft(d, cream / 2, .1), band(d, cream / 2, cream / 2 + .11, .06)


# --- The figures ----------------------------------------------------------------
RED, CREAM, LINEN = (116, 33, 29), (204, 182, 140), (188, 178, 154)
LEATHER, DARK, BRASS, STEEL, WALNUT = (92, 56, 32), (58, 37, 24), (180, 132, 62), (122, 119, 113), (104, 58, 31)


def folds(t):
    """Light from above on every cloth, and a slow unevenness, as a brush leaves it."""
    return (1 + .16 * t.n[:, 2] + .05 * cloudy(t.p, 1.3) + np.where(t.bend > 0, .38, .5) * t.bend) * (1 - .1 * np.clip(-t.n[:, 2], 0, 1))


def firearm(t, parts, metal, ends, steel=STEEL, wood=WALNUT, bands=()):
    """Wood and steel along a gun from butt to muzzle, with brass bands at some distances from the butt."""
    butt, tip = ends
    s = t.on(*parts)
    d = (t.p - butt) @ (tip - butt) / np.linalg.norm(tip - butt)
    grain = np.sin(cloudy(t.p, 2.) * 5 + 3 * np.linalg.norm(t.p - butt - d[:, None] * (tip - butt) / np.linalg.norm(tip - butt), axis=1) * 3)
    t.put(s, np.array(wood)), t.shade(s, 1 + .13 * grain + .2 * t.n[:, 2])
    m = t.on(*metal)
    t.put(m, steel), t.shade(m, 1 + .3 * t.n[:, 2] + .06 * cloudy(t.p, .8))
    for b in bands:
        t.put((s | m) * band(d, b - .22, b + .22), BRASS)
    return d


def arquebusier(levels, J):
    swell(levels, (11, 16, 20, 22, 34, 36, 39), 1.2)
    head = dict(yaw=15, up=14, hat=13, drop=.7, hats=[18], heads=[21])

    def colour(t):
        x, y, z = t.p.T
        lit = folds(t)
        middle = np.array([.7, -.6, 0])
        turn = np.arctan2(x - middle[0], y - middle[1])
        body, skirt = t.on(8), t.on(10)
        # Doublet: red, with thin cream panes. Breeches: broad panes of both. So each part has a stripe of its own.
        t.put(body | skirt, RED)
        cream, edge = panes(turn, 15, .26)
        t.put((body | skirt) * cream, CREAM), t.shade((body | skirt) * edge, .62)
        t.shade(body | skirt, lit)
        for s, arm, wrist in (('r', (4, 5), .86), ('l', (38, 40), .86)):
            a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
            low = np.linalg.norm(t.p - c, axis=1) < np.linalg.norm(t.p - a, axis=1)
            (k1, r1, _), (k2, r2, _) = round_axis(t.p, a, b), round_axis(t.p, b, c)
            k, r = np.where(low, k2, k1), np.where(low, r2, r1)
            sleeve = t.on(*arm)
            cream, edge = panes(r, 7, .5)
            t.put(sleeve, RED), t.put(sleeve * cream, CREAM), t.shade(sleeve * edge, .62), t.shade(sleeve, lit)
            cuff = sleeve & low
            t.shade(cuff * band(k2, wrist - .1, wrist, .05), .55), t.put(cuff * soft(k2, wrist, .04), LINEN)
        for s, puff, hose, shoe in (('r', (6, 25), 15, 14), ('l', (32,), 33, 35)):
            a, b, c = (J[f'{n}_{s}'] for n in ('thigh', 'calf', 'foot'))
            k, r, _ = round_axis(t.p, a, b)
            p = t.on(*puff)
            cream, edge = panes(r, 5, .42)
            t.put(p, RED), t.put(p * cream, CREAM), t.shade(p * edge, .55)
            t.shade(p, lit * (1 - .4 * (1 - soft(z, 14.6, 1.6))))
            leg = t.on(hose)
            k, r, _ = round_axis(t.p, b, c)
            t.put(leg, (172, 152, 118)), t.shade(leg, lit * (1 + .05 * np.sin(r * 5 + z)))
            t.put(leg * band(np.abs(r - .9 * (1 if s == 'l' else -1)), -1, .33, .08), RED)  # A stripe down the outside.
            t.put(leg * band(z, 11.6, 13.0), RED), t.shade(leg * band(z, 13., 13.4), .6), t.shade(leg * band(z, 11.2, 11.6), .7)
            foot = t.on(shoe) | (leg & (z < 6.3))
            t.put(foot, (68, 44, 29)), t.shade(foot, lit * (1 + .1 * cloudy(t.p, .6))), t.shade(foot * (1 - soft(z, 3.4, .5)), .55)
            t.put(foot * band(z, 5.0, 5.7), DARK)
        # Shoulder strap and belt go over the doublet, flasks hang under.
        strap = ((x + 3.6) * 8.5 + (z - 33) * 9) / 12.4
        t.shade(body * band(strap, -1., 1.), .6), t.put(body * band(strap, -.65, .65), LEATHER), t.shade(body * band(strap, -.12, .12, .3), 1.25)
        belt = (body | skirt)
        t.shade(belt * band(z, 23.0, 25.3), .6), t.put(belt * band(z, 23.4, 24.9), LEATHER), t.shade(belt * band(z, 24.55, 24.85), 1.4)
        t.put((body | skirt) * band(np.abs(x - .5), -1, .75) * band(z, 23.4, 24.9) * (y > 0), BRASS)
        ruff = np.hypot(x - J['neck_01'][0], y - J['neck_01'][1])
        t.put(body * soft(z, 33.2, .3) * (1 - soft(ruff, 3.4, .3)), LINEN)
        flask = t.on(11, 16, 20, 22, 34, 36, 39)
        t.put(flask, (74, 44, 26)), t.shade(flask, 1 + .35 * t.n[:, 2] + .15 * t.n[:, 1]), t.put(flask * soft(z, 23.2, .2), BRASS)
        t.put(flask * band(z, 22.0, 22.3), BRASS)
        t.put(t.on(9), DARK), t.put(t.on(19, 23, 24, 26, 27, 28, 29, 30, 31), BRASS)
        hat = t.on(18)
        grey = t.old.mean(1) / 105
        t.put(hat, (134, 131, 126)), t.shade(hat, (.55 + .45 * grey) * (1 + .22 * t.n[:, 2]))
        firearm(t, (2, 12), (1, 13, 17, 3), ends(levels[0], [2, 1]), bands=(15, 23, 31))
    return head, colour


def swell(levels, parts, by, out=0):
    """Make small parts larger about the middle of their upper ends, and move them out from the body."""
    for b in parts:
        p = levels[0]['pos'][of_parts(levels[0], b)]
        top = p[p[:, 2] > p[:, 2].max() - .8].mean(0)
        away = (top - [1.3, -.7, 0]) * [1, 1, 0]
        away /= np.linalg.norm(away)
        for l in levels:
            on = of_parts(l, b)
            l['pos'][on] = top + (l['pos'][on] - top) * by + out * away


def slim(level, parts, by, line):
    """Draw a barrel in towards its own middle line."""
    a, b = line
    along = (b - a) / np.linalg.norm(b - a)
    on = of_parts(level, parts)
    d = level['pos'][on] - a
    level['pos'][on] = a + (d @ along)[:, None] * along * (1 - by) + d * by


def ends(level, parts):
    p = level['pos'][of_parts(level, parts)]
    axis = np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0]
    k = (p - p.mean(0)) @ axis
    a, b = p[k < k.min() + 1].mean(0), p[k > k.max() - 1].mean(0)
    return (a, b) if a[2] < b[2] else (b, a)


def kind(t):
    """What the shipped paint shows at a texel: its green and blue as shares of its red, and its brightness."""
    r, g, b = np.maximum(t.old, 1).T
    return g / r, b / r, t.old.mean(1)


def boots(t, lit, parts, sole=3.4):
    s, z = t.on(*parts), t.p[:, 2]
    t.put(s, (68, 44, 29)), t.shade(s, lit * (1 + .1 * cloudy(t.p, .6))), t.shade(s * (1 - soft(z, sole, .4)), .5)


def musketman(levels, J):
    swell(levels, (20, 21, 22, 23, 25), 1.3), swell(levels, (9, 12, 19), 1.25, .8)
    head = dict(yaw=-42, up=12, hat=15, hats=[6], heads=[28, 31], drop=.4)
    BUFF = (164, 128, 82)

    def colour(t):
        x, y, z = t.p.T
        lit, (green, _, bright) = folds(t), kind(t)
        coat = t.on(2, 3, 26, 35, 17, 8)
        red = (coat & (green < .5)) | t.on(15, 38)
        white = coat & (green > .87) & (bright > 120)
        strap = t.on(17) & (green > .5) & (green < .72) & (np.abs((x + 3.1) * 4.8 - (z - 23.3) * 1.7) / 5.1 < 1.6) & (y > 0)
        t.put(coat, BUFF)
        for s in 'rl':  # Creases at the bend of each elbow.
            k = np.linalg.norm(t.p - J[f'lowerarm_{s}'], axis=1)
            t.shade(t.on(2, 3, 26, 35) * (1 - soft(k, 3., 2.)), 1 + .12 * np.sin(k * 4.5))
        front = np.arctan2(x - 1, y)
        t.shade(t.on(8), 1 + .1 * np.sin(front * 9 + .15 * z))
        t.put(red, RED), t.shade(red, 1 + .16 * np.sin((x * .5 + z) * 3.2))
        t.put(white, LINEN), t.put(strap, LEATHER)
        t.shade(coat | red, lit)
        for s, puff in (('r', 5), ('l', 30)):
            k, r, _ = round_axis(t.p, J[f'thigh_{s}'], J[f'calf_{s}'])
            p = t.on(puff)
            t.put(p, RED), t.shade(p, lit * (1 + .13 * np.sin(r * 8)) * (1 - .3 * soft(k, .85, .3)))
        hose = t.on(10, 36)
        t.put(hose, (172, 152, 118)), t.shade(hose, lit)
        boots(t, lit, (7, 37, 14, 34, 27, 29))
        t.shade(t.on(14, 34) * soft(t.n[:, 2], .3, .6), 1.35)
        flask = t.on(9, 12, 19, 20, 21, 22, 23, 25)
        t.put(flask, (112, 64, 33)), t.shade(flask, 1 + .3 * t.n[:, 2] + .2 * t.n[:, 1])
        hat = t.on(6)
        plume, pale, buckle = hat & (green < .45), hat & (green > .85) & (bright > 130), hat & (green > .6) & (green < .8) & (bright > 110)
        t.put(hat & ~plume & ~pale & ~buckle, (76, 54, 40)), t.shade(hat & ~plume & ~pale, 1 + .25 * t.n[:, 2])
        t.put(plume, (128, 30, 28)), t.put(pale, LINEN)
        t.shade(plume | pale, 1 + .12 * np.sin(6 * (x + y + z)))
        firearm(t, (1, 11), (13, 16, 18, 32, 33), ends(levels[0], [1, 13]), bands=(17, 26, 34))
    return head, colour


def rifleman(levels, J):
    for l in levels:
        slim(l, [12, 31], .72, ends(levels[0], [12, 12]))
    head = dict(yaw=-45, up=12, hat=8, hats=[16], heads=[18])
    NAVY, SKY = (54, 61, 76), (118, 130, 140)

    def colour(t):
        x, y, z = t.p.T
        lit, (_, blue, bright) = folds(t), kind(t)
        cloth = t.on(2, 3, 10, 27, 30, 8)
        trousers = t.on(7, 26) | (t.on(8) & (bright > 100) & (blue > 1))
        belts = cloth & (blue < 1) & (bright > 25) & (bright < 110) & ~trousers
        gold = cloth & (blue < .7) & (bright >= 110)
        t.put(cloth, NAVY)
        t.shade(cloth, lit * (1 + .12 * t.n[:, 2]))
        for s in 'rl':
            k = np.linalg.norm(t.p - J[f'lowerarm_{s}'], axis=1)
            t.shade(t.on(2, 3, 27, 30) * (1 - soft(k, 3., 2.)), 1 + .13 * np.sin(k * 4.5))
            wrist = np.linalg.norm(t.p - J[f'hand_{s}'], axis=1)
            t.shade(t.on(2, 27) * band(wrist, 1.9, 2.2, .1), 1.35)
        t.put(belts, (70, 48, 34)), t.shade(belts, lit)
        t.put(gold, BRASS)
        for s, own in (('r', 7), ('l', 26)):
            k, r, _ = round_axis(t.p, J[f'thigh_{s}'], J[f'foot_{s}'])
            near = np.linalg.norm(t.p - J[f'calf_{s}'], axis=1)
            p = t.on(own) | (t.on(8) & trousers & ((x > 1.2) == (s == 'l')))
            t.put(p, SKY), t.shade(p, lit * (1 + .07 * np.sin(r * 5 + 2 * k)) * (1 + .1 * np.sin(near * 3) * (1 - soft(near, 3, 2))))
            t.shade(p * band(r, 1.5, 1.72, .08), .72)
        for b in (15, 19, 20, 21, 22, 24):  # Coat buttons.
            t.put(t.on(10) * (1 - soft(np.linalg.norm(t.p - levels[0]['pos'][of_parts(levels[0], b)].mean(0), axis=1), .36, .12)), BRASS)
        neck = np.hypot(x - J['neck_01'][0], y - J['neck_01'][1])
        t.shade(t.on(10) * soft(z, 32.3, .2) * (1 - soft(neck, 3.2, .2)), 1.3)
        boots(t, lit, (6, 28, 14, 29), 3.3)
        box = t.on(4, 25)
        t.put(box & ~(bright > 125), (52, 36, 27)), t.shade(box, 1 + .3 * t.n[:, 2]), t.put(box & (bright > 125), BRASS)
        t.put(t.on(15, 17, 19, 20, 21, 22, 24), BRASS)
        cap = t.on(16)
        wool = cap & ((blue > 1.12) | (bright < 25))
        t.put(wool, NAVY), t.shade(wool, 1 + .3 * t.n[:, 2])
        t.shade(cap & ~wool, 1 + .3 * t.n[:, 2])
        t.put(wool * band(z - .12 * (y - .2), 37.8, 38.7), DARK)
        t.shade(wool * band(z, 40.7, 41.1), 1.5)
        firearm(t, (1, 13), (11, 12, 9, 31), ends(levels[0], [1, 12]), bands=(16, 23, 30))
        t.put(t.on(13), BRASS)
    return head, colour


FIGURES = {'arquebusier': arquebusier, 'musketman': musketman, 'rifleman': rifleman}


def looked(levels, poses, clips, J, yaw, up, hat, hats, heads, drop=0):
    """Turn a standing head to the camera and lift it, and tip the hat back. Marching and striking he looks ahead, but keeps it lifted."""
    neck = J['Head']
    lift = turned(np.radians(up) * X)
    aside = lambda k: turned(np.radians(-yaw * k) * Z)  # noqa: E731
    for l in levels:
        share = (l['weights'] * (l['bones'] == HEAD)).sum(1)
        on = of_parts(l, hats)
        brow = neck + [0, -2.2, 4.2]
        moved(l, on, about(turned(np.radians(hat) * X), brow, brow - [0, 0, drop]))
        moved(l, share, about(aside(1) @ lift, neck, neck))
        face = of_parts(l, heads)
        l['open'] = np.where(face, .25 + .75 * l['open'], l['open'])
    for name in ('march', 'strike'):
        c = clips[name]
        for i in range(c['count']):
            k = 1. if name == 'march' else min(1., i / 8, (c['count'] - 1 - i) / 10)
            m = poses[c['first'] + i, HEAD]
            m[:] = np.c_[m[:, :3], m[:, 3]] @ np.r_[about(aside(k).T, neck, neck), [[0, 0, 0, 1]]]


def fire(rows, J, hit, gun):
    """The Musketman's strike: the musket comes up to the shoulder, level, fires at `hit` and kicks, then he goes back to his guard."""
    rows[:] = np.eye(3, 4)
    n, butt, along = len(rows), gun[0], (gun[1] - gun[0]) / np.linalg.norm(gun[1] - gun[0])
    ease = lambda t: soft(t, .5, 1)  # noqa: E731
    long = {s: sum(np.linalg.norm(J[f'{a}_{s}'] - J[f'{b}_{s}']) for a, b in (('upperarm', 'lowerarm'), ('lowerarm', 'hand'))) for s in 'lr'}
    shot = round((hit - .015) * (n - 1))
    for i in range(1, n - 1):
        t = i / (n - 1)
        up = ease(t / .27) * (1 - ease((t - .64) / .34))
        late = i - shot
        kick = 0 if late <= 0 else min(late / 2, 1) * np.exp(-max(late - 2, 0) / 5) * (1 - ease((t - .55) / .1))
        m = {'pelvis': about(np.eye(3), J['pelvis'], J['pelvis'] + up * np.array([0, 1.1, -.35]) - kick * np.array([0, .8, 0]))}
        for b, lean, turn in (('spine_01', -2, 0), ('spine_02', -2, 0), ('spine_03', -2, 5), ('neck_01', -2, 0), ('Head', -2, 0)):
            r = turned(np.radians(up * lean + kick * (3 if 'spine' in b else 1)) * X) @ turned(np.radians(up * turn - kick * 2) * Z)
            on = m[idle.PARENT[b]]
            m[b] = about(on[:, :3] @ r, J[b], at(on, J[b]))
        for s in 'lr':
            m |= idle.reach(J, ('thigh', 'calf', 'foot'), s, m['pelvis'], np.eye(3, 4))
        aim = turned(np.radians(2 + 5 * kick) * X) @ Y
        seat = at(m['spine_03'], J['upperarm_r']) + [.3, 1.2, .5]
        weapon = about(turned(up * vector(onto(along, aim))), butt, butt + up * (seat - butt) + np.sin(np.pi * up) * np.array([-.8, 0, 0]))
        point = weapon[:, :3] @ along
        for s, least in (('r', 0), ('l', up * 4)):  # Each hand draws in along the stock as far as its arm needs.
            far = at(weapon, J[f'hand_{s}']) - at(m['spine_03'], J[f'upperarm_{s}'])
            less = (far @ point) ** 2 - far @ far + (.965 * long[s]) ** 2
            hand = weapon - np.c_[np.zeros((3, 3)), point * max(least, far @ point - np.sqrt(max(less, 0)))]
            m[f'hand_{s}'] = hand
            m |= idle.reach(J, ('upperarm', 'lowerarm', 'hand'), s, m['spine_03'], hand)
        for b, row in m.items():
            rows[i, BONES.index(b)] = row
        rows[i, [GUN, SHOT]] = weapon
        if 0 < late <= 6:
            rows[i, SHOT, :, 3] += aim * 26 * late


def build(unit, out):
    listed, clips, levels, poses, paint = load(unit)
    J = idle.joints(np.concatenate([poses[clips[k]['first']:][:clips[k]['count']] for k in ('march', 'strike')]))
    head, colour = FIGURES[unit](levels, J)
    sheet = paint.reshape(-1, 3).copy()
    for l in levels:
        t = Texels(l, paint, [0])
        colour(t)
        t.shade(t.on(*head['heads']), 1.25 + .1 * t.bend)
        sheet[t.spot] = t.c
    if unit == 'musketman':
        fire(poses[clips['strike']['first']:][:clips['strike']['count']], J, clips['strike']['hit'], ends(levels[0], [1, 13]))
    looked(levels, poses, clips, J, **head)
    picture = Image.fromarray(np.rint(np.clip(sheet, 0, 255)).astype('u1').reshape(paint.shape))
    pack(out / f'unit-{unit}', {unit: levels}, picture, lossy=92, poses=poses, base=listed['base'], clips=clips)


if __name__ == '__main__':
    todo, folder = sys.argv[1:], ROOT / 'assets/tabletop'
    if '--out' in todo:
        i = todo.index('--out')
        folder = Path(todo[i + 1])
        del todo[i:i + 2]
    for name in todo or FIGURES:
        build(name, folder)
