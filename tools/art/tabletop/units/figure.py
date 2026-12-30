"""New limbs, hands, boots and weapons for a foot figure that `kit.Pack` has read, and new clips for it.

A `Figure` takes a pack apart into its joined pieces, drops some, and hangs new skins on the same bones. A skin is a grid of places
with a patch of the sheet of its own. All three levels share the patch, so nothing changes colour from one to the next. `Poser` makes
rows of poses from a few numbers: where hips, chest, head, hands and feet go. The arms and legs follow.
Axes as in kit.py: x to his left, y ahead, z up."""
import numpy as np
from PIL import Image, ImageDraw
from idle import about, at, onto, reach, turned
from kit import B, CORNER, mix, step

TAU = 2 * np.pi
X, Y, Z = np.eye(3)


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def across(v, way):
    """What of v lies across a direction, one long."""
    return unit(v - way * (v @ way))


def curve(points, n):
    """n places evenly along a smooth line through some points."""
    p = np.asarray(points, float)
    q = np.concatenate([[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]])
    t = np.linspace(0, 1, 13)[:, None]
    out = [.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3)[:12]
           for a, b, c, d in zip(q, q[1:], q[2:], q[3:])]
    line = np.concatenate([*out, p[-1:]])
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    at_ = np.linspace(0, far[-1], n) if np.ndim(n) == 0 else np.asarray(n) * far[-1]
    return np.stack([np.interp(at_, far, line[:, k]) for k in range(3)], 1)


def frames(line, side):
    """Two directions across a line at each of its places, carried along it without a twist."""
    way = unit(np.gradient(line, axis=0))
    a = [across(np.asarray(side, float), way[0])]
    for p, q in zip(way, way[1:]):
        a.append(across(onto(p, q) @ a[-1], q))
    a = np.array(a)
    return a, np.cross(way, a), way


class Skin:
    """Corners, sides and the bones that hold them."""

    def __init__(self, v, f, h):
        self.v, self.f, self.h = v, f, h


class Figure:
    def __init__(self, pack):
        self.pack = pack
        self.levels = []
        for k in range(3):
            c = pack.corners(k)
            a, m = pack.levels[k]['indices']
            self.levels.append([Skin(pack.v[c].copy(), pack.i[a:a + m].reshape(-1, 3).astype(int), pack.skin[c].copy())])
        self.part = [pack.near(k) for k in range(3)]
        self.boxes = {}

    def drop(self, parts=(), where=None, far=()):
        """Leave out whole pieces, by their number in the near copy, and sides of which `where(middles, bones of the three corners, parts)` says so.
        The far copy also goes without the pieces in `far`."""
        for k, (skin, *_) in enumerate(self.levels):
            gone = np.isin(self.part[k], list(parts if k < 2 else [*parts, *far]))
            if where:
                bone = skin.h[np.arange(len(skin.h)), skin.h[:, 4:].argmax(1)]
                gone |= where(skin.v['p'][skin.f].mean(1), bone[skin.f], self.part[k])
            skin.f, self.part[k] = skin.f[~gone], self.part[k][~gone]

    def thin(self, level, wanted):
        """Leave a copy's old pieces with fewer sides. `wanted` says how many for some pieces. It draws the corner whose loss shows least
        into a neighbour, again and again. Seams of the paint only shorten, and open edges stay."""
        skin = self.levels[level][0]
        place = np.unique(skin.v['p'].round(4), axis=0, return_inverse=True)[1].ravel()
        p = np.zeros((place.max() + 1, 3))
        p[place] = skin.v['p']

        def cross(t):
            return np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])

        def loss(c, f, g):
            """The least that shows when place c is drawn into a neighbour, and which."""
            at_ = (g == c).any(1)
            ring, corners = g[at_], f[at_]
            near, times = np.unique(ring[ring != c], return_counts=True)
            if not len(ring) or (times != 2).any():
                return np.inf, 0
            old, best = cross(ring), (np.inf, 0)
            own = {int(q) for q in corners[ring == c]}
            for d in near.tolist():
                on = (ring == d).any(1)
                # Along a seam each side of it needs a corner of its own to go to.
                if own != {int(q) for q in corners[on][ring[on] == c]}:
                    continue
                new = cross(np.where(ring == c, d, ring)[~on])
                size = np.linalg.norm(old[~on], axis=1) * np.linalg.norm(new, axis=1)
                if len(new) and ((new * old[~on]).sum(1) > .35 * size).all():
                    lost = np.abs(unit(old) @ (p[d] - p[c])).max() * np.sqrt(np.linalg.norm(old, axis=1).sum()) + .02 * np.linalg.norm(p[d] - p[c])
                    best = min(best, (round(float(lost), 6), d))
            return best
        for piece, most in wanted.items():
            mine = np.flatnonzero(self.part[level] == piece)
            f = skin.f[mine].copy()
            alive = np.ones(len(f), bool)
            costs = {c: loss(c, f, place[f]) for c in np.unique(place[f]).tolist()}
            while alive.sum() > most:
                (cost, d), c = min((v, k) for k, v in costs.items())
                if cost == np.inf:
                    break
                g = place[f]
                hit = alive & (g == c).any(1)
                touched = np.unique(g[hit]).tolist()
                to = {int(f[t][g[t] == c][0]): int(f[t][g[t] == d][0]) for t in np.flatnonzero(hit & (g == d).any(1))}
                for q, r in to.items():
                    f[f == q] = r
                g = place[f]
                alive &= (g[:, 0] != g[:, 1]) & (g[:, 1] != g[:, 2]) & (g[:, 2] != g[:, 0])
                del costs[c]
                for q in touched:
                    if q != c:
                        costs[q] = loss(q, f[alive], g[alive])
            skin.f[mine] = f
            keep = np.ones(len(skin.f), bool)
            keep[mine[~alive]] = False
            skin.f, self.part[level] = skin.f[keep], self.part[level][keep]

    def settle(self, move=True):
        """Clear the corners that nothing uses, and push the old scraps of paint together, so that the rest of the sheet is free. Scraps that
        already lie close, some inside others, can stay where they are."""
        sheet = self.pack.sheet
        h, w = sheet.shape[:2]
        scraps = []
        for skin, *_ in self.levels:
            keep, f = np.unique(skin.f, return_inverse=True)
            skin.v, skin.h, skin.f = skin.v[keep], skin.h[keep], f.reshape(-1, 3)
            uv = skin.v['uv'] / 65535. * [w, h] - .5
            if not move:
                scraps += uv[skin.f].tolist()
                continue
            name = np.unique(skin.v['uv'], axis=0, return_inverse=True)[1].ravel()
            g, low = name[skin.f], np.arange(name.max() + 1)
            while True:
                new = low.copy()
                np.minimum.at(new, g, low[g].min(1, keepdims=True).repeat(3, 1))
                new = new[new]
                if (new == low).all():
                    break
                low = new
            of = low[name]
            for k in np.unique(of):
                mine = np.flatnonzero(of == k)
                lo = np.maximum(np.floor(uv[mine].min(0)).astype(int) - 2, 0)
                hi = np.minimum(np.ceil(uv[mine].max(0)).astype(int) + 3, [w, h])
                scraps.append((skin, mine, lo, hi - lo))
        if not move:
            mask = Image.new('L', (w, h))
            for a, b, c in scraps:
                ImageDraw.Draw(mask).polygon([*map(tuple, (a, b, c))], 1, 1)
            self.used = np.asarray(mask) > 0
            for axis in (0, 1) * 3:  # The paint runs a few texels past each scrap.
                self.used = self.used | np.roll(self.used, 1, axis) | np.roll(self.used, -1, axis)
            return
        scraps.sort(key=lambda s: (-s[3][1], -s[3][0], s[2][1], s[2][0]))
        old = sheet.copy()
        # A skyline: each scrap goes as high up as it fits, tallest first.
        top, self.used = np.zeros(w, int), np.zeros((h, w), bool)
        for skin, mine, lo, (wide, high) in scraps:
            under = np.lib.stride_tricks.sliding_window_view(top, wide)
            rest = under.max(1)
            x = int((rest * wide * 2 - under.sum(1)).argmin())
            y = int(rest[x])
            if y + high > h:
                raise SystemExit(f'{self.pack.unit}: the old paint does not fit')
            sheet[y:y + high, x:x + wide] = old[lo[1]:lo[1] + high, lo[0]:lo[0] + wide]
            skin.v['uv'][mine] = np.clip(np.rint(skin.v['uv'][mine] + (np.array([x, y]) - lo) / [w, h] * 65535), 0, 65535)
            top[x:x + wide] = y + high
            self.used[y:y + high, x:x + wide] = True

    def patch(self, name, w, h, paint):
        """`paint(u, v)` gives the colours of a new patch, u and v from 0 to 1 across and down it."""
        if name in self.boxes:
            return self.boxes[name]
        S = np.pad(np.cumsum(np.cumsum(self.used, 0), 1), ((1, 0), (1, 0)))
        free = np.argwhere(S[h:, w:] - S[:-h, w:] - S[h:, :-w] + S[:-h, :-w] == 0)
        if not len(free):
            raise SystemExit(f'{self.pack.unit}: no room for {name} ({w} x {h}), {1 - self.used.mean():.0%} is free')
        y, x = free[0]
        self.used[y:y + h, x:x + w] = True
        v, u = np.mgrid[0:h, 0:w].astype(float)
        u, v = np.clip((u - 2.5) / (w - 6), 0, 1), np.clip((v - 2.5) / (h - 6), 0, 1)
        self.pack.sheet[y:y + h, x:x + w] = np.clip(paint(u, v), 0, 1)
        self.boxes[name] = x, y, w, h
        return self.boxes[name]

    def grid(self, level, P, box, hold, us=None, vs=None, inside=None, flip=False, open_=118, gloss=0, part=(0, 0, 1, 1)):
        """A skin over rows by columns of places. It faces away from `inside`: a place, or one for each row. `hold` is a bone, or a
        list of (bone, its share at each corner). `part` is the piece of the patch that it takes: left, top, wide, high."""
        P = np.asarray(P, float)
        r, c = P.shape[:2]
        us, vs = np.linspace(0, 1, c) if us is None else np.asarray(us), np.linspace(0, 1, r) if vs is None else np.asarray(vs)
        v = np.zeros(r * c, CORNER)
        v['p'] = P.reshape(-1, 3)
        x, y, w, h = box
        u, q = np.meshgrid(part[0] + us * part[2], part[1] + vs * part[3])
        v['uv'] = np.rint(np.stack([x + 3 + u.ravel() * (w - 6), y + 3 + q.ravel() * (h - 6)], 1) / self.pack.sheet.shape[1::-1] * 65535)
        j = np.arange(r * c).reshape(r, c)
        a, b, d, e = (k.ravel() for k in (j[:-1, :-1], j[:-1, 1:], j[1:, :-1], j[1:, 1:]))
        f = np.concatenate([np.stack([a, b, d], 1), np.stack([b, e, d], 1)])
        p = v['p'].astype(float).round(4)
        n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
        keep = np.linalg.norm(n, axis=1) > 1e-6
        f, n = f[keep], n[keep]
        g = np.unique(p, axis=0, return_inverse=True)[1].ravel()
        total = np.zeros((g.max() + 1, 3))
        for k in range(3):
            np.add.at(total, g[f[:, k]], n)
        n = unit(total[g])
        mid = p.mean(0) if inside is None else np.repeat(np.asarray(inside, float), c, 0) if np.ndim(inside) == 2 else np.asarray(inside, float)
        if ((n * (p - mid)).sum() < 0) != flip:
            n = -n
        else:
            f = f[:, ::-1]  # In these axes a side's cross product points inward.
        v['n'] = np.rint(127 * n)
        v['open'] = np.broadcast_to(np.asarray(open_, float).reshape(-1, 1) if np.ndim(open_) == 1 else open_, (r, c)).ravel()
        v['extra'][:, 1] = gloss
        s = Skin(v, f, held(r * c, hold))
        used, f = np.unique(s.f, return_inverse=True)
        s = Skin(s.v[used], f.reshape(-1, 3), s.h[used])
        self.levels[level].append(s)
        return s

    def tube(self, level, line, wide, deep, side, sides, box, hold, turn=0., power=2., caps=1, **more):
        """A skin round a line: half its width along `side` and half its depth across that, at each place. `caps` closes it: at its end (1), its start (-1),
        both (True) or neither (None)."""
        line = np.asarray(line, float)
        a, b, way = frames(line, side)
        t = np.linspace(0, TAU, sides + 1) + turn
        t[-1] = t[0]
        c, s = np.cos(t), np.sin(t)
        bulge = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power) if power != 2 else np.ones(len(t))
        wide, deep = (np.broadcast_to(np.asarray(q, float), len(line)) for q in (wide, deep))
        P = line[:, None] + (wide[:, None] * c * bulge)[..., None] * a[:, None] + (deep[:, None] * s * bulge)[..., None] * b[:, None]
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
        vs = np.asarray(more.pop('vs', far / far[-1]), float)
        mid = line
        if caps:
            for k, d in ((0, -1), (-1, 1)):
                if caps is True or caps == d:
                    end, join = np.repeat(line[[k]] + d * way[k] * min(wide[k], deep[k]) * .45, sides + 1, 0)[None], (lambda x, y: np.concatenate([x, y][::d]))
                    P, vs, mid = join(P, end), join(vs, vs[[k]]), join(mid, line[[k]])
                    if not np.isscalar(hold):
                        hold = [(o, join(np.asarray(q), np.asarray(q)[[k]])) for o, q in hold]
        if not np.isscalar(hold):
            hold = [(o, np.repeat(np.asarray(q, float), sides + 1)) for o, q in hold]
        return self.grid(level, P, box, hold, vs=vs, inside=mid, **more)

    def over(self, part, places, off=.12, ahead=1):
        """Places brought to `off` before an old piece of the near copy as seen from straight in front, or from behind with `ahead` -1."""
        body = self.levels[0][0]
        a, b, c = (body.v['p'][body.f[self.part[0] == part]].astype(float)[:, k] for k in range(3))
        out = np.array(places, float)
        whole = (b[:, 0] - a[:, 0]) * (c[:, 2] - a[:, 2]) - (b[:, 2] - a[:, 2]) * (c[:, 0] - a[:, 0])
        whole = np.where(np.abs(whole) < 1e-9, np.inf, whole)
        for p in out:
            q = ((p[0] - a[:, 0]) * (c[:, 2] - a[:, 2]) - (p[2] - a[:, 2]) * (c[:, 0] - a[:, 0])) / whole
            r = ((b[:, 0] - a[:, 0]) * (p[2] - a[:, 2]) - (b[:, 2] - a[:, 2]) * (p[0] - a[:, 0])) / whole
            on = (q >= 0) & (r >= 0) & (q + r <= 1)
            if on.any():
                p[1] = ahead * ((ahead * (a[:, 1] + q * (b[:, 1] - a[:, 1]) + r * (c[:, 1] - a[:, 1])))[on].max() + off)
        return out

    def like(self, skin, part, level=0):
        """A new skin moves as the nearest corner of an old piece does."""
        body = self.levels[level][0]
        k = np.unique(body.f[self.part[level] == part])
        skin.h = body.h[k][((skin.v['p'][:, None] - body.v['p'][k][None]) ** 2).sum(2).argmin(1)].copy()
        return skin

    def light(self, names, much=.2, dark=None):
        """Bake a light from above into some new patches, by the way that the near copy faces there. `dark(places)` darkens by up to 1."""
        p, level = self.pack, p_level(self)
        for name in names:
            x, y, w, h = self.boxes[name]
            on = (level['x'] >= x) & (level['x'] < x + w) & (level['y'] >= y) & (level['y'] < y + h)
            k = 1 + much * level['n'][on, 2] - (0 if dark is None else dark(level['p'][on]))
            spot = level['y'][on], level['x'][on]
            p.sheet[spot] = np.clip(p.sheet[spot] * k[:, None], 0, 1)

    def counts(self):
        return [sum(len(s.f) for s in level) for level in self.levels]

    def finish(self):
        """Back into the pack."""
        v, f, h, base, first, listed = [], [], [], 0, 0, []
        for level in self.levels:
            n = 0
            corners, sides = base, first
            for s in level:
                v.append(s.v), h.append(s.h), f.append(s.f + n)
                n += len(s.v)
                first += 3 * len(s.f)
            base += n
            listed.append({'corners': [corners, n], 'indices': [sides, first - sides]})
        p = self.pack
        p.v, p.skin, p.i = np.concatenate(v), np.concatenate(h), np.concatenate(f).ravel()
        p.levels[:] = listed
        p.bone = p.skin[np.arange(len(p.skin)), p.skin[:, 4:].argmax(1)]


def p_level(fig):
    return fig.pack.texels(0)


def held(n, hold):
    """The bones' shares in bytes, four at most."""
    out = np.zeros((n, 8), 'u1')
    if np.isscalar(hold):
        out[:, 0], out[:, 4] = hold, 255
        return out
    bone = np.array([b for b, _ in hold])
    s = np.stack([np.broadcast_to(np.asarray(q, float).ravel(), n) for _, q in hold], 1)
    if s.shape[1] < 4:
        bone, s = np.r_[bone, [0] * (4 - len(bone))], np.c_[s, np.zeros((n, 4 - s.shape[1]))]
    best = np.argsort(-s, 1, kind='stable')[:, :4]
    s = np.take_along_axis(s, best, 1)
    s = np.floor(255 * s / s.sum(1, keepdims=True) + 1e-6)
    s[:, 0] += 255 - s.sum(1)
    out[:, :4], out[:, 4:] = np.where(s > 0, bone[best], 0), s
    return out


# --- Limbs and hands ---------------------------------------------------------------------------------------------------------------

def limb(fig, level, joints, bones, stations, rows, sides, box, side, above=None, below=None, soft=1.5, folds=None, **more):
    """A sleeve, an arm or a leg from its first joint to its last with a rounded middle one. `stations` lists (share of the way, 1 at
    the middle joint and 2 at the last; half its width along `side`; half its depth). `above` and `below` are bones that take part at its ends.
    `folds(share, angle)` pushes the skin out."""
    a, b, c = (np.asarray(j, float) for j in joints)
    q = np.array(stations, float)
    t = np.interp(np.linspace(0, 1, rows), *spread(q, a, b, c))
    one, two = np.linalg.norm(b - a), np.linalg.norm(c - b)

    def place(t):
        p = np.where(t[:, None] < 1, a + (b - a) * t[:, None], b + (c - b) * (t[:, None] - 1))
        # Round the corner off over about its own thickness.
        r = min(.3 * min(one, two), 1.5)
        near = np.where(t < 1, (1 - t) * one, (t - 1) * two)
        k = np.clip(1 - near / r, 0, 1) ** 2 * r * .25
        return p + k[:, None] * (unit(a - b) + unit(c - b))
    line = place(t)
    wide, deep = np.interp(t, q[:, 0], q[:, 1]), np.interp(t, q[:, 0], q[:, 2])
    away = np.where(t < 1, (t - 1) * one, (t - 1) * two)
    low = step(away, -soft, soft)
    hold = [(bones[0], 1 - low), (bones[1], low)]
    if above is not None:
        top = .5 * (1 - step(t * one, 0, 2.2))
        hold = [(o, s * (1 - top)) for o, s in hold] + [(above, top)]
    if below is not None:
        end = .5 * step(t, 2 - 1.1 / two, 2)
        hold = [(o, s * (1 - end)) for o, s in hold] + [(below, end)]
    s = fig.tube(level, line, wide, deep, side, sides, box, hold, vs=(t - t[0]) / (t[-1] - t[0]), **more)
    if folds and level < 2:
        # Folds push each corner along its own direction.
        far = np.linalg.norm(s.v['p'][:, None] - line[None], axis=2).argmin(1)
        out = s.v['p'] - line[far]
        x, y, _ = frames(line, side)
        angle = np.arctan2((out * y[far]).sum(1), (out * x[far]).sum(1))
        s.v['p'] += unit(out) * folds(t[far], angle)[:, None]
    return s


def spread(q, a, b, c):
    """Rows lie closer round the middle joint: how far along the rows each share comes."""
    t = np.linspace(q[0, 0], q[-1, 0], 200)
    long = np.where(t < 1, np.linalg.norm(b - a), np.linalg.norm(c - b))
    dense = 1 + 1.6 * np.exp(-((t - 1) * long / 1.3) ** 2)
    far = np.r_[0, np.cumsum((dense * long)[1:])]
    return far / far[-1], t


class Hand:
    """A hand in its own measures: `ahead` runs from the wrist to the knuckles, `up` to the thumb's side, `back` out of the back of the hand.
    A closed one has the middle of what it holds at `grip`. One unit is 4.6 cm."""

    def __init__(self, left, grip, ahead, up, radius=.35, size=1., curl=None, spread_=0.):
        self.left, self.s, self.r, self.curl, self.fan = left, size, radius / size, curl, spread_
        self.up = unit(up)
        self.ahead = across(np.asarray(ahead, float), self.up)
        self.back = np.cross(self.up, self.ahead) * (-1 if left else 1)
        self.grip = np.asarray(grip, float)

    def at(self, x, y, z):
        x, y, z = np.broadcast_arrays(*(np.asarray(q, float) for q in (x, y, z)))
        return self.grip + self.s * (x[..., None] * self.ahead + y[..., None] * self.up + z[..., None] * self.back)

    @property
    def wrist(self):
        return self.at(-2.0, -.05, .45 * self.r + .25)

    def finger(self, k, n):
        """The line of finger k, the first being the index."""
        y, thick, long = [(.74, .30, .95), (.25, .31, 1.), (-.24, .30, .96), (-.69, .26, .82)][k]
        R = self.r + .27
        if self.curl is None:
            turn = np.radians(np.linspace(74, 74 - 218 * min(1, .62 + .16 / self.r * .8) * long, n))
            x, z = R * 1.06 * np.cos(turn) + .10, R * np.sin(turn)
            x += .10 * np.cos(turn)
            ys = np.full(n, y)
        else:
            bones = np.array([.92, .62, .46]) * long
            way = np.radians(np.cumsum(self.curl))
            x = np.r_[.25, .25 + np.cumsum(bones * np.cos(way))]
            z = np.r_[R, R - np.cumsum(bones * np.sin(way))]
            q = curve(np.c_[x, x * 0, z], n)
            x, z = q[:, 0], q[:, 2]
            ys = y + self.fan * (y + .1) * np.linspace(0, 1, n)
        return self.at(x, ys, z), thick * self.s

    def make(self, fig, level, box, bone):
        """`box` is the patch from `hand_paint`: the back and palm on its left half, a finger on the right."""
        s, zp = self.s, self.r + .30
        many = [4, 0, 0][level]
        rows = [6, 3, 2][level]
        # Wrist, heel of the hand, knuckles: ahead, half width, half depth, how far to the thumb's side, height over the grip.
        q = np.array([(-2.35, .56, .43, -.05, .45 * self.r + .22), (-1.9, .60, .45, -.05, .45 * self.r + .28), (-1.35, .84, .44, .0, zp * .82),
                      (-.6, .99, .38, .02, zp * .97), (.1, 1.0, .33, .02, zp), (.42, .90, .20, .02, zp - .10)])
        x = np.linspace(-2.35, .42, rows)
        w, d, y, z = (np.interp(x, q[:, 0], q[:, k]) for k in range(1, 5))
        fig.tube(level, self.at(x, y, z), w * s, d * s, self.up, [10, 6, 4][level], box, bone, turn=np.pi / 2, power=2.4, part=(0, 0, .5, 1))
        if many:
            for k in range(4):
                line, thick = self.finger(k, 6)
                taper = np.array([.96, 1.04, .99, 1.0, .94, .76]) * thick
                fig.tube(level, line, taper * .96, taper, self.up, 5, box, bone, turn=np.pi / 2, part=(.5, 0, .25, 1))
        else:
            n = [0, 4, 3][level]
            line = np.mean([self.finger(k, n)[0] for k in range(4)], 0)
            fig.tube(level, line, .97 * s, .29 * s, self.up, [0, 4, 3][level], box, bone, turn=np.pi / 2, power=3, part=(.75, 0, .25, 1))
        if level < 2:
            r = self.r
            if self.curl is None:
                points = [(-1.55, .62, .30 * r + .1), (-.95, 1.02, -.15 * r), (-.35, 1.10, -(r + .22)), (.35, .86, -(r + .60))]
            else:
                points = [(-1.5, .62, .30), (-.75, 1.12, .15), (-.1, 1.32, .12), (.55, 1.28, .10)]
            line = curve([self.at(*p) for p in points], [5, 4][level])
            thick = np.interp(np.linspace(0, 1, len(line)), [0, .35, .7, .9, 1], [.36, .36, .31, .30, .22]) * s
            fig.tube(level, line, thick, thick * .92, self.back, [6, 4][level], box, bone, part=(.5, 0, .25, 1))


def foot(fig, level, ankle, way, box, sole, bone, stone=2.77, size=1., high=1., slab=.34, wide=1.):
    """A foot or a boot that stands on the stone, `ankle` over it and its toes towards `way`. The upper's patch runs from heel to toe with the
    instep in its middle."""
    way = across([*np.asarray(way, float)[:2], 0], Z)
    left = np.cross(Z, way)
    q = np.array([(0, .42, .9, 0), (.05, .74, 1.7, 0), (.14, .90, 2.35, 0), (.27, .92, 2.5, 0), (.40, .96, 2.05, 0), (.55, 1.08, 1.5, .02),
                  (.70, 1.20, 1.14, .05), (.83, 1.17, .92, .08), (.93, .92, .72, .10), (1., .40, .42, .10)])
    x = np.array([np.linspace(0, 1, 10), [0, .12, .3, .75, 1], [0, .3, 1]][level] if level else q[:, 0])
    w, h, y = (np.interp(x, q[:, 0], q[:, k]) for k in (1, 2, 3))
    w, h = w * wide * size, h * high * size
    long = 5.5 * size
    heel = np.array([ankle[0], ankle[1], stone + slab]) - way * .25 * long
    middle = heel + np.outer(x * long, way)
    n = [12, 6, 4][level]
    t = np.linspace(0, TAU, n + 1) - np.pi / 2
    a, b = np.cos(t), np.sin(t)
    a, b = np.sign(a) * np.abs(a) ** .75, np.maximum(b, 0) ** .85
    P = middle[:, None] + (w[:, None] * a)[..., None] * left + (h[:, None] * b)[..., None] * Z
    ends = [np.repeat(middle[[k]] + Z * h[k] * .35 + way * out * .12, n + 1, 0)[None] for k, out in ((0, -1), (-1, 1))]
    P, middle, h, u = np.concatenate([ends[0], P, ends[1]]), middle[np.r_[0, :len(x), -1]], h[np.r_[0, :len(x), -1]], x[np.r_[0, :len(x), -1]]
    fig.grid(level, P, box, bone, vs=u, inside=middle + np.outer(h * .4, Z))
    if slab and level < 1:
        x = np.array([0, .04, .14, .3, .5, .7, .85, .95, 1.])
        w = (np.interp(x, q[:, 0], q[:, 1]) + .09) * wide * size
        w[[0, -1]] *= .8
        edge = np.concatenate([np.c_[x, w], np.c_[x, -w][::-1], np.c_[x, w][:1]])
        ring = heel + np.outer((edge[:, 0] * 1.05 - .025) * long, way) + np.outer(edge[:, 1], left)
        P = np.array([ring * [1, 1, 1] + Z * .02 + .16 * unit(heel + way * long * .5 - ring), ring + Z * .02, ring - Z * (slab - .02)])
        fig.grid(level, P, sole, bone, vs=[0, .3, 1], inside=heel + way * long * .5 - Z * .1)


def hand_paint(tone, seed=3):
    """Skin in shade, middle and light. Left half: back of the hand (its middle column) and palm. Then one finger, then four side by side."""
    deep, base, light = (np.asarray(c, float) for c in tone)

    def shade(v):
        v = np.asarray(v, float)
        return np.where((v < 0)[..., None], mix(base, deep, np.clip(-v, 0, 1)), mix(base, light, np.clip(v, 0, 1)))

    def paint(u, v):
        out = np.zeros((*u.shape, 3))
        a = np.clip(u / .5, 0, 1)
        top = np.cos(TAU * (a - .0))
        # Tendons on the back, a crease at the heel of the palm.
        cord = np.cos(TAU * a * 9) * np.exp(-((v - .72) / .22) ** 2) * np.clip(top, 0, 1)
        knuckle = np.exp(-((v - .93) / .07) ** 2)
        palm = .25 + .15 * top + .16 * cord + .35 * knuckle * (np.cos(TAU * a * 9) * .5 + .3) - .5 * np.exp(-((v - .02) / .08) ** 2)
        b = np.clip((u - .5) / .25, 0, 1)
        joints_ = sum(np.exp(-((v - c) / .035) ** 2) for c in (.36, .68))
        round_ = np.cos(TAU * b)
        finger = .22 + .2 * round_ - .55 * joints_ * np.clip(.4 + round_, 0, 1) - .3 * np.exp(-(v / .10) ** 2)
        nail = step(round_, .55, .75) * step(v, .84, .88) * (1 - step(v, .95, .98))
        c = np.clip((u - .75) / .25, 0, 1)
        k = c * 8 % 1  # Four fingers on each broad side.
        four = .3 - 1.1 * np.exp(-(np.minimum(k, 1 - k) / .13) ** 2) - .35 * joints_ - .3 * np.exp(-(v / .10) ** 2)
        s = np.where(u < .5, palm, np.where(u < .75, finger, four))
        out = shade(s)
        return mix(out, light * [1., .93, .88], np.where((u > .5) & (u < .75), nail * .7, 0))
    return paint


class Along:
    """Measures along a gun: from the middle of its butt towards the muzzle, up to its sights, and to its left."""

    def __init__(self, fig, base, way, up, bone):
        self.fig, self.base, self.way, self.bone = fig, np.asarray(base, float), unit(way), bone
        self.up = across(np.asarray(up, float), self.way)
        self.left = np.cross(self.up, self.way)

    def at(self, s, up=0., left=0.):
        s, up, left = np.broadcast_arrays(*(np.asarray(q, float) for q in (s, up, left)))
        return self.base + s[..., None] * self.way + up[..., None] * self.up + left[..., None] * self.left

    def bar(self, level, rows, sides, box, power=2., **more):
        """A bar from rows of (how far along, how high, half its height, half its width)."""
        q = np.array(rows, float)
        return self.fig.tube(level, self.at(q[:, 0], q[:, 1]), q[:, 3], q[:, 2], self.left, sides, box, self.bone, power=power, caps=more.pop('caps', True), **more)


def elbow(J, s, hand, out):
    """Where the elbow goes when the wrist goes to `hand`, on the side that `out` points to."""
    a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
    one, two = np.linalg.norm(b - a), np.linalg.norm(c - b)
    way = np.asarray(hand, float) - a
    far = np.linalg.norm(way)
    if far > .995 * (one + two):
        raise SystemExit(f'the {s} hand is {far - one - two:.1f} out of reach')
    x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
    return a + way / far * x + across(np.asarray(out, float), way / far) * np.sqrt(max(one ** 2 - x ** 2, 0))


# --- Clips -------------------------------------------------------------------------------------------------------------------------

def keys(table, t, loop=False):
    """Smooth values between rows of (when, value, ...): flat at every high and low, so nothing overshoots."""
    k = np.array([[r[0], *np.ravel(r[1:])] for r in table], float)
    x, y = k[:, 0], k[:, 1:]
    if loop:
        x, y = np.r_[x[-1] - 1, x, x[0] + 1], np.concatenate([y[-1:], y, y[:1]])
    d = np.diff(y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(y)
    a, b = d[:-1], d[1:]
    m[1:-1] = np.where(a * b > 0, 2 * a * b / np.where(a + b == 0, 1, a + b), 0)
    if loop:
        m[0], m[-1] = m[-2], m[1]
    i = np.clip(np.searchsorted(x, t, 'right') - 1, 0, len(x) - 2)
    h = x[i + 1] - x[i]
    s = np.clip((t - x[i]) / h, 0, 1)
    return (y[i] * (2 * s ** 3 - 3 * s ** 2 + 1) + m[i] * h * (s ** 3 - 2 * s ** 2 + s) + y[i + 1] * (3 * s ** 2 - 2 * s ** 3) + m[i + 1] * h * (s ** 3 - s ** 2))


def basis(ahead, up):
    """A turned frame from two directions, the second only roughly right."""
    a = unit(ahead)
    u = across(np.asarray(up, float), a)
    return np.stack([a, u, np.cross(a, u)], 1)


def join(a, b):
    """One move after another: b first."""
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def back(a):
    return np.c_[a[:, :3].T, -a[:, :3].T @ a[:, 3]]


def between(a, b, t):
    """From one turn to another by the short way."""
    v = b @ a.T
    angle = np.arccos(np.clip((np.trace(v) - 1) / 2, -1, 1))
    if angle < 1e-6:
        return a
    axis = np.array([v[2, 1] - v[1, 2], v[0, 2] - v[2, 0], v[1, 0] - v[0, 1]])
    return turned(axis / np.linalg.norm(axis) * angle * t) @ a


def turns(table, t):
    """A turn between rows of (when, turn)."""
    k = max(i for i, r in enumerate(table) if r[0] <= t or not i)
    if k == len(table) - 1:
        return table[-1][1]
    (a, one), (b, two) = table[k], table[k + 1]
    return between(one, two, float(step(t, a, b)))


class Poser:
    """Rows of poses. Everything is how far it goes from the standing row, which is all zeros. Turns are vectors in degrees: about x
    they tip him back, about y to his left, about z they turn his front to his right. He falls or strikes along y."""

    def __init__(self, pack, hands):
        self.J, self.n, self.hands = pack.J, pack.list['bones'], hands
        self.rows, self.clips = [np.tile(np.eye(3, 4), (self.n, 1, 1))], {}

    def clip(self, name, count, seconds, pose, loop=False, **more):
        """`pose(row, t)` fills a row in. A loop leaves out its last, which is the first."""
        self.clips[name] = {'first': len(self.rows), 'count': count, 'seconds': seconds} | ({'loop': True} if loop else {}) | more
        for i in range(count):
            row = self.rows[0].copy()
            pose(row, i / (count if loop else count - 1))
            self.rows.append(row)

    def write(self, pack):
        pack.poses = np.array(self.rows)
        pack.list['clips'] = self.clips

    def body(self, row, hips=(0, 0, 0), tilt=(0, 0, 0), chest=(0, 0, 0), head=(0, 0, 0)):
        """The trunk. `chest` is shared out over the three bones of the back, `head` over neck and head."""
        J, rad = self.J, lambda v: turned(np.radians(np.asarray(v, float)))  # noqa: E731
        row[B['pelvis']] = about(rad(tilt), J['pelvis'], J['pelvis'] + np.asarray(hips, float))
        up = 'pelvis'
        for b, v in (('spine_01', np.multiply(chest, .3)), ('spine_02', np.multiply(chest, .35)), ('spine_03', np.multiply(chest, .35)),
                     ('neck_01', np.multiply(head, .4)), ('Head', np.multiply(head, .6))):
            m = row[B[up]]
            row[B[b]] = about(m[:, :3] @ rad(v), J[b], at(m, J[b]))
            up = b

    def limb(self, row, names, s, root, end, bend=0.):
        """Two bones from where `root` has the first joint to where `end` has the last. `bend` swings the middle joint round, in degrees. An end
        out of reach is drawn in. It gives back the end as it then is."""
        J = self.J
        a, b, c = (f'{n}_{s}' for n in names)
        far = at(end, J[c]) - at(root, J[a])
        one, two = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b])
        long = np.linalg.norm(far)
        want = np.clip(long, abs(one - two) + .3 * min(one, two), .9985 * (one + two))
        end = end + np.c_[np.zeros((3, 3)), unit(far) * (want - long)]
        if bend:
            r = turned(unit(far) * np.radians(bend))
            root = about(r @ root[:, :3], J[a], at(root, J[a]))
        for q, m in reach(J, names, s, root, end).items():
            row[B[q]] = m
        row[B[c]] = end
        return end

    def leg(self, row, s, move=(0, 0, 0), turn=(0, 0, 0), bend=0.):
        """The foot goes from its place by `move` and turns about its ankle."""
        J = self.J[f'foot_{s}']
        return self.limb(row, ('thigh', 'calf', 'foot'), s, row[B['pelvis']], about(turned(np.radians(np.asarray(turn, float))), J, J + np.asarray(move, float)), bend)

    def arm(self, row, s, end, bend=0.):
        return self.limb(row, ('upperarm', 'lowerarm', 'hand'), s, row[B['spine_03']], end, bend)

    def free(self, row, s, wrist, turn, bend=0., on='spine_03'):
        """An empty hand: its wrist at a place, and turned, on the standing figure, carried along by a bone."""
        m, J = row[B[on]], self.J[f'hand_{s}']
        return self.arm(row, s, np.c_[m[:, :3] @ turn, at(m, np.asarray(wrist, float)) - m[:, :3] @ turn @ J], bend)

    def hold(self, row, bones, grip, turn, place, hands):
        """A thing turned about its `grip`, which goes to a place. The hands on it go with it: ((side, bend), ...). The first hand draws it in
        if it can't reach. A third entry says how a hand has moved on the thing since the standing row."""
        m = about(turn, grip, np.asarray(place, float))
        for k, (s, bend, *slid) in enumerate(hands):
            if slid:
                got = self.arm(row, s, join(m, slid[0]), bend)
                got = join(got, back(slid[0]))
            else:
                got = self.arm(row, s, m, bend)
            if not k:
                m = got
        for b in bones:
            row[b] = m
        return m


def swing(t, lift):
    """How far a foot is through its step, 0 to 1, and how high in it. The renderer lifts it for the half of the round after `lift`."""
    k = min(((t - lift) % 1) / .5, 1.)
    return k, np.sin(np.pi * k)


def march(poser, up=2.6, ahead=(1.6, 5.), lean=-4., sway=.7, bob=.45, twist=6., nod=0., low=.7):
    """The trunk and legs of a walk. The left foot steps in the first half. `ahead` is how far each swings out before it comes back to
    its place on the stone, which has moved on under it. His hips rise by `bob` in each step, from `low` of that under where they stand."""
    def pose(row, t):
        (a, high), (b, far) = swing(t, .0625), swing(t, .5625)
        side = high ** 2 - far ** 2
        beat = max(high, far) ** 2
        poser.body(row, (-sway * side, .5 * beat, bob * (beat - low)), (lean * .3, 1.6 * side, -.4 * twist * side), (lean * .7, -2.2 * side, twist * side),
                   (-lean * .8 + nod, .6 * side, -.6 * twist * side))
        for s, k, h, far_ in (('l', a, high, ahead[0]), ('r', b, far, ahead[1])):
            poser.leg(row, s, (0, far_ * np.sin(np.pi * k) if k < 1 else 0, up * h), (-26 * np.sin(np.pi * min(2 * k, 1)) + 14 * np.sin(np.pi * max(2 * k - 1, 0)), 0, 0))
        return side
    return pose


def fall(poser, height, side=1., far=3.2, lie=81., feet=4.4):
    """He is hit, his knees give, and he goes down backwards and lies still. `height` is where his hips lie, `lie` how far back his trunk goes
    and `feet` how high his ankles end. It gives back how far he is down."""
    J = poser.J
    drop = height - J['pelvis'][2]

    def pose(row, t):
        hips = keys([(0, 0, 0, 0), (.14, .3 * side, -1.4, -.7), (.36, .8 * side, -3.2, .34 * drop), (.62, 1.2 * side, -far - 1.6, drop + .2),
                     (.72, 1.2 * side, -far - 2., drop + .9), (.84, 1.2 * side, -far - 2.2, drop), (1, 1.2 * side, -far - 2.2, drop)], t)
        tilt = keys([(0, 0, 0, 0), (.14, -7, 3 * side, 0), (.36, 22, 6 * side, 5 * side), (.62, lie - 1, 8 * side, 14 * side), (.72, lie - 5, 8 * side, 15 * side),
                     (.84, lie, 8 * side, 15 * side), (1, lie, 8 * side, 15 * side)], t)
        chest = keys([(0, 0, 0, 0), (.12, -16, 5 * side, 8 * side), (.36, -14, 4 * side, 5 * side), (.62, 14, 0, 0), (.74, 2, 0, 0), (1, 6, 0, 0)], t)
        head = keys([(0, 0, 0, 0), (.12, 14, 0, -8 * side), (.36, -26, 0, 0), (.6, -14, 0, 0), (.7, 16, 0, 0), (.85, 4, 6 * side, 24 * side), (1, 4, 6 * side, 24 * side)], t)
        poser.body(row, hips, tilt, chest, head)
        for s, out, late in (('l', 1, 0.), ('r', -1, .06)):
            foot_ = J[f'foot_{s}']
            goal = np.array([J['pelvis'][0] + out * 4.2 + 1.2 * side, 10.5 - 2.5 * (out == side), feet]) - foot_
            k = keys([(0, 0), (.2 + late, 0), (.62 + late, 1), (1, 1)], t)[0]
            up = keys([(0, 0), (.3 + late, 0), (.55 + late, 3.2 if out == side else 1.2), (.76 + late / 2, 0), (1, 0)], t)[0]
            poser.leg(row, s, goal * k + Z * up, np.array([62, 0, -14 * out]) * k)
        return float(step(t, .15, .65))
    return pose


def drop_forward(poser, height, lie=86., side=1.):
    """He is hit, sinks to his knees and goes down on his face, so that what he wears on his back stays on top. It gives back how far he is down."""
    J = poser.J
    drop = height - J['pelvis'][2]

    def pose(row, t):
        hips = keys([(0, 0, 0, 0), (.12, 0, -1.2, -.6), (.36, .4 * side, -.6, .55 * drop), (.5, .6 * side, 3.5, .7 * drop), (.62, .8 * side, 4.6, drop + .1),
                     (.72, .8 * side, 5.2, drop + .7), (.84, .8 * side, 5.4, drop), (1, .8 * side, 5.4, drop)], t)
        tilt = keys([(0, 0, 0, 0), (.12, 5, 0, 2 * side), (.36, -20, 2 * side, 3 * side), (.62, -lie, 3 * side, 6 * side), (.72, 4 - lie, 3 * side, 6 * side),
                     (.84, -lie, 3 * side, 6 * side), (1, -lie, 3 * side, 6 * side)], t)
        chest = keys([(0, 0, 0, 0), (.12, 9, 0, 6 * side), (.36, -20, 0, 4 * side), (.62, 4, 0, 0), (.74, 0, 0, 0), (1, 1, 0, 0)], t)
        head = keys([(0, 0, 0, 0), (.12, 12, 0, 0), (.36, -16, 0, 8 * side), (.6, 14, 0, 30 * side), (.72, 6, 0, 52 * side), (1, 6, 0, 56 * side)], t)
        poser.body(row, hips, tilt, chest, head)
        for s, out, late in (('l', 1, 0.), ('r', -1, .04)):
            k = keys([(0, 0), (.2 + late, 0), (.55 + late, 1), (1, 1)], t)[0]
            goal = np.array([J['pelvis'][0] + out * 3.4 + .8 * side, -12.8 - 1.2 * (out == side), 5.2]) - J[f'foot_{s}']
            up = keys([(0, 0), (.2 + late, 0), (.42 + late, 3.4), (.55 + late, 0), (1, 0)], t)[0]
            poser.leg(row, s, goal * k + Z * up, np.array([-118, 0, -10 * out]) * k)
        return float(step(t, .15, .62))
    return pose


# --- Shadows --------------------------------------------------------------------------------------------------------------------------

def standing(row, v, skin):
    """Places, normals and each corner's own turn in one row of poses."""
    m = np.einsum('ij,ijkl->ikl', skin[:, 4:] / 255., row[skin[:, :4]])
    return np.einsum('ikl,il->ik', m[:, :, :3], v['p']) + m[:, :, 3], np.einsum('ikl,il->ik', m[:, :, :3], v['n'] / 127.), m[:, :, :3]


def close_by(o, p, tri, top):
    """Which triangles each place could meet within `top`."""
    mid = p[tri].mean(1)
    wide = np.linalg.norm(p[tri] - mid[:, None], axis=2).max(1) + top
    pairs = [np.nonzero(((o[x:x + 400, None] - mid[None]) ** 2).sum(2) < wide[None] ** 2) for x in range(0, len(o), 400)]
    return np.concatenate([i + 400 * x for x, (i, _) in enumerate(pairs)]), np.concatenate([k for _, k in pairs])


def first_hit(o, n, p, tri, top, pairs=None):
    """Along each ray, how far the nearest triangle within `top` is, which it is, and where on it."""
    a, one, two = p[tri[:, 0]], p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]]
    far, which, where = np.full(len(o), np.inf), np.zeros(len(o), int), np.zeros((len(o), 3))
    if not len(o):
        return far, which, where
    every_i, every_k = pairs or close_by(o, p, tri, top)
    for x in range(0, len(every_i), 400000):
        i, k = every_i[x:x + 400000], every_k[x:x + 400000]
        d, way = o[i] - a[k], n[i]
        h = np.cross(way, two[k])
        det = (one[k] * h).sum(1)
        det = np.where(np.abs(det) < 1e-9, 1e-9, det)
        g = np.cross(d, one[k])
        u, v, t = (d * h).sum(1) / det, (way * g).sum(1) / det, (two[k] * g).sum(1) / det
        ok = (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 1e-3) & (t < top)
        ok &= t < far[i]
        i, k, u, v, t = i[ok], k[ok], u[ok], v[ok], t[ok]
        order = np.lexsort((k, t))
        i, first = np.unique(i[order], return_index=True)
        far[i], which[i] = t[order][first], k[order][first]
        where[i] = np.stack([1 - u - v, u, v], 1)[order][first]
    return far, which, where


def pieces(tri, p):
    """Which connected piece each corner belongs to. Corners that the paint's seams part go together."""
    place = np.unique(p.round(3), axis=0, return_inverse=True)[1].ravel()
    of = np.arange(place.max() + 1)
    while True:
        low, new = of[place[tri]].min(1), of.copy()
        for j in range(3):
            np.minimum.at(new, place[tri[:, j]], low)
        new = new[new]
        if (new == of).all():
            return of[place]
        of = new


SUN = np.array([-.7305, .3903, .5604])  # As in crates/render/src/board/light.rs.


def suns(r):
    """The sun as a figure sees it that looks four ways, and other ways for each row `r`."""
    a = np.pi / 2 * (np.arange(4) + r / 6)
    return np.stack([SUN[0] * np.cos(a) - SUN[1] * np.sin(a), SUN[0] * np.sin(a) + SUN[1] * np.cos(a), 0 * a + SUN[2]], 1)


def lined(places, normals, top=1.6):
    """A number for each place, the same for cloth and the lining right behind it."""
    to = places[None] - places[:, None]
    far = np.linalg.norm(to, axis=2)
    behind = (normals @ normals.T < -.3) & (far < top) & (np.einsum('ijk,ik->ij', to, normals) < .3 * far)
    far = np.where(behind | behind.T, far, np.inf)
    mate = far.argmin(1)
    own = np.arange(len(places))
    paired = np.isfinite(far[own, mate]) & (mate[mate] == own)
    return np.where(paired, np.minimum(own, mate), own)


def tuck(pack, top=2., rounds=12, pace=.35, most=(.8, .7)):
    """The renderer casts a figure's shadow from the next coarser copy. Where that one stands out past the finer, it throws hard-edged
    patches on it. So the coarser copy's corners go in, a piece at a time, for as long as that leaves less false shade over a few poses.
    These copies are drawn too, so no corner goes further than `most`: beyond that bedrolls collapse and helmets shrink."""
    clips = pack.list['clips']
    rows = [pack.poses[0]] + [pack.poses[c['first'] + int(x * (c['count'] - 1))] for name, x in (('march', .3), ('strike', .22), ('strike', .43), ('fall', .57), ('fall', 1))
                              for c in [clips[name]]]
    tris = [pack.i[a:a + n].reshape(-1, 3).astype(int) + base for x in pack.levels for (a, n), base in [(x['indices'], x['corners'][0])]]
    for coarse in (1, 2):
        f, g, own = tris[coarse - 1], tris[coarse], pack.corners(coarse)
        same = np.unique(pack.v['p'][own].round(3), axis=0, return_inverse=True)[1].ravel()
        # Cloth and its lining move together, or the dark lining would come through.
        many = np.bincount(same)[:, None]
        mean = lambda x: np.stack([np.bincount(same, x[own][:, k]) for k in range(3)], 1) / many  # noqa: E731,B023
        mates = lined(mean(pack.v['p']), unit(mean(pack.v['n'] / 127.) + 1e-9))
        two_deep = (np.bincount(mates, minlength=len(mates)) > 1)[mates][same]
        same = np.unique(mates[same], return_inverse=True)[1].ravel()
        inner = (pack.v['n'][f].mean(1)[:, :2] * pack.v['p'][f].mean(1)[:, :2]).sum(1) < 0
        part = pieces(g, pack.v['p'])
        mine = part[own]
        keep = pack.v['p'][own].copy()
        first = keep.copy()
        best, stride, last, rays = np.full(len(part), np.inf), np.ones(same.max() + 1), np.full(same.max() + 1, np.inf), {}
        for _ in range(rounds):
            push, many, near_by, shade = np.zeros((same.max() + 1, 3)), np.zeros(same.max() + 1), np.zeros(same.max() + 1), np.zeros(len(part))
            for r, row in enumerate(rows):
                p, n, turn = standing(row, pack.v, pack.skin)
                out = n[f].mean(1)
                out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
                area = np.linalg.norm(np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]]), axis=1)
                if r not in rays:  # From the sides in the sun that the finer copy leaves in the sun, and straight out for all suns between.
                    way = suns(r)
                    which, side = np.nonzero(way @ out.T > .2)
                    way, side = np.concatenate([way[which], out]), np.concatenate([side, np.arange(len(f))])
                    spread = np.random.default_rng(r).dirichlet((1, 1, 1), len(side))  # Not only from their middles.
                    start = np.einsum('ij,ijk->ik', spread, p[f[side]]) + .04 * out[side] + .06 * way
                    lit = ~np.isfinite(first_hit(start, way, p, f, top)[0])
                    side, way, start = side[lit], way[lit], start[lit]
                    rays[r] = side, way, start, close_by(start, p, g, top + .5)
                side, way, start, pairs = rays[r]
                far, which, where = first_hit(start, way, p, g, top, pairs)
                bad = np.isfinite(far) & (pack.bone[g[which]].min(1) > 0)  # Not the stone he stands on.
                # The cloth leads and its lining follows: the lining's own shade would push the other way.
                bad &= ~(inner[side] & two_deep[g[which] - own.start].all(1))
                hit, where, side, far, way = g[which[bad]], where[bad], side[bad], far[bad], way[bad]
                np.add.at(shade, part[hit[:, 0]], area[side])
                out = out[side]
                alike = np.abs((n[hit].mean(1) * out).sum(1)) > .25  # The cloth or its lining, not an edge.
                high = (.08 + (far + .06) * (way * out).sum(1)) * alike
                step_ = -out * high[:, None] / (where ** 2).sum(1)[:, None]
                for j in range(3):
                    c = hit[:, j]
                    np.add.at(push, same[c - own.start], np.einsum('ikl,ik->il', turn[c], step_ * where[:, j, None]) * where[:, j, None])
                    np.add.at(many, same[c - own.start], where[:, j] * alike)
                    np.add.at(near_by, same[c - own.start], where[:, j] * area[side])
            better = shade < best
            now = better[mine]
            keep[now] = pack.v['p'][own][now]
            move = push / np.maximum(many, 1e-9)[:, None]
            best = np.where(better, shade, best)
            stride, last = np.where(near_by > last, .5 * stride, np.minimum(1, 1.2 * stride)), near_by  # A corner that made it worse goes more slowly.
            pack.v['p'][own] += (move * (stride * np.minimum(1, pace / np.maximum(np.linalg.norm(move, axis=1), 1e-9)))[:, None])[same]
            gone = pack.v['p'][own] - first
            pack.v['p'][own] = first + gone * np.minimum(1, most[coarse - 1] / np.maximum(np.linalg.norm(gone, axis=1, keepdims=True), 1e-9))
        pack.v['p'][own] = keep
