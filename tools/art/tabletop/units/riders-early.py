"""Repaint and re-arm the Horseman, the Cataphract and the Knight (`unit-rider`) of the 3D map, from their shipped packs.

    python3 tools/art/tabletop/units/riders-early.py [UNIT ...] [--out DIR]

It needs NumPy and Pillow and reads the old packs from Git, so a second run gives the same files (byte for byte with NumPy
1.26 and Pillow 10.2). Run `idle.py` for the three afterwards. Horses, legs, saddles, bases and the bays' riders' bodies and faces
come from the old packs, except as said below. New shapes on the old bones: weapons, all arms and hands, the Knight's body, helm,
cloak and rein, and the Cataphract's helmet. The Horseman is a plain levy, after the game's painting of him: of his old pack only
the horse's body and legs, the blanket, the skirt and his legs stay. His head is the plain Spearman's (`unit-foot`); his tunic,
belt, the shield on his back and the horse's head are drawn here. All movements are new (`riding.py`). A texel is painted by the place on the model that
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
LEVY = '01fca49efcc77d2bb8961133fb5468e505748bc9'  # The plain Spearman, whose face the Horseman wears.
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


DUN, BLACK = (166, 122, 82), (44, 38, 36)  # The Horseman's horse: its coat, and its mane, tail and legs.


def plain(parts):
    """The Horseman without what a levy does not own (helmet, crest, shield, bracers, dagger, baldric, breast strap, the fringe of
    his cloth) and without what is made anew: his head, body and arms, and the bridle."""
    def gone(m):
        b, low = bones(m), m.v['p'][:, 2].min()
        return (b & {19, 20, 21, 22, 25, 26, 27} or b == {3} or b == {18} and (low > 29 or size(m)[2] > 5 and size(m)[0] < 3)
                or b == {1} and (len(m.f) < 6 or size(m)[1] > 11 or m.v['p'][:, 2].min() > 21))
    drop(parts, gone)


def dun(p, n, l, hair):
    """A dun coat, lighter above and darker below, and where `hair` says so, black, with the strands of the old drawing `l` (its light)."""
    c = np.array(DUN, float) * (.74 + .24 * ease(n[:, 2], -.8, .7) + .3 * (grain(p, 3.1) - .5) + .14 * (grain(p, .8) - .5) + .1)[:, None]
    c = mix(c, c * [.8, .74, .68], .7 * np.exp(-(p[:, 0] / .55) ** 2) * ease(n[:, 2], .5, .9))  # The dark line down its back.
    return mix(c, np.array(BLACK, float) * (.55 + .013 * l + .2 * ease(n[:, 2], 0, 1))[:, None], hair)


def wool(p):
    """Undyed wool."""
    return np.array([198, 175, 136.]) * (.96 + .1 * (grain(p, .5) - .5) + .1 * (grain(p, 2.2) - .5))[..., None]


def horseman(sheet, levels):
    """What stays of the old pack, repainted: a dun horse with black points, a brown blanket on a rope girth, an undyed skirt, bare
    legs in laced sandals."""
    def coat(c, p, n, level):
        y, z = p[:, 1], p[:, 2]
        soft = sheet.soft
        grey = 1 - (soft[:, 0] - soft[:, 2]) / np.maximum(soft[:, 0], 1)
        hair = ease(grey, .5, .66) * ((y > 1) & (z > 24 + .7 * np.maximum(y - 8, 0) + .9 * np.maximum(y - 11, 0)) | (y < -13) & (np.abs(p[:, 0]) < 2.6))
        hair = np.maximum(hair, np.maximum(ease(-y, 15.6, 16.4), (np.abs(p[:, 0]) < 2.2) & (y < -10) & (z < 17) | (y < -13.9) & (z < 18.5) | (np.abs(p[:, 0]) < 1.6) & (y < -12.2) & (z < 22.5)))
        ridge = ease(-np.abs(p[:, 0] - .75) + .3 * (grain(p, .6) - .5), -1.15, -.85) * ease(z, 30, 30.6)
        hair = mix(hair[:, None], ridge[:, None], ease(y + .4 * (grain(p, .5) - .5), 13.6, 14.2))[:, 0]  # The old paint is no guide where the old head was.
        low = ease(-z + .6 * (grain(p, .9) - .5), -14.2, -10.4)  # The black runs up to the knee.
        return dun(p, n, light(c), np.maximum(hair, low))

    def cannon(c, p, n, level):
        """The old socks were white, the old hooves brown."""
        l, warm = light(c), 1 - c[:, 2] / np.maximum(c[:, 0], 1)
        hoof = ease(warm, .15, .22) * ease(-l, -150, -130) * ease(l, 50, 60)
        black = np.array(BLACK, float) * (1.0 + .5 * (grain(p, .8) - .5) + .3 * ease(n[:, 2], -.3, 1))[:, None]
        return mix(black, c * .86, hoof)

    def blanket(c, p, n, level):
        weave = np.sin(p[:, 1] * 11) * np.sin(p[:, 2] * 11 + np.abs(p[:, 0]) * 11)
        c = np.array([94, 64, 44.]) * (.92 + .07 * weave + .3 * (grain(p, 1.5) - .5) + .12 * ease(n[:, 2], 0, 1))[:, None]
        edge = np.minimum(np.minimum(p[:, 1] + 6, 3.5 - p[:, 1]), p[:, 2] - 17.6)
        return mix(c, (56, 37, 26), .75 * ease(-edge, -.5, -.3))

    def rope(c, p, n, level):
        twist = .5 + .5 * np.sin((p[:, 2] + np.abs(p[:, 0]) + 1.6 * p[:, 1]) * 6)
        return np.array([160, 126, 82.]) * (.6 + .5 * twist)[:, None]

    def skirt(c, p, n, level):
        a = np.arctan2(p[:, 0], p[:, 1] + 1.6)
        fold = np.sin(a * 9 + .8 * np.sin(p[:, 2] * 1.1)) * ease(-p[:, 2], -30, -27)
        c = wool(p) * (1 + .05 * fold)[:, None]
        return mix(c, (140, 114, 80), .7 * ease(-p[:, 2], -25.4, -24.6))

    def shin(c, p, n, level):
        return np.array(SKIN, float) * (.95 + .12 * (grain(p, 1.1) - .5) + .1 * ease(n[:, 2], -.5, 1))[:, None]
    leg = lambda m: bones(m) <= {23, 24, 28, 29} and size(m)[2] > 6  # noqa: E731
    saddle = lambda m: bones(m) == {1} and size(m)[1] > 4  # noqa: E731
    sheet.on(lambda m: bones(m) <= HORSE and (len(bones(m)) > 3 or size(m)[2] > 6.5 and bones(m) != {1}), coat)
    sheet.on(lambda m: bones(m) <= set(range(6, 18)) and m.v['p'][:, 2].min() < 6, cannon)
    sheet.on(saddle, blanket)
    sheet.on(lambda m: bones(m) == {1} and not saddle(m), rope)
    sheet.on(lambda m: 18 in bones(m), skirt)
    sheet.on(leg, shin)
    sheet.put(BOXES['wood'], wood(*BOXES['wood'][2:], (140, 96, 60)))
    sheet.put(BOXES['steel'], steel(48, 128, (146, 108, 66)) * [.74, .56, .38])
    for level, parts in enumerate(levels):
        i, old = weapon(parts, 30)
        parts[i:i + 1] = pole(old, 30, (-.22, 1, 0), (.34, .36, .40)[level], (6, 5, 4)[level], 4.8, leaf(level, (.72, .8, .95)[level]), BOXES['wood'], BOXES['steel'])
        shine(parts, lambda m: bones(m) == {30} and size(m)[2] < 8, 60)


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


# The horse's head: from the poll down to the lips, how far the line of its face stands out, how deep the head is there, and its
# half widths at the edge of the face, the eye, the cheek and the jaw.
FACE = [(-.6, -2.2, 2.4, .7, 1.0, 1.1, .7), (.1, -.25, 4.2, 1.0, 1.5, 1.62, 1.0), (1.3, .3, 4.8, 1.15, 1.72, 1.78, 1.05), (2.3, .42, 4.8, 1.3, 1.98, 1.8, 1.05),
        (3.1, .38, 4.6, 1.2, 1.9, 1.78, 1.0), (3.9, .2, 4.4, 1.0, 1.5, 1.66, .95), (4.9, .02, 3.55, .86, 1.22, 1.3, .85), (6.2, -.08, 2.8, .78, 1.02, 1.08, .8),
        (7.5, -.05, 2.5, .78, 1.05, 1.08, .82), (8.5, .1, 2.55, .82, 1.3, 1.16, .85), (9.4, -.02, 2.45, .78, 1.22, 1.12, .8), (10.1, -.5, 1.7, .5, .85, .85, .6)]
POLL, DOWN, OUT = np.array([1.05, 16.75, 32.75]), np.array([0, .53, -.848]), np.array([0, .848, .53])
ACROSS = (0, .02, .13, .32, .6, .88, 1)  # How deep each of those stands, from the face's middle line to the jaw's.

REIN_ROOM = (.32, .4, .5)  # How far the reins lie from the horse's neck, by copy.


class Muzzle:
    """The Horseman's horse's head as a skin round its long bone, with the paint that goes on it."""

    def __init__(self, yaw):
        r = R.turned(np.radians(-yaw) * UP)
        self.side, self.down, self.out = r @ np.array([1., 0, 0]), r @ DOWN, r @ OUT
        self.table = np.array(FACE)

    def at(self, s, k, wide):
        """The place at `s` down the head, `k` of its depth from the face to the jaw and `wide` to its left."""
        o, deep = (np.interp(s, self.table[:, 0], self.table[:, i]) for i in (1, 2))
        return POLL + s * self.down + (o - k * deep) * self.out + wide * self.side

    def ring(self, row):
        half = [(0, 0), (.55 * row[3], ACROSS[1]), *zip(row[3:], ACROSS[2:6]), (0, 1)]
        way = [(w, k) for w, k in half] + [(-w, k) for w, k in half[-2::-1]]
        return [self.at(row[0], k, w) for w, k in way[6:] + way[1:7]]  # From under the jaw, up its right side and down its left.

    def skin(self, level, box):
        rows = [self.table[i] for i in (range(12), (0, 1, 3, 5, 7, 9, 10, 11), (0, 2, 4, 6, 9, 11))[level]]
        rings_ = np.array([self.ring(r) for r in rows])
        pick = (range(13), (0, 1, 3, 4, 5, 7, 8, 9, 11, 12), (0, 2, 3, 6, 9, 10, 12))[level]
        us, vs = np.arange(13)[list(pick)] / 12, np.array([(r[0] + .6) / 10.9 for r in rows])
        tip = np.tile(self.at(10.3, .5, 0), (1, len(pick), 1))
        rings_ = np.concatenate([rings_[:, list(pick)], tip])
        m = K.surface(rings_, box, us, np.r_[vs, 1])
        line = np.array([self.at(s, .5, 0) for s in self.table[:, 0]])
        q = m.v['p'].astype(float)
        near = line[np.linalg.norm(q[:, None] - line, axis=2).argmin(1)]
        if ((q - near) * m.v['n'][:, :3]).sum() < 0:
            m.v['n'][:, :3] *= -1
        if (np.cross(q[m.f[:, 1]] - q[m.f[:, 0]], q[m.f[:, 2]] - q[m.f[:, 0]]) * (q[m.f].mean(1) - near[m.f[:, 0]])).sum() < 0:
            m.f = m.f[:, ::-1]
        m.v['n'][:, 3], m.v['extra'][:, 1] = 127, 12
        s = (q - POLL) @ self.down
        m.h[:] = 0
        for i, x in enumerate(s):
            t = float(ease(x, -1.6, .4))
            hold(m.h[i], [(3, .35 + .65 * t), (2, .65 * (1 - t))])
        return m

    def paint(self, u, v):
        """Coat, eyes, nostrils, mouth and a leather bridle. `k` is 0 on the face's middle line and 1 under the jaw."""
        s, j = v * 10.9 - .6, np.abs(u * 12 - 6)
        k = np.interp(j, range(7), ACROSS)
        w = np.where(u < .5, -1, 1) * np.interp(j, range(7), (0, .5, 1, 1.7, 1.75, 1, 0))
        p = np.stack([w, s, k * 4], -1)
        c = np.array(DUN, float) * (1.0 + .12 * (grain(p, 1.4) - .5) + .08 * (grain(p, .4) - .5) - .14 * ease(k, .55, 1))[..., None]
        c = mix(c, c * [1.12, 1.14, 1.18], .7 * np.exp(-(j / 1.1) ** 2) * ease(s, 1, 3))  # The bone of the nose catches the light.
        c = mix(c, c * [.74, .68, .62], .55 * np.exp(-((j - 3.75 - .06 * (s - 4)) / .4) ** 2) * ease(s, 3.6, 4.6) * ease(-s, -7.6, -6.4))  # Under the cheekbone.
        c = mix(c, c * [.72, .66, .6], .6 * np.exp(-((s - 4.35 - .8 * (1 - (j - 4.2) ** 2 / 3)) / .3) ** 2) * (j > 3.4))  # The round of the jaw.
        c = mix(c, np.array([74, 60, 54.]) * (.9 + .25 * grain(p, .5))[..., None], ease(s + .5 * (grain(p, .8) - .5), 7.2, 8.7) * .93)
        c = mix(c, BLACK, ease(-s - .12 * j + .3 * grain(p * 3, .5), -.75, -.45) * (j < 3.4))  # The mane begins between the ears.
        # Eye: a dark socket, a light lid over it, the ball and its spark.
        y, z = (s - 2.55) * 1., (j - 2.72) * 1.15
        r = np.hypot(y / .46, (z + .1 * y) / .27)
        c = mix(c, c * [.42, .37, .34], ease(-r, -1.95, -1.1))
        c = mix(c, np.array(DUN) * 1.12, np.exp(-((z + .56 + .12 * y * y) / .13) ** 2 - (y / .7) ** 4) * .9)
        c = np.where((r < 1)[..., None], np.array([24, 16, 13.]), c)
        c = np.where((np.hypot(y + .12, z + .13) < .07)[..., None], np.array([214, 206, 192.]), c)
        hole = np.hypot((s - 9.05 + .5 * (j - 2.5)) / .42, (j - 2.55) / .52)
        c = mix(c, c * 1.35 + 10, .7 * np.exp(-((hole - 1.35) / .25) ** 2))
        c = np.where((hole < 1)[..., None], np.array([24, 17, 16.]), c)
        c = np.where(((np.abs(j - 4.15 - .25 * (9.6 - s)) < .1) & (s > 8.1))[..., None], np.array([30, 21, 19.]), c)
        # The bridle: over the poll, across the brow, down the cheek to the bit, round the nose, under the throat.
        q = np.interp(j, range(7), (0, .6, 1.3, 2.3, 3.6, 4.9, 5.9)) * np.interp(s, self.table[:, 0], self.table[:, 2]) / 4.9
        lines = [((.3, 2.2), (1.9, 3.5)), ((1.9, 3.5), (6.2, 2.05)), ((6.2, 2.05), (8.2, 2.0)), ((.75, 2.5), (1.15, 0)), ((6.2, 0), (6.35, 3.6)), ((1.0, 3.0), (1.9, 5.9))]
        strap = np.minimum.reduce([near_line(s, q, *line) for line in lines])
        c = mix(c, c * .62, ease(-strap, -.36, -.2))
        c = np.where((strap < .21)[..., None], np.array([92, 56, 37.]) * (.9 + .25 * grain(p, .35))[..., None], c)
        c = mix(c, (64, 38, 25), (np.abs(strap - .2) < .035))
        knot = np.minimum(np.hypot(s - 6.25, q - 2.05), np.hypot(s - 8.2, q - 2.0))
        return np.where((knot < .33)[..., None], np.array([78, 48, 32.]) * (1.3 - 1.1 * knot)[..., None], c)

    def ears(self, level, box):
        out = []
        for x in (1, -1):
            root = self.at(.15, .16, x * .95)
            way = norm(UP * .95 + self.out * .28 + self.side * x * .34)
            path = [root - way * .9, root + way * .55, root + way * 1.35, root + way * 2.35]
            wide = [(.5, .36), (.62, .34), (.46, .24), (.04, .03)]
            keep = (0, 1, 2, 3) if level == 0 else (0, 1, 3)
            out.append(tube([path[i] for i in keep], [wide[i] for i in keep], (6, 4, 3)[level], box, [[(3, 1)]] * len(keep), norm(self.side + x * .35 * self.out)))
        return out

    def forelock(self, level, box):
        """Locks that fall from the poll between the ears over the brow."""
        out = []
        locks = ((-.5, 2.5, -.35), (.1, 3.1, .15), (.6, 2.3, .5), (-.15, 2.0, -.8), (.3, 1.7, .95))[:(5, 3, 1)[level]]
        for x, long, off in locks if level < 2 else ((.05, 2.7, .1),):
            path = [self.at(s, 0, x + off * s / long) + self.out * h for s, h in ((-.5, -.7), (.3 * long, .32), (.7 * long, .22), (long, .04))]
            fat = 1.7 if level == 2 else 1
            wide = [(.45 * fat, .3), (.5 * fat, .24), (.34 * fat, .16), (.04, .03)]
            out.append(tube(path, wide, (5, 4, 3)[level], box, [[(3, 1)]] * 4, self.side))
        return out


def smoothed(m):
    """Its light, made new from its shape: the old directions leaned on what lay against it."""
    p = m.v['p'].astype(float)
    turn = np.cross(p[m.f[:, 1]] - p[m.f[:, 0]], p[m.f[:, 2]] - p[m.f[:, 0]])
    turn *= np.sign((turn * m.v['n'][m.f[:, 0], :3]).sum())
    at_ = np.unique(p.round(3), axis=0, return_inverse=True)[1].ravel()
    total = np.zeros((at_.max() + 1, 3))
    for k in range(3):
        np.add.at(total, at_[m.f[:, k]], turn)
    m.v['n'][:, :3] = K.unit_bytes(total[at_])
    return m


def closed(m, most=12):
    """Its small holes filled: where a stud or a strap lay, the old mesh had no skin."""
    at_ = np.unique(m.v['p'].round(3), axis=0, return_inverse=True)[1].ravel()
    edges = {}
    for f in m.f:
        for a, b in zip(f, np.roll(f, -1)):
            if at_[a] != at_[b]:
                edges[at_[a], at_[b]] = a, b
    way = {}
    for (i, j), (a, b) in edges.items():
        if (j, i) not in edges:
            way.setdefault(j, []).append((i, b))
    corners, sides, spots = [], [], []
    for start in sorted(way):
        loop, i = [], start
        while way.get(i) and len(loop) <= most:
            j, corner = way[i].pop()
            loop.append(corner)
            i = j
            if i == start:
                break
        if i != start or not 3 <= len(loop) <= most:
            continue
        first = len(m.v) + len(corners)
        corners += loop
        sides += [(first, first + k, first + k + 1) for k in range(1, len(loop) - 1)]
        spots += [m.v['uv'][loop[0]]] * len(loop)
    if corners:
        new = m.v[corners].copy()
        new['uv'] = spots
        m.v, m.h, m.f = np.concatenate([m.v, new]), np.concatenate([m.h, m.h[corners]]), np.concatenate([m.f, np.array(sides)])
    return m


def throat(m, muzzle):
    """The old neck without its old head and ears. Its end is drawn in under the new head, and its underside back to the new jaw."""
    m = cut(m, lambda q, b: ((q[:, :, 2] > 32.5) & (q[:, :, 1] > 15.7) & (np.abs(q[:, :, 0] - 1) > .55)).any(1))
    p = m.v['p'].astype(float)
    ahead = ease(p[:, 1], 11.5, 15.5) * ease(-p[:, 2], -28.5, -26.5) * ease(p[:, 2], 19, 23)
    p += ahead[:, None] * (0, -1.5, .5)
    q = p - POLL
    s, o, x = q @ muzzle.down, q @ muzzle.out, q @ muzzle.side
    face, deep, eye, cheek, jaw = (np.interp(s, muzzle.table[:, 0], muzzle.table[:, i]) for i in (1, 2, 4, 5, 6))
    k = (face - o) / deep
    under = (s > .1) & (k < .93) & (p[:, 1] > 13)
    k_, wide = np.clip(k, .14, .86), .72 * np.interp(k, (0, .3, .6, .9), (.5, 1, 1, .6)) * np.minimum(eye, cheek)
    new = POLL + s[:, None] * muzzle.down + (face - k_ * deep)[:, None] * muzzle.out + np.clip(x, -wide, wide)[:, None] * muzzle.side
    m.v['p'] = np.where(under[:, None], new, p)
    deep_in = under & (s > 2.2)
    return m.pick(~deep_in[m.f].all(1))


HEART = np.array([.05, -.35, 37.7])  # The middle of the Spearman's head, in his own pack.


def levy():
    """The plain Spearman's head in three copies, and his paint."""
    here, sheet, K.SOURCE = K.SOURCE, K.SHEET, LEVY
    source = K.pack('foot')
    heads = [max((m for m in K.parts(source, level) if bones(m) <= {5, 6}), key=lambda m: len(m.f)) for level in range(3)]
    K.SOURCE, K.SHEET = here, sheet
    return heads, source['paint'].astype(float)


def folded(a):
    """Where round the patch an angle lies: more room in front than behind."""
    t = np.abs(a) / np.pi
    return .5 + .5 * np.sign(a) * (1.6 * t - .6 * t * t)


def seen(head, paint, w, h):
    """His head's paint as it is seen from all round, by direction from the middle of the head."""
    t = np.linspace(0, 1, 2001)
    u, v = np.meshgrid((np.arange(w) + .5) / w * 2 - 1, (np.arange(h) + .5) / h)
    a = np.sign(u) * np.pi * np.interp(np.abs(u), 1.6 * t - .6 * t * t, t)
    b = np.pi * (.5 - v)
    way = np.stack([np.cos(b) * np.sin(a), np.cos(b) * np.cos(a), np.sin(b)], -1).reshape(-1, 3)
    q, spot = head.v['p'].astype(float)[head.f] - HEART, (head.v['uv'] / 65535 * paint.shape[1::-1])[head.f]
    best, place = np.zeros(len(way)), np.zeros((len(way), 2))
    for corner, (p0, p1, p2) in zip(spot, q):  # The outermost crossing along each direction.
        det = p0 @ np.cross(p1, p2)
        if abs(det) < 1e-9:
            continue
        s = np.stack([way @ np.cross(p1, p2), way @ np.cross(p2, p0), way @ np.cross(p0, p1)], 1) / det
        far = 1 / np.maximum(s.sum(1), 1e-9)
        hit = (s.min(1) > -1e-4) & (s.sum(1) > 1e-6) & (far > best)
        best[hit], place[hit] = far[hit], (s[hit] * far[hit, None]) @ corner
    x, y = np.clip(place - .5, 0, np.array(paint.shape[1::-1]) - 1.01).T
    i, j = x.astype(int), y.astype(int)
    x, y = (x - i)[:, None], (y - j)[:, None]
    c = (paint[j, i] * (1 - x) + paint[j, i + 1] * x) * (1 - y) + (paint[j + 1, i] * (1 - x) + paint[j + 1, i + 1] * x) * y
    return c.reshape(h, w, 3), (best > 0).reshape(h, w)


def likeness(head, box, middle, scale, turn):
    """The Spearman's head on the Horseman's shoulders. His paint is scattered over his own sheet, so what is seen from all round
    his head is gathered in one patch, and every copy finds its places there by direction."""
    p = head.v['p'].astype(float)
    way = p - HEART
    far = np.linalg.norm(way, axis=1)
    a, b = np.arctan2(way[:, 0], way[:, 1]), np.arcsin(way[:, 2] / far)
    f = head.f
    corner = head.v[f.ravel()]  # Each triangle gets its own corners where it crosses the seam behind.
    ang = a[f]
    ang = np.where((ang.max(1) - ang.min(1) > np.pi)[:, None] & (ang < 0), ang + 2 * np.pi, ang)
    top = np.abs(b[f]) > 1.45
    ang = np.where(top, np.where(top, 0, ang).sum(1, keepdims=True) / np.maximum((~top).sum(1, keepdims=True), 1), ang)
    x, y, w, high = box
    uu = np.clip(folded(ang), 0, 1)
    vv = .5 - b[f] / np.pi
    corner['uv'] = np.rint(np.stack([x + 1 + uu.ravel() * (w - 2), y + 1 + vv.ravel() * (high - 2)], 1) / K.SHEET * 65535)
    corner, at_ = np.unique(corner, return_inverse=True)
    m = K.Mesh(corner, at_.reshape(-1, 3), np.zeros((len(corner), 8), 'u1')).held((20, 1))
    r = R.turn(*turn)
    m.v['p'] = (m.v['p'].astype(float) - HEART) @ r.T * scale + middle
    m.v['n'][:, :3] = K.unit_bytes(m.v['n'][:, :3].astype(float) @ r.T)
    m.v['extra'][:, 1] = 0
    return m


def slung(level, box, back, leather):
    """The rawhide shield on his back: a shallow dish with a stitched rim, lying against his tunic on his chest's bone, and the
    sling's leather from his shoulder and his back into it. Wider or farther to his right, it would cut his raised arm, and
    leather farther round his ribs would cut the left one."""
    middle, out, small = np.array([-.637, -4.72, 33.407]), norm((-.14, -1, .06)), 3.85 / 4.42
    up = norm(UP - out * (out @ UP))
    side = np.cross(up, out)
    n = (18, 12, 8)[level]
    a = np.linspace(0, 2 * np.pi, n + 1)
    ring = lambda r, d: middle + d * out + r * small * (np.sin(a)[:, None] * side + np.cos(a)[:, None] * up)  # noqa: E731
    dish = [(0, .62), (2.6, .5), (4.05, .2), (4.3, .24), (4.42, .04), (4.28, -.12)]
    dish = [dish[i] for i in ((0, 1, 2, 3, 4, 5), (0, 1, 3, 4, 5), (0, 3, 5))[level]]
    out_ = []
    for rows, which in ((dish, box), ([(4.28, -.12), (4.0, .02), (0, .12)], back)):
        if which is back and level:
            rows = [rows[0], rows[-1]]
        m = K.surface(np.array([ring(r, d) for r, d in rows]), which, np.linspace(0, 1, n + 1), [0 if which is box and r == 0 else r / 4.42 for r, _ in rows])
        # A disc's paint is laid flat: as seen from in front.
        q = m.v['p'].astype(float) - middle
        x, y, w, h = which
        m.v['uv'] = np.rint(np.stack([x + w * (.5 + .485 * (q @ side) / 4.42 / small), y + h * (.5 - .485 * (q @ up) / 4.42 / small)], 1) / K.SHEET * 65535)
        face_ = out if which is box else -out
        t = q[m.f]
        turn_ = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        if (turn_ @ face_).sum() < 0:
            m.f = m.f[:, ::-1]
        if (m.v['n'][:, :3] @ face_).sum() < 0:
            m.v['n'][:, :3] *= -1
        m.held((19, 1))
        m.v['n'][:, 3], m.v['extra'][:, 1] = 127, 10
        out_.append(m)
    for path in ([(-2.3, -1.7, 37.25), (-2.2, -3.2, 37.0), (-1.9, -4.6, 36.0)], [(1.6, -3.5, 32.3), (1.4, -4.3, 32.4), (.9, -5.17, 32.6)]):
        out_.append(tube([np.array(p) for p in path], [(.4, .14)] * 3, (6, 4, 3)[level], leather, [[(19, 1)]] * 3, UP))
        if not .12 < (np.array(path[-1]) - middle) @ out < .5 or np.linalg.norm(np.array(path[-1]) - middle) > 4 * small:
            raise SystemExit('A strap misses the shield on his back')
    return out_


def rawhide(u, v):
    """Hide shrunk over a wooden hoop and laced round the edge."""
    x, y = (u - .5) / .485, (.5 - v) / .485
    r, a = np.hypot(x, y), np.arctan2(x, y)
    p = np.stack([x * 4.4, y * 4.4, 0 * x], -1)
    c = np.array([176, 136, 92.]) * (.9 + .34 * (grain(p, 1.7) - .5) + .12 * (grain(p, .45) - .5) + .1 * y)[..., None]
    crease = np.abs(np.sin(a * 3.5 + 1.2 * np.sin(r * 5) + 2)) < .035
    c = mix(c, c * .8, crease * ease(r, .15, .4) * ease(-r, -.86, -.7))
    c = mix(c, c * .66, .8 * np.exp(-((r - .885) / .022) ** 2))
    rim = np.array([134, 92, 58.]) * (.92 + .3 * (grain(p, .6) - .5))[..., None]
    c = mix(c, rim, ease(r, .895, .91))
    stitch = (np.abs((a / (2 * np.pi) * 22) % 1 - .5) < .1) & (r > .83) & (r < .985)
    return mix(c, (72, 44, 28), stitch * .95)


def inside(u, v):
    x, y = (u - .5) / .485, (.5 - v) / .485
    r = np.hypot(x, y)
    c = np.array([112, 78, 50.]) * (.85 + .3 * grain(np.stack([x * 9, y * 1.5, 0 * x], -1), 1))[..., None]
    return mix(c, (134, 92, 58), r > .9)


def tied(level, box):
    """The knot of the belt in front, and its two ends hanging over his lap."""
    at_ = np.array([.5, 1.1, 30.75])
    out = [tube([at_ + (-.6, -.12, .1), at_ + (0, .16, 0), at_ + (.6, -.12, -.1)], [(.34, .16), (.52, .34), (.34, .16)], (6, 4, 3)[level], box, [[(18, 1)]] * 3, UP)]
    for x, long in ((-.32, 2.0), (.34, 2.5))[:(2, 2, 1)[level]]:
        path = [at_ + (x * .4, .16, -.2), at_ + (x * 1.1, .95, -.45 * long), at_ + (x * 1.7, 1.75, -long)]
        out.append(tube(path, [(.3, .09), (.34, .08), (.4, .06)], (4, 4, 3)[level], box, [[(18, 1)]] * 3, (1, 0, 0)))
    return out


def bridled(horse, muzzle, arm, level, box):
    """The Horseman's reins: two straps from the horse's mouth, close along its neck and through his fist. The neck's own bones carry
    them, so they bend with it; the hand has only the last of them, and may slide on it as he breathes."""
    out = []
    skin_, share = np.concatenate([m.v['p'].astype(float) for m in horse]), np.concatenate([carried(m) for m in horse])
    grip, axis = arm.grip, arm.axis
    for s in (1, -1):
        aside = arm.palm * .09 * s
        bit = [muzzle.at(8.0, .64, 1.34 * s), muzzle.at(8.15, .62, .7 * s)]
        y = np.linspace(7.2, bit[0][1] - .5, 60)
        top = grip + 1.25 * axis
        z = top[2] + (bit[0][2] - top[2]) * ((y - top[1]) / (bit[0][1] - top[1])) - .5 * np.sin(np.pi * (y - y[0]) / (y[-1] - y[0]))
        x = np.array([max(outside(horse, a, b + d, s) or 0 for d in (-.3, 0, .3)) for a, b in zip(y, z)])
        x = np.array([x[np.abs(y - k) < (1.1, 1.3, 1.8)[level]].max() for k in y]) + REIN_ROOM[level]
        x = np.convolve(np.pad(x, 6, 'edge'), np.ones(13) / 13, 'valid')
        way = np.concatenate([[grip - 1.3 * axis + aside, grip + aside, grip + .95 * axis + aside, top + aside * 2 + [0, .35, -.05]], np.stack([x * s, y, z], 1), bit])
        keep = [0, 1, 2, 3, *(4 + np.linspace(0, 59, (9, 7, 5)[level]).round().astype(int)), len(way) - 2, len(way) - 1]
        way = way[keep]
        held = []
        for k, p in enumerate(way):
            far = np.linalg.norm(skin_ - p, axis=1)
            near = np.exp(-(far - far.min()) / .5)
            w = (share * near[:, None]).sum(0) / near.sum()
            t = float(ease(p[1], 6.4, 10.5)) if k > 3 else 0
            if k >= len(way) - 2:
                t, w = 1, np.array([0, 0, 0, 1.])
            held.append([(31, 1 - t), *((b, t * w[b]) for b in (1, 2, 3))])
        side = np.where(np.arange(len(way))[:, None] < 4, arm.d, [0, .4, 1.])
        out.append(tube(way, [((.25, .11), (.27, .13), (.36, .24))[level]] * len(way), (4, 4, 3)[level], box, held, side[0]))
    return out


def carried(m):
    """How much of each corner the barrel, the neck and the head carry."""
    w = np.zeros((len(m.h), 4))
    for k in range(4):
        b = m.h[:, k]
        ok = b < 4
        w[np.where(ok)[0], b[ok]] += m.h[ok, 4 + k] / 255.
    return w / np.maximum(w.sum(1), 1e-6)[:, None]


def dress_horseman(sheet, levels, line):
    """A plain tunic with short sleeves, a tied belt, a strap for the shield on his back, bare arms, a spear and the reins."""
    right = Arm(False, (-3.6, -1.85, 35.5), held_at(line, 36.6), line[1], (-.5, -.5, -1), 5.3, 4.9, .34)
    left = Arm(True, (3.3, -2.0, 35.5), (1.25, 5.1, 31.3), (-.2, .5, .85), (.75, -.5, -1), 5.3, 4.9, .2)
    room = Room((280, 1040, 740, 360), (1420, 776, 364, 624))
    box = {name: room(*wide) for name, wide in (('horse', (360, 264)), ('head', (352, 248)), ('lock', (64, 96)), ('ear', (72, 72)), ('thumb', (64, 64)), ('tie', (40, 64)), ('sling', (32, 48)), ('belt', (256, 40)),
           ('trunk', (328, 208)), ('shield', (248, 248)), ('back', (112, 112)), ('arm', (120, 160)), ('fist', (128, 128)), ('sleeve', (112, 152)))}
    rows = [(29.8, -.2, -1.6, 3.45, 2.55), (30.8, -.2, -1.65, 3.2, 2.35), (31.5, -.2, -1.65, 3.6, 2.62), (32.8, -.2, -1.7, 3.75, 2.6), (34.2, -.2, -1.7, 4.0, 2.65), (35.6, -.2, -1.75, 4.0, 2.4),
            (36.6, -.2, -1.85, 3.5, 1.95), (37.2, -.2, -1.95, 2.55, 1.65), (37.7, -.22, -1.95, 1.75, 1.45), (38.4, -.25, -1.85, 1.38, 1.35), (39.9, -.3, -1.6, 1.25, 1.3)]

    def tunic(u, v):
        x, y, z, a = on_trunk(rows)(u, v)
        fold = np.sin(a * 11 + 1.6 * np.sin(z * .8) + .7 * (z - 30)) * ease(-z, -35.2, -31.5) + .5 * np.sin(a * 4 + z * 1.5)
        c = wool(np.stack([x, y, z], -1)) * (.98 + .075 * fold - .13 * np.exp(-((z - 31.3) / .5) ** 2))[..., None]
        skin_ = np.array(SKIN, float) * (.98 - .16 * ease(-z, -39.4, -38.6) + .06 * np.sin(a * 2) ** 2)[..., None]
        collar = 36.85 - .75 * np.exp(-(a / .6) ** 2) - .2 * np.exp(-((np.abs(a) - np.pi) / .7) ** 2)
        c = mix(c, (150, 124, 86), np.abs(z - collar + .16) < .09)
        c = mix(c, skin_, z > collar)
        c = mix(c, c * [.7, .58, .52], .6 * np.exp(-((z - collar - .08) / .14) ** 2) * (z > collar))
        # The shield's strap runs from his right shoulder to his left hip, in front and behind.
        off = ((x + 2.35) * (37.2 - 30.6) + (z - 37.2) * (2.9 + 2.35)) / np.hypot(37.2 - 30.6, 2.9 + 2.35)
        strap = np.abs(off) < .4
        hide = np.array([116, 74, 46.]) * (.85 + .3 * grain(np.stack([x * 2, y * 2, z * 2], -1), .5))[..., None]
        c = mix(c, c * .66, (np.abs(off - .18) < .56) & ~strap)
        return np.where(strap[..., None], mix(hide, (66, 41, 26), np.abs(np.abs(off) - .33) < .07), c)

    def sleeved(u, v):
        p = np.stack([np.cos(u * 6.283) * 1.6, np.sin(u * 6.283) * 1.6, v * 4], -1)
        c = wool(p) * (1 + .09 * np.sin(u * 6.283 * 4 + 3 * v) * ease(v, .1, .5))[..., None]
        c = mix(c, (150, 124, 86), .7 * (np.abs(v - .84) < .022))
        return mix(c, (92, 70, 52), ease(v, .915, .94))

    def belt(u, v):
        c = np.array([122, 62, 44.]) * (.85 + .3 * grain(np.stack([u * 40, v * 3, 0 * u], -1), 1))[..., None]
        return mix(c, (74, 36, 27), np.abs(v - .5) > .37)
    hairy = lambda u, v: np.array(BLACK, float) * (.75 + .8 * (.5 + .5 * np.sin(u * 6.283 * 5 + 2 * v)) ** 3)[..., None]  # noqa: E731
    pricked = lambda u, v: mix(mix(np.array(DUN, float) * (1.02 - .1 * v)[..., None], (84, 62, 50), ease(np.sin(u * 6.283), .35, .7) * ease(v, .15, .3) * ease(-v, -.95, -.8)), BLACK, ease(v, .86, .97))  # noqa: E731
    muzzle = Muzzle(2)  # Turned further to his left, it goes into a War Elephant's siege tower in the hex ahead.
    faces, paint_ = levy()
    got, there = seen(faces[0], paint_, *box['head'][2:])
    paints = {'horse': muzzle.paint, 'trunk': tunic, 'shield': rawhide, 'back': inside, 'sleeve': sleeved, 'arm': flesh(SKIN), 'fist': fingers(SKIN), 'thumb': flesh(np.multiply(SKIN, .97)),
              'belt': belt, 'tie': belt, 'sling': lambda u, v: np.array([116, 74, 46.]) * (.85 + .3 * grain(np.stack([u * 4, v * 6, 0 * u], -1), .5))[..., None], 'lock': hairy, 'ear': pricked, 'head': lambda u, v: np.where(there[..., None], got, (70, 46, 32))}
    for name, colour in paints.items():
        padded(sheet, box[name], spread(box[name], colour))
    for level, parts in enumerate(levels):
        i = next(i for i, m in enumerate(parts) if {1, 2, 3} <= bones(m) <= HORSE)
        parts[i] = smoothed(closed(throat(parts[i], muzzle)))
        for m in parts:  # The blanket kept the dent of the old rider's thighs.
            if bones(m) == {1} and size(m)[1] > 4:
                x, z = m.v['p'][:, 0], m.v['p'][:, 2]
                wide = np.interp(z, (17.5, 19, 21, 23, 24.5), (6.75, 6.47, 6.03, 5.2, 3))
                m.v['p'][:, 0] = np.where(np.abs(x) > 2.5, np.sign(x) * np.maximum(np.abs(x), wide), x)
                smoothed(closed(m))
        for m in parts:  # The sun is given the next coarser copy, which stains this one with shade wherever it stands proud of it.
            if level and bones(m) <= HORSE and (len(bones(m)) > 3 or bones(m) == {1} and size(m)[1] > 4):
                on = np.isin(K.main_bone(m.h), (1, 2))[:, None]
                m.v['p'] -= on * (.17, .3)[level - 1] * m.v['n'][:, :3] / 127
        horse = [parts[i], muzzle.skin(level, box['horse'])]
        drop(parts, lambda m: 31 in bones(m))  # The old reins and their loop.
        parts += [horse[1], *muzzle.ears(level, box['ear']), *muzzle.forelock(level, box['lock']), *bridled(horse, muzzle, left, level, box['sling'])]
        n = range(11) if level == 0 else (0, 1, 2, 4, 5, 6, 8, 10) if level == 1 else (0, 2, 4, 6, 8, 10)
        parts.append(trunk(level, [rows[i] for i in n], box['trunk'], 30.2, 32.6, (18, 19, 20), (18, 12, 8)))
        ring = [(-.2 + 3.55 * np.sin(a), -1.65 + 2.66 * np.cos(a)) for a in np.linspace(-np.pi, np.pi, (15, 11, 8)[level])]
        parts.append(shape([[(x, y, z) for x, y in ring] for z in (30.4, 31.1)], box['belt'], 18, (-.2, -1.65, 30.7)))
        parts += tied(level, box['tie']) + slung(level, box['shield'], box['back'], box['sling'])
        for arm, held in ((right, (19, 25, 26, 27)), (left, (19, 21, 22, 22))):
            marks, radii = ringed(BARE, level)
            sides = (9, 7, 5)[level]
            keep = [i for i, s in enumerate(marks) if s > .25]
            keep = [0, *keep] if level == 2 else keep
            parts.append(arm.sleeve([max(marks[i], .3) for i in keep], [np.multiply(radii[i], .94) for i in keep], sides, box['arm'], held))
            cloth = ([-.12, .12, .34, .56, .68], [1.35, 1.72, 1.68, 1.62, 1.74]) if level == 0 else ([-.12, .16, .68], [1.35, 1.72, 1.74])
            parts.append(arm.sleeve(*cloth, sides, box['sleeve'], held, [arm.shoulder + (1.3 * (-1 if arm.left else 1), 0, .15)], shut=True))
            for m in parts[-2:]:
                m.v['extra'][:, 1] = 8
            parts += arm.fist(level, held[2:], box['fist'], box['thumb'], 1.0)
        parts.append(likeness(faces[level], box['head'], np.array([-.3, -1.5, 40.75]), .84, (4, 0, 0)))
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
CREST = -.25, .4, -1.5  # Where the Horseman's left hand leaves the reins on the horse's neck, from the same place.
SHIELD = (-2.5, -8.5, 8)  # Where the Knight's shield hand ends up from its standing place, by the chest.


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
        reach_l = c([(0, (0, 0, 0)), (.12, (0, .5, 1)), (.36, (.6, .5, 4)), (.62, SHIELD), (1, SHIELD)], t)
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


# The Horseman's fall. Times are shares of the clip. He has to be lying still by .66: from there the page lets the fallen sink.
# Found by a search against the horse as it falls. After any change, check him against the horse, the ground and himself again, in half rows too.
FALLEN = {
    # His hips, from where he sat. At the end only x and y: how high he lies is LYING.
    'path': ((0, (0, 0, 0)), (.12, (0, .1, -.3)), (.22, (-.2, .3, -.9)), (.32, (-2.8, 2.8, -2.6)), (.41, (-6.6, 5, -7.4)), (.5, (-12.2, 6.5, -14.5)), (.6, (-16.6, 8.5)), (.66, (-17.5, 9.5)), (1, (-17.5, 9.5))),
    # His hips turn, in degrees.
    'turn': ((0, (0, 0, 0)), (.12, (3, 0, 0)), (.22, (-1, -1.1, 0)), (.32, (-9.6, -13, 1.9)), (.41, (-25.2, -38.3, 6.7)), (.5, (-56.9, -36.9, -.8)), (.6, (-83, -4.8, 15)), (.66, (-85.7, 10, 25.1)), (1, (-85.7, 10, 25.1))),
    'chest': ((0, (0, 0, 0)), (.12, (-5, 0, 0)), (.24, (2.7, -3.5, .1)), (.36, (-9.8, -9.2, 3.1)), (.48, (-6.8, -7.1, 3.3)), (.6, (4.8, -2, -4)), (.66, (.8, -1.2, -3.7)), (1, (.8, -1.2, -3.7))),
    'head': ((0, (0, 0, 0)), (.12, (6, 0, 0)), (.24, (-6, 0, 0)), (.36, (12, 0, 3)), (.48, (18, 4, 8)), (.6, (12, 8, 16)), (.66, (8, 10, 20)), (1, (8, 10, 20))),
    # They part to let the horse out from between them.
    'l.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (1.9, -1.1, -.2)), (.36, (-4.9, -13.6, -.4)), (.48, (-27.1, -23.5, -10.7)), (.6, (-41.2, 8.3, -5.2)), (.66, (-39.2, 7.8, .1)), (1, (-39.2, 7.8, .1))),
    'r.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (1.9, .2, 0)), (.36, (-4.6, 8.3, -.1)), (.48, (-13.8, 8, .7)), (.6, (-25.5, -2.1, -.1)), (.66, (-31.8, -4, -.3)), (1, (-31.8, -4, -.3))),
    'l.calf': ((0, 0), (.2, -2), (.36, -8.1), (.5, -18.5), (.62, .3), (1, .3)),
    'r.calf': ((0, 0), (.2, -2), (.36, -6), (.5, -4), (.62, 8), (1, 8)),
    # From its standing place, by the chest. It keeps the weapon to the end.
    'r.hand': ((0, (0, 0, 0)), (.12, (0, .6, 1.5)), (.24, (-1.6, 1, 2.7)), (.36, (-1.5, .8, 3.1)), (.48, (-.8, -.5, 2.1)), (.6, (-.9, -3, .2)), (.66, (-2, -3.3, .8)), (1, (-2, -3.3, .8))),
    # Where the weapon points.
    'way': ((0, (0, 0, 1)), (.14, (0, 0, 1)), (.24, (-.2, -.03, 1)), (.36, (-.53, -.23, 1.01)), (.48, (-.41, .26, .4)), (.6, (-.06, .98, .09)), (.66, (.13, .9, 0)), (1, (.13, .9, 0))),
    'roll': ((0, 0), (.24, .2), (.42, 7.2), (.6, -1.6), (.66, -2.9), (1, -2.9)),  # And how far it is turned about itself.
    # It leaves the reins and goes out to break the fall.
    'l.hand': ((0, (0, 0, 0)), (.12, (.1, .2, 1.5)), (.22, (1.6, 1.1, 2)), (.32, (2.7, 2, 4.9)), (.42, (2.2, 2.2, 7)), (.52, (2.5, 1, 6.5)), (.62, (4, -2.7, 4.4)), (.66, (4.5, -4.1, 3.6)), (1, (4.5, -4.1, 3.6))),
    # Where each elbow points, by the chest.
    'r.elbow': ((0, POLES['horseman'][0]), (.24, (-.8, -.62, -.69)), (.42, (-.99, -.55, -.36)), (.6, (-.98, -.56, -.5)), (1, (-.98, -.56, -.5))),
    'l.elbow': ((0, POLES['horseman'][1]), (.14, POLES['horseman'][1]), (.32, (1.03, .01, -1.22)), (.48, (1.03, -.59, -.98)), (.66, (1.03, .1, -.2)), (1, (1.03, .1, -.2))),
}
FREE = .18, .41  # When he comes out of the saddle.
LYING = 6.11, 1.94  # How high above the ground his hips and the weapon come to lie.


def slide(row, t):
    """A rider who goes over with his horse. He keeps his seat as it tips to its right, comes off that side shoulder first with his legs
    behind him, and lies on his face beside it."""
    rig, seat = row.rig, row.J['hips']
    now = {k: R.curve(v, t) for k, v in FALLEN.items() if k != 'path'}
    down = LYING[0] - seat[2]
    along = R.curve([(at, (*v[:2], v[2] if len(v) > 2 else down)) for at, v in FALLEN['path']], t)
    saddle = R.hung(row['barrel'], (0, 0, 0), seat)
    free = R.smooth(t, *FREE)
    m = R.about(R.turned(np.radians(now['turn'])), seat, seat + along)
    row['hips'] = saddle if free < 1e-6 else m if free > .999 else R.between(saddle, m, free, seat)
    for name in ('chest', 'head', 'l.thigh', 'r.thigh'):
        row.hang(name, now[name])
    for name in ('l.calf', 'r.calf'):
        row.hang(name, (now[name], 0, 0))
    chest, g = row['chest'], rig.J['grip']
    # His fist stays shut on the spear, which comes down flat on the ground under it.
    hand, lie = R.at(chest, g + now['r.hand']), R.smooth(t, .46, .62)
    hand[2] = hand[2] * (1 - lie) + LYING[1] * lie
    way = norm(now['way'])
    flat = R.turned(way * np.radians(now['roll'])) @ R.onto(rig.J['axis'], way)
    row['weapon'] = R.about(chest[:, :3] @ R.part_way(chest[:, :3].T @ flat, R.smooth(t, .14, .34)), g, hand)
    row.right(chest[:, :3] @ now['r.elbow'])
    row.left(R.at(chest, rig.J['l.grip'] + now['l.hand']), chest[:, :3] @ now['l.elbow'])


def tumble(rig, t):
    row, _ = topple(rig, t)
    slide(row, t)
    # The reins come to rest on the crest of the horse's neck.
    drop = R.smooth(t, .1, .3)
    hand, crest = R.at(row['l.fore'], rig.J['l.grip']), R.at(row['neck'], rig.J['l.grip'] + CREST)
    row['reins'] = R.about(row['neck'][:, :3], rig.J['l.grip'], hand * (1 - drop) + crest * drop)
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


PLAYS = {'horseman': (march, thrust, tumble), 'cataphract': (march, lunge, fall), 'rider': (march, couch, fall)}

UNITS = {'horseman': horseman, 'cataphract': cataphract, 'rider': knight}
BOXES = {'wood': (8, 1032, 64, 512), 'steel': (80, 1032, 48, 128), 'helm': (136, 1088, 256, 144)}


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
    if unit == 'horseman':
        for parts in levels:
            plain(parts)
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
