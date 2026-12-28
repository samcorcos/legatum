"""The War Elephant's two men, built from numbers. Runs inside Blender with build.py.

Each is lofted round the joints in moves.py, in the pose he rests in: ribs and hips in one skin with his clothes as part of it, so that
no cloth or strap can float; arms with rings close about the elbow and the wrist, so that a bend keeps its thickness. Only the heads
and the closed hands come from a source, crew.npz.
"""

import numpy as np

import moves
from mesh import Near, normals, noise, outward, place, bake, reduce, smooth, unit, unwrap


def rgb(*c):
    return np.array(c, float)


SKIN, DARK_SKIN = rgb(176, 114, 76), rgb(140, 86, 56)
COTTON, MADDER, WINE, GOLD = rgb(248, 228, 186), rgb(160, 66, 60), rgb(98, 34, 40), rgb(214, 166, 84)
HAIR, IRON = rgb(44, 34, 30), rgb(150, 152, 154)


class Tube:
    """A skin of rings about a line. `rings` are (x, y, z, wide, deep) in the maker's own axes; the ring's first point is on `side`."""

    def __init__(self, line, wide, deep, side, wave=None):
        self.line, self.wide, self.deep = (np.asarray(v, float) for v in (line, wide, deep))
        n = len(self.line)
        way = unit(np.gradient(self.line, axis=0))
        side = np.broadcast_to(np.asarray(side, float), (n, 3))
        self.side = unit(side - way * (side * way).sum(1, keepdims=True))
        self.up = np.cross(way, self.side)
        self.wave = wave

    def points(self, rows, turns):
        """Places at shares `rows` along the rings and `turns` round them."""
        k = np.asarray(rows, float) * (len(self.line) - 1)
        i = np.minimum(k.astype(int), len(self.line) - 2)
        t = (k - i)[..., None]
        mix = lambda v: v[i] * (1 - t.reshape(t.shape[: k.ndim] + (1,) * (v.ndim - 1))) + v[i + 1] * t.reshape(t.shape[: k.ndim] + (1,) * (v.ndim - 1))  # noqa: E731
        a = np.asarray(turns, float) * 2 * np.pi
        out = 1.0 if self.wave is None else self.wave(np.asarray(rows, float), np.asarray(turns, float))
        c, s = np.cos(a) * mix(self.wide) * out, np.sin(a) * mix(self.deep) * out
        return mix(self.line) + mix(self.side) * c[..., None] + mix(self.up) * s[..., None]

    def mesh(self, keep, sides, start=0.0):
        """Triangles through some of the rings, closed at both ends. Corners' shares lie along and round it."""
        rows = np.asarray(keep, float) / (len(self.line) - 1)
        m = len(rows)
        turn = np.arange(sides) / sides + start
        p = self.points(np.repeat(rows, sides), np.tile(turn, m))
        faces, uv = [], []
        for i in range(m - 1):
            for j in range(sides):
                k = (j + 1) % sides
                quad = [i * sides + j, i * sides + k, (i + 1) * sides + k, (i + 1) * sides + j]
                at = [(rows[i], turn[j]), (rows[i], turn[j] + 1 / sides), (rows[i + 1], turn[j] + 1 / sides), (rows[i + 1], turn[j])]
                # The diagonal alternates, so that no twist runs round the limb.
                for c in ((0, 1, 2), (0, 2, 3)) if (i + j) % 2 else ((1, 2, 3), (1, 3, 0)):
                    faces.append([quad[x] for x in c])
                    uv.append([at[x] for x in c])
        for i, flip in ((0, -1), (m - 1, 1)):
            for j in range(1, sides - 1):
                faces.append([i * sides, i * sides + j, i * sides + j + 1][::flip])
                uv.append([(rows[i], 0.5)] * 3)
        share = np.repeat(rows, sides)
        return (*outward(p, np.array(faces), np.array(uv, float)), share)


def swatch(b, name, tube, w, h, colour):
    """Paint a tube's own sheet. `colour` is told where each texel is on the tube, and its place in the pack."""
    if name in b.swatches:
        return

    def paint(x, y):
        # The hollows of the body itself, a little darker; what faces the sky, a little lighter.
        p = tube.points(x, y)
        e = 0.01
        n = unit(np.cross(tube.points(np.clip(x + e, 0, 1), y) - tube.points(np.clip(x - e, 0, 1), y), tube.points(x, y + e) - tube.points(x, y - e)))
        out = p - tube.points(x, y * 0 + 0) * 0 - np.stack([np.interp(x, np.linspace(0, 1, len(tube.line)), c) for c in tube.line.T], 1)
        n = n * np.where((n * out).sum(1) < 0, -1, 1)[:, None]
        c = colour(x, y % 1, p, n)
        return c * (0.93 + 0.13 * smooth(n[:, 2], -0.5, 0.8))[:, None]

    b.swatch(name, w, h, paint)


def mix(c, d, k):
    return c + (np.asarray(d, float) - c) * np.clip(k, 0, 1)[:, None]


def folds(p, way, tone, size=1.0, seed=60):
    """Thin cotton: long soft folds across `way`."""
    u = p @ unit(np.asarray(way, float))
    f = np.sin(u * 5.2 / size + 3.2 * noise(p * 0.7, seed)) * 0.6 + np.sin(u * 11 / size + 5 * noise(p * 0.9, seed + 1)) * 0.4
    return tone * (0.86 + 0.15 * smooth(f, -0.9, 0.7))[:, None]


def flesh(p, n, tone, seed=70):
    return tone * (0.94 + 0.12 * noise(p * 1.1, seed))[:, None]


def scales(u, v, tone, across=1.0):
    """Rows of small lapped scales, `u` down and `v` across, in scales."""
    row = np.floor(u)
    a, d = (v * across + 0.5 * (row % 2)) % 1 - 0.5, u - row
    lip = 0.55 + 0.42 * np.sqrt(np.clip(1 - (2 * a) ** 2, 0, 1))
    edge = d - lip
    c = tone * (0.72 + 0.5 * smooth(d, 0.95, 0.1))[:, None]
    c = np.where((edge > 0)[:, None], c * 0.52, c)
    return np.where((np.abs(edge + 0.07) < 0.07)[:, None], c * 1.35, c)


def weigh(moving, p, named):
    """Shares of the bones, from a dictionary of a number a vertex."""
    hold = np.zeros((len(p), len(moves.BONES)))
    for name, share in named.items():
        hold[:, moves.BONES.index(name)] += share
    return hold / hold.sum(1, keepdims=True)


def limb(b, name, who, side, thick, colour, sleeve=None, levels=(((0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 12, 14), 7), ((0, 2, 4, 7, 9, 12, 14), 5), ((1, 4, 7, 10, 14), 4))):
    """An arm from inside the shoulder to the wrist. `thick` scales it; `sleeve` is (how much wider, down to which ring)."""
    a, c = moves.ARMS[who][side], moves.CREW[who]
    s, e, w = a["joints"]
    # Shares of the upper arm, then of the forearm, with the half widths there in metres: deltoid, biceps, elbow, the forearm's
    # swelling, wrist.
    up = [(-0.06, 0.040, 0.044), (0.06, 0.053, 0.056), (0.22, 0.056, 0.057), (0.42, 0.047, 0.050), (0.60, 0.045, 0.050), (0.78, 0.041, 0.044), (0.92, 0.038, 0.040)]
    down = [(0.0, 0.037, 0.041), (0.09, 0.040, 0.041), (0.24, 0.043, 0.044), (0.42, 0.041, 0.040), (0.62, 0.034, 0.033), (0.80, 0.028, 0.026), (0.93, 0.026, 0.021), (1.03, 0.027, 0.020)]
    line = np.array([s + (e - s) * t for t, *_ in up] + [e + (w - e) * t for t, *_ in down])
    # The point of the elbow stands out behind the bend.
    hinge, out = unit(np.cross(e - s, w - e)), unit(2 * e - s - w)
    line[7] += out * 0.007 * c["scale"]
    wide, deep = np.array([r[1:] for r in up + down]).T * c["scale"] * thick
    if sleeve:
        more, last = sleeve
        wide, deep = wide.copy(), deep.copy()
        wide[: last + 1] += more * c["scale"]
        deep[: last + 1] += more * c["scale"]
        line = np.vstack([line[: last + 1], line[last] + (line[last + 1] - line[last]) * 0.06, line[last + 1 :]])
        thin = lambda v: np.r_[v[: last + 1], v[last] - more * c["scale"], v[last + 1 :]]  # noqa: E731
        wide, deep = thin(wide), thin(deep)
    tube = Tube(line, wide, deep, out)
    n = len(line)
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    whole = np.interp(np.arange(n), np.arange(n), far)
    total = np.linalg.norm(e - s) + np.linalg.norm(w - e)
    lead = np.linalg.norm(line[0] - s)
    bones = [f"{who}.{side}.{k}" for k in ("upper", "fore", "hand")]
    swatch(b, name, tube, 110, 56, lambda x, y, p, nn: colour((np.interp(x * (n - 1), np.arange(n), whole) - lead) / total, y, p, nn))
    for level, (keep, sides) in enumerate(levels):
        keep = [k + (1 if sleeve and k > sleeve[1] else 0) for k in keep]
        if sleeve and level < 2:
            keep = sorted({*keep, sleeve[1], sleeve[1] + 1})
        p, faces, uv, share = tube.mesh(keep, sides, 0.5 / sides if level == 2 else 0)
        d = np.interp(share * (n - 1), np.arange(n), whole) - lead
        upper = np.linalg.norm(e - s)
        inner = 1 - smooth(d, -0.09 * c["scale"], 0.05 * c["scale"])
        fore = smooth(d - upper, -0.055 * c["scale"], 0.055 * c["scale"])
        hand = 0.5 * smooth(d - total, -0.04 * c["scale"], 0.0)
        b.add(level, p, faces, uv, weigh(b, p, {who: 0.75 * inner, bones[0]: (1 - 0.75 * inner) * (1 - fore), bones[1]: fore * (1 - hand), bones[2]: fore * hand}), paint=name, gloss=34)
    return tube


def baked(b, key, p, faces, targets, density, colour, hold, keep=None, gloss=30, light=0.45):
    """A fine shape made lighter at each level, with a picture painted from the fine one."""
    fine, n = Near(p, faces), normals(p, faces)
    k = None if keep is None else keep(p)
    lows = []
    for level, target in enumerate(targets):
        base = (p, faces) if not level else lows[-1][:2]
        care = k if not level or k is None else fine.read(base[0], k)[0]
        lp, lf, uv = reduce(*base, target, uv=None if not level else lows[-1][2], keep=care)
        lows.append((lp, lf, unwrap(lp, lf, 66) if not level else uv))
    spots = place(b.sheet, *lows[0], density)

    def painted():
        def fill(tri, share):
            q = (lows[0][0][lows[0][1][tri]] * share[..., None]).sum(1)
            corner, s = fine.at(q)
            take = lambda v: (v[corner] * s.reshape(s.shape + (1,) * (v.ndim - 1))).sum(1)  # noqa: E731
            return np.clip(colour(take, take(p), take(n)), 0, 255)

        bake(b.sheet, spots, fill)

    b.bakes.append(painted)
    b.follow.append((lows[0], spots, lows, key))
    for level, (lp, lf, _) in enumerate(lows):
        ln = fine.read(lp, n)[0]
        own = normals(lp, lf)
        ln = np.where(((own * ln).sum(1) < 0.3)[:, None], own, unit(ln))
        b.add(level, lp, lf, (key, level), hold(lp), n=unit(ln), gloss=gloss, light=light)


def source(name):
    data = np.load(moves.Path(__file__).resolve().parent / "crew.npz")
    # The source faces the other way along y, so its triangles turn round as the pack wants them.
    return data[name] / 20000.0, data[name + "_faces"].astype(int), data


def head(b, who, tone, targets, cut, style):
    """The head on his neck. `cut` leaves out what a turban hides."""
    v, faces, data = source("head")
    c = data["head_colour"].astype(float)
    if cut is not None:
        faces = faces[(v[faces][:, :, 2] < cut).any(1)]
    faces = faces[(v[faces][:, :, 2] > -0.36).any(1)]
    used, faces = np.unique(faces, return_inverse=True)
    v, c, faces = v[used], c[used], faces.reshape(-1, 3)
    scale, turn = 0.355, moves.spin("x", -style.get("chin", 0))
    # A narrower jaw and neck than the source's.
    slim = 1 - 0.10 * smooth(v[:, 2], 0.0, -0.3)
    m = np.stack([v[:, 0] * slim, -v[:, 1] * slim, v[:, 2]], 1) @ turn.T * scale + [0, 0.016, 0.614]
    p = moves.body_point(who, m)
    x, y, z = v[:, 0], -v[:, 1], v[:, 2]

    def colour(take, _, n):
        k, px, py, pz = take(c), take(x), take(y), take(z)
        light = k.mean(1)
        vivid = np.ptp(k, axis=1) / np.maximum(k.max(1), 1)
        jaw = smooth(pz, -0.05, -0.09) * smooth(pz, -0.32, -0.25) * smooth(py, -0.02, 0.06)
        lip = np.exp(-(((pz + 0.055) / 0.02) ** 2)) * smooth(np.abs(px), 0.10, 0.07) * smooth(py, 0.1, 0.16)
        crown = np.maximum(smooth(pz, 0.17, 0.2), smooth(pz, -0.02, 0.03) * smooth(py, 0.03, -0.03))
        shade = np.clip(light / 132, 0.72, 1.18)
        skin = tone * shade[:, None]
        skin = mix(skin, tone * [1.12, 0.9, 0.86], 0.35 * np.exp(-(((np.abs(px) - 0.1) / 0.05) ** 2 + ((pz - 0.02) / 0.05) ** 2)) * (py > 0.05))
        hair = HAIR * np.clip(0.75 + light / 170, 0.8, 1.7)[:, None]
        ears = (np.abs(px) > 0.185) & (np.abs(pz - 0.08) < 0.09) & (vivid > 0.2)
        beard = style["beard"] * np.clip(jaw * smooth(vivid, 0.42, 0.24) * 1.6 + 0.9 * jaw * (pz < -0.14), 0, 1)
        out = mix(skin, hair, np.where(ears, 0, np.maximum(crown, beard)))
        out = mix(out, hair, lip * 1.3)
        mouth = np.exp(-(((pz + 0.092) / 0.011) ** 2)) * smooth(np.abs(px), 0.07, 0.05) * (py > 0.1)
        out = mix(out, tone * [0.72, 0.42, 0.38], 0.9 * mouth)
        # Brows and eyes, larger and plainer than life so that they read from above.
        ex, ez = np.abs(px) - 0.083, pz - 0.079
        front = smooth(py, 0.05, 0.1)
        socket = np.exp(-((ex / 0.055) ** 2 + ((ez - 0.005) / 0.03) ** 2)) * front
        out = mix(out, tone * 0.62, 0.55 * socket)
        out = mix(out, [238, 230, 214], front * smooth((ex / 0.042) ** 2 + (ez / 0.0165) ** 2, 1.15, 0.7))
        out = mix(out, [30, 20, 16], front * smooth(np.hypot(ex, ez), 0.0175, 0.012))
        out = mix(out, HAIR, 0.9 * front * smooth(np.abs(ez - 0.017 + 2.2 * ex**2), 0.0075, 0.003) * smooth(np.abs(ex), 0.055, 0.045))
        out = mix(out, HAIR, front * smooth(np.abs(ez - 0.047 + 3.5 * (ex - 0.012) ** 2), 0.013, 0.007) * smooth(np.abs(ex), 0.068, 0.056))
        band = style.get("band")
        if band is not None:
            on = smooth(np.abs(pz - 0.185 - 0.10 * np.clip(-py, -1, 1) * 0), 0.027, 0.022)
            out = mix(out, band * (0.85 + 0.3 * (np.sin(np.arctan2(px, py) * 34) > 0))[:, None], on)
        return out

    def care(q):
        r = (q - p.min(0)) / np.ptp(p, axis=0)
        return np.clip(0.3 + 0.62 * smooth(r[:, 1], 0.45, 0.85) * smooth(r[:, 2], 0.95, 0.7), 0, 1)

    low = moves.body_point(who, [0, 0, 0.47])[2]
    high = moves.body_point(who, [0, 0, 0.60])[2]

    def hold(q):
        k = smooth(q[:, 2], low, high)
        return weigh(b, q, {who: 1 - k, who + ".head": k})

    baked(b, f"crew.{who}.head", p, faces, targets, 25, colour, hold, care, gloss=36, light=0.72)
    return lambda q: moves.body_point(who, np.asarray(q, float) @ turn.T * scale + [0, 0.016, 0.614])


def fist(b, who, tone, targets, side="right", way=None, bone=None):
    """A closed hand about a shaft."""
    v, faces, _ = source("fist")
    a, c = moves.ARMS[who][side], moves.CREW[who]
    size = 0.300 * c["scale"]
    way = a["way"] if way is None else unit(np.asarray(way, float))
    ahead = unit(a["ahead"] - way * (a["ahead"] @ way))
    out = np.cross(ahead, way)
    q = v - [0.006, 0.225, 0]
    # The source is a right hand with its thumb towards +z and x across the back of it.
    flip = 1 if side == "right" else -1
    p = q[:, [0]] * size * out * flip + q[:, [1]] * size * ahead + q[:, [2]] * size * way + a["hand"]
    n = normals(p, faces)
    if ((p - p.mean(0)) * n).sum() < 0:
        faces = faces[:, ::-1]
    y = v[:, 1]

    def colour(take, q, n):
        t = take(y)
        c = flesh(q, n, tone)
        # Between the fingers it is dark.
        f = np.abs((take(v[:, 2]) / 0.075) % 1 - 0.5) * 2
        return mix(c, tone * 0.5, 0.55 * smooth(f, 0.72, 0.98) * smooth(t, 0.17, 0.24))

    bone = bone or f"{who}.{side}.hand"
    baked(b, f"crew.{who}.{side}", p, faces, targets, 16, colour, lambda q: weigh(b, q, {bone: np.ones(len(q))}), gloss=30, light=0.5)


def flat_hand(b, who, tone):
    """The left hand, laid flat: the palm with its fingers, and the thumb."""
    a, c = moves.ARMS[who]["left"], moves.CREW[who]
    k, w, way = c["scale"], a["joints"][2], a["ahead"]
    across = unit(np.cross(way, [0, 0, 1.0]))
    down = unit(np.cross(across, way))
    down = down if down[2] < 0 else -down
    line = np.array([w + way * k * d + down * k * e for d, e in ((-0.02, 0), (0.03, 0.004), (0.08, 0.010), (0.12, 0.014), (0.160, 0.026), (0.185, 0.040))])
    tube = Tube(line, np.array([0.027, 0.041, 0.046, 0.044, 0.038, 0.022]) * k, np.array([0.021, 0.020, 0.018, 0.014, 0.012, 0.008]) * k, across)

    def colour(x, y, p, n):
        side = ((p - w) @ across) / k
        finger = np.abs((side / 0.0225 + 0.5) % 1 - 0.5) * 2
        c = flesh(p, n, tone)
        c = mix(c, tone * 0.5, 0.7 * smooth(finger, 0.3, 0.0) * smooth(x, 0.52, 0.62))
        return mix(c, tone * 1.18, 0.5 * smooth(x, 0.93, 0.97))

    swatch(b, f"{who}.palm", tube, 48, 48, colour)
    thumb = Tube([w + way * k * d - across * k * e * np.sign(across[0]) + down * k * f for d, e, f in ((0.02, 0.025, 0), (0.06, 0.055, 0.012), (0.10, 0.062, 0.026))], np.array([0.016, 0.015, 0.009]) * k, np.array([0.016, 0.014, 0.009]) * k, across)
    for level, (keep, sides, more) in enumerate((((0, 2, 3, 4, 5), 6, 4), ((0, 2, 4, 5), 4, 3), ((0, 3, 5), 4, 0))):
        for t, rings, m in ((tube, keep, sides), (thumb, range(3), more)):
            if m:
                p, faces, uv, _ = t.mesh(rings, m)
                b.add(level, p, faces, uv, f"{who}.left.hand", paint=f"{who}.palm", light=0.5)


def trunk(b, name, who, rings, colour, levels, size, bulge=None, gloss=26):
    """Ribs, waist and hips in one skin. `rings`: height, half width, half depth, how far ahead, in metres from between his hips."""
    k = moves.CREW[who]["scale"]
    r = moves.torso(who)[0] / k
    z, wide, deep, ahead = np.array(rings, float).T
    line = moves.body_point(who, np.stack([0 * z, ahead, z], 1))
    tube = Tube(line, wide * k, deep * k, r @ [1.0, 0, 0], bulge)
    # The front is where the ring's second axis points if that is ahead.
    front = 1 if tube.up[3] @ (r @ [0, 1.0, 0]) > 0 else -1
    back = np.linalg.inv(moves.torso(who)[0])

    def inside(p):
        return (p - moves.CREW[who]["hips"]) @ back.T

    swatch(b, name, tube, *size, lambda x, y, p, n: colour(inside(p), n))
    for level, (keep, sides) in enumerate(levels):
        p, faces, uv, _ = tube.mesh(keep, sides)
        q = inside(p)
        neck = smooth(q[:, 2], 0.52, 0.60)
        hips = smooth(q[:, 2], 0.16, 0.0)
        seat = "body" if who == "mahout" else "howdah"
        b.add(level, p, faces, uv, weigh(b, p, {seat: hips, who: (1 - hips) * (1 - neck), who + ".head": neck}), paint=name, gloss=gloss, light=0.42)
    return inside, front


def pack_tube(b, level, tube, keep, sides, bone, paint, gloss=26, light=0.4):
    p, faces, uv, _ = tube.mesh(keep, sides)
    hold = bone(p) if callable(bone) else bone
    b.add(level, p, faces, uv, hold, paint=paint, gloss=gloss, light=light)


def mahout(b, swept):
    """The driver: a bare chest with a cotton cloth over his left shoulder, a dhoti tucked up to the knee, a turban, an armlet and
    bangles. He sits astride the neck with his knees behind the ears, and steers with them; the goad is for the brow."""
    who = "mahout"
    k = moves.CREW[who]["scale"]
    # Over the left shoulder and under the right arm: above 0 it is cloth.
    edge = lambda q: (0.255 + q[..., 0] * 1.55 - q[..., 2]) * 0.55  # noqa: E731
    low = lambda q: (0.05 - q[..., 0] * 0.0 - q[..., 2])  # noqa: E731
    rings = [
        (-0.13, 0.090, 0.085, 0.0), (-0.09, 0.158, 0.120, 0.0), (-0.01, 0.163, 0.122, 0.0), (0.06, 0.142, 0.106, 0.0), (0.13, 0.126, 0.094, 0.004),
        (0.20, 0.135, 0.098, 0.006), (0.28, 0.152, 0.108, 0.004), (0.355, 0.160, 0.110, 0.0), (0.42, 0.157, 0.100, -0.006), (0.465, 0.134, 0.084, -0.012),
        (0.50, 0.074, 0.062, -0.006), (0.55, 0.054, 0.056, 0.002), (0.62, 0.050, 0.052, 0.008),
    ]

    def chest(q, n):
        x, y, z = q.T
        c = flesh(q * k, n, SKIN)
        # Breast, collar bones, the line down the middle, the ribs' edge and the navel; behind, the spine and the shoulder blades.
        ahead = y > 0
        line = lambda d, w: np.exp(-((d / w) ** 2))  # noqa: E731
        dark = 0.45 * line(z - 0.315 + 0.5 * (np.abs(x) - 0.07) ** 2 * 8, 0.010) * smooth(np.abs(x), 0.135, 0.10) * smooth(np.abs(x), 0.008, 0.03)
        dark += 0.32 * line(x, 0.008) * (z < 0.45) + 0.4 * line(z - 0.452 - 0.12 * np.abs(x), 0.007) * (np.abs(x) > 0.02)
        dark += 0.22 * line(z - 0.215 - 0.35 * np.abs(x), 0.010) + 0.6 * line(np.hypot(x, z - 0.125), 0.010)
        rear = 0.5 * line(x, 0.010) * (z < 0.46) + 0.3 * line(np.abs(x) - 0.075 - 0.25 * (z - 0.33), 0.012) * smooth(np.abs(z - 0.33), 0.08, 0.05)
        c = mix(c, DARK_SKIN * 0.82, np.where(ahead, dark, rear))
        c = mix(c, SKIN * 1.16, 0.35 * ahead * np.exp(-(((np.abs(x) - 0.07) / 0.04) ** 2 + ((z - 0.36) / 0.035) ** 2)))
        on = edge(q)
        cloth = folds(q * k, [0.55, 0.0, 0.83], COTTON, 0.8)
        cloth = np.where((np.abs(on - 0.0135) < 0.0075)[:, None], MADDER * 1.12, cloth)
        c = mix(c, DARK_SKIN * 0.7, 0.75 * smooth(on, -0.02, -0.002))
        c = np.where((on > 0)[:, None], cloth, c)
        # The waist cloth, rolled at the top.
        w = low(q)
        c = np.where((w > -0.012)[:, None], folds(q * k, [1, 0.2, 0.25], COTTON * 0.97, 0.7, 64), c)
        c = np.where((np.abs(w + 0.002) < 0.013)[:, None], folds(q * k, [0.3, 0.3, 1], MADDER * 1.05, 0.35, 65), c)
        # A necklace of dark beads.
        ring = np.abs(z - 0.462 + 0.55 * np.clip(y, 0, 1) + 0.0 * x)
        return np.where(((ring < 0.007) & (on < 0) & (z > 0.40))[:, None], rgb(92, 40, 30), c)

    def bulge(rows, turns):
        a = turns * 2 * np.pi
        z = np.interp(rows, np.linspace(0, 1, len(rings)), [r[0] for r in rings])
        x = np.cos(a) * np.interp(z, [r[0] for r in rings], [r[1] for r in rings])
        breast = 0.075 * np.exp(-(((np.abs(x) - 0.075) / 0.045) ** 2 + ((z - 0.35) / 0.05) ** 2))
        over = smooth(0.255 + x * 1.55 - z, -0.01, 0.02) * (z > 0.05) * (z < 0.47)
        return 1 + breast + 0.075 * over + 0.06 * smooth(z, 0.075, 0.045)

    trunk(b, "mahout.chest", who, rings, chest, (((0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 12), 12), ((1, 2, 3, 4, 7, 8, 9, 10, 12), 8), ((1, 4, 7, 9, 12), 7)), (150, 132), bulge)
    # Where the cloth goes over his left shoulder it covers the top of the arm.
    def right_arm(u, y, p, n):
        c = flesh(p, n, SKIN)
        c = mix(c, DARK_SKIN * 0.85, 0.35 * np.exp(-(((u - 0.17) / 0.03) ** 2)) + 0.25 * np.exp(-(((u - 0.53) / 0.02) ** 2)))
        c = mix(c, SKIN * 1.14, 0.3 * np.exp(-(((u - 0.3) / 0.07) ** 2)))
        for at, wide in ((0.27, 0.016), (0.955, 0.013), (0.915, 0.010)):
            c = np.where((np.abs(u - at) < wide)[:, None], GOLD * (0.8 + 0.4 * smooth(np.abs(u - at), wide, 0))[:, None], c)
            c = mix(c, DARK_SKIN * 0.6, 0.5 * np.exp(-(((np.abs(u - at) - wide) / 0.006) ** 2)) * (np.abs(u - at) > wide))
        return c

    def left_arm(u, y, p, n):
        c = right_arm(u, y, p, n)
        return np.where((u < 0.13)[:, None], folds(p, [0.4, 0.7, 0.5], COTTON, 0.8), np.where((np.abs(u - 0.14) < 0.012)[:, None], MADDER * 1.1, c))

    limb(b, "mahout.right", who, "right", 1.06, right_arm)
    limb(b, "mahout.left", who, "left", 1.06, left_arm)
    fist(b, who, SKIN, (110, 52, 28))
    flat_hand(b, who, SKIN)
    onhead = head(b, who, SKIN, (310, 140, 60), 0.24, dict(beard=0.0, chin=4))

    # The turban: a long cloth wound aslant, higher behind, with its end tucked in at the side.
    top = [(0.150, 0.205, 0.235, -0.03), (0.185, 0.262, 0.292, -0.035), (0.245, 0.285, 0.312, -0.045), (0.310, 0.268, 0.292, -0.055), (0.365, 0.205, 0.222, -0.06), (0.395, 0.110, 0.12, -0.065), (0.40, 0.012, 0.012, -0.065)]
    z, wide, deep, ahead = np.array(top).T
    line = onhead(np.stack([0 * z, ahead, z], 1))
    s = 0.355 * k
    turban = Tube(line, wide * s, deep * s, [1, 0, 0], lambda r, t: 1 + 0.035 * np.sin(2 * np.pi * (t * 3 + r * 3.0)) * smooth(r, 0.9, 0.7))

    def wound(x, y, p, n):
        f = np.sin(2 * np.pi * (y * 3 + x * 3.0))
        g = np.sin(2 * np.pi * (y * 9 + x * 9.0) + 3 * noise(p * 1.4, 81))
        c = COTTON * (0.80 + 0.2 * smooth(f, -0.85, 0.1) + 0.05 * g)[:, None]
        return c

    swatch(b, "turban", turban, 84, 64, wound)
    for level, (keep, sides) in enumerate((((0, 1, 2, 3, 4, 6), 10), ((0, 2, 4, 6), 7), ((0, 2, 4, 6), 6))):
        pack_tube(b, level, turban, keep, sides, who + ".head", "turban", light=0.6)

    # His legs lie down each side of the neck. They stay with it.
    seat = np.array(moves.CREW[who]["hips"])
    legs = moves.CREW[who]["legs"]
    for turn in (1, -1):
        hip, knee, ankle, toe = (np.array(q, float) * [turn, 1, 1] for q in ([1.0, 2.3, seat[2] - 0.35], legs["knee"], legs["ankle"], legs["toe"]))
        shares = [(0.0, 0.074, 0.080), (0.3, 0.086, 0.088), (0.62, 0.078, 0.078), (0.88, 0.068, 0.070)]
        shins = [(0.02, 0.066, 0.070), (0.16, 0.064, 0.066), (0.20, 0.047, 0.050), (0.38, 0.050, 0.055), (0.66, 0.036, 0.038), (0.95, 0.029, 0.031)]
        foot = [(0.12, 0.031, 0.036), (0.5, 0.039, 0.028), (0.85, 0.040, 0.019), (1.05, 0.026, 0.011)]
        line = np.array([hip + (knee - hip) * t for t, *_ in shares] + [knee + (ankle - knee) * t for t, *_ in shins] + [ankle + (toe - ankle) * t for t, *_ in foot])
        wide, deep = np.array([r[1:] for r in shares + shins + foot]).T * k * 1.05
        leg = Tube(line, wide, deep, [turn, 0.0, 0.2])

        def cloth(x, y, p, n):
            c = flesh(p, n, SKIN * 0.96)
            c = mix(c, SKIN * 1.2, 0.6 * smooth(x, 0.955, 0.97))
            on = x * 13 < 5.5
            c = np.where(on[:, None], folds(p, [0.2, 0.75, 0.6], COTTON * 0.98, 0.75, 66), c)
            return np.where((np.abs(x * 13 - 5.3) < 0.22)[:, None], MADDER, c)

        swatch(b, "mahout.leg", leg, 128, 48, cloth)
        for level, (keep, sides) in enumerate((((0, 1, 3, 5, 6, 7, 9, 11, 13), 7), ((0, 3, 5, 6, 9, 13), 5), ((0, 3, 5, 9, 13), 4))):
            pack_tube(b, level, leg, keep, sides, "body", "mahout.leg")
    # The front of his waist cloth hangs over the neck between his thighs.
    lap = Tube([(0, 1.0, seat[2] - 0.5), (0, 2.6, seat[2] - 0.2), (0, 4.0, seat[2] - 0.45), (0, 5.0, seat[2] - 0.75)], np.array([0.15, 0.16, 0.13, 0.05]) * k, np.array([0.07, 0.085, 0.06, 0.02]) * k, [1, 0, 0])
    swatch(b, "mahout.lap", lap, 48, 48, lambda x, y, p, n: folds(p, [1, 0.35, 0], COTTON * 0.97, 0.7, 67))
    for level, sides in enumerate((6, 5)):
        pack_tube(b, level, lap, range(4), sides, "body", "mahout.lap")

    # The goad, an ankus: a wooden shaft bound at the grip, with a straight spike and a hook that comes off the side below it.
    a = moves.ARMS[who]["right"]
    grip, way = a["hand"], a["way"]
    out = unit(np.array([0.1, 1.0, 0]) - way * (np.array([0.1, 1.0, 0]) @ way))
    end = grip + way * 0.34 * k
    for level, sides in enumerate((6, 4, 3)):
        swept(b, level, "rod", [grip - way * 0.14 * k, grip + way * 0.1 * k, end], [0.21, 0.23, 0.21], sides, who + ".right.hand")
        swept(b, level, "steel", [end - way * 0.5, end + way * 0.25, end + way * 1.65], [0.33, 0.34, 0.03], sides, who + ".right.hand", gloss=150)
        if level < 2:
            hook = [end + way * q + out * r for q, r in ((0.0, 0.1), (0.35, 0.75), (0.15, 1.45), (-0.55, 1.75), (-1.15, 1.45))]
            swept(b, level, "steel", hook if not level else hook[::2], [0.27, 0.27, 0.23, 0.17, 0.03][:: 1 if not level else 2], (5, 3)[level], who + ".right.hand", gloss=150)


def warrior(b, swept):
    """The soldier: a coat of scales to the hips over a quilted one, short scaled sleeves, bracers, a madder shawl over his left
    shoulder, his hair in a knot under a gold band. He kneels on the cushion with a hand on the rail and a long spear."""
    who = "warrior"
    k = moves.CREW[who]["scale"]
    over = lambda q: (0.315 + q[..., 0] * 1.25 - q[..., 2]) * 0.62  # noqa: E731
    under = lambda q: (0.315 + q[..., 0] * 1.25 - 0.33 - q[..., 2]) * 0.62  # noqa: E731
    rings = [
        (-0.22, 0.205, 0.175, 0.03), (-0.12, 0.190, 0.155, 0.015), (-0.01, 0.170, 0.132, 0.0), (0.06, 0.150, 0.114, 0.0), (0.13, 0.146, 0.110, 0.004),
        (0.20, 0.150, 0.112, 0.006), (0.28, 0.164, 0.120, 0.004), (0.355, 0.172, 0.122, 0.0), (0.42, 0.166, 0.110, -0.006), (0.465, 0.130, 0.090, -0.010),
        (0.505, 0.086, 0.074, -0.006), (0.55, 0.058, 0.060, 0.002), (0.62, 0.052, 0.054, 0.008),
    ]

    def coat(q, n):
        x, y, z = q.T
        turn = np.arctan2(x, y)
        c = scales((0.5 - z) * 16.5, turn * 2.71, IRON * [0.98, 0.97, 0.95])
        # Quilted cloth below the belt, with a wide edge.
        skirt = MADDER * 0.92 * (0.72 + 0.4 * smooth(np.abs((turn * 4.4) % 1 - 0.5), 0.0, 0.3))[:, None]
        skirt = np.where((np.abs(z + 0.185) < 0.022)[:, None], GOLD * 0.95, skirt)
        c = np.where((z < 0.055)[:, None], skirt, c)
        belt = np.abs(z - 0.075) < 0.026
        c = np.where(belt[:, None], rgb(92, 56, 34) * (0.9 + 0.35 * smooth(np.abs(z - 0.075), 0.026, 0.0))[:, None], c)
        c = np.where((belt & (np.abs((turn * 3.2) % 1 - 0.5) < 0.17) & (np.abs(z - 0.075) < 0.015))[:, None], GOLD * 1.05, c)
        c = np.where((z > 0.512)[:, None], flesh(q * k, n, SKIN * 0.95), c)
        c = np.where((np.abs(z - 0.505) < 0.012)[:, None], GOLD, c)
        o, u = over(q), under(q)
        on = (o > 0) & ((u < 0) | (x > 0.1)) & (z > 0.10) & (z < 0.50)
        shawl = folds(q * k, [0.62, 0, 0.78], MADDER * 1.08, 0.75, 90)
        shawl = np.where(((o < 0.020) | ((u > -0.020) & (x < 0.1)))[:, None], GOLD * 0.95, shawl)
        dark = smooth(o, -0.022, 0.0) * (o < 0) + smooth(u, 0.022, 0.0) * (u > 0) * (x < 0.1)
        c = mix(c, c * 0.45, 0.8 * dark * (z > 0.10) * (z < 0.47))
        return np.where(on[:, None], shawl, c)

    def bulge(rows, turns):
        a = turns * 2 * np.pi
        z = np.interp(rows, np.linspace(0, 1, len(rings)), [r[0] for r in rings])
        x = np.cos(a) * np.interp(z, [r[0] for r in rings], [r[1] for r in rings])
        q = np.stack([x, 0 * x, z], -1)
        on = smooth(over(q), -0.01, 0.012) * np.maximum(smooth(under(q), 0.012, -0.01), x > 0.1) * (z > 0.06) * (z < 0.48)
        return 1 + 0.10 * on + 0.04 * np.exp(-(((np.abs(x) - 0.08) / 0.05) ** 2 + ((z - 0.35) / 0.05) ** 2)) + 0.03 * (np.abs(z - 0.075) < 0.03)

    trunk(b, "warrior.coat", who, rings, coat, (((0, 2, 3, 4, 6, 7, 8, 9, 10, 12), 12), ((0, 3, 4, 7, 8, 9, 10, 12), 8), ((0, 3, 7, 9, 12), 7)), (210, 176), bulge, gloss=70)

    def sleeve(u, y, p, n, shawl=False):
        c = scales(u * 11, y * 7, IRON * [0.98, 0.97, 0.95])
        if shawl:
            c = np.where((u < 0.24)[:, None], folds(p, [0.4, 0.7, 0.5], MADDER * 1.08, 0.75, 91), c)
            c = np.where((np.abs(u - 0.245) < 0.017)[:, None], GOLD, c)
        arm = flesh(p, n, SKIN * 0.97)
        # A bracer of iron with gold at both ends.
        brace = IRON * (0.78 + 0.45 * smooth(np.abs(np.sin(y * 4 * np.pi)), 0.0, 0.5))[:, None]
        brace = np.where((np.abs(np.abs(u - 0.83) - 0.095) < 0.018)[:, None], GOLD, brace)
        arm = np.where((np.abs(u - 0.83) < 0.112)[:, None], brace, arm)
        c = np.where((u > 0.40)[:, None], arm, c)
        return np.where(((u > 0.385) & (u < 0.425))[:, None], MADDER * 0.9, c)

    sleeves = (0.013, 5)
    limb(b, "warrior.right", who, "right", 1.10, sleeve, sleeves)
    limb(b, "warrior.left", who, "left", 1.10, lambda *a: sleeve(*a, shawl=True), sleeves)
    fist(b, who, SKIN * 0.97, (110, 52, 28))
    flat_hand(b, who, SKIN * 0.97)
    onhead = head(b, who, SKIN * 0.97, (350, 160, 76), None, dict(beard=1.0, chin=2, band=GOLD * 1.05))
    # The knot of his hair, low on the crown behind.
    knot = Tube(onhead([(0, -0.17, 0.27), (0, -0.23, 0.33), (0, -0.29, 0.39), (0, -0.33, 0.43)]), np.array([0.10, 0.075, 0.115, 0.02]) * 0.355 * k, np.array([0.10, 0.075, 0.105, 0.02]) * 0.355 * k, [1, 0, 0])
    swatch(b, "knot", knot, 40, 24, lambda x, y, p, n: np.where((np.abs(x - 0.33) < 0.09)[:, None], GOLD, HAIR * (1.0 + 0.5 * (np.sin(y * 40 + x * 8) > 0))[:, None]))
    for level, sides in enumerate((7, 5)):
        pack_tube(b, level, knot, range(4), sides, who + ".head", "knot", light=0.5)
    # He kneels: his thighs reach ahead over the cushion.
    hips = np.array(moves.CREW[who]["hips"])
    for turn in (1, -1):
        thigh = Tube([hips + [1.15 * turn, 0.3, -0.7], hips + [1.45 * turn, 2.2, -0.75], hips + [1.7 * turn, 4.0, -0.95], hips + [1.72 * turn, 4.75, -1.25]], np.array([1.15, 1.1, 0.95, 0.62]), np.array([1.05, 0.95, 0.88, 0.6]), [1, 0, 0])
        swatch(b, "thigh", thigh, 48, 40, lambda x, y, p, n: folds(p, [0.3, 1, 0.2], COTTON * 0.9, 0.8, 92))
        for level, sides in enumerate((6, 5)):
            pack_tube(b, level, thigh, range(4), sides, "howdah", "thigh")

    # His spear stands on the howdah's floor beside him.
    a = moves.ARMS[who]["right"]
    way, hand = a["way"], a["hand"]
    foot = hand - way * ((hand[2] - moves.CREW["spear"]["foot"]) / way[2])
    top = hand + way * ((moves.CREW["spear"]["top"] - hand[2]) / way[2])
    neck = top - way * 3.0
    for level, sides in enumerate((6, 4, 3)):
        swept(b, level, "rod", [foot, (foot + neck) / 2, neck], 0.23, sides, who + ".right.hand")
        swept(b, level, "gilt", [neck - way * 0.9, neck + way * 0.2], 0.36, sides, who + ".right.hand", gloss=110)
        swept(b, level, "steel", [neck, neck + way * 0.9, top], [0.2, 0.72, 0.03], (6, 4, 4)[level], who + ".right.hand", flat=0.45, gloss=150)
