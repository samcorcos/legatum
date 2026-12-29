"""Clean kit for a soldier of the 3D map, and movement for him by key poses. `pikes.py` uses it.

A figure takes three things from a pack in the repository's history: the places of its joints, its stone and its face. All else is laid
here as smooth skins (limbs with rings close together at the elbow and knee, a trunk, fists that close round what they hold), each with a
patch of paint of its own that all three levels share. Where one part shades another is worked out from the shape and goes into the paint.
Units are map units: x to his left, y ahead, z up. A turn about +x leans him back, about +y to his left, about +z to his right.
"""

import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from idle import BONES, PARENT, TRUNK, about, at, joints, onto, turned  # noqa: E402

ROOT = Path(__file__).resolve().parents[4]
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 3), ("open", "i1"), ("uv", "<u2", 2), ("extra", "u1", 4)])
B = {b: i for i, b in enumerate(BONES)}
WEAPON, STONE = 19, 2.77
SHEET = 1536, 1024
X, Y, Z = np.eye(3)


def step(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def perp(v, axis):
    return unit(v - axis * (np.asarray(v, float) @ axis))


def after(a, b):
    """First b, then a."""
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def undo(a):
    return np.c_[a[:, :3].T, -a[:, :3].T @ a[:, 3]]


def angle(r):
    """A rotation as an axis times its angle."""
    v = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]])
    s, c = np.linalg.norm(v) / 2, (np.trace(r) - 1) / 2
    a = np.arctan2(s, c)
    if s > 1e-5:
        return v / (2 * s) * a
    if c > 0:
        return np.zeros(3)
    axis = np.sqrt(np.maximum((np.diag(r) + 1) / 2, 0))
    k = axis.argmax()
    return axis * np.where(np.arange(3) == k, 1, np.sign(r[k] + 1e-12)) * a


def between(a, b, t, pivot):
    """Part of the way from one placing of a bone to another, with `pivot` on a straight line."""
    turn = turned(angle(b[:, :3] @ a[:, :3].T) * t) @ a[:, :3]
    return about(turn, pivot, at(a, pivot) * (1 - t) + at(b, pivot) * t)


# --- Paint: colours are sRGB from 0 to 1, u runs round a part and v along it ----------------


def rgb(code):
    return np.array([int(code[i : i + 2], 16) for i in (0, 2, 4)]) / 255


def mix(a, b, t):
    return np.asarray(a) + (np.asarray(b) - np.asarray(a)) * np.asarray(t, float)[..., None]


def line(x, middle, half, soft):
    return 1 - step(np.abs(x - middle), half, half + soft)


def noise(seed, u, v, across, along):
    """Soft unevenness from -1 to 1 that closes round u."""
    g = np.random.default_rng(seed).random((along + 2, across)) * 2 - 1
    x, y = u * across, np.clip(v, 0, 1) * along
    i, j = np.floor(x).astype(int), np.floor(y).astype(int)
    s, t = x - i, y - j
    s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
    i0, i1 = i % across, (i + 1) % across
    return (g[j, i0] * (1 - s) + g[j, i1] * s) * (1 - t) + (g[j + 1, i0] * (1 - s) + g[j + 1, i1] * s) * t


def lit(colour, light):
    """A colour lighter or darker: shade keeps its hue, light goes a little to white."""
    light = np.asarray(light, float)[..., None]
    c = np.asarray(colour, float)
    return np.where(light < 1, c * np.maximum(light, 0) ** np.array([0.95, 1.05, 1.08]), c + (1 - c) * (1 - np.exp(-(light - 1) * 0.8)))


def cloth(colour, seed=1, folds=5, deep=0.16):
    """Wool or linen: soft folds along it and a fine weave."""
    def paint(u, v):
        n = noise(seed, u, v, 7, 3) * 0.5 + noise(seed + 1, u, v, 19, 9) * 0.3
        fold = np.sin(2 * np.pi * folds * u + 2.2 * noise(seed + 2, u, v, 4, 3))
        return lit(rgb(colour) if isinstance(colour, str) else colour, 1 + deep * (0.6 * fold + n) + 0.03 * noise(seed + 3, u, v, 90, 90))
    return paint


def steel(tone="9aa0a8", seed=1, edges=(), rows=0, rivets=0, ridge=None, wear=0.10):
    """Worn plate. `edges` are places along it with a rolled rim, `rows` plates one under the other, `ridge` a keel along it."""
    def paint(u, v):
        n = noise(seed, u, v, 6, 5) * 0.6 + noise(seed + 1, u, v, 23, 17) * 0.4
        light = 1 + wear * n + 0.05 * noise(seed + 2, u, v, 60, 12)
        if rows:
            t = v * rows % 1
            light = light + 0.28 * line(t, 0.86, 0.03, 0.09) - 0.5 * (line(t, 1, 0.03, 0.05) + line(t, 0, 0.02, 0.07))
        out = lit(rgb(tone), light)
        for e in edges:
            out = mix(out, lit(rgb(tone), 1.45), 0.8 * line(v, e, 0.008, 0.02))
            out = mix(out, lit(rgb(tone), 0.45), 0.7 * line(v, e + (0.045 if e < 0.5 else -0.045), 0.003, 0.018))
        if ridge is not None:
            out = mix(out, lit(rgb(tone), 1.5), 0.55 * line(u, ridge, 0.003, 0.012))
            out = mix(out, lit(rgb(tone), 0.6), 0.4 * line(u, ridge + 0.02, 0.002, 0.014))
        if rivets:
            for e in edges:
                q = np.hypot((u * rivets % 1 - 0.5) / rivets * 6, v - e - (0.075 if e < 0.5 else -0.075))
                out = mix(out, rgb("c79a52"), 1 - step(q, 0.02, 0.035))
        return out
    return paint


def leather(colour="6b4228", seed=1, stitch=False, buckle=None):
    def paint(u, v):
        out = lit(rgb(colour), 1 + 0.13 * noise(seed, u, v, 9, 4) + 0.08 * noise(seed + 1, u, v, 40, 11))
        edge = np.minimum(v, 1 - v)
        out = mix(out, lit(rgb(colour), 1.3), 0.5 * line(edge, 0.06, 0.02, 0.05))
        if stitch:
            out = mix(out, rgb("c2a070"), 0.6 * line(edge, 0.17, 0.02, 0.03) * (u * 40 % 1 > 0.4))
        if buckle is not None:
            q = np.maximum(np.abs(u - buckle) / 0.022, np.abs(v - 0.5) / 0.46)
            out = mix(out, rgb("d0a24e"), step(q, 0.5, 0.62) * (1 - step(q, 0.95, 1.05)))
        return out
    return paint


def wood(colour="8a5c34", seed=1, bands=()):
    """A shaft with its grain. `bands` are (from, to, colour) along it."""
    def paint(u, v):
        out = lit(rgb(colour), 1 + 0.14 * noise(seed, u, v, 5, 30) + 0.12 * noise(seed + 1, u, v, 14, 6))
        for a, b, c in bands:
            k = (v >= a) & (v <= b)
            out = np.where(k[..., None], lit(rgb(c), 1 + 0.12 * noise(seed + 4, u, v, 6, 40)), out)
        return out
    return paint


def skin(u, v):
    """A finger: a lighter knuckle, dark creases at its joints, a nail at its end."""
    out = lit(rgb("c98d68"), 1.02 + 0.06 * noise(3, u, v, 5, 8))
    for q in (0.0, 0.36, 0.68):
        out = mix(out, rgb("8a4f38"), 0.45 * line(v, q, 0.01, 0.045))
        out = mix(out, rgb("e0aa86"), 0.5 * line(v, q + 0.11, 0.02, 0.06))
    return out


# --- Shapes ---------------------------------------------------------------------------------


class Part:
    """A piece of a level: places, bones, triangles, and the patch its paint lies in."""

    def __init__(self, patch, p, n, uv, hang, tris, gloss, shape=None, owner=0):
        self.patch, self.p, self.n, self.uv, self.hang, self.tris, self.gloss, self.shape = patch, p, n, uv, hang, tris, gloss, shape
        self.open, self.owner = np.full(len(p), 0.9), owner


def round_(many):
    a = np.linspace(-np.pi, np.pi, many + 1)
    a[-1] = -np.pi
    return a


class Limb:
    """An arm or a leg: from its root over its middle joint (1) to its end (2), round a rounded bend. Angle 0 is the outside of the bend."""

    def __init__(self, fig, names, hint=None):
        self.names, self.fig = names, fig
        self.a, self.b, self.c = (fig.K[n] for n in names[1:])
        way = self.b - (self.a + self.c) / 2
        self.out = unit(way) if hint is None or np.linalg.norm(way) > 0.8 else unit(hint)
        self.h = unit(np.cross(self.c - self.a, self.out))

    def place(self, t):
        t = np.asarray(t, float)
        def straight(t):
            return np.where((t < 1)[..., None], self.a + (self.b - self.a) * t[..., None], self.b + (self.c - self.b) * (t - 1)[..., None])
        w = 0.24
        k = np.clip((t - 1 + w) / (2 * w), 0, 1)[..., None]
        bend = (1 - k) ** 2 * straight(np.full_like(t, 1 - w)) + 2 * k * (1 - k) * self.b + k**2 * straight(np.full_like(t, 1 + w))
        return np.where((np.abs(t - 1) < w)[..., None], bend, straight(t))

    def ring(self, t, r, many, turn=None):
        """Rings at `t`; `r` gives the reach for (t, angle), both as grids."""
        t = np.asarray(t, float)
        a = round_(many) if turn is None else turn
        mid, way = self.place(t), unit(self.place(t + 0.02) - self.place(t - 0.02))
        side = unit(np.cross(self.h, way))
        side *= np.sign(side @ self.out)[:, None]
        far = r(t[:, None], a[None]) * np.ones((len(t), len(a)))
        return mid[:, None] + far[..., None] * (np.cos(a)[None, :, None] * side[:, None] + np.sin(a)[None, :, None] * self.h), mid

    def shares(self, t, root=(-0.12, 0.3), elbow=0.17):
        """How much each bone carries at t."""
        t = np.asarray(t, float)
        low, first = step(t, 1 - elbow, 1 + elbow), step(t, *root)
        out = np.zeros((*t.shape, self.fig.bones))
        out[..., B[self.names[0]]] = 1 - first
        out[..., B[self.names[1]]] = first * (1 - low)
        out[..., B[self.names[2]]] = first * low
        return out


def table(rows):
    """A smooth profile through (t, reach) rows."""
    t, r = np.array(rows, float).T
    return lambda x: pchip(t, r[:, None], np.ravel(x))[:, 0].reshape(np.shape(x))


def pchip(t, v, x):
    """A curve through keyed values that never overshoots them, still at both ends."""
    t, v, x = np.asarray(t, float), np.asarray(v, float), np.asarray(x, float)
    h, d = np.diff(t)[:, None], np.diff(v, axis=0) / np.diff(t)[:, None]
    m = np.zeros_like(v)
    if len(t) > 2:
        w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
        same = d[:-1] * d[1:] > 0
        with np.errstate(divide="ignore", invalid="ignore"):
            m[1:-1] = np.where(same, (w1 + w2) / (w1 / d[:-1] + w2 / d[1:]), 0)
    i = np.clip(np.searchsorted(t, x, "right") - 1, 0, len(t) - 2)
    s = np.clip((x - t[i]) / (t[i + 1] - t[i]), 0, 1)[:, None]
    a, b = v[i], v[i + 1]
    return a + (b - a) * s * s * (3 - 2 * s) + h[i] * (m[i] * s * (1 - s) ** 2 - m[i + 1] * s * s * (1 - s))


class Figure:
    """One soldier: his joints as he stands, the parts of the level in hand, and the sheet."""

    def __init__(self, name, source, bones, rest, hold):
        def read(file):
            return subprocess.check_output(["git", "show", f"{source}:assets/tabletop/unit-{name}/{file}"], cwd=ROOT)

        self.name, self.bones, self.listed = name, bones, json.loads(read("manifest.json"))
        v = np.frombuffer(read("mesh.v"), CORNER)
        f, skins = np.frombuffer(read("mesh.i"), "<u2").astype(int), np.frombuffer(read("skin.v"), "u1").reshape(-1, 8)
        self.old = np.asarray(Image.open(io.BytesIO(read("paint.webp"))).convert("RGB")) / 255
        self.levels = []
        for row in self.listed["models"][name]["levels"]:
            (a, n), (b, k) = row["corners"], row["indices"]
            self.levels.append((v[a : a + n], skins[a : a + n], f[b : b + k].reshape(-1, 3)))
        rows = np.frombuffer(read("poses.f32"), "<f4").reshape(-1, self.listed["bones"], 3, 4).astype(float)
        clips = self.listed["clips"]
        self.J = joints(rows[: clips["fall"]["first"]])
        self.was = rows[clips["march"]["first"] :][: clips["march"]["count"]]
        self.toes()
        self.parts, self.done, self.patches, self.kept, self.short = [], [], {}, [], []
        self.rolled = None
        self.stand(rest, hold)

    def toes(self):
        """Which way each foot points, and how long it is, from the old shoes."""
        v, h, _ = self.levels[0]
        self.toe = {}
        for s in "lr":
            q = v["p"][(h[:, 0] == B[f"foot_{s}"]) & (h[:, 4] > 200)].astype(float)
            d = q[:, :2] - self.J[f"foot_{s}"][:2]
            far = d[np.linalg.norm(d, axis=1) > np.linalg.norm(d, axis=1).max() * 0.8].mean(0)
            self.toe[s] = np.r_[unit(far), 0]

    # Standing and moving.

    def stand(self, rest, hold):
        """Take the stance: move the old joints by the pose `rest`, and set the hands where they hold. `hold` maps a side to
        (place, axis towards the thumb, where the arm comes from as seen from the shoulder, half the thickness of what it holds)."""
        self.K, self.hold = dict(self.J), {}
        old = dict(self.J)
        m = self.trunk(rest)
        for b in TRUNK:
            self.K[b] = at(m[b], old[b])
        for s in "lr":
            self.K[f"thigh_{s}"] = at(m["pelvis"], old[f"thigh_{s}"])
            self.K[f"calf_{s}"] = self.knee(old, m["pelvis"], f"thigh_{s}", f"calf_{s}", f"foot_{s}", old[f"foot_{s}"], rest.get(f"knee_{s}", (0, 0, 0)))
            self.K[f"upperarm_{s}"] = at(m["spine_03"], old[f"upperarm_{s}"])
        self.lean = m
        for s, (q, d, aim, thick) in hold.items():
            q, d = np.asarray(q, float), unit(d)
            w = perp(self.K[f"upperarm_{s}"] + np.asarray(aim, float) - q, d)
            self.hold[s] = q, d, w, np.asarray(aim, float), thick
            self.K[f"hand_{s}"] = q + w * (thick + 1.55)
            self.K[f"lowerarm_{s}"] = self.knee(old, m["spine_03"], f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}", self.K[f"hand_{s}"], rest.get(f"elbow_{s}", (0, 0, 0)))
        self.lengths = {b: np.linalg.norm(self.K[b] - self.K[PARENT[b]]) for b in self.K if b in PARENT}

    def knee(self, old, root, a, b, c, goal, hint):
        """Where the middle joint of a limb lies that keeps its lengths."""
        start = at(root, old[a])
        upper, lower = np.linalg.norm(old[b] - old[a]), np.linalg.norm(old[c] - old[b])
        return bent(start, goal, upper, lower, at(root, old[b]) + np.asarray(hint, float), c)

    def trunk(self, key, J=None):
        J = J or self.J
        m, whole = {}, np.eye(3)
        waist, head = np.radians(key.get("waist", (0, 0, 0))), np.radians(key.get("head", (0, 0, 0)))
        turns = {"pelvis": np.radians(key.get("hips", (0, 0, 0)))} | {f"spine_0{i}": waist / 3 for i in (1, 2, 3)}
        turns |= {"neck_01": head * 0.4, "Head": head * 0.6}
        for b in TRUNK:
            whole = turned(np.asarray(turns[b], float)) @ whole
            m[b] = about(whole, J[b], J[b] + np.asarray(key.get("shift", (0, 0, 0)), float) if b == "pelvis" else at(m[PARENT[b]], J[b]))
        return m

    def grip(self, s, q, d, chest, aim=(0, 0, 0)):
        """Where a hand goes that holds a shaft at q along d: its wrist turns towards its own arm, moved by `aim`."""
        q0, d0, w0, own, _ = self.hold[s]
        d = unit(d)
        w = perp(at(chest, self.K[f"upperarm_{s}"]) + chest[:, :3] @ (own + np.asarray(aim, float)) - q, d)
        turn = np.stack([d, w, np.cross(d, w)], 1) @ np.stack([d0, w0, np.cross(d0, w0)], 1).T
        return about(turn, q0, q)

    def pose(self, key, hands, things, name=""):
        """One row. `hands` gives for each side a function of the trunk's bones and of `things`, the other bones' matrices."""
        m = self.trunk(key, self.K)
        for s in "lr":
            foot, toe = self.K[f"foot_{s}"], self.toe[s]
            ball = np.r_[foot[:2] + toe[:2] * 2.6, STONE]
            lift = about(turned(np.radians(-float(np.ravel(key.get(f"heel_{s}", 0))[0])) * np.cross(toe, Z)), ball, ball)
            turn = turned(np.radians(np.asarray(key.get(f"tilt_{s}", (0, 0, 0)), float)))
            m[f"foot_{s}"] = after(about(turn, foot, foot + np.asarray(key.get(f"foot_{s}", (0, 0, 0)), float)), lift)
        return self.row(m, key, hands, things, name)

    def row(self, m, key, hands, things, name=""):
        """The limbs for a trunk and feet, and all of it as a row of matrices. With `ahead` in the key, his knees bend the way his toes
        point as seen from his hips, however far he leans or lifts a foot. Without it a knee can bend backwards there."""
        for s in "lr":
            knee = np.asarray(key.get(f"knee_{s}", (0, 0, 0)), float) + m["pelvis"][:, :3] @ self.toe[s] * float(np.ravel(key.get("ahead", 0))[0])
            self.limb(m, "pelvis", f"thigh_{s}", f"calf_{s}", f"foot_{s}", knee, name)
        things = {b: (f(m) if callable(f) else f) for b, f in things.items()}
        for s in "lr":
            m[f"hand_{s}"] = hands[s](m, things)
            self.limb(m, "spine_03", f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}", key.get(f"elbow_{s}", (0, 0, 0)), name)
        row = np.tile(np.eye(3, 4), (self.bones, 1, 1))
        for b, new in [*((B[b], new) for b, new in m.items()), *things.items()]:
            row[b] = new
        return row

    def march(self, make):
        """The old pack's walk on these joints: trunk and feet as they went, arms and what they hold by `make(trunk and feet)`."""
        rows = []
        for old in self.was:
            m = {}
            for b in TRUNK:
                place = at(old[B[b]], self.J[b]) + self.K[b] - self.J[b] if b == "pelvis" else at(m[PARENT[b]], self.K[b])
                m[b] = about(old[B[b], :, :3], self.K[b], place)
            m |= {f"foot_{s}": old[B[f"foot_{s}"]] for s in "lr"}
            rows.append(make(m))
        return np.array(rows)

    def free(self, s, m, to, turn=(0, 0, 0)):
        """A hand held in the air, or on his own body: its hold at a place of the standing figure, carried by the chest."""
        q = self.hold[s][0]
        return after(m["spine_03"], about(turned(np.radians(np.asarray(turn, float))), q, np.asarray(to, float)))

    def limb(self, m, root, a, b, c, hint, name):
        K, r = self.K, m[root][:, :3]
        start, goal = at(m[root], K[a]), at(m[c], K[c])
        reach = self.lengths[b] + self.lengths[c]
        over = np.linalg.norm(goal - start) - 0.999 * reach
        if over > 0:
            self.short.append((c, name, round(over, 2)))
            goal = goal + unit(start - goal) * over
        mid = bent(start, goal, self.lengths[b], self.lengths[c], at(m[root], K[b]) + np.asarray(hint, float), c)
        one = onto(unit(r @ (K[b] - K[a])), unit(mid - start)) @ r
        two = onto(unit(one @ (K[c] - K[b])), unit(goal - mid)) @ one
        # The forearm takes half of what the hand is rolled about it.
        way = unit(goal - mid)
        roll = angle(m[c][:, :3] @ two.T) @ way
        if a.startswith("upperarm"):
            if self.rolled is not None:  # Past half a turn it goes on, and doesn't start again from the other side.
                roll += 2 * np.pi * np.round((self.rolled.get(a, roll) - roll) / (2 * np.pi))
                self.rolled[a] = roll
            two = turned(way * np.clip(roll, -1.6, 1.6) * 0.5) @ two
        m[a], m[b] = about(one, K[a], start), about(two, K[b], mid)

    def clip(self, count, keys, make, steady=False):
        """Rows between keyed poses. `keys` maps a channel to {share: value}; `make` turns the values at one share into a row.
        `steady`: a forearm goes on from its roll in the row before. A strike does without, as roll.py mends the arms there."""
        self.rolled = {} if steady else None
        t = np.linspace(0, 1, count)
        tracks = {n: pchip(list(k), np.array([np.atleast_1d(np.asarray(v, float)) for v in k.values()]), t) for n, k in keys.items()}
        return np.array([make(float(x), {n: v[i] for n, v in tracks.items()}) for i, x in enumerate(t)])

    # Laying parts.

    def shares_at(self, limb, t):
        """The shares of one place on a limb, for a plate that goes stiffly with it."""
        return limb.shares(np.array([t]))[0]

    def grid(self, patch, P, hang, paint=None, size=None, inside=None, gloss=0, us=None, vs=None, double=False, owner=0):
        """A skin over rows and columns of places. `hang` is a bone, or shares of the bones for each place."""
        P = np.asarray(P, float)
        r, c = P.shape[:2]
        us, vs = np.linspace(0, 1, c) if us is None else np.asarray(us, float), np.linspace(0, 1, r) if vs is None else np.asarray(vs, float)
        if patch not in self.patches:
            if size is None:
                size = np.linalg.norm(np.diff(P, axis=1), axis=2).sum(1).max(), np.linalg.norm(np.diff(P, axis=0), axis=2).sum(0).max()
            self.patches[patch] = dict(size=size, paint=paint, shade=None)
        p, uv = P.reshape(-1, 3), np.stack(np.meshgrid(us, vs), -1).reshape(-1, 2)
        if np.isscalar(hang):
            shares = np.zeros((len(p), self.bones))
            shares[:, hang] = 1
        else:
            shares = np.broadcast_to(hang, (r, c, self.bones)).reshape(-1, self.bones)
        j = np.arange(r * c).reshape(r, c)
        a, b, d, e = j[:-1, :-1].ravel(), j[:-1, 1:].ravel(), j[1:, :-1].ravel(), j[1:, 1:].ravel()
        f = np.concatenate([np.stack([a, b, d], 1), np.stack([b, e, d], 1)])
        n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
        keep = np.linalg.norm(n, axis=1) > 1e-7
        f, n = f[keep], n[keep]
        g = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
        total = np.zeros((g.max() + 1, 3))
        for k in range(3):
            np.add.at(total, g[f[:, k]], n)
        n = unit(total[g])
        away = p - (p.mean(0) if inside is None else np.broadcast_to(np.asarray(inside, float), P.shape).reshape(-1, 3))
        if (n * away).sum() < 0:
            n = -n
        else:
            f = f[:, ::-1]  # In these axes a triangle's cross product points inward.
        part = Part(patch, p, n, uv, shares, f, gloss, (r, c, us, vs), owner)
        self.parts.append(part)
        if double:
            self.parts.append(Part(patch, p - n * 0.05, -n, uv, shares, f[:, ::-1], gloss, None, owner))
        return part

    def tube(self, patch, limb, ts, r, many, paint=None, hang=None, gloss=0, size=None, vs=None, double=False):
        """A sleeve, a hose or a plate round a limb."""
        ts = np.asarray(ts, float)
        P, mid = limb.ring(ts, r, many)
        shares = limb.shares(ts)[:, None].repeat(P.shape[1], 1) if hang is None else hang
        return self.grid(patch, P, shares, paint, size, mid[:, None], gloss, vs=(ts - ts[0]) / (ts[-1] - ts[0]) if vs is None else vs, double=double)

    def rod(self, patch, points, radii, many, hang, paint=None, gloss=0, up=None, size=None, vs=None):
        """A bar along a line of places. Each radius is one number, or two for a flat bar: across, and along `up`."""
        p = np.asarray(points, float)
        r = np.asarray(radii, float)
        r = r if r.ndim == 2 else np.stack([r, r], 1)
        way = unit(np.gradient(p, axis=0))
        up = perp(np.asarray(up, float), way[0]) if up is not None else perp(Z if abs(way[0][2]) < 0.9 else Y, way[0])
        a, rows = round_(many) + (np.pi / 4 if many == 4 else 0), []
        for i, w in enumerate(way):
            up = perp(up, w)
            side = np.cross(w, up)
            rows.append(p[i] + r[i, :1] * np.cos(a)[:, None] * side + r[i, 1:] * np.sin(a)[:, None] * up)
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
        return self.grid(patch, np.array(rows), hang, paint, size, p[:, None], gloss, vs=far / far[-1] if vs is None else vs)

    def shell(self, patch, rows, many, paint, hang=None, gloss=0, power=2.25, shape=None, vs=None, size=None, half=None, lift=None, drop=4.2, slit=False, double=False):
        """A trunk round the spine from rows of (height, half width, ahead, behind). Column 0 is his back, the middle his front.
        It goes wholly with his thighs from `drop` below his hips. With `slit` it begins and ends at his front, and each edge there goes with its own leg."""
        rows = np.asarray(rows, float)
        a = np.linspace(0, 2 * np.pi, many + 1) if slit else round_(many) if half is None else np.linspace(-half, half, many + 1)
        c, s = np.cos(a), np.sin(a)
        bulge = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power)
        mid, side, ahead = self.spine(rows[:, 0])
        P = np.empty((len(rows), many + 1, 3))
        for i, (z, wide, front, back) in enumerate(rows):
            far = np.where(c > 0, front, back)
            q = mid[i] + (wide * s * bulge)[:, None] * side[i] + (far * c * bulge)[:, None] * ahead[i]
            q[:, 2] = z
            P[i] = q
        if shape is not None:
            P = shape(P, a, rows[:, 0], mid)
        if lift is not None:
            P = lift(P)
        shares = self.upright(P, drop=drop) if hang is None else hang
        if slit:
            own, both = step(c, 0, 0.8), shares[..., B["thigh_l"]] + shares[..., B["thigh_r"]]
            left = shares[..., B["thigh_l"]] * (1 - own) + both * own * (a < np.pi)
            shares[..., B["thigh_l"]], shares[..., B["thigh_r"]] = left, both - left
        return self.grid(patch, P, shares, paint, size, mid[:, None], gloss, vs=vs, double=double)

    def spine(self, z):
        """The middle of the trunk at a height, and which way is left and ahead there."""
        K, z = self.K, np.asarray(z, float)
        names = TRUNK[:6]
        up = [K[b][2] for b in names]
        mid = np.stack([np.interp(z, up, [K[b][k] for b in names]) for k in (0, 1)] + [z], -1)
        hips, chest = unit((K["thigh_l"] - K["thigh_r"]) * [1, 1, 0]), unit((K["upperarm_l"] - K["upperarm_r"]) * [1, 1, 0])
        t = step(z, up[0], K["spine_03"][2] + 1)[:, None]
        side = unit(hips * (1 - t) + chest * t)
        return mid, side, np.stack([-side[:, 1], side[:, 0], 0 * z], -1)

    def upright(self, P, legs=0.95, drop=4.2):
        """Shares of the trunk by height; below the hips each side goes with its own leg."""
        K, z = self.K, P[..., 2]
        out = np.zeros((*z.shape, self.bones))
        above = np.ones_like(z)
        for b, a in (("spine_03", "spine_02"), ("spine_02", "spine_01"), ("spine_01", "pelvis")):
            k = step(z, K[b][2] - 1.0, K[b][2] + 1.0)
            out[..., B[b]] = above * k
            above = above * (1 - k)
        hip = K["pelvis"][2]
        d = legs * step(hip - z, -0.5, drop)
        left = step((P - (K["thigh_l"] + K["thigh_r"]) / 2) @ unit(K["thigh_l"] - K["thigh_r"]), -2.2, 2.2)
        out[..., B["pelvis"]] = above * (1 - d)
        out[..., B["thigh_l"]], out[..., B["thigh_r"]] = above * d * left, above * d * (1 - left)
        return out

    def clear(self, P, mid, legs, room=0.35):
        """Push a skirt out over the thighs under it, no farther at the bottom than it needs."""
        q = np.concatenate([l.ring(np.linspace(0.05, 1.15, 23), r, 16)[0].reshape(-1, 3) for l, r in legs])
        out = P.copy()
        for i in range(len(P)):
            near = q[np.abs(q[:, 2] - P[i, 0, 2]) < 1.0]
            d, e = P[i, :, :2] - mid[i, :2], near[:, :2] - mid[i, :2]
            a, far = np.arctan2(d[:, 1], d[:, 0]), np.linalg.norm(d, axis=1)
            b, reach = np.arctan2(e[:, 1], e[:, 0]), np.linalg.norm(e, axis=1)
            want = far.copy()
            for k in range(len(a)):
                off = np.abs(np.angle(np.exp(1j * (b - a[k]))))
                want[k] = max(far[k], ((reach + room) * np.cos(np.minimum(off, 1.2)))[off < 0.7].max(initial=0))
            out[i, :, :2] = mid[i, :2] + d * (want / far)[:, None]
        return out

    def fist(self, s, level, paint, back, gloss=0, bone=None):
        """A hand closed round what it holds: the back of the hand, four fingers and the thumb over them."""
        q, d, w, _, thick = self.hold[s]
        n = np.cross(d, w) * (1 if s == "l" else -1)
        bone = B[f"hand_{s}"] if bone is None else bone
        r = thick + 0.27

        def spot(turn, far, along):  # Round the shaft from the wrist over the back of the hand.
            t = np.radians(turn)
            return q + np.multiply.outer(np.cos(t) * far, w) + np.multiply.outer(np.sin(t) * far, n) + np.multiply.outer(along, d)

        many = (4, 1, 1)[level]
        turns = np.array([(118, 150, 185, 222, 262, 300, 330), (118, 160, 215, 270, 325), (118, 215, 320)][level], float)
        for i in range(many):
            along = (i - (many - 1) / 2) * -0.6 + 0.05
            far = r + 0.1 * np.cos(np.radians(turns - 160)) * (turns < 230)
            across = 0.31 - 0.03 * (i == 3) if many == 4 else 1.22
            P, mids = [], spot(turns, far, np.full(len(turns), along))
            ring = round_((6, 6, 4)[level]) + (np.pi / 4 if level == 2 else 0)
            for k, t in enumerate(turns):
                out = unit(np.cos(np.radians(t)) * w + np.sin(np.radians(t)) * n)
                end = 0.72 if k == len(turns) - 1 else 1
                P.append(mids[k] + (np.cos(ring)[:, None] * out * 0.3 + np.sin(ring)[:, None] * d * across) * end)
            P.append(np.repeat(mids[-1:], len(ring), 0))
            self.grid(f"finger_{s}", np.array(P), bone, paint, (1.9, 4.6), mids[[*range(len(turns)), -1]][:, None], gloss)
        # The back of the hand, from the wrist to the knuckles.
        turns = np.array([(8, 40, 85, 122), (8, 60, 122), (8, 122)][level], float)
        far = np.array([(thick + 1.9, thick + 1.05, thick + 0.55, thick + 0.36), (thick + 1.9, thick + 0.8, thick + 0.36), (thick + 1.9, thick + 0.4)][level])
        wide = np.array([(0.78, 1.0, 1.2, 1.24), (0.78, 1.1, 1.24), (0.78, 1.24)][level])
        deep = np.array([(0.62, 0.55, 0.42, 0.34), (0.62, 0.5, 0.34), (0.62, 0.34)][level])
        mids = spot(turns, far, np.full(len(turns), 0.03))
        ring, P = round_((8, 6, 4)[level]), []
        way = unit(np.gradient(mids, axis=0))
        for k in range(len(turns)):
            out = np.cross(d, way[k])
            P.append(mids[k] + np.cos(ring)[:, None] * out * deep[k] + np.sin(ring)[:, None] * d * wide[k])
        P.append(np.repeat(mids[-1:], len(ring), 0))
        self.grid(f"back_{s}", np.array(P), bone, back, (3.4, 3.4), mids[[*range(len(turns)), -1]][:, None], gloss)
        if level < 2:
            turns = np.array([(10, -35, -80, -120, -150), (10, -70, -145)][level], float)
            far = np.array([(thick + 1.15, thick + 0.75, thick + 0.45, thick + 0.55, thick + 0.6), (thick + 1.15, thick + 0.5, thick + 0.6)][level])
            mids = spot(turns, far, np.linspace(0.75, 1.15, len(turns)))
            self.rod(f"thumb_{s}", np.r_[mids, mids[-1:] + unit(mids[-1:] - mids[-2:-1]) * 0.18], np.r_[np.linspace(0.42, 0.31, len(turns)), 0.08], (6, 5)[level], bone, paint, gloss, size=(1.9, 3.2))

    def shoe(self, s, level, paint, wide=1.35, toe=(1.0, 0.62), long=None, top=2.9, gloss=0):
        """A shoe from heel to toe. `toe` is how wide its tip is as a share of `wide`, and how high it is."""
        t, foot = self.toe[s], self.K[f"foot_{s}"]
        side = np.array([t[1], -t[0], 0])
        f = np.array([(-1.75, -1.65, -1.1, 0.2, 1.4, 2.6, 3.7, 4.55, 4.75), (-1.7, -1.0, 0.5, 2.2, 4.0, 4.7), (-1.7, 0.4, 4.6)][level])
        high = table([(-1.75, 1.7), (-1.1, top), (0.3, top), (1.5, 2.15), (2.7, 1.45), (4.0, toe[1] + 0.3), (4.75, toe[1])])(f)
        half = table([(-1.75, 0.62), (-1.1, 0.98), (0.3, 1.0), (1.5, 1.12), (2.9, wide), (4.1, wide * toe[0]), (4.75, wide * toe[0] * 0.8)])(f)
        n = (9, 7, 4)[level]
        a = np.linspace(-0.08 * np.pi, 1.08 * np.pi, n)
        P = []
        for x, h, w in zip(f, high, half):
            arch = np.stack([w * np.cos(a) * (1 + 0.1 * np.sin(a) ** 2), np.maximum(np.sin(a), 0) ** 0.85 * h], 1)
            P.append(foot * [1, 1, 0] + Z * (STONE + 0.03) + t * x * (long or 1) + arch[:, :1] * side + arch[:, 1:] * Z)
        P = [np.repeat(P[0].mean(0)[None], n, 0) * [1, 1, 0] + Z * (STONE + 0.6), *P, np.repeat(P[-1].mean(0)[None], n, 0) * [1, 1, 0] + Z * (STONE + 0.2)]
        mid = np.array(P).mean(1) * [1, 1, 0] + Z * (STONE + 0.4)
        self.grid(f"shoe_{s}", np.array(P), B[f"foot_{s}"], paint, (6.5, 8.5), mid[:, None], gloss)

    def lathe(self, patch, frame, profile, many, hang, paint, gloss=0, shape=None, size=None, vs=None):
        """A turned shape on a frame (place, side, ahead, up) from rows of (reach, height)."""
        o, side, ahead, up = frame
        a, rows = round_(many), []
        for i, (r, z) in enumerate(profile):
            x, y, h = r * np.sin(a), r * np.cos(a), np.full(many + 1, float(z))
            if shape is not None:
                x, y, h = shape(i / (len(profile) - 1), a, x, y, h)
            rows.append(o + np.multiply.outer(x, side) + np.multiply.outer(y, ahead) + np.multiply.outer(h, up))
        return self.grid(patch, np.array(rows), hang, paint, size, None if vs is None else None, gloss, vs=vs)

    def keep(self, level, wanted, change=None, move=None, hang=None, anew=None):
        """Keep some of the old pack's joined pieces with their own paint: those for whose box and bone `wanted` says yes.
        `anew` is (patch, unwrap, paint, size): one smooth skin with new paint, where `unwrap` gives the place on it for each old place.
        What lies wholly on the paint's own edge is left out."""
        v, h, f = self.levels[level]
        p = v["p"].astype(float)
        g = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
        piece = joined(g[f], g.max() + 1)[g]
        used = np.zeros(len(p), bool)
        for k in np.unique(piece[f[:, 0]]):
            q = piece == k
            held = np.bincount(h[q, :4].ravel(), h[q, 4:].ravel(), 32).argmax()
            used[q] = wanted(p[q].min(0), p[q].max(0), held)
        t = f[used[f[:, 0]]]
        if not len(t):
            return
        who, t = np.unique(t, return_inverse=True)
        t = t.reshape(-1, 3)
        shares = np.zeros((len(who), self.bones))
        for k in range(4):
            np.add.at(shares, (np.arange(len(who)), h[who, k]), h[who, 4 + k] / 255)
        if hang is not None:
            shares[:] = 0
            shares[:, hang] = 1
        q, n = p[who], unit(v["n"][who] / 127)
        if anew is not None:
            patch, unwrap, paint, size = anew
            q, first, g = np.unique(q.round(4), axis=0, return_index=True, return_inverse=True)
            smooth = np.zeros((len(q), 3))
            np.add.at(smooth, g.ravel(), n)
            n, shares, t, uv = unit(smooth), shares[first], g.ravel()[t], unwrap(q)
            t = t[~((uv[t, 0] <= 0) | (uv[t, 0] >= 1)).all(1)]
            t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
            self.patches.setdefault(patch, dict(size=size, paint=paint, shade=None))
        if move is not None:
            q, n = q @ move[:, :3].T + move[:, 3], n @ move[:, :3].T
        if anew is not None:
            shares[:] = 0
            shares[:, hang] = 1
            who, t = np.unique(t, return_inverse=True)
            self.parts.append(Part(patch, q[who], n[who], uv[who], shares[who], t.reshape(-1, 3), 0))
            return
        part = Part(None, q, n, v["uv"][who] / 65535, shares, t, v["extra"][who, 1], owner=v["extra"][who, 0])
        part.open = v["open"][who] / 127
        part.stone = hang is None and shares[:, 0].min() > 0.99
        self.parts.append(part)
        self.kept.append((part, change))

    def end_level(self):
        self.done.append(self.parts)
        self.parts = []

    # Finishing.

    def shade(self, parts, held):
        """How open each corner lies: from 40 sides, whether another part stands before it. What he holds casts no lasting shade."""
        solid = [q for q in parts if not getattr(q, "stone", False) and q.hang[:, held].sum() < 1e-6]
        cloud = []
        for q in solid:
            a, b, c = (q.p[q.tris[:, k]] for k in range(3))
            many = np.clip(np.ceil(np.maximum(np.linalg.norm(b - a, axis=1), np.linalg.norm(c - a, axis=1)) / 0.16), 1, 24).astype(int)
            for m in np.unique(many):
                i, j = np.mgrid[0 : m + 1, 0 : m + 1]
                u, w = i[i + j <= m] / m, j[i + j <= m] / m
                k = many == m
                cloud.append((a[k][:, None] + (b - a)[k][:, None] * u[None, :, None] + (c - a)[k][:, None] * w[None, :, None]).reshape(-1, 3))
        cloud = np.concatenate(cloud)
        g, many = np.pi * (3 - np.sqrt(5)), 40
        z = np.linspace(0.97, -0.25, many)
        ways = np.stack([np.sqrt(1 - z**2) * np.cos(g * np.arange(many)), np.sqrt(1 - z**2) * np.sin(g * np.arange(many)), z], 1)
        p, n = np.concatenate([q.p for q in parts]), np.concatenate([q.n for q in parts])
        got, full = np.zeros(len(p)), np.zeros(len(p))
        cell = 0.2
        for w in ways:
            side = unit(np.cross(w, Y if abs(w[1]) < 0.9 else X))
            up = np.cross(w, side)
            low = np.array([(cloud @ side).min(), (cloud @ up).min()]) - 1
            wide, high = (np.ceil((np.array([(cloud @ side).max(), (cloud @ up).max()]) + 1 - low) / cell)).astype(int) + 1
            depth = np.full(wide * high, -1e9)
            at_ = ((cloud @ side - low[0]) / cell).astype(int) + wide * ((cloud @ up - low[1]) / cell).astype(int)
            np.maximum.at(depth, at_, cloud @ w)
            q = p + n * 0.3
            x, y = (q @ side - low[0]) / cell, (q @ up - low[1]) / cell
            ok = (x >= 0) & (y >= 0) & (x < wide) & (y < high)
            free = np.ones(len(p))
            free[ok] = depth[x[ok].astype(int) + wide * y[ok].astype(int)] < q[ok] @ w + 0.35
            k = np.maximum(n @ w, 0) + 0.02
            got, full = got + k * free, full + k
        open_, first = got / full, 0
        for q in parts:
            if not getattr(q, "stone", False):
                # An arm is elsewhere in most rows, so little of the shade it stands in stays on it.
                arms = q.hang[:, [B[f"{b}_{s}"] for b in ("upperarm", "lowerarm", "hand") for s in "lr"]].sum(1)
                own = open_[first : first + len(q.p)]
                if q.shape:  # Evened out, for a corner just inside another part would leave a blot.
                    r, c = q.shape[:2]
                    g = np.pad(own.reshape(r, c), 1, "edge")
                    g[1:-1, 0], g[1:-1, -1] = g[1:-1, -3], g[1:-1, 2]
                    own = (2 * g[1:-1, 1:-1] + g[:-2, 1:-1] + g[2:, 1:-1] + g[1:-1, :-2] + g[1:-1, 2:]).ravel() / 6
                q.open = own ** (1 - 0.8 * arms)
                if q.hang[:, held].sum() > 1e-6:
                    q.open = np.maximum(q.open, 0.85)
            first += len(q.p)

    def sheet(self, scale):
        """Lay out all patches and scraps on the sheet, and paint them. Gives where each patch lies."""
        wide, high = SHEET
        boxes, old = [], np.array(self.old.shape[1::-1])
        for name, q in self.patches.items():
            boxes.append((name, max(int(q["size"][0] * scale), 12) + 8, max(int(q["size"][1] * scale), 12) + 8))
        scraps = []
        for part, change in self.kept:
            g = joined(part.tris, len(part.p))
            for k in np.unique(g):
                q = part.uv[g == k] * old
                lo, hi = np.floor(q.min(0)).astype(int) - 3, np.ceil(q.max(0)).astype(int) + 3
                scraps.append((part, g == k, lo, hi, change))
        # Scraps that lie over one another on the old sheet stay together.
        lots = []
        for i, (_, _, lo, hi, change) in sorted(enumerate(scraps), key=lambda s: -np.prod(s[1][3] - s[1][2])):
            for lot in lots:
                if (np.maximum(lo, lot[0]) < np.minimum(hi, lot[1])).all() and (np.minimum(lo, lot[0]) >= lot[0] - 6).all() and (np.maximum(hi, lot[1]) <= lot[1] + 6).all():
                    lot[0], lot[1] = np.minimum(lo, lot[0]), np.maximum(hi, lot[1])
                    lot[2].append(i)
                    break
            else:
                lots.append([lo, hi, [i], change])
        boxes += [(k, *(lot[1] - lot[0])) for k, lot in enumerate(lots)]
        place, sky = {}, np.zeros(wide, int)
        for name, w, h in sorted(boxes, key=lambda b: (-b[2], -b[1], str(b[0]))):
            tops = np.array([sky[x : x + w].max() for x in range(0, wide - w + 1, 2)])
            x = int(tops.argmin()) * 2
            y = int(tops.min())
            if y + h > high:
                raise ValueError(f"{self.name}: no room for {name} ({w} x {h}); lower the scale from {scale}")
            sky[x : x + w] = y + h
            place[name] = x, y, w, h
        self.full = sky.mean() / high
        out = np.full((high, wide, 3), 0.36)
        for k, (lo, hi, who, change) in enumerate(lots):
            x, y, w, h = place[k]
            ys, xs = np.clip(np.arange(lo[1], hi[1]), 0, old[1] - 1), np.clip(np.arange(lo[0], hi[0]), 0, old[0] - 1)
            piece = self.old[np.ix_(ys, xs)]
            out[y : y + h, x : x + w] = piece if change is None else change(piece)
            for i in who:
                part, mine = scraps[i][:2]
                part.new = getattr(part, "new", np.zeros_like(part.uv))
                part.new[mine] = (part.uv[mine] * old - lo + [x, y]) / SHEET
        for name, q in self.patches.items():
            x, y, w, h = place[name]
            u, v = np.meshgrid(np.clip((np.arange(w) - 3.5) / (w - 8), 0, 1), np.clip((np.arange(h) - 3.5) / (h - 8), 0, 1))
            colour = q["paint"](u, v)
            if q["shade"] is not None:
                us, vs, both = q["shade"]
                i = np.clip(np.searchsorted(vs, v[:, 0], "right") - 1, 0, len(vs) - 2)
                t = np.clip((v[:, 0] - vs[i]) / np.maximum(vs[i + 1] - vs[i], 1e-6), 0, 1)[:, None]
                shade, shine = (g[i] * (1 - t) + g[i + 1] * t for g in (np.array([np.interp(u[0], us, r) for r in rows]) for rows in both))
                colour = lit(colour, shine) * (0.42 + 0.58 * step(shade, 0.05, 0.8))[..., None] ** np.array([0.92, 1.0, 1.03])
            out[y : y + h, x : x + w] = colour
        return np.clip(out, 0, 1), place

    def save(self, rows, clips, held, scale, quality=92):
        if self.short:
            for c in sorted({q[0] for q in self.short}):
                print(f"{self.name}: {c} is out of reach at", *(f"{name} by {over}," for q, name, over in self.short if q == c))
            if "--draft" not in sys.argv:
                raise SystemExit(1)
        for level, parts in enumerate(self.done):
            self.shade(parts, held)
            if level == 0:
                for q in parts:
                    if q.patch and q.shape and self.patches[q.patch]["shade"] is None:
                        r, c, us, vs = q.shape
                        shine = mirror(q.n) if q.gloss >= 100 else np.ones(len(q.p))
                        self.patches[q.patch]["shade"] = us, np.maximum.accumulate(vs), np.stack([q.open, shine]).reshape(2, r, c)
        sheet, place = self.sheet(scale)
        v, skins, index, levels = [], [], [], []
        for parts in self.done:
            nv, ns, nt, first = [], [], [], 0
            for q in parts:
                c = np.zeros(len(q.p), CORNER)
                c["p"], c["n"], c["open"] = q.p, np.rint(unit(q.n) * 127), np.rint(np.clip(q.open, 0, 1) * 127)
                if q.patch:
                    x, y, w, h = place[q.patch]
                    uv = (np.array([x + 4, y + 4]) + q.uv * [w - 8, h - 8]) / SHEET
                else:
                    uv = q.new
                c["uv"], c["extra"][:, 1], c["extra"][:, 0] = np.rint(uv * 65535), q.gloss, q.owner
                best = np.argsort(-q.hang.round(6), 1, kind="stable")[:, :4]
                s = np.take_along_axis(q.hang, best, 1)
                s = np.floor(255 * s / s.sum(1, keepdims=True) + 1e-6)
                s[:, 0] += 255 - s.sum(1)
                used, t = np.unique(q.tris, return_inverse=True)
                nv.append(c[used])
                ns.append(np.c_[np.where(s > 0, best, 0), s].astype("u1")[used])
                nt.append(t.reshape(-1, 3) + first)
                first += len(used)
            nt = np.concatenate(nt)
            levels.append({"corners": [sum(map(len, v)), first], "indices": [3 * sum(map(len, index)), nt.size]})
            v += [np.concatenate(nv)]
            skins += [np.concatenate(ns)]
            index += [nt]
        body = v[0]["p"]
        listed = {k: self.listed[k] for k in ("base", "format")}
        listed |= {"bones": self.bones, "clips": clips, "poses": len(rows), "paint": {"quality": quality, "size": list(SHEET)}}
        listed["models"] = {self.name: {"high": round(float(body[:, 2].max()), 3), "radius": round(float(np.hypot(*body[:, :2].T).max()), 3), "levels": levels}}
        paint = io.BytesIO()
        Image.fromarray(np.rint(sheet * 255).astype("u1")).save(paint, "WEBP", quality=quality, method=6)
        files = {"mesh.v": np.concatenate(v).tobytes(), "mesh.i": np.concatenate(index).ravel().astype("<u2").tobytes(),
                 "skin.v": np.concatenate(skins).tobytes(), "poses.f32": rows.astype("<f4").tobytes(), "paint.webp": paint.getvalue()}  # fmt: skip
        listed["sha256"] = {k: hashlib.sha256(files[k]).hexdigest() for k in sorted(files)}
        folder = ROOT / f"assets/tabletop/unit-{self.name}"
        for file, data in files.items():
            (folder / file).write_bytes(data)
        (folder / "manifest.json").write_text(json.dumps(listed, sort_keys=True) + "\n")
        print(self.name, "triangles", [l["indices"][1] // 3 for l in levels], "corners", [l["corners"][1] for l in levels],
              "bytes", sum(map(len, files.values())), f"sheet {self.full:.0%} full")  # fmt: skip


def mirror(n):
    """What polished plate shows of the sky and the ground, by the way it faces: light above, a dark band at the horizon, a glint."""
    up, glint = n[:, 2], n @ unit(np.array([-0.35, 0.6, 0.72]))
    return 0.80 + 0.34 * step(up, 0.05, 0.85) - 0.34 * line(up, -0.08, 0.05, 0.34) + 0.5 * step(glint, 0.8, 0.99) + 0.06 * step(-up, 0.4, 1)


def bent(start, goal, upper, lower, hint, name):
    """The middle joint of a limb of two bones, on the side of `hint`."""
    far = np.linalg.norm(goal - start)
    if far > upper + lower:
        raise ValueError(f"{name} is {far - upper - lower:.2f} out of reach")
    along = (goal - start) / far
    x = (upper**2 - lower**2 + far**2) / (2 * far)
    return start + along * x + perp(hint - start, along) * np.sqrt(max(upper**2 - x**2, 0))


def joined(tris, many):
    """A number for each corner: the lowest corner that its triangles join it to."""
    label = np.arange(many)
    while True:
        low = label.copy()
        np.minimum.at(low, tris, label[tris].min(1, keepdims=True).repeat(3, 1))
        low = low[low]
        if (low == label).all():
            return label
        label = low
