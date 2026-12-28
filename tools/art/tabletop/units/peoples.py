"""Rework four packs of the 3D map: Eagle Warrior, Gaesatae, Peltast and Warak'aq.

    python3 tools/art/tabletop/units/peoples.py [UNIT ...]     write assets/tabletop/unit-<unit>/, then their standing clips

It needs NumPy, Pillow and the repository's history: it reads each pack as it stood at SOURCE, so a second run gives the same
bytes. Every colour, shape and movement it adds is worked out here, after the units' own paintings. Units are map units: x
east, y south, z up. He faces y; his right arm is at negative x. Colours are the sheet's own."""
import hashlib, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/art/tabletop'))
import idle  # noqa: E402
from idle import about, at, onto, turned  # noqa: E402

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('o', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
WEAPON, SHIELD, HEAD = 19, 20, 6
FREE = np.array([1284, 516])  # The sheet's blank corner starts here, 248 by 504 texels of it.


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def mix(a, b, t):
    t = np.clip(t, 0, 1)[..., None]
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# --- Packs and their parts ---------------------------------------------------------------------------------------------


class Part:
    """Corners `v`, what they hang on `h` (four bones, four shares of 255), and triangles `t`."""

    def __init__(self, v, h, t):
        self.v, self.h, self.t = v.copy(), h.copy(), np.asarray(t, int).copy()

    def pick(self, which):
        used, t = np.unique(self.t[which], return_inverse=True)
        return Part(self.v[used], self.h[used], t.reshape(-1, 3))

    def bone(self):
        return self.h[np.arange(len(self.h)), self.h[:, 4:].argmax(1)]

    def share(self, bone):
        return (self.h[:, 4:] * (self.h[:, :4] == bone)).sum(1) / 255

    def split(self):
        """The joined parts. Corners at one place count as one."""
        spot = np.unique(self.v['p'].round(3), axis=0, return_inverse=True)[1].ravel()
        f, label = spot[self.t], np.arange(spot.max() + 1)
        while True:
            low = label.copy()
            np.minimum.at(low, f, label[f].min(1, keepdims=True).repeat(3, 1))
            low = low[low]
            if (low == label).all():
                break
            label = low
        of = label[f[:, 0]]
        return [self.pick(of == j) for j in np.unique(of)]

    def move(self, turn, shift=0, centre=0, share=1.):
        """Turn about a place, each corner by its own share."""
        p = self.v['p'].astype(float)
        to = (p - centre) @ np.asarray(turn).T + centre + shift
        s = np.broadcast_to(share, len(p))[:, None]
        self.v['p'] = p + (to - p) * s
        self.v['n'] = np.rint(127 * unit(self.v['n'] @ np.linalg.inv(turn) * s + self.v['n'] * (1 - s)))
        return self

    def smooth(self):
        """Normals anew from the triangles round each place."""
        p = self.v['p'].astype(float)
        spot = np.unique(p.round(3), axis=0, return_inverse=True)[1].ravel()
        a, b, c = (p[self.t[:, k]] for k in range(3))
        flat = np.cross(c - a, b - a)
        whole = np.zeros((spot.max() + 1, 3))
        for k in range(3):
            np.add.at(whole, spot[self.t[:, k]], flat)
        self.v['n'] = np.rint(127 * unit(whole[spot]))
        return self


def lining(parts, middle, deep):
    """Sink the inside face of a garment, and light it as the outside: it shows through small holes in the cloth as dark specks."""
    for part in parts:
        out = unit((part.v['p'] - [*middle, 0]) * [1, 1, 0])
        n = unit(part.v['n'])
        inside = step(-.05, -.35, (n * out).sum(1))
        part.v['p'] += (n * (deep * inside)[:, None]).astype('f4')
        part.v['n'] = np.where(inside[:, None] > .5, np.rint(127 * out), part.v['n'])
        part.v['o'] = np.where(inside > .5, 112, part.v['o'])


def join(parts):
    start = np.cumsum([0] + [len(p.v) for p in parts])
    return Part(np.concatenate([p.v for p in parts]), np.concatenate([p.h for p in parts]),
                np.concatenate([p.t + k for p, k in zip(parts, start)]))


class Pack:
    def __init__(self, name):
        self.name = name
        get = lambda f: subprocess.check_output(['git', 'show', f'{SOURCE}:assets/tabletop/unit-{name}/{f}'], cwd=ROOT)  # noqa: E731
        self.list = json.loads(get('manifest.json'))
        v, i, h = np.frombuffer(get('mesh.v'), CORNER), np.frombuffer(get('mesh.i'), '<u2'), np.frombuffer(get('skin.v'), 'u1')
        self.levels = []
        for row in self.list['models'][name]['levels']:
            (a, n), (b, m) = row['corners'], row['indices']
            self.levels.append(Part(v[a:a + n], h.reshape(-1, 8)[a:a + n], i[b:b + m].reshape(-1, 3)).split())
        self.poses = np.frombuffer(get('poses.f32'), '<f4').reshape(-1, self.list['bones'], 3, 4).astype(float)
        self.poses = self.poses[:max(c['first'] + c['count'] for n, c in self.list['clips'].items() if n != 'idle')]
        self.list['clips'].pop('idle', None)
        self.sheet = np.asarray(Image.open(io.BytesIO(get('paint.webp'))).convert('RGB')).astype(float)
        self.size = np.array(self.sheet.shape[1::-1])
        moving = np.concatenate([self.rows('march'), self.rows('strike')])
        self.J = idle.joints(moving)
        self.bare, self.touched = 0, []

    def rows(self, clip):
        c = self.list['clips'][clip]
        return self.poses[c['first']:][:c['count']]

    def near(self, level, bone, *middles, far=2.6):
        """The parts of a level that hang mostly on a bone and lie about these places. They stay in the level."""
        out = []
        for p in self.levels[level]:
            middle = (p.v['p'].min(0) + p.v['p'].max(0)) / 2
            if np.bincount(p.bone()).argmax() in np.atleast_1d(bone) and any(np.linalg.norm(middle - m) < far for m in middles):
                out.append(p)
        return out

    def drop(self, level, parts):
        self.levels[level] = [p for p in self.levels[level] if not any(p is q for q in parts)]

    # Paint.
    def texels(self, parts):
        """Every texel of these parts: its row and column, and its place and normal on the figure."""
        out = []
        for part in parts:
            uv, p, n = part.v['uv'] / 65535 * self.size - .5, part.v['p'].astype(float), part.v['n'] / 127.
            for t in part.t:
                q = uv[t]
                low, high = np.floor(q.min(0)).astype(int), np.ceil(q.max(0)).astype(int) + 1
                a, b = q[1] - q[0], q[2] - q[0]
                size = a[0] * b[1] - a[1] * b[0]
                if abs(size) < 1e-9:
                    continue
                y, x = np.mgrid[low[1]:high[1], low[0]:high[0]]
                dx, dy = x - q[0, 0], y - q[0, 1]
                u, v = (dx * b[1] - dy * b[0]) / size, (dy * a[0] - dx * a[1]) / size
                slack = .7 * np.array([np.linalg.norm(b), np.linalg.norm(a), np.linalg.norm(a - b)]) / abs(size)
                hit = (u > -slack[0]) & (v > -slack[1]) & (u + v < 1 + slack[2])
                w = np.stack([1 - u - v, u, v], -1)[hit]
                inside = (w > -1e-6).all(1)
                out.append(np.c_[y[hit], x[hit], inside, w @ p[t], w @ n[t]])
        out = np.concatenate(out)
        out = out[np.argsort(out[:, 2], kind='stable')]  # A texel of a triangle comes after another's margin, and wins.
        key = (out[:, 0] * self.size[0] + out[:, 1]).astype(int)
        last = len(key) - 1 - np.unique(key[::-1], return_index=True)[1]
        out = out[last]
        return out[:, 0].astype(int) % self.size[1], out[:, 1].astype(int) % self.size[0], out[:, 3:6], unit(out[:, 6:9])

    def paint(self, parts, colour):
        """`colour(places, normals, paint now)` gives the new paint. The margin round each patch follows it."""
        if not parts:
            return
        y, x, p, n = self.texels(parts)
        self.sheet[y, x] = colour(p, n, self.sheet[y, x])
        self.touched.append((y, x))

    def bleed(self):
        """Carry what was painted a few texels into the gaps, so that a smaller copy of the sheet takes no old colour in."""
        done, own = np.zeros(self.sheet.shape[:2], bool), np.zeros(self.sheet.shape[:2], bool)
        y, x, _, _ = self.texels([p for level in self.levels for p in level])
        own[y, x] = True
        for y, x in self.touched:
            done[y, x] = True
        for _ in range(4):
            total, count = np.zeros(self.sheet.shape), np.zeros(self.sheet.shape[:2])
            for dy, dx in ((0, 1), (1, 0), (0, -1), (-1, 0)):
                there = np.roll(done, (dy, dx), (0, 1))
                total += np.roll(self.sheet, (dy, dx), (0, 1)) * there[..., None]
                count += there
            new = (count > 0) & ~own & ~done
            self.sheet[new] = total[new] / count[new][:, None]
            done |= new

    def swatch(self, high, colour):
        """Paint a strip of the blank corner, 240 texels long. `colour(u, v)` is asked for both from 0 to 1. The strip's place."""
        y0 = FREE[1] + self.bare
        self.bare += high + 8
        if self.bare > 508:
            raise ValueError('no room left on the sheet')
        y, x = np.mgrid[-4:high + 4, -4:244]
        self.sheet[y + y0, x + FREE[0]] = colour(np.clip(x / 239, 0, 1), np.clip(y / (high - 1), 0, 1))
        return np.array([FREE[0] + .5, y0 + .5, 239, high - 1.])

    def write(self):
        self.bleed()
        folder = ROOT / f'assets/tabletop/unit-{self.name}'
        files, rows, every = {'mesh.v': b'', 'mesh.i': b'', 'skin.v': b''}, [], []
        for level in self.levels:
            whole = join(level)
            # One corner for all that are alike.
            raw = np.concatenate([whole.v.view('u1').reshape(len(whole.v), -1), whole.h], 1)
            _, first, to = np.unique(raw, axis=0, return_index=True, return_inverse=True)
            order = np.argsort(first)
            back = np.argsort(order)
            whole = Part(whole.v[first[order]], whole.h[first[order]], back[to.ravel()][whole.t])
            whole = whole.pick(slice(None))
            rows.append({'corners': [len(files['mesh.v']) // 24, len(whole.v)], 'indices': [len(files['mesh.i']) // 2, whole.t.size]})
            files['mesh.v'] += whole.v.tobytes()
            files['mesh.i'] += whole.t.astype('<u2').tobytes()
            files['skin.v'] += whole.h.astype('u1').tobytes()
            every.append(whole.v['p'].astype(float))
        every = np.concatenate(every)
        files['poses.f32'] = self.poses.astype('<f4').tobytes()
        paint = io.BytesIO()
        Image.fromarray(np.clip(self.sheet.round(), 0, 255).astype('u1')).save(paint, 'WEBP', method=6, quality=self.list['paint']['quality'])
        files['paint.webp'] = paint.getvalue()
        for name, data in files.items():
            (folder / name).write_bytes(data)
        self.list['models'][self.name] = {'levels': rows, 'high': round(float(every[:, 2].max()), 3),
                                          'radius': round(float(np.hypot(*every[:, :2].T).max()), 3)}
        self.list |= {'bones': self.poses.shape[1], 'poses': len(self.poses),
                      'sha256': {f: hashlib.sha256(d).hexdigest() for f, d in files.items()}}
        (folder / 'manifest.json').write_text(json.dumps(self.list, sort_keys=True) + '\n')
        print(self.name, [(len(p), r['indices'][1] // 3, r['corners'][1]) for p, r in zip(self.levels, rows)], sum(map(len, files.values())))


# --- New shapes -------------------------------------------------------------------------------------------------------


def grid(spots, uv, place, bone, gloss=0, closed=True):
    """A skin over rows of places, (rows, round, 3). `uv` gives the same grid's 0 to 1 places on a swatch."""
    r, c = spots.shape[:2]
    if closed:
        spots = np.concatenate([spots, spots[:, :1]], 1)
        c += 1
    v = np.zeros(r * c, CORNER)
    v['p'], v['o'] = spots.reshape(-1, 3), 122
    uv = np.broadcast_to(uv, (r, c, 2)).reshape(-1, 2)
    v['uv'] = np.rint((place[:2] + uv * place[2:]) / [1536, 1024] * 65535)
    v['extra'][:, 1] = gloss
    k = np.arange(r * c).reshape(r, c)
    a, b, d, e = k[:-1, :-1].ravel(), k[:-1, 1:].ravel(), k[1:, :-1].ravel(), k[1:, 1:].ravel()
    t = np.concatenate([np.c_[a, b, e], np.c_[a, e, d]])
    p = v['p'].astype(float)
    t = t[np.linalg.norm(np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]), axis=1) > 1e-6]
    h = np.zeros((r * c, 8), 'u1')
    h[:, 0], h[:, 4] = bone, 255
    part = Part(v, h, t).smooth()
    # Outward is away from the middle of each row.
    out = (part.v['n'] * (p - np.repeat(spots[:, :-1 if closed else None].mean(1), c, 0))).sum()
    if closed and out < 0:
        part.t = part.t[:, ::-1]
        part.smooth()
    return part


def frame(along, side=(0, 0, 1)):
    w = unit(along)
    u = unit(np.asarray(side, float) - w * (w @ np.asarray(side, float)))
    return u, np.cross(w, u), w


def rod(line, radii, sides, place, bone, gloss=0, side=(0, 0, 1), flat=1.):
    """A round bar through places, with a radius at each. `flat` squeezes it across `side`."""
    line = np.asarray(line, float)
    radii = np.broadcast_to(radii, len(line))
    ways = unit(np.gradient(line, axis=0))
    turn = np.arange(sides) / sides * 2 * np.pi
    spots = []
    for p, w, r in zip(line, ways, radii):
        u, v, _ = frame(w, side)
        spots.append(p + r * (np.cos(turn)[:, None] * u + np.sin(turn)[:, None] * v * flat))
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    uv = np.stack(np.broadcast_arrays((far / far[-1])[:, None], np.linspace(0, 1, sides + 1)), -1)
    return grid(np.array(spots), uv, place, bone, gloss)


def lathe(centre, along, rows, sides, place, bone, gloss=0):
    """A round thing about an axis: `rows` of (how far along, radius)."""
    u, v, w = frame(along)
    turn = np.arange(sides) / sides * 2 * np.pi
    ring = np.cos(turn)[:, None] * u + np.sin(turn)[:, None] * v
    spots = np.array([np.asarray(centre) + w * a + ring * r for a, r in rows])
    uv = np.stack(np.broadcast_arrays(np.linspace(0, 1, len(rows))[:, None], np.linspace(0, 1, sides + 1)), -1)
    return grid(spots, uv, place, bone, gloss)


def grain(seed, u, v, along=6, across=9):
    """Soft streaks along u, about 1."""
    rng = np.random.default_rng(seed)
    out = np.zeros(np.shape(u))
    for k in range(5):
        a, b, c = rng.uniform(.4, 1), rng.uniform(.5, 1) * across * (k + 1), rng.uniform(0, 6.28)
        out = out + a / (k + 1) * np.sin(2 * np.pi * b * v + c + np.sin(2 * np.pi * along / 6 * u + c * 2) * .8)
    return out / 2


# --- Eagle Warrior ----------------------------------------------------------------------------------------------------

BROWN, GOLD, CREAM = (92, 58, 36), (190, 134, 66), (238, 230, 210)
RED, LINEN = (176, 48, 34), (232, 220, 194)


def plumage(down, across, seed, tiers, hem=.6):
    """Colour of overlapping rows of feathers. `down` counts rows from the root and `across` feathers round the limb. Each row has
    its own three colours, root, middle and tip, so rows read as bands from far off."""
    row = np.floor(down).astype(int)
    u = down - row

    def lies(r):
        s = across + .5 * (r % 2)
        return s - np.floor(s) - .5, np.floor(s).astype(int)

    s, _ = lies(row - 1)
    above = u < hem * (1 - np.abs(2 * s) ** 1.7)  # The tip of the row above hangs over this one.
    r = np.where(above, row - 1, row)
    s, which = lies(r)
    t = (down - r) / (1 + hem)
    edge = hem * (1 - np.abs(2 * lies(row - 1)[0]) ** 1.7)
    tone = np.array(tiers, float)[np.clip(r, 0, len(tiers) - 1)]
    c = mix(tone[:, 0], tone[:, 1], step(.2, .5, t))
    c = mix(c, tone[:, 2], step(.6, .8, t))
    own = np.sin(which * 12.9898 + r * 78.233 + seed) * 43758.5453
    own = own - np.floor(own)
    shade = .9 + .16 * own
    shade = shade * np.where(above, 1, .62 + .38 * step(0, .3, u - edge))  # Under the row above it is dark.
    shade = shade * (1 - .3 * step(.36, .5, np.abs(s)))
    shade = shade * (1 + .1 * step(.09, .02, np.abs(s)) - .1 * step(.05, .14, np.abs(s)) * (np.sin(t * 40) > .3))
    return np.clip(c * shade[:, None], 0, 250)


def limb(p, a, b):
    """How far along a line, and the angle round it."""
    u, v, w = frame(b - a, (0, -1, 0))
    d = p - a
    return d @ w, np.arctan2(d @ v, d @ u) / (2 * np.pi)


def light(c):
    return c @ [.3, .6, .1]


def retone(colour, low=.6, high=1.3):
    """One colour, with only the light and dark of the paint that was there."""
    def tone(p, n, c):
        lum = light(c)
        return np.clip(np.asarray(colour, float) * np.clip(lum / np.median(lum), low, high)[:, None], 0, 250)
    return tone


def close_to(p, spots, far):
    """Which places have one of the spots in the same small box or the next."""
    key = lambda q: np.floor(q / far).astype(int) @ [1, 1000, 1000000]  # noqa: E731
    have = np.unique(key(spots))
    return np.any([np.isin(key(p + np.array(d) * far), have) for d in np.ndindex(3, 3, 3)], 0) if len(have) else np.zeros(len(p), bool)


def macuahuitl(foot, along, wide, wood, glass):
    """A flat wooden club with blades of black glass let into both edges."""
    thick = unit(np.cross(along, wide))
    ring = np.array([(1, 0), (.55, 1), (-.55, 1), (-1, 0), (-.55, -1), (.55, -1)])
    board = np.array([foot + along * d + ring[:, :1] * w * wide + ring[:, 1:] * t * thick
                      for d, w, t in ((-.2, .5, .5), (1, 1.2, .5), (12.3, 1.62, .5), (13.4, 1.2, .4), (13.4, .01, .01))])
    uv = np.stack(np.broadcast_arrays(np.array([0, .1, .9, .98, 1])[:, None], np.linspace(0, 1, 7)), -1)
    out = [grid(board, uv, wood, WEAPON)]
    for side in (-1, 1):
        for d in np.linspace(2.2, 11.4, 5):
            edge = foot + along * d + side * wide * (1 + .035 * d)
            tooth = [[edge + side * wide * w + along * x * l + thick * y * t for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                     for w, l, t in ((0, .82, .26), (1.05, .7, .06), (1.1, .01, .01))]
            out.append(grid(np.array(tooth), np.stack(np.meshgrid(np.linspace(0, 1, 5), [0, .9, 1]), -1), glass, WEAPON, 130))
    return out


def eagle_warrior():
    k = Pack('eagle-warrior')
    J = k.J
    dark, gold, pale = (BROWN, BROWN, GOLD), (BROWN, GOLD, GOLD), (GOLD, CREAM, CREAM)
    wood = k.swatch(40, lambda u, v: np.array([164, 104, 58]) * (1 + .12 * grain(3, u, v))[..., None])
    glass = k.swatch(24, lambda u, v: mix((30, 32, 38), (96, 104, 116), step(.55, 1, v)))
    ahead, aside, skull = unit([.69, .72, 0]), unit([.72, -.69, 0]), np.array([1, -.2, 37])
    tip = aside * np.sign((turned(aside) @ ahead)[2])  # A turn about this lifts what is ahead.
    for n in range(3):
        k.paint(k.near(n, (3, 4), (.5, -.7, 28.2)),
                lambda p, *_: plumage((34.3 - p[:, 2]) / 2.45, np.arctan2(p[:, 1] + .6, p[:, 0] - .7) / 2 / np.pi * 15,
                                      1, [dark, dark, pale, gold, pale, dark]))
        lining(k.near(n, (3, 4), (.5, -.7, 28.2)), (.7, -.5), .2)
        for s, x in (('l', 1), ('r', -1)):
            up, fore, hand = (J[f'{b}_{s}'] for b in ('upperarm', 'lowerarm', 'hand'))

            def arm(p, *_):
                d1, a1 = limb(p, up, fore)
                d2, a2 = limb(p, fore, hand)
                lower = np.linalg.norm(p - (fore + hand) / 2, axis=1) < np.linalg.norm(p - (fore + up) / 2, axis=1)
                d, a = np.where(lower, np.linalg.norm(fore - up) + d2, d1), np.where(lower, a2, a1)
                return plumage((d + 2.4) / 2.3, a * 9, 5, [dark, pale, gold, pale, gold, pale])

            def fringe(p, _, c):  # The long feathers that hang from the arm.
                d = np.min([np.linalg.norm(p - a - np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)[:, None] * (b - a), axis=1)
                            for a, b in ((up, fore), (fore, hand))], 0)
                tone = mix(mix(BROWN, GOLD, step(1.6, 2.6, d)), CREAM, step(2.8, 3.7, d))
                return np.clip(tone * (.8 + .2 * np.clip(light(c) / 105, .4, 1.4))[:, None], 0, 248)

            def leg(p, *_):
                d, a = limb(p, J[f'thigh_{s}'], J[f'calf_{s}'])
                return plumage((d + 4) / 2.5, a * 10, 9, [gold, pale, gold, pale, dark, dark])

            k.paint(k.near(n, (4, 7, 13, 14, 8), (7.7, -.3, 27.5) if x > 0 else (-7, -.8, 28.4), far=2), arm)
            k.paint(k.near(n, (7, 8, 13, 14), (5.9, -.4, 24.8) if x > 0 else (-3.8, 0, 25), far=1.5), fringe)
            k.paint(k.near(n, (10, 16), (3.9, .7, 17.4) if x > 0 else (-2.7, -.3, 17.3), far=1.4), leg)
            k.paint(k.near(n, (9, 15), (9.7, 4.8, 24.3) if x > 0 else (-10.8, 1, 29.4), far=1), retone((178, 116, 74), .7, 1.2))

        def hood(p, _, c):
            r, g, b = c.T
            bill = close_to(p, p[(r > 225) & (g > 160) & (b < 115) & (r - b > 120)], .07)
            q = p - skull
            front, side = q @ ahead, np.abs(q @ aside)
            bill |= (front > 2.35) & (q[:, 2] > .9)
            down = np.sqrt((front - 1.8) ** 2 + side ** 2 + (q[:, 2] - 2.6) ** 2)
            turn = np.arctan2(q @ aside, 1.8 - front) / 2 / np.pi
            out = plumage(down / 1.75, turn * 13, 3, [dark, (BROWN, BROWN, GOLD), gold, pale, gold, gold])
            eye = np.where(side > .8, np.hypot(front - .95, q[:, 2] - 1.35), 9)
            out = mix(out, (58, 36, 24), step(.9, .78, eye))
            out = mix(out, (226, 178, 84), step(.64, .54, eye))
            out = mix(out, (18, 14, 12), step(.36, .28, eye))
            yellow = np.array([232, 168, 62]) * (.86 + .16 * step(-1, 3, q[:, 2]))[:, None]
            yellow = mix(yellow, (120, 78, 34), step(4.6, 5.4, front) * .6)
            return np.where(bill[:, None], yellow, out)
        cap, face = k.near(n, HEAD, (1.1, 0, 35.7), far=.75), k.near(n, HEAD, (1.2, 0, 36.6), far=.5)
        k.paint(cap, hood)
        k.paint(face, lambda p, _, c: np.clip(c * 1.28 + 8, 0, 244))
        for part in cap:  # The upper bill opens, and is shorter, so that the face shows from above.
            q = part.v['p'] - skull
            open_ = step(1.3, 2.6, q @ ahead) * step(.2, 1.2, q[:, 2])
            part.move(turned(tip * np.radians(22)) * .86, 0, skull + ahead * 1.4 + [0, 0, 2.4], open_)
        for level in [k.levels[n]]:  # The whole head a little larger, chin up.
            for part in level:
                if (part.bone() == HEAD).any():
                    part.move(turned(tip * np.radians(9)) * 1.12, 0, J['Head'], part.share(HEAD))

        def sash(p, _, c):
            red = step(38, 62, c[:, 0] - c[:, 1])
            return np.clip(mix(LINEN, RED, red) * np.clip(light(c) / 150, .72, 1.08)[:, None], 0, 246)
        k.paint(k.near(n, 2, (.7, .3, 23.5), far=.9) + k.near(n, 1, (1.4, 5.1, 19.3), far=1), sash)
        middle = np.array([9.64, 6.34, 24.52])

        def shield(p, _, c):
            q = p - middle
            r = np.linalg.norm(q, axis=1)
            turn = np.arctan2(q[:, 2], q[:, 0]) / 2 / np.pi * 34
            rim = np.array(RED) * (.84 + .3 * np.abs(np.sin(np.pi * turn)))[:, None]
            return mix(np.clip(c * 1.16 + 6, 0, 244), rim, step(5.2, 5.4, r))

        def tassels(p, _, c):
            r = np.linalg.norm(p - middle, axis=1)
            tone = mix(mix(BROWN, GOLD, step(6.2, 7.2, r)), CREAM, step(8.4, 9.2, r))
            return np.clip(tone * (.72 + .28 * np.clip(light(c) / 125, .3, 1.3))[:, None], 0, 248)
        k.paint(k.near(n, SHIELD, (9.6, 6.3, 24.5), far=1), shield)
        k.paint(k.near(n, SHIELD, (9.6, 6.8, 18.2), far=1), tassels)
        k.drop(n, k.near(n, WEAPON, (-17.8, .4, 36.6), far=1))
        k.levels[n] += macuahuitl(np.array([-12.4, 1.55, 31.24]), unit([-.708, -.125, .695]), unit([.604, -.617, .504]), wood, glass)
    k.write()


# --- Movement ---------------------------------------------------------------------------------------------------------


def swell(i, start, full, last, end):
    """0 before `start` and after `end`, 1 from `full` to `last`."""
    return float(step(start, full, np.float64(i)) * (1 - step(last, end, np.float64(i))))


def steer(k, much, lift, shift):
    """Lift the tip of the weapon in the right hand by `lift` degrees and move the hand, in each row of the strike as far as
    `much(row)` says. The elbow keeps its side."""
    rows, J = k.rows('strike'), k.J
    shoulder, elbow, wrist = J['upperarm_r'], J['lowerarm_r'], J['hand_r']
    one, two = np.linalg.norm(elbow - shoulder), np.linalg.norm(wrist - elbow)
    for i, row in enumerate(rows):
        s = much(i)
        if not s:
            continue
        old = row.copy()
        root, was, goal = at(old[4], shoulder), at(old[14], elbow), at(old[15], wrist)
        turn = turned(np.radians(lift * s) * np.array([1., 0, 0]))
        to = goal + np.array(shift) * s
        pull = to - root
        to = root + pull * min(1, .995 * (one + two) / np.linalg.norm(pull))
        for b in (15, WEAPON):
            row[b] = np.c_[turn @ old[b][:, :3], turn @ (old[b][:, 3] - goal) + to]
        far, along = np.linalg.norm(to - root), unit(to - root)
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        side = unit(was - root - along * (along @ (was - root)))
        now = root + along * x + side * np.sqrt(max(one ** 2 - x ** 2, 0))
        row[13] = about(onto(was - root, now - root) @ old[13][:, :3], shoulder, root)
        row[14] = about(onto(goal - was, to - now) @ old[14][:, :3], elbow, now)


def loose(k, bone, middle, way, go, speed, back, reach=0):
    """A thing leaves the hand after row `go` along `way`, is out of sight, and grows in the hand again from row `back`."""
    rows = k.rows('strike')
    if not np.allclose(rows[:go + 1, bone], rows[:go + 1, WEAPON]):
        raise ValueError(f'{k.name}: it leaves before it is let go')
    start = rows[go, bone].copy()
    for i in range(go + 1, back + 4):
        if i <= go + 6:
            rows[i, bone] = np.c_[start[:, :3], start[:, 3] + unit(way) * speed * (i - go)]
        elif i == go + 7:  # It vanishes ahead of its tip, `reach` past `middle`. Rows blend, so no part may turn back in sight.
            rows[i, bone] = np.c_[np.zeros((3, 3)), at(rows[i - 1, bone], middle) + unit(way) * max(speed, reach)]
        else:
            size = np.clip((i - back) / 4, 0, 1)
            m = rows[i, WEAPON].copy() if bone != WEAPON else k.kept[i]
            rows[i, bone] = np.c_[m[:, :3] * size, at(m, middle) - m[:, :3] @ middle * size]


# --- Gaesatae ---------------------------------------------------------------------------------------------------------

SKIN, WOAD = (198, 142, 104), (52, 84, 118)


def spear(butt, tip, head, thick, wide, wood, iron, side, sides=6, gloss=110):
    """A thin shaft and a leaf-shaped head, `head` long."""
    way = unit(np.subtract(tip, butt))
    neck = tip - way * head
    leaf = np.array([(0, 1.5 * thick), (.22, 1.3 * thick), (.3, .62 * wide), (.5, wide), (.78, .6 * wide), (1, .02)])
    socket = rod([neck + way * head * a for a in (-.02, .24)], [1.45 * thick, 1.15 * thick], sides, iron, WEAPON, gloss)
    blade = rod([neck + way * head * a for a, _ in leaf[1:]], [.25 * wide, *leaf[2:, 1]], 4, iron, WEAPON, gloss, side, .28)
    return [rod([butt, butt + (neck - butt) / 2, neck], thick, sides, wood, WEAPON), socket, blade]


def spiral(x, y, size, pitch, turn=0.):
    r, a = np.hypot(x, y), np.arctan2(y, x) / 2 / np.pi
    off = np.abs((r / pitch - a + turn) % 1 - .5) * pitch
    return step(.24, .13, off) * step(size, size - .12, r)


def locks(centre, ahead, size, rows, sides, place):
    """Limed hair: stiff tufts combed back from the brow, each ending in a point that stands off behind."""
    aside, up = unit(np.cross(ahead, [0, 0, 1])), np.array([0, 0, 1.])
    out = []
    for layer, (first, last, count, thick) in enumerate(((62, 122, 7, .8), (92, 150, 8, .95), (118, 172, 7, .95))):
        for j in range(count):
            wild = np.sin(j * 7.3 + layer * 2.9)
            turn = np.radians((j - (count - 1) / 2) * 200 / count + 7 * wild)
            over = np.cos(turn) * up + np.sin(turn) * aside
            line = []
            for t in np.linspace(0, 1, rows):
                a = np.radians(first + (last - first) * t + 5 * wild)
                r = size * (.93 + .1 * t + (.36 + .16 * wild) * t ** 2)
                line.append(centre + r * (np.cos(a) * ahead + np.sin(a) * over) - up * .7 * t ** 2)
            radii = thick * np.interp(np.linspace(0, 1, rows), [0, .3, .65, 1], [.3, .8, .62, .04])
            out.append(rod(line, radii, sides, place, HEAD, 0, line[1] - centre, .9))
    return out


def gaesatae():
    k = Pack('gaesatae')
    J = k.J
    wood = k.swatch(28, lambda u, v: np.array([122, 78, 46]) * (1 + .16 * grain(4, u, v))[..., None])
    iron = k.swatch(28, lambda u, v: np.array([118, 120, 126]) * (1 + .1 * grain(5, u, v, 3, 4))[..., None])
    hair = k.swatch(56, lambda u, v: mix((104, 70, 40), (214, 176, 112), step(.05, .6, u)) * (1 + .3 * grain(6, u, v, 2, 7))[..., None])
    gold = k.swatch(40, lambda u, v: mix((128, 82, 22), (238, 184, 74), .5 + .5 * np.sin(2 * np.pi * (u * 22 + v * 2))))
    ball = k.swatch(16, lambda u, v: mix((190, 134, 44), (242, 192, 84), v))
    chest = unit(np.cross([0, 0, 1.], J['upperarm_l'] - J['upperarm_r']) * [1, 1, 0])
    left = unit((J['upperarm_l'] - J['upperarm_r']) * [1, 1, 0])
    chest = chest * np.sign(chest[1])
    middle = (J['upperarm_l'] + J['upperarm_r']) / 2

    def skin(p, n, c):
        blue = c[:, 2] > c[:, 0] - 26
        lum = light(c)
        lum[blue] = np.median(lum)
        out = np.array(SKIN) * np.clip(lum / np.median(lum), .66, 1.2)[:, None]
        x, z, face = (p - middle) @ left, p[:, 2], n @ chest
        near = np.min([np.linalg.norm(p - J[f'{b}_{s}'], axis=1) for b in ('lowerarm', 'hand') for s in 'lr'], 0)
        trunk = (np.abs(x) < 4.4) & (near > 2.6)
        front, back = trunk & (face > .1), trunk & (face < -.1)
        ink = np.zeros(len(p))
        for cx, cz, size, turn, on in ((-2.15, 28.9, 1.85, 0, front), (2.1, 28.9, 1.85, .5, front), (-1.5, 25.4, 1.35, .2, front),
                                       (1.5, 25.4, 1.35, .7, front), (0, 28.6, 2.9, .1, back)):
            ink = np.maximum(ink, spiral((x - cx) * (1 if cx <= 0 else -1), z - cz, size, .92, turn) * on)
        for s in 'lr':
            for a, b, spots in (('upperarm', 'lowerarm', (.45, .7)), ('lowerarm', 'hand', (.35, .6))):
                a, b = J[f'{a}_{s}'], J[f'{b}_{s}']
                d, turn = limb(p, a, b)
                far = np.linalg.norm(p - a - d[:, None] * unit(b - a), axis=1)
                d = d / np.linalg.norm(b - a) + .07 * np.sin(turn * 2 * np.pi * 3)
                for spot in spots:
                    ink = np.maximum(ink, step(.075, .05, np.abs(d - spot)) * (far < 2) * ~trunk)
        return mix(out, WOAD, ink * .88)

    grip = np.array([9.8, 5.4, 22.3])
    for n in range(3):
        k.paint([p for p in k.levels[n] if p.v['p'][:, 2].min() > 21 and np.bincount(p.bone()).argmax() in (4, 7, 8, 9, 14, 15)
                 and not np.linalg.norm((p.v['p'].min(0) + p.v['p'].max(0)) / 2 - [.55, .95, 30.8]) < 1.2], skin)
        k.drop(n, k.near(n, WEAPON, (-4.4, -2.2, 38.2), (10.7, -1.8, 43.7)) + k.near(n, 4, (.55, .95, 30.8), far=1.2))
        butt, tip = np.array([-16.2, -2.7, 33.6]), np.array([15.4, -1.6, 45.7])
        k.levels[n] += spear(butt, tip, 7, .42, 1.15, wood, iron, (0, 0, 1), 6 - n)
        # The torc: a twisted ring, open at the throat, with a ball on each end.
        turn = np.radians(np.linspace(17, 343, (17, 11, 9)[n]))
        ring = np.array([.55, 1, 30.75]) + 3.35 * np.sin(turn)[:, None] * left + 3.3 * np.cos(turn)[:, None] * (chest - [0, 0, .42])
        k.levels[n].append(rod(ring, .56, (6, 5, 4)[n], gold, 4, 150))
        for end in (ring[0], ring[-1]):
            k.levels[n].append(lathe(end, left, [(-.8, .02), (-.5, .6), (0, .8), (.5, .6), (.8, .02)][::1 if n < 2 else 2], (8, 6, 5)[n], ball, 4, 170))

        def board(p, _, c):
            q = p - [9.7, 6.5, 22.35]
            tall, broad = unit([-.02, -.2, .98]), unit([.93, -.36, -.05])
            a, b = np.abs(q @ tall), np.abs(q @ broad)
            m, r = a / 11.6 + b / 5.6, np.hypot(a / 13.2, b / 6.55)
            tones = np.array([(160, 66, 42), (58, 74, 96), (218, 192, 144), (160, 66, 42), (218, 192, 144), (58, 74, 96), (160, 66, 42)])
            out = tones[np.searchsorted([.3, .42, .53, .73, .87, 1.02], m)] * (1 + .1 * grain(8, a / 13, b / 6.5, 2, 6))[:, None]
            stud = np.abs(np.sin(np.arctan2(a / 13.2, b / 6.55) * 8)) > .93
            return mix(out, np.where(stud[:, None], (142, 138, 132), (100, 96, 92)), step(.9, .92, r))
        k.paint(k.near(n, SHIELD, (9.7, 6.5, 22.35), far=.5), board)
        for part in k.near(n, SHIELD, (9.7, 6.5, 22.3), far=2.5):
            part.move(np.eye(3) * .9, 0, grip)
        cap = k.near(n, HEAD, (.45, -.5, 36.2), far=.9)
        k.paint(cap, lambda p, _, c: np.array([140, 100, 58]) * np.clip(light(c) / 88, .6, 1.25)[:, None])
        for part in cap:
            part.move(np.eye(3) * .93, 0, [.6, -.2, 35.6])
        k.levels[n] += locks(np.array([.55, -.3, 36.3]), unit([.5, .87, .05]), 3.05, (5, 3, 3)[n], (4, 3, 3)[n], hair)
        k.paint(k.near(n, HEAD, (2.5, 1.8, 34.2), far=.6), retone((184, 142, 88), .7, 1.3))
        k.paint(k.near(n, (17, 11, 16, 10), (-3.6, -1.7, 12.9), (4.5, 1.5, 12.9), far=1.5), lambda p, _, c: np.clip(c * 1.35 + 4, 0, 250))
        k.paint(k.near(n, 1, (.7, -.3, 22.9), far=.8), lambda p, _, c: np.clip(mix(c * .8, c * 1.5 + [20, 12, 0], step(60, 100, light(c))), 0, 250))
    steer(k, lambda i: swell(i, 17, 24, 34, 47), 17, (.6, 1.2, .3))
    k.write()


# --- Peltast ----------------------------------------------------------------------------------------------------------


def peltast():
    k = Pack('peltast')
    wood = k.swatch(28, lambda u, v: np.array([140, 78, 46]) * (1 + .16 * grain(4, u, v))[..., None])
    iron = k.swatch(28, lambda u, v: np.array([196, 196, 194]) * (1 + .06 * grain(5, u, v, 3, 4))[..., None])
    butt, tip = np.array([-21.3, -2.35, 30.1]), np.array([9.9, -2.35, 44.8])
    way = unit(tip - butt)

    def folds(p):
        """Where on a fold of the cloak a place lies, from -1 to 1, and how far down it."""
        a, d = np.arctan2(-p[:, 1] - 1, p[:, 0] - .8), np.clip((30.5 - p[:, 2]) / 21, 0, 1)
        return np.sin(a * 9 + 1.1 * np.sin(a * 2.3 + .6) + 1.4 * d) * .75 + .25 * np.sin(a * 17 + 2), d

    def cloth(p, n, c):
        f, d = folds(p)
        tone = mix((30, 38, 74), (78, 92, 148), .5 + .5 * f * (.4 + .6 * d))
        hem = step(.055, .04, np.abs(d - .925))
        return mix(tone * np.clip(.86 + .14 * light(c) / max(np.median(light(c)), 1), .8, 1.12)[:, None], (196, 178, 132), hem * .8)

    for n in range(3):
        cloak = k.near(n, 1, (1.2, -4.8, 20.1), far=1.2)
        k.paint(cloak, cloth)
        k.paint(k.near(n, 4, (1.7, 0, 29.7), far=.7), lambda p, _, c: mix((28, 36, 70), (82, 96, 152), step(18, 105, light(c))))
        for part in cloak:
            p = part.v['p'].astype(float)
            f, d = folds(p)
            out = unit((p - [.8, -1, 0]) * [1, 1, 0])
            wave = np.sin(np.arctan2(-p[:, 1] - 1, p[:, 0] - .8) * 2.2 + .4)
            part.v['p'] = p + out * (f * d * 1.05)[:, None] + np.c_[-3.2 * d ** 2, -.8 * d ** 2, d ** 2 * (1 + 1.6 * wave)]
            part.smooth()
        k.paint(k.near(n, 1, (.7, -.1, 18.3), (1.5, -.2, 17.9), (.7, 0, 26.5), far=1), retone((168, 40, 36), .62, 1.35))
        lining(k.near(n, 1, (.7, -.1, 18.3), (.7, 0, 26.5), far=1), (.8, -.3), .2)
        k.drop(n, k.near(n, WEAPON, (-7.5, -2.4, 36.7), (7.9, -2.4, 43.7), far=1.5))
        k.levels[n] += spear(butt, tip, 4.6, .36, .72, wood, iron, (0, 0, 1), 6 - n)
        for part in k.levels[n]:  # The two spare javelins, thinner about their own middles.
            if (part.bone() == SHIELD).all() and len(part.t) == 8:
                p = part.v['p'].astype(float)
                axis = unit(np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0])
                line = p.min(0) / 2 + p.max(0) / 2
                part.v['p'] = p - (p - line - ((p - line) @ axis)[:, None] * axis) * .36
    # The far copy takes the tunic of the middle one: its own let the legs show through.
    k.drop(2, k.near(2, 1, (1.5, -.2, 17.9), (1, .3, 24.7), far=1.8))
    k.levels[2] += k.near(1, 1, (.7, -.1, 18.3), (.6, 0, 26.5), far=1)
    steer(k, lambda i: swell(i, 14, 21, 24, 34), 19, (.4, .8, 1.2))
    k.kept = k.rows('strike')[:, WEAPON].copy()
    go = 23
    loose(k, WEAPON, k.J['hand_r'] + [0, 0, 1.4], k.kept[go][:, :3] @ way, go, 13, 50, 26)
    k.write()


# --- Warak'aq ---------------------------------------------------------------------------------------------------------


def warakaq():
    k = Pack('warakaq')
    stone_bone = 21
    k.poses = np.concatenate([k.poses, k.poses[:, WEAPON:WEAPON + 1]], 1)
    cord = k.swatch(24, lambda u, v: mix((158, 124, 80), (232, 210, 166), .5 + .5 * np.sin(2 * np.pi * (u * 13 + v * 2))))
    hide = k.swatch(24, lambda u, v: np.array([128, 72, 40]) * (1 + .15 * grain(7, u, v))[..., None])
    rock = k.swatch(40, lambda u, v: np.array([178, 178, 176]) * (1 + .13 * grain(9, u, v, 4, 5) * np.sin(3 + 9 * u))[..., None])
    hand, far = np.array([-9.6, 1, 32.2]), np.array([-22.3, -1.05, 40.4])
    way = unit(far - hand)
    across = unit(np.cross(way, [0, 1, 0]))
    for n in range(3):
        k.drop(n, k.near(n, WEAPON, (-21.8, -1.05, 40), (-15.8, .5, 35.8), (-15, -.5, 36.8), far=.9))
        for s in (-1, 1):
            line = [hand + across * s * .15, hand + way * 5 + across * s * .95, hand + way * 11 + across * s * 1.5, far + across * s * 1.55 + way * .1]
            k.levels[n].append(rod(line[::1 if n < 2 else 3], .4, (5, 4, 3)[n], cord, WEAPON))
        bend = np.radians(np.linspace(-100, 100, (9, 7, 5)[n]))
        strap = far + 1.86 * (np.cos(bend)[:, None] * way + np.sin(bend)[:, None] * across)
        k.levels[n].append(rod(strap, .72, 4, hide, WEAPON, 0, np.cross(way, across), .3))
        k.levels[n].append(lathe(far, way, [(-1.75, .02), (-1.3, 1.15), (-.1, 1.75), (.95, 1.4), (1.5, .02)], (8, 6, 5)[n], rock, stone_bone, 40))
        k.paint(k.near(n, HEAD, (.8, .25, 35.3), far=.6), lambda p, _, c: np.clip(c * 1.3 + 6, 0, 244))
    steer(k, lambda i: swell(i, 19, 25, 30, 44), 24, (-.6, 1.5, 5.2))
    k.rows('strike')[:, stone_bone] = k.rows('strike')[:, WEAPON]
    go = 23
    loose(k, stone_bone, far, (0, 1, .1), go, 14, 50)
    k.write()


BUILD = {'eagle-warrior': eagle_warrior, 'gaesatae': gaesatae, 'peltast': peltast, 'warakaq': warakaq}

if __name__ == '__main__':
    for name in sys.argv[1:] or BUILD:
        BUILD[name]()
        subprocess.run([sys.executable, str(ROOT / 'tools/art/tabletop/idle.py'), name], check=True)
