"""Makes the travelling scholar of the 3D map's trade roads (#4757), who leads a donkey cart of papyrus rolls, and packs both to
assets/tabletop/scholars.

    python3 tools/art/caravans/scholar.py [OUT_DIR]

The donkey is the packhorse of assets/tabletop/caravans without its load, smaller and grey, with long ears, and it walks as that does. The
scholar walks the `Walk_Loop` of the Universal Animation Library (Quaternius, CC0; tools/art/tabletop/PROVENANCE-ual.md) as it is. His left
arm goes with his chest. The cloth over the front of the cart takes the colour of the empire that sends him. Measures are metres on the
library's skeleton: x to the left, y behind, z up."""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tabletop"))
from pack import level_of, pack

TABLETOP = HERE.parents[2] / "assets/tabletop"
# Drawn large like the other caravans and made small by `caravans::size`. On the board his front points east, and his left is north.
K = 10 / 1.86
TURN = np.array([[0, -1., 0], [-1, 0, 0], [0, 0, 1]])
MAN = ["pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "Head", "upperarm_r", "lowerarm_r", "hand_r",
       "thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r"]
# The donkey's bones, of which the first carries its trunk and the cart, then the man's, then the wheels'.
DONKEY = 18
BONES = [f"d{k}" for k in range(DONKEY)] + MAN + ["wheel"]
B = {b: k for k, b in enumerate(BONES)}
CHEST = {"spine_03": 1.}
# Undyed linen, a wool mantle of faded woad, leather, papyrus, the donkey's coat, wood, and the pale cloth that is dyed.
PAINT = {"linen": (214, 200, 168), "mantle": (72, 86, 102), "border": (176, 142, 84), "skin": (171, 118, 84), "hair": (72, 54, 42),
         "leather": (104, 66, 40), "strap": (76, 48, 32), "roll": (250, 242, 216), "end": (150, 112, 68), "coat": (128, 116, 104),
         "points": (62, 54, 48), "muzzle": (196, 186, 170), "oak": (92, 64, 42), "dark": (58, 40, 28), "cloth": (244, 240, 230)}
SWATCH = 16
TAU = 2 * np.pi
# How much smaller the donkey is than the packhorse, the way that one of its strides covers, and where its middle is before the cart's.
SMALL = .76
STRIDE = 10.237 * SMALL
AHEAD = 3.6
# Two strides turn the wheels once, so they never slip.
WHEEL = 2 * STRIDE / TAU / K
AXLE = 1.12
# The scholar walks at the donkey's left.
BESIDE = np.array([.66, -1.52, 0])


def ease(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Mesh:
    def __init__(self):
        self.p, self.n, self.uv, self.w, self.t, self.dyed = [], [], [], [], [], []
        self.size = 0

    def grid(self, P, paint, hold, shade=0., around=True):
        """Rows of places, each once round or from side to side. `hold(p)` shares a corner among bones, or is one bone's name. `shade`
        goes from -1 to 1."""
        rows, cols = P.shape[:2]
        across = np.roll(P, -1, 1) - np.roll(P, 1, 1) if around else np.gradient(P, axis=1)
        normal = unit(np.cross(across, np.gradient(P, axis=0)))
        at = np.arange(rows * cols).reshape(rows, cols)
        right = np.roll(at, -1, 1) if around else at[:, 1:]
        left = at if around else at[:, :-1]
        a, b, c, d = (m.ravel() for m in (left[:-1], right[:-1], right[1:], left[1:]))
        tris = np.concatenate([np.c_[a, b, c], np.c_[a, c, d]])
        flat = P.reshape(-1, 3)
        size = np.linalg.norm(np.cross(flat[tris[:, 1]] - flat[tris[:, 0]], flat[tris[:, 2]] - flat[tris[:, 0]]), axis=1)
        self.add(flat, normal.reshape(-1, 3), tris[size > 1e-8], paint, hold, np.broadcast_to(shade, (rows, cols)).ravel())

    def add(self, p, n, tris, paint, hold, shade):
        k = list(PAINT).index(paint)
        u = (k % 8 * SWATCH + 8 + 5 * np.clip(shade, -1, 1)) / (8 * SWATCH)
        self.p.append(p)
        self.dyed.append(np.full(len(p), paint == "cloth"))
        self.n.append(n)
        self.uv.append(np.c_[u, np.full(len(p), (k // 8 + .5) / 8)])
        w = np.zeros((len(p), len(BONES)))
        for bone, share in (hold(p) if callable(hold) else hold if isinstance(hold, dict) else {hold: 1.}).items():
            w[:, B[bone]] += share
        self.w.append(w)
        self.t.append(tris + self.size)
        self.size += len(p)

    def tube(self, line, radii, sides, paint, hold, side=(1, 0, 0), shade=0., ends=(None, None)):
        """A round bar along a line, `radii` its half width along `side` and across it. `ends` are the paints of its two flat ends."""
        line, radii = np.asarray(line, float), np.asarray(radii, float)
        radii = np.c_[radii, radii] if radii.ndim == 1 else radii
        way = unit(np.gradient(line, axis=0))
        x = unit(np.asarray(side, float) - way * (way @ np.asarray(side, float))[:, None])
        y = np.cross(way, x)
        t = np.arange(sides) / sides * TAU
        P = line[:, None] + radii[:, :1, None] * np.cos(t)[None, :, None] * x[:, None] + radii[:, 1:, None] * np.sin(t)[None, :, None] * y[:, None]
        self.grid(P, paint, hold, shade)
        for end, k, turn in zip(ends, (0, -1), (-1, 1)):
            if end:
                fan = np.array([[0, i, i + 1] for i in range(1, sides - 1)])
                self.add(P[k], np.tile(way[k] * turn, (sides, 1)), fan if turn > 0 else fan[:, ::-1], end, hold, np.zeros(sides))

    def ball(self, middle, radii, rows, sides, paint, hold, shade=0., keep=None):
        a = np.linspace(-np.pi / 2, np.pi / 2, rows)
        t = np.arange(sides) / sides * TAU
        P = np.stack([np.cos(a)[:, None] * np.cos(t), np.cos(a)[:, None] * np.sin(t), np.sin(a)[:, None] * np.ones(sides)], -1)
        P = P * radii if keep is None else keep(P) * radii
        self.grid(P + np.asarray(middle), paint, hold, shade)
        # The normals of a pole have no way round it.
        self.n[-1] = unit((self.p[-1] - middle) / np.square(radii))

    def arrays(self):
        return [np.concatenate(v) for v in (self.p, self.n, self.uv, self.w, self.t)]


# How wide and how deep he is in his tunic, from the hem to the neck.
BODY = np.array([(.27, .235, .215), (.45, .215, .19), (.7, .2, .16), (.9, .19, .135), (1.05, .17, .12), (1.22, .188, .128), (1.36, .2, .12),
                 (1.43, .165, .1), (1.49, .09, .075), (1.52, .062, .062)])


def cloth(p):
    """The trunk's bones down to the hips, then the legs: each side goes with its own, and the hem behind with the shin."""
    x, y, z = p.T
    up = ease(z, 1.0, 1.4)
    out = {"spine_03": up, "spine_01": (1 - up) * ease(z, .88, 1.08)}
    low = 1 - up - out["spine_01"]
    leg = .7 * low * (1 - ease(z, .55, .95))
    left = ease(x, -.12, .12)
    shin = (1 - ease(z, .3, .62)) * (.35 + .4 * ease(y, -.05, .15))
    out["pelvis"] = low - leg
    for s, share in (("l", left), ("r", 1 - left)):
        out[f"thigh_{s}"], out[f"calf_{s}"] = leg * share * (1 - shin), leg * share * shin
    return out


def around(z, t, more=0.):
    """A place on his clothes at a height and an angle, 0 at his left and a quarter round behind him."""
    wide, deep = (np.interp(z, BODY[:, 0], BODY[:, k]) + more for k in (1, 2))
    return np.stack(np.broadcast_arrays(wide * np.cos(t), deep * np.sin(t), z), -1)


def man(level):
    """The scholar, finer at 0 than at 1."""
    m = Mesh()
    n = [12, 7][level]
    pick = lambda *of: of[level]  # noqa: E731
    t = np.arange(n) / n * TAU
    # The tunic, with folds that deepen towards the hem.
    z = np.array(pick([.27, .5, .78, 1.03, 1.3, 1.44, 1.51], [.27, .7, 1.1, 1.42, 1.51]))[:, None]
    wave = np.cos(t * n / 2) if level < 1 else 0 * t
    deep = .022 * (1 - ease(z, .4, 1.))
    m.grid(around(z, t, deep * wave), "linen", cloth, .75 * wave * (1 - ease(z, .7, 1.3)) - .5 * (1 - ease(z, .27, .32)))
    # The mantle: over the left shoulder, under the right arm, and down to the shins.
    rows = pick(5, 4)
    high = 1.18 + .29 * ease(np.cos(t), -.55, .6)
    foot = .53 + .1 * np.cos(t + .7)
    share = np.linspace(0, 1, rows)[:, None]
    z = foot + (high - foot) * share
    bulge = .055 * ease(np.cos(t), .1, .9) * ease(z, .75, 1.05) * (1 - ease(z, 1.3, 1.45))
    drape = np.cos(n / 4 * t + 5 * share) if level < 1 else 0 * z
    m.grid(around(z, t, .03 + bulge + .012 * drape), "mantle", cloth, .8 * drape)
    if level < 1:
        z = foot + np.array([[-.005], [.05]])
        m.grid(around(z, t, .037 + .012 * drape[:1]), "border", cloth)
        # The roll of cloth across his chest and back.
        line = around(high - .01, t, .035)
        line = np.concatenate([line, line[:1]])
        m.tube(line, np.full(len(line), .03), pick(4, 3), "mantle", cloth, side=(0, 0, 1), shade=.6)
    # Shins and shoes.
    for s, x in (("l", .089), ("r", -.089)):
        m.tube([(x, .0, .5), (x, .025, .3), (x, .036, .08)], [.055, .052, .036], pick(5, 4), "skin", f"calf_{s}")
        m.tube([(x, .085, .055), (x, .04, .062), (x, -.06, .045), (x * 1.08, -.17, .03), (x * 1.08, -.2, .025)],
               np.array([(.02, .03), (.05, .055), (.055, .042), (.05, .028), (.015, .012)]), pick(6, 4), "leather", f"foot_{s}")
    # The right arm hangs, and the walk swings it. Its joints lie in a line, as in `hang`.
    p = lambda far: SHOULDER + HANG * far  # noqa: E731
    m.tube([p(-.03), p(.06), p(.17), p(.27)], [.05, .075, .078, .085], pick(6, 4), "linen", lambda q: {"upperarm_r": 1 - .3 * (q[:, 2] > 1.42), "spine_03": .3 * (q[:, 2] > 1.42)})
    m.tube([p(.2), p(.3), p(.4), p(.53)], [.04, .044, .038, .028], pick(5, 4), "skin",
           lambda q: (lambda k: {"upperarm_r": 1 - k, "lowerarm_r": k})(ease((SHOULDER - q)[:, 2], .24, .31)))
    m.ball(p(.6), (.03, .045, .085), pick(4, 3), pick(5, 4), "skin", "hand_r")
    # The left forearm comes out of the mantle and holds two rolls against his chest.
    m.tube([(.23, -.02, 1.13), (.2, -.12, 1.12), (.1, -.225, 1.15), (.05, -.245, 1.165)], [.06, .055, .038, .032], pick(5, 4), "skin", CHEST, side=(0, 0, 1))
    m.ball((.02, -.25, 1.18), (.055, .04, .05), pick(4, 3), pick(5, 4), "skin", CHEST)
    for foot_, top, r in (((.05, -.2, .98), (.2, -.17, 1.53), .062), ((-.03, -.195, 1.02), (.09, -.185, 1.48), .056))[:pick(2, 1)]:
        m.tube([foot_, top], [r, r], pick(6, 4), "roll", CHEST, ends=("end", "end"))
    # The case on his back, of leather with a rim, and the rolls in it.
    back = lambda x, y, z: (x, .275 + y, z)  # noqa: E731
    m.tube([back(0, -.01, .88), back(0, 0, .92), back(0, .01, 1.2), back(0, .02, 1.42)], np.array([.14, .175, .19, .2]), pick(8, 6), "leather", CHEST, ends=("strap", "strap"))
    if level < 1:
        for z in (.97, 1.36):
            r = .18 + .017 * (z > 1)
            m.tube([back(0, .01, z - .03), back(0, .01, z + .03)], [r + .008, r + .008], pick(8, 6), "border", CHEST)
    stuck = [(-.1, .06, .27), (.105, .055, .22), (.0, -.09, .31), (.0, .12, .17), (-.115, -.055, .15), (.115, -.065, .19), (.0, .01, .25)][:pick(7, 4)]
    for k, (x, y, far) in enumerate(stuck):
        r = [.068, .08][level]
        lean = np.array([1.1 * x, 1.1 * y, 1.]) * (far + .07)
        m.tube([back(x, y, 1.4), np.array(back(x, y, 1.4)) + lean], [r, r], pick(6, 4), "roll", CHEST, ends=(None, "end"), shade=.5 - .5 * (k % 3))
    if level < 1:
        # The strap over his right shoulder.
        m.tube([(-.1, .13, 1.32), (-.115, .06, 1.46), (-.12, -.03, 1.465), (-.1, -.12, 1.36), (-.02, -.155, 1.22)], np.tile([.028, .012], (5, 1)), 4, "strap", CHEST)
    # His head, a tenth larger than life, bends a little over the road.
    m.tube([(0, .005, 1.46), (0, -.01, 1.6)], [.058, .055], pick(5, 4), "skin", "neck_01")
    c = np.array([0, -.03, 1.7])
    m.ball(c, (.088, .112, .138), pick(6, 4), pick(8, 6), "skin", "Head")
    hair = lambda P: np.where((P[..., 1:2] < -.35) & (P[..., 2:] < .55), P * .8, P)  # noqa: E731
    m.ball(c + [0, .016, .022], (.102, .118, .135), pick(6, 4), pick(9, 6), "hair", "Head", keep=hair)
    beard = lambda P: P * np.where(P[..., 1:2] > .3, .7, 1.)  # noqa: E731
    m.ball(c + [0, -.055, -.095], (.07, .075, .085), pick(5, 3), pick(7, 5), "hair", "Head", shade=-.3, keep=beard)
    return m


LIBRARY = np.load(HERE.parent / "tabletop/ual.npz")
REST = json.loads((HERE.parent / "tabletop/ual.json").read_text())
SHOULDER = np.array(REST["rest"]["upperarm_r"])
HANG = unit(np.array([-.12, 0, -1.]))


def hang():
    """What brings the library's arm, held out to his right, down beside him."""
    x = -HANG
    y = np.array([0, 1., 0])
    turn = np.stack([x, y, np.cross(x, y)], 1)
    return np.c_[turn, SHOULDER - turn @ SHOULDER]


def walk():
    """Every row of the walk but the last, which is the first again, on his own bones."""
    first, count, _ = REST["clips"]["walk"]
    names = list(LIBRARY["names"])
    rows = np.zeros((count - 1, len(MAN), 3, 4))
    for k, bone in enumerate(MAN):
        j = names.index(bone)
        rows[:, k, :, :3], rows[:, k, :, 3] = LIBRARY["R"][first:first + count - 1, j], LIBRARY["T"][first:first + count - 1, j]
        if bone in ("upperarm_r", "lowerarm_r", "hand_r"):
            down = hang()
            turn = rows[:, k, :, :3] @ down[:, :3].T
            rows[:, k, :, 3] -= (turn @ down[:, 3])
            rows[:, k, :, :3] = turn
    return rows


def sky(p, n, tris):
    """How open each corner lies: the share of what it faces with nothing in the way within half a metre."""
    k = np.arange(48)
    z, a = 1 - (2 * k + 1) / 48, k * 2.39996
    rays = np.stack([np.cos(a) * np.sqrt(1 - z * z), np.sin(a) * np.sqrt(1 - z * z), z], 1)
    a, b, c = (p[tris[:, i]] for i in range(3))
    e, f = b - a, c - a
    free, faced = np.zeros(len(p)), np.zeros(len(p))
    for ray in rays:
        h = np.cross(ray, f)
        det = (e * h).sum(1)
        ok = abs(det) > 1e-10
        inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
        on = np.flatnonzero(n @ ray > .05)
        s = (p[on] + n[on] * .012)[:, None] - a[None]
        u = (s * h).sum(2) * inv
        q = np.cross(s, e[None])
        v, far = (q @ ray) * inv, (q * f).sum(2) * inv
        hit = (ok & (u > 0) & (v > 0) & (u + v < 1) & (far > 0) & (far < .5)).any(1)
        faced[on] += 1
        free[on] += ~hit
    return .3 + .7 * free / np.maximum(faced, 1)


def sheet():
    out = np.zeros((8 * SWATCH, 8 * SWATCH, 3))
    for k, colour in enumerate(PAINT.values()):
        tone = (1 + .28 * np.linspace(-1, 1, SWATCH))[None, :, None]
        x, y = k % 8 * SWATCH, k // 8 * SWATCH
        out[y:y + SWATCH, x:x + SWATCH] = np.array(colour) * tone
    return Image.fromarray(out.clip(0, 255).round().astype("u1"))


def donkey(level):
    """The packhorse without its load, on the board."""
    d = level_of(TABLETOP / "caravans", "packhorse", level)
    sheet = np.asarray(Image.open(TABLETOP / "caravans/paint.webp").convert("RGB")).astype(int)
    own = sheet[tuple((d["uv"][:, ::-1] * sheet.shape[:2]).astype(int).T)]
    # Its coat, its dark points and its harness, by the paint nearest to each corner's. The rest is the load.
    paints = np.array([(.19, .082, .036), (.026, .02, .018), (.075, .036, .02), (.62, .5, .31), (.45, .345, .2), (.33, .225, .11),
                       (.64, .32, .045), (.33, .05, .03), (.27, .16, .08), (.13, .075, .04)])
    which = abs(own[:, None] - 255 * (1.055 * paints ** (1 / 2.4) - .055)).sum(2).argmin(1)
    used, tris = np.unique(d["tris"][(which[d["tris"]] < 3).all(1)], return_inverse=True)
    pos, which = d["pos"][used] * SMALL, which[used]
    paint = np.array([list(PAINT).index(v) for v in ("coat", "points", "leather")])[which]
    paint[(pos[:, 0] > pos[:, 0].max() - .1 * np.ptp(pos[:, 0])) & (which < 2)] = list(PAINT).index("muzzle")
    w = np.zeros((len(pos), len(BONES)))
    for bone, share in zip(d["bones"][used].T, d["weights"][used].T):
        w[np.arange(len(pos)), bone] += share
    return {"pos": pos + [AHEAD, 0, 0], "normal": d["normal"][used], "uv": np.c_[paint % 8 + .5, paint // 8 + .5] / 8, "w": w, "tris": tris.reshape(-1, 3),
            "open": np.maximum(d["open"][used], .75), "dyed": np.zeros(len(pos), bool)}


def box(m, low, high, paint, hold, shade=0.):
    low, high = np.array(low, float), np.array(high, float)
    for axis in range(3):
        u, v = [a for a in range(3) if a != axis]
        for side in (0, 1):
            P, n = np.zeros((4, 3)), np.zeros(3)
            P[:, axis], n[axis] = (low, high)[side][axis], 2 * side - 1
            P[:, u], P[:, v] = [low[u], high[u], high[u], low[u]], [low[v], low[v], high[v], high[v]]
            t = np.array([[0, 1, 2], [0, 2, 3]])
            m.add(P, np.tile(n, (4, 1)), t if np.cross(P[1] - P[0], P[2] - P[0]) @ n > 0 else t[:, ::-1], paint, hold, np.full(4, shade))


def cart(level):
    """The cart with its rolls and its cloth, and the donkey's ears."""
    m, pick = Mesh(), lambda *of: of[level]
    for s in (-1, 1):
        root = np.array([.07 + s * .05, -(AHEAD + 3.6) / K, 7.7 / K])
        m.tube([root, root + [s * .035, .03, .13], root + [s * .05, .05, .26]], np.array([(.03, .02), (.045, .022), (.008, .008)]), pick(5, 4, 3), "coat", "d3")
    front, back, half, floor, top = AXLE - .78, AXLE + .78, .5, .6, 1.5
    if level < 2:
        box(m, (-half, front, floor), (half, back, floor + .06), "oak", "d0")
    for y in (front, back - .04):
        box(m, (-half, y, floor), (half, y + .04, floor + .26), "oak", "d0")
    for s in (-1, 1):
        x, w = s * half, s * (half + .13)
        box(m, (min(x, x + s * .04), front, floor), (max(x, x + s * .04), back, floor + .26), "oak", "d0", .3)
        m.tube([(s * .4, front + .1, floor), (s * .33, -.05, .78), (s * .3, -AHEAD / K - .35, .86)], [.035, .035, .025], pick(4, 3, 3), "dark", "d0")
        # A wheel of planks with two battens.
        m.tube([(w - .04, AXLE, WHEEL), (w + .04, AXLE, WHEEL)], [WHEEL, WHEEL], pick(18, 12, 8), "oak", "wheel", side=(0, 0, 1), ends=("oak", "oak"), shade=-.9)
        if level < 2:
            for off in (-.18, .18):
                box(m, (min(w, w + s * .05), AXLE + off - .04, WHEEL - .38), (max(w, w + s * .05), AXLE + off + .04, WHEEL + .38), "dark", "wheel")
        if level < 1:
            m.tube([(w - .1, AXLE, WHEEL), (w + .1, AXLE, WHEEL)], [.08, .08], 6, "dark", "wheel", side=(0, 0, 1), ends=("dark", "dark"))
    # The rolls lie lengthwise, and only those that show at the open back are there.
    edge = front + .92
    r, z, row = pick(.085, .1, .15), floor + .28, 0
    while z + r < top:
        w = half * (1 - .62 * max(0, (z - floor - .3) / (top - floor - .3)) ** 1.6)
        for x in np.linspace(r - w, w - r, max(2, int((w - r) / r) + 1)):
            j = .05 * np.sin(17 * x + 5 * row)
            # What another roll hides on every side but the back is only an end.
            deep = edge - .12 if abs(x) > w - 3 * r or z + 3 * r >= top else back - .1
            m.tube([(x, deep, z), (x, back - .02 + j, z + .02)], [r, r], pick(6, 5, 4), "roll", "d0", side=(0, 0, 1), ends=(None, "end"), shade=.6 - .45 * ((row + int(9 * x)) % 3))
        z, row = z + 1.75 * r, row + 1
    # The cloth over the front of the load falls over the sides.
    q = np.linspace(-np.pi / 2, np.pi / 2, pick(11, 9, 5))
    y = np.linspace(front - .05, edge, pick(5, 3, 2))[:, None]
    sag = .025 * np.cos((y - front) / (edge - front) * 2 * TAU) if level < 2 else 0 * y
    P = np.stack(np.broadcast_arrays((half + .07) * np.sin(q), y + .025 * np.sin(6 * q) * (y > front), floor + .12 + (top - floor + .02 + sag) * np.maximum(np.cos(q), 0) ** .7), -1)
    m.grid(P, "cloth", "d0", .35 * np.cos(4 * q), around=False)
    # Its front hangs down before the load.
    low = P[0] * [1, 1, 0] + [0, 0, floor + .12]
    m.grid(np.stack([low, P[0]]), "cloth", "d0", -.5, around=False)
    return m


def on_board(m, at=0):
    p, n, uv, w, tris = m.arrays()
    p = p + at
    return {"pos": p @ TURN.T * K, "normal": n @ TURN.T, "uv": uv, "w": w, "tris": tris, "open": sky(p, n, tris), "dyed": np.concatenate(m.dyed)}


def whole(level):
    parts = [donkey(level), on_board(cart(level)), on_board(man(min(level, 1)), BESIDE)]
    print(level, [len(q["tris"]) for q in parts])
    first = np.cumsum([0] + [len(q["pos"]) for q in parts])
    out = {k: np.concatenate([q[k] for q in parts]) for k in ("pos", "normal", "uv", "w", "open", "dyed")}
    most = np.argsort(-out["w"], axis=1, kind="stable")[:, :4]
    share = np.take_along_axis(out.pop("w"), most, 1)
    extra = np.zeros((len(most), 4), "u1")
    extra[:, 0] = 255 * out.pop("dyed")
    return out | {"normal": unit(out["normal"]), "tris": np.concatenate([q["tris"] + k for q, k in zip(parts, first)]), "extra": extra,
                  "bones": most, "weights": share / share.sum(1, keepdims=True)}


def poses(count=80):
    """Four strides of the donkey, five of the man and two turns of the wheels take the same way."""
    rows, k = np.tile(np.eye(3, 4), (count, len(BONES), 1, 1)), np.arange(count) / count

    def blend(all_, at):
        a, t = at.astype(int), (at % 1)[:, None, None, None]
        return all_[a % len(all_)] * (1 - t) + all_[(a + 1) % len(all_)] * t

    listed = json.loads((TABLETOP / "caravans/manifest.json").read_text())
    clip = listed["clips"]["packhorse"]
    horse = np.fromfile(TABLETOP / "caravans/poses.f32", "<f4").reshape(-1, listed["bones"], 3, 4)[clip["first"]:clip["first"] + clip["count"], :DONKEY].astype(float)
    horse[..., 3] *= SMALL
    his = walk()
    his = np.concatenate([TURN @ his[..., :3] @ TURN.T, (his[..., 3] @ TURN.T * K)[..., None]], -1)
    for own, turns, first, at in ((horse, 4, 0, np.array([AHEAD, 0, 0])), (his, 5, DONKEY, BESIDE @ TURN.T * K)):
        own = blend(own, k * turns * len(own))
        own[..., 3] += at - own[..., :3] @ at
        rows[:, first:first + own.shape[1]] = own
    c, s = np.cos(k * 2 * TAU), np.sin(k * 2 * TAU)
    turn = rows[:, -1, :, :3]
    turn[:, 0, 0], turn[:, 0, 2], turn[:, 2, 0], turn[:, 2, 2] = c, s, -s, c
    hub = np.array([-AXLE * K, 0, WHEEL * K])
    rows[:, -1, :, 3] = hub - turn @ hub
    return rows


def main(out):
    levels, rows = [whole(k) for k in range(3)], poses()
    pack(out, {"scholar": levels}, sheet(), poses=np.concatenate([np.tile(np.eye(3, 4), (1, len(BONES), 1, 1)), rows]),
         clips={"scholar": {"first": 1, "count": len(rows), "loop": True, "stride": round(4 * STRIDE, 3)}})


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve() if sys.argv[1:] else TABLETOP / "scholars")
