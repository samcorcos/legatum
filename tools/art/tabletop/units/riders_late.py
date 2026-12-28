"""Repaint, reshape and re-pose the 3D map's Cuirassier and Cavalry, starting from the packs at a pinned commit.

    python3 tools/art/tabletop/units/riders_late.py [cuirassier] [cavalry]
    python3 tools/art/tabletop/idle.py cuirassier cavalry       afterwards: a new stance needs a new standing clip

It needs NumPy and Pillow. The same versions give the same bytes twice. Units are map units: x to the rider's left, y ahead, z up.
Most of the work is paint: every texel is told where on the figure it lies, so tone can follow the shape, across the seams of the sheet.
"""
from pathlib import Path
import hashlib, io, json, subprocess, sys
import numpy as np
from PIL import Image

SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
PACKS = Path('assets/tabletop')
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('open', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
CHEST, HEAD, L_UPPER, L_FORE, R_UPPER, R_FORE, HAND, WEAPON, REINS = 19, 20, 21, 22, 25, 26, 27, 30, 31
HORSE = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]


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
        """Carry the paint a few texels past every edge, where the coarser copies of the sheet look."""
        done = self.near >= 0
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


def tone(pack, on, colour, size, fine, form):
    """One plain colour with the finest of the old brushwork, lit by a factor that follows the shape."""
    old = light(pack.rgb[on])
    detail = (np.maximum(old, 6) / np.maximum(around(pack.place[on], old, size), 6)) ** fine
    pack.rgb[on] = np.asarray(colour, float) * (np.clip(detail, .6, 1.6) * form)[:, None]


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


def thicker(pack, on, by):
    """Make a long thin part thicker about its own bent middle line."""
    p = pack.v['p'][on].astype(float)
    mean = p.mean(0)
    along = (p - mean) @ np.linalg.svd(p - mean, full_matrices=False)[2][0]
    fit = np.vander(along, 3)
    middle = fit @ np.linalg.lstsq(fit, p, rcond=None)[0]
    pack.v['p'][on] = middle + (p - middle) * np.asarray(by)[:, None]


def level_of(pack, on):
    """0 for the close copy, 1 for the middle one, 2 for the far one."""
    return np.searchsorted([lv['corners'][0] for lv in pack.listed['models'][pack.name]['levels']], on, 'right') - 1


def eased(keys, share):
    """A value between keys (share of the clip, value), slow at both ends of each stretch."""
    times, values = zip(*keys)
    k = min(np.searchsorted(times, share, 'right') - 1, len(times) - 2)
    return values[k] + (values[k + 1] - values[k]) * step(times[k], times[k + 1], share)


# --- The two riders --------------------------------------------------------------


def shot(pack):
    """The Cuirassier's blow. The arm that he holds out to his right swings round to the enemy, straight and level, and fires at 0.35 of the
    clip, when the map lets the ball go. The pistol kicks up, he rocks back, and he brings it down and home again."""
    clip = pack.listed['clips']['strike']
    first, count = clip['first'], clip['count']
    clip['hit'] = .35
    moving = pack.poses[1:first + count].copy()
    waist, nape = joint(moving, CHEST, 18), joint(moving, HEAD, CHEST)
    shoulder, elbow, wrist = (joint(moving, a, b) for a, b in ((R_UPPER, CHEST), (R_FORE, R_UPPER), (HAND, R_FORE)))
    left, bend, rein = (joint(moving, a, b) for a, b in ((L_UPPER, CHEST), (L_FORE, L_UPPER), (REINS, L_FORE)))
    x, z = np.array([1., 0, 0]), np.array([0, 0, 1.])
    barrel = pack.v['p'][pack.bone == WEAPON].astype(float)
    way = np.linalg.svd(barrel - barrel.mean(0), full_matrices=False)[2][0]
    way *= -np.sign(way[0])  # It points to his right, and a little up.
    round_, level = np.degrees(np.arctan2(way[0], way[1])), np.degrees(np.arcsin(way[2]))
    for i in range(count):
        s, m = i / (count - 1), pack.poses[first + i]
        aim = eased(((0, 0), (.2, 1), (.58, 1), (.95, 0), (1, 0)), s)
        lift = eased(((0, 0), (.1, 14), (.2, 0), (.365, 0), (.43, 34), (.58, 4), (.76, 16), (.95, 0), (1, 0)), s)
        rock = eased(((0, 0), (.2, -3), (.365, -3), (.435, 9), (.58, 0), (1, 0)), s)
        chest = about(turn(z, -20 * aim) @ turn(x, rock), waist)
        m[CHEST] = chest
        m[HEAD] = about(turn(x, -4 * aim) @ turn(x, rock * .4), nape, at(chest, nape))
        over = turn(z, round_ * aim) @ turn(np.cross(way, z), -level * aim)
        m[R_UPPER] = about(turn(x, lift * .45) @ over if aim else np.eye(3), shoulder, at(chest, shoulder))
        m[R_FORE] = about(turn(x, lift * .8) @ over if aim else np.eye(3), elbow, at(m[R_UPPER], elbow))
        m[HAND] = m[WEAPON] = about(turn(x, lift) @ over if aim else np.eye(3), wrist, at(m[R_FORE], wrist))
        # The other hand stays on the reins, and its elbow takes up what the shoulder does.
        start, goal = at(chest, left), at(m[REINS], rein)
        a, b, far = np.linalg.norm(bend - left), np.linalg.norm(rein - bend), np.linalg.norm(goal - start)
        far_ = min(far, .999 * (a + b))
        along = (goal - start) / far
        d = (a * a - b * b + far_ ** 2) / (2 * far_)
        side = at(chest, bend) - start
        side -= along * (along @ side)
        knee = start + along * d + side / np.linalg.norm(side) * np.sqrt(max(a * a - d * d, 0))
        m[L_UPPER] = about(onto(bend - left, knee - start), left, start)
        m[L_FORE] = about(onto(rein - bend, goal - knee), rein, goal)


def onto(a, b):
    """The shortest turn from one direction to another."""
    axis = np.cross(a, b)
    size = np.linalg.norm(axis)
    return turn(axis, np.degrees(np.arctan2(size, a @ b))) if size > 1e-9 else np.eye(3)


def cuirassier():
    pack = Pack('cuirassier')
    v = pack.v
    on = np.flatnonzero(pack.bone == WEAPON)
    thicker(pack, on, np.array([1.2, 1.35, 1.6])[level_of(pack, on)])
    pack.bake()
    seen, bone = pack.near >= 0, pack.bone[np.maximum(pack.near, 0)]
    part = pack.part[np.maximum(pack.near, 0)]
    old, x, y, z = pack.rgb.copy(), *np.moveaxis(pack.place, -1, 0)
    top, low = old.max(-1), old.min(-1)
    grey, up = (top - low) < .3 * top, pack.way[..., 2]
    beast = [pack.part[at[0]] for at, bones, _, _ in pack.parts() if bones <= set(HORSE) and (len(bones) > 1)]
    coat = seen & np.isin(part, beast) & grey
    form = .72 + .75 * step(-.1, .95, up[coat]) + .16 * step(.5, 1, np.abs(pack.way[..., 0][coat]))
    form *= .72 + .28 * step(6, 20, z[coat])
    tone(pack, coat, (47, 43, 43), 1.6, .9, form)
    man = seen & np.isin(bone, [18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29])
    plate = man & grey & (top > 30)
    shine = light(old[plate])
    pack.rgb[plate] = np.array([.96, 1., 1.06]) * (20 + .93 * shine * (.66 + .5 * step(-.3, .9, up[plate])))[:, None]
    gilt = seen & (old[..., 0] > 120) & (old[..., 1] > .55 * old[..., 0]) & (old[..., 2] < .6 * old[..., 0]) & (bone != 0) & (bone != WEAPON)
    pack.rgb[gilt] = old[gilt] * [1.08, 1.1, .95]
    cloth = seen & (bone == 1) & (old[..., 0] > 2.2 * old[..., 1]) & (old[..., 0] > 80)
    pack.rgb[cloth] = old[cloth] * [.92, .8, 1.05]
    pack.bled()
    # How far each corner shines: bright plate, and the bloom on a groomed coat.
    v['extra'][np.isin(pack.bone, [18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30]), 1] = 205
    v['extra'][np.isin(pack.part, beast), 1] = 95
    shot(pack)
    pack.write()


def groomed(pack):
    """The bay's coat without the blotches that the light copies gave it. The Keshig's horse takes it from here."""
    beast = [pack.part[at[0]] for at, bones, _, _ in pack.parts() if bones <= set(HORSE) and len(bones) > 1]
    r, _, b = np.moveaxis(pack.rgb, -1, 0)
    bay = (pack.near >= 0) & np.isin(pack.part[np.maximum(pack.near, 0)], beast) & (r > 1.55 * b) & (r > 34)
    up, side = pack.way[bay, 2], np.abs(pack.way[bay, 0])
    form = .66 + .5 * step(-.3, .9, up) + .1 * step(.4, 1, side)
    tone(pack, bay, (118, 68, 42), 1., .8, form * (.62 + .38 * step(9, 19, pack.place[bay, 2])))


def cavalry():
    pack = Pack('cavalry')
    v = pack.v
    blade = np.concatenate([at for at, bones, lo, hi in pack.parts() if bones == {WEAPON} and hi[2] > 45])
    for k, by in enumerate((1.7, 2.1, 2.8)):
        on = blade[level_of(pack, blade) == k]
        thicker(pack, on, np.full(len(on), by))
    nape = joint(pack.poses[1:140], HEAD, CHEST)
    # The peak of the cap hid his face from above: shorten it, then lift his chin.
    cap = np.concatenate([at for at, bones, lo, hi in pack.parts() if bones == {HEAD} and lo[2] > 40])
    p = v['p'][cap]
    v['p'][cap, 1] = np.where(p[:, 1] > .4, .4 + .55 * (p[:, 1] - .4), p[:, 1])
    tilted(pack, HEAD, about(turn((1, 0, 0), 13), nape))
    pack.bake()
    seen, bone = pack.near >= 0, pack.bone[np.maximum(pack.near, 0)]
    old, z, up = pack.rgb.copy(), pack.place[..., 2], pack.way[..., 2]
    r, g, b = np.moveaxis(old, -1, 0)
    groomed(pack)
    man = seen & np.isin(bone, [18, 19, 20, 21, 22, 25, 26])
    navy = man & (b > 1.08 * r)
    tone(pack, navy, (47, 54, 76), .8, .8, .72 + .55 * step(-.3, .9, up[navy]))
    skin = seen & (bone == HEAD) & (r > 1.25 * b) & (g > .5 * r) & (r > 95)
    pack.rgb[skin] = np.minimum(old[skin] * [1.25, 1.25, 1.2], 235)
    edge = seen & (bone == WEAPON) & (z > 41.5)
    pack.rgb[edge] = [222, 226, 230]
    pack.bled()
    v['extra'][blade, 1] = 230
    v['open'][pack.bone == HEAD] = np.maximum(v['open'][pack.bone == HEAD], 95)
    v['extra'][np.isin(pack.bone, HORSE), 1] = 60
    pack.write()


if __name__ == '__main__':
    for name in sys.argv[1:] or ('cuirassier', 'cavalry'):
        {'cuirassier': cuirassier, 'cavalry': cavalry}[name]()
