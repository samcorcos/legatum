"""Rebuild the Pikeman, Reisläufer, Tagmatic Soldier and Crossbowman from the packs first shipped.

    python3 tools/art/tabletop/units/pikes.py [UNIT ...]
    python3 tools/art/tabletop/roll.py UNIT ... && python3 tools/art/tabletop/idle.py UNIT ...

Run it from the repository root with NumPy and Pillow. It reads the old packs from Git, so a second run gives the same bytes.
It keeps every triangle and its place on the sheet. It moves corners (`shape`), lifts the head and back while hands and feet stay
where they are (`stand`, `follow`), and paints each texel anew from the place on the figure that it covers (`paint`).
Units are map units: x east, y south, z up; the figure faces about +y, his left is +x.
"""

import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from idle import BONES, PARENT, TRUNK, about, at, joints, onto, turned  # noqa: E402

SOURCE = "7450f6e19"
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 3), ("open", "i1"), ("uv", "<u2", 2), ("extra", "u1", 4)])
WEAPON = 19
B = {b: i for i, b in enumerate(BONES)}
LIMBS = [(f"{a}_{s}", f"{b}_{s}", f"{c}_{s}", root) for s in "lr"
         for a, b, c, root in (("thigh", "calf", "foot", "pelvis"), ("upperarm", "lowerarm", "hand", "spine_03"))]  # fmt: skip


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return np.asarray(a) + (np.asarray(b) - np.asarray(a)) * np.asarray(t)[..., None]


def rgb(code):
    return np.array([int(code[i : i + 2], 16) for i in (0, 2, 4)]) / 255


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Pack:
    def __init__(self, name):
        def read(file):
            return subprocess.check_output(["git", "show", f"{SOURCE}:assets/tabletop/unit-{name}/{file}"])

        self.name, self.listed = name, json.loads(read("manifest.json"))
        self.v = np.frombuffer(read("mesh.v"), CORNER).copy()
        self.i = np.frombuffer(read("mesh.i"), "<u2").copy()
        self.skin = np.frombuffer(read("skin.v"), "u1").reshape(-1, 8).copy()
        rows = np.frombuffer(read("poses.f32"), "<f4").reshape(-1, self.listed["bones"], 3, 4)
        self.poses = rows.astype(float)
        self.sheet = np.asarray(Image.open(io.BytesIO(read("paint.webp"))).convert("RGB")) / 255
        self.J = joints(self.poses[: self.listed["clips"]["fall"]["first"]])
        self.levels = self.listed["models"][name]["levels"]
        self.measure()

    def measure(self):
        self.bones, self.shares = self.skin[:, :4], self.skin[:, 4:] / 255
        self.p, self.n = self.v["p"].astype(float), self.v["n"] / 127
        self.open = self.v["open"] / 127
        self.old = self.p.copy()
        self.parts()

    def swap(self, away, new):
        """Leave out the marked corners' triangles, and give each level the new ones listed for it: corners, skin, triangles."""
        v, skin, index, listed = [], [], [], []
        for t, level, (nv, ns, nt) in zip(self.tris, self.levels, new):
            t = t[~away[t[:, 0]]]
            used, back = np.unique(t, return_inverse=True)
            t = np.concatenate([back.reshape(-1, 3), nt + len(used)])
            listed.append({"corners": [sum(map(len, v)), len(used) + len(nv)], "indices": [sum(map(len, index)), t.size]})
            v.append(np.concatenate([self.v[used], nv]))
            skin.append(np.concatenate([self.skin[used], ns]))
            index.append(t.ravel().astype("<u2"))
        self.v, self.skin, self.i = np.concatenate(v), np.concatenate(skin), np.concatenate(index)
        self.levels[:] = listed
        self.measure()

    def parts(self):
        """Joined triangles of each level, as a number a corner, and what each piece hangs on most."""
        self.piece, count, self.tris = np.zeros(len(self.p), int), 0, []
        for level in self.levels:
            (a, n), (f, c) = level["corners"], level["indices"]
            t = self.i[f : f + c].astype(int).reshape(-1, 3) + a
            self.tris.append(t)
            _, same = np.unique(np.round(self.p[a : a + n], 4), axis=0, return_inverse=True)
            up, w = np.arange(same.max() + 1), same.ravel()[t - a]
            while True:
                low = up[w].min(1)
                new = up.copy()
                for k in range(3):
                    np.minimum.at(new, w[:, k], low)
                new = new[new]
                if (new == up).all():
                    break
                up = new
            _, piece = np.unique(up[same.ravel()], return_inverse=True)
            self.piece[a : a + n] = piece + count
            count += piece.max() + 1
        self.count = count
        self.bone = np.zeros(len(self.p), int)
        self.low, self.high = np.zeros((count, 3)), np.zeros((count, 3))
        for k in range(count):
            q = self.piece == k
            self.low[k], self.high[k] = self.p[q].min(0), self.p[q].max(0)
            held = np.bincount(self.bones[q].ravel(), self.shares[q].ravel(), self.listed["bones"])
            self.bone[q] = held.argmax()

    def pick(self, low, high, slack=1.2):
        """The corners of every piece whose box is this one, or nearly."""
        off = np.maximum(np.abs(self.low - low), np.abs(self.high - high)).max(1)
        got = off < slack
        if not got.any():
            raise ValueError(f"{self.name}: no piece from {low} to {high}")
        return got[self.piece]

    def piece_share(self, bone):
        """How much of each corner's whole piece hangs on a bone."""
        mine = (self.shares * (self.bones == B[bone])).sum(1)
        return (np.bincount(self.piece, mine) / np.bincount(self.piece))[self.piece]

    def texels(self):
        """For each texel a figure's triangle covers, or nearly: its triangle, and its shares of the three corners."""
        high, wide = self.sheet.shape[:2]
        self.tri = np.concatenate(self.tris)
        which, share = np.full((high, wide), -1), np.zeros((high, wide, 3))
        far = np.full((high, wide), 9.0)
        uv = self.v["uv"] / 65535 * [wide, high]
        for k, t in enumerate(self.tri):
            if self.bone[t[0]] == 0:
                continue
            a, b, c = uv[t]
            area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            if abs(area) < 1e-6:
                continue
            x0, y0 = np.maximum(np.floor(uv[t].min(0)) - 3, 0).astype(int)
            x1, y1 = np.minimum(np.ceil(uv[t].max(0)) + 3, [wide, high]).astype(int)
            x, y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
            u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
            w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
            s = np.stack([1 - u - w, u, w], -1)
            here, near, d = np.stack([x, y], -1), s.copy(), np.where((s >= 0).all(-1), 0, 9.0)
            for i, j in ((0, 1), (1, 2), (2, 0)):
                side = uv[t[j]] - uv[t[i]]
                f = np.clip((here - uv[t[i]]) @ side / max(side @ side, 1e-9), 0, 1)
                off = np.linalg.norm(uv[t[i]] + f[..., None] * side - here, axis=-1)
                closer = off < d
                d[closer] = off[closer]
                near[closer] = np.eye(3)[i] * (1 - f[closer])[:, None] + np.eye(3)[j] * f[closer][:, None]
            put = (d < 3) & (d < far[y0:y1, x0:x1])
            far[y0:y1, x0:x1][put], which[y0:y1, x0:x1][put], share[y0:y1, x0:x1][put] = d[put], k, near[put]
        self.at = np.nonzero(which >= 0)
        self.t, self.s = self.tri[which[self.at]], share[self.at]
        self.P, self.N = self.over(self.old), unit(self.over(self.v["n"] / 127))
        self.O = self.over(self.open[:, None])[:, 0]
        self.was = self.sheet[self.at]
        self.level = np.searchsorted([l["corners"][0] for l in self.levels], self.t[:, 0], side="right") - 1

    def over(self, values):
        return (values[self.t] * self.s[..., None]).sum(1)

    def on(self, corners):
        return corners[self.t[:, 0]]

    def lay(self, where, colour, strength=1.0):
        now = self.sheet[self.at]
        now[where] = mix(now[where], np.clip(colour, 0, 1), np.broadcast_to(strength, now[where].shape[:1]))
        self.sheet[self.at] = now

    def stand(self, turns, lift=0.0, weapon=None):
        """Turn the bones of the trunk by so many radians about an axis, and lift the hips. Hands stay on the weapon, feet on the stone."""
        J = self.J
        m, whole = {}, np.eye(3)
        for b in TRUNK:
            whole = turned(np.asarray(turns.get(b, np.zeros(3)), float)) @ whole
            m[b] = about(whole, J[b], J[b] + [0, 0, lift] if b == "pelvis" else at(m[PARENT[b]], J[b]))
        still = np.eye(3, 4)
        rest = np.tile(still, (self.listed["bones"], 1, 1))
        for a, b, c, root in LIMBS:
            end = self.tilt(weapon) if weapon is not None and c == "hand_r" else still
            m[c] = end
            m[a], m[b] = bend(J, J, (a, b, c), m[root], end, J[b], np.eye(3), np.eye(3))
        for b, row in m.items():
            rest[B[b]] = row
        if weapon is not None:
            rest[WEAPON:22] = self.tilt(weapon)
        self.hung = np.einsum("ij,ijkl->ikl", self.shares, rest[self.bones])
        self.p = np.einsum("ikl,il->ik", self.hung[..., :3], self.p) + self.hung[..., 3]
        self.n = unit(np.einsum("ikl,il->ik", self.hung[..., :3], self.n))
        self.K = {b: at(rest[B[b]], j) for b, j in J.items()}
        self.follow(lift, weapon)

    def tilt(self, weapon, share=1.0):
        """The crossbow turned in the right hand."""
        return about(turned(np.asarray(weapon) * share), self.J["hand_r"], self.J["hand_r"])

    def follow(self, lift, weapon):
        """The clips for the figure as he stands now: every bone turns as it did, about its joint's new place, and hands and feet go
        where they went."""
        J, K = self.J, self.K
        clips = self.listed["clips"]
        moving = clips["fall"]["first"]
        for i, row in enumerate(self.poses[:moving]):
            old = row.copy()
            m = {}
            grip = None
            if weapon is not None:
                # Standing with it in the new way gives way to using it in the old way.
                back = 1 - step(3, 45, np.degrees(np.arccos(np.clip((np.trace(old[WEAPON, :, :3]) - 1) / 2, -1, 1))))
                grip = after(self.tilt(weapon, back), undo(self.tilt(weapon)))
                row[WEAPON:22] = [after(w, grip) for w in old[WEAPON:22]]
            for b in TRUNK:
                turn = old[B[b], :, :3]
                m[b] = about(turn, K[b], at(old[B[b]], J[b]) + [0, 0, lift] if b == "pelvis" else at(m[PARENT[b]], K[b]))
            for a, b, c, root in LIMBS:
                end = after(old[B[c]], grip) if weapon is not None and c == "hand_r" else old[B[c]]
                m[c] = end
                m[a], m[b] = bend(J, K, (a, b, c), m[root], end, at(old[B[a]], J[b]), old[B[a], :, :3], old[B[b], :, :3])
            for b, new in m.items():
                row[B[b]] = new
        # The fall moves everything as one, and is left as it was.

    def save(self):
        folder = Path("assets/tabletop") / f"unit-{self.name}"
        v = self.v
        v["p"], v["open"] = self.p, np.clip(np.rint(self.open * 127), 0, 127)
        v["n"] = np.rint(unit(self.n) * 127)
        out = io.BytesIO()
        Image.fromarray(np.rint(np.clip(self.sheet, 0, 1) * 255).astype("u1")).save(
            out, "WEBP", quality=self.listed["paint"]["quality"], method=6)  # fmt: skip
        files = {"mesh.v": v.tobytes(), "mesh.i": self.i.tobytes(), "skin.v": self.skin.tobytes(),
                 "poses.f32": self.poses.astype("<f4").tobytes(), "paint.webp": out.getvalue()}  # fmt: skip
        n = self.levels[0]["corners"][1]
        model, body = self.listed["models"][self.name], self.p[:n]
        model["high"] = round(float(body[:, 2].max()), 3)
        model["radius"] = round(float(np.hypot(*body[:, :2].T).max()), 3)
        self.listed["sha256"] = {k: hashlib.sha256(files[k]).hexdigest() for k in sorted(files)}
        for file, data in files.items():
            (folder / file).write_bytes(data)
        (folder / "manifest.json").write_text(json.dumps(self.listed, sort_keys=True) + "\n")
        print(self.name, sum(map(len, files.values())), "bytes", {k: len(x) for k, x in files.items()})


def after(a, b):
    """First b, then a."""
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def undo(a):
    return np.c_[a[:, :3].T, -a[:, :3].T @ a[:, 3]]


def bend(J, K, names, root, end, hint, one, two):
    """A limb of two bones from the joint `root` carries to the one `end` carries, its middle joint toward `hint`. `one` and `two` are the
    turns the bones had, kept but for the least that points them along the limb. J: where the hints were taken. K: the joints now."""
    a, b, c = names
    start, goal = at(root, K[a]), at(end, K[c])
    upper, lower = np.linalg.norm(K[b] - K[a]), np.linalg.norm(K[c] - K[b])
    far = np.linalg.norm(goal - start)
    if far > 0.9999 * (upper + lower):
        raise ValueError(f"{c} is {far - upper - lower:.2f} out of reach")
    along = (goal - start) / far
    x = (upper**2 - lower**2 + far**2) / (2 * far)
    side = hint - start - along * (along @ (hint - start))
    knee = start + along * x + unit(side) * np.sqrt(max(upper**2 - x**2, 0))
    one = onto(unit(one @ (K[b] - K[a])), unit(knee - start)) @ one
    two = onto(unit(two @ (K[c] - K[b])), unit(goal - knee)) @ two
    return about(one, K[a], start), about(two, K[b], knee)


# Paint. Colours are sRGB, 0 to 1; P is a place on the old figure, N the way out of it there, O how open it lies.


def cloud(P, size):
    """Slow, soft unevenness from -1 to 1, so that broad paint isn't dead flat."""
    x, y, z = (P / size).T
    a, b = np.sin(x * 2.1 + 1.3 * np.sin(y * 1.7)), np.sin(y * 2.3 + 1.1 * np.sin(z * 1.9 + 2))
    return (a + b + np.sin(z * 2.7 + 1.2 * np.sin(x * 1.5 + 4))) / 3


def steel(P, N, O, tone=0.62):
    """Clean plate: light where it looks up and to the front left, a cool dark turn underneath, dark in a crease."""
    v = tone * (0.62 + 0.36 * step(-0.6, 0.9, N[:, 2]) + 0.3 * step(0.6, 0.97, N @ unit(np.array([-0.35, 0.6, 0.72]))))
    v += 0.03 * cloud(P, 1.5)
    v *= 0.45 + 0.55 * step(0.1, 0.6, O)
    return v[:, None] * np.array([0.975, 1.0, 1.035])


def line(x, middle, half, soft):
    """1 on a line, 0 beside it."""
    return 1 - step(half, half + soft, np.abs(x - middle))


def flesh(was, gain=1.0):
    """The old face in a lighter, less orange skin. Eyes, brows and beard stay dark."""
    light = was @ [0.3, 0.59, 0.11]
    skin = rgb("d9a27c") * (np.clip(light / 0.47, 0, 1.25) ** 0.62)[:, None] * gain
    hair = rgb("7a5640") * (np.clip(light / 0.2, 0.35, 1.4) ** 0.7)[:, None]
    return mix(hair, skin, step(0.13, 0.27, light))


def round_limb(k, a, b, P, front=(0.0, 1.0, 0.0)):
    """How far along a limb from joint a to b (0 to 1), and the angle round it from the front, his left positive."""
    along = unit(k.J[b] - k.J[a])
    one = np.asarray(front, float)
    one = unit(one - along * (one @ along))
    two = np.cross(along, one)
    d = P - k.J[a]
    return d @ along / np.linalg.norm(k.J[b] - k.J[a]), np.arctan2(d @ two, d @ one)


def panes(turn, count, first, second, wide=0.5, dark=0.45):
    """Cloth in upright strips of two colours, with a soft dark seam between them."""
    x = (turn / (2 * np.pi) * count) % 1
    edge = np.minimum(np.abs(x - wide), np.minimum(x, 1 - x))
    colour = mix(rgb(first), rgb(second), step(wide - 0.03, wide + 0.03, x) * (1 - step(0.98, 1.0, x)))
    puff = 0.86 + 0.18 * step(0.02, 0.22, edge)
    return colour * (puff * (1 - dark * (1 - step(0.0, 0.07, edge))))[:, None]


def slashes(turn, t, count, base, slash, first=0.12, last=0.88):
    """Cloth cut open in upright slits, pointed at both ends, that show the lining. Each panel swells between them."""
    x = np.abs((turn / (2 * np.pi) * count) % 1 - 0.5) * 2
    wide = 0.46 * np.sqrt(np.sin(np.pi * np.clip((t - first) / (last - first), 0, 1)))
    into = wide - x
    colour = mix(rgb(base) * 1.0, rgb(slash), step(-0.03, 0.05, into))
    edge = np.exp(-((into / 0.1) ** 2)) * (wide > 0.05)
    return colour * ((1 - 0.45 * edge) * (0.88 + 0.16 * step(0, 0.5, np.abs(into))))[:, None]


def shaded(colour, N, O):
    return colour * ((0.84 + 0.2 * step(-0.6, 0.8, N[:, 2])) * (0.7 + 0.3 * step(0.1, 0.5, O)))[:, None]


def plate(k, blur=3):
    """Where the old sheet shows metal with its warm dark shadows, and not leather: 1 or 0, with a soft edge."""
    most, least = k.sheet.max(-1), k.sheet.min(-1)
    leather = ((most - least) / np.maximum(most, 0.12) > 0.5) & (most > 0.2)
    calm = [np.asarray(Image.fromarray((leather * 255).astype("u1")).filter(ImageFilter.BoxBlur(b)))[k.at] for b in (blur, 3)]
    return 1 - step(0.38, 0.62, np.where(k.level == 0, *calm) / 255)


def slim(k, scales):
    """The shaft closer to its own middle line, by a share for each level: far off, a thin one would break up into dots. The point keeps
    its size."""
    long = k.high - k.low
    held = (k.bone == WEAPON) & (np.linalg.norm(long, axis=1) > 25)[k.piece]
    middle = k.p[held].mean(0)
    axis = np.linalg.svd(k.p[held] - middle, full_matrices=False)[2][0]
    d = k.p[held] - middle
    across = d - np.outer(d @ axis, axis)
    across -= (across.min(0) + across.max(0)) / 2
    level = np.searchsorted([l["corners"][0] for l in k.levels], np.nonzero(held)[0], side="right") - 1
    k.p[held] += across * (np.array(scales)[level] - 1)[:, None]
    return held


def wood(k, where, dark, light):
    """A worked shaft: grain along it. The copies for far off are paler, to show on grass."""
    P = k.P[where]
    axis = np.linalg.svd(P - P.mean(0), full_matrices=False)[2][0]
    d = P @ axis
    grain = 0.5 + 0.3 * np.sin(d * 0.9 + 2 * np.sin(d * 0.23)) + 0.2 * cloud(P, 0.7)
    colour = mix(rgb(dark), rgb(light), grain)
    k.lay(where, mix(colour, rgb("d8b484"), 0.55 * (k.level[where] > 0)))


def brim(k, hat, edge, keep, up=0.0, tip=None):
    """A hat's brim drawn in: past `edge` from its middle only `keep` of the width stays. It sits higher by `up`, and tips by a turn."""
    low = hat & (k.p[:, 2] < k.low[k.piece, 2] + 2.5)
    middle = (k.p[low].min(0) + k.p[low].max(0)) / 2
    d = k.p[hat] - middle
    r = np.hypot(d[:, 0], d[:, 1])
    s = np.where(r > edge, (edge + (r - edge) * keep) / np.maximum(r, 1e-6), 1)
    d[:, :2] *= s[:, None]
    turn = turned(np.zeros(3) if tip is None else tip)
    k.p[hat] = middle + d @ turn.T + [0, 0, up]
    k.n[hat] = k.n[hat] @ turn.T


def kettle(k, hat, metal):
    """Paint for a kettle hat: a bright rim, a shadow round the foot of the crown, and its ridge."""
    middle = (k.old[hat].min(0) + k.old[hat].max(0)) / 2
    d = k.P - middle
    r = np.hypot(d[:, 0], d[:, 1])
    light = 1 + 0.3 * step(3.8, 4.0, r) - 0.4 * line(r, 2.8, 0.06, 0.3) * (d[:, 2] < 0.4)
    light += (0.2 * line(d[:, 0], 0, 0.1, 0.12) - 0.25 * line(np.abs(d[:, 0]), 0.3, 0.02, 0.12)) * (r < 2.7) * (d[:, 2] > -0.8)
    on = k.on(hat)
    k.lay(on, (metal * light[:, None])[on])


def back(toward, degrees):
    """A turn that lifts what lies `toward`."""
    x, y = unit(np.asarray(toward, float))
    return np.radians(degrees) * np.array([y, -x, 0])


def pikeman(k):
    p, J = k.p, k.J
    head = k.bone == B["Head"]
    hat = head & (k.low[k.piece, 2] > 34)
    face = head & ~hat
    chest = k.bone == B["spine_03"]
    brim(k, hat, 2.7, 0.68, 0.45)
    shaft = slim(k, (0.74, 1.0, 1.1))
    # The collar comes down off his chin.
    near = chest & (p[:, 2] > 29.4)
    less = 0.55 * (1 - step(2.6, 4.6, np.hypot(*(p[near, :2] - J["neck_01"][:2]).T)))
    p[near, 2] -= (p[near, 2] - 29.4) * less
    # Shorter, closer tassets show the breeches.
    skirt = (k.bone == B["pelvis"]) & (p[:, 2] < 21.5)
    d = 21.5 - p[skirt, 2]
    p[skirt, 2] = 21.5 - d * 0.72
    p[skirt, :2] = J["pelvis"][:2] + (p[skirt, :2] - J["pelvis"][:2]) * (1 - 0.13 * step(0, 5, d))[:, None]
    k.open[face] = np.maximum(k.open[face], 0.8)

    k.texels()
    P, N, O, was = k.P, k.N, k.O, k.was
    metal, bare = steel(P, N, O), plate(k)
    bone = k.on(k.bone)
    on = k.on(chest)
    d = P - J["spine_03"]
    ridge = d[:, :2] @ [0.7, 0.72]
    breast = 1 + (0.2 * line(ridge, 0, 0.1, 0.45) - 0.25 * line(ridge, -0.45, 0.05, 0.3)) * (d[:, :2] @ [-0.72, 0.7] > 1)
    k.lay(on, (metal * breast[:, None])[on], bare[on])
    k.lay(on, shaded(mix(rgb("6e4326"), rgb("8a5835"), 0.5 + 0.5 * cloud(P, 0.6)), N, O)[on], 1 - bare[on])
    kettle(k, hat, metal)
    on = bone == B["pelvis"]
    lame = (P[:, 2] / np.where(k.level == 2, 2.3, 1.15)) % 1
    plates = metal * (1 - 0.55 * line(lame, 0.06, 0.05, 0.08) + 0.16 * line(lame, 0.3, 0.06, 0.16))[:, None]
    k.lay(on, plates[on], np.where(P[on, 2] > 20.9, bare[on], 1))
    for s in "lr":
        t, turn = round_limb(k, f"thigh_{s}", f"calf_{s}", P)
        on = bone == B[f"thigh_{s}"]
        k.lay(on, shaded(panes(turn, 7, "3e4a66", "ded2b6"), N, O)[on])
        t, _ = round_limb(k, f"calf_{s}", f"foot_{s}", P)
        on = bone == B[f"calf_{s}"]
        k.lay(on, shaded(mix(rgb("454f68"), rgb("525d78"), 0.5 + 0.5 * cloud(P, 0.8)), N, O)[on])
        on &= t < 0.18
        k.lay(on, metal[on])
        t, turn = round_limb(k, f"upperarm_{s}", f"lowerarm_{s}", P)
        below, _ = round_limb(k, f"lowerarm_{s}", f"hand_{s}", P)
        on = np.isin(bone, [B[f"upperarm_{s}"], B[f"lowerarm_{s}"]])
        lame = (t / 0.13) % 1
        guard = metal * (1 - 0.5 * (line(lame, 0.1, 0.06, 0.1) * step(0.12, 0.2, t) * (k.level < 2))[:, None])
        k.lay(on, guard[on], bare[on])
        on &= k.on(k.low[k.piece, 2] < 24) & (below < 0.3) & k.on(k.high[k.piece, 2] - k.low[k.piece, 2] > 4)
        k.lay(on, shaded(panes(turn, 6, "3e4a66", "ded2b6"), N, O)[on])
    on = k.on(face)
    k.lay(on, flesh(was[on]))
    leather = (bone == B["foot_l"]) | (bone == B["foot_r"])
    k.lay(leather, shaded(mix(rgb("7a4c2c"), rgb("8d5a36"), 0.5 + 0.5 * cloud(P, 1)), N, O)[leather])
    wood(k, k.on(shaft), "94693f", "bd9062")
    ahead = (0.0, 1.0)
    k.stand({"neck_01": [0, 0, 0.3], "Head": back(ahead, 13) + [0, 0, 0.35]})


def reislaufer(k):
    J = k.J
    head = k.bone == B["Head"]
    hat = head & (k.high[k.piece, 2] > 42)
    face = head & ~hat
    ahead = (0.5, 0.87)
    brim(k, hat, 2.9, 0.74, 0.5, back(ahead, 9))
    shaft = slim(k, (0.76, 1.0, 1.1))
    k.open[face] = np.maximum(k.open[face], 0.8)

    k.texels()
    P, N, O, was = k.P, k.N, k.O, k.was
    metal, bare, bone = steel(P, N, O, 0.54), plate(k), k.on(k.bone)
    trunk = bone == B["spine_03"]
    red, yellow, blue, cream = "a83828", "cc9232", "3c4e68", "e4d8bd"
    # The breastplate: up to the ruff, rounded at the arms.
    z = P[:, 2]
    side = P[:, 0] - J["spine_03"][0]
    half = 5.4 - 2.6 * step(28.5, 32.6, z)
    front = 1 - step(half - 0.12, half + 0.12, np.abs(side))
    mail = trunk & (z < 32.7) & ((z > 28) | (bare > 0.5))
    curve = 1.05 - 0.3 * step(1.5, 5, np.abs(side)) + 0.2 * line(side, -0.2, 0.12, 0.5) - 0.2 * line(side, 0.45, 0.05, 0.3)
    curve = curve + 0.1 * line(np.abs(side), half - 0.35, 0.08, 0.15) * (z > 27.5) - 0.3 * step(0.55, 0.95, N[:, 2])
    cloth = shaded(mix(rgb(red) * 0.92, rgb(red) * 1.05, 0.5 + 0.5 * cloud(P, 1)), N, O)
    k.lay(mail, mix(cloth, metal * curve[:, None], np.where(z > 27.5, front, 1))[mail])
    for s, base in (("l", red), ("r", yellow)):
        t, turn = round_limb(k, f"thigh_{s}", f"calf_{s}", P)
        on = bone == B[f"thigh_{s}"]
        k.lay(on, shaded(slashes(turn, t, 9, base, cream, -0.3, 0.8), N, O)[on])
        t, turn = round_limb(k, f"calf_{s}", f"foot_{s}", P)
        on = bone == B[f"calf_{s}"]
        hose = slashes(turn, t, 5, base, cream, 0.25, 0.62)
        hose = mix(hose, rgb(blue), line(t, 0.1, 0.055, 0.015))
        k.lay(on, shaded(hose, N, O)[on])
        t, turn = round_limb(k, f"upperarm_{s}", f"lowerarm_{s}", P)
        below, spin = round_limb(k, f"lowerarm_{s}", f"hand_{s}", P)
        sleeve = np.isin(bone, [B[f"upperarm_{s}"], B[f"lowerarm_{s}"]]) & ~((below > 0.55) & (was.min(1) > 0.35))
        upper = slashes(turn, t, 8, base, cream, 0.25, 0.95)
        lower = slashes(spin, below, 6, yellow, blue if s == "l" else cream, 0.0, 0.95)
        past = np.where(below > 0, t, 0)
        arm = mix(upper, lower, step(0.86, 0.9, past))
        band = line(past, 0.87, 0.04, 0.03)
        k.lay(sleeve, shaded(mix(arm, rgb(blue), band), N, O)[sleeve])
    on = k.on(face)
    k.lay(on, flesh(was[on]))
    on = k.on(hat)
    k.lay(on, np.clip(was[on] * 1.04, 0, 1))
    wood(k, k.on(shaft), "94693f", "bd9062")
    k.stand({"neck_01": back(ahead, 4), "Head": back(ahead, 8)})


def lames(up, turn, count, high):
    """Rows of small laced plates, each row over the one below and half a plate aside."""
    row = np.floor(up / high)
    y, x = up / high - row, (turn / (2 * np.pi) * count + 0.5 * (row % 2)) % 1
    v = 0.84 + 0.34 * step(0.15, 0.75, y)
    v *= 1 - 0.62 * (1 - step(0.06, 0.24, y))
    v *= 1 - 0.38 * (1 - step(0.03, 0.14, np.minimum(x, 1 - x)))
    return v * (1 - 0.35 * line(np.hypot((x - 0.5) * 0.8, y - 0.72), 0, 0.04, 0.07))


def skirts(k):
    """The coat of plates over the tunic, from the waist down. The old ones were ragged, and in the coarse copies torn to shreds, so
    they are made again as two plain bells of the close copy's width."""
    n = k.levels[0]["corners"][1]
    hips = (k.bone[:n] == B["pelvis"]) & ((k.high - k.low)[k.piece[:n], 0] > 6) & (k.high[k.piece[:n], 2] < 22.6)
    top = k.high[k.piece[:n], 2] > 20
    size = (k.high - k.low)[k.piece]
    away = np.isin(k.bone, [B["pelvis"], B["thigh_l"], B["thigh_r"]]) & (size[:, 0] > 6) & (size[:, 2] > 3) & (k.high[k.piece, 2] < 22.9)
    middle = k.J["pelvis"][:2] + [0, 0.2]
    leg = k.p[:n][np.isin(k.bone[:n], [B["thigh_l"], B["thigh_r"]]) & ~hips]
    round_, out_ = np.arctan2(*(leg[:, :2] - middle).T), np.hypot(*(leg[:, :2] - middle).T)
    new = []
    high, wide = k.sheet.shape[:2]
    # Each bell's paint lies in the empty corner of the sheet: x, y, width and height, the way round along the longer side.
    for count, coat, tunic in ((34, (1286, 518, 116, 336), (1412, 518, 116, 336)), (22, (1286, 866, 240, 28), (1286, 904, 240, 28)),
                               (14, (1286, 942, 240, 28), (1286, 980, 240, 28))):  # fmt: skip
        v, skin, tris = [], [], []
        for of, heights, colour, (x, y, w, h) in (
            (hips & top, (22.5, 21.4, 19.0, 16.6), "808080", coat),
            (hips & ~top, (18.2, 15.6, 13.6), "a02818", tunic),
        ):
            k.sheet[y - 5 : y + h + 5, x - 5 : x + w + 5] = rgb(colour)
            from_ = np.nonzero(of)[0]
            angle = np.arctan2(*(k.p[from_, :2] - middle).T)
            far = np.hypot(*(k.p[from_, :2] - middle).T)
            rings = []
            for up in heights:
                ring = []
                for a in np.linspace(-np.pi, np.pi, count, endpoint=False):
                    off = np.abs((angle - a + np.pi) % (2 * np.pi) - np.pi)
                    near = np.exp(-((off / 0.22) ** 2) - ((k.p[from_, 2] - min(up, 21.4)) / 0.9) ** 2)
                    r = near @ far / near.sum() + 0.2
                    if up < 20:  # He lunges: the thigh stays inside.
                        by = (np.abs((round_ - a + np.pi) % (2 * np.pi) - np.pi) < 0.3) & (np.abs(leg[:, 2] - up) < 1.6)
                        r = max(r, out_[by].max(initial=0) + (0.35 if heights[0] > 20 else 0.15))
                    ring.append([a, r * (0.78 if up > 22 else 1)])
                rings.append(ring + [ring[0]])
            rings = np.array(rings)
            a, r = rings[..., 0], rings[..., 1]
            place = np.dstack([middle[0] + r * np.sin(a), middle[1] + r * np.cos(a), np.repeat(np.array(heights)[:, None], count + 1, 1)])
            across = np.roll(place[:, :-1], -1, 1) - np.roll(place[:, :-1], 1, 1)
            across = np.concatenate([across, across[:, :1]], 1)
            out = unit(np.cross(across, np.gradient(place, axis=0)))
            out *= np.sign((out[..., :2] * (place[..., :2] - middle)).sum(-1))[..., None]
            c = np.zeros(place.shape[:2], CORNER)
            c["p"], c["n"], c["open"] = place, np.rint(out * 127), 105
            along, down = np.meshgrid(np.arange(count + 1) / count, np.arange(len(heights)) / (len(heights) - 1))
            if h > w:
                along, down = down, along
            c["uv"][..., 0], c["uv"][..., 1] = np.rint((x + w * along) / wide * 65535), np.rint((y + h * down) / high * 65535)
            nearest = np.linalg.norm(k.p[from_][None] - c["p"].reshape(-1, 1, 3), axis=-1).argmin(1)
            start = sum(map(len, v))
            v.append(c.ravel())
            skin.append(k.skin[from_[nearest]])
            for i in range(len(heights) - 1):
                for j in range(count):
                    a0 = start + i * (count + 1) + j
                    b0 = a0 + count + 1
                    tris += [[a0, b0, a0 + 1], [a0 + 1, b0, b0 + 1]]
        v, skin, tris = np.concatenate(v), np.concatenate(skin), np.array(tris)
        # Wound as the rest: seen from outside the corners go so that the cross product points in.
        a, b, c = (v["p"][tris[0, i]] for i in range(3))
        if np.cross(b - a, c - a) @ v["n"][tris[0, 0]] > 0:
            tris = tris[:, ::-1]
        new.append((v, skin, tris))
    k.swap(away, new)


def tagmatic_soldier(k):
    skirts(k)
    J = k.J
    head = k.bone == B["Head"]
    helmet = head & (k.high[k.piece, 2] > 40)
    coif = head & (k.low[k.piece, 2] < 30)
    face = head & ~helmet & ~coif
    ahead = (0.65, 0.76)
    brim(k, helmet, 9, 1, 0.45, back(ahead, 5))
    shaft = slim(k, (0.76, 1.0, 1.1))
    k.open[face] = np.maximum(k.open[face], 0.85)
    low = coif & (k.p[:, 2] < 31.5)
    k.p[low] += k.n[low] * [0.3, 0.3, 0]  # clear of the shoulders

    k.texels()
    P, N, O, was = k.P, k.N, k.O, k.was
    metal, bare, bone = steel(P, N, O, 0.5) * [1.03, 1.0, 0.95], plate(k), k.on(k.bone)
    trunk = np.isin(bone, [B[b] for b in ("pelvis", "spine_01", "spine_02", "spine_03", "thigh_l", "thigh_r")])
    bare = np.where(trunk & (P[:, 2] < 29) & (P[:, 2] > 18.8) & (was[:, 0] > 2.4 * was[:, 1]), 1, bare)
    d = P - J["spine_01"]
    rows = lames(P[:, 2], np.arctan2(d[:, 0], d[:, 1]), 26, 1.25)
    body = trunk & k.on(k.high[k.piece, 0] - k.low[k.piece, 0] > 4) & (P[:, 2] > 15)
    k.lay(body, (metal * rows[:, None])[body], bare[body])
    # The tunic's hem: red, with a woven gold border.
    hem = (bone == B["pelvis"]) | (np.isin(bone, [B["thigh_l"], B["thigh_r"]]) & k.on(k.piece_share("pelvis") > 0.2))
    hem &= (bare < 0.5) & (P[:, 2] < 17.2)
    cloth = mix(rgb("a2321f"), rgb("b98238"), np.maximum(line(P[:, 2], 15.0, 0.4, 0.08), line(P[:, 2], 16.0, 0.09, 0.06)))
    k.lay(hem, shaded(cloth, N, O)[hem])
    for s in "lr":
        t, turn = round_limb(k, f"upperarm_{s}", f"lowerarm_{s}", P)
        on = bone == B[f"upperarm_{s}"]
        k.lay(on, (metal * lames(-t * 6, turn, 10, 1.15)[:, None])[on], bare[on])
    on = k.on(coif)
    a = np.arctan2(*(P[:, :2] - J["Head"][:2]).T)
    ring = 0.5 + 0.5 * np.sin(a * 34 + np.pi * np.floor(P[:, 2] / 0.42)) * np.sin(P[:, 2] * np.pi / 0.42) ** 2
    k.lay(on, (steel(P, N, O, 0.46) * (0.78 + 0.45 * ring)[:, None])[on])
    on = k.on(helmet)
    k.lay(on, metal[on], bare[on])
    k.lay(on, np.clip(was[on] * 1.15, 0, 1), 1 - bare[on])
    on = k.on(face)
    k.lay(on, flesh(was[on], 1.05))
    wood(k, k.on(shaft), "8c6040", "b88a5e")
    k.stand({"neck_01": back(ahead, 3), "Head": back(ahead, 7)})


def crossbowman(k):
    J = k.J
    head = k.bone == B["Head"]
    hat = head & (k.high[k.piece, 2] > 41)
    face = head & ~hat
    ahead = (0.0, 1.0)
    brim(k, hat, 2.7, 0.68, 0.45, back(ahead, 8))
    # A bow that is seen: longer and stouter, on a stouter stock.
    held = np.isin(k.bone, [19, 20, 21])
    wide = k.high[k.piece, 0] - k.low[k.piece, 0]
    bow = held & (wide > 10)
    middle = np.array([-9.48, 1.95, 9.0])
    k.p[bow] = middle + (k.p[bow] - middle) * [1.32, 1, 1]
    limbs = bow & (k.high[k.piece, 2] - k.low[k.piece, 2] > 1.5)
    k.p[limbs] += k.n[limbs] * 0.16
    stock = held & ((k.high - k.low)[k.piece, 2] > 15)
    k.p[stock] += k.n[stock] * [0.14, 0.14, 0]
    k.p[held, 2] -= 0.62  # so that the stirrup, swung forward below, still stands on the stone
    k.open[face] = np.maximum(k.open[face], 0.85)

    k.texels()
    P, N, O, was = k.P, k.N, k.O, k.was
    metal, bare, bone = steel(P, N, O), plate(k, 6), k.on(k.bone)
    cloth = ~k.on(held) & (bone != 0) & (bone != 22)
    linen = mix(rgb("d8c39c"), rgb("e6d6b4"), 0.5 + 0.5 * cloud(P, 1.2))

    def quilt(turn, count, up):
        x = np.abs((turn / (2 * np.pi) * count) % 1 - 0.5) * 2
        return (0.82 + 0.2 * step(0, 0.5, 1 - x)) * (1 - 0.13 * line((up / 1.6) % 1, 0.5, 0.05, 0.12) * step(0.4, 0.9, x))

    d = P - J["spine_01"]
    trunk = np.isin(bone, [B[b] for b in ("pelvis", "spine_01", "spine_02", "spine_03")]) & (was.max(1) > 0)
    coat = shaded(linen * quilt(np.arctan2(d[:, 0], d[:, 1]), 28, P[:, 2])[:, None], N, O)
    trunk &= k.on(k.high[k.piece, 0] - k.low[k.piece, 0] > 7) & ~k.on((k.low[k.piece, 2] > 28.5) & (k.bone == B["spine_03"]))
    k.lay(trunk, coat[trunk], bare[trunk])
    for s in "lr":
        t, turn = round_limb(k, f"upperarm_{s}", f"lowerarm_{s}", P)
        below, spin = round_limb(k, f"lowerarm_{s}", f"hand_{s}", P)
        on = np.isin(bone, [B[f"upperarm_{s}"], B[f"lowerarm_{s}"]])
        sleeve = linen * np.where(below < 0, quilt(turn, 11, t * 5), quilt(spin, 11, below * 5))[:, None]
        k.lay(on, shaded(sleeve, N, O)[on], np.where(below < 0.7, 1, bare)[on])
        on = np.isin(bone, [B[f"thigh_{s}"], B[f"calf_{s}"]])
        k.lay(on, shaded(mix(rgb("6a5f38"), rgb("7d7145"), 0.5 + 0.5 * cloud(P, 1.1)), N, O)[on])
    kettle(k, hat, metal)
    on = k.on(face)
    k.lay(on, flesh(was[on]))
    wood(k, k.on(stock), "7d5230", "ab7a4a")
    k.lay(k.on(limbs), (steel(P, N, O, 0.7))[k.on(limbs)])
    k.stand({"neck_01": back(ahead, 4), "Head": back(ahead, 10)}, weapon=np.radians([9.0, -4.0, 0]))


UNITS = {"pikeman": pikeman, "reislaufer": reislaufer, "tagmatic-soldier": tagmatic_soldier, "crossbowman": crossbowman}

if __name__ == "__main__":
    for name in sys.argv[1:] or UNITS:
        pack = Pack(name)
        UNITS[name](pack)
        pack.save()
