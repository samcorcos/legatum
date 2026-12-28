"""Repaint and re-arm the Horseman, the Cataphract and the Knight (`unit-rider`) of the 3D map, from their shipped packs.

    python3 tools/art/tabletop/units/riders-early.py [UNIT ...] [--out DIR]

It needs NumPy and Pillow and reads the old packs from Git, so a second run gives the same files (byte for byte with NumPy
1.26 and Pillow 10.2). Bodies, joints and poses stay as they were: weapons, the Knight's helm and the Horseman's crest are new
shapes on the old bones, and the rest is paint. A texel is painted by the place on the model that it covers, so all three
levels get the same picture. Units are map units: x east, y south, z up. The horses face +y, so a rider's left is +x.
"""
import argparse, hashlib, importlib.util, io, json
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location('keshig', ROOT / 'tools/art/keshig/build.py')
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
K.SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'  # The last commit with the old packs.
UP = np.array([0, 0, 1.])


def light(c):
    return c @ [.3, .59, .11]


def mix(a, b, t):
    t = np.asarray(t, float)[..., None]
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t


def ease(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def grain(p, size):
    """Smooth noise in space, 0 to 1."""
    q = np.asarray(p) / size + 100
    i = np.floor(q).astype(int)
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for k in np.ndindex(2, 2, 2):
        a = np.sin((i + k) @ [127.1, 311.7, 74.7]) * 43758.5453
        out = out + (a - np.floor(a)) * np.prod(np.where(k, f, 1 - f), -1)
    return out


# --- What each texel covers ---------------------------------------------------


class Sheet:
    def __init__(self, source, levels):
        self.rgb = source['paint'].astype(float)
        h, w = self.rgb.shape[:2]
        K.SHEET = np.array([w, h])
        self.part, self.p, self.n = np.full((h, w), -1), np.zeros((h, w, 3)), np.zeros((h, w, 3))
        self.names = []
        near = [np.roll(self.rgb, (i, j), (0, 1)) for i in range(-3, 4) for j in range(-3, 4)]
        self.blur = sum(near) / len(near)
        for level, parts in enumerate(levels):
            for m in parts:
                self.cover(m, len(self.names))
                self.names.append((level, m))
        for _ in range(4):  # The bleed round each patch belongs to what it borders.
            for axis, by in ((0, 1), (0, -1), (1, 1), (1, -1)):
                near = np.roll(self.part, by, axis)
                take = (self.part < 0) & (near >= 0)
                for a in (self.p, self.n):
                    a[take] = np.roll(a, by, axis)[take]
                self.part[take] = near[take]

    def cover(self, m, number):
        spot = m.v['uv'] / 65535 * K.SHEET
        n = m.v['n'][:, :3] / 127
        for f in m.f:
            (ax, ay), (bx, by), (cx, cy) = t = spot[f]
            low, high = np.maximum(np.floor(t.min(0)).astype(int) - 1, 0), np.minimum(np.ceil(t.max(0)).astype(int) + 1, K.SHEET)
            area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            if abs(area) < 1e-6:
                continue
            y, x = np.mgrid[low[1]:high[1], low[0]:high[0]] + .5
            u, v = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / area, ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) / area
            hit = (u > -.03) & (v > -.03) & (u + v < 1.03)
            w = np.stack([1 - u - v, u, v], -1)[hit]
            box = np.s_[low[1]:high[1], low[0]:high[0]]
            self.part[box][hit] = number
            self.p[box][hit], self.n[box][hit] = w @ m.v['p'][f], w @ n[f]

    def on(self, test, paint):
        """Paint the texels of the parts for which `test(part)` holds: paint(colours, places, directions, level)."""
        for level in range(3):
            which = [i for i, (l, m) in enumerate(self.names) if l == level and test(m)]
            here = np.isin(self.part, which)
            if here.any():
                self.soft = self.blur[here]  # The old colours round each texel, for telling cloth from metal.
                n = self.n[here]
                self.rgb[here] = np.clip(paint(self.rgb[here], self.p[here], n / np.maximum(np.linalg.norm(n, axis=1), 1e-6)[:, None], level), 0, 255)

    def put(self, box, picture):
        x, y, w, h = box
        self.rgb[y:y + h, x:x + w] = np.clip(picture, 0, 255)


def bones(m):
    return set(K.main_bone(m.h).tolist())


def size(m):
    return np.ptp(m.v['p'], 0)


# --- New shapes ---------------------------------------------------------------


def shape(rows, box, bone, centre, us=None, vs=None, gloss=0):
    rows = np.asarray(rows, float)
    us = np.linspace(0, 1, rows.shape[1]) if us is None else us
    vs = np.linspace(0, 1, rows.shape[0]) if vs is None else vs
    m = K.outward(K.surface(rows, box, us, vs), centre).held((bone, 1))
    m.v['n'][:, 3], m.v['extra'][:, 1] = 127, gloss
    return m


def pole(old, bone, wide, radius, sides, length, blade, box, steel, top=0., foot=0.):
    """A shaft along the old one's line with a ridged leaf for a point. `wide` is the way in which the leaf is broad, `blade`
    its (share along, half width) from socket to tip, `top` and `foot` how much longer the weapon is than the old one."""
    p = old.v['p'].astype(float)
    axis = np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0]
    axis *= np.sign(axis[2])
    along = p @ axis
    low, high = along.min() - foot, along.max() + top
    # The shaft's own middle, from its foot: a point's corners need not lie evenly round it.
    end = p[along < along.min() + 1.5]
    head = p[along > along.max() - .2].mean(0)
    base = (end.max(0) + end.min(0)) / 2
    axis = (head - base) / np.linalg.norm(head - base)
    line = lambda s: base + axis * (s - base @ axis)  # noqa: E731
    side = np.asarray(wide, float) - axis * (axis @ wide)
    side /= np.linalg.norm(side)
    thin = np.cross(axis, side)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    neck = high - length
    ring = lambda s, r: line(s) + r * (np.cos(a)[:, None] * side + np.sin(a)[:, None] * thin)  # noqa: E731
    out = [shape([ring(neck + .3, radius), ring(low, radius)], box, bone, line((low + neck) / 2), gloss=20)]
    for x in (1, -1):
        for y in (1, -1):
            edge = [line(neck + s * length) + x * w * side for s, w in blade]
            ridge = [line(neck + s * length) + y * (.42 * w + .06) * thin for s, w in blade]
            u = (0, .5) if x * y > 0 else (1, .5)
            out.append(shape(np.stack([edge, ridge], 1), steel, bone, line(neck + length / 2), u, [1 - s for s, _ in blade], 150))
    return out


LEAF = [[(0, .5), (.12, .42), (.36, 1), (.7, .7), (1, .03)], [(0, .5), (.12, .42), (.36, 1), (.7, .7), (1, .03)], [(0, .55), (.34, 1), (.7, .72), (1, .03)]]


def leaf(level, width):
    return [(s, w * width) for s, w in LEAF[level]]


def steel(w, h, socket=(150, 108, 48)):
    """One half of a leaf in light, the other in shade, a bright edge, and a bronze socket at the foot."""
    x, y = np.meshgrid((np.arange(w) + .5) / w, (np.arange(h) + .5) / h)
    c = mix((205, 210, 214), (120, 126, 134), ease(x, .47, .53))
    c = c * (.88 + .24 * np.sin(y * 5 + x * 2) ** 2)[..., None]
    c = mix(c, (240, 243, 244), .8 * (np.minimum(x, 1 - x) < .09))
    c = mix(c, np.array(socket) * (1.25 - .7 * np.abs(x - .4))[..., None], y > .87)
    return mix(c, (52, 38, 26), (y > .855) & (y < .875))


def wood(w, h, colour):
    x, y = np.meshgrid((np.arange(w) + .5) / w, (np.arange(h) + .5) / h)
    p = np.stack([np.cos(x * 6.283) * 2, np.sin(x * 6.283) * 2, y * 9], -1)
    return np.array(colour) * (.78 + .44 * grain(p, .5))[..., None]


# --- Paint shared by the three ------------------------------------------------


def skin(c):
    """How much a colour is skin."""
    r, g, b = c.T
    return ease(r / np.maximum(g, 1), 1.22, 1.34) * ease(-r / np.maximum(g, 1), -2.0, -1.75) * ease(r, 74, 100) * ease(g / np.maximum(b, 1), 1.12, 1.2)


def lifted(c, floor, gain):
    """Lighter, the darkest most, with the drawing kept."""
    l = np.maximum(light(c), 1)
    return c * ((floor + gain * l) / l)[:, None]


def mail(c, p, n, level, colour=(128, 128, 128)):
    """Rings in rows. The old paint keeps only its broad shade."""
    cell = (.42, .5, .62)[level]
    row = p[:, 2] / cell
    k = np.floor(row)
    u = np.where(np.abs(n[:, 0]) > np.abs(n[:, 1]), p[:, 1], p[:, 0]) / cell + .5 * (k % 2)
    ring = np.hypot(u % 1 - .5, row % 1 - .5)
    shade = .74 + .4 * np.exp(-((ring - .33) / .15) ** 2) + .16 * (grain(p, 2.2) - .5)
    shade *= .8 + .28 * ease(n[:, 2], -.6, .5)
    return np.array(colour) * shade[:, None]


# --- The Cataphract -------------------------------------------------------------


def scales(p, wide, tall, middle, ends, round_):
    """Overlapping scales over a horse: rows go down from its back and round it. Gives each texel's shade, .3 to 1.4."""
    y = np.clip(p[:, 1], *ends)
    out = np.stack([p[:, 0], p[:, 1] - y], 1)
    far = np.hypot(*out.T)
    down = np.where(p[:, 2] > middle, round_ * np.arctan2(far, np.maximum(p[:, 2] - middle, 1e-6)), round_ * np.pi / 2 + middle - p[:, 2]) / tall
    along = (np.where(out[:, 0] > 0, 1, -1) * y + round_ * np.arctan2(out[:, 1], np.abs(out[:, 0])) * np.where(out[:, 0] > 0, 1, -1)) / wide
    shade, done = np.full(len(p), .42), np.zeros(len(p), bool)
    first = np.floor(down)
    for back in (1, 0):  # The upper row lies over the lower one.
        row = first - back
        u = along + .5 * (row % 2)
        x, v = u % 1 - .5, down - row
        tip = 1.42 - 1.35 * np.abs(x) ** 2.2 * 2
        hit = ~done & (v < tip)
        a = np.sin(row * 91.7 + np.floor(u) * 47.3) * 9631.7
        own = .87 + .26 * (a - np.floor(a))
        s = .5 + .62 * ease(v, .2, 1.05) - .1 * np.abs(x) - .2 * ease(tip - v, .16, .03) + .3 * np.exp(-((x + .16) / .13) ** 2 - ((v - .95) / .22) ** 2)
        shade[hit] = (s * own)[hit]
        done |= hit
    return shade


def cataphract(sheet, levels):
    red = lambda c: ease(c[:, 0] / np.maximum(c[:, 1], 1), 1.5, 1.9)  # noqa: E731

    def barding(c, p, n, level):
        s = scales(p, 1.3, 1.1, 22.5, (-6.5, 9.), 6.4)
        shade = .82 + .2 * ease(p[:, 2], 15.5, 25) + .1 * ease(n[:, 2], 0, .9)
        steel = np.array([150, 148, 145.]) * (s * shade)[:, None]
        steel = mix(steel, steel * [.96, .86, .74], ease(grain(p, 3.4), .5, .85) * .6)
        trim = lifted(c, 14, 1.12)
        return mix(steel, trim, red(c))

    sheet.on(lambda m: bones(m) <= {1, 2} and size(m)[1] > 25, barding)

    def armour(c, p, n, level):
        grey = light(c)
        plate = np.array([150, 148, 144.]) * (scales(p, .95, .85, 60, (-1.7, -1.7), 3.6) * np.clip(grey / 84, .6, 1.1))[:, None]
        keep = np.maximum(red(c), skin(c) * (p[:, 2] > 37.5))
        return mix(plate, lifted(c, 8, 1.1), keep)

    sheet.on(lambda m: bones(m) == {18, 19} and size(m)[2] > 8 and size(m)[0] < 10, armour)
    mailed = lambda c, p, n, level: mix(mail(c, p, n, level), c, red(sheet.soft))  # noqa: E731
    sheet.on(lambda m: bones(m) & {21, 25} and size(m)[2] > 4, mailed)
    sheet.on(lambda m: 18 in bones(m) and bones(m) & {23, 28} and size(m)[1] > 5, mailed)

    def cloak(c, p, n, level):
        return mix(c, lifted(c, 22, .78) * [1., .96, .94], red(c))

    sheet.on(lambda m: (bones(m) == {18, 19} and size(m)[0] > 10) or (bones(m) == {19} and size(m)[0] > 9), cloak)

    def coat(c, p, n, level):
        """A bay: warm brown above, darker below the knee."""
        low = ease(p[:, 2], 6, 12)
        return lifted(c, 9, 1.18) * mix((1.02, .98, .94), (1.06, .98, .9), low)

    horse = {1, 2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17}
    sheet.on(lambda m: bones(m) <= horse and not (bones(m) == {1}) and not bones(m) == {3} and not (bones(m) <= {1, 2} and size(m)[1] > 25), coat)
    face(sheet)
    wide = (.17, 1, 0)
    sheet.put(BOXES['wood'], wood(*BOXES['wood'][2:], (164, 112, 66)))
    sheet.put(BOXES['steel'], steel(48, 128))
    for level, parts in enumerate(levels):
        i, old = weapon(parts, 30)
        parts[i:i + 1] = pole(old, 30, wide, (.36, .39, .44)[level], (6, 5, 4)[level], 6.2, leaf(level, (.95, 1.05, 1.2)[level]), BOXES['wood'], BOXES['steel'])
        shine(parts, lambda m: bones(m) <= {1, 2} and size(m)[1] > 25, 110)
        shine(parts, lambda m: bones(m) == {20}, 120)
        shine(parts, lambda m: bones(m) == {18, 19} and size(m)[2] > 8 and size(m)[0] < 10, 90)


def face(sheet):
    def paint(c, p, n, level):
        l = light(c)
        return mix(c, lifted(c, 34, 1.02) * [1.04, 1, .98], skin(c) * ease(l, 45, 80))
    sheet.on(lambda m: bones(m) & {19, 20} and not bones(m) & {18, 25, 21, 22, 26} and size(m)[0] < 8, paint)


def shine(parts, test, gloss):
    for m in parts:
        if test(m):
            m.v['extra'][:, 1] = gloss


def weapon(parts, bone):
    """The largest part on a weapon's bone, and its number."""
    return max(((i, m) for i, m in enumerate(parts) if bones(m) == {bone}), key=lambda x: size(x[1])[2])


# --- The Horseman ----------------------------------------------------------------


def disc(m):
    """A shield's middle, the way it faces (outward, to the rider's left) and its reach."""
    p = m.v['p'].astype(float)
    middle = (p.max(0) + p.min(0)) / 2
    out = np.linalg.svd(p - p.mean(0), full_matrices=False)[2][2]
    return middle, out * np.sign(out[0]), np.linalg.norm(p - middle, axis=1).max()


def horseman(sheet, levels):
    shield = lambda m: bones(m) == {22} and size(m)[2] > 8  # noqa: E731

    def aspis(c, p, n, level):
        middle, out, reach = disc(next(m for m in levels[0] if shield(m)))
        q = p - middle
        q = q - (q @ out)[:, None] * out
        r = np.linalg.norm(q, axis=1) / reach
        up = UP - out * out[2]
        up /= np.linalg.norm(up)
        x, y = q @ np.cross(out, up), q @ up
        a = np.arctan2(x, y)
        sheen = .82 + .3 * ease(y - .5 * x, -4, 4.5) + .1 * (grain(p, .8) - .5)
        bronze = np.array([206, 152, 70.]) * sheen[:, None]
        blue = np.array([38, 58, 94.]) * (.8 + .4 * ease(y, -4, 4))[:, None]
        ray = np.abs((a / (2 * np.pi) * 12) % 1 - .5) * np.pi / 6 * r  # How far beside the nearest ray.
        star = (r < .24) | (ray < .068 * (.7 - r) / .5)
        front = mix(blue, np.array([232, 212, 160.]) * sheen[:, None], star)
        front = mix(front, bronze, (r > .78) | (r < .12))
        front = mix(front, (58, 36, 18), (np.abs(r - .78) < .012) | (np.abs(r - .125) < .012) | (r > .985))
        back = np.array([132, 88, 52.]) * (.8 + .4 * grain(p * [1, 1, .2], .5))[:, None]
        back = mix(back, (196, 146, 74), r > .86)
        back = mix(back, (70, 42, 24), (np.abs(x) < .42) & (r < .84))
        return mix(back, front, n @ out > 0)

    sheet.on(shield, aspis)
    face(sheet)
    box, (x, y, w, h) = BOXES['plume'], BOXES['plume']
    u, v = np.meshgrid((np.arange(w) + .5) / w, (np.arange(h) + .5) / h)
    band = np.floor(u * 11) % 2
    hair = .8 + .4 * grain(np.stack([u * 60, v * 3, 0 * u], -1), 1)
    plume = mix((226, 214, 190), (36, 52, 84), band) * hair[..., None]
    sheet.put(box, plume * (.72 + .34 * ease(np.abs(v - .5), .5, .1))[..., None])
    sheet.put(BOXES['wood'], wood(*BOXES['wood'][2:], (158, 98, 56)))
    sheet.put(BOXES['steel'], steel(48, 128, (206, 156, 72)))
    for level, parts in enumerate(levels):
        i, old = weapon(parts, 30)
        parts[i:i + 1] = pole(old, 30, (-.22, 1, 0), (.42, .43, .46)[level], (6, 5, 4)[level], 6, leaf(level, (.95, 1.05, 1.2)[level]), BOXES['wood'], BOXES['steel'])
        i = next(i for i, m in enumerate(parts) if bones(m) == {20} and np.isclose(m.v['p'][:, 2].max(), 44.9, atol=.12))
        parts[i:i + 1] = [crest(level)]
        shine(parts, shield, 110)
        shine(parts, lambda m: bones(m) & {20} and size(m)[2] > 5 and m.v['p'][:, 2].max() < 43.2, 90)


def crest(level):
    """A fan of horsehair over the helmet, from the brow to the nape."""
    n = (11, 8, 5)[level]
    turn = K.about(UP, -12)[:3, :3]
    middle = np.array([-.35, -1.55, 40.3])
    rows = []
    for t in np.linspace(0, 1, n + 1):
        a = np.radians(52 + 158 * t)
        way = turn @ np.array([0, np.cos(a), np.sin(a)])
        inner = 1.9 + .25 * np.sin(np.pi * t)
        outer = inner + 2.55 * np.sin(np.pi * min(t * 1.6 + .2, 1) / 2 + np.pi * .32 * max(t - .5, 0)) ** .7
        x = turn @ np.array([1., 0, 0])
        rows.append([middle + way * inner - .22 * x, middle + way * (outer - .35) - .5 * x, middle + way * outer,
                     middle + way * (outer - .35) + .5 * x, middle + way * inner + .22 * x])
    rows = np.array(rows).transpose(1, 0, 2)
    return shape(rows, BOXES['plume'], 20, middle)


# --- The Knight -------------------------------------------------------------------


def knight(sheet, levels):
    shield = lambda m: bones(m) == {21} and size(m)[2] > 8  # noqa: E731
    helm = lambda m: bones(m) == {19} and size(m)[2] > 5 and m.v['p'][:, 2].max() > 42  # noqa: E731
    i, old = weapon(levels[0], 26)
    grip = old.v['p'][:, :2].mean(0)

    def back(c, p, n, level):
        middle, out, _ = disc(next(m for m in levels[0] if shield(m)))
        q = p - middle
        along = np.cross(out, UP)
        x, z = q @ (along / np.linalg.norm(along)), q[:, 2]
        plank = np.array([164, 118, 74.]) * (.78 + .42 * grain(np.stack([x * 3, 0 * x, z * .35], 1), 1))[:, None]
        plank = mix(plank, (84, 54, 32), np.abs((x / 1.7) % 1 - .5) > .46)
        strap = (np.abs(z - 1.6 - .25 * x) < .42) | (np.abs(z + 1.6 - .25 * x) < .42)
        plank = mix(plank, (72, 44, 28), strap)
        gold = (c[:, 0] > 130) & (c[:, 2] < .62 * c[:, 0])
        return np.where(((n @ out < .1) & ~gold)[:, None], plank, c)

    sheet.on(shield, back)

    def body(c, p, n, level):
        old = sheet.soft
        grey = ease(-(old.max(1) - old.min(1)) / old.max(1), -.34, -.24) * ease(-light(old), -138, -122) * (old[:, 2] < 1.08 * old[:, 0])
        arm = (p[:, 0] < -2.6) & ((p[:, 2] > 30.4) | (p[:, 0] < -4.6) & (p[:, 1] > 1.5) & (p[:, 2] > 27))
        fist = arm & (np.hypot(*(p[:, :2] - grip).T) < 1.7)
        c = mix(c, mail(c, p, n, level), np.where(arm, 1., grey * (p[:, 2] > 17.5)))
        return np.where(fist[:, None], np.array([92, 66, 48]) * (.8 + .4 * grain(p, .4))[:, None], c)

    sheet.on(lambda m: {17, 18, 23, 24} <= bones(m), body)
    sheet.on(lambda m: bones(m) <= {18, 19, 23} and 19 in bones(m) and size(m)[0] > 3.8, lambda c, p, n, l: mail(c, p, n, l))
    sheet.on(lambda m: bones(m) == {20, 21}, body)
    sheet.on(lambda m: {20, 31} <= bones(m), lambda c, p, n, l: mix(c, lifted(c, 7, 1.12) * [1, 1, .92], c[:, 2] > c[:, 0] * 1.2))

    x, y, w, h = BOXES['helm']
    u, v = np.meshgrid((np.arange(w) + .5) / w * 2 - 1, (np.arange(h) + .5) / h)  # u 0 in front, v 0 at the crown
    c = np.array([166, 167, 168.]) * (.86 + .3 * np.exp(-((np.abs(u) - .3) / .1) ** 2) - .14 * ease(np.abs(u), .5, .9) + .1 * (grain(np.stack([u * 30, v * 20, 0 * u], -1), 1) - .5))[..., None]
    c = mix(c, (96, 100, 108), np.abs(v - .30) < .012)
    c = mix(c, (96, 100, 108), (np.abs(np.abs(u) - .5) < .008) & (v > .3))
    brass = np.array([214, 166, 76.]) * (1.08 - .3 * ease(v, .3, 1))[..., None]
    band = (np.abs(u) < .035) & (v > .3) | (np.abs(v - .47) < .062) & (np.abs(u) < .42) | (v > .94)
    edge = (np.abs(u) < .048) & (v > .3) | (np.abs(v - .47) < .082) & (np.abs(u) < .435) | (v > .92)
    c = mix(mix(c, (70, 52, 34), edge), brass, band)
    c = mix(c, (14, 12, 12), (np.abs(v - .47) < .026) & (np.abs(np.abs(u) - .2) < .17))
    holes = (np.hypot((np.abs(u) * 14 + .5) % 1 - .5, (v * 13) % 1 - .5) < .26) & (np.abs(u) > .07) & (np.abs(u) < .29) & (v > .615) & (v < .85)
    sheet.put(BOXES['helm'], mix(c, (26, 24, 26), holes))

    x, y, w, h = BOXES['wood']
    u, v = np.meshgrid((np.arange(w) + .5) / w, (np.arange(h) + .5) / h)
    stripe = (v * 9.5 + u) % 1
    c = mix((236, 226, 202), (44, 74, 132), (stripe > .5))
    c = mix(c, (200, 154, 70), np.minimum(np.abs(stripe - .5), np.minimum(stripe, 1 - stripe)) < .035)
    c = np.where((v > .60)[..., None], wood(w, h, (120, 78, 48)), c)
    c = mix(c, (212, 162, 74), (np.abs(v - .605) < .008) | (v < .014))
    sheet.put(BOXES['wood'], c * (.94 + .12 * grain(np.stack([u * 9, v * 80, 0 * u], -1), 1))[..., None])
    sheet.put(BOXES['steel'], steel(48, 128, (212, 162, 74)))
    for level, parts in enumerate(levels):
        i, old = weapon(parts, 26)
        parts[i:i + 1] = pole(old, 26, (-.22, 1, 0), (.46, .47, .52)[level], (7, 6, 4)[level], 5.6, leaf(level, (.95, 1.0, 1.15)[level]), BOXES['wood'], BOXES['steel'], top=5.5)
        i = next(i for i, m in enumerate(parts) if helm(m))
        parts[i:i + 1] = [great_helm(level)]


def great_helm(level):
    n = (14, 10, 8)[level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    turn = np.radians(14)  # He looks a little to his left.
    middle = np.array([.08, 0, 0])
    rows, vs = [], []
    # Height, reach and place on the picture. The face comes to a slight edge in front.
    for z, r, v in ((42.75, .02, 0), (42.45, 1.05, .16), (41.5, 1.68, .30), (39.6, 1.82, .5), (36.4, 1.86, 1)):
        if level == 2 and z == 39.6:
            continue
        reach = r * (1 + .1 * np.maximum(np.cos(a), 0) ** 3)
        rows.append(np.stack([middle[0] + reach * np.sin(a + turn), 1.1 * reach * np.cos(a + turn), np.full_like(a, z)], 1))
        vs.append(v)
    return shape(rows, BOXES['helm'], 19, (.08, 0, 40), vs=vs, gloss=120)


# --- Files -------------------------------------------------------------------------

UNITS = {'horseman': horseman, 'cataphract': cataphract, 'rider': knight}
BOXES = {'wood': (8, 1032, 64, 512), 'steel': (80, 1032, 48, 128), 'plume': (136, 1032, 256, 48), 'helm': (136, 1088, 256, 144)}


def build(unit, folder):
    source = K.pack(unit)
    if source['paint'].shape[0] < 1544:  # The Horseman's and the Knight's sheets end sooner.
        BOXES['wood'] = (8, 1032, 64, 368)
    else:
        BOXES['wood'] = (8, 1032, 64, 512)
    levels = [K.parts(source, level) for level in range(3)]
    sheet = Sheet(source, levels)
    UNITS[unit](sheet, levels)
    meshes = [K.join(parts) for parts in levels]
    listed, model = source['manifest'], source['manifest']['models'][unit]
    was = [l['indices'][1] // 3 for l in model['levels']]
    rows, corners, indices = [], 0, 0
    for m in meshes:
        rows.append({'corners': [corners, len(m.v)], 'indices': [indices, m.f.size]})
        corners, indices = corners + len(m.v), indices + m.f.size
    picture = io.BytesIO()
    Image.fromarray(np.rint(sheet.rgb).astype('u1')).save(picture, 'WEBP', quality=listed['paint']['quality'], method=6)
    files = {
        'mesh.v': b''.join(m.v.tobytes() for m in meshes), 'mesh.i': b''.join(m.f.astype('<u2').tobytes() for m in meshes),
        'skin.v': b''.join(m.h.tobytes() for m in meshes), 'poses.f32': source['poses'].tobytes(), 'paint.webp': picture.getvalue(),
    }
    p = np.concatenate([m.v['p'] for m in meshes])
    model |= {'levels': rows, 'high': round(float(p[:, 2].max()), 3), 'radius': round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}
    listed['sha256'] = {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (folder / name).write_bytes(data)
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
    print(unit, 'triangles', was, '->', [len(m.f) for m in meshes], 'corners', [len(m.v) for m in meshes], sum(map(len, files.values())), 'bytes')


if __name__ == '__main__':
    a = argparse.ArgumentParser()
    a.add_argument('units', nargs='*', default=[])
    a.add_argument('--out', type=Path, default=ROOT / 'assets/tabletop')
    a = a.parse_args()
    for unit in a.units or UNITS:
        build(unit, a.out / f'unit-{unit}')
