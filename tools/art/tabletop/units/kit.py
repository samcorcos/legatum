"""What civil_modern.py works with: a foot pack read from Git, new stances for it, and paint laid on in space instead of on the sheet.

A new stance is baked into the standing shape. `Pack.stand` is given one edit of a row of poses. It makes the shape's own new stance
from the standing row, and puts every other row through the same edit, so the clips still fit. Paint is a rule from places on the
standing figure to colours, so the three levels, each with its own part of the sheet, agree and no seam shows."""
import hashlib, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import idle  # noqa: E402
from idle import BONES, about, at, onto, turned  # noqa: E402

CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('open', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
B = {b: i for i, b in enumerate(BONES)}
ease = lambda x: (lambda t: t * t * (3 - 2 * t))(np.clip(x, 0, 1))  # noqa: E731


def step(v, a, b):
    """0 at a, 1 at b, and smooth between."""
    return ease((np.asarray(v, float) - a) / (b - a))


def mix(a, b, t):
    t = np.asarray(t, float)
    return np.asarray(a, float) * (1 - t[..., None]) + np.asarray(b, float) * t[..., None]


def rgb(*c):
    return np.array(c) / 255.


def noise(p, size, seed=1):
    """Smooth noise from -1 to 1. `size` is how far apart its bumps are, one number or one for each axis."""
    grid = np.random.RandomState(seed).rand(32, 32, 32) * 2 - 1
    q = np.asarray(p, float) / size + 7.3 * seed
    i = np.floor(q).astype(int)
    (a, b, c), (x, y, z) = (i % 32).T, ease(q - i).T
    d, e, f = (a + 1) % 32, (b + 1) % 32, (c + 1) % 32
    run = lambda i, j: grid[i, j, c] * (1 - z) + grid[i, j, f] * z  # noqa: E731
    return (run(a, b) * (1 - y) + run(a, e) * y) * (1 - x) + (run(d, b) * (1 - y) + run(d, e) * y) * x


class Pack:
    def __init__(self, unit, commit, root):
        self.unit, self.folder = unit, root / f'assets/tabletop/unit-{unit}'
        read = lambda f: subprocess.check_output(  # noqa: E731
            ['git', 'show', f'{commit}:assets/tabletop/unit-{unit}/{f}'], cwd=root)
        self.list = json.loads(read('manifest.json'))
        self.v = np.frombuffer(read('mesh.v'), CORNER).copy()
        self.i = np.frombuffer(read('mesh.i'), '<u2').copy()
        self.skin = np.frombuffer(read('skin.v'), 'u1').reshape(-1, 8).copy()
        self.sheet = np.asarray(Image.open(io.BytesIO(read('paint.webp'))).convert('RGB')) / 255.
        poses = np.frombuffer(read('poses.f32'), '<f4').reshape(-1, self.list['bones'], 3, 4).astype(float)
        self.list['clips'].pop('idle', None)
        self.poses = poses[:max(c['first'] + c['count'] for c in self.list['clips'].values())]
        rows = [self.rows(c) for c in ('march', 'strike')]
        self.J = idle.joints(np.concatenate(rows))
        self.levels = next(iter(self.list['models'].values()))['levels']
        self.bone = self.skin[np.arange(len(self.skin)), self.skin[:, 4:].argmax(1)]

    def rows(self, clip):
        c = self.list['clips'][clip]
        return self.poses[c['first']:c['first'] + c['count']]

    def corners(self, level):
        a, n = self.levels[level]['corners']
        return slice(a, a + n)

    def stand(self, edit):
        """`edit(row, clip, share)` changes one row of poses in place. The standing row, with no clip, is the new stance."""
        new = self.poses[0].copy()
        edit(new, None, 0.)
        whole = lambda m: np.concatenate([m, np.tile([[[0, 0, 0, 1.]]], (len(m), 1, 1))], 1)  # noqa: E731
        back = np.linalg.inv(whole(new))
        self.poses[0] = np.eye(3, 4)  # The mesh itself will now stand in this pose.
        for clip, c in self.list['clips'].items():
            for k in range(c['count']):
                row = self.poses[c['first'] + k].copy()
                edit(row, clip, k / (c['count'] - (0 if c.get('loop') else 1)))
                self.poses[c['first'] + k] = row @ back
        share = self.skin[:, 4:] / 255.
        m = np.einsum('ij,ijkl->ikl', share, new[self.skin[:, :4]])
        self.v['p'] = np.einsum('ikl,il->ik', m[:, :, :3], self.v['p']) + m[:, :, 3]
        n = np.einsum('ikl,il->ik', m[:, :, :3], self.v['n'] / 127.)
        self.v['n'] = np.round(n / np.linalg.norm(n, axis=1, keepdims=True) * 127)
        self.J = {b: at(new[B[b]], j) for b, j in self.J.items()}

    def turn(self, row, bones, joint, v):
        """Turn bones about a joint that the first of them has, by v degrees about the first bone's own axes as it stands."""
        first = row[bones[0]]
        r, place = first[:, :3] @ turned(np.radians(np.asarray(v, float))) @ first[:, :3].T, at(first, joint)
        for b in bones:
            row[b] = np.c_[r @ row[b, :, :3], r @ (row[b, :, 3] - place) + place]

    def arm(self, row, was, s):
        """The arm from the shoulder, where the chest now has it, to the hand. The elbow keeps to its side and nothing rolls."""
        a, b, c = (f'{n}_{s}' for n in ('upperarm', 'lowerarm', 'hand'))
        J, chest = self.J, B['spine_03']
        carry = lambda p: at(row[chest], np.linalg.solve(was[chest, :, :3], p - was[chest, :, 3]))  # noqa: E731
        start, goal = at(row[chest], J[a]), at(row[B[c]], J[c])
        elbow = carry(at(was[B[a]], J[b]))
        one, two = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b])
        far = np.linalg.norm(goal - start)
        if far > (one + two) * .9995:  # The hand comes in by what the arm lacks.
            pull = (start - goal) / far * (far - (one + two) * .9995)
            row[B[c], :, 3] += pull
            goal, far = goal + pull, far - np.linalg.norm(pull)
        along = (goal - start) / far
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        side = elbow - start - along * (along @ (elbow - start))
        knee = start + along * x + side / np.linalg.norm(side) * np.sqrt(max(one ** 2 - x ** 2, 0))
        for q, p, f, t in ((a, J[a], start, knee), (b, J[b], knee, goal)):
            old = was[B[q], :, :3]
            end = J[b] if q == a else J[c]
            row[B[q]] = about(onto(old @ (end - p) / np.linalg.norm(end - p), (t - f) / np.linalg.norm(t - f)) @ old, p, f)

    @staticmethod
    def parts(p, tri):
        """Which joined piece each corner belongs to, whatever seams its paint has."""
        same = np.unique(p.round(3), axis=0, return_inverse=True)[1].ravel()
        name = np.arange(same.max() + 1)
        while True:
            low = name[same[tri]].min(1)
            new = name.copy()
            np.minimum.at(new, same[tri].ravel(), np.repeat(low, 3))
            new = new[new]
            if (new == name).all():
                return np.unique(name[same], return_inverse=True)[1]
            name = new

    def near(self, level):
        """For each side of a level, the joined piece of the near copy that it belongs to, or lies closest to."""
        got = []
        for k in {0, level}:
            c, (f, m) = self.corners(k), self.levels[k]['indices']
            tri, v = self.i[f:f + m].reshape(-1, 3).astype(int), self.v[c]
            got.append((v, tri, np.c_[v['p'][tri].mean(1), 1.5 * (v['n'][tri] / 127.).mean(1)]))
        v, tri, middle = got[0]
        name = self.parts(v['p'], tri)[tri[:, 0]]
        return name if not level else name[np.array([((middle - p) ** 2).sum(1).round(5).argmin() for p in got[1][2]])]

    def texels(self, level):
        """Every painted texel of a level: its place on the sheet, and on the figure as it stands, its direction, bone and old colour."""
        h, w = self.sheet.shape[:2]
        c = self.corners(level)
        v, bone = self.v[c], self.bone[c]
        f, m = self.levels[level]['indices']
        joined = self.parts(v['p'], self.i[f:f + m].reshape(-1, 3).astype(int))
        who, share = np.full((h, w), -1), np.zeros((h, w, 3))
        tri = self.i[f:f + m].reshape(-1, 3).astype(int)
        uv = v['uv'] / 65535. * [w, h] - .5
        for t, (a, b, d) in enumerate(uv[tri]):
            lo = np.maximum(np.ceil(np.minimum(np.minimum(a, b), d) - .01), 0).astype(int)
            hi = np.minimum(np.floor(np.maximum(np.maximum(a, b), d) + .01), [w - 1, h - 1]).astype(int)
            area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0])
            if (hi < lo).any() or abs(area) < 1e-9:
                continue
            x, y = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
            q = ((x - a[0]) * (d[1] - a[1]) - (y - a[1]) * (d[0] - a[0])) / area
            r = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
            on = (q > -.02) & (r > -.02) & (q + r < 1.02)
            who[y[on], x[on]] = t
            share[y[on], x[on]] = np.stack([1 - q - r, q, r], -1)[on]
        y, x = np.nonzero(who >= 0)
        t, s = tri[who[y, x]], share[y, x]
        got = lambda a: (np.asarray(a, float)[t] * s[..., None]).sum(1)  # noqa: E731
        n, part = got(v['n'] / 127.), joined[t[:, 0]]
        lo = np.array([v['p'][joined == k].min(0) for k in range(joined.max() + 1)])
        hi = np.array([v['p'][joined == k].max(0) for k in range(joined.max() + 1)])
        return {'y': y, 'x': x, 'p': got(v['p']), 'n': n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-6),
                'bone': bone[t[np.arange(len(t)), s.argmax(1)]], 'old': self.sheet[y, x], 'level': level, 'part': part, 'near': self.near(level)[who[y, x]], 'lo': lo[part], 'hi': hi[part]}

    def paint(self, rule):
        """`rule(texels)` gives every texel its new colour. The colours then run a few texels past each patch, as they did."""
        h, w = self.sheet.shape[:2]
        for level in range(len(self.levels)):
            t = self.texels(level)
            new = np.where((t['bone'] == 0)[:, None], t['old'], np.clip(rule(t), 0, 1))  # The stone is shared by all units.
            have = np.zeros((h, w), bool)
            have[t['y'], t['x']] = True
            self.sheet[t['y'], t['x']] = new
            lo, hi = (t['y'].min(), t['x'].min()), (t['y'].max() + 1, t['x'].max() + 1)
            part = np.s_[max(lo[0] - 2, 0):hi[0] + 2, max(lo[1] - 2, 0):hi[1] + 2]
            sheet, have = self.sheet[part], have[part]
            for _ in range(5):
                total, count = np.zeros_like(sheet), np.zeros(have.shape)
                for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
                    near = np.roll(have, (dy, dx), (0, 1))
                    total += np.roll(sheet, (dy, dx), (0, 1)) * near[..., None]
                    count += near
                grow = ~have & (count > 0)
                sheet[grow] = total[grow] / count[grow, None]
                have |= grow

    def write(self, folder=None):
        folder = folder or self.folder
        folder.mkdir(parents=True, exist_ok=True)
        (folder / 'mesh.v').write_bytes(self.v.tobytes())
        (folder / 'mesh.i').write_bytes(self.i.astype('<u2').tobytes())
        (folder / 'skin.v').write_bytes(self.skin.tobytes())
        (folder / 'poses.f32').write_bytes(self.poses.astype('<f4').tobytes())
        Image.fromarray((self.sheet * 255).round().astype('u1')).save(
            folder / 'paint.webp', method=6, quality=self.list['paint']['quality'])
        self.list['poses'] = len(self.poses)
        model, = self.list['models'].values()
        model['radius'] = round(float(np.hypot(*self.v['p'][:, :2].T).max()), 3)
        model['high'] = round(float(self.v['p'][:, 2].max()), 3)
        self.list['sha256'] = {f: hashlib.sha256((folder / f).read_bytes()).hexdigest()
                               for f in ('mesh.v', 'mesh.i', 'skin.v', 'poses.f32', 'paint.webp')}
        (folder / 'manifest.json').write_text(json.dumps(self.list, sort_keys=True) + '\n')
