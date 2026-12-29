"""Rework four packs of the 3D map: Eagle Warrior, Gaesatae, Peltast and Warak'aq.

    python3 tools/art/tabletop/units/peoples.py [UNIT ...]     write assets/tabletop/unit-<unit>/, then their standing clips

It needs NumPy, Pillow and the repository's history: it reads each pack as it stood at SOURCE, so a second run gives the same
bytes. Bodies, legs, faces and most clothes are the old ones. Arms and hands (figures.py), weapons and what is named below are
made here, after the units' own paintings, and so are the strikes, from key poses. Units are map units: x to his left, y ahead, z up. Colours are the sheet's own."""
import hashlib, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/art/tabletop'))
import idle  # noqa: E402
from idle import BONES, about, at, onto, turned  # noqa: E402
import figures as fig  # noqa: E402
from figures import B, Rig, aim, aimed, euler, part_way, step, track, unit, vector  # noqa: E402

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('o', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
WEAPON, SHIELD, HEAD = 19, 20, 6
FREE = np.array([1284, 516])  # The sheet's blank corner starts here, 248 by 504 texels of it.


def mix(a, b, t):
    t = np.clip(t, 0, 1)[..., None]
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t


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


def relined(part, middle, deep):
    """A new inside for thin cloth: its outside again, turned about and `deep` under it, and at one with it along the edges, so
    that neither side can come through the other."""
    p = part.v['p'].astype(float)
    q = p[part.t]
    face = -unit(np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]))
    part.t = part.t[(face * unit((q.mean(1) - [*middle, 0]) * [1, 1, 0])).sum(1) > 0]
    keep = part.pick(np.ones(len(part.t), bool)).smooth()
    spot = np.unique(keep.v['p'].round(3), axis=0, return_inverse=True)[1].ravel()
    f = spot[keep.t]
    pairs, many = np.unique(np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), 1), axis=0, return_counts=True)
    edge = np.isin(spot, pairs[many == 1])
    inside = Part(keep.v, keep.h, keep.t[:, ::-1])
    n = unit(keep.v['n'].astype(float))
    inside.v['p'] -= (n * np.where(edge, 0, deep)[:, None]).astype('f4')
    inside.v['n'] = np.rint(-127 * n)
    both = join([keep, inside])
    part.v, part.h, part.t = both.v, both.h, both.t


def evened(part, where, times=4):
    """Take the teeth out of a cloth's edge. `where(places)` says how much, from 0 to 1.
    Every second step goes back out, so that the cloth doesn't shrink."""
    p = part.v['p'].astype(float)
    spot = np.unique(p.round(3), axis=0, return_inverse=True)[1].ravel()
    f = spot[part.t]
    edges = np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), 1)
    pairs = np.unique(edges, axis=0)
    place = np.zeros((spot.max() + 1, 3))
    place[spot] = p
    for k in range(2 * times):
        total, seen = np.zeros_like(place), np.zeros(len(place))
        for a, b in (pairs.T, pairs.T[::-1]):
            np.add.at(total, a, place[b])
            np.add.at(seen, a, 1)
        on = seen > 0
        place[on] += ((-.53 if k % 2 else .5) * where(place[on]) * (total[on].T / seen[on] - place[on].T)).T
    part.v['p'] = place[spot]
    return part.smooth()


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
        # What no part shows any more is one colour, which takes no room in the file. The stone's own paint stays.
        own[768:, 1024:1280] = True
        for _ in range(6):
            own |= np.logical_or.reduce([np.roll(own, q, (0, 1)) for q in ((0, 1), (1, 0), (0, -1), (-1, 0))])
        self.sheet[~own] = (110, 88, 64)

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
    if not len(t):
        raise ValueError(f'a part on bone {bone} has no surface')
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
    w, side = unit(along), np.asarray(side, float)
    if np.linalg.norm(np.cross(w, side)) < 1e-3:  # Along its own side: any other way will do.
        side = np.roll(side, 1)
    u = unit(side - w * (w @ side))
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


# --- What the four have in common --------------------------------------------------------------------------------------

LEGS, ANKLE = 2.6, 5.7  # How much longer their legs are than in the old packs, and from what height up.
UP = np.array([0, 0, 1.])
ROWS, HIT = 68, 23.45  # Rows of a strike, and the one in which it lands: 0.35 of the way.


def light(c):
    return c @ [.3, .6, .1]


def retone(colour, low=.6, high=1.3):
    """One colour, with only the light and dark of the paint that was there."""
    def tone(p, n, c):
        lum = light(c)
        return np.clip(np.asarray(colour, float) * np.clip(lum / np.median(lum), low, high)[:, None], 0, 250)
    return tone


def along(p, a, b):
    """How far along a line, and the angle round it."""
    u, v, w = frame(b - a, (0, -1, 0))
    d = p - a
    return d @ w, np.arctan2(d @ v, d @ u) / (2 * np.pi)


class Man(Pack):
    """A pack that gets longer legs, new arms and new clips."""

    def grow(self):
        """Longer legs, for the shape and for the old march and fall. Everything after this is in the new measures."""
        old, hip = dict(self.J), self.J['thigh_l'][2]
        longer = lambda p: p + np.multiply.outer(np.clip((p[..., 2] - ANKLE) / (hip - ANKLE), 0, 1) * LEGS, UP)  # noqa: E731
        for level in self.levels:
            for part in level:
                body = part.bone() > 0
                part.v['p'][body] = longer(part.v['p'][body].astype(float))
        self.J = {n: longer(p) for n, p in old.items()}
        self.old = old

    def rigged(self, grips, bones=21):
        """The skeleton, once the arms are where they rest. `grips` are the places in both hands where they hold their things."""
        self.rig = Rig(self.J, bones, grips)
        self.rig.toe = {}
        whole = join(self.levels[0])
        for s in 'lr':
            foot = whole.v['p'][(whole.bone() == B[f'foot_{s}']) & (whole.v['p'][:, 2] < 4.5)].astype(float)
            self.rig.toe[s] = unit((foot.mean(0) - self.J[f'foot_{s}']) * [1, 1, 0])
        self.clips = {}
        return self.rig

    def body(self, clip, i):
        """Trunk, head and legs of a row of the old march or fall, on the longer legs."""
        src, J, old = self.rows(clip)[i], self.J, self.old
        m = self.rig.rest.copy()
        lift = self.lifts(clip)[i]
        for b in range(1, 7):
            m[b] = np.c_[src[b][:, :3], src[b][:, 3] - src[b][:, 2] * LEGS + lift]
        for s in 'lr':
            hip, knee, ankle = (at(src[B[f'{n}_{s}']], old[f'{n}_{s}']) for n in ('thigh', 'calf', 'foot'))
            flat = 1 - max(src[1][2, 2], 0)
            way = unit(ankle - hip)
            side = knee - hip - way * (way @ (knee - hip))
            self.rig.limb(m, ('thigh', 'calf', 'foot'), s, 1, ankle + way * LEGS * flat, src[B[f'foot_{s}']][:, :3], side)
        return m

    def lifts(self, clip):
        """How far the hips ride above their old place in each row: as far as the longer legs reach."""
        if clip not in (had := self.__dict__.setdefault('_lifts', {})):
            J, old, rows, out = self.J, self.old, self.rows(clip), []
            loop = self.list['clips'][clip].get('loop')
            for row in rows:
                upright, most = max(row[1][2, 2], 0), LEGS
                for s in 'lr':
                    reach = sum(np.linalg.norm(J[f'{b}_{s}'] - J[f'{a}_{s}']) for a, b in (('thigh', 'calf'), ('calf', 'foot')))
                    d = at(row[1], old[f'thigh_{s}']) - at(row[B[f'foot_{s}']], old[f'foot_{s}'])
                    if upright > .9:
                        most = min(most, np.sqrt((reach * .997) ** 2 - d[0] ** 2 - d[1] ** 2) - d[2])
                out.append(most * upright)
            n = len(out)
            at_ = lambda j: j % n if loop else min(max(j, 0), n - 1)  # noqa: E731
            low = [min(out[at_(i + j)] for j in range(-3, 4)) for i in range(n)]
            had[clip] = [np.mean([low[at_(i + j)] for j in range(-3, 4)]) * UP for i in range(n)]
        return had[clip]

    def cloaked(self, rows, bone, pivot, low, loop=False, lag=5., fly=1.1, down=False):
        """A bone for the loose part of a cloak. It hangs from `pivot` on the chest past `low` on the hips, comes round after the body
        and trails when he moves ahead."""
        n = len(rows)
        rows = np.concatenate([rows, np.tile(np.eye(3, 4), (n, bone + 1 - rows.shape[1], 1, 1))], 1)
        spot = np.array([at(m[4], pivot) for m in rows])
        line = np.array([at(m[1], low) for m in rows]) - spot
        yaw = np.array([aimed(.5 * m[4][:, 1] + .5 * m[1][:, 1])[0] for m in rows])
        late, pace, now, slow = yaw.copy(), np.zeros(n), yaw[0], 0.
        for i in range(2 * n if loop else n):
            j = i % n
            now += (yaw[j] - now) / lag
            slow += ((spot[j] - spot[j - 1])[1] * (i > 0) - slow) / 3
            late[j], pace[j] = now, slow
        for i, m in enumerate(rows):
            if down:
                flat = np.eye(3, 4)  # It lies flat under him.
                flat[1, 1], flat[1, 3] = 1 - .85 * step(12, 27, i), -3.2 * .85 * step(12, 27, i)
                m[bone] = np.c_[m[1, :, :3] @ flat[:, :3], m[1, :, :3] @ flat[:, 3] + m[1, :, 3]]
                continue
            home = 1. if loop else 1 - float(step(n - 14, n - 1, i))
            turn = euler(yaw[i] + (late[i] - yaw[i]) * home, -np.clip(pace[i] * 16 * fly, -4, 24) * home)
            m[bone] = about(onto(unit(low - pivot), unit(line[i])) @ turn if not loop else turn @ onto(unit(low - pivot), unit(line[i])), pivot, spot[i])
        return rows

    def finish(self):
        """Clips in the order the packs have always had: march, strike, fall. Row zero is how he stands."""
        rows, first = [np.tile(np.eye(3, 4), (len(self.clips['march'][0]), 1, 1))], 1
        for name in ('march', 'strike', 'fall'):
            clip = np.array(self.clips[name])
            self.list['clips'][name] |= {'first': first, 'count': len(clip)}
            rows += list(clip)
            first += len(clip)
        self.list['clips']['strike'] |= {'hit': .35, 'seconds': 1.}
        self.poses = np.array(rows)
        for what, (value, where) in sorted(self.rig.worst.items()):
            if value > (.05 if 'by' in what else 70):
                print(f'  {self.name}: {what} {value:.2f} in row {where}')

    def tone(self, parts):
        """The middle colour of the paint on some parts, and its dark one."""
        y, x, _, _ = self.texels(parts)
        c = self.sheet[y, x]
        lum = light(c)
        return np.median(c, 0), c[lum < np.quantile(lum, .2)].mean(0)

    def sheeted(self, rows, colour, bone, high=56, place=None, gloss=0):
        """A closed skin over rows of places, with a strip of paint of its own on which `colour` is laid by place."""
        n, sides = rows.shape[:2]
        round_ = np.concatenate([rows, rows[:, :1]], 1)
        middle = rows.mean(1)

        def paint(u, v):
            i, j = v * (n - 1), u * sides
            i0, j0 = np.minimum(i.astype(int), n - 2), np.minimum(j.astype(int), sides - 1)
            i, j = (i - i0)[..., None], (j - j0)[..., None]
            spot = ((1 - i) * ((1 - j) * round_[i0, j0] + j * round_[i0, j0 + 1]) + i * ((1 - j) * round_[i0 + 1, j0] + j * round_[i0 + 1, j0 + 1]))
            flat, core = spot.reshape(-1, 3), ((1 - i) * middle[i0] + i * middle[i0 + 1]).reshape(-1, 3)
            return colour(flat, unit(flat - core), np.full((len(flat), 3), 128.)).reshape(spot.shape)
        self.place = self.swatch(high, paint) if place is None else place
        uv = np.stack(np.meshgrid(np.linspace(0, 1, sides + 1), np.linspace(0, 1, n)), -1)
        return grid(rows, uv, self.place, bone, gloss)

    @staticmethod
    def oval(rows, middle, left, chest, angles, dent=0.):
        """Places round a trunk: rows of (height, half the width, how deep in front and behind, how square). 0 is his left, 90 ahead."""
        a, out = np.asarray(angles), []
        for z, w, f, b, q in rows:
            c, s = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** q, np.sign(np.sin(a)) * np.abs(np.sin(a)) ** q
            fold = 1 - dent * np.exp(-(np.cos(a) / .16) ** 2) * (s > 0) * step(25.5, 28, z) * step(31, 30, z)  # Between the chest muscles.
            out.append(np.array([*middle, z]) + left * (c * w)[:, None] + chest * (np.where(s > 0, f, b) * s * fold)[:, None])
        return np.array(out)

    def trunk(self, n, shape, middle, left, chest, colour, sides, rows=None, dent=0., high=118):
        """A trunk of our own, in the old measures. It bends at the waist and in the back."""
        rows = shape if rows is None else shape[rows]
        part = self.sheeted(self.oval(rows, middle, left, chest, np.arange(sides) / sides * 2 * np.pi, dent), colour, 4, high, self.__dict__.get('_trunk'))
        self._trunk = self.place
        z = part.v['p'][:, 2]
        two, three, four = step(23, 24.4, z), step(24.6, 26.4, z), step(26.6, 28.4, z)
        part.h = np.array([fig.hold((4, c), (3, b * (1 - c)), (2, a * (1 - b) * (1 - c)), (1, (1 - a) * (1 - b) * (1 - c)))
                           for a, b, c in zip(two, three, four)])
        return part

    def calm(self, parts, much=.6):
        """Bare skin without the dark blotches of its old paint."""
        def tone(p, n, c):
            lum = light(c)
            mid = np.median(lum)
            want = np.where(lum < mid, mid - (mid - lum) * (1 - much), lum)
            return np.clip(np.median(c, 0) * .5 * (want / mid)[:, None] + c * .5 * (want / np.maximum(lum, 1))[:, None], 0, 250)
        self.paint(parts, tone)

    def arms(self, n, place, hands, grips, thumbs, thick, rows=fig.MUSCLE, size=1., sides='lr', hand=1.):
        """Bare arms and closed hands for level `n`."""
        for s in sides:
            arm = fig.Arm(self.J, s)
            these = rows if n == 0 else fig.thinned(rows, (0, 7, 5)[n])
            self.levels[n].append(fig.limb(grid, arm, these, (11, 7, 5)[n], place, size))
            self.levels[n] += fig.fist(grid, rod, arm, grips[s], thumbs[s], thick[s], hands, n, hand)


    def marches(self, bar, r, d, l, poles=None):
        """The old march with quiet arms: both hands rise and sink a little with each step and swing with the chest, and the weapon
        keeps its slope."""
        turn = lambda i, late=0.: np.sin(2 * np.pi * (i / 48 - late))  # noqa: E731
        beat = lambda i, late=0.: np.sin(2 * np.pi * (i / 24 - late))  # noqa: E731
        keys = {'r': {i: r + UP * .35 * beat(i) + [0, .6 * turn(i), 0] for i in range(48)},
                'd': {i: (d[0], d[1] + 2.5 * beat(i, .2)) for i in range(48)},
                'l': {i: l + UP * .3 * beat(i, .1) - [0, .6 * turn(i), 0] for i in range(48)},
                'lt': {i: (2 * turn(i), 1.5 * beat(i, .2), 0) for i in range(48)}}
        for name, pole in (poles or {}).items():
            keys[name] = {i: pole for i in range(48)}
        self.clips['march'] = self.perform(bar, keys, 48, bodies=[self.body('march', i) for i in range(48)])

    def falls(self, bar, flop=((-7.6, -2.4, 3.2), (-.3, -.4, -.8)), thing=None):
        """The old fall with a hand that lets go: the weapon drops beside him and the arm goes down after it."""
        count = self.list['clips']['fall']['count']
        bodies = [self.body('fall', i) for i in range(count)]
        self.settle(bodies)
        still = self.still(bar)
        end = bodies[-1]
        rows = self.perform(bar, {'r': {0: still['r'], 6: still['r'] + [-.6, -1, 1], 24: flop[0], 30: flop[0]},
                                  'pr': {0: still['pr'], 24: flop[1], 30: flop[1]},
                                  'hold': {0: 1, 9: 1, 16: 0, 30: 0},
                                  'l': {0: still['l'], 10: still['l'] + [1.4, 1, 2.4], 26: (6.3, -2.4, -7), 30: (6.3, -2.4, -7)},
                                  'lt': {0: (0, 0, 0), 12: (0, 0, 0), 26: (-20, 15, 34), 30: (-20, 15, 34)},
                                  'pl': {0: still['pl'], 12: still['pl'], 26: (1, 0, -.3), 30: (1, 0, -.3)}},
                            count, bodies=bodies)
        go, land = 9, 27
        start, bar = rows[go, WEAPON].copy(), bar if thing is None else thing
        grip = at(start, self.rig.grips['r'])
        lie = at(end[4], self.J['upperarm_r']) * [1, 1, 0] + [-6, -3, .6]
        flat = aim(aimed(start[:, :3] @ bar)[0] - 30, 0)
        for i in range(go + 1, count):
            q = min((i - go) / (land - go), 1)
            turn = part_way(start[:, :3], onto(start[:, :3] @ bar, flat) @ start[:, :3], q)
            place = grip + (lie - grip) * [q, q, q ** 2]
            rows[i, WEAPON] = about(turn, self.rig.grips['r'], place)
        return rows

    def settle(self, bodies, start=12, land=27):
        """The old fall ended in the air, one foot highest, and slid on. Here his back meets the stone and his heels the ground, and he lies still."""
        whole = [p for p in self.levels[0] if np.bincount(p.bone()).argmax() in (1, 2, 4)]
        back = np.concatenate([p.v['p'][np.isin(p.bone(), (1, 2, 4))] for p in whole]).astype(float)
        end = bodies[-1].copy()
        low = np.quantile(back @ end[1, 2, :3] + end[1, 2, 3], .01) - 2.9
        for i, m in enumerate(bodies):
            w = float(step(start, land, i))
            slide = (end[1, 1, 3] - m[1, 1, 3] + (end[1, 1, :3] - m[1, 1, :3]) @ self.J['pelvis']) * w
            feet = {s: (at(m[B[f'foot_{s}']], self.J[f'foot_{s}']), m[B[f'foot_{s}'], :, :3].copy()) for s in 'lr'}
            knees = {s: at(m[B[f'calf_{s}']], self.J[f'calf_{s}']) for s in 'lr'}
            m[1:7, :, 3] += [0, slide, -low * w]
            for s, out, ahead, pole in (('l', 2.6, 12.2, (.3, 0, 1)), ('r', -3.2, 14.4, (-.7, 0, .7))):
                hip = at(m[1], self.J[f'thigh_{s}'])
                lie = np.array([hip[0] + out, hip[1] + ahead, 2.1])
                place, turn = feet[s]
                old = unit(knees[s] - (place + hip - [0, slide, -low * w]) / 2)
                self.rig.limb(m, ('thigh', 'calf', 'foot'), s, 1, place + (lie - place) * w, turn, unit(old * (1 - w) + np.array(pole) * w))

    # How each number of a key pose stands at rest. A hand's place is counted from its own shoulder, so a throw keeps its arc when the
    # chest turns. `d` is where the weapon points, `hold` how firmly the hand keeps to it, `lt` how the shield is turned.
    def still(self, bar):
        J, g = self.J, self.rig.grips
        pole = self.rig.pole
        return {'shift': (0, 0, 0), 'hips': (0, 0, 0), 'chest': (0, 0, 0), 'head': (0, 0, 0), 'fr': (0,) * 5, 'fl': (0,) * 5,
                'r': g['r'] - J['upperarm_r'], 'd': aimed(bar), 'hold': 1, 'pr': pole['a_r'],
                'l': g['l'] - J['upperarm_l'], 'lt': (0, 0, 0), 'pl': pole['a_l']}

    def perform(self, bar, keys, count=ROWS, on='r', bodies=None):
        """Rows of poses from tracks of key poses: `keys` has {row: value} for each number that changes. It starts and ends at rest,
        unless `bodies` gives trunk and legs: then the hands' places are counted from the chest as it stands in each."""
        still, rig = self.still(bar), self.rig
        ends = {} if bodies else None
        runs = {}
        for name, rest in still.items():
            own = {q: v for q, v in keys.get(name, {}).items()}
            if ends is None:
                own = {0: rest, count - 1: rest} | own
            elif not own:
                own = {0: rest, 1: rest}
            elif len(own) == 1:
                own |= {max(own) + 1: next(iter(own.values()))}
            runs[name] = track(own, count)
        out = []
        for i in range(count):
            rig.now = i
            q = {n: v[i] for n, v in runs.items()}
            if bodies:
                m = bodies[i].copy()
            else:
                m = rig.rest.copy()
                rig.trunk(m, q['shift'], q['hips'], q['chest'], q['head'])
                for s in 'lr':
                    rig.foot(m, s, q[f'f{s}'][:3], *q[f'f{s}'][3:])
            turn = m[4][:, :3]
            for s in 'rl':
                grip = at(m[4], self.J[f'upperarm_{s}']) + (turn @ q[s] if bodies else q[s])
                pole = turn @ q[f'p{s}'] if bodies else q[f'p{s}']
                if s == 'l':
                    rig.hand(m, s, grip, (turn if bodies else np.eye(3)) @ euler(*q['lt']), pole, [SHIELD])
                    continue
                firm = rig.swung(m, s, grip, bar, aim(*q['d']), pole)
                if q['hold'][0] < .999:
                    firm = part_way(rig.easy(m, s, grip, pole), firm, q['hold'][0])
                rig.hand(m, s, grip, firm, pole, [WEAPON])
            out.append(m)
        return np.array(out)


def swatch_skin(k, tone, dark):
    return k.swatch(56, fig.skin(tone, dark)), k.swatch(32, fig.knuckles(np.asarray(tone) * 1.02, dark))


def leaving(rows, go, way, speed, middle, seen=5):
    """A thing that hung on a hand until row `go` flies on along `way`, and is then out of sight."""
    start = rows[go].copy()
    for i in range(go + 1, len(rows)):
        if i <= go + seen:
            rows[i] = np.c_[start[:, :3], start[:, 3] + unit(way) * speed * (i - go)]
        else:
            rows[i] = np.c_[np.zeros((3, 3)), at(start, middle) + unit(way) * speed * (seen + 1)]
    return rows


def spear(butt, tip, head, thick, wide, wood, iron, side, sides=6, gloss=110):
    """A thin shaft and a leaf-shaped head, `head` long."""
    way = unit(np.subtract(tip, butt))
    neck = tip - way * head
    leaf = np.array([(0, 1.5 * thick), (.22, 1.3 * thick), (.3, .62 * wide), (.5, wide), (.78, .6 * wide), (1, .02)])
    socket = rod([neck + way * head * a for a in (-.02, .24)], [1.45 * thick, 1.15 * thick], sides, iron, WEAPON, gloss)
    blade = rod([neck + way * head * a for a, _ in leaf[1:]], [.25 * wide, *leaf[2:, 1]], 4, iron, WEAPON, gloss, side, .28)
    return [rod([butt, butt + (neck - butt) / 2, neck], thick, sides, wood, WEAPON), socket, blade]


# --- Peltast ----------------------------------------------------------------------------------------------------------


MADDER, NAVY, FOX = (150, 42, 36), ((26, 34, 64), (74, 88, 136)), ((96, 50, 28), (160, 94, 54))


def clutched(k, rows, bar, let=23, butt=25, tip=28):
    """His fall with the javelin fast in his fist until the arm strikes the ground at row `let`. It goes on down out of the hand: the
    butt strikes at row `butt`, the tip at `tip`, and it lies where the shared fall lays it. No bounce: the board sinks him by then."""
    rig, lies = k.rig, rows[-1, WEAPON].copy()
    grip, elbow, wrist = rig.grips['r'], k.J['lowerarm_r'], k.J['hand_r']
    points = track({0: aimed(bar), 8: (2, 24), 16: (-14, 16), let: (-24, 7)}, len(rows))
    for i, m in enumerate(rows[:tip + 1]):
        place = at(m[B['hand_r']], grip)
        pole = at(m[B['lowerarm_r']], elbow) - (at(m[4], k.J['upperarm_r']) + at(m[B['hand_r']], wrist)) / 2
        firm = rig.swung(m, 'r', place, bar, aim(*points[min(i, let)]), pole)
        if i > let:  # The empty hand eases over to how it lies.
            firm = part_way(firm, m[B['hand_r']][:, :3], step(let, tip, i))
        rig.now = i
        rig.hand(m, 'r', place, firm, pole, [WEAPON] if i <= let else [])
    start = rows[let, WEAPON].copy()
    ends = [grip - bar * 14, grip + bar * 20]
    first, last = ([at(m, e) for e in ends] for m in (start, lies))
    for i in range(let + 1, len(rows)):
        t, u = min((i - let) / (tip - let), 1), min((i - let) / (butt - let), 1)
        a, b = (p + (q - p) * t for p, q in zip(first, last))
        a[2] = first[0][2] + (last[0][2] - first[0][2]) * u
        b[2] = first[1][2] + (last[1][2] - first[1][2]) * t ** 1.5
        way = unit(b - a)
        turn = part_way(start[:, :3], lies[:, :3], t)
        turn = onto(turn @ bar, way) @ turn
        rows[i, WEAPON] = about(turn, grip, a + way * 14)
    return rows


def peltast():
    k = Man('peltast')
    skin, dark = k.tone(k.near(0, (13, 7, 14, 8), (-6.5, -1.6, 29.8), (9, .3, 27.3)))

    def folds(p):
        """Where on a fold of the cloak a place lies, from -1 to 1, and how far down it."""
        a, d = np.arctan2(-p[:, 1] - 1, p[:, 0] - .8), np.clip((30.5 - p[:, 2]) / 21, 0, 1)
        return np.sin(a * 9 + 1.1 * np.sin(a * 2.3 + .6) + 1.4 * d) * .75 + .25 * np.sin(a * 17 + 2), d

    def hanging(u, v):
        """The cloak from his right edge to his left and from the neck to the hem, both 0 to 1: its places and the folds there."""
        x = u * 2 - 1
        a, z = np.radians(-84 + 91 * x), (31 - 2.6 * x ** 2) * (1 - v) + (9.6 + 4.2 * np.abs(x) ** 2.5) * v
        r = np.interp(z, [9.5, 13, 17, 21, 24.5, 26.5, 28.2, 30, 31], [10.7, 10.2, 9, 7.5, 6.3, 5.7, 5, 3.5, 2.6]) * (1 + .15 * x ** 2)
        way = np.stack([np.cos(a), np.sin(a), 0 * a], -1)
        p = way * r[..., None] + np.stack([0 * z + .8, 0 * z - .6, z], -1)
        f, d = folds(p.reshape(-1, 3))
        f, d = f.reshape(a.shape), d.reshape(a.shape)
        drift = np.stack([-3.2 * d ** 2, -.8 * d ** 2, d ** 2 * (1 + 1.6 * np.sin(a * -2.2 + .4))], -1)
        return p + way * (1.45 * f * d)[..., None] + drift, f, d

    def cloth(u, v):
        _, f, d = hanging(u, v)
        tone = mix(*NAVY, .5 + .5 * f * (.4 + .6 * d) + .05 * np.sin(u * 700) * np.sin(v * 330))
        return mix(tone, (186, 170, 130), step(.05, .036, np.abs(v - .945)) * .8)

    def drape(p, n, c):
        """The cloak over his shoulders: folds that spread from the brooch and lie level across his back."""
        a = np.arctan2(p[:, 1] + .3, p[:, 0] - .8)
        s = -((a - np.arctan2(3., -4.) + np.pi) % (2 * np.pi) - np.pi) * 4.6
        rise, far = p[:, 2] - 30.2, np.hypot(s, p[:, 2] - 30.2)
        fan = np.sin(np.arctan2(rise, np.abs(s) + .4) * 12 + .25 * far) * step(.6, 2.2, far)
        level = np.sin(p[:, 2] * 2.3 + 1.2 * np.sin(a * 2 + .5) + .4 * np.sin(a * 5))
        back = step(6.5, 11, np.abs(s))
        return mix(*NAVY, .56 + .34 * (fan * (1 - back) + level * back))

    def pleat(a):
        return np.sin(a * 9 + .8 * np.sin(a * 3 + 1))

    def skirt(sides, rows):
        """The tunic from the belt down: a ring at a time, in folds that deepen to the hem. Hips and thighs share it."""
        a, d = np.meshgrid(np.arange(sides) / sides * 2 * np.pi, np.linspace(0, 1, rows))
        z = 22.7 * (1 - d) + (15.5 + .3 * np.sin(a * 2 + 1)) * d
        wide = .84 + .2 * np.cos(a - .35) ** 2
        r = np.interp(z, [15.2, 16, 17, 18, 19.5, 21, 22.7], [7.5, 7.2, 6.75, 6.15, 5.35, 4.7, 4.1]) * wide + pleat(a) * (.08 + .42 * d)
        part = k.sheeted(np.stack([.7 + r * np.cos(a), -.2 + r * np.sin(a), z], -1), tunic, 1, 64, k.__dict__.get('_skirt'))
        k._skirt = k.place
        q = part.v['p'].astype(float)
        legs = .62 * step(22, 16, q[:, 2])
        left = step(-.6, .6, np.cos(np.arctan2(q[:, 1] + .2, q[:, 0] - .7) - .26))
        part.h = np.array([fig.hold((1, 1 - g), (10, g * s), (16, g * (1 - s))) for g, s in zip(legs, left)])
        return part

    def tunic(p, n, c):
        """Wool in long folds that run from the belt to the hem and from the shoulder to the belt."""
        a, z = np.arctan2(p[:, 1] + .2, p[:, 0] - .7), p[:, 2]
        low = step(22.6, 21.6, z)
        f = pleat(a) * low + (1 - low) * np.sin(a * 7 + z * .55 + np.sin(a * 2)) * .7
        tone = np.asarray(MADDER) * (.97 + .36 * f + .06 * np.sin(a * 31))[:, None]
        belt = step(.62, .5, np.abs(z - 22.7)) * (np.hypot(p[:, 0] - .7, p[:, 1] + .2) < 5.4)
        tone = mix(tone, np.array([88, 54, 32]) * (1 + .1 * np.sin(z * 14))[:, None], belt)
        return tone * (1 - .22 * step(1.5, .4, np.abs(z - 21.4)) * (1 - belt))[:, None]

    crown = np.array([.9, -.4, 35.4])
    front, side = unit([.5, .87, 0]), unit([.87, -.5, 0])

    def pelt(p, n, c):
        """A fox's mask: its fur combed back from the nose, dark along the middle, pale at the cheeks and the edge."""
        q = p - crown
        f, s, z = q @ front, q @ side, q[:, 2]
        a, back = np.arctan2(s, z + .001), np.arctan2(-f, z)
        hair = np.sin(a * 47 + 2.5 * np.sin(back * 11) + 1.5 * np.sin(a * 7)) * .5 + .5 * np.sin(back * 31 + 4 * np.sin(a * 17))
        tone = mix(*FOX, .5 + .2 * hair)
        tone = mix(tone, (78, 38, 22), .55 * np.exp(-(s / .8) ** 2) * step(-4, 0, z))
        pale = step(1.6, 2.5, np.abs(s)) * step(1.5, .3, z) * step(-1.5, .5, f)
        tone = mix(tone, np.array([214, 184, 146]) * (1 + .12 * hair)[:, None], np.maximum(pale, step(.62, .3, z) * step(-2, 0, f)) * .85)
        tail = step(-3.6, -4.6, z)
        tone = mix(tone, (216, 200, 172), tail * step(-6.1, -6.7, z))
        eye = np.hypot((np.abs(s) - 1.2) / 2.2, z - 2.5 - .35 * (np.abs(s) - 1.2)) + 9 * (f < 1)
        return mix(tone, (34, 22, 16), .8 * step(.19, .1, eye))

    weave = k.swatch(140, cloth)
    for n in range(3):
        k.drop(n, k.near(n, (7, 8, 9, 13, 14, 15), (-6.5, -1.6, 29.8), (9, .3, 27.3), (-9, -2.9, 35.2), (10.5, 4.2, 25.4), (-8.9, -3.6, 28.8), (10.3, -1.8, 27.2)))
        k.drop(n, k.near(n, WEAPON, (-7.5, -2.4, 36.7), (7.9, -2.4, 43.7), far=1.5))
        k.drop(n, k.near(n, 1, (1.2, -4.8, 20.1), far=1.2))
        k.paint(k.near(n, 4, (1.7, 0, 29.7), far=.7), drape)
        for part in k.near(n, 4, (1.7, 0, 29.7), far=.7):
            evened(part, lambda q: (q[:, 0] < -1.5) * step(2.6, 1.2, q[:, 1]), (12, 4, 0)[n])
        for part in k.near(n, 4, (-3.2, 2.7, 30.2), far=.3):  # The brooch lies on the cloth.
            part.v['p'] += np.array([.14, -.16, 0], 'f4')
        uv = np.stack(np.meshgrid(np.linspace(0, 1, (27, 14, 7)[n]), np.linspace(0, 1, (13, 7, 4)[n])), -1)
        spots, _, d = hanging(uv[..., 0], uv[..., 1])
        cloak = grid(spots, uv, weave, 1, closed=False)
        cloak.h = np.array([fig.hold((21, s), (4, 1 - s)) for s in step(.02, .45, d.ravel())])
        relined(cloak, (.8, -.6), .3)
        k.levels[n].append(cloak)
        k.calm(k.near(n, (10, 11, 16, 17), (-3.1, -1.8, 12.2), (4.2, 2.5, 12.5), far=1.5))
        k.drop(n, k.near(n, 1, (.7, -.1, 18.3), (1.5, -.2, 17.9), far=1))
        coat = k.near(n, 1, (.7, 0, 26.5), far=1)
        k.paint(coat, tunic)
        lining(coat, (.8, -.3), .6)
        k.levels[n].append(skirt((45, 27, 27)[n], (7, 4, 3)[n]))
        if n < 2:
            relined(k.levels[n][-1], (.7, -.2), .3)
        for part in k.near(n, 1, (.7, 0, 26.5), far=1):  # Under the cloak it keeps clear of it.
            part.v['p'][:, :2] -= (part.v['p'][:, :2] - [.7, -.3]) * (.12 + .2 * step(1, -2, part.v['p'][:, :1])) * step(25.5, 28, part.v['p'][:, 2:])
        for part in k.near(n, HEAD, (1.1, -.8, 34.7), far=.8):  # The old cap's ears are pulled in; new ones stand on it.
            p = part.v['p'].astype(float)
            q = p - crown
            r, high = np.linalg.norm(q, axis=1), q[:, 2] > 1.2
            most = 3.45 + .75 * step(1.2, 3, q @ front) + .1 * n
            part.v['p'] = np.where((high & (r > most))[:, None], crown + q * (most / np.maximum(r, 1e-6))[:, None], p)
            part.smooth()
            k.paint([part], pelt)
        for part in k.levels[n]:  # The two spare javelins, thinner about their own middles.
            if (part.bone() == SHIELD).all() and len(part.t) == 8:
                p = part.v['p'].astype(float)
                axis = unit(np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0])
                line = p.min(0) / 2 + p.max(0) / 2
                part.v['p'] = p - (p - line - ((p - line) @ axis)[:, None] * axis) * .36
    # The far copy wears the outside of the middle copy's tunic: its own let the legs show through (#3595).
    k.drop(2, k.near(2, 1, (1, .3, 24.7), far=1.8))
    coat = join(k.near(1, 1, (.6, 0, 26.5), far=1))
    p = coat.v['p'][coat.t].astype(float)
    face = -unit(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]))
    out = (face * unit((p.mean(1) - [.7, -.2, 0]) * [1, 1, 0])).sum(1) > .12
    k.levels[2].append(coat.pick(out & (p[:, :, 2].min(1) < 27)))
    k.grow()
    J = k.J
    bare, palm = swatch_skin(k, skin, dark)
    wood = k.swatch(28, lambda u, v: np.array([122, 84, 56]) * (1 + .16 * grain(4, u, v))[..., None])
    iron = k.swatch(28, lambda u, v: np.array([172, 172, 172]) * (1 + .06 * grain(5, u, v, 3, 4))[..., None])
    way = aim(4, 14)
    spare = unit([18.4, -7.6, -2.6])
    grips = {'r': J['hand_r'] + [-.35, .2, 1.5], 'l': np.array([10.5, 4.5, 25.4 + LEGS])}
    rig = k.rigged(grips)
    fur = k.swatch(24, lambda u, v: mix(mix(FOX[1], FOX[0], u), (30, 20, 16), step(.62, .8, u)) * (1 + .1 * grain(6, u, v))[..., None])
    crown = crown + LEGS * UP
    for n in range(3):
        for s in (-1, 1):  # Ears: pricked, a little apart, cupped to the front.
            foot = crown + side * s * 1.9 + UP * 2.5 - front * .2
            top = foot + side * s * .9 + UP * 1.35 - front * .5
            line = [foot - UP * .3, foot + (top - foot) * .45, top]
            k.levels[n].append(rod(line, [.95, .74, .12], (6, 5, 4)[n], fur, HEAD, 0, side, .42))
        k.arms(n, bare, palm, grips, {'r': -way, 'l': -spare}, {'r': .34, 'l': .5})
        k.levels[n] += spear(grips['r'] - way * 14, grips['r'] + way * 20, 4.2, .33, .62, wood, iron, (0, 0, 1), 6 - n)
    # The throw: he turns away and leans back over his right foot, strides, and hip, chest and arm follow one after the other.
    # The right foot comes through. He takes his next javelin out of his shield hand as he steps back.
    take = 51
    keys = {
        'shift': {8: (-.7, -1.9, -.7), 16: (0, .8, -.7), 23: (.6, 3, -.9), 31: (.8, 4.4, -1.2), 44: (.4, 2.4, -.6), 56: (0, .2, -.1)},
        'hips': {8: (-28, 0, 0), 15: (-10, 0, 0), 23: (28, 2, 0), 31: (42, 6, 0), 46: (16, 2, 0), 58: (0, 0, 0)},
        'chest': {9: (-46, -10, -8), 15: (-42, -14, -8), 19: (-14, -8, 0), 23: (30, 12, 8), 30: (56, 30, 8), 40: (44, 18, 3), 51: (30, 6, 0), 60: (0, -2, 0)},
        'head': {7: (-24, 0, 0), 20: (-28, 4, 0), 30: (-18, 12, 0), 42: (-20, 4, 0), 51: (5, 14, 0), 60: (-12, 0, 0)},
        'fr': {7: (0, 0, 0, -10, 0), 15: (0, 0, 0, 0, 14), 23: (.4, 1.6, .3, 10, 42), 27: (1, 4, 1.5, 12, 30), 32: (1.2, 7, 0, 10, 0),
               44: (1.2, 7, 0, 10, 4), 50: (.6, 3.4, 1.4, 4, 16), 56: (0, 0, 0, 0, 0)},
        'fl': {4: (0, 0, 0, 0, 0), 10: (0, .3, 1.9, 0, -6), 16: (0, 2.4, 0, 0, 0), 52: (0, 2.4, 0, 0, 0), 57: (0, 1.2, .9, 0, 6), 62: (0, 0, 0, 0, 0)},
        'r': {8: (-5.4, -8, 3.2), 15: (-5.4, -8.6, 4.4), 19: (-4.6, -4.4, 8.2), 21.5: (-3.2, 1.6, 10.2), 23.5: (-1.6, 6.4, 8.6), 26: (.6, 9.4, 3),
              30: (3.6, 7.6, -5.6), 38: (3.2, 5, -7.4), take - 2: (3.6, 8, -4.6), 57: (-4.6, 3.6, .6)},
        'pr': {8: (-.6, -.3, -.7), 19: (-.8, -.2, -.5), 23.5: (-.9, -.2, .2), 30: (-.7, -.6, .3), 40: (-.8, -.6, -.2), 51: (-.8, -.3, -.4)},
        'd': {8: (6, 20), 15: (3, 19), 23.5: (0, 9), 26: (0, 0), take - 4: (62, 4), take: (62, 4), 58: (20, 26)},
        'hold': {0: 1, 23: 1, 26: .1, 44: .1, take - 1: 1, 67: 1},
        'l': {8: (1.6, 8.6, -1), 15: (2.4, 8.8, -1.4), 23: (4.6, 3, -5.4), 31: (5, .4, -6), take - 2: (1.6, 5.6, -5.4), 60: (4.9, 4.4, -4.6)},
        'lt': {8: (-14, 0, 0), 23: (26, 4, 0), 31: (30, 6, 0), take: (12, 0, 0)},
    }
    strike = k.perform(way, keys)
    held = strike[:, WEAPON].copy()
    leaving(strike[:, WEAPON], 23, strike[23, WEAPON, :, :3] @ way, 13, grips['r'])
    for i in range(take, ROWS):
        size = min((i - take) / 3, 1)
        strike[i, WEAPON] = np.c_[held[i, :, :3] * size, at(held[i], grips['r']) - held[i, :, :3] @ grips['r'] * size]
    k.clips['strike'] = strike
    k.marches(way, (-4.6, -.6, 5.2), (2, 17), (5, 4, -4.6))
    k.clips['fall'] = clutched(k, k.falls(way), way)
    for c in k.clips:
        k.clips[c] = k.cloaked(k.clips[c], 21, np.array([.8, -3.4, 30 + LEGS]), np.array([.9, -4.2, 18 + LEGS]), c == 'march', down=c == 'fall')
    k.finish()
    k.write()


# --- Gaesatae ---------------------------------------------------------------------------------------------------------

BRONZE = ((84, 58, 26), (196, 150, 74))


def locks(centre, ahead, size, rows, sides, place, layers):
    """Limed hair: stiff strands combed back from the brow and off the neck, each ending in a point."""
    aside, up = unit(np.cross(ahead, [0, 0, 1])), UP
    out = []
    for layer, (first, last, count, thick, lift) in enumerate(layers):
        for j in range(count):
            wild = np.sin(j * 7.3 + layer * 2.9)
            turn = np.radians((j - (count - 1) / 2) * 208 / count + 6 * wild)
            over = np.cos(turn) * up + np.sin(turn) * aside
            line = []
            for t in np.linspace(0, 1, rows):
                a = np.radians(first + (last - first) * t + 4 * wild)
                r = size * (.95 + .07 * t + (lift + .1 * wild) * t ** 2)
                line.append(centre + r * (np.cos(a) * ahead + np.sin(a) * over) - up * 1.1 * t ** 2)
            radii = thick * np.interp(np.linspace(0, 1, rows), [0, .3, .65, 1], [.45, .85, .7, .05])
            out.append(rod(line, radii, sides, place, HEAD, 0, line[1] - centre, .8))
    return out


def gaesatae():
    k = Man('gaesatae')
    J = k.J
    left = unit((J['upperarm_l'] - J['upperarm_r']) * [1, 1, 0])
    chest = np.cross(UP, left)
    chest = chest * np.sign(chest[1])
    middle = (J['upperarm_l'] + J['upperarm_r']) / 2
    tone, dark = np.array([200., 148, 112]), np.array([136., 84, 58])

    def bare(p, n, c):
        """His skin, bare: Polybius (2.28) gives these men gold at the neck and arms, and says nothing of paint."""
        x, z, face = (p - middle) @ left, p[:, 2], n @ chest
        front, back, wide = step(.05, .3, face), step(-.05, -.3, face), np.abs(x)
        soft = lambda v, w: np.exp(-(v / w) ** 2)  # noqa: E731
        ribs = 27.15 + .5 * step(0, 2.6, wide) - .9 * step(2.2, 4.2, wide)  # The lower edge of the chest muscles.
        k_ = .5 * soft(z - ribs, .22) * front * step(4.6, 3.8, wide)
        k_ += .4 * soft(x, .16) * front * step(23, 24, z) * step(31.2, 30.4, z)
        for row in (24.2, 25.4, 26.4):
            k_ += .26 * soft(z - row, .13) * front * step(1.9, 1.5, wide)
        k_ += .3 * soft(wide - 1.95, .2) * front * step(23, 23.8, z) * step(27, 26.4, z)
        k_ += .26 * soft((z - 31.35) + .1 * wide, .2) * front * step(.5, 1, wide)  # Under the collar bones.
        k_ += .42 * soft(x, .28) * back + .3 * soft(z - 27.6 + .5 * wide, .3) * back * step(.6, 1.6, wide)
        k_ += .25 * step(.25, .0, np.abs(face)) * step(30, 28, z)
        up = .12 * soft(z - 28.9, .9) * soft(wide - 2.2, 1.2) * front
        return mix(np.asarray(tone) * np.ones((len(p), 1)), dark, np.clip(k_, 0, .7)) * (1 + up)[:, None]

    def wool(p, n, c):
        """Loose trousers, gathered over the ankle bindings, with long folds."""
        out = np.empty((len(p), 3))
        s = p[:, 0] > .9
        for at_, side in ((s, 'l'), (~s, 'r')):
            q = p[at_]
            z, line = q[:, 2], np.array([J[f'{b}_{side}'] for b in ('foot', 'calf', 'thigh')])
            a = np.arctan2(*(q[:, i] - np.interp(z, line[:, 2], line[:, i]) for i in (1, 0)))
            f = np.sin(a * 6 + 1.2 * np.sin(z * .5 + a)) * (.5 + .5 * step(16, 10, z)) + .5 * np.sin(a * 11 + z * .4)
            out[at_] = mix((84, 72, 58), (122, 106, 86), .5 + .45 * f)
        return out

    def ankle(p, n, c):
        low = step(9.4, 9, p[:, 2])
        band = .72 + .28 * step(.2, .5, np.abs(np.sin(p[:, 2] * 2.4 + p[:, 0] * .8)))
        return np.where((low > .5)[:, None], np.array([128, 94, 62]) * band[:, None], wool(p, n, c))

    def girdle(p, n, c):
        a, z = np.arctan2(p[:, 1] + .3, p[:, 0] - .7) / 2 / np.pi * 20, p[:, 2] - 22.9
        u = np.abs(a % 1 - .5)
        plate = step(.44, .4, u) * step(.86, .74, np.abs(z))
        boss = step(.62, .3, np.hypot(u * 1.6, z))
        tone_ = mix((62, 42, 28), mix(*BRONZE, .45 + .5 * boss), plate)
        return tone_

    grip = np.array([9.8, 5.4, 22.3])

    def board(p, _, c):
        q = p - [9.7, 6.5, 22.35]
        tall, broad = unit([-.02, -.2, .98]), unit([.93, -.36, -.05])
        a, b = np.abs(q @ tall), np.abs(q @ broad)
        m, r = a / 11.6 + b / 5.6, np.hypot(a / 13.2, b / 6.55)
        tones = np.array([(138, 58, 40), (58, 70, 86), (196, 172, 130), (138, 58, 40), (196, 172, 130), (58, 70, 86), (138, 58, 40)])
        out = tones[np.searchsorted([.3, .42, .53, .73, .87, 1.02], m)] * (1 + .1 * grain(8, a / 13, b / 6.5, 2, 6))[:, None]
        out = out * (1 - .25 * step(.06, .02, np.abs(b / 1.6 % 1 - .5)))[:, None]  # The planks.
        stud = np.abs(np.sin(np.arctan2(a / 13.2, b / 6.55) * 8)) > .93
        return mix(out, np.where(stud[:, None], (142, 138, 132), (92, 88, 84)), step(.92, .94, r))

    # Height, half the width, how deep in front and behind, and how square.
    shape = np.array([(22.2, 3.75, 2.75, 2.6, .8), (23.6, 3.65, 2.65, 2.4, .85), (25.2, 3.85, 2.75, 2.5, .85), (26.8, 4.3, 3.0, 2.8, .8), (28.2, 4.7, 3.35, 3.0, .75),
                      (29.5, 4.75, 3.25, 3.0, .8), (30.6, 4.5, 2.6, 2.75, .9), (31.5, 3.5, 1.95, 2.4, 1), (32.2, 2.2, 1.6, 2.0, 1), (33.4, 1.6, 1.45, 1.6, 1)])
    def mane(p, n, c):
        q = p - [.6, -.3, 35.9]
        ahead = unit([.5, .87, 0])
        aside = unit([.87, -.5, 0])
        a, back = np.arctan2(q @ aside, q[:, 2]), np.arctan2(-(q @ ahead), q[:, 2])
        hair = .5 * np.sin(a * 23 + np.sin(back * 5)) + .3 * np.sin(a * 41 + 2 * np.sin(back * 7 + a))
        return mix((104, 80, 52), (182, 154, 110), .5 + .5 * hair)

    for n in range(3):
        k.drop(n, k.near(n, (2, 4), (.5, -.2, 28.2), far=1.6))
        k.levels[n].append(k.trunk(n, shape, (middle[0], middle[1] + .55), left, chest, bare, (20, 14, 8)[n], (None, [0, 2, 4, 5, 6, 7, 9], [0, 2, 4, 6, 8])[n], .09))
        k.drop(n, k.near(n, (7, 8, 9, 14, 15), (9.8, 4.6, 22.3), (-9, -2.9, 35.4), (-8.9, -3.5, 29.2), (9.8, 0, 26), far=1))
        k.drop(n, k.near(n, WEAPON, (-4.4, -2.2, 38.2), (10.7, -1.8, 43.7)) + k.near(n, 4, (.6, .95, 30.9), far=1.2))
        k.paint(k.near(n, SHIELD, (9.7, 6.5, 22.35), far=.6), board)
        for part in k.near(n, SHIELD, (9.7, 6.5, 22.3), far=2.5):
            part.move(np.eye(3) * .9, 0, grip)
        cap = k.near(n, HEAD, (.55, -.5, 36.4), far=.9)
        k.paint(cap, mane)
        for part in cap:
            part.move(np.eye(3) * .95, 0, [.6, -.2, 35.6])
        k.paint(k.near(n, HEAD, (2.5, 1.8, 34.2), far=.6), retone((166, 134, 88), .7, 1.3))
        k.paint(k.near(n, (17, 11, 16, 10), (-3.7, -1.6, 12.9), (4.6, 1.6, 12.9), far=1.5), ankle)
        k.paint(k.near(n, 1, (.6, -.3, 22.9), far=.8), girdle)
        if n == 0:  # Cloth behind a gap at his right hip.
            seat = [(17.6, 3.6, 2.5, 2.8, 1), (20.2, 5.0, 3.0, 3.3, .85), (22.6, 4.75, 2.65, 3.0, .85)]
            k.levels[n].append(k.sheeted(k.oval(seat, (.6, -.3), left, chest, np.arange(10) / 10 * 2 * np.pi), wool, 1, 16))
        for x, y, where in ((-3.7, -1.6, (-3.7, -1.6, 12.9)), (4.6, 1.6, (4.6, 1.6, 12.9))):
            lining(k.near(n, (17, 11, 16, 10), where, far=1.5), (x, y), .25)
    k.grow()
    J = k.J
    grips = {'r': J['hand_r'] + [-.35, .2, 1.5], 'l': grip + LEGS * UP + [0, -.7, 0]}
    rig = k.rigged(grips)
    skin, palm = swatch_skin(k, tone, dark)
    wood = k.swatch(28, lambda u, v: np.array([112, 80, 54]) * (1 + .16 * grain(4, u, v))[..., None])
    iron = k.swatch(28, lambda u, v: np.array([124, 126, 130]) * (1 + .1 * grain(5, u, v, 3, 4))[..., None])
    hair = k.swatch(56, lambda u, v: mix((108, 82, 54), (196, 170, 126), step(.05, .7, u)) * (1 + .34 * grain(6, u, v, 2, 9))[..., None])
    gold = k.swatch(40, lambda u, v: mix((112, 76, 28), (222, 178, 88), .5 + .5 * np.sin(2 * np.pi * (u * 26 + v * 2))))
    ball = k.swatch(16, lambda u, v: mix((176, 130, 54), (228, 186, 98), v))
    way = aim(4, 6)
    head = np.array([.55, -.3, 36.3 + LEGS])
    for n in range(3):
        k.arms(n, skin, palm, grips, {'r': -way, 'l': -unit([.93, -.36, -.05])}, {'r': .38, 'l': .35}, size=1.08)
        k.levels[n] += spear(grips['r'] - way * 14.5, grips['r'] + way * 19, 6.4, .38, 1.0, wood, iron, (0, 0, 1), 6 - n)
        # The torc: a twisted ring close about the neck, open at the throat, with a ball on each end.
        turn = np.radians(np.linspace(20, 340, (19, 11, 8)[n]))
        heart = np.array([.8, -.1, 32.05 + LEGS])
        ring = heart + 2.6 * np.sin(turn)[:, None] * left + 2.3 * np.cos(turn)[:, None] * (chest - [0, 0, .36])
        k.levels[n].append(rod(ring, .4, (6, 5, 4)[n], gold, 4, 150))
        for end in (ring[0], ring[-1]):
            k.levels[n].append(lathe(end, left, [(-.6, .02), (-.38, .46), (0, .62), (.38, .46), (.6, .02)][::1 if n < 2 else 2], (8, 6, 4)[n], ball, 4, 170))
        # The shield's spine, a long rib of wood over the grip.
        tall, broad = unit([-.02, -.2, .98]), unit([.93, -.36, -.05])
        out = np.cross(tall, broad) * -1
        out = out * np.sign(out[1])
        rib = [grip + LEGS * UP - .5 * broad + out * (1.95 - .0085 * d * d) + tall * d for d in ((-11, -5, 0, 5, 10.5) if n == 0 else (-11, 0, 10.5))]
        k.levels[n].append(rod(rib, [.12, .5, .62, .5, .12] if n == 0 else [.15, .6, .15], (6, 4, 3)[n], wood, SHIELD, 0, broad))
        layers = (((60, 118, 8, .66, .2), (80, 144, 9, .76, .22), (104, 164, 9, .8, .26), (128, 186, 8, .76, .2)), ((60, 120, 7, .85, .2), (88, 150, 8, .95, .24), (120, 182, 7, .95, .22)),
                  ((62, 135, 6, 1.1, .2), (105, 180, 6, 1.2, .2)))[n]
        k.levels[n] += locks(head, unit([.5, .87, .05]), 3.0, (5, 3, 3)[n], (4, 3, 3)[n], hair, layers)
    # An overarm thrust: he draws back behind the shield, steps in, and hip, shoulder and arm drive the point down over its rim.
    keys = {
        'shift': {8: (-.6, -1.9, -.8), 16: (0, .8, -.9), 23: (.5, 3.4, -1.5), 30: (.6, 3.7, -1.7), 44: (.2, 1.4, -.8), 57: (0, 0, 0)},
        'hips': {8: (-22, 0, 0), 15: (-10, 0, 0), 23: (26, 4, 0), 30: (30, 5, 0), 45: (8, 0, 0), 58: (0, 0, 0)},
        'chest': {9: (-42, -8, -6), 15: (-40, -10, -6), 19: (-12, 0, 0), 23: (34, 18, 6), 29: (42, 24, 6), 44: (4, 4, 0), 56: (-6, -2, 0)},
        'head': {7: (-24, 0, 0), 20: (-28, 4, 0), 30: (-26, 6, 0), 46: (-20, 0, 0), 60: (-4, 0, 0)},
        'fr': {7: (0, 0, 0, -8, 0), 15: (0, 0, 0, 0, 12), 23: (.4, 1.2, .2, 8, 38), 32: (.4, 1.2, .2, 8, 38), 46: (0, 0, 0, 0, 0)},
        'fl': {4: (0, 0, 0, 0, 0), 10: (0, .4, 1.9, 0, -8), 16: (0, 2.7, 0, 0, 0), 38: (0, 2.7, 0, 0, 0), 45: (0, 1.3, 1.1, 0, 4), 52: (0, 0, 0, 0, 0)},
        'r': {8: (-5.2, -6.8, 5), 15: (-5, -7.4, 6), 19: (-4.4, -3, 8.6), 23.5: (-.6, 9.2, 5.4), 28: (.4, 9.8, 2.8), 36: (-3.4, 3.4, 4), 46: (-5.4, -3, 5.4)},
        'pr': {8: (-.7, -.2, -.7), 19: (-.9, -.1, -.4), 23.5: (-.9, -.2, .3), 30: (-.9, -.2, .2), 44: (-.8, -.2, -.6)},
        'd': {8: (8, 10), 16: (4, 2), 23.5: (0, -16), 29: (-2, -24), 38: (2, -4), 48: (5, 10)},
        'l': {8: (2, 8.4, -4.6), 16: (2.6, 8.6, -4.8), 23: (4.8, 3.4, -7), 30: (5, 3, -7), 46: (3, 6.4, -6.4)},
        'lt': {8: (-16, -4, 0), 23: (20, 4, 0), 30: (22, 4, 0), 46: (-4, 0, 0)},
    }
    k.clips['strike'] = k.perform(way, keys)
    k.marches(way, (-4.6, -.4, 5.2), (2, 8), (4.4, 5.2, -7))
    k.clips['fall'] = k.falls(way)
    k.finish()
    k.write()


# --- Warak'aq ---------------------------------------------------------------------------------------------------------

QUILT, SCARLET, OCHRE = (206, 190, 152), (140, 54, 36), (204, 152, 84)
RELEASE, POUCH, STONE = 21, 22, 23  # Bones of the sling: the end he lets go, the cradle and the stone. The end he keeps is WEAPON.


def feathers(roots, tips, wide, normals, place, bones, bow=0.):
    """Flat feathers, seen from both sides, each with a rounded end. `place` runs from root to tip."""
    out = []
    for a, b, w, n in zip(np.asarray(roots, float), np.asarray(tips, float), np.broadcast_to(wide, len(roots)), np.asarray(normals, float)):
        way = unit(b - a)
        side, n = unit(np.cross(way, n)), unit(n)
        long = np.linalg.norm(b - a)
        spots = [a - side * w * .3, a + side * w * .3, a + (b - a) * .6 - side * w * .5 + n * bow * long, a + (b - a) * .6 + side * w * .5 + n * bow * long, b]
        uv = [(0, .2), (0, .8), (.6, 0), (.6, 1), (1, .5)]
        faces = [(0, 1, 3), (0, 3, 2), (2, 3, 4)]
        v = np.zeros(10, CORNER)
        v['p'], v['o'] = np.concatenate([spots, spots]), 122
        up = np.cross(np.subtract(spots[3], spots[0]), np.subtract(spots[1], spots[0]))
        if up @ n < 0:
            faces = [f[::-1] for f in faces]
        v['n'][:5], v['n'][5:] = np.rint(127 * n), np.rint(-127 * n)
        v['uv'] = np.rint((place[:2] + np.array(uv + uv) * place[2:]) / [1536, 1024] * 65535)
        h = np.tile(fig.hold(*((q, 1.) for q in bones[:1])) if np.isscalar(bones[0]) else bones[len(out)], (10, 1))
        out.append(Part(v, h, faces + [tuple(5 + i for i in f[::-1]) for f in faces]))
    return join(out)


def sling(k, rows, grip, size, ways, let=None, back=None):
    """The sling's bones. `ways` is the way from the hand to the stone in every row. From row `let` the end he lets go swings out past
    the cradle, and from row `back` he takes it up again."""
    rows = np.concatenate([rows, np.tile(np.eye(3, 4), (len(rows), 3, 1, 1))], 1)
    turns, r = [], np.eye(3)
    for i, s in enumerate(ways):
        r = onto(unit(r @ -UP), unit(s)) @ r
        turns.append(r)
    # It comes home turned about itself. Take that out while it only hangs.
    over = vector(r)
    for i, (row, s) in enumerate(zip(rows, ways)):
        t = turned(-over * float(step(44, 62, i))) @ turns[i] if let is not None else turns[i]
        hand = at(row[B['hand_r']], grip)
        for b in (WEAPON, RELEASE, POUCH, STONE):
            row[b] = about(t, grip, hand)
        if let is not None and i > let:
            q = np.pi * float(step(let, let + 6, i) * (1 - step(back, back + 8, i)))
            side = unit(np.cross(s, np.cross([0, 1., 0], s) + 1e-3 * UP))
            row[RELEASE][:, 3] += unit(s) * size * (1 - np.cos(q)) + side * size * .5 * np.sin(q)
    return rows


def warakaq():
    k = Man('warakaq')
    skin, dark = k.tone(k.near(0, (13, 7, 14, 8), (-8.3, -1.3, 26.7), (9.5, -1.1, 26.6)))
    J = k.J
    left = unit((J['upperarm_l'] - J['upperarm_r']) * [1, 1, 0])
    chest = np.cross(UP, left)
    chest = chest * np.sign(chest[1])
    middle = ((J['upperarm_l'] + J['upperarm_r']) / 2)[:2] + chest[:2] * .55
    shape = np.array([(21.3, 4.5, 3.6, 3.3, .85), (21.5, 4.75, 3.85, 3.5, .85), (23.2, 4.45, 3.55, 3.2, .85), (25.4, 4.5, 3.55, 3.2, .8), (27.4, 4.85, 3.75, 3.4, .75), (29.2, 5.0, 3.7, 3.4, .75),
                      (30.6, 4.75, 3.05, 3.05, .85), (31.5, 3.6, 2.35, 2.6, 1), (32.0, 2.5, 1.95, 2.2, 1), (31.7, 2.1, 1.7, 1.9, 1)])

    def quilt(p, n, c):
        """Cotton sewn into squares, each puffed up between its seams, over a tunic that shows at the neck."""
        a = np.arctan2((p - [*middle, 0]) @ chest / 3.6, (p - [*middle, 0]) @ left / 4.7) / 2 / np.pi * 20
        z = p[:, 2] / 1.42
        u, v = np.abs((a + .5) % 1 - .5), np.abs((z + .5) % 1 - .5)  # 0 on a seam.
        puff = np.clip(np.minimum(u, v) / .5, 0, 1) ** .55
        own = np.sin(np.floor(a + .5) * 12.9898 + np.floor(z + .5) * 78.233) * 43758.5453
        own = own - np.floor(own)
        tone = np.asarray(QUILT) * (.62 + .42 * puff + .06 * (own - .5))[:, None]
        stitch = (np.minimum(u, v) < .055) & (np.sin((u + v) * 90) > 0)
        tone = np.where(stitch[:, None], np.array([120, 92, 58]), tone)
        r = np.linalg.norm((p - [*middle, 0])[:, :2], axis=1)
        tone = mix(tone, SCARLET, step(31.2, 31.45, p[:, 2]) * step(3.1, 2.7, r))
        hem = step(21.75, 21.6, p[:, 2])
        return mix(tone, np.array([150, 118, 76]), hem)

    def cane(p, n, c):
        """Plaited cane in rings, darker between them."""
        q = p - [.8, -.2, 35.6]
        a, z = np.arctan2(q[:, 1], q[:, 0]) / 2 / np.pi * 26, q[:, 2] / .62
        row = np.floor(z)
        rib = np.abs(np.sin(np.pi * z)) ** .5 * (.55 + .45 * np.abs(np.sin(np.pi * (a + .5 * (row % 2)))) ** .5)
        tone = mix((98, 68, 38), (196, 158, 100), rib)
        band = (np.abs(q[:, 2] - .55) < .42) & (np.linalg.norm(q[:, :2], axis=1) > 2.2)
        zig = np.abs(((a * 1.2) % 1) - .5) * 1.6 - .4
        return np.where(band[:, None], np.where((np.abs((q[:, 2] - .55) / .42 - zig) < .3)[:, None], OCHRE, SCARLET), tone)

    for n in range(3):
        k.drop(n, k.near(n, (4, 7, 8, 9, 13, 14, 15), (-6.9, -.8, 28.9), (7.6, .1, 27.9), (-10.4, .8, 32.4), (9.6, 4.7, 24.3), (-8.3, -1.3, 26.7), (9.5, -1.1, 26.6), far=1.2))
        k.drop(n, [q for q in k.levels[n] if np.bincount(q.bone()).argmax() == WEAPON])
        k.drop(n, k.near(n, (2, 3, 4), (.8, -.5, 27.8), (.5, -.6, 28), (.6, -.8, 26.8), (.5, -1, 30.9), far=1.2))
        k.levels[n].append(k.trunk(n, shape, middle, left, chest, quilt, (18, 12, 8)[n], (None, [0, 1, 3, 5, 6, 8, 9], [1, 3, 5, 6, 8])[n]))
        k.calm(k.near(n, (10, 11, 16, 17), (-3, -1.5, 12.2), (4, 1.6, 12.2), far=1.8))
        k.paint(k.near(n, HEAD, (.8, .25, 35.3), far=.6), lambda p, _, c: np.clip(c * 1.22 + 6, 0, 236))
        for part in k.near(n, HEAD, (.8, -.1, 38.2), far=.8):
            p = part.v['p'].astype(float)
            q = p - [.9, -.25, 36.2]
            r, most = np.linalg.norm(q, axis=1), 4.35
            high = q[:, 2] > 2.5
            part.v['p'] = np.where((high & (r > most))[:, None], [.9, -.25, 36.2] + q * (most / np.maximum(r, 1e-6))[:, None], p)
            part.smooth()
            k.paint([part], cane)
    k.grow()
    J = k.J
    root = J['upperarm_r']
    J['lowerarm_r'] = root + 5.67 * unit([-.74, -.3, -.55])
    J['hand_r'] = J['lowerarm_r'] + 5.27 * unit([-.42, .55, .72])
    grips = {'r': J['hand_r'] + 1.45 * unit([-.42, .62, .6]), 'l': np.array([9.75, 5.2, 24.3 + LEGS])}
    thumb = unit([.25, -.35, .9])
    bare, palm = swatch_skin(k, skin, dark)
    weave = k.swatch(48, lambda u, v: woven(u, v))
    cord = k.swatch(20, lambda u, v: mix((150, 122, 84), (222, 202, 160), .5 + .5 * np.sin(2 * np.pi * (u * 24 + v * 2))))
    hide = k.swatch(20, lambda u, v: mix((112, 66, 40), (178, 128, 78), step(.3, .5, np.abs((u * 9) % 1 - .5) + .2 * np.abs(v - .5))))
    band = k.swatch(16, lambda u, v: np.where((np.abs(np.abs((u * 30) % 1 - .5) * 2 - np.abs(v % .5 * 4 - 1)) < .28)[..., None], OCHRE, (104, 62, 38)))
    rock = k.swatch(24, lambda u, v: np.array([146, 146, 146]) * (1 + .13 * grain(9, u, v, 4, 5) * np.sin(3 + 9 * u))[..., None])
    plume = k.swatch(24, lambda u, v: mix(mix((120, 34, 26), (196, 66, 40), step(.1, .6, u)), (232, 190, 92), step(.72, .8, u)) * (1 - .3 * np.exp(-((v - .5) / .05) ** 2) + .08 * np.sin(u * 60 + np.abs(v - .5) * 30))[..., None])
    rig = k.rigged(grips, 21)
    size, across = 13.4, unit([.35, 1, 0])
    stone = grips['r'] - UP * size
    crown = np.array([.9, -.25, 40.2 + LEGS])
    ahead = unit([.5, .87, 0])
    sleeve = np.array([(-.3, .2, .2, 0), (-.16, 1.5, 1.6, 0), (.06, 1.82, 1.86, 0), (.3, 1.74, 1.86, .02), (.6, 1.84, 2.0, .06), (.76, 1.98, 2.1, .08), (.755, 1.5, 1.6, .08), (.6, 1.2, 1.3, .06)])
    for n in range(3):
        k.arms(n, bare, palm, grips, {'r': thumb, 'l': unit([.93, -.36, -.05]) * -1}, {'r': .3, 'l': .32}, size=1.04)
        for s in 'lr':
            arm = fig.Arm(J, s)
            k.levels[n].append(fig.limb(grid, arm, sleeve[[slice(None), [0, 1, 2, 3, 5, 6], [0, 2, 5, 6]][n]], (12, 8, 6)[n], weave))
        # The sling: two plaited cords from his fist to a woven cradle, and a stone in it.
        for s, end in ((-1, WEAPON), (1, RELEASE)):
            t = np.linspace(0, 1, (6, 4, 3)[n])
            line = np.array([grips['r'] + across * s * (.12 + 1.02 * q) - UP * (size - .2) * q for q in t])
            line, t = np.concatenate([[grips['r'] + across * s * .3 + UP * 1.5], line]), np.r_[0, t]
            part = rod(line, .25, (5, 4, 3)[n], cord, WEAPON)
            part.h = np.array([fig.hold((end, 1 - q), (POUCH, q)) for q in t])[np.repeat(np.arange(len(t)), (6, 5, 4)[n])]
            k.levels[n].append(part)
        bend = np.radians(np.linspace(-105, 105, (9, 7, 5)[n]))
        strap = stone + 1.5 * (-np.cos(bend)[:, None] * UP + np.sin(bend)[:, None] * across)
        k.levels[n].append(rod(strap, np.interp(np.abs(bend), [0, 1.2, 1.9], [.62, .5, .22]), 4, hide, POUCH, 0, np.cross(UP, across), .24))
        k.levels[n].append(lathe(stone, UP, [(-1.2, .02), (-.95, .85), (-.05, 1.45), (.8, 1.1), (1.25, .02)][::1 if n < 2 else 2], (9, 7, 5)[n], rock, STONE, 40))
        # The strap of his stone bag, over the armour.
        t = np.linspace(0, 2 * np.pi, (21, 13, 9)[n])
        line = []
        for q in t:
            high = .5 + .5 * np.cos(q)  # 1 on his left shoulder, 0 at the bag.
            z = 22.6 + 9.0 * high
            w, f, b = (np.interp(z, shape[:9, 0], shape[:9, i]) for i in (1, 2, 3))
            x = np.clip((-4.35 + 7.3 * high) / w, -.97, .97)
            y = np.sqrt(1 - x * x) * (f if np.sin(q) > 0 else -b)
            line.append(np.array([*middle, z + LEGS]) + (left * x * w + chest * y) * 1.055)
        line[-1] = line[0]
        part = rod(line, .52, 4, band, 4, 0, UP, .3)
        z = part.v['p'][:, 2] - LEGS
        part.h = np.array([fig.hold((4, q), (2, 1 - q)) for q in step(23.6, 28, z)])
        k.levels[n].append(part)
        # A crest of short feathers in a knob on the helmet.
        many = (9, 7, 5)[n]
        fan = np.radians(np.linspace(-62, 62, many))
        aside = np.cross(ahead, UP)
        k.levels[n].append(feathers([crown + aside * np.sin(a) * .3 for a in fan], [crown + (aside * np.sin(a) + UP * np.cos(a)) * 2.7 for a in fan], .95,
                                    [ahead + .1 * (-1) ** i * aside for i in range(many)], plume, [HEAD]))
        if n < 2:
            k.levels[n].append(lathe(crown - UP * .1, UP, [(-.3, .7), (.25, .55), (.45, .02)], (7, 5)[n], hide, HEAD))
    # The cast: back, up and once round over his head as he strides, and the stone goes from behind his shoulder. One end of the sling
    # flies free. He takes it up again, and a stone from the bag at his belt.
    keys = {
        'shift': {8: (-.6, -1.6, -.4), 16: (-.2, .2, -.5), 23: (.5, 2.8, -.8), 30: (.7, 3.8, -1), 42: (.4, 2, -.6), 56: (0, 0, 0)},
        'hips': {8: (-26, 0, 0), 15: (-14, 0, 0), 23: (24, 2, 0), 31: (36, 4, 0), 46: (8, 0, 0), 58: (0, 0, 0)},
        'chest': {9: (-40, -8, -6), 16: (-32, -10, -8), 23: (26, 8, 8), 30: (50, 20, 8), 41: (24, 10, 0), 50: (-6, 5, -6), 60: (0, 0, 0)},
        'head': {7: (-34, 0, 0), 20: (-40, 2, 0), 30: (-34, 6, 0), 42: (-34, 2, 0), 50: (-30, 14, 0), 60: (-6, 0, 0)},
        'fr': {7: (0, 0, 0, -8, 0), 15: (0, 0, 0, 0, 12), 23: (.4, 1.4, .2, 8, 40), 33: (.6, 2, .4, 8, 34), 46: (0, 0, 0, 0, 0)},
        'fl': {5: (0, 0, 0, 0, 0), 11: (0, .4, 1.8, 0, -6), 17: (0, 2.5, 0, 0, 0), 42: (0, 2.5, 0, 0, 0), 49: (0, 1.2, 1, 0, 5), 55: (0, 0, 0, 0, 0)},
        'r': {4: (-7.2, 3.6, -.6), 9: (-5.4, -4.4, 8), 12: (-3.6, -2.2, 10.4), 15: (-1.8, .2, 10.8), 18: (-2.6, -2.6, 10.6), 21: (-4.6, -1.4, 9.6),
              23.5: (-3.2, 6.6, 8.2), 26: (-.4, 10, 3.6), 31: (2.4, 8.4, -4.4), 38: (1.2, 7.6, -5.4), 47: (-2.6, 4.6, -6.6), 52: (-2.6, 4.6, -6.6)},
        'pr': {9: (-.9, -.3, -.2), 15: (-.9, .3, -.1), 23: (-.9, .1, 0), 31: (-.8, -.5, .1), 47: (-.8, -.6, 0), 60: (-.8, -.4, -.4)},
        'hold': {0: 1, 6: 0, 58: 0, 67: 1},
        'l': {8: (3, 8.6, -4.4), 16: (3.4, 8.4, -4.2), 23: (5.6, 2.4, -7), 31: (6, .6, -7), 44: (4.6, 4.8, -6)},
        'lt': {8: (-12, 0, 0), 23: (24, 4, 0), 31: (28, 6, 0), 46: (0, 0, 0)},
    }
    strike = k.perform(thumb, keys)
    round_ = track({0: (200, -90), 4: (200, -62), 9: (176, 2), 12: (100, 12), 15: (-15, 10), 18: (-122, 8), 21: (-215, 8), 23.5: (-285, 6), 26: (-345, 4), 30: (-362, -34),
                    35: (-365, -78), 40: (-365, -90), 67: (-365, -90)}, ROWS)
    ways = [np.array([-np.sin(a) * np.cos(b), np.cos(a) * np.cos(b), np.sin(b)]) for a, b in np.radians(round_)]
    strike = sling(k, strike, grips['r'], size, ways, 23, 41)
    leaving(strike[:, STONE], 23, (0, 1, .06), 14, stone, 4)
    for i in range(50, ROWS):
        q = min((i - 50) / 3, 1)
        m = strike[i, POUCH]
        strike[i, STONE] = np.c_[m[:, :3] * q, at(m, stone) - m[:, :3] @ stone * q]
    k.clips['strike'] = strike
    k.marches(thumb, grips['r'] - J['upperarm_r'], aimed(thumb), (5, 4.6, -6.2))
    swing = [np.array([.05 * np.sin(np.pi * i / 24), .16 * np.sin(np.pi * i / 12), -1]) for i in range(48)]
    k.clips['march'] = sling(k, k.clips['march'], grips['r'], size, swing)
    fall = k.falls(thumb, thing=-UP)
    k.clips['fall'] = np.concatenate([fall, np.repeat(fall[:, WEAPON:WEAPON + 1], 3, 1)], 1)
    k.finish()
    k.write()


def woven(u, v):
    """Tapestry of a sleeve: a zigzag band above the hem, on red."""
    zig = np.abs((v * 10) % 1 - .5) * 2
    c = np.broadcast_to(np.asarray(SCARLET, float), (*np.shape(u), 3)) * (1 + .1 * np.sin(2 * np.pi * v * 5 + 2 * np.sin(u * 6)))[..., None]
    q = (u - .42) / .13
    for off, tone in ((0, OCHRE), (.9, (70, 34, 30)), (1.8, OCHRE)):
        c = np.where((np.abs(q - off - zig * .8) < .22)[..., None], tone, c)
    c = np.where((np.abs(u - .38) < .012)[..., None] | (np.abs(u - .82) < .02)[..., None], OCHRE, c)
    return c * (1 - .6 * step(.9, .96, u))[..., None]


# --- Eagle Warrior ----------------------------------------------------------------------------------------------------

EARTH, TAWNY, CREAM = (94, 63, 43), (166, 114, 64), (220, 206, 176)
RED, LINEN = (150, 48, 38), (212, 200, 174)
FRET = ["............", ".########...", ".#......#...", ".#.####.#...", ".#.#..#.#...", ".#.#....#..#", ".#.######.##", ".#.......###", ".#......####", ".###########"]


def plumage(down, across, seed, tones, hem=.6, count=None):
    """Colour of overlapping feathers. `down` counts rows from the root and `across` feathers round the body. Each feather is brown,
    tawny or cream by itself; `tones(row)` gives the shares of the first two. `count` closes the round."""
    row = np.floor(down).astype(int)
    u = down - row

    def lies(r):
        s = across + .5 * (r % 2)
        return s - np.floor(s) - .5, np.floor(s).astype(int) % (count or 10 ** 6)

    s, _ = lies(row - 1)
    above = u < hem * (1 - np.abs(2 * s) ** 1.7)  # The tip of the row above hangs over this one.
    r = np.where(above, row - 1, row)
    s, which = lies(r)
    t = (down - r) / (1 + hem)
    edge = hem * (1 - np.abs(2 * lies(row - 1)[0]) ** 1.7)
    own = np.sin(which * 12.9898 + r * 78.233 + seed) * 43758.5453
    own = own - np.floor(own)
    brown, tawny = tones(r)
    c = np.where((own < brown)[:, None], EARTH, np.where((own < brown + tawny)[:, None], TAWNY, CREAM)).astype(float)
    c = c * (.72 + .36 * step(0, .75, t))[:, None]
    c = mix(c, np.array(CREAM) * .92, step(.8, .95, t) * (own < brown + tawny) * .75)
    shade = np.where(above, 1, .55 + .45 * step(0, .32, u - edge))  # Under the row above it is dark.
    shade = shade * (1 - .34 * step(.36, .5, np.abs(s)))
    shade = shade * (1 + .1 * step(.07, .02, np.abs(s)) - .09 * step(.05, .14, np.abs(s)) * (np.sin(t * 46 + np.abs(s) * 14) > .2))
    return np.clip(c * shade[:, None], 0, 250)


def macuahuitl(foot, way, wide, wood, glass, level):
    """A flat wooden club with a row of black glass blades let into each edge, each by itself."""
    thick = unit(np.cross(way, wide))
    ring = np.array([(1, 0), (.62, 1), (-.62, 1), (-1, 0), (-.62, -1), (.62, -1)])
    rows = ((-2.9, .62, .5), (-2.5, .66, .52), (-2.2, .42, .4), (2.4, .46, .4), (4, 1.0, .36), (15, 1.2, .32), (15.7, .95, .26), (15.7, .01, .01))
    rows = rows if level == 0 else rows[2:]
    board = np.array([foot + way * d + ring[:, :1] * w * wide + ring[:, 1:] * h * thick for d, w, h in rows])
    far = np.array([d for d, *_ in rows])
    uv = np.stack(np.broadcast_arrays(((far + 2.9) / 18.6)[:, None], np.linspace(0, 1, 7)), -1)
    out = [grid(board, uv, wood, WEAPON)]
    many = (8, 6, 4)[level]
    pitch = 10.6 / many
    for side in (-1, 1):
        for j in range(many):
            d = 4.5 + pitch * (j + .5)
            edge = foot + way * d + side * wide * (.88 + .2 * (d - 4) / 11)
            tooth = [[edge + side * wide * w + way * x * pitch * a + thick * y * h for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                     for w, a, h in ((0, .43, .17), (.78, .34, .015))]
            out.append(grid(np.array(tooth), np.stack(np.meshgrid(np.linspace(0, 1, 5), [0, 1]), -1), glass, WEAPON, 150))
    return out


def eagle_warrior():
    k = Man('eagle-warrior')
    skin, dark = np.array([164., 108, 74]), np.array([104., 62, 42])
    J = k.J
    left = unit((J['upperarm_l'] - J['upperarm_r']) * [1, 1, 0])
    chest = np.cross(UP, left)
    chest = chest * np.sign(chest[1])
    middle = ((J['upperarm_l'] + J['upperarm_r']) / 2)[:2] + chest[:2] * .55
    shape = np.array([(22.3, 4.1, 3.2, 3.0, .85), (23.8, 4.2, 3.3, 3.0, .85), (25.4, 4.45, 3.4, 3.1, .8), (27.4, 4.85, 3.7, 3.4, .75), (29.2, 5.05, 3.6, 3.4, .75),
                      (30.6, 4.8, 3.0, 3.05, .85), (31.7, 3.7, 2.3, 2.6, 1), (32.6, 2.3, 1.9, 2.1, 1), (33.2, 1.7, 1.5, 1.7, 1)])

    def suit(p, n, c):
        q = p - [*middle, 0]
        return plumage((33.4 - p[:, 2]) / 1.5, np.arctan2(q @ chest / 3.4, q @ left / 4.8) / 2 / np.pi * 21, 1, lambda r: (.62 - .05 * r, .36 - .015 * r), count=21)

    def breech(s):
        def leg(p, *_):
            d, a = along(p, J[f'thigh_{s}'], J[f'calf_{s}'])
            return plumage((d + 4) / 1.55, a * 12, 9, lambda r: (.5 - .05 * r, .42), count=12)
        return leg

    def linen(p, _, c):
        return np.clip(mix(LINEN, RED, step(38, 62, c[:, 0] - c[:, 1])) * np.clip(light(c) / 150, .74, 1.06)[:, None], 0, 246)

    def brow(p, _, c):
        """His face as it was painted, with its blotches of red evened out."""
        c = c * 1.2 + 6
        return np.clip(mix(c, skin * (light(c) / light(skin[None]))[:, None], .75), 0, 236)

    heart = np.array([9.64, 6.34, 24.52])

    def shield(p, n_, c):
        """Feather work: a stepped fret in a ring, on cream, within a bound rim."""
        q = p - heart
        r, side = np.linalg.norm(q, axis=1), unit([.93, -.36, -.05])
        x, y = q @ side, q @ UP
        turn = np.arctan2(y, x) / 2 / np.pi
        i, j = np.floor((x + 3.4) / 6.8 * 12).astype(int), np.floor((3.0 - y) / 6.0 * 10).astype(int)
        on = (i >= 0) & (i < 12) & (j >= 0) & (j < 10)
        mask = np.array([[ch == '#' for ch in row] for row in FRET])
        hit = np.zeros(len(p), bool)
        hit[on] = mask[j[on], i[on]]
        barb = 1 - .13 * (np.sin(y * 9 + np.abs(np.sin(x * 6)) * 2) > .3) + .05 * np.sin(x * 23)
        tone = np.where(hit[:, None], (52, 84, 92), CREAM) * barb[:, None]
        tone = mix(tone, (186, 134, 58), step(4.1, 4.2, r) * step(4.75, 4.65, r))
        tone = mix(tone, np.array(RED) * (.8 + .3 * np.abs(np.sin(np.pi * turn * 40)))[:, None], step(5.15, 5.3, r))
        return np.where((n_[:, 1] < -.2)[:, None], np.array([128, 96, 62]) * barb[:, None], tone)

    for n in range(3):
        k.drop(n, k.near(n, HEAD, (1.1, 0, 35.7), far=.65))
        k.drop(n, [q for q in k.levels[n] if np.bincount(q.bone()).argmax() in (WEAPON, 7, 8, 9, 13, 14, 15)])
        k.drop(n, k.near(n, (1, 2, 3, 4), (.5, -.7, 28.2), far=.8) + k.near(n, SHIELD, (9.6, 6.8, 18.2), far=1))
        k.levels[n].append(k.trunk(n, shape, middle, left, chest, suit, (18, 12, 8)[n], (None, [0, 2, 3, 4, 5, 6, 8], [0, 2, 4, 6, 8])[n], high=92))
        k.paint(k.near(n, 16, (-2.7, -.3, 17.3), far=1.4), breech('r'))
        k.paint(k.near(n, 10, (3.9, .7, 17.4), far=1.4), breech('l'))
        k.paint(k.near(n, HEAD, (1.2, 0, 36.6), far=.5), brow)
        k.paint(k.near(n, 2, (.7, .3, 23.5), far=.9) + k.near(n, 1, (1.4, 5.1, 19.3), far=1), linen)
        k.paint(k.near(n, SHIELD, tuple(heart), far=1), shield)
        k.calm(k.near(n, (17, 11, 16, 10), (-4.1, -1.6, 10), (4.8, 2.7, 10.8), (-3.7, -1.6, 12.9), (3.9, 1.5, 12.8), far=1))
    k.grow()
    J = k.J
    root = J['upperarm_r']
    fore, bar = unit([-.5, -.42, .76]), unit([.16, .52, .84])
    J['lowerarm_r'] = root + 5.67 * unit([-.86, -.34, -.32])
    J['hand_r'] = J['lowerarm_r'] + 5.23 * fore
    grips = {'r': J['hand_r'] + 1.45 * unit(fore + bar * .1), 'l': np.array([9.75, 5.2, 24.3 + LEGS])}
    rig = k.rigged(grips)
    palm = k.swatch(32, fig.knuckles(skin, dark))
    wood = k.swatch(28, lambda u, v: np.where(((u > .12) & (u < .27) & (np.sin(u * 420) > .2))[..., None], (92, 58, 40), np.array([122, 88, 58])) * (1 + .13 * grain(3, u, v))[..., None]
                    * np.where((u > .39) & (np.abs((v * 2) % 1) < .1), .55, 1)[..., None])
    glass = k.swatch(16, lambda u, v: mix((34, 36, 42), (104, 112, 124), step(.55, 1, v) * .8 + .2 * (np.sin(u * 25) > 0)))
    quill = k.swatch(64, lambda u, v: quills(u, v))
    three = [quill * [1, 1, 1, .29] + [0, i * .335 * 63, 0, 0] for i in range(3)]
    sleeves = k.swatch(64, lambda u, v: plumage((u * 9.4).ravel(), (v * 8).ravel(), 5, lambda r: (.62 - .05 * r, .36), count=8).reshape(*u.shape, 3))
    face = np.array([1.15, -.05, 36.4 + LEGS])
    ahead, aside = unit([.69, .72, 0]), unit([.72, -.69, 0])
    put = lambda f, s, u: face + ahead * f + aside * s + UP * u  # noqa: E731
    horn = k.swatch(28, lambda u, v: mix(mix((222, 160, 58), (196, 142, 62), step(.12, .5, u)), (58, 50, 46), step(.66, .92, u)) * (.86 + .2 * np.sin(np.pi * 2 * v) ** 2)[..., None]
                    * np.where(np.hypot((u - .27) * 5, np.abs(np.abs(v - .25) - .13) * 8) < .24, .35, 1)[..., None])
    eye = k.swatch(16, lambda u, v: mix(mix(np.where((u < .4)[..., None], (236, 222, 188), (30, 22, 18)), (214, 150, 46), step(.47, .5, u)), (12, 10, 10), step(.68, .72, u)))
    dusk = k.swatch(12, lambda u, v: np.array([62, 42, 32]) * (1 + .2 * grain(12, u, v))[..., None])
    hoods = {}

    def crown(p, n_, c):
        q = p - face
        f, s, u = q @ ahead, q @ aside, q[:, 2]
        back = np.degrees(np.arctan2(np.hypot(s / 2.75, u / 3.1), f / 3))
        a = np.arctan2(u, s) / 2 / np.pi * 27
        # Small feathers by the beak, each row a fifth longer than the last, down to the neck.
        tone = plumage(np.log(1 + (back - 54) / 32) / np.log(1.2), a, 3, lambda r: (.84 - .05 * r, .16 + .03 * r), count=27)
        pale = np.maximum(step(-.3, -1.7, u) * .9, step(74, 64, back) * step(1.6, .4, u) * .8)
        return mix(tone, np.array(CREAM) * (light(tone) / 120)[:, None].clip(.5, 1.05), pale)

    for n in range(3):
        k.arms(n, sleeves, palm, grips, {'r': bar, 'l': -unit([.93, -.36, -.05])}, {'r': .4, 'l': .32},
               np.array([(-.3, .3, .3, 0), *(fig.MUSCLE[:-1] * [1, 1.2, 1.22, 1]), (2.0, .95, .85, 0)]) if n == 0 else fig.MUSCLE * [1, 1.2, 1.22, 1])
        k.levels[n] += macuahuitl(grips['r'], bar, unit(fore - bar * (bar @ fore)), wood, glass, n)
        # The hood: an eagle's head about the wearer's, open where it gapes.
        turns = np.arange((16, 11, 7)[n]) / (16, 11, 7)[n] * 2 * np.pi
        rows = []
        for a in np.radians([(61, 67, 78, 94, 112, 132, 154, 176), (62, 78, 100, 128, 172), (63, 98, 170)][n]):
            low = np.clip(-np.sin(turns), 0, 1) * step(1.0, 1.7, a) * 1.1
            rows.append(np.array(put(0, 0, .1)) + np.outer(np.full(len(turns), np.cos(a) * 3.3), ahead) + np.outer(np.cos(turns) * np.sin(a) * 2.8, aside)
                        + np.outer(np.sin(turns) * np.sin(a) * np.where(np.sin(turns) > 0, 2.95, 3.0) - low, UP))
        k.levels[n].append(k.sheeted(np.array(rows), crown, HEAD, 72, hoods.get('at')))
        hoods['at'] = k.place
        for line in (((.6, 2.65, 1.5, .7), (1.7, 3.5, 1.34, .86), (2.7, 4.0, 1.0, .8), (3.6, 4.1, .64, .62), (4.25, 3.65, .33, .38), (4.35, 2.95, .03, .03)),
                     ((.8, -2.5, 1.75, .36), (2.0, -3.05, 1.45, .42), (3.1, -3.2, .95, .34), (3.8, -2.85, .05, .05))):
            line = np.array(line if n == 0 else [line[0], line[2], line[-2], line[-1]] if n == 1 else [line[0], line[2], line[-1]])
            path = np.array([put(f, 0, u) for f, u, _, _ in line])
            ways = unit(np.gradient(path, axis=0))
            sides = (8, 6, 4)[n]
            a = np.arange(sides) / sides * 2 * np.pi
            spots = np.array([o + np.outer(np.cos(a) * w, aside) + np.outer(np.sin(a) * h, unit(np.cross(aside, d))) for o, d, (_, _, w, h) in zip(path, ways, line)])
            u = np.linspace(0, 1, len(line)) if line[0, 1] > 0 else np.linspace(0, .2, len(line))
            k.levels[n].append(grid(spots, np.stack(np.broadcast_arrays(u[:, None], np.linspace(0, 1, sides + 1)), -1), horn, HEAD, 60))
        if n < 2:
            for s in (-1, 1):
                out = unit(aside * s + ahead * .55 + UP * .35)
                k.levels[n].append(lathe(put(.95, 2.0 * s, 1.85), out, [(0, .9), (.2, .84), (.3, .6), (.4, .36), (.44, .01)], (12, 7)[n], eye, HEAD, 150))
                k.levels[n].append(rod([put(2.0, 1.25 * s, 3.1), put(1.35, 2.0 * s, 2.95), put(.1, 2.7 * s, 2.45)], [.18, .34, .08], (5, 3)[n], dusk, HEAD))
        # The chin a little up, so that the beak doesn't hide the face from above.
        nod = turned(aside * np.sign((turned(aside) @ ahead)[2]) * np.radians(9))
        for part in k.levels[n]:
            if (part.bone() == HEAD).any():
                part.move(nod, 0, J['Head'], part.share(HEAD))
        # Feathers that stand clear of him: round the neck, along both arms, over the belt, at the knees and under the shield.
        roots, tips, wide, face_, holds, which = [], [], [], [], [], []

        def add(a, b, w, out, h):
            roots.append(a), tips.append(b), wide.append(w), face_.append(out), holds.append(h), which.append(int((len(roots) * .618 + len(roots) // 5 * .37) % 1 * 3))

        few = (1, 2, 3)[n]
        up = LEGS * UP
        for z0, z1, w0, w1, many, h in ((33.0, 30.7, .92, .97, 18, fig.hold((4, 1))), (29.6, 27.2, 1.0, 1.05, 20 * (n == 0), fig.hold((4, 1))), (22.4, 19.9, 1.1, 1.36, 18, fig.hold((1, 1)))):
            many = many // few
            a = np.arange(many) / many * 2 * np.pi
            lie = lambda z, w: np.array([k.oval([(z, *(np.interp(z, shape[:, 0], shape[:, i]) * w for i in (1, 2, 3)), 1)], middle, left, chest, [q])[0, 0] for q in a])  # noqa: E731
            for p0, p1 in zip(lie(z0, w0), lie(z1, w1)):
                out = unit((p1 - [*middle, p1[2]]) + UP * 1.5)
                add(p0 + up, p1 + up + out * .16, 1.75 * few ** .8, out, h)
                if z0 == 33:  # A light throat.
                    which[-1] = 2 if len(which) % 4 else 1
        for s in 'lr':
            arm = fig.Arm(J, s)
            for t in np.linspace(.12, 1.86, (15, 8, 3)[n]):
                spot, way = arm.spot(t)
                drop = unit(-UP - way * (way @ -UP) + .001 * ahead)
                long = 3.5 - 1.2 * abs(t - .9)
                out = unit(np.cross(way, drop))
                add(spot + drop * .75, spot + drop * (1.1 + long) + way * .5, 1.35 * (1.74 / (15, 8, 3)[n] / .124) ** .8, out, arm.share(t))
            hip, knee, foot = (J[f'{b}_{s}'] for b in ('thigh', 'calf', 'foot'))
            low, side = unit(foot - knee), unit(np.cross(foot - knee, [0, 1, 0]))
            for a in np.arange(10 // few) / (10 // few) * 2 * np.pi:
                out = np.cos(a) * side + np.sin(a) * np.cross(low, side)
                if n == 2:
                    break
                add(knee - low * .6 + out * 1.75, knee + low * 1.9 + out * 2.35, 1.35 * few ** .8, unit(out - low * .3), fig.hold((B[f'calf_{s}'], 1)))
        disc = heart + up
        flat, across = unit(np.cross(unit([.93, -.36, -.05]), UP)), unit([.93, -.36, -.05])
        flat = flat * np.sign(flat[1])
        for j, a in enumerate(np.radians(np.linspace(-158, -22, (17, 9, 6)[n]))):
            way = across * np.cos(a) + unit(UP - flat * flat[2]) * np.sin(a)
            hang = unit(way + UP * -1.2)
            add(disc + way * 5.3, disc + way * 5.6 + hang * (4.2 + .6 * (j % 2)), 1.55 * (17 / (17, 9, 6)[n]) ** .8, flat, fig.hold((SHIELD, 1)))
        for tone in range(3):
            some = [i for i, q in enumerate(which) if q == tone]
            k.levels[n].append(feathers(*(np.array(q)[some] for q in (roots, tips, wide, face_)), three[tone], [holds[i] for i in some], .05))
    # A blow from over the shoulder: the club goes back behind his head, he steps in behind the shield, and it comes down across him.
    keys = {
        'shift': {8: (-.6, -1.6, -.3), 16: (-.2, .8, -.5), 23: (.4, 3.2, -1.7), 30: (.6, 3.8, -2.4), 42: (.3, 2, -1.2), 56: (0, 0, 0)},
        'hips': {8: (-24, 0, 0), 15: (-14, 0, 0), 23: (26, 3, 0), 30: (36, 6, 0), 46: (8, 0, 0), 58: (0, 0, 0)},
        'chest': {9: (-38, -10, -6), 16: (-34, -14, -4), 23: (26, 22, 10), 30: (52, 36, 8), 42: (26, 16, 0), 54: (-4, 0, 0)},
        'head': {7: (-36, 0, 0), 20: (-42, 2, 0), 30: (-34, 10, 0), 44: (-36, 2, 0), 60: (-6, 0, 0)},
        'fr': {7: (0, 0, 0, -8, 0), 15: (0, 0, 0, 0, 12), 23: (.4, 1.4, .2, 8, 40), 33: (.4, 1.4, .2, 8, 40), 47: (0, 0, 0, 0, 0)},
        'fl': {4: (0, 0, 0, 0, 0), 10: (0, .4, 2.2, 0, -8), 16: (0, 2.7, 0, 0, 0), 40: (0, 2.7, 0, 0, 0), 47: (0, 1.3, 1.1, 0, 4), 54: (0, 0, 0, 0, 0)},
        'r': {9: (-5.4, -5.6, 5.8), 15: (-4.8, -5.4, 7.2), 19: (-3.6, .6, 9.8), 21.5: (-2.2, 6, 8.8), 23.5: (-.2, 9.4, 4.2), 26: (2.6, 9, -2.6), 30: (4.8, 6.8, -6.6),
              38: (3.6, 6.6, -6.4), 48: (-4.8, 4.4, -2.2)},
        'pr': {9: (-.9, -.1, -.4), 19: (-.9, .3, -.2), 23.5: (-.9, -.1, .1), 30: (-.8, -.5, .1), 46: (-.8, -.5, -.4)},
        'd': {9: (10, 100), 15: (8, 118), 19: (6, 84), 21.5: (2, 44), 23.5: (4, 0), 26: (20, -34), 30: (56, -46), 36: (72, -30), 44: (66, 20), 51: (40, 52)},
        'l': {8: (3, 8.4, -4.6), 16: (3.4, 8.4, -4.6), 23: (5.4, 2.6, -7), 30: (5.6, 1.4, -7.2), 46: (4, 5.6, -6)},
        'lt': {8: (-14, 0, 0), 23: (22, 4, 0), 30: (26, 6, 0), 46: (-4, 0, 0)},
    }
    k.clips['strike'] = k.perform(bar, keys)
    k.marches(bar, (-6.6, -.6, 1.6), (6, 74), (5, 4.6, -6))
    k.clips['fall'] = k.falls(bar)
    k.finish()
    k.write()


def quills(u, v):
    """Three feathers one above the other: brown, tawny and cream, each with its shaft, barbs and a pale tip."""
    which, q = np.minimum((v * 3).astype(int), 2), (v * 3) % 1 - .5
    c = np.array([EARTH, TAWNY, CREAM], float)[which] * 1.08
    c = c * (.62 + .42 * step(0, .55, u))[..., None]
    c = mix(c, np.array(CREAM) * .95, step(.74, .9, u) * (which < 2) * .6)
    barb = 1 - .13 * (np.sin(u * 95 + np.abs(q) * 16) > .25) - .28 * step(.05, .02, np.abs(q)) - .2 * step(.36, .5, np.abs(q))
    return c * barb[..., None]


BUILD = {'eagle-warrior': eagle_warrior, 'gaesatae': gaesatae, 'peltast': peltast, 'warakaq': warakaq}

if __name__ == '__main__':
    for name in sys.argv[1:] or BUILD:
        BUILD[name]()
        subprocess.run([sys.executable, str(ROOT / 'tools/art/tabletop/idle.py'), name], check=True)
