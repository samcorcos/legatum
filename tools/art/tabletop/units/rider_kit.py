"""Jointed arms, closed hands, weapons and whole-body movement for the 3D map's later riders (`riders_late.py`, `../../keshig/build.py`).

New parts are grids of places, each with its own patch of paint on the empty part of the sheet, shared by all three levels. An arm has
rings close together round its elbow and wrist, so it bends without folding flat. A hand is made round the thing that it holds. Poses are
worked out from the hands: a clip says where the grip is and which way the weapon points, and wrist, elbow and shoulder follow.

Units are map units, about 6.25 cm to one on a rider. x is to the rider's LEFT, y ahead, z up, so these axes are left-handed: a
triangle's cross product points into the figure.
"""
import numpy as np

CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('open', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
X, Y, Z = np.eye(3)


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def step(a, b, x):
    x = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


# --- Turns -----------------------------------------------------------------------


def turn(axis, degrees):
    """About an axis, by the right-hand rule on (x, y, z) as numbers. As x is a rider's left, more degrees about x tip him back, about y
    to his left, and about z turn him to his right."""
    x, y, z = unit(axis)
    k, a = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]]), np.radians(degrees)
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def about(r, joint, place=None):
    return np.c_[r, (joint if place is None else place) - r @ joint]


def at(m, p):
    return m[:, :3] @ np.asarray(p, float) + m[:, 3]


def after(a, b):
    """First b, then a."""
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def square(a, b):
    """Axes from a direction and a second one that need not be square to it."""
    a = unit(a)
    b = unit(b - a * (a @ b))
    return np.stack([a, b, np.cross(a, b)], 1)


def spline(keys, t):
    """A smooth way through (time, value) keys that never overshoots a key where the value turns back."""
    x = np.array([k[0] for k in keys], float)
    v = np.array([np.atleast_1d(k[1]) for k in keys], float)
    h, d = np.diff(x)[:, None], np.diff(v, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(v)
    w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    same = d[:-1] * d[1:] > 0
    m[1:-1] = np.where(same, (w1 + w2) / np.where(same, w1 / np.where(same, d[:-1], 1) + w2 / np.where(same, d[1:], 1), 1), 0)
    i = int(np.clip(np.searchsorted(x, t, 'right') - 1, 0, len(x) - 2))
    s, k = np.clip((t - x[i]) / h[i, 0], 0, 1), h[i, 0]
    out = (2 * s**3 - 3 * s**2 + 1) * v[i] + (s**3 - 2 * s**2 + s) * k * m[i] + (3 * s**2 - 2 * s**3) * v[i + 1] + (s**3 - s**2) * k * m[i + 1]
    return out if np.ndim(keys[0][1]) else float(out[0])


def bent(root, start, middle, end, S, E, W, side):
    """Two bones from a joint at `start` to one at `end`, the middle joint on `side`. S, E and W are the joints at rest, `middle` is
    the side that the middle joint had there. Returns both bones and where the end came to."""
    a, b = np.linalg.norm(E - S), np.linalg.norm(W - E)
    far = np.linalg.norm(end - start)
    if far > .995 * (a + b):
        end = start + (end - start) * .995 * (a + b) / far
        far = .995 * (a + b)
    along = unit(end - start)
    x = (a * a - b * b + far * far) / (2 * far)
    out = unit(side - along * (along @ side))
    knee = start + along * x + out * np.sqrt(max(a * a - x * x, 0))
    was = unit(middle - unit(W - S) * (unit(W - S) @ middle))
    # The hinge of the joint lies square to both bones, however far they fold.
    hinge, rest = np.cross(along, out), np.cross(unit(W - S), was)
    one = square(knee - start, hinge) @ square(E - S, rest).T
    two = square(end - knee, hinge) @ square(W - E, rest).T
    return about(one, S, start), about(two, E, knee), end


# --- Grids -----------------------------------------------------------------------


class Part:
    """Corners, triangles and the shares of the bones that hold them."""

    def __init__(self, v, f, h):
        self.v, self.f, self.h = v, f, h


def skin(P, box, sheet, bones, us=None, vs=None, inside=None, gloss=0, open_=120):
    """A skin over a grid of places, rows by columns. `bones` is one bone, or a share for each bone and row: {bone: shares}."""
    P = np.asarray(P, float)
    r, c = P.shape[:2]
    us, vs = np.linspace(0, 1, c) if us is None else np.asarray(us, float), np.linspace(0, 1, r) if vs is None else np.asarray(vs, float)
    v = np.zeros(r * c, CORNER)
    v['p'] = P.reshape(-1, 3)
    x, y, w, h = box
    u, q = np.meshgrid(us, vs)
    v['uv'] = np.rint(np.stack([x + 4 + u.ravel() * (w - 8), y + 4 + q.ravel() * (h - 8)], 1) / np.array(sheet) * 65535)
    j = np.arange(r * c).reshape(r, c)
    a, b, d, e = j[:-1, :-1].ravel(), j[:-1, 1:].ravel(), j[1:, :-1].ravel(), j[1:, 1:].ravel()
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
    mid = np.repeat(P.mean(1), c, 0) if inside is None else np.broadcast_to(np.asarray(inside, float), p.shape)
    if (n * (p - mid)).sum() < 0:
        n = -n
    else:
        f = f[:, ::-1]
    v['n'], v['open'] = np.rint(127 * n), np.broadcast_to(np.asarray(open_, float).reshape(-1, 1) if np.ndim(open_) else open_, (r, c)).ravel()
    v['extra'][:, 1] = gloss
    h = np.zeros((r * c, 8), 'u1')
    if isinstance(bones, dict):
        s = np.array([np.broadcast_to(np.asarray(k, float), r) for k in bones.values()]).T
        s = np.floor(255 * s / s.sum(1, keepdims=True))
        s[np.arange(r), s.argmax(1)] += 255 - s.sum(1)
        for k, bone in enumerate(bones):
            h[:, 4 + k] = np.repeat(s[:, k], c)
            h[:, k] = np.where(h[:, 4 + k] > 0, bone, 0)
    else:
        h[:, 0], h[:, 4] = bones, 255
    used, f = np.unique(f, return_inverse=True)
    return Part(v[used], f.reshape(-1, 3), h[used])


def rod(line, radii, sides, box, sheet, bones, first=None, gloss=0, open_=122, us=None, vs=None, closed=True, spin=0.):
    """A tube along a line of places. `radii` holds one radius a place, or two: along `first`, and square to it. Ends are closed."""
    p = np.asarray(line, float)
    r = np.broadcast_to(np.asarray(radii, float).reshape(len(p), -1), (len(p), 2))
    way = unit(np.gradient(p, axis=0))
    first = np.array(Z if abs(unit(p[-1] - p[0])[2]) < .9 else X) if first is None else np.asarray(first, float)
    a = np.linspace(0, 2 * np.pi, sides + 1) + spin
    a[-1] = a[0]
    one = unit(first - way * (way @ first)[:, None])
    two = np.cross(way, one)
    ring = p[:, None] + r[:, :1, None] * np.cos(a)[None, :, None] * one[:, None] + r[:, 1:, None] * np.sin(a)[None, :, None] * two[:, None]
    long = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    vs = long / long[-1] if vs is None else np.asarray(vs, float)
    if closed:
        ring = np.concatenate([np.repeat(p[:1, None], sides + 1, 1), ring, np.repeat(p[-1:, None], sides + 1, 1)])
        vs = np.r_[vs[0], vs, vs[-1]]
        p = np.concatenate([p[:1], p, p[-1:]])
        ends = lambda s: np.r_[s[0], s, s[-1]]  # noqa: E731
        if isinstance(bones, dict):
            bones = {k: ends(np.broadcast_to(np.asarray(s, float), len(line))) for k, s in bones.items()}
        open_ = ends(np.asarray(open_, float)) if np.ndim(open_) else open_
    return skin(ring, box, sheet, bones, us, vs, np.repeat(p, sides + 1, 0), gloss, open_)


# --- Arms and hands ------------------------------------------------------------------


def arm(S, E, W, side, profile, sides, box, sheet, bones, start=-.9, end=0., crook=1.1, gloss=0, dense=1.):
    """A sleeve from inside the chest to the wrist. `profile` is (share of the arm, across the bend, in the bend) and `side` the way that
    the elbow points. Five rings lie round the elbow, on a curve, and the shares of the two bones pass over there little by little."""
    chest, upper, fore, hand = bones
    S, E, W = (np.asarray(k, float) for k in (S, E, W))
    a, b = np.linalg.norm(E - S), np.linalg.norm(W - E)
    one, two = unit(E - S), unit(W - E)
    full = np.r_[start, .5 * start, .1, .25 * a, .5 * a, a - crook, a - .5 * crook, a, a + .5 * crook, a + crook, a + .5 * b, a + .78 * b, a + b + end]
    slim = np.r_[start, .5 * a, a - crook, a, a + crook, a + b + end]
    s = full if dense >= 1 else slim if dense >= .5 else np.r_[start, .3, a - .6, a + .6, a + b + end]

    def place(q):
        if abs(q - a) >= crook:
            return S + one * q if q < a else E + two * (q - a)
        t = (q - a + crook) / (2 * crook)
        return (1 - t) ** 2 * (E - one * crook) + 2 * t * (1 - t) * E + t * t * (E + two * crook)

    line = np.array([place(q) for q in s])
    k = np.array(profile, float)
    share = np.clip(s / (a + b), 0, 1)
    out = unit(side - unit(W - S) * (unit(W - S) @ side))
    radii = np.stack([np.interp(share, k[:, 0], k[:, 2]), np.interp(share, k[:, 0], k[:, 1])], 1)
    radii[0] *= .5
    lower, body = step(a - 1.25, a + 1.25, s), 1 - step(-.9, 1.1, s)
    palm = step(a + b - .8, a + b + .5, s) if hand is not None else 0 * s
    shares = {}
    for bone, share in ((chest, body), (upper, (1 - body) * (1 - lower)), (fore, lower * (1 - palm)), (hand, palm)):
        if bone is not None:  # One bone may do for two parts.
            shares[bone] = shares.get(bone, 0) + share
    return rod(line, radii, sides, box, sheet, shares, out, gloss, np.interp(s, [0, a * .5], [95, 120]), vs=np.r_[0, np.clip((s[1:] + .9) / (a + b + end + .9), 0, 1)])


class Fist:
    """A closed hand. `grip` is the middle of what it holds, `g` the way out past thumb and forefinger, `k` from the wrist to the knuckles.
    `left` says which hand it is. Its size is in units: `wide` across the four fingers."""

    def __init__(self, grip, g, k, left, wide=1.75, bar=.3, open_=0.):
        self.grip, self.wide, self.bar, self.open = np.asarray(grip, float), wide, bar, open_
        self.g, self.k = square(g, k)[:, 0], square(g, k)[:, 1]
        self.p = np.cross(self.k, self.g) * (-1 if left else 1)  # From the back of the hand to the palm.
        self.wrist = self.grip - self.k * wide * .98 - self.p * wide * .18

    def spot(self, g, k, p):
        g, k, p = np.broadcast_arrays(*(np.asarray(v, float) for v in (g, k, p)))
        return self.grip + (g[..., None] * self.g + k[..., None] * self.k + p[..., None] * self.p) * self.wide

    def parts(self, level, box, sheet, bone, thumb=True, gloss=0):
        """The palm's patch is the left half of the box, the fingers' the right half."""
        x, y, w, h = box
        palm, fingers = (x, y, w // 2, h), (x + w // 2, y, w - w // 2, h)
        n = (8, 5, 4)[level]
        a = np.linspace(0, 2 * np.pi, n + 1)
        a[-1] = 0
        if level == 2:
            a = a + np.pi / 4
        back = [(-1.02, .30, .24, -.20), (-.55, .38, .27, -.26), (-.05, .47, .25, -.36), (.42, .47, .2, -.42), (.62, .4, .1, -.40)]
        back = back if level == 0 else [back[0], back[2], back[4]]
        rows = [self.spot(s * np.sin(a), np.full(n + 1, k), mid + t * np.cos(a)) for k, s, t, mid in back]
        rows = [np.repeat(rows[0].mean(0)[None], n + 1, 0), *rows, np.repeat(rows[-1].mean(0)[None], n + 1, 0)]
        out = [skin(rows, palm, sheet, bone, gloss=gloss)]
        if level == 0:  # What is thin leaves a hole in the fist: the hand's own flesh fills it.
            fill = self.spot([-.43, 0, .43], [.2, .2, .2], [0, 0, 0])
            out.append(rod(fill, np.array([.3, .34, .3]) * self.wide, 6, palm, sheet, bone, first=self.k, gloss=gloss, open_=70))
        # The fingers go over the far side of the bar and come back to the palm, one skin with a furrow between each two.
        way = np.array([(.40, -.60), (.62, -.42), (.68, -.06), (.58, .28), (.32, .44), (.02, .42), (-.14, .26)])
        way = way if level == 0 else way[[0, 2, 4, 6]] if level == 1 else way[[0, 2, 5]]
        core = np.array([.2, 0.])
        cols = [(-.44, 0), (-.47, .9), (-.36, 1.), (-.235, .86), (-.12, 1.03), (0, .87), (.12, 1.04), (.235, .87), (.36, 1.), (.47, .9), (.44, 0)]
        cols = cols if level == 0 else [cols[0], cols[1], cols[3], cols[5], cols[7], cols[9], cols[10]] if level == 1 else [cols[0], cols[1], cols[9], cols[10]]
        grid = np.array([[self.spot(g, *(core + (q - core) * k * (1 - .1 * abs(g + .1)))) for g, k in cols] for q in way])
        mid = self.spot(0, *core)
        out.append(skin(grid, fingers, sheet, bone, us=[(g + .5) for g, _ in cols], inside=mid, gloss=gloss))
        if thumb and level < 2:
            line = self.spot([.34, .56, .60, .5], [-.62, -.22, .22, .62], [-.02, .34, .54, .52])
            out.append(rod(line if level == 0 else line[[0, 2, 3]], (np.array([.17, .17, .15, .1]) if level == 0 else np.array([.17, .15, .1])) * self.wide, (6, 3)[level], (x + w // 2, y, w // 4, h), sheet, bone, gloss=gloss))
        return out


# --- Movement ----------------------------------------------------------------------


class Hold:
    """What the right hand holds: its grip, and the way it points (`g`) and turns its knuckle side (`k`) as the figure stands."""

    def __init__(self, grip, g, k, most=40):
        self.grip, self.rest, self.most = np.asarray(grip, float), square(g, k), most

    def hand(self, axes, forearm):
        """The hand's own axes. It gives way in the grip and takes part of the angle, so that the wrist need not take it all."""
        g, k = axes[:, 0], axes[:, 1]
        a = np.radians(self.most) * (forearm @ g) / max(np.hypot(forearm @ g, forearm @ k), 1e-6)  # A sine, so it never jumps from one side to the other.
        return square(np.cos(a) * g - np.sin(a) * k, np.cos(a) * k + np.sin(a) * g)


def legs(m, seated, hips, knees, feet, to):
    """A rider's legs, from hips that have moved to feet in the stirrups or wherever they are."""
    for thigh, calf, H, K, F, goal in zip((23, 28), (24, 29), *(np.asarray(k, float) for k in (hips, knees, feet, to))):
        m[thigh], m[calf], _ = bent(H, at(seated, H), K - H, goal, H, K, F, seated[:, :3] @ (K - H))


class Rider:
    """A mounted man's joints as he stands, and his bones for a pose that is told by hips, chest, head and hands."""

    HIPS, CHEST, HEAD, L_UPPER, L_FORE, L_THIGH, L_CALF, R_UPPER, R_FORE, HAND, R_THIGH, R_CALF, WEAPON, REINS = (
        18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31)

    def __init__(self, waist, nape, right, left, hold, rein, rein_axes, hips, knees, feet, palm=.98, wide=1.75):
        """`right` and `left` are shoulder and elbow. The wrists follow from the fists."""
        self.waist, self.nape, self.hold, self.rein, self.palm, self.wide = np.array(waist, float), np.array(nape, float), hold, np.array(rein, float), palm, wide
        self.hips, self.knees, self.feet = (np.array(k, float) for k in (hips, knees, feet))
        self.rein_axes = square(*rein_axes)
        self.S, self.E = np.array(right, float)
        self.fist = self.reach(hold.rest, self.hold.grip, self.S, self.E)
        self.W = self.wrist(self.fist, hold.grip, False)
        self.SL, self.EL = np.array(left, float)
        self.WL = self.wrist(self.rein_axes, self.rein, True)

    def wrist(self, axes, grip, left):
        g, k = axes[:, 0], axes[:, 1]
        return grip - k * self.wide * self.palm - np.cross(k, g) * (-1 if left else 1) * self.wide * .18

    def reach(self, axes, grip, shoulder, elbow):
        """The fist's axes when the arm comes from an elbow there."""
        fist = axes
        for _ in range(4):
            fist = self.hold.hand(axes, unit(self.wrist(fist, grip, False) - elbow))
        return fist

    def pose(self, m, horse, hips=(0, 0, 0), hips_turn=(0, 0, 0), chest=(0, 0, 0), head=(0, 0, 0), grip=None, axes=None, elbow=None,
             rein=None, elbow_left=None, rein_turn=(0, 0, 0), weapon=None, feet=None, seat=None):
        """Fill a row. Places of hands and feet are on the horse, as it stands. Turns are degrees about x, y and z: back, left, right."""
        r = lambda t: turn(Z, t[2]) @ turn(Y, t[1]) @ turn(X, t[0])  # noqa: E731
        seated = after(horse, about(r(hips_turn), self.waist - [0, 0, 3], self.waist - [0, 0, 3] + np.asarray(hips, float))) if seat is None else seat
        m[self.HIPS] = seated
        m[self.CHEST] = body = after(seated, about(r(chest), self.waist))
        m[self.HEAD] = after(body, about(r(head), self.nape))
        # The right arm: the elbow and the fist agree after a few turns.
        axes = self.hold.rest if axes is None else axes
        axes, grip = horse[:, :3] @ axes, at(horse, self.hold.grip if grip is None else grip)
        side = body[:, :3] @ (self.E - self.S if elbow is None else np.asarray(elbow, float))
        S, fist, knee = at(body, self.S), axes, None
        for _ in range(6):
            wrist = self.wrist(fist, grip, False)
            knee = at(bent(self.S, S, self.E - self.S, wrist, self.S, self.E, self.W, side)[0], self.E)
            fist = self.hold.hand(axes, unit(wrist - knee))
        wrist = self.wrist(fist, grip, False)
        m[self.R_UPPER], m[self.R_FORE], came = bent(self.S, S, self.E - self.S, wrist, self.S, self.E, self.W, side)
        grip = grip + came - wrist
        self.was = body[:, :3].T @ unit(at(m[self.R_FORE], self.E) - S)  # Where the elbow went, for the next row to go on from.
        m[self.HAND] = about(fist @ self.fist.T, self.hold.grip, grip)
        m[self.WEAPON] = about(axes @ self.hold.rest.T, self.hold.grip, grip) if weapon is None else weapon
        # The left hand has the reins.
        hold = horse[:, :3] @ r(rein_turn) @ self.rein_axes
        place = at(horse, self.rein if rein is None else rein)
        side = body[:, :3] @ (self.EL - self.SL if elbow_left is None else np.asarray(elbow_left, float))
        wrist = self.wrist(hold, place, True)
        m[self.L_UPPER], m[self.L_FORE], came = bent(self.SL, at(body, self.SL), self.EL - self.SL, wrist, self.SL, self.EL, self.WL, side)
        m[self.REINS] = after(horse, about(np.eye(3), self.rein, self.rein if rein is None else np.asarray(rein, float)))
        legs(m, seated, self.hips, self.knees, self.feet, [at(horse, f) for f in self.feet] if feet is None else feet)
        return m


# --- Paint -----------------------------------------------------------------------


def noise(seed, shape, cells):
    rng = np.random.default_rng(seed)
    small = rng.random((cells[0] + 1, cells[1] + 1))
    small[:, -1] = small[:, 0]
    y, x = (np.linspace(0, c - 1e-6, s) for c, s in zip(cells, shape))
    i, j = y.astype(int), x.astype(int)
    s, t = (y - i)[:, None], (x - j)[None]
    s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
    return (small[i][:, j] * (1 - t) + small[i][:, j + 1] * t) * (1 - s) + (small[i + 1][:, j] * (1 - t) + small[i + 1][:, j + 1] * t) * s


def tone(colour, light):
    """A paint made lighter towards white and darker towards its own deep shade."""
    c, k = np.asarray(colour, float), np.asarray(light, float)[..., None]
    return np.where(k > 1, c + (255 - c) * (1 - np.exp(-(np.maximum(k, 1) - 1) * .8)), c * np.clip(k, 0, 1) ** np.array([.94, 1.02, 1.08]))


def mix(a, b, t):
    t = np.asarray(t, float)[..., None]
    return a * (1 - t) + np.asarray(b, float) * t


def bump(x, middle, wide):
    return np.exp(-(((x - middle) / wide) ** 2))


class Sheet:
    """Patches of new paint on the empty part of a sheet, laid in rows."""

    def __init__(self, rgb, area):
        self.rgb, (self.x0, self.y0, self.x1, self.y1), self.boxes = rgb, area, {}
        self.x, self.y, self.row = self.x0, self.y0, 0
        self.size = rgb.shape[1], rgb.shape[0]

    def patch(self, name, w, h, paint):
        """`paint` takes u and v from 0 to 1 and gives colours. The colours run on to the patch's rim."""
        if name not in self.boxes:
            if self.x + w > self.x1:
                self.x, self.y, self.row = self.x0, self.y + self.row, 0
            if self.y + h > self.y1:
                raise SystemExit(f'no room for {name}')
            v, u = np.mgrid[0:h, 0:w].astype(float)
            u, v = np.clip((u - 3.5) / (w - 8), 0, 1), np.clip((v - 3.5) / (h - 8), 0, 1)
            self.rgb[self.y:self.y + h, self.x:self.x + w] = np.clip(paint(u, v), 0, 255)
            self.boxes[name] = self.x, self.y, w, h
            self.x, self.row = self.x + w, max(self.row, h)
        return self.boxes[name]


def metal(colour, seed, wear=.1, bands=()):
    """Worn metal, with darker lines at `bands` along v."""
    def paint(u, v):
        n = noise(seed, u.shape, (6, 6)) * .6 + noise(seed + 1, u.shape, (24, 20)) * .4
        out = tone(colour, 1 + wear * 3 * (n - .5))
        for b in bands:
            out = mix(out, tone(colour, .35), .8 * bump(v, b, .012))
        return out
    return paint


def fist_paint(colour, seed, plated=False, nails=None):
    """The back of the hand on the left half, the four fingers on the right one: a dark furrow between two, and lines at the joints."""
    def paint(u, v):
        n = noise(seed, u.shape, (10, 12)) - .5
        palm, f = u < .5, np.clip((u - .5) * 2, 0, 1)
        out = tone(colour, 1.02 + .2 * n)
        # Tendons on the back, near the knuckles.
        out = mix(out, tone(colour, .72), palm * .5 * step(.35, .8, v) * (.5 + .5 * np.cos(2 * np.pi * (u * 2 * 8))) ** 3)
        if plated:
            for b in (.2, .4, .6, .8):
                out = mix(out, tone(colour, .3), palm * .85 * bump(v, b, .02))
                out = mix(out, tone(colour, 1.7), palm * .5 * bump(v, b + .05, .02))
        between = np.minimum.reduce([np.abs(f - b) for b in (.265, .5, .735)])
        out = mix(out, tone(colour, .3), ~palm * .85 * bump(between, 0, .03))
        for b in (.32, .62):
            out = mix(out, tone(colour, .55 if not plated else .32), ~palm * .55 * bump(v, b, .025))
        out = mix(out, tone(colour, 1.35), ~palm * .35 * bump(v, .2, .07) * (between > .05))
        if nails is not None:
            out = mix(out, nails, ~palm * .6 * (bump(v, .93, .05) * (between > .06)))
        return out
    return paint
