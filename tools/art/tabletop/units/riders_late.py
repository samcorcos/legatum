"""Repaint, reshape and re-pose the 3D map's Cuirassier and Cavalry, starting from the packs at a pinned commit.

    python3 tools/art/tabletop/units/riders_late.py [cuirassier] [cavalry]
    python3 tools/art/tabletop/idle.py cuirassier cavalry       afterwards: a new stance needs a new standing clip

It needs NumPy and Pillow. The same versions give the same bytes twice. Units are map units: x to the rider's left, y ahead, z up.
Every texel of the old sheet is told where on the figure it lies, so paint can be a rule about places, across the seams of the sheet.
Arms, hands and weapons are made anew from the parts in `rider_kit.py`, and every row of march, blow and fall is worked out from where the
hands, the hips and the horse's feet go. The manifest's `gait` says which feet of the horse swing together, for `march.rs`.
"""
from pathlib import Path
import hashlib, io, json, subprocess, sys
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rider_kit as kit  # noqa: E402

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
PACKS = Path('assets/tabletop')
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('open', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
CHEST, HEAD, L_UPPER, L_FORE, R_UPPER, R_FORE, HAND, WEAPON, REINS = 19, 20, 21, 22, 25, 26, 27, 30, 31
HORSE = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]


def check_saddle(skin, faces):
    """Nothing may stretch between horse and rider when they part. The reins stay with the horse."""
    bones, live = skin[:, :4], skin[:, 4:] > 0
    horse = (live & np.isin(bones, [*HORSE, REINS])).any(1)
    rider = (live & (bones >= 18) & (bones <= WEAPON)).any(1)
    if (horse[faces].any(1) & rider[faces].any(1)).any():
        raise ValueError('a triangle is weighted to both horse and rider')


class Pack:
    def __init__(self, name):
        def read(file):
            return subprocess.check_output(['git', 'show', f'{SOURCE}:assets/tabletop/unit-{name}/{file}'])

        self.name, self.listed = name, json.loads(read('manifest.json'))
        self.v = np.frombuffer(read('mesh.v'), CORNER).copy()
        self.i = np.frombuffer(read('mesh.i'), '<u2').copy()
        self.h = np.frombuffer(read('skin.v'), 'u1').reshape(-1, 8).copy()
        self.poses = np.frombuffer(read('poses.f32'), '<f4').reshape(-1, 32, 3, 4).astype(float)
        self.rgb = np.asarray(Image.open(io.BytesIO(read('paint.webp'))).convert('RGB')).astype(float)
        self.tris = np.concatenate([
            self.i[f:f + c].reshape(-1, 3).astype(int) + a
            for (a, _), (f, c) in ((lv['corners'], lv['indices']) for lv in self.listed['models'][name]['levels'])])
        self.bone = self.h[np.arange(len(self.h)), self.h[:, 4:].argmax(1)]
        self.part = self.islands()

    def islands(self):
        """The joined part that each corner belongs to, in all levels. Corners of one level at one place count as one."""
        level = np.searchsorted([lv['corners'][0] for lv in self.listed['models'][self.name]['levels']], np.arange(len(self.v)), 'right')
        group = np.unique(np.c_[level, self.v['p'].round(4)], axis=0, return_inverse=True)[1].ravel()
        label, f = np.arange(group.max() + 1), group[self.tris]
        while True:
            low = label.copy()
            np.minimum.at(low, f, label[f].min(1, keepdims=True).repeat(3, 1))
            low = low[low]
            if (low == label).all():
                return label[group]
            label = low

    def rebuild(self, drop, new):
        """Leave out the joined parts that `drop` picks by corners, bones and box, and add `new(level)`, a list of kit.Part."""
        gone = np.zeros(len(self.v), bool)
        for at, bones, lo, hi in self.parts():
            gone[at] = drop(at, bones, lo, hi)
        v, i, h, first, count = [], [], [], 0, 0
        for k, lv in enumerate(self.listed['models'][self.name]['levels']):
            (a, n), (b, m) = lv['corners'], lv['indices']
            f = self.i[b:b + m].reshape(-1, 3).astype(int)
            f = f[~gone[a + f].any(1)]
            used, f = np.unique(f, return_inverse=True)
            meshes = [kit.Part(self.v[a + used], f.reshape(-1, 3), self.h[a + used]), *new(k)]
            starts = np.cumsum([0] + [len(p.v) for p in meshes])
            f = np.concatenate([p.f + s for p, s in zip(meshes, starts)])
            skin = np.concatenate([p.h for p in meshes])
            check_saddle(skin, f)
            v, i, h = v + [p.v for p in meshes], i + [f.ravel()], h + [skin]
            lv['corners'], lv['indices'] = [first, int(starts[-1])], [count, int(f.size)]
            first, count = first + int(starts[-1]), count + int(f.size)
            print(self.name, 'level', k, len(f), 'triangles', starts[-1], 'corners')
        self.v, self.h, self.i = np.concatenate(v), np.concatenate(h), np.concatenate(i).astype('<u2')
        self.bone = self.h[np.arange(len(self.h)), self.h[:, 4:].argmax(1)]

    def parts(self):
        """Each part's corners, with the bones that hold them and its box."""
        for k in np.unique(self.part):
            at = np.flatnonzero(self.part == k)
            p = self.v['p'][at]
            yield at, set(self.bone[at].tolist()), p.min(0), p.max(0)

    def bake(self):
        """Where on the figure each texel lies: place, direction, corner nearest to it, and whether anything lies there."""
        tall, wide = self.rgb.shape[:2]
        spot = self.v['uv'] / 65535 * [wide, tall]
        self.place, self.way = np.zeros((tall, wide, 3)), np.zeros((tall, wide, 3))
        self.near = np.full((tall, wide), -1)
        for t in self.tris:
            q = spot[t]
            lo, hi = np.maximum(np.floor(q.min(0) - .5).astype(int), 0), np.minimum(np.ceil(q.max(0) + .5).astype(int), [wide, tall])
            (ax, ay), (bx, by), (cx, cy) = q
            area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            if abs(area) < 1e-6:
                continue
            y, x = np.mgrid[lo[1]:hi[1], lo[0]:hi[0]] + .5
            u = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / area
            w = ((y - ay) * (bx - ax) - (x - ax) * (by - ay)) / area
            e = 1 / max(np.sqrt(abs(area)), 1)
            on = (u > -e) & (w > -e) & (u + w < 1 + e)
            share = np.stack([1 - u - w, u, w], -1)[on]
            box = np.s_[lo[1]:hi[1], lo[0]:hi[0]]
            self.place[box][on] = share @ self.v['p'][t]
            self.way[box][on] = share @ self.v['n'][t].astype(float)
            self.near[box][on] = t[share.argmax(1)]
        self.way /= np.maximum(np.linalg.norm(self.way, axis=-1, keepdims=True), 1e-9)

    def bled(self, steps=6):
        """Carry the paint a few texels past every edge, where the coarser copies of the sheet look. A sliver that covers no texel's middle
        takes the paint of the nearest place on the figure."""
        done = self.near >= 0
        tall, wide = done.shape
        x, y = np.clip((self.v['uv'] / 65535 * [wide, tall]).astype(int), 0, [wide - 1, tall - 1]).T
        lost = np.flatnonzero(~done[y, x])
        good = np.flatnonzero(done[y, x])
        for i in lost:
            same = good[self.part[good] == self.part[i]]
            if len(same):
                j = same[((self.v['p'][same] - self.v['p'][i]) ** 2).sum(1).argmin()]
                self.rgb[y[i], x[i]] = self.rgb[y[j], x[j]]
                done[y[i], x[i]] = True
        for _ in range(steps):
            for axis, by in ((0, 1), (0, -1), (1, 1), (1, -1)):
                here = ~done & np.roll(done, by, axis)
                self.rgb[here] = np.roll(self.rgb, by, axis)[here]
                done |= here

    def write(self):
        folder, listed = PACKS / f'unit-{self.name}', self.listed
        picture = io.BytesIO()
        Image.fromarray(np.clip(np.rint(self.rgb), 0, 255).astype('u1')).save(picture, 'WEBP', quality=listed['paint']['quality'], method=6)
        files = {'mesh.v': self.v.tobytes(), 'mesh.i': self.i.tobytes(), 'skin.v': self.h.tobytes(),
                 'poses.f32': self.poses.astype('<f4').tobytes(), 'paint.webp': picture.getvalue()}
        p = self.v['p'].astype(float)
        listed['models'][self.name] |= {'high': round(p[:, 2].max(), 3), 'radius': round(np.hypot(p[:, 0], p[:, 1]).max(), 3)}
        listed['sha256'] = {k: hashlib.sha256(d).hexdigest() for k, d in files.items()}
        for k, d in files.items():
            (folder / k).write_bytes(d)
        (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
        print(self.name, {k: len(d) for k, d in files.items()})


# --- Paint ---------------------------------------------------------------------


def light(rgb):
    return rgb @ [.3, .59, .11]


def step(a, b, x):
    x = np.clip((x - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


def around(place, value, size):
    """The mean of a value among texels near each other on the figure, whatever lies between them on the sheet."""
    q = (place - place.min(0)) / size
    n = np.ceil(q.max(0)).astype(int) + 2
    total, many = np.zeros(n.prod()), np.zeros(n.prod())
    lo, corner = np.floor(q).astype(int), []
    for k in range(8):
        d = np.array([k >> 2 & 1, k >> 1 & 1, k & 1])
        at = np.ravel_multi_index((lo + d).T, n)
        w = np.abs(1 - d - (q - lo)).prod(1)
        corner.append((at, w))
        total += np.bincount(at, w * value, n.prod())
        many += np.bincount(at, w, n.prod())
    return sum(total[a] * w for a, w in corner) / np.maximum(sum(many[a] * w for a, w in corner), 1e-9)


def tone(pack, on, colour, size, fine, form, low=.6):
    """One plain colour with the finest of the old brushwork, lit by a factor that follows the shape."""
    old = light(pack.rgb[on])
    detail = (np.maximum(old, 6) / np.maximum(around(pack.place[on], old, size), 6)) ** fine
    pack.rgb[on] = np.asarray(colour, float) * (np.clip(detail, low, 1.6) * form)[:, None]


# --- Shape and movement ----------------------------------------------------------


def turn(axis, degrees):
    x, y, z = np.asarray(axis, float) / np.linalg.norm(axis)
    k, a = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]]), np.radians(degrees)
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def about(r, joint, place=None):
    """A turn that carries a joint to a place."""
    return np.c_[r, (joint if place is None else place) - r @ joint]


def at(m, p):
    return m[:, :3] @ p + m[:, 3]


def joint(poses, a, b):
    """The one place that two bones carry alike in every pose."""
    d = poses[:, b] - poses[:, a]
    return np.linalg.lstsq(d[..., :3].reshape(-1, 3), -d[..., 3].ravel(), rcond=1e-3)[0]


def tilted(pack, bone, m):
    """Turn what hangs on a bone, in the standing pose and so in every other."""
    share = (np.where(pack.h[:, :4] == bone, pack.h[:, 4:], 0).sum(1) / 255)[:, None]
    p, n = pack.v['p'].astype(float), pack.v['n'].astype(float)
    pack.v['p'] = p * (1 - share) + (p @ m[:, :3].T + m[:, 3]) * share
    n = n * (1 - share) + n @ m[:, :3].T * share
    pack.v['n'] = np.rint(127 * n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9))


# --- The two riders --------------------------------------------------------------


IRON, GILT, WALNUT, PALE = (98, 104, 115), (190, 142, 58), (96, 56, 32), (150, 155, 163)
PISTOL = 40  # Degrees between the barrel and the line of the fist. A wheellock's butt is nearly straight.


def aimed(round_, up, cant=0):
    """The fist's axes for a barrel that points `round_` degrees from ahead to his right and `up` above level. `cant` turns the lock up."""
    way = turn((0, 0, 1), round_) @ turn((1, 0, 0), up)
    b, u = way @ [0, 1, 0], way @ turn((0, 1, 0), cant) @ [0, 0, 1]
    c, s = np.cos(np.radians(PISTOL)), np.sin(np.radians(PISTOL))
    return kit.square(c * b + s * u, s * b - c * u)


def walnut_paint(u, v):
    """The stock: walnut with inlaid lines, and gilt bands."""
    n = kit.noise(15, u.shape, (6, 14)) * .6 + kit.noise(16, u.shape, (30, 10)) * .4 - .5
    out = kit.tone(WALNUT, 1 + .5 * n)
    out = kit.mix(out, kit.tone(GILT, 1), .8 * kit.bump(np.minimum(u, 1 - u), .25, .02))
    for b in (.03, .34, .72, .97):
        out = kit.mix(out, kit.tone(GILT, 1.15), kit.bump(v, b, .022) > .5)
    return out


def lock_paint(u, v):
    """The wheel in its housing: steel, a dark ring round the wheel, and a small gilt boss. `v` runs from the plate out to the middle."""
    out = kit.tone(PALE, .85 + .3 * kit.noise(17, u.shape, (6, 6)))
    out = kit.mix(out, kit.tone(PALE, .3), (v > .55) & (v < .68))
    return kit.mix(out, kit.tone(GILT, 1.1), v > .93)


def pistol(level, sheet, hold, bone=WEAPON):
    """A wheellock horseman's pistol of about 1620, 75 cm long with a barrel of 55 cm: a slim stock almost to the muzzle, a butt that
    swells to a cut-off ball, the lock with its round wheel on the right, the dog over it, and a guard round the trigger."""
    size = sheet.size
    wood, steel = sheet.patch('stock', 96, 200, walnut_paint), sheet.patch('barrel', 64, 200, kit.metal(PALE, 18, bands=(.02, .3, .96)))
    plate = sheet.patch('lock', 72, 72, lock_paint)
    c, s = np.cos(np.radians(PISTOL)), np.sin(np.radians(PISTOL))
    g, k = hold.rest[:, 0], hold.rest[:, 1]
    b, u = c * g + s * k, s * g - c * k
    right = np.cross(g, k)  # Away from the palm, which is to his left.
    spot = lambda *q: hold.grip + np.array([x * b + y * u + z * right for x, y, z in q])  # noqa: E731
    n = (8, 4, 4)[level]
    line = [(-2.5, -1.75, 0), (-2.1, -1.5, 0), (-1.5, -1.05, 0), (-.6, -.45, 0), (.4, .16, 0), (1.3, .55, 0), (2.6, .62, 0), (7.6, .64, 0)]
    wide = np.array([(.52, .5), (.66, .62), (.4, .38), (.36, .34), (.4, .36), (.46, .38), (.4, .34), (.27, .26)])
    pick = [0, 1, 2, 3, 4, 5, 6, 7] if level == 0 else [0, 1, 2, 6, 7] if level == 1 else [1, 4, 7]
    out = [kit.rod(spot(*[line[j] for j in pick]), wide[pick], n, wood, size, bone, first=u, gloss=70),
           kit.rod(spot(*[(x, .92, 0) for x in ((1.2, 9.6, 9.75) if level == 0 else (1.2, 9.75))]), [.34, .26, .31] if level == 0 else [.34, .29], n, steel, size, bone,
                   first=u, gloss=215)]
    if level < 2:
        wheel = ((2.1, .62, .3), (2.1, .62, .52), (2.1, .62, .6), (2.1, .62, .66))
        out.append(kit.rod(spot(*wheel[level:]), [.66, .62, .4, .12][level:], (9, 4)[level], plate, size, bone, first=b, gloss=200, vs=[.2, .5, .75, .95][level:]))
    if level == 0:
        out.append(kit.rod(spot((3.1, .6, .5), (3.0, 1.25, .5), (2.3, 1.42, .42)), [.13, .15, .12], 4, steel, size, bone, gloss=200))
        out.append(kit.rod(spot((1.9, .25, 0), (1.5, -.42, 0), (.9, -.5, 0), (.3, -.2, 0)), [.09] * 4, 4, steel, size, bone, first=right, gloss=200))
        out.append(kit.rod(spot((2.8, .25, 0), (7.4, .3, 0)), [.09, .09], 3, wood, size, bone, first=u))
    return out


def plated(lames, edge=(), seed=71):
    """Blackened plate in overlapping bands, bright along the upper edge of each and dark under it, with gilt borders at `edge`."""
    def paint(u, v):
        n = kit.noise(seed, u.shape, (5, 6)) * .6 + kit.noise(seed + 1, u.shape, (26, 20)) * .4 - .5
        out = kit.tone(IRON, 1 + .3 * n + .12 * np.cos(4 * np.pi * u))
        for b in lames:
            out = kit.mix(out, kit.tone(IRON, .22), .9 * kit.bump(v, b, .012))
            out = kit.mix(out, kit.tone(IRON, 1.8), .6 * kit.bump(v, b + .03, .012))
        for b in edge:
            out = kit.mix(out, kit.tone(GILT, 1 + .3 * n), kit.step(.026, .02, np.abs(v - b)))
        return out
    return paint


def plate_arm(rider, left, level, sheet):
    """The harness of an arm: a tube of plate to the wrist, a pauldron of four lames over the shoulder and a cop on the elbow with its fan."""
    S, E, W = (rider.SL, rider.EL, rider.WL) if left else (rider.S, rider.E, rider.W)
    upper, fore, hand = (L_UPPER, L_FORE, None) if left else (R_UPPER, R_FORE, HAND)
    size, n, dense = sheet.size, (10, 5, 4)[level], (1, .5, 0)[level]
    tube = sheet.patch('cannons', 160, 240, plated((.3, .36, .62, .67), (.72,)))
    cap = sheet.patch('pauldron', 192, 128, plated((.45, .64, .82), (.95,), 75))
    cop = sheet.patch('couter', 128, 80, plated((.3, .7), (.06, .94), 77))
    fan = sheet.patch('fan', 64, 64, plated((), (.9,), 79))
    profile = [(0, 1.3, 1.4), (.2, 1.3, 1.35), (.45, 1.05, 1.1), (.55, 1.05, 1.1), (.68, 1.1, 1.1), (.8, .85, .85), (1, .45, .45)]
    out = [kit.arm(S, E, W, E - S, profile, n, tube, size, (CHEST, upper, fore, hand), gloss=205, dense=dense)]
    way = kit.unit(E - S)
    # The pauldron sits higher than the arm, and each lame stands a little proud of the next.
    long = [(-1.5, .5), (-1.1, 1.45), (-.3, 2.05), (.55, 2.2), (.6, 2.05), (1.35, 2.1), (1.4, 1.95), (2.1, 1.92), (2.15, 1.78), (2.9, 1.66), (2.8, 1.3)]
    long = long if level == 0 else [long[j] for j in (1, 3, 5, 9)] if level == 1 else [long[j] for j in (0, 3, 9)]
    s, r = np.array(long).T
    over = np.array([0, 0, 1.]) - way * way[2]
    line = S + way * s[:, None] + over * .12
    out.append(kit.rod(line, np.stack([r, r * .97], 1), n, cap, size, {CHEST: np.interp(s, [-1.5, .6], [.75, 0]), upper: 1 - np.interp(s, [-1.5, .6], [.75, 0])},
                       first=over, gloss=215, closed=False))
    if level < 2:
        a, b = kit.unit(E - S), kit.unit(W - E)
        axis, out_ = kit.unit(a + b), kit.unit(a - b)
        q = np.array([(-1.15, 1.12), (-.95, 1.35), (0, 1.62), (.95, 1.33), (1.1, 1.1)] if level == 0 else [(-1., 1.2), (0, 1.62), (1., 1.2)])
        out.append(kit.rod(E - out_ * .12 + axis * q[:, :1], np.stack([q[:, 1], q[:, 1] * .95], 1), n, cop, size, {upper: .5, fore: .5}, first=out_, gloss=220, closed=False))
    if level == 0:
        side = np.cross(a, b)
        side = kit.unit(side * (np.sign(side[0]) or 1) * (1 if left else -1))
        c = E - out_ * .35
        out.append(kit.rod(np.array([c + side * 1.1, c + side * 1.62, c + side * 1.72]), [1.05, 1.0, .5], 7, fan, size, {upper: .5, fore: .5}, first=axis, gloss=220))
    return out


def harness(pack, old):
    """The plates of his body, thighs and helmet. Which texel is plate, gilding, leather or a gap is asked of the old paint, but smoothed in
    space, so that the borders run clean. The helmet is drawn anew: a brow band, two sights, breaths in the lower visor and a gilt comb."""
    seen, bone = pack.near >= 0, pack.bone[np.maximum(pack.near, 0)]
    on = seen & np.isin(bone, [18, 19, 23, 28]) | seen & np.isin(bone, [24, 29]) & (pack.place[..., 2] > 21)
    p, up, c = pack.place[on], pack.way[on, 2], old[on]
    r, g, b = c.T
    kinds = np.stack([(r - b < .34 * r) & (c.max(1) > 26), (r > 112) & (g > .5 * r) & (b < .62 * r), (r - b >= .34 * r) & ~((r > 112) & (g > .5 * r)), c.max(1) <= 26], 0).astype(float)
    kinds = np.stack([around(p, k, .42) for k in kinds]) * np.array([1., 1.15, 1., .8])[:, None]
    kind = kinds.argmax(0)
    where = bone[on]
    # Breast and back are drawn by rule: a gilt collar and waist, the sword belt over his left shoulder, and the waist belt.
    trunk = np.isin(pack.part[np.maximum(pack.near, 0)][on], [pack.part[at[0]] for at, bones, _, _ in pack.parts() if {18, 19} <= bones and len(at) > 60])
    trunk &= p[:, 2] > 29.6
    behind = 1 - step(-3.4, -.4, p[:, 1])
    tilt = 1.75 - .25 * behind
    off = np.abs(p[:, 2] - 34.9 - .9 * behind - tilt * p[:, 0]) / np.sqrt(1 + tilt ** 2)
    neck = np.hypot(p[:, 0] + .1, (p[:, 1] + 1.9) * .9)
    ruled = np.zeros(len(p), int)
    ruled[(neck < 3) & (p[:, 2] > 38.1)] = 1
    ruled[(p[:, 2] < 30.35)] = 1
    ruled[(off < .4) & (p[:, 2] > 31.3)] = 2
    ruled[np.abs(p[:, 2] - 31.) < .42] = 2
    kind = np.where(trunk, ruled, kind)
    skirt = ~trunk & (where == 18) & (c.max(1) > 12) & ~((np.abs(p[:, 0]) < 1.1) & (p[:, 1] > 0))
    kind = np.where(skirt & (kind != 1), 0, kind)  # The old chips in the tassets' paint.
    inner = np.where(trunk & (ruled == 2) & (p[:, 2] > 31.5), 1.1 - .35 * step(.2, .4, off), 1.)
    n = np.sin(p @ [2.1, 1.3, .7]) * np.sin(p @ [-.9, 1.7, 1.9])
    form = .66 + .5 * step(-.4, .9, up) + .05 * n
    # The long tassets are lames too: a dark line where one ends on the next, and light on the edge under it.
    along = np.where(np.isin(where, [23, 28]), (p - np.where((where == 23)[:, None], [1.9, -1.7, 27.1], [-1.9, -1.9, 27.1])) @ [0, .33, -.75]
                     + np.abs(p[:, 0]) * .5, np.where((where == 18) & (p[:, 2] < 29.6), 29.6 - p[:, 2], np.inf))
    lame = np.where(np.isfinite(along), np.where(np.isfinite(along), along, 0) / 1.3 % 1, .5)
    form = form * (1 - .72 * np.exp(-((lame - .1) / .11) ** 2) + .3 * np.exp(-((lame - .36) / .12) ** 2))
    pack.rgb[on] = np.array([IRON, GILT, (92, 58, 36), (24, 22, 24)], float)[kind] * (np.where(kind == 1, .7 + .5 * step(-.4, .9, up), form) * inner)[:, None]

    on = seen & (bone == HEAD)
    p, up = pack.place[on], pack.way[on, 2]
    side, z = p[:, 0] + .6, p[:, 2]
    angle = np.degrees(np.arctan2(np.abs(side), p[:, 1] + 1.7))
    out = kit.tone(IRON, .66 + .5 * step(-.5, .9, up) + .04 * np.sin(p @ [1.9, 1.1, 2.3]))
    line = lambda colour, d, half: kit.mix(out, colour, step(half + .05, half - .05, np.abs(d)))  # noqa: E731
    out = kit.mix(out, (26, 24, 28), step(.1, .05, np.abs(z - 40.62)) * (angle < 80) * .6)  # Where upper and lower visor meet.
    for row, high in enumerate((39.5, 40.05)):
        hole = np.hypot(((angle + 7 * row) % 14 - 7) / 14 * 1.0, z - high)
        out = kit.mix(out, (18, 17, 20), step(.17, .1, hole) * (angle > 8) * (angle < 58))
    sight = step(.2, .13, np.abs(z - 41.12)) * step(66, 62, angle) * step(.12, .2, np.abs(side))
    out = kit.mix(out, (10, 10, 12), sight)
    gold = np.array(GILT, float) * (.74 + .5 * step(-.4, .9, up))[:, None]
    out = line(gold, z - 41.75, .15)
    out = line(gold, z - 38.3, .2)
    out = kit.mix(out, gold, step(.3, .22, np.abs(side)) * (z > 41.9))
    far = np.hypot(p[:, 1] + 1.9, z - 41.2)  # The pivot of the visor, a plain steel boss.
    boss = np.abs(side) > 1.8
    out = kit.mix(out, kit.tone(IRON, .4), step(.42, .36, far) * boss * .35)
    pack.rgb[on] = kit.mix(out, kit.tone(IRON, 1.05), step(.3, .24, far) * boss)


def clear_arm(m, s):
    """As the rider brings his right arm forward, the horse stretches its neck and turns a little to the left."""
    reach = kit.spline([(0, 0), (.08, 0), (.29, 1), (.37, 1), (.56, 0), (1, 0)], s)
    if reach:
        turn_neck = turn((0, 0, 1), -22 * reach) @ turn((1, 0, 0), -37 * reach)
        neck = kit.after(m[1], about(turn_neck, NECK))
        for b in (2, 3):
            m[b] = kit.after(neck, kit.after(back_of(m[1]), m[b]))
        m[3] = kit.after(m[3], about(turn((1, 0, 0), -8 * reach), POLL))


def cuirassier():
    """A cuirassier of the 1620s in black and gilt harness. His lower legs are in riding boots, as the harness of that time ended at the knee."""
    pack = Pack('cuirassier')
    v = pack.v
    stirrups(pack)
    pack.bake()
    seen, bone = pack.near >= 0, pack.bone[np.maximum(pack.near, 0)]
    part = pack.part[np.maximum(pack.near, 0)]
    old, x, y, z = pack.rgb.copy(), *np.moveaxis(pack.place, -1, 0)
    top, low = old.max(-1), old.min(-1)
    grey, up = (top - low) < .3 * top, pack.way[..., 2]
    beast = [pack.part[at[0]] for at, bones, _, _ in pack.parts() if bones <= set(HORSE) and (len(bones) > 1)]
    coat = seen & np.isin(part, beast)
    form = .72 + .75 * step(-.1, .95, up[coat]) + .16 * step(.5, 1, np.abs(pack.way[..., 0][coat]))
    form *= .72 + .28 * step(6, 20, z[coat])
    tone(pack, coat, (47, 43, 43), 1.6, .5, form, .88)
    # The mane hangs from the crest of the neck, and the tail from the croup.
    tail = coat[coat] & np.isin(bone[coat], [4, 5])
    crest = np.zeros(len(tail))
    ys, zs = y[coat], z[coat]
    rows = np.arange(2, 20, .5)
    ridge = np.array([zs[(np.abs(ys - r) < .4) & ~tail].max() for r in rows])
    crest = np.interp(ys, rows, ridge) - zs
    ragged = 3.6 + .7 * np.sin(5.1 * ys + 2.2 * zs) + .4 * np.sin(11 * ys)
    mane = (ys > 2.5) & (ys < 18.5) & (crest < ragged) & np.isin(bone[coat], [1, 2, 3])
    on = coat.copy()
    on[coat] = tail | mane
    hair(pack, on, (40, 38, 41))
    harness(pack, old)
    rest = seen & np.isin(bone, [1, 3, 31]) & (old[..., 0] > 120) & (old[..., 1] > .55 * old[..., 0]) & (old[..., 2] < .6 * old[..., 0])
    pack.rgb[rest] = old[rest] * [1.08, 1.1, .95]
    cloth = seen & (bone == 1) & (old[..., 0] > 2.2 * old[..., 1]) & (old[..., 0] > 80)
    pack.rgb[cloth] = old[cloth] * [.92, .8, 1.05]
    # Riding boots of soft brown leather below the knee cops, with a turned-over top.
    boot = seen & np.isin(bone, [24, 29]) & (z < 21.3)
    crease = .5 + .5 * np.sin(z[boot] * 5.2 + 1.3 * np.sin(y[boot] * 1.7 + x[boot]))
    pack.rgb[boot] = np.array([92, 62, 42]) * ((.62 + .55 * step(-.4, .9, up[boot])) * (.86 + .2 * crease * step(17, 19, z[boot])) * (1 - .45 * step(.35, .1, np.abs(z[boot] - 20.2))))[:, None]
    pack.bled()
    v['extra'][np.isin(pack.bone, [18, 19, 20, 23, 28]), 1] = 205
    v['extra'][np.isin(pack.bone, [24, 29]), 1] = 60
    v['extra'][np.isin(pack.part, beast), 1] = 70

    moving = pack.poses[1:140]
    nape, legs = joint(moving, HEAD, CHEST), legs_of(moving)
    hold = kit.Hold((-12.5, -4.4, 38.4), *aimed(*LEVELLED)[:, :2].T)
    rider = kit.Rider(waist=(0, -1.74, 32.13), nape=nape, right=((-3.7, -2.5, 36.0), (-8.1, -3.9, 35.7)), left=((3.8, -1.3, 35.9), (5.5, 1.5, 32.4)),
                      hold=hold, rein=(.9, 5.7, 32.), rein_axes=((.35, .1, .95), (-.35, .9, .05)),
                      hips=((1.91, -1.7, 27.1), (-1.9, -1.89, 27.1)), knees=((5.49, .75, 22.44), (-5.45, .58, 22.42)), feet=((8.3, 1.6, 17.), (-8.3, 1.6, 17.)))
    sheet = kit.Sheet(pack.rgb, AREA)
    size = sheet.size
    glove = sheet.patch('glove', 192, 128, kit.fist_paint(IRON, 31, plated=True))
    cuff = sheet.patch('cuff', 128, 96, plated((.42,), (.96,), 81))

    def new(level):
        out = plate_arm(rider, False, level, sheet) + plate_arm(rider, True, level, sheet)
        for grip, axes, left, bones, elbow in ((hold.grip, rider.fist, False, (HAND, R_FORE), rider.E), (rider.rein, rider.rein_axes, True, (L_FORE, L_FORE), rider.EL)):
            out += kit.Fist(grip, axes[:, 0], axes[:, 1], left).parts(level, glove, size, bones[0], gloss=190)
            out += gauntlet(axes, grip, rider, left, level, cuff, size, bones, elbow, gloss=215, long=1.8, wide=1.12)
        return out + pistol(level, sheet, hold)

    pack.rebuild(lambda at, bones, lo, hi: bool(bones & {L_UPPER, L_FORE, R_UPPER, R_FORE, HAND, WEAPON}), new)
    clips = pack.listed['clips']
    clips['strike']['hit'] = .35
    pack.listed['paint']['quality'] = 90
    march, strike, fall = (horse_rows(pack, c) for c in ('march', 'strike', 'fall'))
    march[:] = trot(pack, march, legs)
    fall[:] = dropped(fall)
    for i, m in enumerate(march):
        rise, lag = rising(i / len(march))
        # On the march he carries it muzzle up, clear of the horse.
        rider.pose(m, m[1], hips=(0, .7 * rise, 1.4 * rise), chest=(-4 - 5 * rise, 0, 0), head=(3 + 4 * rise, 0, 0),
                   grip=(-10.4, .3 + .7 * lag, 35.8 + 1.2 * lag), axes=aimed(62, 56 + 7 * lag, 20), rein=rider.rein + [0, .3 + .4 * rise, .15])
    n = len(strike)
    for i, m in enumerate(strike):
        s = i / (n - 1)
        # The report makes the horse throw up its head and shift its weight back.
        start = kit.spline([(0, 0), (.36, 0), (.44, 1), (.62, .25), (.8, 0), (1, 0)], s)
        trunk = about(turn((1, 0, 0), 2.2 * start), np.array([0, -7, 19.]), np.array([0, -7 - .9 * start, 19 - .3 * start]))
        m[1], m[4], m[5] = trunk, trunk, kit.after(trunk, about(turn((1, 0, 0), -9 * start), DOCK))
        m[2] = kit.after(trunk, about(turn((1, 0, 0), 11 * start + kit.spline([(0, 0), (.2, -3), (.36, -3), (.5, 0), (1, 0)], s)), NECK))
        m[3] = kit.after(m[2], about(turn((1, 0, 0), 8 * start), np.array([.81, 16.8, 31.31])))
        clear_arm(m, s)
        for b in LEGS:  # The hooves stay where they are.
            m[b] = np.eye(3, 4)
        round_, up_, cant = kit.spline([(0, LEVELLED), (.1, (55, 26, 10)), (.2, (0, 2, 34)), (.355, (0, -1, 36)), (.40, (2, 38, 30)), (.47, (2, 30, 28)), (.6, (6, 14, 24)),
                                        (.78, (58, 30, 10)), (.95, LEVELLED), (1, LEVELLED)], s)
        grip = kit.spline([(0, tuple(hold.grip)), (.1, (-9.8, 4.4, 39.2)), (.2, (-4., 10.3, 38.8)), (.355, (-3.9, 10.7, 38.7)), (.40, (-4.2, 8.4, 40.6)), (.47, (-4.2, 8.9, 40.)),
                           (.6, (-4.6, 9.2, 38.4)), (.78, (-10.2, 3.6, 38.4)), (.95, tuple(hold.grip)), (1, tuple(hold.grip))], s)
        chest = kit.spline([(0, (0, 0, 0)), (.2, (-8, 0, -24)), (.355, (-9, 0, -26)), (.41, (5, 0, -18)), (.5, (1, 0, -20)), (.62, (-4, 0, -18)), (.95, (0, 0, 0)), (1, (0, 0, 0))], s)
        head = kit.spline([(0, (0, 0, 0)), (.2, (5, -3, 20)), (.355, (5, -4, 22)), (.41, (-5, 0, 15)), (.62, (2, 0, 14)), (.95, (0, 0, 0)), (1, (0, 0, 0))], s)
        elbow = kit.spline([(0, tuple(rider.E - rider.S)), (.2, (-3, 0, -3)), (.62, (-3, 0, -3)), (.95, tuple(rider.E - rider.S)), (1, tuple(rider.E - rider.S))], s)
        # Lift the muzzle before taking aim. Let the pistol rise with the recoil before he takes it back to his side.
        ready = kit.spline([(0, 0), (.1, 1), (.21, 0), (1, 0)], s)
        kick = kit.spline([(0, 0), (.36, 0), (.42, 1), (.6, .35), (.76, .9), (.95, 0), (1, 0)], s)
        up_ += 31 * ready + 16 * kick
        grip += ready * np.array([0, -2.6, 1]) + kick * np.array([-.8, -1.5, 1])
        chest += ready * np.array([12, -3, 21]) + kick * np.array([5, -2, 4])
        head -= ready * np.array([8, -2, 16]) + kick * np.array([3, -1, 3])
        rider.pose(m, trunk, (0, -.3 * start, 0), (2 * start, 0, 0), chest, head, grip, aimed(round_, up_, cant), elbow)
        if i == round(.35 * (n - 1)):
            b = np.cos(np.radians(PISTOL)) * hold.rest[:, 0] + np.sin(np.radians(PISTOL)) * hold.rest[:, 1]
            u = np.sin(np.radians(PISTOL)) * hold.rest[:, 0] - np.cos(np.radians(PISTOL)) * hold.rest[:, 1]
            print('muzzle at the shot', at(m[WEAPON], hold.grip + 9.75 * b + .92 * u).round(2))
    carried = aimed(20, -10, 30)
    for i, m in enumerate(fall):
        thrown(rider, m, i / (len(fall) - 1), carried)
    pack.write()


LEVELLED = 108, 9, 12  # The pistol as he holds it out: to his right, somewhat back and a little up. From the usual side it lies across, as in the painting.


def hair(pack, on, colour, seed=61):
    """Mane and tail in locks: each hangs from the crest, light along its middle and dark where it goes under the next one."""
    p, up = pack.place[on], pack.way[on, 2]
    along = p @ [.12, .86, .5] + .5 * np.sin(p @ [.9, .7, -.8]) + .25 * np.sin(p @ [-1.7, 1.1, 2.3] + seed)
    lock = .5 + .5 * np.cos(2 * np.pi * along / 1.15)
    fine = np.cos(2 * np.pi * along / .29 + 2 * np.sin(p @ [1.3, -.6, 1.9]))
    pack.rgb[on] = np.asarray(colour, float) * ((.5 + .75 * lock ** .7 + .1 * fine) * (.8 + .35 * step(-.4, .9, up)))[:, None]


def groomed(pack):
    """The bay's coat without the blotches that the light copies gave it, and its mane and tail in locks. The Keshig's horse takes both from here."""
    beast = [pack.part[at[0]] for at, bones, _, _ in pack.parts() if bones <= set(HORSE) and len(bones) > 1]
    r, _, b = np.moveaxis(pack.rgb, -1, 0)
    here = (pack.near >= 0) & np.isin(pack.part[np.maximum(pack.near, 0)], beast)
    bay = here & (r > 1.55 * b) & (r > 34)
    dark = here & ~bay & (pack.rgb.max(-1) < 110) & (pack.place[..., 2] > 15) & np.isin(pack.bone[np.maximum(pack.near, 0)], [1, 2, 3])
    trunk, y = pack.bone[np.maximum(pack.near, 0)] == 1, pack.place[..., 1]
    speck = dark & trunk & (y < 1.5)  # A mark on the rump, not hair.
    dark, bay = dark & ~speck, bay | speck
    tail = here & np.isin(pack.bone[np.maximum(pack.near, 0)], [4, 5])
    dark, bay = dark | tail, bay & ~tail
    bay |= here & ~dark & np.isin(pack.bone[np.maximum(pack.near, 0)], [1, 6, 9, 12, 15]) & (pack.place[..., 2] > 15)  # Nothing above the knees keeps its old marks.
    dark |= here & ~bay & (pack.place[..., 1] < 15) & (pack.place[..., 2] > 24)  # Old highlights on the mane.
    hair(pack, dark & (pack.place[..., 1] < 20.5), (46, 37, 34))
    up, side = pack.way[bay, 2], np.abs(pack.way[bay, 0])
    form = .66 + .5 * step(-.3, .9, up) + .1 * step(.4, 1, side)
    tone(pack, bay, (118, 68, 42), 1., .55, form * (.62 + .38 * step(9, 19, pack.place[bay, 2])), .88)


def warped(rows, was, now):
    """A clip's rows with the moment `was` brought to `now`, both as shares of it."""
    s = np.linspace(0, 1, len(rows))
    t = np.interp(s, [0, now, 1], [0, was, 1]) * (len(rows) - 1)
    a = np.minimum(t.astype(int), len(rows) - 2)
    out = rows[a] + (rows[a + 1] - rows[a]) * (t - a)[:, None, None, None]
    u, _, v = np.linalg.svd(out[..., :3])
    out[..., :3] = u @ v
    return out


# How a blow is told: which way the blade points in the plane of the cut (0 up, 90 ahead, 180 down), how far it leans out to his right, and
# how far the edge is turned about the blade (0: it leads as the angle grows).
def blade(swing, out, roll):
    s, c = np.sin(np.radians(swing)), np.cos(np.radians(swing))
    tilt = turn((0, 1, 0), -out)
    g = tilt @ [0, s, c]
    return kit.square(g, turn(g, roll) @ tilt @ [0, c, -s])


STEEL, BRASS, GRIP_LEATHER, GLOVE, NAVY, RED = (158, 165, 176), (188, 142, 66), (52, 38, 32), (206, 194, 168), (50, 57, 80), (150, 40, 38)
AREA = 8, 1040, 1016, 1784  # Nothing of the old sheet lies here.


def blade_paint(u, v):
    """Polished steel: the ground edge is bright, and a hollow runs along the flat to a hand's breadth from the point."""
    n = kit.noise(5, u.shape, (40, 4)) - .5
    across = np.abs((u * 2) % 1 - .0)  # 0 at the edge, 1 at the back, on both flats.
    across = np.where(u > .5, 1 - across, across)
    out = kit.tone(STEEL, .92 + .16 * n)
    hollow = kit.bump(across, .62, .17) * (v < .8)
    out = kit.mix(out, kit.tone(STEEL, .55), .75 * hollow)
    out = kit.mix(out, kit.tone(STEEL, 1.35), .8 * kit.bump(across, .34, .06) * (v < .8))
    return kit.mix(out, kit.tone(STEEL, 1.75), kit.step(.2, .06, across))


def hilt_paint(u, v):
    """Brass on the left half; leather bound with wire on the right."""
    n = kit.noise(9, u.shape, (12, 12)) - .5
    out = kit.tone(BRASS, 1 + .3 * n + .25 * np.cos(2 * np.pi * u * 2))
    wire = .5 + .5 * np.cos(2 * np.pi * (v * 11 + u * 2))
    return np.where((u > .5)[..., None], kit.mix(kit.tone(GRIP_LEATHER, 1 + .3 * n), kit.tone(BRASS, .9), wire ** 6), out)


def sabre(level, sheet, hold, bone=WEAPON):
    """A light cavalry sabre of about 1860: a slim blade 88 cm long, 2.8 cm wide and lightly curved, drawn half as wide again; a brass guard
    with a knuckle bow and two branches on the outside; and a ribbed grip."""
    size = sheet.size
    steel, hilt = sheet.patch('blade', 72, 420, blade_paint), sheet.patch('hilt', 128, 96, hilt_paint)
    brass, leather = (hilt[0], hilt[1], 62, 96), (hilt[0] + 66, hilt[1], 62, 96)
    g, k = hold.rest[:, 0], hold.rest[:, 1]
    p = np.cross(k, g)
    spot = lambda *q: hold.grip + np.array([a * g + b * k + c * p for a, b, c in q])  # noqa: E731
    many = (11, 5, 3)[level]
    s = np.r_[np.linspace(0, .86, many - 1), 1] if level < 2 else np.array([0, .55, 1.])
    curve = np.radians(25) * s - np.radians(3)
    fine = np.linspace(0, 1, 60)
    way = np.radians(25) * fine - np.radians(3)
    run = np.stack([np.cumsum(np.cos(way)), -np.cumsum(np.sin(way))], 1) / 60 * 14.2
    line = np.stack([np.interp(s, fine, run[:, j]) for j in (0, 1)], 1)
    wide = np.interp(s, [0, .86, 1], [.40, .31, .02])
    # The point lies on the back of the blade.
    line[:, 1] -= np.where(s > .9, .24, 0)
    out = [kit.rod(spot(*[(1.3 + a, b, 0) for a, b in line]), np.stack([wide, np.interp(s, [0, 1], [.12, .05])], 1), 4, steel, size, bone,
                   first=k + g * np.tan(curve).mean(), gloss=235, vs=s, us=[0, .25, .5, .75, 1])]
    bow = np.array([(1.2, .55, 0), (1.15, 1.35, 0), (.55, 1.78, 0), (-.35, 1.72, 0), (-1.15, 1.2, 0), (-1.62, .25, 0)])
    bow = bow if level == 0 else bow[[0, 1, 3, 5]] if level == 1 else bow[[1, 4]]
    sides = (5, 3, 3)[level]
    out.append(kit.rod(spot(*bow), np.full(len(bow), .15), sides, brass, size, bone, first=p, gloss=170))
    plate = ((1.02, .5, .5), (1.12, .92, .8), (1.32, .86, .74), (1.36, .3, .3)) if level == 0 else ((1.12, .92, .8), (1.32, .86, .74))
    out.append(kit.rod(spot(*[(a, 0, 0) for a, _, _ in plate]), np.array([q[1:] for q in plate]), (9, 6, 4)[level], brass, size, bone, first=k, gloss=170))
    if level < 2:
        for branch in ([(1.15, .2, -.75), (.6, 1.0, -1.02), (-.1, 1.5, -.55), (-.5, 1.62, -.1)], [(1.15, -.35, -.7), (.7, .5, -1.25), (.0, 1.2, -.95), (-.75, 1.46, -.1)])[:2 - level]:
            branch = branch if level == 0 else [branch[0], branch[1], branch[3]]
            out.append(kit.rod(spot(*branch), np.full(len(branch), .11), 4 if level == 0 else 3, brass, size, bone, gloss=170))
    if level == 0:
        out.append(kit.rod(spot((1.25, -.7, 0), (1.35, -1.2, 0), (1.15, -1.5, 0)), [.13, .13, .2], 4, brass, size, bone, first=p, gloss=170))
    if level < 2:  # Farther away the fist hides it.
        handle = [(-1.4, 0, 0), (-.5, .04, 0), (.4, .04, 0), (1.1, 0, 0)][::(1, 3)[level]]
        out.append(kit.rod(spot(*handle), [.27, .33, .33, .28][::(1, 3)[level]], (7, 5)[level], leather, size, bone, first=k, closed=False))
        out.append(kit.rod(spot((-1.85, 0, 0), (-1.65, 0, 0), (-1.35, 0, 0)), [.22, .42, .36], (7, 4)[level], brass, size, bone, first=k, gloss=170))
    return out


def sleeve_paint(cloth, cuff, piping, seed):
    """A coat's sleeve: folds that gather in the crook, and a cuff with piping."""
    def paint(u, v):
        n = kit.noise(seed, u.shape, (14, 5)) * .6 + kit.noise(seed + 1, u.shape, (40, 14)) * .4 - .5
        fold = np.cos(2 * np.pi * (v * 17 + .8 * np.sin(2 * np.pi * u) + 1.4 * n)) * kit.bump(v, .5, .16)
        out = kit.tone(cloth, 1 + .22 * n + .16 * fold + .12 * np.cos(2 * np.pi * u))
        seam = kit.bump(np.minimum(u, 1 - u), .25, .008)
        out = kit.mix(out, kit.tone(cloth, .5), .5 * seam)
        if cuff is not None:
            out = kit.mix(out, kit.tone(cuff, 1 + .2 * n), kit.step(.875, .88, v))
            out = kit.mix(out, piping, kit.bump(v, .872, .012) > .5)
        return out
    return paint


def gauntlet(axes, grip, rider, left, level, box, size, bones, elbow, gloss=0, long=2.1, wide=1.15):
    """A glove's flared cuff. It lies on the forearm, and only its narrow end goes with the hand, so that the wrist bends inside it."""
    hand, fore = bones
    wrist = rider.wrist(axes, grip, left)
    back = kit.unit(elbow - wrist)
    line = np.array([wrist - back * .45, wrist + back * .2, wrist + back * .7, wrist + back * long, wrist + back * (long - .1), wrist + back * (long - .7)])
    round_ = np.array([(.46, .54), (.62, .7), (.74, .8), (wide, wide), (wide - .08, wide - .08), (.5, .5)])
    share, vs = np.array([1, .5, .1, 0, 0, 0]), np.array([.02, .2, .35, 1, .98, .9])
    keep = [0, 1, 2, 3, 4, 5] if level == 0 else [0, 1, 3, 5] if level == 1 else [0, 3]
    held = fore if hand == fore else {hand: share[keep], fore: 1 - share[keep]}
    return [kit.rod(line[keep], round_[keep], (10, 5, 4)[level], box, size, held, first=np.cross(axes[:, 1], axes[:, 0]), gloss=gloss, closed=False, vs=vs[keep],
                    open_=np.array([115, 118, 120, 120, 60, 40])[keep])]


def glove_paint(colour, seed, edge=None):
    def paint(u, v):
        n = kit.noise(seed, u.shape, (8, 10)) - .5
        out = kit.tone(colour, 1 + .22 * n - .25 * kit.bump(v, .12, .06))
        out = kit.mix(out, kit.tone(colour, .5), .6 * kit.bump(v, .9, .02))
        return out if edge is None else kit.mix(out, edge, kit.step(.88, .9, v))
    return paint


def stirrups(pack):
    """The stirrup hangs from the saddle and holds his foot. It had hung on the foot, and would go with him when he is thrown."""
    for at, bones, lo, hi in pack.parts():
        if bones <= {1, 24, 29} and bones != {1} and len(at) < 90 and hi[2] < 24:
            pack.h[at], pack.h[at, 0], pack.h[at, 4] = 0, 1, 255
    pack.bone = pack.h[np.arange(len(pack.h)), pack.h[:, 4:].argmax(1)]


def horse_rows(pack, clip):
    c = pack.listed['clips'][clip]
    return pack.poses[c['first']:c['first'] + c['count']]


HORSE_REST = np.eye(3, 4)


LEGS = range(6, 18)
CHAINS = (6, 7, 8), (9, 10, 11), (12, 13, 14), (15, 16, 17)  # Left and right foreleg, left and right hind leg, from the top down to the foot.
NECK, POLL, DOCK = np.array([0, 9.05, 22.01]), np.array([.74, 16.14, 31.84]), np.array([0, -12.52, 24.9])
SWING = .46


def strides(rows, legs, lifts, reach, high, rock):
    """A horse's gait. Each foot stands where it stood, leaves the stone at its share of the round in `lifts`, and comes back to the same place,
    for the stone travels with it; so what is seen is the foot going back and up as it pushes off and out before it as it lands. `reach` and
    `high` say how far, for each leg. `rock(share)` gives the trunk's place, and the turns in degrees of trunk, neck, head and tail."""
    out = rows.copy()
    for i in range(len(rows)):
        s = i / len(rows)
        move, pitch, neck, head, tail = rock(s)
        centre = np.array([0, -1, 20.])
        out[i, 1] = trunk = about(turn((1, 0, 0), pitch), centre, centre + move)
        out[i, 2] = kit.after(trunk, about(turn((1, 0, 0), neck), NECK))
        out[i, 3] = kit.after(out[i, 2], about(turn((1, 0, 0), head), POLL))
        out[i, 4] = kit.after(trunk, about(turn((0, 1, 0), tail[1]) @ turn((1, 0, 0), tail[0]), DOCK))
        out[i, 5] = kit.after(out[i, 4], about(turn((0, 1, 0), tail[1] * .8) @ turn((1, 0, 0), tail[0] * .8), np.array([0, -15.22, 19.7])))
        for k, (chain, (H, K, F)) in enumerate(zip(CHAINS, legs)):
            t = (s - lifts[k]) % 1 / SWING
            if t >= 1:
                out[i, list(chain)] = np.eye(3, 4)
                continue
            (back, ahead), up = reach[k], high[k]
            goal = F + [0, kit.spline([(0, 0), (.3, back), (.75, ahead), (1, 0)], t), up * np.sin(np.pi * min(t * 1.08, 1)) ** 1.3]
            down = kit.unit(F - H)
            side = K - H - down * (down @ (K - H))  # The knee bends to the side it stands to, or it would turn over as the leg goes past straight.
            one, two, goal = kit.bent(H, at(trunk, H), K - H, goal, H, K, F, side)
            out[i, chain[0]], out[i, chain[1]] = one, two
            out[i, chain[2]] = about(turn((1, 0, 0), kit.spline([(0, 0), (.35, -62), (.8, 8), (1, 0)], t)), F, goal)
    return out


def legs_of(poses):
    """The joints of the horse's four legs: shoulder or hip, knee or hock, and fetlock."""
    return [[joint(poses, a, b) for a, b in ((c[0], 1), (c[1], c[0]), (c[2], c[1]))] for c in CHAINS]


def trot(pack, rows, legs):
    """Two beats to a round: one foreleg and the hind leg across from it swing together."""
    pack.listed['gait'] = {'cycles': 1, 'feet': [{'bones': list(c), 'lift': p, 'swing': SWING} for c, p in zip(CHAINS, TROT)]}

    def rock(s):
        beat, sway = np.cos(4 * np.pi * (s - .23)), np.sin(2 * np.pi * s)
        return np.array([.12 * sway, 0, .55 * beat]), .7 * np.sin(4 * np.pi * s), -1.6 * beat, 1.8 * np.cos(4 * np.pi * (s - .3)), (-16 - 5 * beat, 6 * sway)

    return strides(rows, legs, TROT, ((-2.6, 3.6), (-2.6, 3.6), (-2.4, 3.2), (-2.4, 3.2)), (4.8, 4.8, 3.6, 3.6), rock)


TROT = 0., .5, .5, 0.


def dropped(rows, start=.12, low=2.2):
    """The horse goes down: its knees give first, then it rolls onto its left side, lower than with a man's leg under it. It lifts its head
    once more and lets it sink."""
    out, n = rows.copy(), len(rows)
    for i in range(n):
        s = i / (n - 1)
        give = float(kit.step(start, .4, s) * (1 - kit.step(.42, .75, s)))
        dip = about(turn((1, 0, 0), -11 * give), np.array([0, -10, 8.]), np.array([0, -10 + 1.5 * give, 8 - .8 * give - low * float(kit.step(.4, .75, s))]))
        for b in range(1, 18):
            out[i, b] = kit.after(dip, rows[i, b])
        nod = kit.spline([(0, 0), (.2, -9), (.45, 10), (.7, -4), (.82, 9), (1, -3)], s)
        for b, by, where in ((2, nod, NECK), (3, nod * .6, POLL)):
            m = about(turn((1, 0, 0), by), where)
            if b == 2:
                neck = kit.after(kit.after(out[i, 1], m), kit.after(back_of(rows[i, 1]), rows[i, 2]))
                head = kit.after(neck, kit.after(back_of(rows[i, 2]), rows[i, 3]))
                out[i, 2] = neck
            else:
                out[i, 3] = kit.after(head, m)
    return out


def rising(s):
    """How far a man is out of the saddle in a rising trot, up on one beat and down on the next, and the same a little later, for his arm."""
    return tuple(.5 - .5 * np.cos(2 * np.pi * (s - late)) for late in (0, .07))


def back_of(m):
    return np.linalg.inv(np.r_[m, [[0, 0, 0, 1]]])[:3]


def tumbled(waist, stirrup, horse, t, land):
    """Hips and feet of a man thrown forward over the horse's left shoulder, from the moment that he leaves the saddle."""
    seat = np.asarray(waist, float) - [0, 0, 3]
    x, y, z = kit.spline([(0, (.6, .2, 30.0)), (.28, (6.5, 4.5, 28.5)), (.62, (land[0] - 1, land[1], land[2] + 1.2)), (.72, (land[0], land[1], land[2])),
                          (.8, (land[0] + .3, land[1] + .2, land[2] + .7)), (.9, land), (1, land)], t)
    over = kit.spline([(0, 6), (.3, 38), (.62, 82), (1, 90)], t)
    roll = kit.spline([(0, 8), (.3, 30), (.62, 62), (.8, 36), (1, 30)], t)
    # He leaves the saddle little by little: at first he still goes with the horse.
    left = float(kit.step(0, .35, t))
    body = about(blend(horse[:, :3], turn((1, 0, 0), -over) @ turn((0, 0, 1), roll), left), seat, at(horse, seat + [0, 1.2, .7]) * (1 - left) + np.array([x, y, z]) * left)
    # Feet trail behind, one knee drawn up; they are told on the body.
    free, near = float(kit.step(0, .3, t)), float(kit.step(0, .2, t))
    feet = []
    for rest, a in zip(np.asarray(stirrup, float), ((3.6, -3.2, 17.6), (-3.4, 1.2, 17.2))):
        held = at(horse, rest)
        feet.append((at(body, np.array(a) * free + rest * (1 - free)) if free else held) * near + held * (1 - near))
    return body, feet


# His empty right hand, on the body: up and out of the way of what it held, then out for the ground above his head as he lies.
FLUNG = [(0, (-6.5, 7, 40)), (.15, (-10.5, -3, 44)), (.42, (-9.5, 4, 42.5)), (.7, (-6.5, 4.5, 43)), (1, (-6.8, 3.6, 41.5))]


def thrown(rider, m, s, carried, land=(17.5, 4., 3.6), weapon=((-12., 21., .7), (-.75, .66, .02)), gone=.26):
    """A row of the rider's fall. He is thrown forward over the horse's left shoulder, lands on his left side and rolls half onto his face.
    What he held flies on and comes to lie beyond him."""
    horse = m[1]
    if s < gone:
        # The horse sinks under him: he is thrown up its neck, his arm flung out.
        t = float(kit.step(0, gone, s))
        rider.pose(m, horse, hips=(0, 1.2 * t, .7 * t), chest=(-26 * t, 8 * t, 0), head=(16 * t, 0, 0),
                   grip=rider.hold.grip + np.array([.5, 5.5, 1.5]) * t, axes=blend(rider.hold.rest, carried, t))
        now = s, at(m[WEAPON], rider.hold.grip), m[WEAPON][:, :3] @ rider.hold.rest
        rider.held = [rider.held[-1] if s else now, now]
        return m
    t = (s - gone) / (1 - gone)
    body, feet = tumbled(rider.waist, rider.feet, horse, t, land)
    chest = kit.spline([(0, (-26, 8, 0)), (.4, (-8, 0, 0)), (.64, (14, 0, 0)), (.8, (-4, 0, 0)), (1, (2, 0, 0))], t)
    # The arms reach out for the ground, above his head as he lies.
    right = kit.spline(FLUNG, t)
    left = kit.spline([(0, tuple(rider.rein)), (.25, (4, 6, 37)), (.6, (4, 5, 43)), (1, (2.5, 5, 42.5))], t)
    near = float(kit.step(0, .3, t))  # His hands leave the places over the horse where they were.
    hand = at(body, right) * near + at(horse, rider.hold.grip + [.5, 5.5, 1.5]) * (1 - near)
    other = at(body, left) * near + at(horse, rider.rein) * (1 - near)
    ease = float(kit.step(0, .45, t))  # The elbows come out to his sides little by little.
    out = [ease * np.array(to) + (1 - ease) * kit.unit(a) * 3 for to, a in (((-3, 1, .5), rider.E - rider.S), ((3, 1, .5), rider.EL - rider.SL))]
    (fx, fy, fz), lie = weapon
    # It leaves his hand from where that is, as it is turned and as fast as it goes, and falls as things do.
    (before, was, _), (since, start, turned) = rider.held
    end = gone + .7 * (1 - gone)
    fly, pace = min((s - since) / (end - since), 1), (start - was) / (since - before) * (end - since)
    w = start + pace * fly + (np.array([fx, fy, fz]) - start - pace) * fly ** 2
    axes = blend(turned, kit.square(lie, (.66, .75, .1)), float(kit.step(0, 1, fly)))
    rider.pose(m, HORSE_REST, seat=body, chest=chest, head=kit.spline([(0, (16, 0, 0)), (.6, (24, 0, 0)), (1, (8, 0, 20))], t),
               grip=hand, axes=blend(horse[:, :3] @ carried, body[:, :3] @ carried, near), elbow=out[0], rein=other, feet=feet, elbow_left=out[1],
               weapon=about(axes @ rider.hold.rest.T, rider.hold.grip, w))
    m[REINS] = m[1]
    return m


def blend(a, b, t):
    """From one set of axes to another, by the shortest turn."""
    r = b @ a.T
    w = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]])
    size = np.linalg.norm(w)
    angle = np.degrees(np.arctan2(size, np.trace(r) - 1))
    return turn(w / size, angle * t) @ a if size > 1e-9 else a


RAISED = 14, -14, 170  # The sabre as he carries it: up, over his head, its edge to the rear as in the painting.


def cavalry():
    pack = Pack('cavalry')
    v = pack.v
    stirrups(pack)
    nape, legs = joint(pack.poses[1:140], HEAD, CHEST), legs_of(pack.poses[1:140])
    # The peak of the cap hid his face from above: shorten it, then lift his chin.
    cap = np.concatenate([at for at, bones, lo, hi in pack.parts() if bones == {HEAD} and lo[2] > 40])
    p = v['p'][cap]
    v['p'][cap, 1] = np.where(p[:, 1] > .4, .4 + .55 * (p[:, 1] - .4), p[:, 1])
    tilted(pack, HEAD, about(turn((1, 0, 0), 13), nape))
    pack.bake()
    seen, bone, part = pack.near >= 0, pack.bone[np.maximum(pack.near, 0)], pack.part[np.maximum(pack.near, 0)]
    old, up = pack.rgb.copy(), pack.way[..., 2]
    r, g, b = np.moveaxis(old, -1, 0)
    groomed(pack)
    man = seen & np.isin(bone, [18, 19, 20])
    navy = man & (b > 1.08 * r)
    tone(pack, navy, (47, 54, 76), .8, .8, .72 + .55 * step(-.3, .9, up[navy]))
    skin = seen & (bone == HEAD) & (r > 1.25 * b) & (g > .5 * r) & (r > 95)
    pack.rgb[skin] = np.minimum(old[skin] * [1.25, 1.25, 1.2], 235)
    # Both belts anew, along the lines that the old ragged ones had, over clean cloth.
    trunk = [pack.part[at[0]] for at, bones, _, _ in pack.parts() if {18, 19} <= bones]
    x, y, z = np.moveaxis(pack.place, -1, 0)
    coat = seen & np.isin(part, trunk) & (z < 38.9) & ~((r > 2 * g) & (r > 80)) & ((z > 33.3) | ((old.min(-1) > 95) & (z > 31)))
    pack.rgb[coat] = np.array([47, 54, 76]) * (.72 + .55 * step(-.3, .9, up[coat]))[:, None]
    behind = 1 - step(-3.4, -.4, y)
    for (a, slope, half), (a_, slope_, _), colour in (((34.75, 2.1, .36), (36., 1.6, .36), (92, 60, 40)), ((33., -.82, .44), (32.7, -.86, .44), (206, 196, 172))):
        tilt = slope + (slope_ - slope) * behind
        off = np.abs(z - a - (a_ - a) * behind - tilt * x) / np.sqrt(1 + tilt ** 2)
        on = seen & np.isin(part, trunk) & (z > 32.6 if colour[0] < 100 else z > 31.1) & (z < 39.2) & (off < half + .05)
        shade = (1.08 - .3 * step(half * .5, half, off[on])) * (.78 + .4 * step(-.3, .9, up[on]))
        pack.rgb[on] = kit.mix(pack.rgb[on], np.array(colour, float) * shade[:, None], 1 - step(half - .05, half + .05, off[on]))
    pack.bled()
    v['open'][pack.bone == HEAD] = np.maximum(v['open'][pack.bone == HEAD], 95)
    v['extra'][np.isin(pack.bone, HORSE), 1] = 60

    hold = kit.Hold((-9.9, -7.9, 40.2), *blade(*RAISED)[:, :2].T)
    rider = kit.Rider(waist=(-.25, -1.67, 32.1), nape=nape, right=((-4.3, -2.0, 35.6), (-8.2, -4.6, 34.9)), left=((2.6, -2.5, 35.9), (4.5, .2, 32.3)),
                      hold=hold, rein=(.9, 5.7, 32.), rein_axes=((.35, .1, .95), (-.35, .9, .05)),
                      hips=((2.03, -1.87, 27.24), (-1.78, -1.73, 26.97)), knees=((5.48, .5, 22.44), (-5.44, .79, 22.41)), feet=((8.3, 1.6, 17.), (-8.3, 1.6, 17.)))
    sheet = kit.Sheet(pack.rgb, AREA)
    size = sheet.size
    cloth = sheet.patch('sleeve', 176, 260, sleeve_paint(NAVY, NAVY, RED, 21))
    glove = sheet.patch('glove', 192, 128, kit.fist_paint(GLOVE, 31))
    cuff = sheet.patch('cuff', 128, 96, glove_paint(GLOVE, 41))
    sheath = sheet.patch('scabbard', 48, 260, kit.metal((128, 134, 142), 51, bands=(.04, .24, .27, .5, .53, .97)))
    sleeve = [(0, 1.55, 1.75), (.12, 1.65, 1.75), (.35, 1.3, 1.35), (.52, 1.18, 1.25), (.62, 1.18, 1.15), (.78, .92, .9), (.86, .6, .58), (1, .42, .42)]

    def new(level):
        n, dense = (10, 6, 4)[level], (1, .5, 0)[level]
        out = [kit.arm(rider.S, rider.E, rider.W, rider.E - rider.S, sleeve, n, cloth, size, (CHEST, R_UPPER, R_FORE, HAND), dense=dense),
               kit.arm(rider.SL, rider.EL, rider.WL, rider.EL - rider.SL, sleeve, n, cloth, size, (CHEST, L_UPPER, L_FORE, None), dense=dense)]
        for grip, axes, left, bones, elbow in ((hold.grip, rider.fist, False, (HAND, R_FORE), rider.E), (rider.rein, rider.rein_axes, True, (L_FORE, L_FORE), rider.EL)):
            out += kit.Fist(grip, axes[:, 0], axes[:, 1], left).parts(level, glove, size, bones[0])
            out += gauntlet(axes, grip, rider, left, level, cuff, size, bones, elbow, long=1.9)
        hang = np.array([(4.2, -2.2, 30.2), (7.4, -4.4, 25.8), (9.9, -7., 21.4), (10.8, -10., 17.2), (11.0, -13.2, 13.4)])
        hang = hang if level < 2 else hang[[0, 4]]
        out.append(kit.rod(hang, np.stack([np.interp(np.linspace(0, 1, len(hang)), [0, 1], [.46, .36]), np.full(len(hang), .2)], 1), (6, 4, 3)[level], sheath, size, 1,
                           first=(0, .75, .66), gloss=190))
        return out + sabre(level, sheet, hold)

    pack.rebuild(lambda at, bones, lo, hi: bool(bones & {L_UPPER, L_FORE, R_UPPER, R_FORE, HAND, WEAPON}), new)
    # A man's foot is held by the stirrup, not the stirrup by the foot.
    clips = pack.listed['clips']
    clips['strike']['hit'] = .35
    pack.listed['paint']['quality'] = 90  # The new patches must not make the file larger.
    march, strike, fall = (horse_rows(pack, c) for c in ('march', 'strike', 'fall'))
    strike[:, 1:18] = warped(strike[:, 1:18], .423, .35)
    march[:] = trot(pack, march, legs)
    fall[:] = dropped(fall)
    for i, m in enumerate(march):
        rise, lag = rising(i / len(march))
        rider.pose(m, m[1], hips=(0, .9 * rise, 1.9 * rise), chest=(-6 - 7 * rise, 0, 0), head=(4 + 6 * rise, 0, 0),
                   grip=hold.grip + [.4, .6 + .9 * lag, .2 + 1.5 * lag], axes=blade(RAISED[0] - 4 + 8 * lag, *RAISED[1:]), rein=rider.rein + [0, .3 + .4 * rise, .15])
    n = len(strike)
    for i, m in enumerate(strike):
        s = i / (n - 1)
        clear_arm(m, s)
        # Draw back early and stay low after the cut. The strike itself keeps its clock.
        s += kit.spline([(0, 0), (.14, .035), (.25, 0), (.4, 0), (.56, -.065), (.70, -.055), (.94, 0), (1, 0)], s)
        swing, out, roll = kit.spline([(0, RAISED), (.08, (-8, 0, 120)), (.2, (-72, 12, 6)), (.26, (-60, 12, 0)), (.35, (66, 10, 0)), (.42, (140, 0, 0)),
                                       (.52, (215, -10, 0)), (.64, (262, 4, 10)), (.8, (335, 4, 100)), (.94, (373, -14, 168)), (1, (374, -14, 170))], s)
        grip = kit.spline([(0, tuple(hold.grip)), (.1, (-8.6, -6.6, 42.6)), (.2, (-6.6, -5.2, 43.4)), (.26, (-6.6, -3.8, 43.6)), (.35, (-7.0, 7.4, 37.2)), (.42, (-7.8, 6.2, 31.4)),
                           (.52, (-9.4, -2.4, 29.2)), (.64, (-10.2, -7.2, 32.4)), (.8, (-10.4, -7.6, 37.6)), (.94, tuple(hold.grip)), (1, tuple(hold.grip))], s)
        hips = kit.spline([(0, (0, 0, 0)), (.2, (0, -.4, 1.5)), (.35, (-.4, 1.5, 1.5)), (.46, (-.5, 1.3, .3)), (.7, (0, .2, 0)), (1, (0, 0, 0))], s)
        chest = kit.spline([(0, (0, 0, 0)), (.2, (9, 2, 20)), (.26, (8, 2, 18)), (.36, (-24, -5, -24)), (.46, (-27, -9, -20)), (.64, (-9, -4, 8)), (.85, (0, 0, 3)), (1, (0, 0, 0))], s)
        head = kit.spline([(0, (0, 0, 0)), (.2, (-7, 0, -18)), (.36, (17, 3, 20)), (.46, (18, 4, 15)), (.64, (7, 2, -6)), (.85, (0, 0, -2)), (1, (0, 0, 0))], s)
        elbow = kit.spline([(0, tuple(rider.E - rider.S)), (.2, (-3.4, -2, 1.5)), (.35, (-3.4, 0, -1.6)), (.55, (-3.2, -1, -2.6)), (.75, (-3.2, -1, -2.6)), (1, tuple(rider.E - rider.S))], s)
        wind = kit.spline([(0, 0), (.2, 1), (.25, .85), (.32, 0), (1, 0)], s)
        swing += 18 * wind
        out += 10 * wind
        grip += wind * np.array([-2, -2, 1.2])
        chest += wind * np.array([8, -6, 9])
        head += wind * np.array([-7, 4, -6])
        if i:  # As his arm swings past straight, the elbow stays on the side it was on.
            elbow = kit.unit(elbow) + 2.5 * rider.was * (1 - float(kit.step(.8, .97, s)))
        rider.pose(m, m[1], hips, (0, 0, 0), chest, head, grip, blade(swing, out, roll), elbow, rein=rider.rein + [0, kit.spline([(0, 0), (.2, -.8), (.36, 1.2), (.7, 0), (1, 0)], s), 0])
    carried = blade(70, 25, 90)
    for i, m in enumerate(fall):
        thrown(rider, m, i / (len(fall) - 1), carried)
    pack.write()


if __name__ == '__main__':
    for name in sys.argv[1:] or ('cuirassier', 'cavalry'):
        {'cuirassier': cuirassier, 'cavalry': cavalry}[name]()
