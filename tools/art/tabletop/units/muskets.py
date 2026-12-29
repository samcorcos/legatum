"""Build the 3D map's Arquebusier, Musketman and Rifleman.

    python3 tools/art/tabletop/units/muskets.py [unit ...] [--out DIR]     (then, for the packs in the repository, roll.py and idle.py)

It needs NumPy, Pillow and the repository's history, and nothing else. lofts.py has the shapes and soldier.py what the three men share.
What each man wears and carries was checked against the sources in muskets.md. NumPy 1.26.4 and Pillow 10.2 give the committed bytes."""
from pathlib import Path
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lofts import GUTTER, Part, X, Y, Z, around, assemble, band, curve, noise, raster, ridges, ring, shelves, soft, tube, unit  # noqa: E402
from soldier import (B, REST, BARREL, BLACK, BRASS, BUFF, CREAM, DARK, HAT, HIT, LEATHER, LINEN, NAVY, RED, ROOT, SHEET, SKIN, SKY, STEEL, STONE,  # noqa: E402
                     WALNUT, Gun, Man, Track, about, at, deg, filled, frame, grip, halfway, inverse, metal, plain, posed, times, turned, vector, walnut)
from pack import pack  # noqa: E402


def stripes(t, turn, count, cream, off=0., a=RED, b=CREAM):
    """Cloth in panes, with a dark seam at each edge."""
    k = (turn * count + off) % 1
    d = np.abs(k - .5)
    t.put(1, a)
    t.put(1 - soft(d, cream / 2 - .03, cream / 2 + .03), b)
    t.shade(band(d, cream / 2 - .025, cream / 2 + .055, .05), .66)


def panes(count, high=.10, off=0.):
    """Panes of cloth stand up a little from the seams between them."""
    return lambda u, v, p: high * np.abs(np.sin(np.pi * (u * count + off))) ** .7


def lace(t):
    t.put(1, LINEN)
    t.shade(1, 1 + .10 * np.sin(2 * np.pi * t.u * 14))


def leather(colour=LEATHER, stitch=True):
    def paint(t):
        t.put(1, colour)
        t.shade(1, 1 + .10 * noise(t.p, .7, 15))
        q = np.abs(np.cos(2 * np.pi * t.u))
        t.shade(band(q, .93, 1.1, .05), .7)
        if stitch:
            t.shade(band(q, .70, .78, .04) * (np.sin(t.v * 700) > 0), 1.25)
    return paint


def boots(colour, sole=.55, strap_=True):
    def paint(t):
        z = t.p[..., 2] - STONE
        t.put(1, colour)
        t.shade(1, 1 + .12 * noise(t.p, .8, 16) + .10 * soft(z, .8, 1.6))
        t.shade(1 - soft(z, sole - .08, sole + .02), .42)
        t.shade(band(z, sole, sole + .10, .05), 1.25)
        if strap_:
            t.shade(band(t.v, .40, .50, .02), .72), t.put(band(t.v, .43, .47, .02) * band(np.abs(t.u - .5), -1, .04, .02), BRASS)
    return paint


def angles(r):
    """The three turns that `deg` takes for a rotation, as an axis times its angle would not do."""
    # deg(x, y, z) = Rz Ry Rx.
    y = np.arcsin(np.clip(-r[2, 0], -1, 1))
    return np.array([np.arctan2(r[2, 1], r[2, 2]), y, np.arctan2(r[1, 0], r[0, 0])])


def about_hips(man, k, t):
    return about(deg(*k('turn', t)), man.J['pelvis'], man.J['pelvis'] + k('hips', t))


def mixed(a, b, t):
    """A hand's frame on the way from one to another. Both have the same handedness."""
    if t <= 0:
        return a
    if t >= 1:
        return b
    return np.c_[turned(vector(b[:, :3] @ a[:, :3].T) * t) @ a[:, :3], a[:, 3] * (1 - t) + b[:, 3] * t]


class Shooter(Man):
    """What all three do alike."""

    def ring_at(self, middle):
        """An oval round a point, turned with the hips: (share of the way round from behind, height, half width, depth ahead, behind)."""
        a, b = self.turn_hips @ X, self.turn_hips @ Y

        def place(u, z, w, f, k):
            x, y = ring(u - .25, w, 1, 2.2)
            y = np.where(y > 0, y * f, y * k)
            return middle * [1, 1, 0] + a * -x[..., None] + b * y[..., None] + Z * np.broadcast_to(z, u.shape)[..., None]
        return place

    def over(self, surf, r):
        """Cloth that lies outside the thighs, which are `r` thick: where the way out from his middle leaves the last of them."""
        J, wide, tall = self.J, 96, 25
        u, v = np.meshgrid(np.arange(wide) / wide, np.linspace(0, 1, tall))
        p = surf(u, v)
        middle = J['pelvis'] * [1, 1, 0] + p * [0, 0, 1]
        out, steps = unit(p - middle), np.arange(1.5, 9, .05)
        more = np.zeros(u.shape)
        for s in 'lr':
            a, b = J[f'thigh_{s}'] + [0, 0, 1.2], J[f'calf_{s}']
            b = a + (b - a) * 1.2
            q = middle[..., None, :] + out[..., None, :] * steps[:, None]
            t = np.clip((q - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            inside = np.linalg.norm(q - a - t[..., None] * (b - a), axis=-1) < r * (.72 + .28 * soft(t, 0, .3))
            more = np.maximum(more, (inside * steps).max(-1) - np.linalg.norm(p - middle, axis=-1))
        for _ in range(3):  # It hangs from there in broad folds.
            more = np.maximum(more, (np.roll(more, 1, 1) + np.roll(more, -1, 1)) / 2)
            more[1:] = np.maximum(more[1:], more[:-1] * .97)
        for _ in range(4):
            more = (np.roll(more, 1, 1) + 2 * more + np.roll(more, -1, 1)) / 4
            more[1:-1] = (more[:-2] + 2 * more[1:-1] + more[2:]) / 4

        def cloth(u, v):
            p = surf(u, v)
            x, y = (np.asarray(u) % 1) * wide, np.clip(v, 0, 1) * (tall - 1)
            i, j = x.astype(int), np.minimum(y.astype(int), tall - 2)
            s, t = x - i, y - j
            i, k = i % wide, (i + 1) % wide
            far = (more[j, i] * (1 - s) + more[j, k] * s) * (1 - t) + (more[j + 1, i] * (1 - s) + more[j + 1, k] * s) * t
            return p + unit((p - J['pelvis']) * [1, 1, 0]) * far[..., None]
        return cloth

    @staticmethod
    def whiskers(t, up, back, colour):
        """A short beard and a moustache. The beard ends `back` degrees from the nose, and rises by `up` on its way there."""
        side = np.abs(t.a)
        jaw = (1 - soft(side, 80, 105)) * (1 - soft(t.z, 1.75, 2.2)) * soft(t.z, -.5, -.1)
        t.put(jaw * .92, t.skin)
        top = .78 + .55 * soft(side, 14, 34) + up * soft(side, 45, 85) + .10 * noise(t.p, .22, 41)
        hair = (1 - soft(t.z, top - .12, top + .12)) * soft(t.z, -.55, -.25) * (1 - soft(side, back, back + 12))
        hair = np.maximum(hair, band(t.z - 1.46 + side * .010, -.15, .15, .10) * band(side, 2, 32, 6))
        t.put(hair * .9, colour), t.shade(hair, 1 + .22 * noise(t.p, .16, 42))
        t.put(band(t.z, 1.02, 1.16, .08) * band(side, -1, 13, 5), (158, 84, 70))

    def charge(self, name, top, long, colour, cuts=((6, 5), (4, 3), None)):
        """A wooden charge that hangs by its cap."""
        r = curve([0, .06, .22, .3, .92, 1], [.12, .34, .36, .44, .42, .05])
        self.add(name, tube([top, top - [0, 0, long]], lambda u, v: ring(u, r(v)), lambda v: v, X, 40), cuts, (30, 40), self.trunk,
                 lambda t: (t.put(1, colour if colour != BRASS else (112, 70, 40)), t.put(1 - soft(t.v, .26, .3), BRASS if colour == BRASS else (74, 46, 28)), t.shade(band(t.v, .25, .33, .03), .55), t.shade(1, 1 + .1 * noise(t.p, .5, 17))), gloss=60)

    def flask(self, name, middle, out):
        """A flat round powder flask with a brass spout, on his right hip."""
        out = unit(out * [1, 1, 0])
        side = np.cross(Z, out)
        r = curve([0, .12, .4, .75, .95, 1], [.02, .9, 1.45, 1.3, .55, .02])

        def surf(u, v):
            x, y = ring(u, r(v), r(v) * .45 + .05)
            return middle + side * x[..., None] + out * y[..., None] + Z * (1.5 - 3.3 * v)[..., None]
        self.add(name, surf, ((9, 7), (6, 4), (4, 3)), (70, 56), lambda p, u, v: self.drape(p, much=.4),
                 lambda t: (t.put(1, (70, 45, 30)), t.put(band(t.v, .02, .16, .03) + band(t.v, .80, .87, .03), BRASS), t.shade(1, 1 + .12 * noise(t.p, .6, 18))), gloss=70)

    def matchlock(self, g, x):
        """Plate, pan, and a serpentine whose jaws hold a cord with a glowing end."""
        steel = metal((120, 118, 114))
        g.plate('lockplate', [(5.9, -.55), (7.5, -.5), (9.6, -.55)], [.16, .42, .3], .08, steel, x)
        g.rod('pan', [(x + .03, 8.35, -.12), (x + .1, 9.25, -.12)], .24, metal((70, 68, 66)), size=(24, 20), cuts=((6, 3), None, None))
        pin = np.array([x + .1, 7.3, -.45])
        self.pin = g.out(pin), self.gun[:, 0]
        g.rod('serpentine', [pin, pin + [.06, -.45, .75], pin + [.08, -.1, 1.45], pin + [.05, .55, 1.75], pin + [0, .85, 1.45]], .13, steel, cuts=((5, 7), (4, 4), None), bone=20)
        g.rod('match', [pin + [0, 1.15, 1.2], pin + [.04, .7, 1.72], pin + [.12, .0, 2.2], pin + [.35, -1.4, 1.5], pin + [.4, -2.2, .1], pin + [.2, -2.8, -1.6], pin + [0, -2.4, -2.6]], .13,
              lambda t: (t.put(1, (176, 160, 124)), t.shade(1, 1 + .2 * np.sin(t.v * 160 + 6.28 * t.u)), t.put(1 - soft(t.v, .05, .08), (70, 62, 58)), t.put(1 - soft(t.v, .02, .035), (255, 132, 40))),
              cuts=((4, 10), (3, 6), None), size=(20, 110), bone=20, gloss=5)

    def middle(self, y):
        """The middle of what a hand grips at a length along the gun, over the line of the bore."""
        top, low, barrel = (float(curve(*np.array(self.STOCK[k], float).T)(y)) for k in ('top', 'low', 'barrel'))
        return ((max(top, barrel) if y > 8.4 else top) + low) / 2

    def keyed(self):
        """Turns and places of the gun as `strike` takes them: from how it stands, and of a point where the hands are."""
        return lambda f: vector(f[:, :3] @ self.gun[:, :3].T), lambda f: f[:, 3] + f[:, 1] * 9.

    def extra(self, k, t, gun):
        return {}

    def film(self):
        rows, clips = [np.tile(np.eye(3, 4), (1, self.bones, 1, 1))], {}
        for name, count, more in (('march', 48, {'loop': True}), ('strike', self.source.list['clips']['strike']['count'], {}), ('fall', 40, {})):
            self.short = self.roll = 0
            made = np.array([getattr(self, name)(i / (count - (1 if name != 'march' else 0)), i) for i in range(count)])
            if name == 'strike':
                made[0] = made[-1] = np.eye(3, 4)
            clips[name] = {**{k: v for k, v in self.source.list['clips'][name].items() if k in ('seconds', 'stride')}, 'first': sum(map(len, rows)), 'count': count, **more}
            if name == 'strike':
                clips[name]['hit'] = HIT
            print(f'  {self.name} {name}: {self.short:.2f} out of reach, wrists rolled up to {self.roll:.0f}')
            rows.append(made)
        return np.concatenate(rows), clips

    def walk(self, i):
        """Trunk and legs of the old walk."""
        row = self.source.clip['march'][i]
        return {b: row[B[b]] for b in ('pelvis', 'spine_01', 'spine_02', 'spine_03', 'thigh_l', 'calf_l', 'foot_l', 'thigh_r', 'calf_r', 'foot_r')}

    def ahead(self, up=0., aside=0.):
        """The turn of the head that makes him look straight ahead."""
        r = deg(up, 0, -aside) @ self.look.T
        return np.degrees(angles(r))

    def aimed(self, line, seat=(1.35, 1.1, 2.6), way=(0, 1, .02)):
        """Where the gun is when its butt sits in the shoulder: `line` is the pose of the trunk by then."""
        J = self.J
        m = posed(self, gun=self.gun, hands={s: self.hand[s][0] for s in 'lr'}, poles={s: J[f'lowerarm_{s}'] - J[f'upperarm_{s}'] for s in 'lr'}, **line)
        self.short = 0
        f = frame([0, 0, 0], way, Z)
        f[:, 3] = at(m[B['spine_03']], J['upperarm_r']) + seat
        return f

    @staticmethod
    def shot(s):
        """The kick, so many seconds after the shot: sudden, then slowly gone."""
        return 0. if s <= 0 else min(s / .03, 1) * np.exp(-max(s - .03, 0) / .10)

    def strike(self, t, i):
        """Up to the shoulder, aim, fire at HIT, take the kick, lower, a hand to the next charge, and back."""
        if not hasattr(self, 'keys'):
            self.keys = Track(**self.plan())
        k = self.keys
        kick = self.shot((t - HIT) * self.source.list['clips']['strike']['seconds'])
        r = turned(k('rot', t)) @ self.gun[:, :3]
        r = turned(np.radians(5.5 * kick) * np.cross(r[:, 1], r[:, 2])) @ r
        gun = np.c_[r, k('spot', t) - r[:, 1] * 9. - r[:, 1] * 1.15 * kick + [0, 0, .25 * kick]]
        y, back = k('right', t)
        right = grip(gun, y, self.middle(y), back, 'r')
        hip = about_hips(self, k, t)
        flask = times(hip, self.reach_to(self.pouch[0], *self.pouch[1:]))
        right = mixed(right, flask, float(k('away', t)[0]))
        y, back = k('left', t)
        left = mixed(grip(gun, y, self.middle(y), back, 'l'), times(hip, self.hand['l'][0]), float(k('free', t)[0]))
        for _ in range(3):
            row = posed(self, hips=k('hips', t) - [0, .75 * kick, 0], turn=k('turn', t) + [1.5 * kick, 0, 0], spine=k('spine', t) + [6 * kick, 0, 5 * kick],
                        head=k('head', t) + [2.5 * kick, 0, 0], gun=gun, hands={'r': right, 'l': left}, poles={'r': k('pole_r', t), 'l': k('pole_l', t)}, lock=float(k('lock', t)[0]), **self.extra(k, t, gun))
            # Where an arm is too short, the gun comes to him.
            pull = np.zeros(3)
            for s, hand, free in (('r', right, k('away', t)[0]), ('l', left, k('free', t)[0])):
                way = at(row[B['spine_03']], self.J[f'upperarm_{s}']) - at(times(hand, inverse(self.hand[s][0])), self.J[f'hand_{s}'])
                far = np.linalg.norm(way)
                pull = pull + way / far * max(far - sum(self.long) * .995, 0) * (1 - free)
            if not pull.any():
                break
            gun, right, left = (np.c_[f[:, :3], f[:, 3] + pull] for f in (gun, right, left))
        return row

    @staticmethod
    def reach_to(place, palm, fingers, s='r'):
        """A free hand's frame."""
        w = unit(fingers)
        p = np.asarray(palm, float)
        p = unit(p - w * (w @ p))
        g = np.cross(p, w)
        g = g * (np.sign(np.linalg.det(np.c_[p, g, w])) or 1) * (1 if s == 'r' else -1)
        return np.c_[p, g, w, place]

    def fall(self, t, i):
        """He is thrown back, his knees give, and he goes down on his back beside the gun he has let go."""
        J = self.J
        if not hasattr(self, 'down'):
            self.down = Track(
                hips={0: (0, 0, 0), .10: (0, -.9, -.3), .30: (0, -2.6, -4.2), .52: (0, -4.4, -11.5), .66: (0, -4.9, 6. - J['pelvis'][2]), .74: (0, -5., 6.5 - J['pelvis'][2]), .82: (0, -5., 6. - J['pelvis'][2]), 1: (0, -5., 6. - J['pelvis'][2])},
                turn={0: (0, 0, 0), .10: (6, 0, 0), .30: (12, 0, 6), .52: (44, -4, 10), .70: (84, -5, 12), 1: (87, -5, 12)},
                spine={0: (0, 0, 0), .09: (15, 0, -8), .28: (-8, 6, 8), .52: (-22, 5, 10), .72: (5, 0, 6), .78: (1, 0, 6), 1: (3, 0, 6)},
                head={0: (0, 0, 0), .10: (-16, 0, 0), .3: (18, 0, 5), .52: (22, 0, 10), .72: (92, 6, 24), .8: (84, 6, 26), 1: (87, 6, 28)},
                foot_l={0: (0, 0, 0, 0), .30: (0, 0, 0, 0), .56: (.6, .7 * self.SLIDE, 1.6, 26), .74: (1.2, self.SLIDE, .5, 34), 1: (1.2, self.SLIDE, .5, 34)},
                foot_r={0: (0, 0, 0, 0), .26: (0, 0, 0, 0), .52: (-.6, 3.6, 1.0, 14), .72: (-1.4, 6.6, .1, 6), 1: (-1.4, 6.6, .1, 6)},
                hand_r={0: (0, 0, 0), .12: (-1.5, 1.5, 3), .34: (-4, 3, 6), .56: (-7, 1, 6), .74: (-8.5, 0, 0), 1: (-8.5, 0, 0)},
                hand_l={0: (0, 0, 0), .12: (1.5, 2.5, 4), .34: (4, 3, 6), .56: (6, 1, 5), .74: (7, 0, -.5), 1: (7, 0, -.5)},
                loose={0: 0, .08: 0, .30: 1, 1: 1},
                drop={0: (0, 0, 0), .10: (0, .2, .1), .32: (-1.4, 2.6, -.6), .58: (-3.2, 5.0, 0), 1: (-3.2, 5.0, 0)},
                tip={0: 0, .12: .06, .34: .45, .58: 1., .64: .96, .70: 1, 1: 1})
        k = self.down
        hips, turn, spine = k('hips', t), k('turn', t), k('spine', t)
        feet = {}
        for s in 'lr':
            x, y, z, up = k(f'foot_{s}', t)
            feet[s] = about(deg(up, 0, 0), J[f'foot_{s}'], J[f'foot_{s}'] + [x, y, z])
        front = deg(*turn)
        knees = {s: (J[f'calf_{s}'] - J[f'thigh_{s}']) * (1 - t) ** 3 * .3 + front @ [side, 3, .5] * min(4 * t, 1) for s, side in (('l', 1.0), ('r', -1.6))}
        body = posed(self, hips=hips, turn=turn, spine=spine, gun=self.gun, hands={s: self.hand[s][0] for s in 'lr'}, poles={s: J[f'lowerarm_{s}'] - J[f'upperarm_{s}'] for s in 'lr'}, feet=feet, knees=knees)
        self.short = 0
        chest = body[B['spine_03']]
        gun = self.dropped(k, t)
        loose, lying = float(k('loose', t)[0]), soft(t, .22, .62)
        hands = {}
        for s in 'lr':
            sign = -1 if s == 'r' else 1
            held = times(times(gun, inverse(self.gun)), self.hand[s][0]) if s == 'r' or self.both else times(chest, self.hand[s][0])
            shoulder = at(chest, J[f'upperarm_{s}'])
            q = shoulder + k(f'hand_{s}', t) * [1, 1, 1] + [sign * 1.0, 1.0 * (1 - t), -5.5 * (1 - soft(t, .3, .7))]
            q[2] = max(q[2], 1.6 + 2.8 * (np.hypot(q[0], q[1]) < 11.5))
            free = self.reach_to(q, [sign * (1 - lying), -.2 * lying, .3 + .7 * lying], q - shoulder, s)
            hands[s] = mixed(held, free, loose)
        return posed(self, hips=hips, turn=turn, spine=spine, head=k('head', t), gun=gun, hands=hands, poles={s: ([-1, -1, -.6] if s == 'r' else [1, -1, -.6]) for s in 'lr'}, feet=feet, knees=knees,
                     **self.rest_falls(t, gun))
    both = False

    def rest_falls(self, t, gun):
        return {}

    # Where the gun comes to lie, how far it swings clear of his legs on the way, and how far his left heel slides on the stone.
    LIES, CLEAR, SLIDE = ((-14.7, -8, .95), (.12, .99, 0.), (-1, .3, .25)), np.array([0, 0, 1.25]), 4.4

    def dropped(self, k, t):
        """The gun tips over from his hand and comes to lie on the ground."""
        place, way, up = self.LIES
        end = frame(place, way, up)
        a = float(k('tip', t)[0])
        r = halfway(self.gun[:, :3], end[:, :3], a)
        mid = lambda f: f[:, 3] + f[:, :3] @ np.array([0, 9., 0])  # noqa: E731
        p = mid(self.gun) * (1 - a) + mid(end) * a + 4 * a * (1 - a) * self.CLEAR
        gun = np.c_[r, p - r[:, 1] * 9.]
        # Its butt slides over the edge of the stone, not through it.
        ends = np.array([at(gun, [x, 0, z]) for x in (-.6, .6) for z in (0, -3.6)])
        gun[2, 3] += ((1 - soft(np.hypot(ends[:, 0], ends[:, 1]), 11.2, 13.5)) * np.maximum(0, STONE + .05 - ends[:, 2])).max()
        return gun


class Arquebusier(Shooter):
    """About 1570: comb morion, paned doublet and trunk hose, a caliver with a matchlock, and his powder in flasks at the belt."""
    name, bones = 'arquebusier', 21
    STOCK = dict(top=[(0, -.55), (1.2, -.62), (3.5, -.5), (5.6, -.32), (7.0, -.1), (8.2, .1), (13, .05), (26, .0)],
                 low=[(0, -3.0), (.8, -2.9), (3., -2.1), (5.2, -1.45), (7.4, -1.35), (9.5, -1.28), (16, -1.1), (26, -.78)],
                 half=[(0, .62), (3, .52), (6, .42), (8.5, .52), (14, .46), (26, .36)],
                 barrel=[(7.9, .5), (12, .42), (20, .35), (26.8, .33), (27.0, .43), (27.6, .43)])
    pouch = [-4.6, 1.6, 23.2], [-.8, .5, -.35], [.1, .75, -.65]

    def march(self, t, i):
        """After the drill book: the gun slopes over his shoulder, that hand is at its butt, and the other arm swings."""
        trunk = self.walk(i)
        a = 2 * np.pi * t
        right, left = (at(trunk['spine_03'], self.J[f'upperarm_{s}']) for s in 'rl')
        # It lies on its side, and against the front of the shoulder. The map turns the standing pose into this one along straight lines: a gun that went half
        # round would shrink to nothing, and one farther back would go through his sleeve.
        way = unit(X * -.23 - Y * .46 + Z * (.88 + .012 * np.cos(2 * a)))
        up = unit(Z - way * way[2])
        gun = frame([0, 0, 0], way, up * .30 + np.cross(way, up) * .95)
        gun[:, 3] = right + [-.4, 1.95, 1.7] - way * 14.5 - gun[:, 2] * self.middle(14.5)
        turn, swing = np.radians(30), -np.sin(a)
        hand = self.reach_to(gun[:, 3] + way * 6.5 + gun[:, 2] * self.middle(6.5), up * np.cos(turn) - X * np.sin(turn), up * np.sin(turn) + X * np.cos(turn), 'r')
        free = self.reach_to(left + [1.9, .6 + 3.2 * swing, abs(swing) - 11.6], [1, .7, 0], [0, .25 + .3 * swing, -1], 'l')
        return posed(self, trunk, head=self.ahead(4), gun=gun, hands={'r': hand, 'l': free}, poles={'r': [-.6, -.6, -1], 'l': [.4, -1, 0]})

    def stand(self):
        self.gun = frame([-7.05, 4.3, STONE + .25], [-.055, -.03, 1], [-1, .25, 0])
        self.arms(r=(grip(self.gun, 18.0, self.middle(18.0), 10, 'r'), [-.9, -.75, -.1], -32),
                  l=(np.c_[[0, .94, .34], [-.62, -.27, .74], unit([-.78, .21, -.58]), [4.9, .9, 24.6]], [1, -.55, .1], 0))

    def dress(self):
        J = self.J
        red = plain(RED)
        doublet = lambda t: (stripes(t, t.u, 13, .30, .5), t.shade(band(np.abs(t.u - .5), -1, .006, .004), .5),  # noqa: E731
                             [t.put(1 - soft(np.hypot((t.u - .5) * 26, t.p[..., 2] - z), .16, .26), BRASS) for z in np.arange(25.8, 33, 1.15)])
        table = [(18.6, 1.6, 1.0, 1.0), (19.4, 2.7, 1.9, 2.0), (21.5, 3.2, 2.4, 2.4), (23.3, 3.3, 2.65, 2.4), (24.3, 3.3, 2.75, 2.35), (26.2, 3.65, 3.3, 2.5), (28.4, 4.05, 3.35, 2.75), (30.4, 4.35, 3.1, 2.8),
                 (31.9, 4.2, 2.6, 2.5), (33.0, 3.3, 2.1, 2.1), (33.8, 2.2, 1.8, 1.8), (34.6, 1.75, 1.6, 1.6), (34.7, .2, .2, .2)]
        body = self.body(table, relief=panes(13, .10, .5), paint=doublet)
        # The skirt of the doublet, in short tabs over the hose.
        low, high = 21.5, 24.4
        base = self.ring_at(J['pelvis'] + [0, 0, 3])

        def tabs(u, v):
            return base(u, high + (low - high) * v, 3.45 + 2.0 * v ** .8, 2.85 + 1.15 * v, 2.6 + 1.25 * v)
        self.add('tabs', tabs, ((18, 3), (10, 2), (7, 2)), (250, 44), lambda p, u, v: self.drape(p, much=.35),
                 lambda t: (stripes(t, t.u, 13, .30, .5), t.shade(soft(t.v, .86, .9), .6), t.shade(band((t.u * 13 + .5) % 1, .94, 1.1, .02) + band((t.u * 13 + .5) % 1, -1, .05, .02), .45)),
                 relief=panes(13, .12, .5))
        for s in 'lr':
            hose = lambda t: (stripes(t, t.u, 8, .45), t.shade(soft(t.v, .88, 1), .62))  # noqa: E731
            _, knee = self.leg(s, 'hose', 0, .47, [(0, 1.7), (.07, 2.3), (.2, 3.05), (.33, 3.1), (.41, 2.4), (.47, 1.45)], hose,
                               ((14, 9), (9, 5), (6, 4)), (190, 100), relief=panes(8, .2), out=(.25, 0))
            stocking = lambda t, s=s: (t.put(1, (196, 178, 140)), t.shade(1, 1 + .03 * np.sin(2 * np.pi * t.u * 20)),  # noqa: E731
                                       t.put(1 - soft(t.v, .21, .25), RED), t.shade(band(t.v, .02, .1, .04) + band(t.v, .19, .24, .03), .6),
                                       t.put(band(t.v, .24, .33, .02), (150, 40, 34)),
                                       t.put(band(np.abs(((t.u - (0 if s == 'l' else 0)) + .5) % 1 - .5), -1, .055, .02) * soft(t.v, .33, .36), RED))
            self.leg(s, 'stocking', .42, 1, [(.42, 1.5), (.5, 1.42), (.56, 1.33), (.66, 1.5), (.78, 1.25), (.9, .92), (1, .95)], stocking,
                     ((10, 9), (7, 5), (5, 3)), (90, 130))
            self.shoe(s, boots((92, 58, 36)))
            pane = lambda t, s=s: stripes(t, t.u, 7, .42)  # noqa: E731
            self.sleeve(s, [(0, 2.25), (.12, 2.5), (.3, 2.3), (.45, 1.85), (.55, 1.65), (.75, 1.45), (.95, 1.12), (1, 1.0)], pane, relief=lambda u, v, p: .10 * np.abs(np.sin(np.pi * u * 7)) ** .7)
            self.cuff(s, [(.86, 1.05), (.93, 1.5), (.99, 1.75), (1.0, 1.55), (.9, .9)], lace, relief=lambda u, v, p: .16 * v * np.sin(2 * np.pi * u * 14))
        # The ruff.
        neck, lean = J['neck_01'] + [0, .15, .55], deg(6, 0, 0)

        def ruff(u, v):
            r = np.interp(v, [0, .5, 1], [1.7, 2.95, 1.75])
            z = np.interp(v, [0, .5, 1], [-.35, .25, .75]) + .12 * np.sin(2 * np.pi * u * 9) * np.sin(np.pi * v)
            a = 2 * np.pi * u
            return neck + np.stack([np.cos(a) * r, np.sin(a) * r, z], -1) @ lean.T
        self.add('ruff', ruff, ((27, 5), (12, 3), (7, 3)), (220, 40), self.only('neck_01'), lambda t: (t.put(1, (214, 208, 190)), t.shade(1, 1 + .22 * np.sin(2 * np.pi * t.u * 18))),
                 relief=lambda u, v, p: .18 * np.sin(2 * np.pi * u * 18) * np.sin(np.pi * v))
        self.face(-20, 9, self.beard, None)
        self.morion()
        # Belt, and a strap for the priming flask.
        cloud = self.cloud(body, tabs)
        belt = around(cloud, J['spine_01'] * [1, 1, 0] + [0, 0, 24.0], Z, .12)
        self.band_round('belt', belt, 1.25, lambda t: (leather()(t), t.put(band(np.abs(t.v - .5), .487, .51, .004) * 1., BRASS)))
        way = unit(np.array([.62, .12, .78]))
        sling = around(self.cloud(body), J['spine_03'] + [.1, 0, .3], np.cross(Y, way), .1, near=.4)
        self.band_round('sling', sling, 1.15, leather((88, 54, 32)), size=(28, 260))
        self.flask('flask', belt(.33)[0] + belt(.33)[1] * 1.3 - Z * 2.2, belt(.33)[1])
        for k, share in enumerate((.90, .97, .035, .10)):
            p, o = belt(share)
            self.charge(f'charge{k}', p + o * .45, 2.7, BRASS if k % 2 else (120, 76, 44))
        self.caliver()
        self.hands(r=(.60, .42), curl=((-12, 205), (-15, 200)), thumbs=((55, 165), (60, 150)))

    def beard(self, t):
        self.whiskers(t, .1, 52, (62, 40, 28))

    def morion(self):
        """Skull, brim that rises to a point before and behind, and the comb."""
        def bowl(u, v):
            a = 2 * np.pi * (u - .25)
            c, s = np.cos(a), np.sin(a)  # c to his left, s ahead.
            k = np.clip(v / .5, 0, 1)
            r = np.sin(k * np.pi / 2) * 2.55
            z = 3.15 + np.cos(k * np.pi / 2) ** .9 * 3.0
            w = np.clip((v - .5) / .4, 0, 1)
            back = np.clip((v - .9) / .1, 0, 1)
            wide = 1.0 + 1.25 * np.abs(s) ** 3
            lift = 1.75 * np.abs(s) ** 4 - .45 * np.abs(c) ** 2
            r = r + w * wide - back * .9 * wide
            z = z + lift * (w * (1 - .9 * back)) ** 1.6 - .32 * soft(back, 0, .4)
            return np.stack([c * r * .98, s * r * 1.1 + .35, z], -1)

        def steel(t):
            metal((158, 156, 150), .06)(t)
            t.shade(band(t.v, .47, .53, .03), .72)
            t.shade(band(t.v, .84, .90, .02), 1.22)
            k = (t.u * 16) % 1 - .5
            t.put(1 - soft(np.hypot(k * 1.0, (t.v - .455) * 14), .16, .24), BRASS)
            t.shade(soft(t.v, .925, .95), .5)
        tilt = deg(6, 0, 0)
        self.on_head('morion', lambda u, v: bowl(u, v) @ tilt.T, ((22, np.array([0, .12, .25, .38, .5, .6, .75, .9, .95, 1])), (12, np.array([0, .25, .5, .72, .9])), (8, np.array([0, .3, .5, .9]))),
                     (230, 110), steel, gloss=150)

        def comb(u, v):
            a = np.radians(-88 + 176 * v)
            high = 1.75 * np.cos(np.radians(-88 + 176 * v)) ** .75
            s, k = np.sin(a), np.cos(a)
            foot = np.stack([0 * s, s * 2.6 + .35, 3.1 + k ** .9 * 2.8], -1)
            q = 1 - np.abs(2 * u - 1)
            side = np.where(u < .5, 1, -1) * (.42 * (1 - q) ** 1.5 + .13 * (q < .999))
            return (foot + np.stack([side, s * high * q, k * high * q], -1)) @ tilt.T
        self.on_head('comb', comb, ((np.array([0, .25, .46, .54, .75, 1]), 13), (np.array([0, .47, .53, 1]), 8), (np.array([0, .5, 1]), 5)), (70, 150),
                     lambda t: (metal((156, 154, 148), .06)(t), t.shade(band(np.abs(t.u - .5), .03, .09, .02), .74), t.shade(band(np.abs(t.u - .5), -1, .035, .02), 1.25)), wrap=False, gloss=150)

    def caliver(self):
        """130 cm over all: a straight stock with a flared butt, barrel pinned to it, and a serpentine that holds a lit match."""
        w = walnut(self.gun[:, 1], (116, 68, 38))
        g = Gun(self, self.gun, 27.6, 8.2, 27.6, *(self.STOCK[k] for k in ('top', 'low', 'half')), 26.0, self.STOCK['barrel'], w, metal(BARREL))
        self.matchlock(g, .52)
        # The lever under the stock that works as his trigger.
        g.rod('trigger', [(0, 8.6, -1.45), (.02, 6.9, -2.0), (0, 4.9, -2.35), (0, 3.6, -2.2)], .13, metal((120, 118, 114)), cuts=((4, 6), (3, 4), None))
        g.rod('ramrod', [(0, 10, -1.32), (0, 26.6, -.86)], .13, plain((120, 76, 42)), cuts=((4, 2), None, None), size=(14, 120), gloss=30)
        g.rod('sight', [(0, 27.2, .4), (0, 27.2, .72)], .08, metal(BRASS), cuts=((4, 2), None, None), size=(10, 10))


    AIM = dict(hips=(.2, .9, -.35), turn=(-1, 0, 6), spine=(-7, 0, 27))

    def plan(self):
        J, aim = self.J, self.AIM
        g = self.aimed(aim)
        rest = self.gun
        ready = frame(rest[:, 3] + [.4, 1.0, 5.0], [.10, .32, .94], [-.85, -.3, .3])
        low = frame([-5.9, 1.2, 23.4], [.42, .82, .38], [-.25, -.2, 1])
        # The butt comes up and goes down in front of his breeches and his elbow, and not through them.
        lift, sink = frame([-7.0, 4.6, 17.0], [.20, .50, .85], [-.55, -.3, .7]), frame([-7.4, 4.4, 16.0], [.22, .50, .85], [-.55, -.3, .7])
        rot, spot = self.keyed()
        gaze = np.degrees(angles(deg(-13, 0, 0) @ turned(np.radians(-13) * Y) @ self.look.T))
        up = self.ahead(2)
        return dict(
            hips={0: (0, 0, 0), .07: (-.2, -.3, -.45), .23: aim['hips'], .55: aim['hips'], .72: (.1, .2, -.2), 1: (0, 0, 0)},
            turn={0: (0, 0, 0), .23: aim['turn'], .55: aim['turn'], .8: (0, 0, 2), 1: (0, 0, 0)},
            spine={0: (0, 0, 0), .07: (-4, 0, -5), .23: aim['spine'], .52: aim['spine'], .68: (-9, 0, 10), .84: (-6, 0, 4), 1: (0, 0, 0)},
            head={0: (0, 0, 0), .10: up, .24: gaze, .50: gaze, .66: np.add(up, (-14, 0, 0)), .82: np.add(up, (-14, 0, 0)), 1: (0, 0, 0)},
            spot={0: spot(rest), .09: spot(ready), .145: spot(lift), .182: (spot(lift) + spot(g)) / 2 + [-.3, 1.3, .6], .22: spot(g) + [0, .1, .35], .27: spot(g), .50: spot(g), .58: (spot(low) + spot(g)) / 2 + [-.3, 1.6, 0],
                  .67: spot(low), .81: spot(low) + [.2, .3, .4], .866: spot(sink), .94: spot(ready) - [0, .3, 2.5], 1: spot(rest)},
            rot={0: rot(rest), .09: rot(ready), .145: rot(lift), .23: rot(g), .50: rot(g), .67: rot(low), .82: rot(low), .866: rot(sink), .94: rot(ready), 1: rot(rest)},
            right={0: (18.0, 10), .08: (17.8, 10), .19: (6.1, 105), .55: (6.1, 105), .82: (6.4, 95), .94: (17.8, 12), 1: (18.0, 10)},
            # The left hand leaves his hip for the stock, and is back there at the end.
            free={0: 1, .04: 1, .13: 0, .87: 0, .98: 1, 1: 1}, left={0: (15, -150), 1: (15, -150)},
            away={0: 0, .60: 0, .72: 1, .77: 1, .88: 0, 1: 0},
            pole_r={0: J['lowerarm_r'] - J['upperarm_r'], .12: (-4, -3, -2), .175: (-6, -1.5, .5), .23: (-5, -1.4, -2.2), .54: (-5, -1.4, -2.2), .605: (-6, -1.5, .5), .7: (-4, -3, -3), 1: J['lowerarm_r'] - J['upperarm_r']},
            pole_l={0: J['lowerarm_l'] - J['upperarm_l'], .13: (3, 0, -5), .24: (2.2, 1, -5), .8: (3, 0, -5), 1: J['lowerarm_l'] - J['upperarm_l']},
            lock={0: 0, .10: 0, .20: -28, .33: -28, .352: 34, .55: 34, .75: 0, 1: 0})


class Musketman(Shooter):
    """About 1630: buff coat, full breeches, broad hat, a bandolier of charges, and a matchlock musket on a forked rest."""
    name, bones = 'musketman', 22
    STOCK = dict(top=[(0, -.7), (1.2, -.72), (3.2, -.62), (4.6, -.75), (5.8, -.4), (7.2, -.05), (8.4, .1), (14, .05), (31, .0)],
                 low=[(0, -3.3), (.6, -3.25), (2.6, -2.7), (4.8, -1.75), (7.2, -1.5), (9.5, -1.42), (17, -1.2), (31, -.86)],
                 half=[(0, .68), (3, .6), (5.8, .48), (8.5, .58), (14, .5), (31, .4)],
                 barrel=[(8, .56), (13, .47), (22, .4), (31.6, .36), (31.8, .46), (32.6, .46)])
    FORK, STAFF = 16.6, 28.8
    LEFT, POLE = -188, (.4, -.9, -.9)
    pouch = [-4.3, 2.2, 22.6], [-.8, .5, -.35], [.15, .8, -.6]
    LIES, CLEAR, SLIDE = ((-14.4, -9, .95), (.06, 1, 0.), (-1, .1, .25)), np.array([-4., 2.5, 3.5]), 2.2

    def staff(self, gun, foot, along=FORK, slide=2.5):
        """The rest under the gun, one length throughout. Its foot stands where it is put, and the stock slides in the fork, near `along`, to allow that."""
        foot = np.asarray(foot, float)
        top = gun[:, 3] + gun[:, 1] * along + gun[:, 2] * (self.middle(along) - .72)
        way = top - foot
        b = way @ gun[:, 1]
        top = top + gun[:, 1] * np.clip(np.sqrt(max(b * b - way @ way + self.STAFF ** 2, 0)) - b, -slide, slide)
        return frame(top, unit(foot - top), gun[:, 0])

    def stand(self):
        self.gun = frame([0, 0, 0], [.40, .57, .72], [-.15, 0, 1])
        self.gun[:, 3] = np.array([-4.7, .6, 23.6]) - self.gun[:, 1] * 6.4 - self.gun[:, 2] * self.middle(6.4)
        self.step = np.array([-2.5, 2.4, STONE])
        self.fork = self.staff(self.gun, self.step)
        self.arms(r=(grip(self.gun, 6.4, self.middle(6.4), 95, 'r'), [-.7, -1, -.35], 20),
                  l=(grip(self.gun, 15.2, self.middle(15.2), self.LEFT, 'l'), self.POLE, 30))

    def dress(self):
        J = self.J

        def coat(t):
            t.put(1, BUFF)
            t.shade(1, 1 + .06 * noise(t.p, 1.4, 21))
        def doublet(t):  # noqa: E306
            coat(t)
            t.shade(band(np.abs(t.u - .5), -1, .005, .004), .4)
            for z in np.arange(23.2, 31, 1.1):
                t.put(1 - soft(np.hypot((t.u - .515) * 26, t.p[..., 2] - z), .14, .24), BRASS)
            t.shade(band(np.abs((t.u % 1) - .5), .235, .243, .004), .72)
        table = [(16.6, 1.6, 1.0, 1.0), (17.4, 2.7, 1.9, 2.0), (19.4, 3.2, 2.4, 2.4), (21.4, 3.3, 2.7, 2.45), (22.6, 3.3, 2.85, 2.45), (24.4, 3.65, 3.2, 2.6),
                 (26.4, 4.05, 3.3, 2.8), (28.3, 4.3, 3.1, 2.8), (29.8, 4.15, 2.6, 2.5), (30.9, 3.3, 2.1, 2.1), (31.8, 2.1, 1.75, 1.8), (32.5, 1.7, 1.55, 1.6), (32.6, .2, .2, .2)]
        body = self.body(table, cuts=((20, 12), (12, 6), (8, 5)), relief=lambda u, v, p: .10 * ridges(p, (1.8, 1.8, .8), 8) * (1 - soft(p[..., 2], 23, 26)) + .08 * ridges(p, (1.3, 1.3, 2.6), 9), paint=doublet)
        base = self.ring_at(J['pelvis'] + [0, 0, 3])
        way = lambda u, k, w: np.exp(-((np.abs((u - k + .5) % 1 - .5)) / w) ** 2)  # noqa: E731

        def skirt(u, v):
            low = 13.9 + 2.6 * way(u, .5, .035) + 1.6 * way(u, 0, .03) + .5 * (way(u, .25, .03) + way(u, .75, .03))
            return base(u, 22.9 + (low - 22.9) * v, 3.4 + 2.5 * v ** .85, 2.85 + 2.5 * v, 2.5 + 2.4 * v)
        skirt = self.over(skirt, 3.65)

        def tails(t):
            coat(t)
            for k in (0, .25, .5, .75):
                t.shade(band(np.abs((t.u - k + .5) % 1 - .5), -1, .004, .004) * soft(t.v, .25, .4), .35)
            t.shade(band(t.v, .935, .955, .01), .74), t.shade(soft(t.v, .96, 1), 1.12)
        self.add('skirt', skirt, ((22, 5), (13, 3), (8, 2)), (270, 90), lambda p, u, v: self.drape(p, much=.97, start=3, over=3.5), tails,
                 relief=lambda u, v, p: .30 * v * np.sin(2 * np.pi * u * 9 + 2 * noise(p, 3., 7)) + .06 * noise(p, .8, 3))

        def inside(u, v):
            q = skirt(u, 1 - .45 * v)
            m = (J['pelvis'] * [1, 1, 0] + q * [0, 0, 1])
            return m + (q - m) * (1 - .035 - .10 * v)[..., None]
        self.add('lining', inside, ((22, 3), (13, 2), None), (60, 24), lambda p, u, v: self.drape(skirt(u, 1 - .45 * v), much=.97, start=3, over=3.5), plain((96, 70, 44)), flip=True)
        for s in 'lr':
            breeches = lambda t: (t.put(1, RED), t.shade(1, 1 + .05 * noise(t.p, 1., 4)), t.shade(soft(t.v, .87, .95), .6))  # noqa: E731
            self.leg(s, 'breeches', 0, .60, [(0, 1.4), (.08, 1.75), (.25, 2.15), (.42, 2.65), (.54, 2.35), (.60, 1.5)], breeches, ((12, 8), (8, np.array([.6, .75, .88, 1])), (6, np.array([.62, .8, 1]))), (150, 110),
                     relief=lambda u, v, p: .20 * np.abs(np.sin(np.pi * u * 11 + noise(p, 2., 5))) * (.3 + .7 * soft(v, .3, 1)))
            stocking = lambda t: (t.put(1, (196, 184, 156)), t.shade(1, 1 + .03 * np.sin(2 * np.pi * t.u * 20)), t.put(1 - soft(t.v, .20, .23), (112, 34, 30)),  # noqa: E731
                                  t.shade(band(t.v, .19, .26, .03), .7))
            self.leg(s, 'stocking', .56, 1, [(.56, 1.45), (.62, 1.42), (.68, 1.5), (.78, 1.28), (.9, .95), (1, .95)], stocking, ((8, 5), (6, 3), (5, 2)), (80, 80))
            cuff = lambda t: (t.put(1, (84, 54, 36)), t.shade(1, 1 + .12 * noise(t.p, .7, 6)), t.shade(1 - soft(t.v, .05, .12), .5), t.shade(band(t.v, .34, .42, .03), 1.2), t.shade(band(t.v, .46, .56, .04), .6))  # noqa: E731
            self.leg(s, 'ankle', .83, 1.0, [(.83, 1.0), (.835, 1.55), (.90, 1.48), (.905, 1.2), (1, 1.12)], cuff, ((9, np.array([0, .03, .41, .44, 1])), (6, np.array([0, .03, .41])), None), (70, 40))
            self.shoe(s, boots((84, 54, 36)), wide=1.18)
            self.sleeve(s, [(0, 1.6), (.15, 2.05), (.3, 1.98), (.48, 1.78), (.6, 1.66), (.8, 1.42), (.95, 1.25), (1, 1.1)], coat, cuts=((12, 12), (7, 8), (5, 5)))
            self.cuff(s, [(.80, 1.2), (.79, 1.55), (.90, 1.56), (1.02, 1.36), (1.03, .9)], lambda t: (t.put(1, LINEN), t.shade(band(t.v, .5, .56, .02), .85), t.shade(soft(t.v, .8, .95), .55)),
                      cuts=((12, 5), (7, 4), None), size=(96, 48))
        # The collar falls over the shoulders.
        neck = J['neck_01'] + [0, .1, 0]
        a, b = self.turn_chest @ X, self.turn_chest @ Y

        def collar(u, v):
            c, s = np.cos(2 * np.pi * (u - .25)), np.sin(2 * np.pi * (u - .25))
            far = curve([0, .15, .5, 1], [1.75, 1.95, 2.8, 3.9])(v)
            down = curve([0, .15, .5, 1], [.55, .62, -.05, -1.35])(v) - .9 * v * np.clip(s, 0, 1) - .5 * v * np.clip(-s, 0, 1) + .75 * v * way(u, .5, .045)
            return neck + (a * -c[..., None] * 1.16 + b * s[..., None] * .92) * far[..., None] + Z * down[..., None]
        self.add('collar', collar, ((20, 4), (12, 3), (8, 2)), (200, 56), self.trunk,
                 lambda t: (t.put(1, (216, 210, 192)), t.shade(band(t.v, .90, .93, .01), .82), t.shade(band(np.abs(t.u - .5), -1, .006, .005), .5), t.shade(soft(t.v, .95, 1) * (np.sin(t.u * 2 * np.pi * 44) > 0), .86)),
                 relief=None)
        self.face(-18, 10, self.beard)
        self.hair()
        self.hat()
        cloud = self.cloud(body, skirt)
        sash = around(cloud, J['spine_01'] * [1, 1, 0] + [0, 0, 22.7], Z, .12)
        red = lambda t: (t.put(1, (138, 32, 30)), t.shade(1, 1 + .16 * np.sin(2 * np.pi * t.u * 5 + 3 * np.sin(t.v * 40))))  # noqa: E731
        self.band_round('sash', sash, 1.9, red, thick=.34, size=(40, 220), cuts=((5, 22), (4, 12), (4, 8)))
        p, o = sash(.30)
        us = np.arange(200) / 200
        knot = us[np.argmin(np.linalg.norm((skirt(us, us * 0 + .1) - p) * [1, 1, 0], axis=1))]
        for k, (aside, long) in enumerate(((-.5, 7.4), (.6, 6.2))):
            side = np.cross(Z, o)
            vs = np.array([.12, .35, .6, .86]) * long / 7.4
            line = [p + o * .3 + side * aside * .3, *(skirt(knot + aside * np.sign((skirt(knot + .01, .5) - skirt(knot, .5)) @ side) * (.012 + .05 * vs), vs) + o * [[.45], [.4], [.38], [.4]])]
            wide = curve([0, .2, 1], [.4, .75, 1.35])
            self.add(f'tail{k}', tube(line, lambda u, v, w=wide: ring(u, w(v), .15), lambda v: v, side), ((6, 5), (4, 4), None if k else (4, 3)), (50, 80), lambda p, u, v: self.drape(p, much=.5),
                     lambda t: (t.put(1, (138, 32, 30)), t.shade(1, 1 + .18 * np.sin(9 * np.sin(2 * np.pi * t.u) + 1.5 * t.v)), t.put(soft(t.v, .93, .95), (176, 60, 44))))
        # The bandolier over his left shoulder, and the charges that hang on it.
        way_ = unit(np.array([.60, .10, .80]))
        line = around(self.cloud(body), J['spine_03'] + [.1, 0, -.1], unit(np.cross(self.turn_chest @ Y, self.turn_chest @ way_)), .1, near=.4, front=self.turn_chest @ Y)
        self.band_round('bandolier', line, 1.05, leather((92, 58, 34)), size=(28, 260), cuts=((5, 22), (4, 12), (4, 8)))
        for k, share in enumerate((.905, .955, .005, .055, .105, .16)):
            q, o = line(share)
            self.charge(f'charge{k}', q + o * .42 - Z * .1, 2.6, (126, 80, 46))
        self.flask('flask', line(.27)[0] + line(.27)[1] * .5 - Z * 2.2, line(.27)[1])
        self.musket()
        self.hands(r=(.60, .62), curl=((-15, 200), (-15, 165)), trigger=True, thumbs=((45, 140), (60, 120)))

    def beard(self, t):
        """Moustache and a pointed chin tuft; the cheeks are shaved."""
        t.put(soft(np.abs(t.a), 15, 24) * (1 - soft(np.abs(t.a), 75, 110)) * (1 - soft(t.z, 1.7, 2.2)) * soft(t.z, -.5, -.1) * .92, t.skin)
        t.put(band(t.z - 1.42 + np.abs(t.a) * .008, -.13, .13, .10) * band(np.abs(t.a), 2, 30, 6), (70, 44, 28))
        t.put(band(t.z, 1.02, 1.16, .08) * band(np.abs(t.a), -1, 13, 5), (158, 84, 70))

    def hair(self):
        """Long hair down to the collar. In front the ring runs inside the head."""
        def lock(u, v):
            a = 2 * np.pi * (u - .5)
            back = soft(np.abs(a), 1.02, 1.32)
            z = 4.0 - (4.7 + .35 * np.sin(5 * a + 1) + .25 * np.sin(11 * a) - .7 * (1 - soft(np.abs(a), 1.1, 1.9))) * v
            r = curve([0, .3, .7, .93, 1], [2.45, 2.62, 2.95, 3.05, 2.2])(v) + .10 * np.sin(a * 9 + 3 * v)
            r = 1.0 + (r - 1.0) * back
            return np.stack([np.sin(a) * r * .95, .30 + np.cos(a) * r, z], -1)
        us = .5 + np.r_[-180, -150, -120, -95, -77, -62, 0, 62, 77, 95, 120, 150, 180] / 360
        self.on_head('hair', lock, ((us, 6), (us[[0, 1, 3, 4, 5, 7, 8, 9, 11, 12]], 4), (us[[0, 2, 4, 6, 8, 10, 12]], 3)), (150, 70),
                     lambda t: (t.put(1, (78, 50, 32)), t.shade(1, 1 + .28 * noise(np.stack([np.sin(2 * np.pi * t.u) * 9, np.cos(2 * np.pi * t.u) * 9, t.v * 1.6 + np.sin(t.u * 40) * .2], -1), 1., 7)), t.shade(soft(t.v, .85, 1), .7)),
                     relief=lambda u, v, p: .17 * np.sin(2 * np.pi * u * 21 + 2.2 * np.sin(v * 9 + 12 * u)) + .10 * np.sin(2 * np.pi * u * 47 + 3 * np.sin(v * 7)), gloss=30)

    def hat(self):
        tilt = deg(12, -7, 0)
        middle = np.array([0, .25, 3.45])

        def felt(u, v):
            a = 2 * np.pi * (u - .25)
            c, s = np.cos(a), np.sin(a)
            r = curve([0, .22, .30, .5, .56, .9, .94, 1], [.0, 1.75, 2.05, 2.42, 2.6, 5.5, 5.46, 2.4])(v)
            z = curve([0, .22, .30, .5, .56, .9, .94, 1], [2.75, 2.9, 2.6, .25, .05, .05, -.10, -.16])(v)
            out = np.clip((r - 2.6) / 2.9, 0, 1) * (v > .5)
            r = r - out * 1.0 * np.clip(s, 0, 1) ** 2
            z = z + out ** 1.4 * (1.75 * np.clip(s, 0, 1) ** 2 - .25 * np.clip(-s, 0, 1) + 1.15 * np.clip(c, 0, 1) ** 2 + .22 * np.sin(3 * a + .6)) - .30 * np.where(v < .25, np.abs(c), 0)
            return (np.stack([c * r, s * r * 1.04, z], -1) @ tilt.T) + middle

        def paint(t):
            t.put(1, HAT)
            t.shade(1, 1 + .12 * noise(t.p, 1.2, 22))
            t.put(band(t.v, .435, .525, .015), (150, 118, 72)), t.shade(band(t.v, .425, .435, .01) + band(t.v, .525, .535, .01), .5)
            t.shade(band(t.v, .875, .925, .01), 1.35), t.shade(soft(t.v, .935, .95), .62)
        vs = np.array([0, .12, .22, .30, .42, .53, .58, .74, .9, .94, 1, .97])
        self.on_head('hat', felt, ((22, vs[[0, 2, 3, 5, 6, 7, 8, 9, 11, 10]]), (12, vs[[0, 2, 5, 6, 8]]), (8, vs[[0, 2, 5, 8]])), (240, 130), paint, gloss=10)

        def plume(root, line, name, colour, fat):
            line = [np.array(k, float) @ tilt.T + middle + root for k in line]
            w = curve([0, .1, .45, .8, 1], [.14, .5, .95, .85, .12])

            def paint(t):
                t.put(1, colour)
                q = np.sin(2 * np.pi * t.u)
                t.shade(1, 1 + .22 * np.sin(t.v * 95 - np.abs(q) * 5)), t.shade(band(np.abs(q), -1, .10, .05), 1.35)
            self.on_head(name, tube(line, lambda u, v: ring(u, w(v) * fat, w(v) * .30), lambda v: v, X + Z * .4), ((6, 8), (4, 5), (3, 4)), (56, 110), paint, relief=lambda u, v, p: .10 * np.sin(v * 95 - np.abs(np.sin(2 * np.pi * u)) * 5))
        root = np.array([-2.35, .2, .5])
        plume(root, [(0, 0, 0), (-.5, -.9, 1.9), (-.9, -2.6, 3.0), (-1.1, -4.6, 2.9), (-1.2, -6.2, 1.5)], 'plume-red', (146, 30, 28), 1.)
        plume(root + [-.1, .1, -.1], [(0, 0, 0), (-1.0, -.5, 1.2), (-1.9, -1.7, 1.9), (-2.3, -3.4, 1.6), (-2.4, -4.7, .4)], 'plume-white', (214, 206, 186), .85)

    def musket(self):
        """152 cm over all, with a 114 cm barrel."""
        g = Gun(self, self.gun, 32.6, 8.2, 32.6, *(self.STOCK[k] for k in ('top', 'low', 'half')), 31.0, self.STOCK['barrel'], walnut(self.gun[:, 1], (112, 66, 37)), metal(BARREL))
        self.matchlock(g, .62)
        g.rod('ramrod', [(0, 11, -1.5), (0, 31.6, -.98)], .14, plain((120, 76, 42)), cuts=((4, 2), None, None), size=(14, 120), gloss=30)
        g.rod('guard', [(0, 8.9, -1.4), (0, 8.4, -2.1), (0, 6.9, -2.2), (0, 6.3, -1.65)], .11, metal((120, 118, 114)), cuts=((4, 6), (3, 4), None))
        g.rod('trigger', [(0, 7.6, -1.4), (0, 7.3, -1.95)], .09, metal((120, 118, 114)), cuts=((4, 2), None, None), size=(10, 10))
        # The rest: a staff with an iron fork, in its own frame: 0 is where the gun lies, and y runs down to its foot.
        out = lambda p: self.fork[:, 3] + np.asarray(p, float) @ self.fork[:, :3].T  # noqa: E731
        long, only = self.STAFF, self.only(REST)
        r = curve([0, .02, .93, .94, 1], [.42, .36, .33, .30, .06])
        self.add('staff', tube([out([0, .9, 0]), out([0, long, 0])], lambda u, v: ring(u, r(v)), lambda v: v, self.fork[:, 0]), ((7, np.array([0, .02, .5, .93, 1])), (5, np.array([0, .93, 1])), (4, np.array([0, .9, 1]))), (30, 260), only,
                 lambda t: (walnut(self.fork[:, 1], (134, 90, 52))(t), t.put(soft(t.v, .925, .935) + 1 - soft(t.v, .03, .04), (96, 94, 92))), group='rest', gloss=40)
        self.add('fork', tube([out(k) for k in ((-.95, -1.15, 0), (-.85, .1, 0), (-.45, .85, 0), (0, 1.05, 0), (.45, .85, 0), (.85, .1, 0), (.95, -1.15, 0))], lambda u, v: ring(u, .17, .2), lambda v: v, self.fork[:, 2]),
                 ((4, 9), (4, 5), (3, 3)), (24, 60), only, metal((104, 102, 100)), group='rest', gloss=120)

    def march(self, t, i):
        """As he stands, with the rest taken up beside the stock. The map draws the way from one pose to the other along straight lines: a gun that went to his
        shoulder would go through hat and coat."""
        trunk = self.walk(i)
        a = 2 * np.pi * t
        chest = trunk['spine_03']
        still = halfway(chest[:, :3], deg(0, 0, 14), .45)
        place = np.array([-4.7, .6, 23.6])
        gun = times(np.c_[still, at(chest, place) + self.LIFT + [.1 * np.sin(a), .15 * np.sin(2 * a), .22 * np.cos(2 * a)] - still @ place], self.gun)
        fork = gun[:, 3] + gun[:, 1] * self.FORK + gun[:, 2] * (self.middle(self.FORK) - .72)
        return posed(self, trunk, head=self.ahead(3), gun=gun, hands={'r': grip(gun, 6.4, self.middle(6.4), 95, 'r'), 'l': grip(gun, 15.2, self.middle(15.2), self.LEFT, 'l')},
                     poles={'r': chest[:, :3] @ [-.7, -1, -.35], 'l': chest[:, :3] @ np.asarray(self.POLE, float)}, rest=frame(fork, unit(self.BESIDE), gun[:, 0]))

    LIFT, BESIDE = np.array([0, .8, .6]), (-.5, .08, -.86)

    # His weight goes forward onto the left leg and the rest. The rest stands on open stone, to the right of that boot: nearer, it is drawn across the boot when he faces the player.
    AIM = dict(hips=(.3, 1.3, -.5), turn=(-2, 0, 0), spine=(-6, 0, 4))
    PROP, plant = 15.2, np.array([-6.2, 7.0, STONE])

    def plan(self):
        J, aim = self.J, self.AIM
        g = self.aimed(aim, seat=(.6, 1.3, 1.55), way=(0, 1, -.004))
        rest, prop = self.gun, self.PROP
        low = frame([0, 0, 0], [.40, .66, .64], [-.15, 0, 1])
        low[:, 3] = rest[:, 3] + [.2, -.2, 1.2]
        # Halfway up the butt is in front of his arm, so that it comes to the shoulder from ahead and not through his side.
        under = frame([-4.9, 1.7, 28.0], [.24, .95, .22], [-.1, -.1, 1])
        rot, spot = self.keyed()
        gaze = self.ahead(-10, 0) + np.array([0, -16, 0])
        up = self.ahead(3)
        r, l = (J[f'lowerarm_{s}'] - J[f'upperarm_{s}'] for s in 'rl')
        return dict(
            hips={0: (0, 0, 0), .08: (-.2, -.7, -.4), .205: (.3, 1.2, -1.0), .28: aim['hips'], .53: aim['hips'], .62: (-.1, -.5, -.5), .74: (0, .2, -.1), 1: (0, 0, 0)},
            turn={0: (0, 0, 0), .24: aim['turn'], .55: aim['turn'], .8: (0, 0, 0), 1: (0, 0, 0)},
            spine={0: (0, 0, 0), .08: (3, 0, -5), .24: aim['spine'], .52: aim['spine'], .70: (-8, 0, -4), .86: (-5, 0, -2), 1: (0, 0, 0)},
            head={0: (0, 0, 0), .10: up, .25: gaze, .50: gaze, .66: np.add(up, (-16, 0, 0)), .82: np.add(up, (-16, 0, 0)), 1: (0, 0, 0)},
            spot={0: spot(rest), .08: spot(rest) + [0, -.3, .5], .165: spot(under) + [0, 0, .2], .225: spot(g) + [0, .5, -.35], .28: spot(g), .50: spot(g), .59: spot(under), .68: spot(low), .84: spot(low), 1: spot(rest)},
            rot={0: rot(rest), .08: rot(rest), .165: rot(under), .25: rot(g), .50: rot(g), .59: rot(under), .68: rot(low), .84: rot(low), 1: rot(rest)},
            right={0: (6.4, 95), .5: (6.4, 100), 1: (6.4, 95)}, left={0: (15.2, self.LEFT), .07: (15.2, self.LEFT), .19: (prop - 3.3, -168), .55: (prop - 3.3, -168), .72: (15.2, self.LEFT), 1: (15.2, self.LEFT)}, free={0: 0, 1: 0},
            away={0: 0, .58: 0, .71: 1, .78: 1, .90: 0, 1: 0},
            pole_r={0: r, .24: (-5, -1.6, -2.2), .52: (-5, -1.6, -2.2), .7: (-3, -4, -2), 1: r}, pole_l={0: l, .22: (4, 0, -4.5), .54: (4, 0, -4.5), 1: l},
            lock={0: 0, .10: 0, .22: -28, .335: -28, .352: 34, .55: 34, .75: 0, 1: 0},
            fork={0: (self.FORK, 2.5), .07: (self.FORK, 2.5), .19: (prop, 1.2), .55: (prop, 1.2), .72: (self.FORK, 2.5), 1: (self.FORK, 2.5)},
            step={0: self.step, .05: self.step + [-.2, .6, 1.2], .125: self.plant + [-.2, -.9, 2.6], .175: self.plant + [0, .1, 1.2], .20: self.plant, .54: self.plant, .60: self.plant + [0, -.4, 2.2],
                  .665: self.step + [-.8, 1.6, 2.4], .72: self.step, 1: self.step})

    def extra(self, k, t, gun):
        foot = k('step', t)
        rest = self.staff(gun, foot, *map(float, k('fork', t)))
        # What it lacks: in the air the foot gives way, on the ground the gun jumps a little in the fork.
        rest[:, 3] += (foot - at(rest, [0, self.STAFF, 0])) * np.clip(1 - (foot[2] - STONE), 0, 1)
        return {'rest': rest}

    def rest_falls(self, t, gun):
        end = frame([20, 17, 1.1], [-1, -.06, -.02], [0, .1, 1])  # Ahead of the stone, clear of both feet.
        a = float(soft(t, .10, .62))
        r = halfway(self.fork[:, :3], end[:, :3], a)
        mid = lambda f: f[:, 3] + f[:, 1] * 13  # noqa: E731
        p = mid(self.fork) * (1 - a) + mid(end) * a + 4 * a * (1 - a) * np.array([-1, 5, 1])
        return {'rest': np.c_[r, p - r[:, 1] * 13]}
    both = True


class Rifleman(Shooter):
    """About 1861: forage cap, dark blue coat, light blue trousers, cartridge box on its sling, and a percussion rifle musket."""
    name, bones = 'rifleman', 21
    STOCK = dict(top=[(0, -1.35), (2.5, -1.0), (4.4, -.75), (5.4, -.62), (6.6, -.22), (8.4, .05), (13, .0), (27.6, -.02)],
                 low=[(0, -3.95), (2, -3.1), (4.2, -2.1), (5.6, -1.62), (7.2, -1.55), (9.2, -1.4), (14, -1.12), (27.6, -.78)],
                 half=[(0, .5), (2.5, .48), (5.4, .36), (7.4, .46), (9.6, .46), (14, .42), (27.6, .34)],
                 barrel=[(8.3, .46), (11, .41), (20, .33), (30.6, .29)])
    pouch = [-4.6, -.6, 21.6], [-.95, -.2, .1], [.1, -.35, -.9]
    SLIDE = 3.

    def stand(self):
        self.gun = frame([0, 0, 0], [.60, .44, .67], [-.45, -.15, 1])
        self.gun[:, 3] = np.array([-4.4, 3.0, 24.0]) - self.gun[:, 1] * 6.1 - self.gun[:, 2] * self.middle(6.1)
        self.arms(r=(grip(self.gun, 6.1, self.middle(6.1), 100, 'r'), [-.8, -1, -.5], 12),
                  l=(grip(self.gun, 15.6, self.middle(15.6), -150, 'l'), [1, -.1, -.9], 22))

    def dress(self):
        J = self.J

        def wool(t):
            t.put(1, NAVY)
            t.shade(1, 1 + .07 * noise(t.p, .5, 31) + .06 * noise(t.p, 2., 32))

        def coat(t):
            wool(t)
            t.shade(band(t.u, .515, .521, .003), .45), t.shade(band(t.u, .507, .514, .003), 1.2)
            for z in np.linspace(24.6, 32.35, 9):
                d = np.hypot((t.u - .497) * 26, t.p[..., 2] - z)
                t.shade(1 - soft(d, .26, .42), .6), t.put(1 - soft(d, .2, .27), BRASS), t.shade(1 - soft(np.hypot((t.u - .500) * 26, t.p[..., 2] - z - .07), .04, .14), 1.35)
            t.shade(band(t.p[..., 2], 32.55, 32.72, .08), .6)
            t.shade(band(np.abs(t.u - .5), .24, .246, .004), .75)
        table = [(17.6, 1.6, 1.0, 1.0), (18.4, 2.6, 1.9, 2.0), (20.4, 3.1, 2.4, 2.4), (22.4, 3.2, 2.6, 2.4), (23.6, 3.25, 2.65, 2.4), (25.6, 3.7, 3.05, 2.6), (27.6, 4.05, 3.15, 2.8),
                 (29.4, 4.25, 2.95, 2.75), (30.9, 4.1, 2.5, 2.45), (32.0, 3.1, 2.05, 2.05), (32.7, 1.95, 1.75, 1.75), (33.0, 1.8, 1.7, 1.65), (34.0, 1.86, 1.75, 1.7), (34.1, .2, .2, .2)]
        body = self.body(table, cuts=((22, 14), (12, 7), (8, 5)), paint=coat,
                         relief=lambda u, v, p: .13 * ridges(p, (1.7, 1.7, .8), 8) * (1 - soft(p[..., 2], 24.5, 27)) + .10 * ridges(p, (1.2, 1.2, 2.6), 9))
        base = self.ring_at(J['pelvis'] + [0, 0, 3])
        way = lambda u, k, w: np.exp(-((np.abs((u - k + .5) % 1 - .5)) / w) ** 2)  # noqa: E731

        def skirt(u, v):
            low = 16.7 + 1.2 * way(u, .5, .02)
            return base(u, 24.0 + (low - 24.0) * v, 3.35 + 1.75 * v ** .8, 2.75 + 1.7 * v, 2.5 + 1.9 * v)
        skirt = self.over(skirt, 2.95)

        def tails(t):
            wool(t)
            t.shade(band(t.u, .505, .513, .003), .4), t.shade(band(t.v, .945, .96, .01), .7), t.shade(soft(t.v, .965, 1), 1.15)
        self.add('skirt', skirt, ((24, 5), (14, 3), (8, 2)), (260, 70), lambda p, u, v: self.drape(p, much=.97, start=3, over=3.5), tails,
                 relief=lambda u, v, p: .24 * v * np.sin(2 * np.pi * u * 8 + 2 * noise(p, 3., 7)))

        def inside(u, v):
            q = skirt(u, 1 - .45 * v)
            m = (J['pelvis'] * [1, 1, 0] + q * [0, 0, 1])
            return m + (q - m) * (1 - .035 - .10 * v)[..., None]
        self.add('lining', inside, ((24, 3), (14, 2), None), (60, 24), lambda p, u, v: self.drape(skirt(u, 1 - .45 * v), much=.97, start=3, over=3.5), plain((30, 34, 46)), flip=True)
        for s in 'lr':
            def trousers(t):
                t.put(1, SKY)
                t.shade(1, 1 + .06 * noise(t.p, .5, 33) + .05 * noise(t.p, 2., 34)), t.shade(band(np.abs((t.u + .5) % 1 - .5), -1, .006, .005), .72), t.shade(soft(t.v, .965, .975), .72)
            self.leg(s, 'trousers', 0, 1.01, [(0, 1.4), (.07, 1.75), (.2, 2.05), (.36, 2.1), (.5, 1.85), (.62, 1.72), (.78, 1.62), (.92, 1.58), (.99, 1.62), (1.0, 1.4)], trousers,
                     ((13, 14), (8, 7), (6, 4)), (120, 210),
                     relief=lambda u, v, p: ((.30 * np.exp(-((v - .48) / .09) ** 2) + .34 * np.exp(-((v - .93) / .07) ** 2)) * ridges(p + .5 * noise(p, 1.6, 44)[..., None], (2.4, 2.4, .75), 43)
                                             + .13 * ridges(p, (1.4, 1.4, 2.6), 12)))
            self.shoe(s, boots((58, 44, 36), strap_=False), high=2.1, wide=1.1)

            def arm(t):
                wool(t)
                t.shade(band(t.v, .905, .915, .004), .6), t.shade(band(t.v, .895, .903, .004), 1.3), t.shade(soft(t.v, .985, 1), .5)
            self.sleeve(s, [(0, 1.5), (.15, 1.9), (.3, 1.88), (.48, 1.72), (.6, 1.62), (.8, 1.45), (.97, 1.32), (1, .9)], arm)
        self.face(-22, 9, self.beard)
        self.cap()
        black = leather(BLACK)
        cloud = self.cloud(body, skirt)
        belt = around(cloud, J['spine_01'] * [1, 1, 0] + [0, 0, 24.1], Z, .1)
        self.band_round('belt', belt, 1.2, black)
        self.plaque('buckle', belt, 0., .95, .62)
        middle = J['spine_03'] + [0, 0, -.2]
        for name, side, box in (('sling', 1, self.box), ('strap', -1, self.canteen)):
            lean = unit(np.array([.62 * side, .10, .78]))
            line = around(self.cloud(body), middle, unit(np.cross(self.turn_chest @ Y, self.turn_chest @ lean)), .08 + .08 * (side > 0), near=.4, front=self.turn_chest @ Y)
            self.band_round(name, line, 1.2 if side > 0 else .75, black if side > 0 else plain((150, 140, 118)), size=(28, 250))
            if side > 0:
                self.plaque('plate', line, .015, .72, .72)
        self.box(belt), self.canteen(belt)
        q, o = belt(.105)
        self.pack_of('capbox', q + o * .45 - Z * .45, o, (.75, .85, .42), black, size=(40, 40), cuts=((8, 4), (6, 3), None))
        self.rifle()
        self.hands(r=(.52, .58), curl=((-15, 205), (-15, 170)), trigger=True, thumbs=((45, 145), (60, 125)))

    def pack_of(self, name, middle, out, half, paint, size=(70, 60), cuts=((8, 4), (6, 3), (4, 3)), square=7., gloss=60):
        """A box with soft edges, its broad side outwards."""
        out = unit(out * [1, 1, 0])
        side = np.cross(Z, out)
        w, h, d = half
        near = curve([0, .06, .94, 1], [.75, 1, 1, .8])

        def surf(u, v):
            x, y = ring(u - .125, w, d, square)
            k = near(v) * np.where((v < .001) | (v > .999), .05, 1)
            return middle + side * (x * k)[..., None] + out * (y * k)[..., None] + Z * (h * (1 - 2 * v))[..., None]
        self.add(name, surf, tuple(c and (np.linspace(0, 1, 9), np.unique(np.r_[0, .002, .06, .94, .998, 1])) if c and c[0] == 8 else c and (np.linspace(0, 1, 5), np.r_[0, .01, .99, 1]) for c in cuts), size,
                 lambda p, u, v: self.drape(p, much=.35), paint, gloss=gloss)
        return side, out

    def box(self, belt):
        q, o = belt(.33)

        def paint(t):
            leather(BLACK, False)(t)
            t.shade(band(t.v, .70, .73, .01), .4), t.shade(band(t.v, .66, .69, .02), 1.5)
            t.put(1 - soft(np.hypot((t.u - self.outward) * 11 / .62, (t.v - .42) * 3.6 / .40), .8, 1.), BRASS)
        self.outward = .375
        self.pack_of('box', q + o * .95 - Z * 1.0, o, (1.75, 1.5, .72), paint, size=(130, 60))

    def canteen(self, belt):
        q, o = belt(.70)
        o = unit(o * [1, 1, 0])
        middle, side = q + o * .85 - Z * 1.6, np.cross(Z, o)
        r = curve([0, .3, .7, 1], [.03, 1.55, 1.55, .03])

        def surf(u, v):
            x, y = ring(u, r(v))
            return middle + side * x[..., None] + Z * y[..., None] + o * ((v - .5) * 1.5 * np.where(np.abs(v - .5) > .25, .85, 1))[..., None]
        self.add('canteen', surf, ((12, 5), (7, 4), (5, 3)), (70, 40), lambda p, u, v: self.drape(p, much=.35),
                 lambda t: (t.put(1, (112, 112, 108)), t.shade(1, 1 + .12 * noise(t.p, .4, 35)), t.shade(band(t.v, .45, .55, .03), .65)))

    def plaque(self, name, line, share, wide, high):
        """An oval brass plate on a strap."""
        q, o = line(share)
        up = line.normal * (np.sign(line.normal[2]) or 1)
        side = np.cross(o, up)

        def surf(u, v):
            r = np.interp(v, [0, .7, 1], [0, 1, 1.02])
            x, y = ring(u, wide * r, high * r)
            return q + side * x[..., None] + up * y[..., None] + o * (.30 - .16 * np.interp(v, [0, .7, 1], [0, .25, 1]))[..., None]
        self.add(name, surf, ((12, np.array([0, .7, 1])), (7, 2), None), (40, 16), self.trunk, lambda t: (metal((196, 150, 74), .05)(t), t.shade(band(t.v, .62, .72, .03), .72)), gloss=150)

    def beard(self, t):
        """Moustache and a short beard on the chin and jaw."""
        self.whiskers(t, .9, 88, (84, 52, 33))

    def cap(self):
        tilt = deg(9, 0, 0)
        middle = np.array([0, .2, 3.42])

        def side(u, v):
            a = 2 * np.pi * (u - .25)
            c, s = np.cos(a), np.sin(a)
            r = curve([0, .04, .32, .8, .9, 1], [1.6, 2.56, 2.52, 2.2, 2.0, .02])(v)
            high = curve([0, .32, .8, .9, 1], [0, 1.05, 3.0, 3.05, 2.75])(v)
            up = soft(v, .25, .85)
            z = high - up * 1.25 * (s * r / 4.4 + .5)  # The crown falls forward.
            return np.stack([c * r * .97, s * r * 1.06 + up * .75, z], -1) @ tilt.T + middle

        def paint(t):
            t.put(1, NAVY)
            t.shade(1, 1 + .07 * noise(t.p, .5, 36) + .08 * noise(t.p, 1.6, 37))
            t.shade(band(t.v, .30, .33, .015), .55), t.shade(band(t.v, .78, .81, .015), 1.45), t.shade(band(t.v, .81, .84, .015), .7)
            t.put(band(t.v, .06, .17, .01) * band(np.abs(t.u - .5), -1, .23, .01), (34, 30, 28))
            t.put(1 - soft(np.hypot((np.abs(t.u - .5) - .235) * 15, (t.v - .115) * 3.4), .15, .24), BRASS)
            t.put(band(np.abs(t.u - .5), -1, .018, .004) * band(t.v, .05, .18, .01), BRASS)
        self.on_head('cap', side, ((20, np.array([0, .04, .3, .55, .8, .9, 1])), (12, np.array([0, .04, .3, .8, 1])), (8, np.array([0, .75, 1]))), (220, 80), paint, relief=lambda u, v, p: .12 * ridges(p, (1.3, 1.3, .7), 13) * band(v, .35, .8, .1), gloss=8)

        def peak(u, v):
            a = np.radians(-68 + 136 * v)
            wide = np.cos(np.radians(-68 + 136 * v) * 1.2) ** .8 * 1.3
            q = np.interp(u, [0, .45, .5, .95, 1], [0, 1, 1, 0, 0])
            under = np.where(u > .475, -.13, 0)
            r = 2.4 + wide * q
            return np.stack([np.sin(a) * r * .97, np.cos(a) * r * 1.06, .10 - .40 * q * np.cos(a) - .5 * q ** 2 * np.sin(a) ** 2 + under], -1) @ tilt.T + middle
        self.on_head('peak', peak, ((np.array([0, .25, .45, .5, .95]), 11), (np.array([0, .45, .5, .95]), 7), (np.array([0, .45, .5]), 5)), (50, 90), lambda t: (t.put(1, (40, 34, 32)), t.shade(band(t.u, .40, .5, .02), 1.6)), wrap=False, gloss=130)

    def rifle(self):
        """142 cm over all, with a 102 cm barrel held by three bands."""
        g = Gun(self, self.gun, 30.6, 8.6, 30.6, *(self.STOCK[k] for k in ('top', 'low', 'half')), 27.6, self.STOCK['barrel'], lambda t: (walnut(self.gun[:, 1], (110, 62, 36))(t), t.put(1 - soft(t.v, .021, .024), (138, 137, 134))), metal((142, 142, 142), .06))
        iron = metal((138, 137, 134))
        g.plate('lockplate', [(6.5, -.72), (7.7, -.58), (9.6, -.62)], [.2, .36, .22], .08, iron, .43)
        pin = np.array([.55, 7.9, -.42])
        self.pin = g.out(pin), self.gun[:, 0]
        g.rod('hammer', [pin, pin + [.02, -.12, .5], pin + [-.02, .1, .95], pin + [-.12, .55, 1.15], pin + [-.16, .8, .92]], .15, iron, cuts=((5, 6), (4, 4), None), bone=20, fat=.2)
        g.rod('spur', [pin + [-.02, .05, .9], pin + [-.02, -.35, 1.3]], .10, iron, cuts=((4, 2), None, None), bone=20, size=(12, 12))
        g.rod('cone', [(.36, 8.85, -.15), (.40, 8.75, .35)], .16, metal((90, 88, 86)), cuts=((5, 2), None, None), size=(14, 12))
        g.rod('guard', [(0, 9.0, -1.35), (0, 8.6, -2.1), (0, 7.2, -2.25), (0, 6.5, -1.6)], .10, iron, cuts=((4, 7), (3, 4), None), fat=.2)
        g.rod('trigger', [(0, 7.7, -1.5), (0, 7.4, -2.0)], .08, iron, cuts=((4, 2), None, None), size=(10, 10))
        g.rod('ramrod', [(0, 10, -1.28), (0, 30.2, -.62)], .11, metal((160, 160, 158)), cuts=((4, 2), (3, 2), None), size=(12, 100))
        for k, y in enumerate((13.2, 19.8, 25.8)):
            g.ferrule(f'band{k}', y, .5, iron)
        g.ferrule('nose', 27.5, .55, iron, grow=.03, cuts=((8, 4), None, None))
        g.rod('rear', [(0, 11.2, .42), (0, 11.2, .85)], .16, metal((80, 78, 76)), cuts=((4, 2), None, None), size=(10, 10))
        g.rod('front', [(0, 29.6, .25), (0, 29.6, .62)], .08, metal((90, 88, 86)), cuts=((4, 2), None, None), size=(10, 10))
        g.rod('gunsling', [(0, 19.8, -1.05), (0, 18.4, -1.75), (0, 14.4, -2.5), (0, 10.6, -2.6), (0, 8.7, -2.25)], .36, leather((112, 70, 40)), cuts=((4, 8), (4, 5), (3, 4)), size=(24, 110), gloss=30, fat=.07)

    def march(self, t, i):
        """At the port: both hands keep the rifle across his chest."""
        trunk = self.walk(i)
        a = 2 * np.pi * t
        chest = trunk['spine_03']
        still = halfway(chest[:, :3], deg(0, 0, 14), .45)
        grip_ = at(chest, np.array([-4.2, 3.2, 24.6]))
        carried = times(np.c_[still, grip_ + [.1 * np.sin(a), .15 * np.sin(2 * a), .22 * np.cos(2 * a)] - still @ np.array([-4.4, 3.0, 24.0])], self.gun)
        return posed(self, trunk, head=self.ahead(3), gun=carried, hands={'r': grip(carried, 6.1, self.middle(6.1), 100, 'r'), 'l': grip(carried, 15.0, self.middle(15), -150, 'l')},
                     poles={s: chest[:, :3] @ (self.J[f'lowerarm_{s}'] - self.J[f'upperarm_{s}']) for s in 'lr'})

    AIM = dict(hips=(.1, .9, -.3), turn=(-1, 0, 3), spine=(-6, 0, 10))

    def plan(self):
        J, aim = self.J, self.AIM
        g = self.aimed(aim, seat=(1.2, 1.2, 2.9))
        rest = self.gun
        low = frame([0, 0, 0], [.42, .72, .55], [-.35, -.1, 1])
        low[:, 3] = rest[:, 3] + [.3, .2, -.6]
        under = frame([-6.4, 3.0, 27.0], [.30, .94, .24], [-.1, -.1, 1])  # Halfway up the butt is outside his ribs, and not through them.
        rot, spot = self.keyed()
        gaze, up = self.ahead(-14, 0) + np.array([0, -15, 0]), self.ahead(2)
        r, l = (J[f'lowerarm_{s}'] - J[f'upperarm_{s}'] for s in 'rl')
        return dict(
            hips={0: (0, 0, 0), .08: (0, -.5, -.45), .24: aim['hips'], .55: aim['hips'], .72: (0, .2, -.1), 1: (0, 0, 0)},
            turn={0: (0, 0, 0), .24: aim['turn'], .55: aim['turn'], .8: (0, 0, 0), 1: (0, 0, 0)},
            spine={0: (0, 0, 0), .08: (4, 0, -6), .24: aim['spine'], .54: aim['spine'], .72: (-8, 0, 2), .86: (-5, 0, 0), 1: (0, 0, 0)},
            head={0: (0, 0, 0), .10: up, .25: gaze, .52: gaze, .68: np.add(up, (-16, 0, 0)), .84: np.add(up, (-14, 0, 0)), 1: (0, 0, 0)},
            spot={0: spot(rest), .07: spot(rest) + [-.2, -.4, -.5], .165: spot(under), .23: spot(g) + [0, .5, .35], .28: spot(g), .53: spot(g), .615: spot(under), .72: spot(low), .84: spot(low), 1: spot(rest)},
            rot={0: rot(rest), .06: rot(rest), .165: rot(under), .25: rot(g), .53: rot(g), .615: rot(under), .72: rot(low), .84: rot(low), 1: rot(rest)},
            right={0: (6.1, 100), 1: (6.1, 100)}, left={0: (15.6, -150), .25: (14.6, -150), .53: (14.6, -150), 1: (15.6, -150)}, free={0: 0, 1: 0},
            away={0: 0, .60: 0, .74: 1, .80: 1, .93: 0, 1: 0},
            pole_r={0: r, .24: (-5, -1.6, -1.8), .54: (-5, -1.6, -1.8), .74: (-3, -5, 0), 1: r}, pole_l={0: l, .25: (2.0, .5, -5), .53: (2.0, .5, -5), 1: l},
            lock={0: 0, .10: 0, .20: -46, .345: -46, .36: 0, 1: 0})
    both = True


MEN = {'arquebusier': Arquebusier, 'musketman': Musketman, 'rifleman': Rifleman}


def stone(man):
    """The stone that all units stand on, with its paint on a chart of its own: out from the middle, then on down its side."""
    v, f, hold = man.source.levels[0]
    out, side = [], 236
    for v, f, hold in man.source.levels:
        own = (v['p'][f][:, :, 2].max(1) < STONE + .02) & (hold[f][:, :, 0, 0] == 0).all(1)
        used, back = np.unique(f[own], return_inverse=True)
        p = v['p'][used].astype(float)
        r = np.hypot(p[:, 0], p[:, 1])
        grown = r + np.where(r > 10, (STONE - p[:, 2]) * .9, 0)
        uv = .5 + p[:, :2] / np.maximum(r, 1e-6)[:, None] * grown[:, None] / (2 * 13.45)
        out.append((v[used], back.reshape(-1, 3), uv))
    v, f, uv = out[0]
    q = np.c_[uv * side, np.zeros(len(uv))]
    _, face, st = raster(q, f, side, side)
    ok = face >= 0
    w = np.c_[1 - st[ok].sum(1), st[ok]]
    picture = np.zeros((side, side, 3))
    picture[ok] = man.source.colour(np.einsum('ij,ijk->ik', w, v['uv'][f[face[ok]]] / 65535.))
    return out, filled(picture, ok, 12), side


def build(name, out):
    man = MEN[name]()
    bones = man.bones
    side = 236
    holder = Part('stone', lambda u, v: np.stack([u * 0, v * 0, u * 0], -1), (None, None, None), (side, side), None, lambda t: None)
    base, picture, side = stone(man)
    levels, paint, used = assemble(man.parts + [holder], SHEET, bones)
    x, y = shelves(man.parts + [holder], SHEET)[0]['stone']
    g = GUTTER
    paint[y:y + side + 2 * g, x:x + side + 2 * g] = np.pad(picture, ((g, g), (g, g), (0, 0)), 'edge')
    for level, (v, f, uv) in zip(levels, base):
        n = len(level['pos'])
        k = len(v)
        level['tris'] = np.concatenate([level['tris'], f + n])
        for key, new in (('pos', v['p']), ('normal', unit(v['n'][:, :3].astype(float))), ('open', v['n'][:, 3] / 127.), ('extra', v['extra']),
                         ('uv', (np.array([x + g, y + g]) + uv * side) / SHEET), ('bones', np.zeros((k, 4), int)), ('weights', np.tile([1., 0, 0, 0], (k, 1)))):
            level[key] = np.concatenate([level[key], new])
    poses, clips = man.film()
    picture = Image.fromarray(np.rint(np.clip(paint, 0, 255)).astype('u1'))
    print(name, 'sheet used to', used)
    pack(out / f'unit-{name}', {name: levels}, picture, lossy=94, poses=poses, base=man.source.list['base'], clips=clips)


if __name__ == '__main__':
    todo, folder = sys.argv[1:], ROOT / 'assets/tabletop'
    if '--out' in todo:
        i = todo.index('--out')
        folder = Path(todo[i + 1])
        del todo[i:i + 2]
    for name in todo or MEN:
        build(name, folder)
