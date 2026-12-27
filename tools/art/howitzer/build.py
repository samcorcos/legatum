"""Give the Howitzer one connected shield. Run from the repository root with Python and NumPy.

The original generator is unavailable, so this reads the first pack from Git: a second
run can't apply the change twice. Only the shield and the shade it casts are new. The
gun, carriage, base, paint sheet, bones and clips stay as they were.
"""

import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np

SOURCE = "db42803e11116f4ed74a2ba2ae29102f2fbd2680"
PACK = Path("assets/tabletop/unit-howitzer")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])

# The old shield's corners in each level: plates, straps, caps and rivets.
OLD = [[(2440, 2680), (4372, 4612)], [(198, 342), (2286, 2574)]]

# The shield leans back. Its front face runs through (y, z) = (LEAN[0] - LEAN[1] * z, z).
LEAN = (10.443, 0.3217)
OUT = np.array([0, 1, LEAN[1]]) / np.hypot(1, LEAN[1])
THICK = 0.5

# Right half of the outline as (x, z), from the foot up the outside, down into the notch.
WING = [(6.4, 9.7), (6.4, 15.8), (7.3, 17.4), (7.3, 22.3), (6.5, 23.3), (2.6, 23.3), (2.0, 21.9)]
# The opening for the barrel, from its top corner down to the foot.
DOOR = [(1.7, 18.5), (3.4, 16.2), (3.4, 9.7)]
PANEL = [(6.0, 11.2), (6.0, 16.0), (3.9, 16.0), (3.9, 11.2)]

# Swatches on the pack's own sheet, 64 px each: (column, row).
FACE, OVERLAY, BACK, EDGE, RIVET, STRAP = (6, 1), (7, 1), (4, 1), (2, 2), (3, 2), (5, 0)


def source(name):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{PACK}/{name}"])


def on(points, out=0.0):
    """Places on the shield, `out` in front of its face."""
    x, z = np.asarray(points, float).reshape(-1, 2).T
    return np.stack([x, LEAN[0] - LEAN[1] * z, z], 1) + out * OUT


def inset(loop, by):
    """The outline moved inward by an even margin, measured on the leaning face."""
    stretch = np.array([1, np.hypot(1, LEAN[1])])
    q = np.asarray(loop, float) * stretch
    ahead = np.roll(q, -1, 0) - q
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    side = np.stack([-ahead[:, 1], ahead[:, 0]], 1)
    before = np.roll(side, 1, 0)
    corner = side + before
    return (q + by * 2 * corner / (corner**2).sum(1, keepdims=True)) / stretch


def ears(loop):
    """Triangles that fill a simple counter-clockwise outline."""
    q = np.asarray(loop, float)
    left, out = list(range(len(q))), []

    def turn(a, b, c):
        return np.cross(q[b] - q[a], q[c] - q[b])

    while len(left) > 3:
        for k, b in enumerate(left):
            a, c = left[k - 1], left[(k + 1) % len(left)]
            inside = (
                min(turn(a, b, d), turn(b, c, d), turn(c, a, d)) >= 0
                for d in left
                if d not in (a, b, c)
            )
            if turn(a, b, c) > 1e-9 and not any(inside):
                out.append((a, b, c))
                left.pop(k)
                break
        else:
            raise ValueError("the outline crosses itself")
    return out + [tuple(left)]


class Shape:
    """Flat faces with their own corners, as the first pack has them."""

    def __init__(self):
        self.p, self.n, self.uv, self.f = [], [], [], []

    def face(self, points, swatch, tris=None, normal=None, away=None):
        p = np.asarray(points, float)
        tris = np.array(tris or [(0, k, k + 1) for k in range(1, len(p) - 1)])
        flat = np.cross(p[tris[0][1]] - p[tris[0][0]], p[tris[0][2]] - p[tris[0][0]])
        flat /= np.linalg.norm(flat)
        if flat @ (p.mean(0) - away if away is not None else OUT) < 0:
            flat = -flat
        if normal is not None:
            flat = OUT  # a rivet's sides fan out around this
        # The pack's triangles have their cross product pointing inward.
        a, b, c = p[tris].transpose(1, 0, 2)
        turned = (np.cross(b - a, c - a) @ flat) > 0
        tris[turned] = tris[turned][:, ::-1]
        # Paint runs on across a face, at one scale over the whole shield.
        across = np.array([1.0, 0, 0]) if abs(flat[0]) < 0.9 else np.array([0, 1.0, 0])
        up = np.cross(flat, across)
        up *= np.sign(up[2] or 1)
        uv = np.stack([p @ across * 3.3 + 26, 52 - (p @ up - 10) * 3.3], 1)
        low, high = uv.min(0), uv.max(0)
        uv += np.where(low < 0, -low, 0) - np.where((low >= 0) & (high > 52), high - 52, 0)
        self.f.append(tris + sum(map(len, self.p)))
        self.p.append(p)
        self.n.append(np.broadcast_to(flat, p.shape) if normal is None else np.asarray(normal))
        self.uv.append(np.clip(uv, 0, 52) + 6 + 64 * np.array(swatch))

    def plate(self, loop, out, thick, bevel, front, back):
        """A plate cut to an outline, its front edge worn to a bevel."""
        inner = inset(loop, bevel) if bevel else np.asarray(loop, float)
        self.face(on(inner, out), front, ears(inner))
        if back:
            self.face(on(loop, out - thick), back, ears(loop), away=on(loop, out).mean(0))
        rings = [on(inner, out)] if bevel else []
        rings += [on(loop, out - bevel), on(loop, out - thick)]
        q = np.asarray(loop, float)
        for one, two in zip(rings, rings[1:]):
            for j in range(len(q)):
                k = (j + 1) % len(q)
                side = q[k] - q[j]
                beyond = on((q[j] + q[k]) / 2 + 0.1 * np.array([-side[1], side[0]]), out - thick)
                self.face([one[j], one[k], two[k], two[j]], EDGE, away=beyond[0])

    def bar(self, start, end, wide, deep):
        """A square bar, its depth measured away from the shield."""
        start, end = np.asarray(start, float), np.asarray(end, float)
        run = (end - start) / np.linalg.norm(end - start)
        d = OUT - run * (run @ OUT)
        d /= np.linalg.norm(d)
        w = np.cross(run, d)
        ring = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        a, b = ([p + w * i * wide / 2 + d * j * deep / 2 for i, j in ring] for p in (start, end))
        middle = (start + end) / 2
        for j in range(4):
            k = (j + 1) % 4
            self.face([a[j], a[k], b[k], b[j]], STRAP, away=middle)
        self.face(a, STRAP, away=middle)
        self.face(b, STRAP, away=middle)

    def rivet(self, x, z, out, sides):
        r, high = 0.26, 0.2
        a = np.arange(sides) * 2 * np.pi / sides + np.pi / sides
        up = np.cross([1.0, 0, 0], OUT)
        ring = np.stack([np.cos(a)] * 3, 1) * [1, 0, 0] + np.sin(a)[:, None] * up
        middle = on((x, z), out)[0]
        p = np.vstack([middle + high * OUT, middle + r * ring])
        n = np.vstack([OUT, 0.8 * ring + 0.6 * OUT])
        self.face(p, RIVET, [(0, j + 1, (j + 1) % sides + 1) for j in range(sides)], n)


def shield(near):
    s = Shape()
    behind = -THICK - 0.1
    # Up the right side, over the notch, down the left, then back through the opening.
    outline = np.array(
        WING
        + [(-x, z) for x, z in WING[::-1]]
        + [(-x, z) for x, z in DOOR[::-1]]
        + DOOR
    )
    s.plate(outline, 0, THICK, 0.16 if near else 0, FACE, BACK)
    rows = {
        0: [(6.9, z) for z in (17.9, 19.3, 20.7, 22.1)]
        + [(x, 22.85) for x in (6.1, 4.7, 3.3)]
        + [(3.1, 17.6), (0.9, 19.1), (0.9, 21.3)],
        0.14: [(5.65, z) for z in (11.6, 13.6, 15.6)] + [(4.3, z) for z in (13.6, 15.6)],
    }
    if not near:
        rows = {0: [(6.9, 18.2), (6.9, 21.9), (3.6, 22.8)]}
    for side in (1, -1):
        panel = np.array(PANEL) * [side, 1]
        s.plate(panel[::side], 0.14, 0.16, 0.06 if near else 0, OVERLAY, None)
        for out, spots in rows.items():
            for x, z in spots:
                s.rivet(side * x, z, out, 6 if near else 4)
        # An upright rib behind each wing, and a stay from it down to the trail.
        foot, middle, top = on([(side * 4.7, z) for z in (10.2, 18.2, 22.6)], behind)
        s.bar(foot, top, 0.7, 0.4)
        s.bar(middle, (side * 2.8, -2, 7.7), 0.5, 0.5)
        # An angle bracket holds the foot to the axle beam in front.
        s.bar(on((side * 6.1, 12.6), 0.05)[0], (side * 6.1, 7.6, 10.3), 0.45, 0.4)
    # A strap across the back ties the wings together above the barrel.
    s.bar(*on([(-6.7, 20.0), (6.7, 20.0)], behind), 0.8, 0.36)
    v = np.zeros(sum(map(len, s.p)), CORNER)
    v["p"] = np.concatenate(s.p)
    v["n"][:, :3] = np.rint(127 * np.concatenate(s.n))
    v["uv"] = np.rint(np.concatenate(s.uv) * [65535 / 768, 65535 / 512])
    v["extra"][:, 1] = 45
    return v, np.concatenate(s.f)


# Rays spread evenly over the sky.
RAYS = 64
STEP = np.arange(RAYS) + 0.5
HIGH = 1 - STEP / RAYS
FLAT = np.sqrt(1 - HIGH**2)
SKY = np.stack([FLAT * np.cos(STEP * 2.399963), FLAT * np.sin(STEP * 2.399963), HIGH], 1)


def met(p, n, solid, asked):
    """Which of the `asked` rays, from corners at `p`, end on the triangles in `solid`."""
    a = solid[:, 0]
    e, g = solid[:, 1] - a, solid[:, 2] - a
    h = np.cross(SKY[:, None], g)
    det = (e * h).sum(-1)
    inv = np.where(np.abs(det) < 1e-9, 0, 1 / np.where(det == 0, 1, det))
    out = np.zeros((len(p), RAYS), bool)
    for j, at in enumerate(p + n * 0.06):
        t = at - a
        q = np.cross(t, e)
        far = (g * q).sum(-1)
        r = np.flatnonzero(asked[j])
        y = inv[r] * (SKY[r] @ q.T)
        # Few triangles pass the first test, so only those go on to the next.
        k, tri = np.nonzero((y >= 0) & (y <= 1))
        i = inv[r[k], tri]
        x = i * (h[r[k], tri] * t[tri]).sum(-1)
        away = i * far[tri]
        out[j, r[k[(x >= 0) & (x + y[k, tri] <= 1) & (away > 1e-3) & (away < 20)]]] = True
    return out


def places(v):
    """Each different corner once: its place, direction, and where each corner went."""
    n = v["n"][:, :3] / 127.0
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    both, back = np.unique(np.hstack([v["p"].astype(float), n]), axis=0, return_inverse=True)
    return both[:, :3], both[:, 3:], back.ravel()


def seen(n, blocked):
    """How much of the sky in front of each corner is open."""
    faced = np.maximum(n @ SKY.T, 0)
    return (faced * ~blocked).sum(1) / np.maximum(faced.sum(1), 1e-9)


def main():
    manifest = json.loads(source("manifest.json"))
    corners = np.frombuffer(source("mesh.v"), CORNER)
    indices = np.frombuffer(source("mesh.i"), "<u2")
    skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
    levels = manifest["models"]["howitzer"]["levels"]
    out = {name: bytearray() for name in ("mesh.v", "mesh.i", "skin.v")}
    # The lighter copy is the solid that shades both, so they shade alike.
    a, n = levels[1]["corners"]
    b, m = levels[1]["indices"]
    solid = corners["p"][a : a + n][indices[b : b + m].reshape(-1, 3)].astype(float)
    was = np.zeros(n, bool)
    for first, end in OLD[1]:
        was[first:end] = True
    gone = was[indices[b : b + m].reshape(-1, 3)].all(1)
    new, tris = shield(False)
    old, rest, new = solid[gone], solid[~gone], new["p"][tris].astype(float)

    for k, level in enumerate(levels):
        a, count = level["corners"]
        b, m = level["indices"]
        keep = np.ones(count, bool)
        for first, end in OLD[k]:
            keep[first:end] = False
        f = indices[b : b + m].reshape(-1, 3)
        whole = keep[f].all(1)
        assert (whole | ~keep[f].any(1)).all(), "an old part is cut in two"
        f = (np.cumsum(keep) - 1)[f[whole]]
        v, hold = corners[a : a + count][keep].copy(), skin[a : a + count][keep]
        # Keep the first shading, changed only where the new shield changes the sky. The
        # two factors fit this sky to the shading of the first pack.
        p, n, back = places(v)
        faced = n @ SKY.T > 0
        before, after = met(p, n, old, faced), met(p, n, new, faced)
        other = met(p, n, rest, before != after)
        change = (seen(n, after | other) - seen(n, before | other))[back]
        v["n"][:, 3] = np.clip(np.rint(v["n"][:, 3] + 127 * 0.81 * change), 0, 127)
        plate, tris = shield(k == 0)
        p, n, back = places(plate)
        clear = seen(n, met(p, n, np.concatenate([rest, new]), n @ SKY.T > 0))[back]
        plate["n"][:, 3] = np.clip(np.rint(127 * (0.14 + 0.81 * clear)), 0, 127)
        weights = np.zeros((len(plate), 8), "u1")
        weights[:, 0], weights[:, 4] = 1, 255  # the bone the barrel and carriage hang on
        f = np.vstack([f, tris + len(v)]).astype("<u2")
        v, hold = np.concatenate([v, plate]), np.vstack([hold, weights])
        level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(v)]
        level["indices"] = [len(out["mesh.i"]) // 2, f.size]
        for name, data in zip(out, (v, f, hold)):
            out[name].extend(data.tobytes())
    for name, data in out.items():
        (PACK / name).write_bytes(data)
        manifest["sha256"][name] = hashlib.sha256(data).hexdigest()
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
