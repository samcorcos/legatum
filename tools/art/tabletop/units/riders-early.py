"""Repaint and re-arm the Horseman, the Cataphract and the Knight (`unit-rider`) of the 3D map, from their shipped packs.

    python3 tools/art/tabletop/units/riders-early.py [UNIT ...] [--out DIR]

It needs NumPy and Pillow and reads the old packs from Git, so a second run gives the same files (byte for byte with NumPy
1.26 and Pillow 10.2). Run `idle.py` for the three afterwards. Horses, legs, saddles, bases and the bays' riders' bodies and faces
come from the old packs. New shapes on the old bones: weapons, all arms and hands, the Knight's body, helm, cloak and rein, the
Horseman's crest and the Cataphract's helmet. All movements are new (`riding.py`). A texel is painted by the place on the model that
it covers, so all three levels get the same picture. Units are map units: x to the rider's left, y ahead, z up.

What the kit follows. Horseman: no stirrups or saddle, and the right hand goes up for the blow (Xenophon, On the Art of Horsemanship
12.6). Cataphract: no stirrups, and a lance that "needed both hands" (Libanius, Oration 59, on the armoured Persian horse). Knight:
the closed helm with sights and breaths that hid the face from about 1200 (the Metropolitan Museum's essay "Arms and Armor in
Medieval Europe"), mail, surcoat and trapper, his lance couched under the arm.
"""
import argparse, hashlib, importlib.util, io, json, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location('keshig', ROOT / 'tools/art/keshig/build.py')
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
K.SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'  # The last commit with the old packs.
sys.path.insert(0, str(Path(__file__).parent))
import riding as R  # noqa: E402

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


# --- Arms, hands and bodies ---------------------------------------------------------


def tube(path, radii, sides, box, weights, side=(1, 0, 0), vs=None, wave=None, gloss=0):
    """A skin round a bent line: a ring at each point, its two half widths, and the bones that hold it."""
    path, radii = np.asarray(path, float), np.asarray(radii, float).reshape(len(path), -1)
    step = np.diff(path, axis=0)
    step /= np.linalg.norm(step, axis=1)[:, None]
    along = np.concatenate([step[:1], step[1:] + step[:-1], step[-1:]])
    along /= np.linalg.norm(along, axis=1)[:, None]
    a = np.linspace(0, 2 * np.pi, sides + 1)
    rows, side = [], np.asarray(side, float)
    for p, t, r in zip(path, along, radii):
        side = side - t * (t @ side)
        side /= np.linalg.norm(side)
        up = np.cross(t, side)
        rows.append(p + r[0] * np.cos(a)[:, None] * side + r[-1] * np.sin(a)[:, None] * up)
    rows = np.array(rows)
    if wave is not None:
        rows = wave(rows)
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    m = K.outward(K.surface(rows, box, np.linspace(0, 1, sides + 1), far / far[-1] if vs is None else vs), path.mean(0))
    # `outward` looks from one middle, which a bent tube may leave: look from the line instead.
    q = m.v['p'].astype(float)
    near = path[np.linalg.norm(q[:, None] - path, axis=2).argmin(1)]
    if ((q - near) * m.v['n'][:, :3]).sum() < 0:
        m.f = m.f[:, ::-1]
        m.v['n'][:, :3] *= -1
    m.v['n'][:, 3], m.v['extra'][:, 1] = 127, gloss
    m.h[:] = 0
    ring = np.linalg.norm(q[:, None] - rows.reshape(-1, 3), axis=2).argmin(1) // (sides + 1)
    for i, k in enumerate(ring):
        hold(m.h[i], weights[k])
    return m


def hold(h, shares):
    left = 255
    for j, (bone, share) in enumerate(shares):
        n = left if j == len(shares) - 1 else round(255 * share)
        h[j], h[4 + j] = bone, n
        left -= n


def norm(v):
    return np.asarray(v, float) / np.linalg.norm(v)


class Arm:
    """An arm in the standing pose: from the shoulder to a fist that is closed round a line. `axis` runs out at the thumb."""

    def __init__(self, left, shoulder, grip, axis, pole, upper, fore, thick):
        self.left, self.shoulder, self.grip, self.axis = left, np.asarray(shoulder, float), np.asarray(grip, float), norm(axis)
        d = norm(self.grip - self.shoulder)
        for _ in range(30):  # The hand goes on from the forearm, square to what it holds.
            d = norm(d - self.axis * (self.axis @ d))
            palm = np.cross(d, self.axis) * (-1 if left else 1)
            self.wrist = self.grip - 1.35 * d - (thick + .42) * palm
            far = np.linalg.norm(self.wrist - self.shoulder)
            along = (self.wrist - self.shoulder) / far
            if far > .995 * (upper + fore):
                raise ValueError(f'the arm is {far - upper - fore:.2f} short')
            x = (upper ** 2 - fore ** 2 + far ** 2) / (2 * far)
            side = norm(np.asarray(pole, float) - along * (along @ np.asarray(pole, float)))
            self.elbow = self.shoulder + along * x + side * np.sqrt(upper ** 2 - x ** 2)
            d = norm(.5 * d + .5 * norm(self.wrist - self.elbow))
        d = norm(d - self.axis * (self.axis @ d))
        self.d, self.palm, self.thick = d, np.cross(d, self.axis) * (-1 if left else 1), thick

    def line(self, s):
        """0 at the shoulder, 1 at the elbow, 2 at the wrist."""
        s = np.asarray(s, float)[:, None]
        # The elbow is round: cut its corner a little.
        p = np.where(s < 1, self.shoulder + (self.elbow - self.shoulder) * s, self.elbow + (self.wrist - self.elbow) * (s - 1))
        middle = (self.shoulder + (self.wrist - self.elbow) + self.elbow) / 2 - self.elbow  # Towards the inside of the bend.
        return p + norm(middle) * .22 * np.exp(-((s - 1) / .13) ** 2)

    def sleeve(self, marks, radii, sides, box, bones, inner=(), gloss=0, shut=False):
        """`bones` are chest, upper arm, forearm and hand. `inner` are points before the shoulder, inside the body."""
        chest, upper, fore, hand = bones
        path = np.concatenate([np.reshape(inner, (-1, 3)), self.line(marks)])
        held = [[(chest, 1)]] * len(inner)
        for s in marks:
            c, f, h = 1 - ease(s, -.12, .22), ease(s, .84, 1.16), ease(s, 1.84, 2.1) if hand != fore else 0
            held.append([(upper, (1 - c) * (1 - f)), (chest, c), (hand, h), (fore, f * (1 - h))])
        radii = [np.ravel(radii[0]) * .9] * len(inner) + [np.ravel(r) for r in radii]
        if shut:  # The open end turns in to the wrist, so nobody looks up a sleeve.
            path, radii, held = np.concatenate([path, path[-1:] - .06 * norm(path[-1] - path[-2])]), [*radii, np.array([.5])], [*held, held[-1]]
        return tube(path, radii, sides, box, held, self.axis, gloss=gloss)

    def fist(self, level, bones, box, thumb, scale=1.):
        """Four fingers closed round the line, the back of the hand, and the thumb laid over them. Returns its parts."""
        fore, hand = bones
        g, a, d, n, r = self.grip, self.axis, self.d, self.palm, self.thick
        s = scale
        ways = (13, 5, 2)[level]  # Bands across the fingers: a groove between each two.
        turns = (9, 5, 4)[level]
        rows = []
        for i, x in enumerate(np.linspace(-1, 1, ways + 1)):
            row = []
            finger = .5 - .5 * np.cos((x + 1) * 4 * np.pi) if level == 0 else .8 if level == 1 else .9
            edge = 1 - .55 * abs(x) ** 6
            for t in np.linspace(-55, 262, turns + 1):
                w = np.radians(t)
                way = -n * np.cos(w) + d * np.sin(w)
                thick = np.interp(t, (-55, 0, 60, 95, 180, 235, 262), (.55, .72, .72, .70, .62, .54, .22)) * s
                thick *= edge * (1 - .22 * (1 - finger) * ease(t, 20, 70))
                row.append(g + way * (r + thick) + a * x * (.98 - .12 * ease(t, 60, 250)) * s)
            rows.append(row)
        rows = np.array(rows)
        ends = [np.array([g + norm(p - g - a * (a @ (p - g))) * r * .8 + a * (a @ (p - g)) for p in rows[k]]) for k in (0, -1)]
        if level < 2:
            rows = np.concatenate([ends[:1], rows, ends[1:]])
        m = K.outward(K.surface(rows, box, np.linspace(0, 1, rows.shape[1]), np.linspace(0, 1, len(rows))), g).held((hand, 1))
        m.v['n'][:, 3] = 127
        heel = [self.wrist - d * .15, self.wrist + d * .55, g - n * (r + .32 * s) - d * .35, g - n * (r + .28 * s) + d * .45 * s]
        wide = [(.62, .52), (.74, .54), (.92, .46), (.8, .3)]
        held = [[(hand, .6), (fore, .4)], [(hand, 1)], [(hand, 1)], [(hand, 1)]] if hand != fore else [[(fore, 1)]] * 4
        keep = (0, 1, 2, 3) if level < 2 else (0, 2)
        out = [m, tube([heel[k] for k in keep], [np.multiply(wide[k], s) for k in keep], (8, 6, 4)[level], thumb, [held[k] for k in keep], a)]
        if level < 2:
            line = [g - d * (r + .5) - n * (r + .1) + a * .5, g - d * (r + .62) + n * .25 + a * .95, g - d * .25 + n * (r + .72) + a * .82, g + d * .55 + n * (r + .62) + a * .55]
            out.append(tube(line, np.array([.42, .38, .34, .2])[:, None] * s, (6, 4)[level], thumb, [[(hand, 1)]] * 4, a))
        return out


def spread(box, colour):
    """Paint for a patch: colour(u, v) over the whole of it."""
    x, y, w, h = box
    u, v = np.meshgrid((np.arange(w) + .5) / w, (np.arange(h) + .5) / h)
    return np.clip(colour(u, v), 0, 255)


def flesh(tone, veins=0.):
    def paint(u, v):
        """Skin on an arm: rounder light along it, a crease in the elbow, tendons at the wrist."""
        c = np.array(tone, float) * (.95 + .12 * grain(np.stack([np.cos(u * 6.283) * 2, np.sin(u * 6.283) * 2, v * 9], -1), .9))[..., None]
        muscle = .10 * np.sin(v * np.pi * 2.05 - .5) * np.cos(u * 6.283 * 2)
        c = c * (1 + muscle)[..., None]
        c = mix(c, c * [.74, .62, .56], .8 * np.exp(-((v - .53) / .03) ** 2) * (.5 + .5 * np.cos(u * 6.283)))
        return mix(c, c * [1.05, .9, .86], ease(v, .7, 1))
    return paint


def fingers(tone, dark=(.5, .36, .3)):
    """The fist's own patch: v runs across the four fingers, u round them from the heel of the hand to the tips."""
    def paint(u, v):
        x = np.clip((v - 1 / 15) / (13 / 15), 0, 1) * 4 % 1
        gap = np.exp(-(np.minimum(x, 1 - x) / .13) ** 2) * ease(u, .24, .36)
        c = np.array(tone, float) * (1.02 - .1 * ease(u, .5, 1))[..., None]
        for at_ in (.40, .60, .80):  # Knuckles: lighter on the bone, a crease beside it.
            c = mix(c, c * [1.12, 1.08, 1.05], .8 * np.exp(-((u - at_) / .035) ** 2) * (1 - gap))
            c = mix(c, c * [.8, .7, .66], .5 * np.exp(-((u - at_ - .05) / .012) ** 2))
        c = mix(c, c * [1.1, 1.0, .95], np.exp(-((u - .955) / .03) ** 2))
        return mix(c, np.array(tone) * dark, .85 * gap)
    return paint


def rings(colour, wide, tall, cell=(9, 10)):
    """Mail on a patch: rows of rings, staggered."""
    def paint(u, v):
        h, w = u.shape
        row = v * h / cell[1]
        k = np.floor(row)
        x = u * w / cell[0] + .5 * (k % 2)
        r = np.hypot(x % 1 - .5, (row % 1 - .5) * 1.05)
        shade = .60 + .62 * np.exp(-((r - .34) / .13) ** 2) + .1 * np.exp(-(((x % 1 - .36) ** 2 + (row % 1 - .28) ** 2) / .012))
        shade = shade * (.92 + .16 * grain(np.stack([u * wide, v * tall, 0 * u], -1), .8))
        return np.array(colour, float) * shade[..., None]
    return paint


class Room:
    """Free places on a sheet, handed out from left to right."""

    def __init__(self, *areas):
        self.areas = [list(a) + [0, 0, 0] for a in areas]  # x, y, w, h, then where the shelf stands and how high it is.

    def __call__(self, w, h):
        for a in self.areas:
            if a[4] + w > a[2]:
                a[4], a[5], a[6] = 0, a[5] + a[6], 0
            if a[4] + w <= a[2] and a[5] + h <= a[3]:
                box = (a[0] + a[4] + 4, a[1] + a[5] + 4, w - 8, h - 8)
                a[4], a[6] = a[4] + w, max(a[6], h)
                return box
        raise ValueError('the sheet is full')


def padded(sheet, box, picture, pad=4):
    """A patch, with its edge carried out over its margin."""
    x, y, w, h = box
    assert (sheet.part[y - pad:y + h + pad, x - pad:x + w + pad] < 0).all(), 'a patch would cover a part of the old picture'
    sheet.rgb[y - pad:y + h + pad, x - pad:x + w + pad] = np.clip(np.pad(picture, ((pad, pad), (pad, pad), (0, 0)), 'edge'), 0, 255)


BARE = [-.12, .1, .3, .5, .72, .88, 1., 1.12, 1.3, 1.55, 1.82, 2.], [1.42, 1.52, 1.38, 1.28, 1.12, 1.0, 1.02, 1.02, 1.12, .95, .72, .62]
MAIL = [-.12, .12, .35, .65, .85, 1., 1.15, 1.4, 1.7, 1.93], [1.5, 1.66, 1.56, 1.42, 1.3, 1.28, 1.26, 1.24, 1.05, .92]


def ringed(which, level):
    """Fewer rings for the lighter copies, always with some round the elbow."""
    marks, radii = which
    n = len(marks)
    middle = marks.index(1.)
    pick = range(n) if level == 0 else sorted({0, 2, middle - 1, middle, middle + 1, n - 3, n - 1}) if level == 1 else [0, middle - 1, middle + 1, n - 1]
    return [marks[i] for i in pick], [radii[i] for i in pick]

def trunk(level, rows, box, low, high, bones, sides, square=2.6, gloss=0):
    """A body as rings (height, middle x, middle y, half width, half depth), seam behind. The hips' bone gives way to the chest's from
    `low` to `high`, and the chest's to the head's over the neck."""
    n = sides[level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    out = []
    for z, x, y, wide, deep in rows:
        s, c = np.sin(a), np.cos(a)
        r = (np.abs(s) ** square + np.abs(c) ** square) ** (-1 / square) if wide > 1.6 else 1
        out.append(np.stack([x + wide * r * s, y + deep * r * c, np.full_like(a, z)], 1))
    out = np.array(out)
    z = out[:, 0, 2]
    m = K.outward(K.surface(out, box, np.linspace(0, 1, n + 1), (z - z[0]) / (z[-1] - z[0])), out.reshape(-1, 3).mean(0))
    m.v['n'][:, 3], m.v['extra'][:, 1] = 127, gloss
    hips, chest, head = bones
    m.h[:] = 0
    for i, h in enumerate(m.v['p'][:, 2]):
        t, k = float(ease(h, low, high)), float(ease(h, 37.6, 39.6))
        hold(m.h[i], [(hips, 1 - t), (head, t * k), (chest, t * (1 - k))])
    return m


def on_trunk(rows):
    """Places of a trunk's patch, for painting it by place."""
    rows = np.array(rows, float)

    def places(u, v):
        z = rows[0, 0] + v * (rows[-1, 0] - rows[0, 0])
        x, y, wide, deep = (np.interp(z, rows[:, 0], rows[:, k]) for k in (1, 2, 3, 4))
        a = (u * 2 - 1) * np.pi
        return x + wide * np.sin(a), y + deep * np.cos(a), z, a
    return places


def nodded(parts, bone, joint, degrees):
    """Turn the head in the standing pose about where it sits: x lifts the chin, z looks to his right."""
    m = K.framed(R.turn(*degrees), joint - R.turn(*degrees) @ joint)
    for part in parts:
        share = (np.where(part.h[:, :4] == bone, part.h[:, 4:], 0).sum(1) / 255)[:, None]
        if share.any():
            p, n = part.v['p'].astype(float), part.v['n'][:, :3].astype(float)
            part.v['p'] = p * (1 - share) + (p @ m[:3, :3].T + m[:3, 3]) * share
            part.v['n'][:, :3] = K.unit_bytes(n * (1 - share) + n @ m[:3, :3].T * share)


def near_line(y, z, a, b):
    """How far places (y, z) are from a line between two."""
    a, b = np.array(a, float), np.array(b, float)
    t = np.clip(((y - a[0]) * (b - a)[0] + (z - a[1]) * (b - a)[1]) / ((b - a) @ (b - a)), 0, 1)
    return np.hypot(y - a[0] - t * (b - a)[0], z - a[1] - t * (b - a)[1])


def horse_face(sheet, middle, yaw, wide, coat, muzzle, nose, tack=False):
    """Eyes with a lid and a light in them, nostrils and a mouth, laid on by place, so both sides and all copies agree. `middle` lies
    between the eyes and `wide` is how far out they are. `tack` adds the Knight's: a steel plate down the face and a leather bridle."""
    ahead = np.array([np.sin(np.radians(yaw)), np.cos(np.radians(yaw)), 0])
    side = np.array([ahead[1], -ahead[0], 0])

    def paint(c, p, n, level):
        q = p - middle
        u, y, z = np.abs(q @ side), q @ ahead, q[:, 2]
        out = np.abs(n @ side)
        coat_ = np.array(coat, float) * (.84 + .16 * ease(n[:, 2], -.7, .7) + .12 * (grain(p, .9) - .5))[:, None]
        face_ = p[:, 1] > middle[1] - 3.2
        if tack:  # His coat was streaked with the bridle's brown.
            c = mix(coat_, c, ease(-p[:, 1], -4, 0))
        else:  # The forelock's paint had run over the near eye.
            patch = ease(-np.maximum(np.abs(y - .15) / 1.15, np.abs(z + .15) / 1.25), -1, -.75) * ease(out, .45, .65)
            c = mix(c, coat_, patch)
        dark = ease(-z, 3.6, 5.6) * face_
        c = mix(c, np.array(muzzle, float) * (.9 + .2 * grain(p, .7))[:, None], dark * (.85 if tack else .55))
        if tack:  # The reins and the bit.
            far = np.stack([np.abs(p[:, 0]), p[:, 1], p[:, 2]], 1) - (1.25, 14.7, 24.2)
            on = np.clip(far @ (1.1, -5.7, .1) / 33.7, 0, 1)
            c = np.where((np.linalg.norm(far - on[:, None] * (1.1, -5.7, .1), axis=1) < .76 - .26 * ease(on, .7, 1))[:, None], np.array([104, 66, 42.]) * (.9 + .2 * grain(p, .4))[:, None], c)
            c = np.where(((far[:, 0] > -.45) & (np.abs(far[:, 1] - .45) < .85) & (p[:, 2] < 24.75))[:, None], np.array([150, 150, 152.]) * (.85 + .3 * ease(n[:, 2], -.5, .8))[:, None], c)
            front = n @ (ahead * .87 + [0, 0, .5])
            half = 1.12 - .06 * np.abs(z)
            plate = (front > .1) & (u < half) & (z > -3.5) & (z < 2.7) & face_
            steel_ = np.array([176, 178, 182.]) * (.82 + .3 * np.exp(-(u / .3) ** 2) + .1 * np.abs(u))[:, None]
            c = np.where(plate[:, None], steel_, c)
            c = mix(c, (206, 160, 82), plate & ((u > half - .2) | (z < -3.22) | (z > 2.42)))
            leather = np.array([104, 66, 42.]) * (.9 + .2 * grain(p, .4))[:, None]
            strap = (near_line(y, z, (-1.6, 2.3), (.55, -4.0)) < .2) | (np.abs(z + 2.75 - .1 * y) < .19) & (y < 3) | (near_line(y, z, (-1.6, 2.3), (.5, 1.75)) < .17)
            c = np.where((strap & ~plate & face_ & (out > .25))[:, None], leather, c)
            c = mix(c, (206, 160, 82), face_ & (out > .3) & ((np.hypot(y - .1, z + 2.75) < .34) | (np.hypot(y + 1.6, z - 2.3) < .36)))
        r = np.hypot(y / .46, (z - .05 + .12 * y) / .32)
        eye = (u > .5 * wide) & (out > .3)
        c = mix(c, c * [.5, .46, .44], eye * ease(-r, -1.75, -1.1))
        c = mix(c, c * 1.35 + 8, eye * np.exp(-(((z - .62) / .13) ** 2 + (y / .6) ** 2)))
        c = np.where((eye & (r < 1))[:, None], np.array([26, 17, 13.]), c)
        c = np.where((eye & (np.hypot(y - .1, z - .17) < .12))[:, None], np.array([235, 232, 225.]), c)
        hole = np.hypot((y - nose[1]) / .42, (z - nose[2]) / .36) + 2.5 * np.clip(np.abs(u - nose[0]) - .42, 0, 9)
        c = mix(c, c * 1.2 + 6, face_ * np.exp(-((hole - 1.35) / .25) ** 2) * .6)
        c = np.where((face_ & (hole < 1))[:, None], np.array([30, 20, 18.]), c)
        lips = near_line(y, z, (nose[1] - 1.9, nose[2] - .75), (nose[1] + .6, nose[2] - 1.0)) < .085
        return np.where((face_ & lips)[:, None], np.array([36, 24, 20.]), c)
    return paint


# --- The three men, dressed anew --------------------------------------------------------


def shaft(old):
    """The old weapon's middle line: its foot and its way up."""
    p = old.v['p'].astype(float)
    axis = np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0]
    axis *= np.sign(axis[2])
    along = p @ axis
    end, head = p[along < along.min() + 1.5], p[along > along.max() - .2].mean(0)
    base = (end.max(0) + end.min(0)) / 2
    return base, norm(head - base)


def held_at(line, z):
    base, axis = line
    return base + axis * (z - base[2]) / axis[2]


def drop(parts, test):
    parts[:] = [m for m in parts if not test(m)]


def cut(m, gone):
    """A part without the triangles that `gone` picks by their places and main bones."""
    p, b = m.v['p'].astype(float)[m.f], K.main_bone(m.h)[m.f]
    return m.pick(~gone(p, b))


def joints(right, left):
    return {'r.upper': right.shoulder, 'r.fore': right.elbow, 'r.hand': right.wrist, 'grip': right.grip, 'axis': right.axis,
            'l.upper': left.shoulder, 'l.fore': left.elbow, 'l.grip': left.grip, 'l.axis': left.axis} | ({'faces': left.faces} if hasattr(left, 'faces') else {})


SKIN = (204, 146, 106)


def belting(u, v):
    """A leather belt, its buckle in front."""
    c = np.array([104, 64, 38.]) * (.9 + .3 * grain(np.stack([u * 40, v * 3, 0 * u], -1), 1))[..., None]
    x, y = np.abs(u - .5), np.abs(v - .5)
    return mix(mix(c, (58, 36, 22), y > .38), (214, 164, 78), (x < .035) & (y < .42) & ~((x < .02) & (y < .22)))


HORSE = set(range(1, 18))


def ray(m, start, way):
    """How far along `way` the part is from `start`: the nearest crossing, or infinity."""
    t = m.v['p'][m.f].astype(float)
    a, u, v = t[:, 0], t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
    h = np.cross(way, v)
    det = (u * h).sum(1)
    det[np.abs(det) < 1e-9] = 1e9
    s = start - a
    q = np.cross(s, u)
    i, j, far = (s * h).sum(1) / det, q @ way / det, (v * q).sum(1) / det
    hit = (i >= 0) & (j >= 0) & (i + j <= 1) & (far > 0)
    return far[hit].min() if hit.any() else np.inf


def leather(u, v):
    return np.array([104, 66, 42.]) * (.9 + .2 * grain(np.stack([u * 9, v * 40, 0 * u], -1), 1))[..., None]


def carry(parts, arm, level, bone, box, way, middle, band, thick, low=0., bar=None, flat=1., room=-.06):
    """Lay the shield against the forearm and fasten it: `way` is about where it faces, `middle` and `band` where along the arm its
    middle and its strap are, `thick` the arm there, `low` how far it hangs. `bar` is the reach of a grip through the fist, if it has
    one. `flat` takes depth out of a dished shield, whose rim would cut into the arm, and `room` stands it off. Shield, forearm and strap share one bone, so what touches here touches in every pose."""
    m = next(m for m in parts if bones(m) == {bone} and size(m)[2] > 8)
    at_, out, _ = disc(m)
    fore = norm(arm.wrist - arm.elbow)
    new = norm(np.asarray(way, float) - fore * (fore @ np.asarray(way, float)))

    def frame(o):
        up = norm(UP - o * (o @ UP))
        return np.stack([o, np.cross(up, o), up], 1)
    r = frame(new) @ frame(out).T
    seat = arm.line([band])[0]
    p = m.v['p'].astype(float) - at_
    p = (p - (1 - flat) * (p @ out)[:, None] * out) @ r.T + arm.line([middle])[0] - low * UP + 20 * new
    m.v['p'] = p
    p += (thick + room - ray(m, seat, new)) * new
    m.v['p'] = p
    n = m.v['n'][:, :3].astype(float)
    n = (n + (1 / flat - 1) * (n @ out)[:, None] * out) @ r.T
    m.v['n'][:, :3] = np.rint(n / np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None] * 127)
    side = norm(np.cross(fore, new))

    def strap(points, wide, flat):
        """A strap whose two ends go into the back of the shield."""
        ends = [q + new * (ray(m, q, new) + .05) for q in (points[0], points[-1])]
        line = [ends[0], *points, ends[1]]
        assert all(np.isfinite(e).all() for e in ends), 'a strap misses the shield'
        parts.append(tube(line, np.tile([wide, flat], (len(line), 1)), (6, 4, 3)[level], box, [[(bone, 1)]] * len(line), fore))
    turns = np.radians(np.linspace(-90, 90, (7, 5, 3)[level]))
    strap([seat + (thick + .1) * (np.sin(a) * side - np.cos(a) * new) for a in turns], .5, .13)
    arm.faces = new
    if bar:
        strap([arm.grip + arm.axis * k for k in (-bar, -.8 * bar, .8 * bar, bar)], .24, .2)


def dress_horseman(sheet, levels, line):
    """A sleeveless tunic with a belt and baldric, bare arms with bracers, and hands that close on spear and reins."""
    right = Arm(False, (-3.75, -1.85, 35.65), held_at(line, 36.6), line[1], (-.5, -.5, -1), 5.3, 4.9, .42)
    left = Arm(True, (3.4, -2.1, 35.65), (1.25, 5.1, 31.3), (-.2, .5, .85), (.55, -.5, -1), 5.3, 4.9, .2)
    room = Room((280, 1104, 720, 296), (1420, 776, 364, 624))
    box = {'trunk': room(344, 200), 'belt': room(264, 40), 'arm': room(136, 200), 'fist': room(136, 136), 'thumb': room(72, 72), 'bracer': room(136, 64), 'strap': room(40, 40)}
    rows = [(29.8, -.2, -1.6, 3.35, 2.45), (30.8, -.2, -1.65, 3.1, 2.25), (32.4, -.2, -1.7, 3.55, 2.45), (34.2, -.2, -1.7, 4.0, 2.6), (35.6, -.2, -1.75, 4.05, 2.4),
            (36.6, -.2, -1.85, 3.65, 1.95), (37.2, -.2, -1.95, 2.7, 1.65), (37.7, -.22, -1.95, 1.75, 1.45), (38.4, -.25, -1.85, 1.38, 1.35), (39.9, -.3, -1.6, 1.25, 1.3)]

    def tunic(u, v):
        x, y, z, a = on_trunk(rows)(u, v)
        front = np.cos(a) > 0
        fold = np.sin(a * 13 + 1.4 * np.sin(z * .9) + .8 * (z - 30)) * ease(-z, -35.5, -31.5) + .6 * np.sin(a * 5 + z * 1.7)
        c = np.array([222, 208, 180.]) * (.93 + .06 * fold + .05 * (grain(np.stack([x, y, z], -1), .6) - .5) - .1 * ease(-z, -32, -30.5))[..., None]
        skin = np.array(SKIN, float) * (.98 - .12 * ease(-z, -39.4, -38.6) + .06 * np.sin(a * 2) ** 2)[..., None]
        collar = 36.95 - 1.0 * np.exp(-(a / .5) ** 2) - .25 * np.exp(-((np.abs(a) - np.pi) / .7) ** 2) + .12 * np.abs(np.sin(a))
        c = mix(c, (176, 156, 122), np.abs(z - collar + .12) < .1)
        c = mix(c, skin, z > collar)
        c = mix(c, c * [.72, .6, .55], .6 * np.exp(-((z - collar - .06) / .12) ** 2) * (z > collar))
        # The strap runs from his right shoulder to his left hip, in front and behind.
        off = ((x + 2.35) * (37.2 - 30.6) + (z - 37.2) * (2.9 + 2.35)) / np.hypot(37.2 - 30.6, 2.9 + 2.35)
        strap = np.abs(off) < .52
        leather = np.array([112, 70, 42.]) * (.85 + .3 * grain(np.stack([x * 2, y * 2, z * 2], -1), .5))[..., None]
        c = mix(c, c * .62, (np.abs(off - .2) < .72) & ~strap)
        c = np.where(strap[..., None], mix(leather, (62, 38, 24), np.abs(np.abs(off) - .44) < .08), c)
        stud = np.hypot(off, (z - 35.3) * 1.3) < .5
        return mix(mix(c, (214, 164, 78), stud & front), (120, 80, 34), front & (np.abs(np.hypot(off, (z - 35.3) * 1.3) - .5) < .08))

    sheet.on(lambda m: {1, 2, 3} <= bones(m) <= HORSE, horse_face(sheet, np.array([1.36, 17.85, 30.45]), 10, 1.75, (112, 64, 38), (74, 50, 42), (.72, 3.45, -5.0)))
    padded(sheet, box['trunk'], spread(box['trunk'], tunic))
    padded(sheet, box['belt'], spread(box['belt'], belting))
    padded(sheet, box['strap'], spread(box['strap'], leather))
    padded(sheet, box['arm'], spread(box['arm'], flesh(SKIN)))
    padded(sheet, box['fist'], spread(box['fist'], fingers(SKIN)))
    padded(sheet, box['thumb'], spread(box['thumb'], flesh(np.multiply(SKIN, .97))))
    padded(sheet, box['bracer'], spread(box['bracer'], lambda u, v: mix(np.array([196, 144, 66.]) * (.78 + .5 * np.exp(-((u - .3) / .12) ** 2) + .25 * np.exp(-((u - .75) / .1) ** 2))[..., None],
           (110, 72, 32), (np.abs(v - .16) < .035) | (np.abs(v - .84) < .035) | (np.abs(u - .02) < .012))))
    for level, parts in enumerate(levels):
        man = lambda m: bones(m) & {21, 22, 25, 26, 27} and not (bones(m) == {22} and size(m)[2] > 8)  # noqa: E731
        drop(parts, lambda m: man(m) or bones(m) <= {18, 19} and size(m)[2] > 4 and size(m)[0] > 6 or bones(m) == {19} or bones(m) == {18} and len(m.f) < 24 and m.v['p'][:, 2].min() > 29)
        n = (0, 1, 2, 3, 4, 5, 6, 7, 8, 9) if level < 2 else (0, 1, 3, 4, 5, 7, 9)
        parts += [trunk(level, [rows[i] for i in n], box['trunk'], 30.2, 32.6, (18, 19, 20), (18, 12, 8))]
        ring = [(-.2 + 3.5 * np.sin(a), -1.65 + 2.62 * np.cos(a)) for a in np.linspace(-np.pi, np.pi, (15, 11, 8)[level])]
        parts += [shape([[(x, y, z) for x, y in ring] for z in (30.35, 31.15)], box['belt'], 18, (-.2, -1.65, 30.7))]
        carry(parts, left, level, 22, box['strap'], (.93, -.3, -.15), 1.12, 1.3, 1.12, flat=.5, room=.55)
        for arm, held in ((right, (19, 25, 26, 27)), (left, (19, 21, 22, 22))):
            marks, radii = ringed(BARE, level)
            sides = (9, 7, 5)[level]
            parts.append(arm.sleeve(marks, radii, sides, box['arm'], held, [arm.shoulder + (1.1 * (-1 if arm.left else 1), 0, .25)]))
            parts[-1].v['extra'][:, 1] = 20
            radii2 = [.98, 1.12, .98, .92]
            marks2 = [1.42, 1.46, 1.9, 1.93] if level == 0 else [1.42, 1.93]
            parts.append(arm.sleeve(marks2, [np.array(radii2) * 1.0, [1.12, .92]][level > 0], sides, box['bracer'], held, gloss=90, shut=True))
            parts += arm.fist(level, held[2:], box['fist'], box['thumb'], 1.0)
        nodded(parts, 20, np.array([-.5, -2., 37.8]), (12, 0, 0))
    return joints(right, left)


def dress_cataphract(sheet, levels, line):
    """Mail sleeves, bare hands, and a ribbed helmet with cheek guards and a mail curtain that leaves the face in the light."""
    right = Arm(False, (-3.75, -1.75, 35.6), held_at(line, 35.6), line[1], (-.6, -.7, -1), 5.4, 5.0, .38)
    left = Arm(True, (3.5, -2.7, 35.6), (1.35, 5.0, 31.9), (-.2, .5, .85), (.8, -.5, -1), 5.4, 5.0, .2)
    room = Room((140, 1040, 860, 740), (1550, 1040, 490, 740))
    box = {'sleeve': room(168, 232), 'fist': room(136, 136), 'thumb': room(72, 72), 'crown': room(264, 136), 'guard': room(264, 104), 'curtain': room(264, 104)}
    mailed = rings((132, 133, 136), 9, 10, (7, 8))

    def sleeve(u, v):
        c = mailed(u, v) * (1.04 - .3 * np.exp(-((v - .53) / .05) ** 2) * (.5 + .5 * np.cos(u * 6.283)))[..., None]
        cuff = np.array([132, 40, 28.]) * (.85 + .3 * grain(np.stack([u * 14, v * 60, 0 * u], -1), 1))[..., None]
        c = np.where((v > .915)[..., None], cuff, c)
        return mix(c, (196, 146, 66), np.abs(v - .925) < .012)

    def crown(u, v):
        """v 0 at the point; the brow band below."""
        plate = np.array([168, 170, 172.]) * (.84 + .22 * np.exp(-((u * 6 % 1 - .4) / .22) ** 2) + .08 * grain(np.stack([u * 30, v * 9, 0 * u], -1), 1))[..., None]
        x = np.abs((u * 6 + .5) % 1 - .5) / 6 * (.25 + v)
        rib = x < .017
        c = mix(mix(plate, (70, 66, 62), x < .024), np.array([206, 160, 82.]), rib)
        band = v > .80
        c = np.where(band[..., None], np.array([206, 160, 82.]) * (.86 + .3 * np.abs(np.sin((v - .8) / .2 * np.pi)))[..., None], c)
        c = mix(c, (92, 62, 30), (np.abs(v - .80) < .014) | (v > .985))
        return mix(c, (238, 206, 132), band & (np.hypot((u * 24) % 1 - .5, ((v - .9) * 7)) < .24))

    guard = lambda u, v: mix(np.array([166, 168, 170.]) * (.82 + .3 * np.exp(-((v - .35) / .2) ** 2))[..., None], (206, 160, 82), (np.minimum(u, 1 - u) < .09) | (v > .88))  # noqa: E731
    sheet.on(lambda m: 3 in bones(m) <= HORSE, horse_face(sheet, np.array([1.39, 18.2, 31.05]), 10, 1.78, (128, 72, 42), (70, 46, 38), (.74, 3.5, -5.1)))
    padded(sheet, box['sleeve'], spread(box['sleeve'], sleeve))
    padded(sheet, box['fist'], spread(box['fist'], fingers(SKIN)))
    padded(sheet, box['thumb'], spread(box['thumb'], flesh(np.multiply(SKIN, .97))))
    padded(sheet, box['crown'], spread(box['crown'], crown))
    padded(sheet, box['guard'], spread(box['guard'], guard))
    padded(sheet, box['curtain'], spread(box['curtain'], rings((126, 127, 130), 14, 4, (7, 7))))
    for level, parts in enumerate(levels):
        drop(parts, lambda m: bones(m) & {21, 22, 25, 26, 27} or bones(m) == {20} and m.v['p'][:, 2].max() > 43)
        for arm, held in ((right, (19, 25, 26, 27)), (left, (19, 21, 22, 22))):
            marks, radii = ringed(MAIL, level)
            parts.append(arm.sleeve(marks, radii, (10, 7, 5)[level], box['sleeve'], held, [arm.shoulder + (1.2 * (-1 if arm.left else 1), 0, .2)], 60, True))
            parts += arm.fist(level, held[2:], box['fist'], box['thumb'], 1.05)
        parts += helmet(level, box)
        nodded(parts, 20, np.array([0, -1.9, 37.9]), (17, 0, 0))
    return joints(right, left)


def helmet(level, box):
    """A tall ribbed cap, its brim close over the brow. Guards for the cheeks and mail behind."""
    turn_, middle = np.radians(-FACING), np.array([.2, -1.25, 0])
    n = (18, 10, 6)[level]

    def ring(a, z, r, deep=1.12):
        x, y = r * np.sin(a), deep * r * np.cos(a)
        return np.stack([middle[0] + x * np.cos(turn_) - y * np.sin(turn_), middle[1] + x * np.sin(turn_) + y * np.cos(turn_), np.full_like(a, z)], 1)
    a = np.linspace(-np.pi, np.pi, n + 1)
    tall = [(45.9, .02, 0), (45.45, .42, .12), (44.7, 1.02, .3), (43.6, 1.62, .55), (42.4, 1.98, .8), (41.55, 2.08, 1)]
    if level == 1:
        tall = [tall[k] for k in (0, 1, 3, 4, 5)]
    if level == 2:
        tall = [tall[i] for i in (0, 2, 3, 5)]
    brow = lambda z: .42 * np.exp(-(a / .85) ** 2) * float(z < 42.5)  # noqa: E731  The rim rises over the eyes.
    out = [shape([ring(a, z, r) + np.stack([0 * a, 0 * a, brow(z)], 1) for z, r, _ in tall], box['crown'], 20, (*middle[:2], 42.5), vs=[v for *_, v in tall], gloss=130)]
    for s in (-1, 1):
        w = np.radians(np.array([72, 86, 102, 118]) if level < 2 else np.array([72, 112])) * s
        rows = [ring(w, 41.7, 2.02), ring(w, 40.2, 1.98), ring(np.radians(np.interp(np.degrees(w) * s, (72, 118), (62, 100))) * s, 38.7, 1.8)]
        out += both(np.array(rows)[:, ::s], box['guard'], 20, (*middle[:2], 40), 110)
    b = np.radians(np.linspace(112, 248, (8, 6, 4)[level]))
    rows = [ring(b, 41.7, 1.98), ring(b, 39.9, 2.12), ring(b, 38.3, 2.55)]
    out += both(rows if level < 2 else rows[::2], box['curtain'], 20, (*middle[:2], 40), 40)
    return out


FACING = 0.


def both(rows, box, bone, centre, gloss):
    """A thin sheet, seen from outside and from inside."""
    out, back = (shape(rows, box, bone, centre, gloss=gloss) for _ in range(2))
    back.f = back.f[:, ::-1]
    back.v['p'] -= back.v['n'][:, :3] / 127 * .12
    back.v['n'][:, :3] *= -1
    return [out, back]


def cloak(level, box):
    """From a clasp at his throat over both shoulders and down his back to the horse's croup, in folds that widen downwards."""
    down, across = ((0, .05, .1, .2, .34, .54, .78, 1.), 14) if level == 0 else ((0, .12, .3, .6, 1.), 8) if level == 1 else ((0, .15, .5, 1.), 5)
    rows = []
    for v in down:
        reach = np.radians(np.interp(v, (0, .05, .1, .2, .34, 1), (160, 140, 114, 96, 87, 74)))
        wide, deep, z = (np.interp(v, (0, .1, .2, .34, .6, 1), k) for k in ((2.55, 4.9, 5.6, 5.8, 6.0, 6.6), (2.2, 2.75, 3.2, 4.1, 6.1, 9.9), (37.15, 37.0, 35.7, 33.4, 29.6, 25.7)))
        a = np.linspace(-reach, reach, across + 1)
        fold = 1 + .085 * ease(v, .15, 1) * np.sin(a * 9.5 + .5)
        side = np.abs(np.sin(a)) ** 3 * ease(v, .3, 1)
        rows.append(np.stack([wide * fold * np.sin(a), -.35 - deep * fold * np.cos(a) + (1.2 * ease(-v, -.12, 0) * np.abs(a / reach) ** 6), z - 3.4 * side + 1.25 * np.sin(a) ** 2 * ease(v, 0, .1) * ease(-v, -.34, -.1) - .9 * np.abs(a / reach) ** 6 * ease(v, .02, .1) * ease(-v, -.34, -.2)], 1))
    out = both(rows, box, 31, (0, 1.5, 31), 15)
    for m in out:
        m.h[:] = 0
        for i, h in enumerate(m.v['p'][:, 2]):
            t = float(ease(-h, -36.4, -32))
            hold(m.h[i], [(18, 1 - t), (31, t)])
    return out


def outside(parts, y, z, s):
    """How far out (x) the parts reach on side `s` at height z and place y, or None."""
    best = None
    for m in parts:
        t = m.v['p'][m.f].astype(float)
        a, u, v = t[:, 0, 1:], t[:, 1, 1:] - t[:, 0, 1:], t[:, 2, 1:] - t[:, 0, 1:]
        det = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
        det[np.abs(det) < 1e-9] = 1e9
        q = (y, z) - a
        i, j = (q[:, 0] * v[:, 1] - q[:, 1] * v[:, 0]) / det, (u[:, 0] * q[:, 1] - u[:, 1] * q[:, 0]) / det
        hit = (i >= 0) & (j >= 0) & (i + j <= 1)
        if hit.any():
            x = t[hit, 0, 0] + i[hit] * (t[hit, 1, 0] - t[hit, 0, 0]) + j[hit] * (t[hit, 2, 0] - t[hit, 0, 0])
            best = max([best or 0, *(x * s)])
    return best


def knotted(parts, level, box):
    """The Knight's reins from where the old ones end on the neck, up over the crest. Both his hands are full."""
    neck = [m for m in parts if bones(m) >= {1, 2, 3, 4}]
    y = lambda z: 9.3 - .42 * (z - 24.4)  # noqa: E731
    top = max(z for z in np.arange(25, 37, .1) if outside(neck, y(z), z, 1) is not None and outside(neck, y(z), z, -1) is not None)
    heights = np.linspace(24.4, top - .15, (7, 5, 3)[level])
    line = [[s * (outside(neck, y(z), z, s) + .1), y(z), z] for s, zs in ((1, heights), (-1, heights[::-1])) for z in zs]
    line.insert(len(heights), [0, y(top), top + .22])
    return tube(line, np.tile([.13, .26], (len(line), 1)), (5, 4, 3)[level], box, [[(2, 1)]] * len(line), (0, 1, 0))


def dress_knight(sheet, levels, line):
    """A white surcoat with the lion on it over mail, mail to the neck under the helm, and gloves closed on lance and straps."""
    parts = levels[0]
    shield = next(m for m in parts if bones(m) == {21} and size(m)[2] > 8)
    middle, out, _ = disc(shield)
    right = Arm(False, (-3.75, .1, 35.75), held_at(line, 34.6), line[1], (-.7, -.8, -1), 5.4, 5.1, .46)
    left = Arm(True, (3.75, -1.0, 35.75), (4.1, 4.6, 31.6), (.1, -.1, 1), (.75, -.8, -.9), 5.4, 5.1, .22)
    room = Room((404, 1040, 604, 360), (1420, 776, 364, 624))
    box = {'trunk': room(344, 248), 'sleeve': room(168, 232), 'fist': room(136, 136), 'thumb': room(72, 72), 'collar': room(200, 72), 'cloak': room(264, 232), 'belt': room(264, 40), 'rein': room(40, 40)}
    rows = [(28.9, 0, -.2, 3.15, 2.35), (30.1, 0, -.2, 2.95, 2.2), (31.8, 0, -.2, 3.35, 2.4), (33.6, 0, -.2, 3.8, 2.55), (35.2, 0, -.25, 3.95, 2.4),
            (36.2, 0, -.35, 3.4, 1.85), (36.9, 0, -.4, 2.35, 1.6), (37.5, 0, -.35, 1.75, 1.5), (38.4, 0, -.2, 1.45, 1.4)]
    # The lion is the one on his shield: find it there by place.
    number = next(i for i, (l, m) in enumerate(sheet.names) if l == 0 and bones(m) == {21} and size(m)[2] > 8)
    here = (sheet.part == number) & ((sheet.n @ out) > .3)
    along = norm(np.cross(out, UP))
    spots, tones = sheet.p[here] - middle, sheet.rgb[here]
    flat = np.stack([spots @ along, spots[:, 2]], 1)
    grid = {}
    for k, q in enumerate(np.floor(flat / .12).astype(int).tolist()):
        grid.setdefault(tuple(q), k)

    def lion(x, z):
        """The shield's colour there, or none."""
        q = np.floor(np.stack([x, z], -1) / .12).astype(int)
        blue = np.zeros(x.shape)
        for i in np.ndindex(x.shape):
            k = grid.get(tuple(q[i].tolist()))
            if k is not None:
                r, _, b = tones[k]
                blue[i] = b > 1.15 * r
        return blue

    def surcoat(u, v):
        x, y, z, a = on_trunk(rows)(u, v)
        fold = .5 * np.sin(a * 11 + .7 * z) * ease(-z, -34, -30) + .5 * np.sin(a * 4 + z)
        c = np.array([214, 203, 180.]) * (.94 + .06 * fold - .12 * ease(-z, -31.2, -29.6) + .05 * (grain(np.stack([x, y, z], -1), .7) - .5))[..., None]
        front = np.cos(a) > .15
        size_ = 1.32
        blue = lion(a * 3.3 * size_, (z - 33.35) * size_ - .1) * front * (np.abs(a) < 1.15) * (z > 30.8) * (z < 36.1)
        c = mix(c, np.array([44, 66, 116.]) * (.9 + .15 * fold)[..., None], blue)
        edge = 36.55 - .75 * np.exp(-(a / .45) ** 2)
        c = np.where((z > edge)[..., None], rings((128, 129, 133), 24, 10, (6, 7))(u, v), c)
        c = mix(c, (198, 150, 66), np.abs(z - edge) < .13)
        # Where the arm comes out: a gold hem round the armhole.
        hole = np.hypot((np.abs(a) - np.pi / 2) * 2.4, (z - 35.3) * .9)
        return mix(c, (198, 150, 66), (np.abs(hole - 1.75) < .12) & (z < edge))

    sheet.on(lambda m: bones(m) == {1, 2, 3, 4}, horse_face(sheet, np.array([-.05, 15.3, 29.7]), 0, 1.5, (206, 200, 192), (138, 126, 122), (.6, 2.75, -4.35), True))
    mail_ = rings((128, 129, 133), 9, 10, (7, 8))
    padded(sheet, box['trunk'], spread(box['trunk'], surcoat))
    padded(sheet, box['sleeve'], spread(box['sleeve'], lambda u, v: mix(mail_(u, v) * (1.04 - .3 * np.exp(-((v - .53) / .05) ** 2) * (.5 + .5 * np.cos(u * 6.283)))[..., None], (78, 52, 34), v > .95)))
    glove = (112, 76, 50)
    padded(sheet, box['fist'], spread(box['fist'], fingers(glove, (.45, .42, .4))))
    padded(sheet, box['thumb'], spread(box['thumb'], lambda u, v: np.array(glove, float) * (.9 + .25 * grain(np.stack([u * 8, v * 8, 0 * u], -1), 1))[..., None]))
    padded(sheet, box['collar'], spread(box['collar'], rings((122, 123, 127), 14, 4, (6, 7))))
    padded(sheet, box['cloak'], spread(box['cloak'], lambda u, v: np.array([40, 57, 90.]) * (.86 + .26 * ease(v, .1, .5) * np.cos((u * 2 - 1) * 1.35 * 9.5 + .5 - 1.57)
           + .08 * grain(np.stack([u * 30, v * 5, 0 * u], -1), 1))[..., None]))
    padded(sheet, box['belt'], spread(box['belt'], belting))
    padded(sheet, box['rein'], spread(box['rein'], leather))
    for level, parts in enumerate(levels):
        belts = lambda m: bones(m) == {17} and m.v['p'][:, 2].min() > 25 and size(m)[2] < 4  # noqa: E731
        drop(parts, lambda m: bones(m) & {20, 31} and 17 not in bones(m) and not (bones(m) == {31} and size(m)[2] < 2) or bones(m) <= {18, 19, 23} and not (bones(m) == {19} and size(m)[2] > 5) or belts(m))
        drop(parts, lambda m: len(m.f) < 4 and 0 not in bones(m))
        i = next(i for i, m in enumerate(parts) if 17 in bones(m) and bones(m) & {22, 25} and len(m.f) > 60)
        parts[i] = cut(parts[i], lambda p, b: np.isin(b, [18, 19, 20, 21, 23, 24]).any(1) | (p[..., 2].max(1) > 30.3))
        n = range(9) if level < 2 else (0, 1, 3, 4, 5, 6, 8)
        parts += [trunk(level, [rows[k] for k in n], box['trunk'], 29.6, 32, (17, 18, 19), (18, 12, 8))]
        parts += [shape([[(3.12 * np.sin(a), -.2 + 2.42 * np.cos(a) + .15, z) for a in np.linspace(-np.pi, np.pi, (15, 11, 8)[level])] for z in (29.75, 30.6)], box['belt'], 17, (0, -.2, 30.2))]
        parts += cloak(level, box['cloak'])
        parts.append(knotted(parts, level, box['rein']))
        ring = lambda z, r: [(.04 + r * np.sin(a), -.25 + 1.08 * r * np.cos(a), z) for a in np.linspace(-np.pi, np.pi, (13, 9, 6)[level])]  # noqa: E731
        parts += [shape([ring(38.6, 1.5), ring(37.6, 1.85), ring(36.7, 2.75)], box['collar'], 18, (0, -.2, 37), gloss=50)]
        carry(parts, left, level, 21, box['rein'], (.93, .35, .05), 1.6, 1.3, 1.24, 1.2, 1.5)
        for arm, held in ((right, (18, 23, 24, 26)), (left, (18, 20, 21, 21))):
            marks, radii = ringed(MAIL, level)
            radii = [min(r, 1.1 + .9 * m) if m < .5 else r for m, r in zip(marks, radii)]
            parts.append(arm.sleeve(marks, radii, (10, 7, 5)[level], box['sleeve'], held, [arm.shoulder + (1.0 * (-1 if arm.left else 1), 0, -.55)], 60, True))
            parts += arm.fist(level, held[2:], box['fist'], box['thumb'], 1.12)
    return joints(right, left)


DRESS = {'horseman': dress_horseman, 'cataphract': dress_cataphract, 'rider': dress_knight}

# --- Files -------------------------------------------------------------------------

def moves(unit, old, arms, clips):
    """All rows of the pack but the standing clip, which idle.py adds. Row zero is the figure as it stands."""
    rig = R.Rig(old, unit == 'rider', arms)
    rig.kind = unit
    rows = [np.tile(np.eye(3, 4), (32, 1, 1))]
    for name, play in zip(('march', 'strike', 'fall'), PLAYS[unit]):
        clip = clips[name]
        assert clip['first'] == len(rows)
        n = clip['count']
        rows += [play(rig, i / (n if clip.get('loop') else n - 1)) for i in range(n)]
    clips['strike']['hit'] = .35
    clips.pop('idle', None)
    rows = np.array(rows)
    for name, clip in clips.items():  # app/src/map/tableStrike.test.ts holds the body's bones to this too.
        m = rows[clip['first']:clip['first'] + clip['count'], :28, :, :3]
        far = np.degrees(np.arccos(np.clip((np.einsum('rbij,rbij->rb', m[1:], m[:-1]) - 1) / 2, -1, 1)))
        assert far.max() < 60, f'{unit} {name}: bone {far.max(0).argmax()} snaps {far.max():.0f} degrees'
    return rows


# --- How they move ----------------------------------------------------------------------


def towards(rig, way, roll=0.):
    """The turn, in degrees about x, y and z, that points the weapon along `way`."""
    r = R.turned(norm(way) * np.radians(roll)) @ R.onto(rig.J['axis'], norm(way))
    a = np.arccos(np.clip((np.trace(r) - 1) / 2, -1, 1))
    return np.degrees(np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) * a / (2 * np.sin(a)))


def march(rig, t):
    """The horse canters on the spot. The rider sits deep: his hips go with the saddle, his back gives, his head keeps level, and his
    hands follow the horse's head and the weight of the shaft."""
    row = rig.row()
    pitch, lift, a = R.canter(row, t)
    sway = np.sin(a - .5)
    knight = rig.knight
    row.body(rise=.22 * np.cos(a - 1.0), slide=.35 * np.sin(a - .3), hips=(-3 * sway, 0, 0), chest=(2.2 * sway - 3, 1.0 * np.sin(a), 0),
             head=(-1.2 * sway + 3, 0, 0), upright=.75)
    row.legs((-3 * np.sin(a - .8), 0, 0), (-3 * np.sin(a - .8), 0, 0), (4 * np.sin(a - 1.2), 0, 0))
    row.weapon((0, 0, .5 + .25 * np.cos(a - .9)), (-2.2 + 1.8 * np.sin(a - .9), 1.0 * np.sin(a), 0), share=.85)
    row.right(POLES[rig.kind][0])
    mouth = R.at(row['poll'], rig.J['poll']) - rig.J['poll']
    give = R.at(row['chest'], rig.J['l.grip']) - rig.J['l.grip']
    row.left(rig.J['l.grip'] + .55 * give + .4 * mouth, POLES[rig.kind][1])
    row.reins()
    if knight:
        row.hang('cloak', (-7 - 4 * np.sin(a - 1.2), 0, 1.5 * np.sin(a)))
    R.stepped(row, t)
    return row.m


POLES = {'horseman': ((-.5, -.5, -1), (.55, -.5, -1)), 'cataphract': ((-.6, -.7, -1), (.8, -.5, -1)), 'rider': ((-.7, -.8, -1), (.75, -.8, -.9))}


def charge(row, t, depth=3.2):
    """The horse's part in every blow: it sits back on its haunches and tucks its head, springs forward with both fore hooves off
    the stone, lands under the blow at 0.35, then checks with its neck up and steps back to where it stood."""
    c = R.curve
    y = c([(0, 0), (.16, -1.6), (.35, depth), (.44, depth + .3), (.62, .9), (.8, -.15), (1, 0)], t)
    z = c([(0, 0), (.16, -1.2), (.27, .7), (.37, -1.0), (.5, -.1), (.66, -.35), (.85, 0), (1, 0)], t)
    pitch = c([(0, 0), (.17, 7), (.27, 5.5), (.37, -3.2), (.52, 4.2), (.68, .8), (.85, 0), (1, 0)], t)
    neck = c([(0, 0), (.16, -6), (.35, -9), (.41, -10), (.54, 7), (.72, 2), (1, 0)], t)
    poll = c([(0, 0), (.16, -13), (.35, 9), (.43, 5), (.55, -12), (.75, -3), (1, 0)], t)
    tail = c([(0, 0), (.16, -10), (.33, -42), (.48, -26), (.62, -34), (.82, -8), (1, 0)], t)
    row.horse((0, y, z), (pitch, 0, 0), (neck, 0, 0), (poll, 0, 0), (tail, 0, 0))
    down = row.rig.reach
    flat = row.rig.flat
    # The off fore reaches out and takes the landing; the near fore follows; the haunches hold, then step up and back.
    row.hoof('fr', c([(0, (0, 0, 0)), (.16, (0, -.6, 1.4)), (.27, (0, depth + 2.2, .9)), (.335, (0, depth + 1.8, down[2])), (.6, (0, depth + 1.8, down[2])), (.72, (0, 1.6, .7)), (.86, (0, 0, 0)), (1, (0, 0, 0))], t),
             c([(0, 0), (.16, 8), (.27, -flat * .8), (.335, -flat), (.6, -flat), (.72, 10), (.86, 0), (1, 0)], t))
    row.hoof('fl', c([(0, (0, 0, 0)), (.12, (0, 0, 0)), (.24, (0, 1.2, 4.4)), (.37, (0, depth - .6, 0)), (.68, (0, depth - .6, 0)), (.79, (0, 1., 1.9)), (.9, (0, 0, 0)), (1, (0, 0, 0))], t),
             c([(0, 0), (.12, 0), (.24, 58), (.33, 10), (.37, 0), (.68, 0), (.79, 32), (.9, 0), (1, 0)], t))
    row.hoof('hl', c([(0, (0, 0, 0)), (.40, (0, 0, 0)), (.47, (0, 1.6, 1.5)), (.54, (0, 1.9, 0)), (.74, (0, 1.9, 0)), (.82, (0, .6, 1.)), (.9, (0, 0, 0)), (1, (0, 0, 0))], t),
             c([(0, 0), (.2, 0), (.33, 16), (.40, 14), (.47, 24), (.54, 0), (.74, 0), (.82, 18), (.9, 0), (1, 0)], t))
    row.hoof('hr', c([(0, (0, 0, 0)), (.34, (0, 0, 0)), (.42, (0, 2.0, 1.7)), (.49, (0, 2.4, 0)), (.64, (0, 2.4, 0)), (.73, (0, .8, 1.1)), (.81, (0, 0, 0)), (1, (0, 0, 0))], t),
             c([(0, 0), (.2, 0), (.31, 16), (.34, 14), (.42, 24), (.49, 0), (.64, 0), (.73, 18), (.81, 0), (1, 0)], t))


def thrust(rig, t):
    """The Horseman's blow, overhand as Xenophon would have it: he lifts the spear beside his ear, point down, and drives it past the
    horse's shoulder with his chest behind it."""
    c, row = R.curve, rig.row()
    charge(row, t)
    row.body(rise=c([(0, 0), (.18, .1), (.34, .9), (.45, .5), (.7, 0), (1, 0)], t), slide=c([(0, 0), (.17, -.4), (.35, .8), (.6, 0), (1, 0)], t),
             hips=(c([(0, 0), (.18, 4), (.35, -12), (.43, -11), (.65, 0), (1, 0)], t), 0, c([(0, 0), (.18, 7), (.35, -8), (.45, -7), (.7, 0), (1, 0)], t)),
             chest=(c([(0, 0), (.18, 10), (.35, -20), (.43, -18), (.66, 2), (.85, 0), (1, 0)], t), 0, c([(0, 0), (.18, 22), (.35, -24), (.45, -20), (.7, 0), (1, 0)], t)),
             head=(c([(0, 0), (.18, -10), (.35, 22), (.45, 18), (.7, 0), (1, 0)], t), 0, c([(0, 0), (.18, -27), (.35, 24), (.45, 22), (.7, 0), (1, 0)], t)), upright=.8)
    grip = c([(0, 0), (.18, 5), (.35, -9), (.6, 0), (1, 0)], t)
    row.legs((grip, 0, 0), (grip, 0, 0), (c([(0, 0), (.18, 5), (.35, 12), (.6, 0), (1, 0)], t), 0, 0))
    up = np.zeros(3)
    back, out_ = towards(rig, (.05, 1, -.10)), towards(rig, (.10, 1, -.36))
    way = c([(0, up), (.10, back * .5), (.19, back), (.25, back * .6 + out_ * .4), (.35, out_), (.43, out_), (.58, back * .72), (.76, back * .2), (.9, up), (1, up)], t)
    move = c([(0, (0, 0, 0)), (.10, (1.4, -1.5, 3.2)), (.19, (2.0, -5.2, 5.0)), (.24, (2.2, -3.4, 5.0)), (.35, (3.0, 7.2, 1.2)), (.43, (3.0, 6.9, .6)), (.58, (1.2, 1.2, 2.4)), (.78, (.1, .1, .5)), (.9, (0, 0, 0)), (1, (0, 0, 0))], t)
    row.weapon(move + .7 * (R.at(row['barrel'], rig.J['chest']) - rig.J['chest']), way)
    row.right(c([(0, (-.5, -.5, -1)), (.19, (-1, -.5, -.3)), (.35, (-1, -.2, -.3)), (.6, (-1, -.4, -.7)), (.9, (-.5, -.5, -1)), (1, (-.5, -.5, -1))], t))
    reined(row, t)
    return row.m


def reined(row, t, give=.75):
    """The left hand keeps the reins, and gives as the horse stretches."""
    rig = row.rig
    mouth = R.at(row['poll'], rig.J['poll']) - rig.J['poll']
    body = R.at(row['chest'], rig.J['l.grip']) - rig.J['l.grip']
    row.left(rig.J['l.grip'] + give * mouth * [.4, 1, .6] + (1 - give) * body + [0, 0, .25 * abs(mouth[1])], POLES[rig.kind][1])
    row.reins()


def topple(rig, t, away=1.):
    """Struck, the horse pitches on its knees and rolls over on its left side. The rider is thrown over its shoulder and lies apart from it."""
    c, row = R.curve, rig.row()
    side = c([(0, 0), (.18, 0), (.36, -13), (.60, -84), (.68, -78), (.78, -84), (1, -84)], t)
    low = c([(0, 0), (.14, -.2), (.34, -4.2), (.46, -6.4), (.60, -10.4), (.68, -9.8), (.78, -10.4), (1, -10.4)], t)
    row.horse((c([(0, 0), (.3, .3), (.60, 3.2), (1, 3.2)], t), c([(0, 0), (.12, .6), (.4, 2.4), (.6, 2.2), (1, 2.2)], t), low),
              (c([(0, 0), (.10, 5), (.34, -15), (.60, -3), (1, 0)], t), side, c([(0, 0), (.3, 0), (.6, 10), (1, 12)], t)),
              (c([(0, 0), (.12, 12), (.32, -4), (.62, 0), (1, -6)], t), 0, c([(0, 0), (.3, 5), (.60, -14), (.7, 2), (1, -1)], t)),
              (c([(0, 0), (.12, 14), (.36, -18), (.7, 10), (1, 4)], t), 0, 0), (c([(0, 0), (.3, -36), (.66, -20), (1, 0)], t), 0, c([(0, 0), (.5, 20), (1, 6)], t)))
    fold = R.smooth(t, .04, .34)
    lie = R.smooth(t, .30, .62)
    kick = np.sin(np.clip((t - .55) / .45, 0, 1) * np.pi)
    for leg, planted, laid, bend in (('fl', (0, .4, 1.0), (0, 1.8, 3.6), 74), ('fr', (0, 1.5, -1.5), (0, 3.2, 1.4), 26), ('hl', (0, 2.2, 0), (0, 2.4, 2.0), 22), ('hr', (0, .8, 0), (0, -.8, 1.4), 28)):
        a = np.array(planted, float) * fold
        # A hoof goes with the trunk once it has left the stone.
        kicked = [0, .9 * kick * (1 if leg in ('fr', 'hl') else -1), .4 * kick]
        row.hoof(leg, a * (1 - lie) + (np.array(laid) + kicked) * lie, bend * (fold * (leg == 'fl') * (1 - lie) + lie), free=lie)
    return row, side


def thrown(row, t, on):
    """The rider's own fall: hips on a path from the saddle to the ground ahead and to his right, turning as he goes."""
    c, rig = R.curve, row.rig
    seat = rig.J['hips']
    along = c([(0, (0, 0, 0)), (.12, (0, .5, .1)), (.30, (-1.2, 4.4, -.6)), (.48, (-6.6, 10.6, -10)), (.62, (-9.6, 13.4, -22.2)), (.70, (-10.2, 14.2, -20.9)), (.79, (-10.8, 14.9, -22.4)), (1, (-10.9, 15.1, -22.4))], t)
    turn_ = c([(0, (0, 0, 0)), (.12, (7, 0, 0)), (.30, (-26, 8, 4)), (.48, (-64, 14, 12)), (.62, (-88, 16, 20)), (.79, (-92, 14, 24)), (1, (-92, 14, 24))], t)
    free = R.smooth(t, .16, .34)
    trunk = R.hung(row['barrel'], (0, 0, 0), seat)
    m = R.about(R.turned(np.radians(turn_)), seat, seat + along)
    row['hips'] = trunk * (1 - free) + m * free if free < 1e-6 else m if free > .999 else R.between(trunk, m, free, seat)
    row.hang('chest', c([(0, (0, 0, 0)), (.12, (12, 0, 0)), (.32, (-24, 0, 8)), (.62, (8, 0, -6)), (.72, (-3, 0, -3)), (1, (0, 0, -4))], t))
    row.hang('head', c([(0, (0, 0, 0)), (.12, (-12, 0, 0)), (.32, (18, 0, 0)), (.62, (24, 8, 14)), (.72, (6, 8, 18)), (1, (8, 10, 20))], t))
    row.hang('cloak', c([(0, (0, 0, 0)), (.3, (-26, 0, 0)), (.5, (-30, 0, 0)), (.66, (4, 0, 0)), (1, (0, 0, 0))], t))
    row.hang('l.thigh', c([(0, (0, 0, 0)), (.3, (6, -6, 0)), (.5, (-14, -4, 0)), (.66, (-40, 8, 0)), (1, (-42, 8, 0))], t))
    row.hang('r.thigh', c([(0, (0, 0, 0)), (.3, (-10, 4, 0)), (.5, (-30, 0, 0)), (.66, (-30, -4, 0)), (1, (-34, -4, 0))], t))
    row.hang('l.calf', c([(0, (0, 0, 0)), (.4, (-34, 0, 0)), (.68, (4, 0, 0)), (1, (0, 0, 0))], t))
    row.hang('r.calf', c([(0, (0, 0, 0)), (.4, (-12, 0, 0)), (.68, (12, 0, 0)), (1, (8, 0, 0))], t))


ELBOW = (1, .4, .4)
SHIELD = {'horseman': (-3.5, -1.5, 5.5), 'rider': (-2.5, -8.5, 8)}  # Where the shield hand ends up from its standing place, by the chest.


def fall(rig, t):
    c = R.curve
    row, _ = topple(rig, t)
    thrown(row, t, 0)
    chest = row['chest']
    # The weapon leaves his hand and drops flat beside him.
    g = rig.J['grip']
    loose = R.smooth(t, .22, .40)
    held = R.about(chest[:, :3], g, R.at(chest, g) + c([(0, (0, 0, 0)), (.3, (-.3, 1.2, 2.2)), (1, (0, 0, 0))], t))
    flat = R.about(R.turned(np.radians(c([(0, (0, 0, 0)), (.3, (-20, -10, 0)), (.62, (-50, -74, 0)), (.70, (-56, -70, 0)), (.78, (-56, -76, 0)), (1, (-56, -76, 0))], t))), g,
                   g + c([(0, (0, 0, 0)), (.3, (-1.6, 3, -.5)), (.62, (-7, 2, -33.0)), (.70, (-7.4, 1.8, -31.9)), (.78, (-7.8, 1.6, -33.2)), (1, (-7.9, 1.5, -33.2))], t))
    row['weapon'] = held if loose < 1e-6 else flat if loose > .999 else R.between(held, flat, loose, g)
    # His arms go out to break the fall.
    reach_r, reach_l = (c([(0, k[0]), (.12, k[1]), (.36, k[2]), (.62, k[3]), (.78, k[4]), (1, k[4])], t) for k in (
        ((0, 0, 0), (0, .6, 1.5), (-1.8, 1.5, 4), (-1.0, -2.0, 5.4), (-1.6, -2.4, 4.8)), ((0, 0, 0), (0, .5, 1), (3.0, .5, 3.4), (4.6, -5.0, 3.4), (5.2, -5.6, 2.6))))
    hand = R.at(chest, g + reach_r)
    if rig.knight:  # His fist is one with the lance: it goes down with him.
        row['weapon'] = R.about(row['weapon'][:, :3], g, hand)
        row.arm('r', chest[:, :3] @ np.array(POLES[rig.kind][0]))
    else:
        gone, row['weapon'] = row['weapon'].copy(), R.about(chest[:, :3], g, hand)
        row.right(chest[:, :3] @ np.array(POLES[rig.kind][0]))
        row['weapon'] = gone
    if 'faces' in rig.J:  # The shield arm goes up past his head, clear of the horse, and the shield comes down flat over it.
        reach_l = c([(0, (0, 0, 0)), (.12, (0, .5, 1)), (.36, (.6, .5, 4)), (.62, SHIELD[rig.kind]), (1, SHIELD[rig.kind])], t)
    elbow = np.array(POLES[rig.kind][1])
    if rig.knight:  # As the arm goes up, the elbow goes out: it would flip if it went on pointing down.
        elbow = c([(0, elbow), (.1, elbow), (.42, ELBOW), (1, ELBOW)], t)
    row.left(R.at(chest, rig.J['l.grip'] + reach_l), chest[:, :3] @ elbow)
    if 'faces' in rig.J:
        m, end = row['l.fore'], rig.J['l.fore']
        way = norm(m[:, :3] @ (rig.J['l.grip'] - end))
        now, up = (norm(v - way * (way @ v)) for v in (m[:, :3] @ rig.J['faces'], UP))
        angle = np.arctan2(way @ np.cross(now, up), now @ up)
        row['l.fore'] = R.about(R.turned(way * angle * R.smooth(t, .3, .62)) @ m[:, :3], end, R.at(m, end))
    row.reins(R.smooth(t, .1, .3))
    return row.m


def lunge(rig, t):
    """The Cataphract's blow: the reins drop on the horse's neck, both hands take the long lance level at his right hip, and man and
    horse go in behind it."""
    c, row = R.curve, rig.row()
    charge(row, t, 3.6)
    row.body(rise=c([(0, 0), (.35, .3), (.6, 0), (1, 0)], t), slide=c([(0, 0), (.17, -.5), (.35, .9), (.6, 0), (1, 0)], t),
             hips=(c([(0, 0), (.18, 3), (.35, -9), (.43, -7), (.65, 0), (1, 0)], t), 0, c([(0, 0), (.18, 10), (.35, 4), (.6, 6), (.85, 0), (1, 0)], t)),
             chest=(c([(0, 0), (.18, 3), (.35, -17), (.42, -13), (.62, 2), (.85, 0), (1, 0)], t), 0, c([(0, 0), (.18, 34), (.35, 20), (.45, 21), (.62, 28), (.82, 4), (1, 0)], t)),
             head=(c([(0, 0), (.18, -2), (.35, 17), (.45, 13), (.7, 0), (1, 0)], t), 0, c([(0, 0), (.18, -40), (.35, -22), (.62, -30), (.82, -4), (1, 0)], t)), upright=.8)
    grip = c([(0, 0), (.18, 4), (.35, -8), (.6, 0), (1, 0)], t)
    row.legs((grip, 0, 0), (grip, 0, 0), (c([(0, 0), (.18, 5), (.35, 10), (.6, 0), (1, 0)], t), 0, 0))
    level = towards(rig, (.03, 1, -.045))
    zero = np.zeros(3)
    way = c([(0, zero), (.08, level * .28), (.18, level * .96), (.24, level), (.46, level), (.62, level * .9), (.78, level * .3), (.92, zero), (1, zero)], t)
    move = c([(0, (0, 0, 0)), (.08, (1.0, -1.2, -.4)), (.18, (2.2, -5.0, -3.4)), (.24, (2.3, -4.2, -3.2)), (.35, (2.4, .8, -2.4)), (.42, (2.4, .2, -2.5)), (.62, (2.2, -3.4, -2.7)), (.78, (.9, -1.0, -.5)), (.92, (0, 0, 0)), (1, (0, 0, 0))], t)
    row.weapon(move + .8 * (R.at(row['barrel'], rig.J['chest']) - rig.J['chest']), way)
    row.right(c([(0, (-.6, -.7, -1)), (.18, (-1, -1, -.1)), (.35, (-1, -.9, -.4)), (.62, (-1, -1, -.2)), (.9, (-.6, -.7, -1)), (1, (-.6, -.7, -1))], t))
    # The left hand lets the reins go, takes the shaft ahead of the right, and goes back.
    on = R.smooth(t, .07, .185) * R.smooth(1 - t, .22, .36)
    ahead = R.at(row['weapon'], rig.J['grip'] + rig.J['axis'] * c([(0, 6.6), (.24, 6.9), (.35, 6.0), (1, 6.6)], t))
    mouth = R.at(row['poll'], rig.J['poll']) - rig.J['poll']
    home = rig.J['l.grip'] + .7 * mouth * [.4, 1, .6]
    arc = np.array([0, .6, 1.6]) * np.sin(np.pi * on)
    axis = row['weapon'][:, :3] @ rig.J['axis']
    row.left(home * (1 - on) + ahead * on + arc, c([(0, (.8, -.5, -1)), (.2, (.7, .1, -1)), (.64, (.7, .1, -1)), (.85, (.8, -.5, -1)), (1, (.8, -.5, -1))], t), axis, on)
    row.reins(R.smooth(t, .05, .14) * R.smooth(1 - t, .16, .26))
    return row.m


def couch(rig, t):
    """The Knight's blow: the lance comes down, its butt tucked under his arm, he leans behind his shield, and horse and man strike as
    one. The shock rocks him back against the cantle."""
    c, row = R.curve, rig.row()
    charge(row, t, 3.8)
    row.body(rise=c([(0, 0), (.35, .5), (.42, .3), (.6, 0), (1, 0)], t), slide=c([(0, 0), (.17, -.4), (.34, .7), (.42, -.7), (.6, -.2), (1, 0)], t),
             hips=(c([(0, 0), (.18, 3), (.34, -9), (.43, 5), (.65, 0), (1, 0)], t), 0, 0),
             chest=(c([(0, 0), (.18, 2), (.34, -17), (.43, 3), (.54, 5), (.7, 0), (1, 0)], t), 0, c([(0, 0), (.18, 14), (.34, 9), (.43, 20), (.62, 8), (.85, 0), (1, 0)], t)),
             head=(c([(0, 0), (.18, -3), (.34, 20), (.43, -6), (.6, 0), (1, 0)], t), 0, c([(0, 0), (.18, -14), (.34, -9), (.43, -16), (.62, -8), (.85, 0), (1, 0)], t)), upright=.8)
    grip = c([(0, 0), (.18, 5), (.34, 11), (.6, 2), (1, 0)], t)  # His feet go forward in the stirrups to take the shock.
    row.legs((grip, 0, 0), (grip, 0, 0))
    zero, level = np.zeros(3), towards(rig, (.075, 1, -.035))
    way = c([(0, zero), (.08, level * .22), (.17, level * .8), (.235, level), (.43, level), (.55, level * .86), (.76, level * .25), (.92, zero), (1, zero)], t)
    move = c([(0, (0, 0, 0)), (.08, (.4, -.6, .6)), (.17, (1.2, -2.6, -.8)), (.235, (1.5, -2.6, -1.5)), (.34, (1.6, -1.4, -1.9)), (.43, (1.4, -3.2, -1.4)), (.55, (1.2, -2.4, -1.0)), (.76, (.4, -.4, .2)), (.92, (0, 0, 0)), (1, (0, 0, 0))], t)
    row.weapon(move + .9 * (R.at(row['chest'], rig.J['r.upper']) - rig.J['r.upper']), way)
    row.right(c([(0, (-.7, -.8, -1)), (.2, (-1, -.9, -.5)), (.45, (-1, -.9, -.5)), (.62, (-1, -.9, -.6)), (.9, (-.7, -.8, -1)), (1, (-.7, -.8, -1))], t))
    body = R.at(row['chest'], rig.J['l.grip']) - rig.J['l.grip']
    row.left(rig.J['l.grip'] + .85 * body + c([(0, (0, 0, 0)), (.18, (-.2, .5, 1.2)), (.34, (-.6, .7, 2.1)), (.43, (-.5, -.5, 1.7)), (.7, (-.1, 0, .4)), (.9, (0, 0, 0)), (1, (0, 0, 0))], t), POLES['rider'][1])
    row.hang('cloak', (c([(0, 0), (.17, 3), (.35, -26), (.45, -14), (.55, -20), (.75, -3), (1, 0)], t), 0, 0))
    return row.m


PLAYS = {'horseman': (march, thrust, fall), 'cataphract': (march, lunge, fall), 'rider': (march, couch, fall)}

UNITS = {'horseman': horseman, 'cataphract': cataphract, 'rider': knight}
BOXES = {'wood': (8, 1032, 64, 512), 'steel': (80, 1032, 48, 128), 'plume': (136, 1032, 256, 48), 'helm': (136, 1088, 256, 144)}


def tidy(rgb, meshes):
    """The sheet with every place no triangle shows filled in smoothly, which makes the file smaller."""
    h, w = rgb.shape[:2]
    used = Image.new('L', (w, h))
    pen = ImageDraw.Draw(used)
    for m in meshes:
        for t in (m.v['uv'][m.f] / 65535. * (w, h)).reshape(-1, 6):
            pen.polygon(t.tolist(), fill=255, outline=255)
    used = np.asarray(used.filter(ImageFilter.MaxFilter(9))) > 0
    steps = [(np.where(used[..., None], rgb, 0), used.astype(float)[..., None])]
    while min(steps[-1][0].shape[:2]) > 8:
        four = lambda x: sum(x[i::2, j::2] for i in (0, 1) for j in (0, 1))  # noqa: E731
        c, k = (np.pad(x, ((0, x.shape[0] % 2), (0, x.shape[1] % 2), (0, 0))) for x in steps[-1])
        steps.append((four(c), four(k)))
    c, k = steps[-1]
    fill = np.where(k > 0, c / np.maximum(k, 1), 110)
    for c, k in steps[-2::-1]:
        up = fill.repeat(2, 0).repeat(2, 1)[:c.shape[0], :c.shape[1]]
        fill = np.where(k > 0, c / np.maximum(k, 1), up)
    return fill


def build(unit, folder):
    source = K.pack(unit)
    if source['paint'].shape[0] < 1544:  # The Horseman's and the Knight's sheets end sooner.
        BOXES['wood'] = (8, 1032, 64, 368)
    else:
        BOXES['wood'] = (8, 1032, 64, 512)
    levels = [K.parts(source, level) for level in range(3)]
    sheet = Sheet(source, levels)
    line = shaft(weapon(levels[0], 26 if unit == 'rider' else 30)[1])
    UNITS[unit](sheet, levels)
    arms = DRESS[unit](sheet, levels, line)
    poses = moves(unit, source['poses'], arms, source['manifest']['clips'])
    meshes = [K.join(parts) for parts in levels]
    listed, model = source['manifest'], source['manifest']['models'][unit]
    was = [l['indices'][1] // 3 for l in model['levels']]
    rows, corners, indices = [], 0, 0
    for m in meshes:
        rows.append({'corners': [corners, len(m.v)], 'indices': [indices, m.f.size]})
        corners, indices = corners + len(m.v), indices + m.f.size
    picture = io.BytesIO()
    Image.fromarray(np.rint(tidy(sheet.rgb, meshes)).astype('u1')).save(picture, 'WEBP', quality=listed['paint']['quality'], method=6)
    files = {
        'mesh.v': b''.join(m.v.tobytes() for m in meshes), 'mesh.i': b''.join(m.f.astype('<u2').tobytes() for m in meshes),
        'skin.v': b''.join(m.h.tobytes() for m in meshes), 'poses.f32': poses.astype('<f4').tobytes(), 'paint.webp': picture.getvalue(),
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
