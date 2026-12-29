"""A soldier with a long gun, for muskets.py: his joints, body, clothes, hands and gun from the shapes in lofts.py, and how he moves.

From the packs at SOURCE come the stone, one painted head, the joints of trunk and legs, and their walk. Everything else is built.
Units are map units, about 4.65 cm of a man: x to his left, y ahead, z up."""
import io
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT / 'tools/art/tabletop'), str(ROOT / 'tools/art/tabletop/units')]
import idle  # noqa: E402
from idle import BONES, about, at, onto, turned  # noqa: E402
from lofts import Part, X, Y, Z, band, bent, curve, noise, raster, ridges, ring, soft, strap, tube, unit  # noqa: E402
from roll import vector  # noqa: E402

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
SHEET, FINE = (1536, 1024), 1.3  # The sheet, and how much finer than written the charts are.
B = {b: i for i, b in enumerate(BONES)}
GUN, LOCK, REST = 19, 20, 21  # The weapon, what falls on its lock when he fires, and the Musketman's forked rest.
HIT = .35
STONE = 2.77
RED, CREAM, LINEN = (124, 32, 28), (206, 186, 146), (206, 198, 176)
LEATHER, DARK, BRASS, STEEL, WALNUT = (96, 60, 35), (54, 37, 26), (184, 138, 66), (132, 130, 126), (104, 60, 33)
BARREL, SKIN = (96, 95, 95), (196, 138, 100)
BUFF, HAT, NAVY, SKY, BLACK = (186, 146, 92), (66, 50, 40), (50, 58, 78), (122, 138, 154), (44, 39, 36)


def deg(*v):
    """A rotation by so many degrees about x, then y, then z of the board. About x: + leans back; z: + turns to his right."""
    return turned(np.radians(v[2]) * Z) @ turned(np.radians(v[1]) * Y) @ turned(np.radians(v[0]) * X)


# --- From the first packs -------------------------------------------------------

class Source:
    def __init__(self, name):
        def read(file):
            return subprocess.check_output(['git', 'show', f'{SOURCE}:assets/tabletop/unit-{name}/{file}'], cwd=ROOT)
        self.list = json.loads(read('manifest.json'))
        v, f = np.frombuffer(read('mesh.v'), CORNER), np.frombuffer(read('mesh.i'), '<u2').astype(int)
        hold = np.frombuffer(read('skin.v'), 'u1').reshape(-1, 2, 4)
        self.levels = []
        for row in self.list['models'][name]['levels']:
            (a, n), (b, m) = row['corners'], row['indices']
            self.levels.append((v[a:a + n], f[b:b + m].reshape(-1, 3), hold[a:a + n]))
        poses = np.frombuffer(read('poses.f32'), '<f4').reshape(-1, self.list['bones'], 3, 4).astype(float)
        self.clip = {k: poses[c['first']:][:c['count']] for k, c in self.list['clips'].items()}
        self.paint = np.asarray(Image.open(io.BytesIO(read('paint.webp'))).convert('RGB')).astype(float)
        self.J = idle.joints(np.concatenate([self.clip['march'], self.clip['strike']]))

    def colour(self, uv):
        h, w = self.paint.shape[:2]
        x, y = np.clip(uv[..., 0] * w - .5, 0, w - 1.001), np.clip(uv[..., 1] * h - .5, 0, h - 1.001)
        i, j = x.astype(int), y.astype(int)
        s, t = (x - i)[..., None], (y - j)[..., None]
        return (self.paint[j, i] * (1 - s) + self.paint[j, i + 1] * s) * (1 - t) + (self.paint[j + 1, i] * (1 - s) + self.paint[j + 1, i + 1] * s) * t


def filled(a, ok, rounds=60):
    """Run known values out over the gaps."""
    a, ok = np.where(ok[..., None], a, 0), ok.copy()
    for _ in range(rounds):
        if ok.all():
            break
        total, many = np.zeros_like(a), np.zeros(ok.shape)
        for ax, by in ((0, 1), (0, -1), (1, 1), (1, -1)):
            near = np.roll(ok, by, ax)
            if ax == 0:
                near[0 if by == 1 else -1] = False
            total += np.roll(a, by, ax) * near[..., None]
            many += near
        grow = ~ok & (many > 0)
        a[grow] = total[grow] / many[grow, None]
        ok |= grow
    return a


class Head:
    """The painted head of the first Arquebusier as a map: how far out it goes, and its colour, by direction and height."""
    LOW, HIGH, WIDE, TALL, NOSE = -1.45, 4.6, 360, 240, 20

    def __init__(self):
        s = Source('arquebusier')
        v, f, hold = s.levels[0]
        p = v['p'].astype(float) - s.J['Head'] - [-.13, .66, 0]
        own = (hold[f][:, :, 0, 0] == B['Head']).all(1) | (hold[f][:, :, 0, 0] == B['neck_01']).all(1)
        far = np.hypot(p[:, 0], p[:, 1])
        own &= (far[f] < 2.75).all(1) & (p[f][:, :, 2] < 5).all(1) & (p[f][:, :, 2] > -1.6).all(1)
        # Only the piece that has the nose: not hat or collar.
        same = np.unique(p.round(3), axis=0, return_inverse=True)[1].ravel()
        name = np.arange(same.max() + 1)
        while True:
            low = name.copy()
            np.minimum.at(low, same[f].ravel(), np.repeat(name[same[f]].min(1), 3))
            low = low[low]
            if (low == name).all():
                break
            name = low
        a = np.arctan2(p[:, 0], p[:, 1]) - np.radians(self.NOSE)
        eye = np.argmin(np.abs(((a + np.pi) % (2 * np.pi) - np.pi)) + np.abs(p[:, 2] - 1.75) + np.abs(far - 2.6) * .3 + 9 * ~np.isin(np.arange(len(p)), f[own]))
        f = f[(name[same[f]] == name[same[eye]]).all(1)]
        a = ((a + np.pi) % (2 * np.pi) - np.pi)[f]
        a = np.where((a.max(1) - a.min(1) > np.pi)[:, None] & (a < 0), a + 2 * np.pi, a)
        q, uv = [], []
        for shift in (0, -2 * np.pi):
            q.append(np.stack([(a + shift + np.pi) / (2 * np.pi) * self.WIDE, (p[f][:, :, 2] - self.LOW) / (self.HIGH - self.LOW) * self.TALL, far[f]], -1))
            uv.append(v['uv'][f] / 65535.)
        q, uv = np.concatenate(q).reshape(-1, 3), np.concatenate(uv).reshape(-1, 2)
        faces = np.arange(len(q)).reshape(-1, 3)
        deep, face, st = raster(q, faces, self.WIDE, self.TALL)
        ok = face >= 0
        w = np.c_[1 - st[ok].sum(1), st[ok]]
        out = np.zeros((*ok.shape, 4))
        out[ok] = np.c_[s.colour(np.einsum('ij,ijk->ik', w, uv[faces[face[ok]]])), deep[ok]]
        self.map = filled(out, ok)
        r = self.map[..., 3]
        for _ in range(2):
            r = (np.roll(r, 1, 1) + 2 * r + np.roll(r, -1, 1)) / 4
            r[1:-1] = (r[:-2] + 2 * r[1:-1] + r[2:]) / 4
        self.map[..., 3] = r

    def look(self, u, v):
        """Colour and distance at a share of the way round (the nose at a half) and up."""
        x, y = (np.asarray(u) % 1) * self.WIDE - .5, np.clip(np.asarray(v) * self.TALL - .5, 0, self.TALL - 1.001)
        i, j = np.floor(x).astype(int), y.astype(int)
        s, t = (x - i)[..., None], (y - j)[..., None]
        a, b = i % self.WIDE, (i + 1) % self.WIDE
        m = self.map
        return (m[j, a] * (1 - s) + m[j, b] * s) * (1 - t) + (m[j + 1, a] * (1 - s) + m[j + 1, b] * s) * t


# --- A man ----------------------------------------------------------------------

class Man:
    """Joints, and the shapes that all three share. Subclasses say what they wear and carry, and how they move."""
    hips = None  # Half width and half depth of the trunk by height, set by each.

    def __init__(self):
        self.source = Source(self.name)
        self.J = {k: v.copy() for k, v in self.source.J.items()}
        self.parts = []
        J = self.J
        self.turn_hips, self.turn_chest = idle.yaw(J, 'thigh_l', 'thigh_r'), idle.yaw(J, 'upperarm_l', 'upperarm_r')
        self.long = (6.1, 5.5)  # Upper arm and forearm.
        self.stand()
        self.dress()

    # Where the hands are on a weapon: middle of what they grip, along it, and the side on which the palm lies.
    def arms(self, **hands):
        """Bend the standing arms to the hands. `hands[s]` is a hand's frame (3 by 4: palm, along, fingers; then the middle of the grip),
        and the way its elbow points."""
        self.hand = {}
        for s, (frame, pole, tilt) in hands.items():
            self.hand[s] = frame, tilt
            wrist = at(frame, self.wrist(tilt))
            a = self.J[f'upperarm_{s}']
            self.J[f'lowerarm_{s}'], self.J[f'hand_{s}'] = self.bend(a, wrist, pole)

    @staticmethod
    def wrist(tilt):
        """The wrist in a hand's own frame. `tilt` is how far the forearm leans along the weapon, in degrees."""
        t = np.radians(tilt)
        return np.array([1.02, 0, 0]) + 1.75 * np.array([0, -np.sin(t), -np.cos(t)])

    def bend(self, a, goal, pole):
        one, two = self.long
        d = goal - a
        far = np.linalg.norm(d)
        if far > (one + two) * .998:
            goal, far = a + d / far * (one + two) * .998, (one + two) * .998
        along = unit(d)
        side = unit(np.asarray(pole, float) - along * (along @ pole))
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        return a + along * x + side * np.sqrt(max(one ** 2 - x ** 2, 0)), goal

    def add(self, name, surf, cuts, size, *a, **k):
        self.parts.append(Part(name, surf, cuts, tuple(round(n * FINE) for n in size), *a, **k))

    # Shares of the bones.
    def trunk(self, p, u=None, v=None):
        J, z = self.J, p[..., 2]
        names = ['pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck_01']
        high = [J['spine_01'][2] - .9, J['spine_02'][2] - .4, J['spine_03'][2], J['neck_01'][2] + .3]
        up = [soft(z, h - w, h + w) for h, w in zip(high, (.9, 1, 1.3, .7))]
        out, rest = {}, np.ones(z.shape)
        for name, share in zip(names[::-1], up[::-1]):
            out[B[name]] = rest * share
            rest = rest * (1 - share)
        out[B['pelvis']] = rest
        return out

    def drape(self, p, u=None, v=None, much=.8, start=1.5, over=7.):
        """A skirt: it hangs from the hips and each thigh pushes its own half."""
        J = self.J
        top = J['thigh_l'][2] + start
        down = soft(top - p[..., 2], 0, over) * much
        middle = (J['thigh_l'] + J['thigh_r']) / 2
        side = (p - middle) @ (self.turn_hips @ X)
        left = soft(side, -1.6, 1.6)
        return {B['pelvis']: 1 - down, B['thigh_l']: down * left, B['thigh_r']: down * (1 - left)}

    def only(self, bone):
        return lambda p, u, v: {B.get(bone, bone): np.ones(len(p))}

    # The trunk as a stack of rounded rings.
    def body(self, table, cuts=((22, 13), (12, 7), (8, 5)), size=(300, 176), relief=None, paint=None, gloss=8):
        """`table` has rows of height, half width, half depth ahead, half depth behind."""
        J = self.J
        t = np.array(table, float)
        spine = np.array([J[k] for k in ('pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck_01', 'Head')])
        spine[0] = (J['thigh_l'] + J['thigh_r']) / 2
        middle = curve(spine[:, 2], spine[:, :2])
        turns = [np.arctan2(m[1, 0], m[0, 0]) for m in (self.turn_hips, self.turn_chest)]
        shape = curve(np.linspace(0, 1, len(t)), t)

        def surf(u, v):
            s = shape(v)
            z = s[..., 0]
            a = turns[0] + (turns[1] - turns[0]) * soft(z, J['pelvis'][2] + 2, J['upperarm_l'][2])
            x, y = ring(u - .25, s[..., 1], 1, 2.3)
            y = np.where(y > 0, y * s[..., 2], y * s[..., 3])
            m = middle(z)
            return np.stack([m[..., 0] + np.cos(a) * -x - np.sin(a) * y, m[..., 1] + np.sin(a) * -x + np.cos(a) * y, z], -1)
        self.trunk_at = surf
        self.add('body', surf, cuts, size, self.trunk, paint, relief=relief, gloss=gloss)
        return surf

    def cloud(self, *surfs):
        """Many places on some surfaces, for `around`."""
        u, v = np.meshgrid(np.linspace(0, 1, 160), np.linspace(0, 1, 120))
        return np.concatenate([s(u, v).reshape(-1, 3) for s in surfs])

    def sleeve(self, s, radii, paint, relief=None, size=(120, 170), cuts=((13, 14), (8, 8), (5, 5)), cap=1.9, gloss=8, first=0., upto=1., name='sleeve'):
        """`radii` by the share of the way from shoulder to wrist: how thick the sleeve is."""
        J = self.J
        a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
        line, elbow = bent(a, b, c)
        inward = unit((J['neck_01'] - a) * [1, 1, .1])
        line = np.concatenate([[a + inward * 1.2 + [0, 0, .15]], line])
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
        extra = far[1] / far[-1]
        thick = curve(*np.array(radii, float).T)
        normal = np.cross(b - a, c - b)
        normal = unit(normal)

        def share(v):
            return first + (upto - first) * v

        def across(u, v):
            t = (share(v) - extra) / (1 - extra)
            r = thick(np.clip(t, 0, 1)) * np.where(share(v) < extra, np.sqrt(np.clip(1 - ((extra - share(v)) / extra * .97) ** 2, 0, 1)), 1)
            return ring(u, r * .97, r)
        pipe, top = tube(line, across, share, normal), a[2] + .45

        def surf(u, v):  # The seam sits on the shoulder and does not stand up beside it.
            p = pipe(u, v)
            over = np.maximum(p[..., 2] - top, 0)
            return p - Z * (over * over / (over + .6) * .8)[..., None]
        middle = extra + elbow * (1 - extra)
        whole = pipe.length

        def hold(p, u, v):
            d = (share(v) - middle) * whole
            low = soft(d, -1.7, 1.7)
            chest = (1 - soft(share(v) * whole, .2, 2.2)) * .75
            return {B['spine_03']: chest, B[f'upperarm_{s}']: (1 - chest) * (1 - low), B[f'lowerarm_{s}']: (1 - chest) * low}
        near = np.unique(np.r_[0, extra * .55, extra * 1.3, np.linspace(extra + .14, middle - .1, 3), middle + np.array([-.055, 0, .055]),
                               np.linspace(middle + .13, .965, max(cuts[0][1] - 10, 2)), 1])
        mid = np.r_[0, extra * 1.1, (extra + middle) / 2, middle - .05, middle + .06, (middle + 1.1) / 2, 1]
        low = np.r_[0, extra * 1.2, middle, 1]
        if first == 0 and upto == 1:
            cuts = tuple((n, k) for (n, _), k in zip(cuts, (near, mid, low)))
        # Higher than 1 at the elbow, for folds.
        bend = np.clip(np.linalg.norm(unit(b - a) - unit(c - b)), 0, 1.4)

        def folds(u, v, p):
            d = (share(v) - middle) * whole
            inside = .5 - .5 * np.cos(2 * np.pi * (u - .75))
            f = .16 * bend * np.exp(-(d / 2.) ** 2) * (np.sin(d * 4.2 + 2.5 * np.cos(2 * np.pi * u)) * (.35 + .65 * inside))
            f = f + .11 * ridges(p, (1.7, 1.7, 1.1), 3 if s == 'l' else 4) * soft(share(v), .08, .3)
            f = f + .12 * np.exp(-((share(v) - .97) * whole / 1.1) ** 2) * np.sin(2 * np.pi * u * 6 + 3 * noise(p, 2., 2))
            return f + (0 if relief is None else relief(u, share(v), p))
        self.add(f'{name}-{s}', surf, cuts, size, hold, paint, relief=folds, gloss=gloss, group=f'arm-{s}', deep=.45)
        return surf

    def cuff(self, s, radii, paint, first=.8, upto=1., size=(96, 34), cuts=((13, 3), (8, 2), None), relief=None, name='cuff', turned_back=False):
        """A piece round the end of the forearm. `radii` along it; with `turned_back` it closes over its own end."""
        J = self.J
        b, c = J[f'lowerarm_{s}'], J[f'hand_{s}']
        r = np.array(radii, float)
        thick, place = curve(np.linspace(0, 1, len(r)), r[:, 1]), curve(np.linspace(0, 1, len(r)), r[:, 0])
        d = c - b
        side = unit(np.cross(d, J[f'upperarm_{s}'] - b))
        up = np.cross(unit(d), side)

        def surf(u, v):
            x, y = ring(u, thick(v))
            return b + d * place(v)[..., None] + side * x[..., None] + up * y[..., None]
        self.add(f'{name}-{s}', surf, cuts, size, self.only(f'lowerarm_{s}'), paint, relief=relief, group=f'arm-{s}', deep=.6)

    def leg(self, s, name, first, upto, radii, paint, cuts, size, relief=None, joint='thigh', gloss=8, out=(0, 0)):
        """A piece round a leg, from a share of the way from hip to ankle to another. Radii by the same share; the hip lies at 0."""
        J = self.J
        a, b, c = (J[f'{n}_{s}'].copy() for n in ('thigh', 'calf', 'foot'))
        a, c = a + [0, 0, 1.2], c - [0, 0, .5]
        line, knee = bent(a, b, c, 2.2, .3)
        thick = curve(*np.array(radii, float).T)
        away = self.turn_hips @ X * (1 if s == 'l' else -1)

        def share(v):
            return first + (upto - first) * v

        def across(u, v):
            r = thick(share(v))
            r = r if r.ndim == u.ndim else r
            x, y = ring(u, r)
            return x + out[0] * (1 - soft(share(v), first, knee)), y
        surf = tube(line, across, share, away)
        whole = surf.length

        def hold(p, u, v):
            d = share(v) * whole
            hip, low = 1 - soft(d, -.5, 2.6), soft(d - knee * whole, -1.9, 1.9)
            foot = soft(d, whole - 1.0, whole + .4) * .6
            return {B['pelvis']: hip * .7, B[f'thigh_{s}']: (1 - hip * .7) * (1 - low), B[f'calf_{s}']: (1 - hip * .7) * low * (1 - foot),
                    B[f'foot_{s}']: (1 - hip * .7) * low * foot}
        self.add(f'{name}-{s}', surf, cuts, size, hold, paint, relief=relief, gloss=gloss)
        return surf, knee

    def shoe(self, s, paint, high=2.35, wide=1.12, long=5.6, toe=1., cuts=((11, np.array([0, .025, .2, .36, .52, .72, .88, .97, 1])), (8, np.array([0, .03, .36, .6, .92, 1])), (6, np.array([0, .4, 1]))), size=(110, 84), lead=1.35):
        """A shoe along the foot: a row of low arches from heel to toe, standing on the stone."""
        J = self.J
        v, _, hold = self.source.levels[0]
        own = (hold[:, 0, 0] == B[f'foot_{s}']) & (hold[:, 1, 0] > 230) & (v['p'][:, 2] < 4.2)
        q = v['p'][own][:, :2].astype(float)
        ankle = J[f'foot_{s}'][:2]
        d = np.linalg.svd(q - q.mean(0), full_matrices=False)[2][0]
        d = d if d @ (q.mean(0) - ankle) > 0 else -d
        self.foot_way = getattr(self, 'foot_way', {}) | {s: np.r_[d, 0]}
        ahead, aside = np.r_[d, 0], np.cross(Z, np.r_[d, 0])
        heel = np.r_[ankle, STONE] - ahead * lead
        w = curve([0, .025, .1, .25, .5, .72, .9, .97, 1], np.array([.02, .6, .8, .84, .86, 1., .8, .5 * toe, .02]) * wide)
        h = curve([0, .025, .08, .2, .36, .52, .7, .88, .97, 1], np.array([.5, 1.75, 2.1, high, high, 1.75, 1.25, .95, .6, .05]))

        def surf(u, v):
            a = 2 * np.pi * (u - .25)
            x, z = np.cos(a), np.sin(a)
            ww, hh = w(v), h(v)
            z = np.where(z > 0, np.abs(z) ** .8 * hh, 0)
            x = np.sign(x) * np.abs(x) ** .75 * ww * np.where(a % (2 * np.pi) > np.pi, 1.0, 1)
            x = x * (1 - .32 * soft(z, .8, high) * soft(-v, -.5, -.3))
            return heel + ahead * (v * long)[..., None] + aside * x[..., None] + Z * (z + .03)[..., None]
        self.add(f'shoe-{s}', surf, cuts, size, self.only(f'foot_{s}'), paint, gloss=30)

    def hands(self, r=(.5, .5), curl=((-20, 205), (-20, 205)), trigger=False, colour=SKIN, thumbs=((60, 150), (60, 150))):
        for s, grip, turn, thumb in zip('rl', r, curl, thumbs):
            self.fist(s, grip, turn, trigger and s == 'r', colour, thumb)

    def fist(self, s, r, curl, trigger, colour, thumb):
        """A hand closed on something of radius r along the second axis of its frame. The first axis points to the back of the hand, the
        third from the wrist to the knuckles; fingers go round by degrees from the one towards the other."""
        frame, tilt = self.hand[s]
        way = 1  # Both thumbs are at the muzzle's end.
        hold = self.only(f'hand_{s}')
        out = lambda p: frame[:, 3] + p @ frame[:, :3].T  # noqa: E731
        w = self.wrist(tilt)

        def skin(t):
            t.put(1, colour)
            t.shade(1, 1 + .07 * noise(t.p, .5, 9))

        def palm_paint(t):
            skin(t)
            for k in range(3):  # Between the fingers, on the back of the hand.
                t.shade(soft(t.v, .62, .9) * band(np.abs(t.u - (.5 + (k - 1) * .105 * way)), -1, .012, .02), .72)
            t.shade(soft(t.v, .72, .8) * (1 - soft(t.v, .86, .95)), 1.10)
        knuckle = np.radians(curl[0] + 28)
        far = r + .42
        line = [w + unit(w - [r + .4, 0, 0]) * 1.1, w, np.array([far + .1, w[1] * .45, -.45]), np.array([np.cos(knuckle) * far, 0, np.sin(knuckle) * far])]
        wide, deep = curve([0, .25, .6, .9, 1], [.06, .62, .95, 1.02, .55]), curve([0, .25, .6, .9, 1], [.06, .5, .46, .4, .16])
        palm = tube([out(np.array(k)) for k in line], lambda u, v: ring(u, deep(v), wide(v), 2.6), lambda v: v, frame[:, 0], 60)
        self.add(f'palm-{s}', palm, ((8, np.array([0, .08, .3, .55, .85, 1])), (6, np.array([0, .12, .6, 1])), (5, np.array([0, .5, 1]))), (56, 44), hold, palm_paint, group='hand', gloss=22)

        def finger(name, along, a, b, r0, fat, cuts, size, wide=None, extra=0.):
            t = np.radians(np.linspace(a, b, 9))
            path = np.stack([np.cos(t) * r0, along + extra * np.linspace(0, 1, 9) ** 1.2, np.sin(t) * r0], 1)
            thick = curve([0, .5, .86, 1], [fat, fat * .97, fat * .8, fat * .3])

            def across(u, v):
                q = thick(v)
                return ring(u, q, q if wide is None else np.where(v > .97, wide * .8, wide), 2 if wide is None else 3.)
            surf = tube([out(k) for k in path], across, lambda v: v, frame[:, :3] @ np.array([np.cos(t[0]), 0, np.sin(t[0])]), 60)

            def paint(t):
                skin(t)
                for k in (.38, .7):  # Joints.
                    t.shade(band(t.v, k - .03, k + .03, .04), .86)
                    t.shade(band(t.v, k - .16, k - .05, .08), 1.07)
                if wide is not None:
                    q = np.cos(2 * np.pi * (t.u - .25))
                    for k in (-.5, 0, .5):
                        t.shade(band(q, k - .05, k + .05, .06), .55)
            self.add(f'{name}-{s}', surf, cuts, size, hold, paint, group='hand', gloss=22)
        for k in range(4):
            along = way * (.72 - k * .48)
            a, b = curl
            if k == 0 and trigger:  # The forefinger lies along the lock, to the trigger.
                finger('finger0', along, a + 10, b - 95, r + .36, .23, ((6, 6), None, None), (26, 40), extra=way * .9)
                continue
            finger(f'finger{k}', along, a + (k == 3) * 6, b - (k == 3) * 14, r + .25, .255 - .025 * (k == 3), ((6, 6), None, None), (26, 44))
        finger('fingers', 0., curl[0], curl[1], r + .25, .23, (None, (6, 4), (4, 3)), (48, 44), wide=.98)
        a, b = thumb
        finger('thumb', way * 1.0, -a, -b, r + .28, .28, ((6, 5), (4, 3), None), (26, 34), extra=-way * .25)

    # Straps and belts.
    def band_round(self, name, line, wide, paint, cuts=((5, 26), (4, 14), (4, 9)), size=(30, 260), first=0., last=1., thick=.13, hold=None, gloss=24):
        shape = strap(line, wide, thick, first, last)
        n = tuple(c and (c[0], c[1] + 1) for c in cuts)
        # Four sides are enough: out, two edges and in.
        self.add(name, shape, tuple(c and (np.linspace(0, 1, 5) + .125, c[1]) for c in n), size, hold or self.trunk, paint, gloss=gloss)

    # What he has on his head.
    def face(self, yaw, up, paint, hair=None):
        """`yaw` is how far to his left he looks as he stands, `up` how far he lifts his chin."""
        J, h = self.J['Head'], Head()
        self.look = deg(up, 0, -yaw)
        self.head_at = lambda q: J + np.asarray(q) @ self.look.T
        out = np.array([0, -4, -8, -13, -20, -28, -38, -52, -72, -100, -140])
        us = .5 + np.r_[-180, out[::-1], -out[1:], 180] / 360
        vs = (np.r_[-1.45, -.7, 0., .35, .7, 1.05, 1.3, 1.5, 1.75, 2.1, 2.45, 2.7, 3.0, 3.25, 3.6, 4.1] - h.LOW) / (h.HIGH - h.LOW)

        def surf(u, v):
            r = h.look(u, v)[..., 3]
            r = np.where(v > .9, r * np.sqrt(np.clip(1 - ((v - .9) / .1) ** 2, 0, 1)), r)
            r = r * (.8 + .2 * soft(h.LOW + v * (h.HIGH - h.LOW), -1.3, -.4))
            a = 2 * np.pi * (u - .5)
            q = np.stack([np.sin(a) * r, .55 + np.cos(a) * r, h.LOW + v * (h.HIGH - h.LOW)], -1)
            return self.head_at(q)

        def skin(t):
            t.put(1, h.look(t.u, t.v)[..., :3] * [1.15, 1.12, 1.10])
            t.z, t.a = h.LOW + t.v * (h.HIGH - h.LOW), (t.u - .5) * 360
            t.old = t.c.copy()
            near = (t.z > 1.95) & (t.z < 2.25) & (np.abs(t.a) > 32) & (np.abs(t.a) < 60)
            t.skin = t.c[near].mean(0) * 1.04  # His own cheeks, for where a beard goes.
            features(t)
            paint(t)

        def hold(p, u, v):
            s = soft(h.LOW + v * (h.HIGH - h.LOW), -.6, .9)
            return {B['neck_01']: 1 - s, B['Head']: s}
        self.add('head', surf, ((us, np.r_[vs, 1]), (.5 + np.r_[-180, -110, -65, -35, -14, 0, 14, 35, 65, 110, 180] / 360, (np.r_[-1.4, 0, .7, 1.4, 1.8, 2.5, 3.1, 3.7] + 1.45) / 6.05),
                                (.5 + np.r_[-180, -100, -45, 0, 45, 100, 180] / 360, (np.r_[-1.4, .5, 1.7, 2.7, 3.7] + 1.45) / 6.05)),
                 (250, 160), hold, skin, gloss=16)

    def on_head(self, name, surf, cuts, size, paint, **k):
        self.add(name, lambda u, v: self.head_at(surf(u, v)), cuts, size, self.only('Head'), paint, **k)


def features(t):
    """Eyes, brows and mouth, drawn again where the first painting is blurred. Degrees from the nose, and height over the head's joint."""
    a, z = t.a, t.z
    for side in (-1, 1):
        x, y = (a - side * 24.5) / 8.2, (z - 2.60) / .19
        eye = x * x + y * y
        t.put((1 - soft(((a - side * 24) / 15) ** 2 + ((z - 2.66) / .5) ** 2, .4, 1.3)) * .6, (140, 88, 62))
        t.put(1 - soft(eye, .75, 1.1), (178, 158, 138))
        t.put(1 - soft(((a - side * 23.5) / 4.3) ** 2 + ((z - 2.63) / .23) ** 2, .7, 1.2), (44, 30, 22))
        t.put(band(z - 2.62 - .17 * np.sqrt(np.clip(1 - x * x, 0, 1)), -.05, .13, .06) * (np.abs(x) < 1.15), (58, 36, 26))
        brow = 3.17 + .10 * np.clip(1 - np.abs(a * side - 27) / 16, -1, 1)
        t.put(band(z, brow - .12, brow + .12, .10) * band(a * side, 9, 42, 5), t.hair if hasattr(t, 'hair') else (52, 36, 26))


# --- Guns -----------------------------------------------------------------------

class Gun:
    """A long gun in its own frame: x to its right, y from butt to muzzle, z up; 0 is the line of the bore at the butt. `top`, `low` and
    `half` are the stock by its length: its upper and lower edge and half its width."""

    def __init__(self, man, frame, length, breech, muzzle, top, low, half, fore, barrel, wood, paint, octagon=.0):
        self.man, self.frame, self.length = man, frame, length
        self.top, self.low, self.half = curve(*np.array(top, float).T), curve(*np.array(low, float).T), curve(*np.array(half, float).T)
        self.fore, self.breech, self.barrel = fore, breech, curve(*np.array(barrel, float).T)
        only = man.only(GUN)
        out = self.out

        def stock(u, v):
            y = np.maximum(v - .02, 0) / .98 * fore
            a, b = self.top(y), self.low(y)
            shut = np.sqrt(np.clip(1 - np.clip((v - .985) / .015, 0, 1) ** 2, .02, 1)) * np.clip(v / .02, .02, 1)
            x, z = ring(u, self.half(y) * shut, (a - b) / 2 * shut, 3.2)
            return out(np.stack([x, y, (a + b) / 2 + z], -1))
        rows = np.array(sorted({0, .02, *(.02 + .98 * np.array(top)[1:-1, 0] / fore), *np.linspace(.02 + .98 * breech / fore, .985, 5), 1}))
        man.add('stock', stock, ((8, rows), (6, np.r_[0, .02, rows[3:-1:2], 1]), (4, np.r_[0, .02, rows[4], breech / fore, 1])), (64, 400), only, wood, group='gun', gloss=40)

        def bore(u, v):
            y = breech - .3 + np.minimum(v / .97, 1) * (muzzle - breech + .3)
            r = self.barrel(y) * np.interp(v, [0, .97, .98, 1], [1, 1, .6, .02])
            y = y - 1.2 * np.clip((v - .98) / .02, 0, 1)
            x, z = ring(u, r)
            return out(np.stack([x, y, z], -1))
        man.add('barrel', bore, ((8, np.r_[0, .3, .6, .9, .97, .98, 1]), (6, np.r_[0, .5, .97, 1]), (4, np.r_[0, .97, 1])), (40, 380), only, lambda t: (paint(t), t.put(soft(t.v, .974, .982), (16, 14, 13))), group='gun', gloss=130)

    def out(self, p):
        return self.frame[:, 3] + np.asarray(p) @ self.frame[:, :3].T

    def rod(self, name, path, r, paint, cuts=((5, 7), (4, 4), None), size=(20, 60), start=X, bone=GUN, gloss=90, square=2., fat=None):
        """Something thin along a line in the gun's frame."""
        fat = r if fat is None else fat
        end = lambda v: np.where((v < .001) | (v > .999), .35, 1)  # noqa: E731
        surf = tube([self.out(np.array(k, float)) for k in path], lambda u, v: ring(u, r * end(v), fat * end(v), square), lambda v: v, self.frame[:, :3] @ np.asarray(start, float), 90)
        self.man.add(name, surf, tuple(c and (c[0], np.r_[0, np.linspace(.002, .998, c[1]), 1] if c[1] > 3 else c[1]) for c in cuts), size, self.man.only(bone), paint, group='gun', gloss=gloss)

    def plate(self, name, path, high, thick, paint, x, cuts=((6, 6), (4, 4), None), size=(40, 60)):
        """A flat plate on the right side, along a line in (y, z), `high` by its length."""
        up = curve(np.linspace(0, 1, len(high)), high)
        surf = tube([self.out([x, *k]) for k in path], lambda u, v: ring(u, thick, up(v), 4.), lambda v: v, self.frame[:, 0], 60)
        self.man.add(name, surf, cuts, size, self.man.only(GUN), paint, group='gun', gloss=120)

    def ferrule(self, name, y, wide, paint, size=(48, 12), grow=.07, cuts=((8, 4), (6, 4), None)):
        """A band round barrel and stock."""
        a = float(self.barrel(y))
        z0, z1 = float(self.low(y)) - grow, a + grow
        half = max(float(self.half(y)), a) + grow

        def surf(u, v):
            k = np.interp(v, [0, .02, .98, 1], [.9, 1, 1, .9])
            x, z = ring(u, half * k, (z1 - z0) / 2 * k, 2.8)
            return self.out(np.stack([x, y + (v - .5) * wide, (z0 + z1) / 2 + z], -1))
        self.man.add(name, surf, tuple(c and (c[0], np.array([0, .02, .98, 1])) for c in cuts), size, self.man.only(GUN), paint, group='gun', gloss=140)


def frame(place, way, up=Z):
    """A gun's place: its right, its muzzle, its top, and where its butt is."""
    y = unit(way)
    z = unit(np.asarray(up, float) - y * (y @ up))
    return np.c_[np.cross(z, y), y, z, place]


def grip(gun, y, z, back, s):
    """A hand's frame on a gun's frame: at y along it and z over the bore. `back` is the way the back of the hand looks, in degrees round
    the gun from its top to its right. A right hand's fingers go on that way round, a left hand's the other."""
    a = np.radians(back)
    palm = gun[:, 2] * np.cos(a) + gun[:, 0] * np.sin(a)
    turn = gun[:, 2] * -np.sin(a) + gun[:, 0] * np.cos(a)
    return np.c_[palm, gun[:, 1], turn * (1 if s == 'r' else -1), gun[:, 3] + gun[:, 1] * y + gun[:, 2] * z]


def plain(colour, *more):
    """Paint one colour, then a few more on some share of the texels."""
    def paint(t):
        t.put(1, colour)
        t.shade(1, 1 + .05 * noise(t.p, .9, 11))
        for rule in more:
            rule(t)
    return paint


def metal(colour, scratch=.10):
    def paint(t):
        t.put(1, colour)
        t.shade(1, 1 + scratch * noise(t.p, .45, 12) + .06 * noise(t.p, 2.5, 13))
    return paint


def walnut(y, colour=WALNUT):
    """Grain along the stock: `y` is the way it runs."""
    def paint(t):
        along = t.p @ y
        side = t.p - along[..., None] * y
        g = noise(np.concatenate([side[..., :2] * 5, (along * .35 + side[..., 2] * 5)[..., None]], -1), 1., 14)
        t.put(1, colour)
        t.shade(1, 1 + .16 * g + .08 * np.sin(14 * g + along * .7))
        t.shade(band(t.v, .018, .026, .008), .7)
    return paint



# --- Movement -------------------------------------------------------------------

def inverse(f):
    return np.c_[f[:, :3].T, -f[:, :3].T @ f[:, 3]]


def times(a, b):
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def halfway(a, b, t):
    """A rotation on the way from one to another."""
    return turned(vector(b @ a.T) * t) @ a


class Track:
    """Values by the time of a clip, smooth between keys: {name: {time: value}}."""

    def __init__(self, **keys):
        self.lines = {k: curve(list(v), [np.atleast_1d(np.asarray(x, float)) for x in v.values()]) if len(v) > 1 else (lambda t, x=v: np.atleast_1d(np.asarray(next(iter(x.values())), float)))
                      for k, v in keys.items()}

    def __call__(self, name, t):
        return self.lines[name](t)


def posed(man, trunk=None, hips=(0, 0, 0), turn=(0, 0, 0), spine=(0, 0, 0), head=(0, 0, 0), gun=None, hands=None, poles=None, lock=0., rest=None,
          feet=None, knees=None):
    """One row of poses. Shifts are in map units and turns in degrees, as `deg` takes them. `hands` are frames in space."""
    J, m = man.J, {'base': np.eye(3, 4)}
    if trunk is None:
        m['pelvis'] = about(deg(*turn), J['pelvis'], J['pelvis'] + hips)
        for b, share in (('spine_01', .25), ('spine_02', .35), ('spine_03', .4)):
            on = m[idle.PARENT[b]]
            m[b] = about(on[:, :3] @ deg(*np.multiply(spine, share)), J[b], at(on, J[b]))
        for s in 'lr':
            foot = np.eye(3, 4) if not feet else feet[s]
            m[f'foot_{s}'] = foot
            m |= limb(m['pelvis'], J, ('thigh', 'calf', 'foot'), s, foot, None if not knees else knees[s], man)
    else:
        m |= trunk
    chest = m['spine_03']
    gaze = deg(*head)
    neck = halfway(chest[:, :3], gaze, .5)
    m['neck_01'] = about(neck, J['neck_01'], at(chest, J['neck_01']))
    m['Head'] = about(gaze, J['Head'], at(m['neck_01'], J['Head']))
    for s in 'lr':
        f = hands[s]
        m[f'hand_{s}'] = times(f, inverse(man.hand[s][0]))
        m |= limb(chest, J, ('upperarm', 'lowerarm', 'hand'), s, m[f'hand_{s}'], poles[s], man)
    out = np.tile(np.eye(3, 4), (man.bones, 1, 1))
    for b, row in m.items():
        out[B[b]] = row
    out[GUN] = times(gun, inverse(man.gun))
    out[LOCK] = times(out[GUN], about(turned(np.radians(lock) * man.pin[1]), man.pin[0], man.pin[0]))
    if rest is not None:
        out[REST] = times(rest, inverse(man.fork))
    return out


def limb(root, J, names, s, end, pole, man):
    """Two bones from a joint on `root` to one on `end`, bent towards `pole`, or as they stand."""
    a, b, c = (f'{n}_{s}' for n in names)
    start, goal = at(root, J[a]), at(end, J[c])
    one, two = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b])
    d = goal - start
    far = np.linalg.norm(d)
    out = {}
    if far > (one + two) * .9985:  # Out of reach: what it holds comes along.
        man.short = max(getattr(man, 'short', 0), far - (one + two) * .9985)
        goal = start + d / far * (one + two) * .9985
        out[c] = np.c_[end[:, :3], end[:, 3] + goal - at(end, J[c])]
        far = (one + two) * .9985
    along = unit(goal - start)
    pole = root[:, :3] @ (J[b] - J[a]) if pole is None else np.asarray(pole, float)
    side = unit(pole - along * (along @ pole))
    x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
    knee = start + along * x + side * np.sqrt(max(one ** 2 - x ** 2, 0))
    old, new = unit(np.cross(J[b] - J[a], J[c] - J[b])), unit(np.cross(knee - start, goal - knee))

    def turn(p, q):
        p, q = unit(p), unit(q)
        return np.c_[q, new, np.cross(q, new)] @ np.c_[p, old, np.cross(p, old)].T
    upper, lower = turn(J[b] - J[a], knee - start), turn(J[c] - J[b], goal - knee)
    if names[0] == 'upperarm':  # A forearm rolls along with its hand, a part of the way.
        r, way = end[:, :3] @ lower.T, unit(goal - knee)
        roll = np.arctan2(np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) @ way, 1 + np.trace(r)) * 2
        man.roll = max(getattr(man, 'roll', 0), abs(np.degrees(roll)))
        lower = turned(way * roll * .4) @ lower
    return out | {a: about(upper, J[a], start), b: about(lower, J[b], knee)}
