"""Build the 3D map's stone bridges. Run from the repository root with Python, NumPy and Pillow.

One low arch over a narrow river and two over a wide one. The walls are pale and thick, and the deck between them is
paved in stone darker than any road, so that a crossing shows from far off. At both ends the deck takes the colour of the
land it lies on, so the road runs on to it without a seam. Everything is worked out from numbers: no picture, model or
scan goes in. Lengths are map units: x along the road, y across it, z up from the bank.
"""

import hashlib
import json
from pathlib import Path

import numpy as np
from PIL import Image

PACK = Path("assets/tabletop/bridge")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
SPANS = [4.4, 5.4, 6.4, 7.6, 12.3]  # the widest water each bridge crosses (`SPANS` in bridges.rs)
SIZE = 512
STONE, PAVING, CAP = (0, 256), (256, 384), (384, 512)  # rows of the sheet
UNITS = 8.0  # the sheet is this wide on the map
INNER, WALL = 2.45, 0.95  # half the road's width, and the thickness of a parapet
FOOT = -1.7


def noise(rng, h, w, rows, cols):
    """Smooth noise that repeats from side to side, about -1 to 1."""
    seeds = rng.uniform(-1, 1, (rows + 1, cols))
    y, x = np.meshgrid(np.arange(h) * rows / h, np.arange(w) * cols / w, indexing="ij")
    r, c = y.astype(int), x.astype(int)
    s, t = (f * f * (3 - 2 * f) for f in (y - r, x - c))
    at = lambda a, b: seeds[np.minimum(r + a, rows), (c + b) % cols]
    return (at(0, 0) * (1 - t) + at(0, 1) * t) * (1 - s) + (at(1, 0) * (1 - t) + at(1, 1) * t) * s


def masonry(rng, h, courses, wide, low, high, dark=(92, 86, 75)):
    """Courses of rough blocks in weathered grey and buff, with dark joints."""
    y, x = np.meshgrid(np.arange(h), np.arange(SIZE), indexing="ij")
    y = y + 2.2 * noise(rng, h, SIZE, 9, 14)
    x = x + 2.2 * noise(rng, h, SIZE, 14, 9)
    tall = h / courses
    row = np.clip((y / tall).astype(int), 0, courses - 1)
    out = np.zeros((h, SIZE, 3))
    gap = np.minimum(y - row * tall, (row + 1) * tall - y)
    tone = np.zeros((h, SIZE))
    for r in range(courses):
        cuts = np.linspace(0, SIZE, wide + 1)[:-1] + rng.uniform(-0.26, 0.26, wide) * SIZE / wide + (r % 2) * SIZE / wide / 2
        cuts = np.sort(cuts % SIZE)
        here = row == r
        k = np.searchsorted(cuts, x[here] % SIZE) % wide
        off = np.abs((x[here][:, None] - cuts[None] + SIZE / 2) % SIZE - SIZE / 2).min(1)
        gap[here] = np.minimum(gap[here], off)
        tone[here] = rng.uniform(0, 1, wide)[k]
    out[:] = np.array(low) + (np.array(high) - np.array(low)) * tone[..., None]
    out *= (1 + 0.07 * noise(rng, h, SIZE, 12, 24) + 0.05 * noise(rng, h, SIZE, 40, 60))[..., None]
    joint = np.clip((3.2 - gap) / 2.4, 0, 1)[..., None]
    # The upper edge of a block catches the light.
    lit = np.clip(1 - np.abs(y - row * tall - 5) / 3, 0, 1)[..., None] * (1 - joint)
    return (out * (1 + 0.09 * lit)) * (1 - joint) + np.array(dark) * joint


def sheet():
    rng = np.random.default_rng(3479)
    im = np.zeros((SIZE, SIZE, 3))
    stone = masonry(rng, 256, 7, 11, (160, 153, 138), (198, 190, 171))
    # Damp and moss toward the water.
    damp = np.clip((np.arange(256) - 150) / 100, 0, 1)[:, None, None] * (0.75 + 0.25 * noise(rng, 256, SIZE, 6, 20))[..., None]
    im[slice(*STONE)] = stone * (1 - damp) + stone * np.array([0.62, 0.68, 0.56]) * damp
    im[slice(*PAVING)] = masonry(rng, 128, 6, 12, (118, 112, 99), (146, 138, 122), (88, 82, 71))
    im[slice(*CAP)] = masonry(rng, 128, 1, 11, (218, 212, 197), (238, 232, 217), (166, 158, 141))
    return Image.fromarray(np.clip(im, 0, 255).astype(np.uint8))


class Mesh:
    def __init__(self):
        self.corners, self.indices, self.known = [], [], {}

    def quad(self, p, uv, rows, normals=None, land=(0, 0, 0, 0), sky=(1, 1, 1, 1)):
        """Four corners in order round the face. `uv`: units along the sheet, then the share of its rows from the top."""
        p = np.array(p, float)
        flat = np.cross(p[2] - p[0], p[3] - p[1])
        size = np.linalg.norm(flat)
        if size < 1e-6:
            return
        flat = flat / size
        face = np.array(normals[0], float) if normals is not None else flat
        # The board wants the cross product of a triangle to point inward. Where two corners fall together only one is left.
        tris = ((0, 2, 1), (0, 3, 2)) if flat @ face > 0 else ((0, 1, 2), (0, 2, 3))
        tris = [t for t in tris if np.linalg.norm(np.cross(p[t[1]] - p[t[0]], p[t[2]] - p[t[0]])) > 1e-6]
        base = int(min(u for u, _ in uv) // UNITS) * UNITS
        ids = {}
        for i in sorted({k for t in tris for k in t}):
            n = np.array(normals[i], float) if normals is not None else flat
            n = n / np.linalg.norm(n)
            u = np.clip((uv[i][0] - base) / UNITS, 0, 1)
            v = (rows[0] + 2 + np.clip(uv[i][1], 0, 1) * (rows[1] - rows[0] - 4)) / SIZE
            # Faces that meet smoothly share their corners.
            corner = (tuple(round(float(c), 4) for c in p[i]), (*(int(round(c * 127)) for c in n), round(127 * sky[i])),
                      (round(u * 65535), round(v * 65535)), (0, 0, round(255 * land[i]), 0))
            if corner not in self.known:
                self.known[corner] = len(self.corners)
                self.corners.append(corner)
            ids[i] = self.known[corner]
        self.indices += [ids[k] for t in tris for k in t]


def bridge(span, fine):
    m = Mesh()
    ramp = 3.3
    end = span / 2 + ramp
    two = span > 9
    crown = 1.75 if two else 1.55
    deck = lambda x: -0.12 + (crown + 0.12) * np.cos(np.pi / 2 * np.clip(x / end, -1, 1)) ** 2
    slope = lambda x: -(crown + 0.12) * np.pi / 2 / end * np.sin(np.pi * np.clip(x / end, -1, 1))
    # A parapet stands straight over the water, then opens out and sinks into the bank, so the road runs in between.
    away = lambda x: np.clip((abs(x) - (end - 2.4)) / 2.4, 0, 1)
    inner = lambda x: INNER + 0.75 * away(x) ** 1.6
    tall = lambda x: 1.0 * (1 - away(x) ** 1.5) - 0.1 * away(x)
    if two:
        arches = [(-span / 4 - 0.1, span / 4 - 0.75), (span / 4 + 0.1, span / 4 - 0.75)]
    else:
        arches = [(0.0, span / 2 - 0.15)]
    rise = lambda c: deck(c) - 0.42

    def under(x):
        for c, r in arches:
            if abs(x - c) <= r + 1e-9:
                return -1.0 + (rise(c) + 1.0) * np.sqrt(max(0, 1 - ((x - c) / r) ** 2))
        return FOOT

    step = 1.0 if fine else 2.0
    xs = list(np.arange(np.ceil(-end / step), end / step) * step) + [-end, end]
    turns = 10 if fine else 6
    for c, r in arches:
        xs += [c - r * np.cos(np.pi * k / turns) for k in range(turns + 1)]
    xs = sorted(xs)
    xs = [x for i, x in enumerate(xs) if i == 0 or x - xs[i - 1] > 0.04 or any(abs(abs(x - c) - r) < 1e-6 for c, r in arches)]
    share = lambda z: (2.6 - z) / 4.3  # the height on the sheet
    fade = lambda x: float(np.clip((abs(x) - (end - 2.1)) / 1.8, 0, 1)) ** 0.8
    for a, b in zip(xs, xs[1:]):
        if b - a < 1e-6:
            continue
        mid = (a + b) / 2
        open_ = any(abs(mid - c) < r for c, r in arches)
        za, zb = deck(a), deck(b)
        ia, ib = inner(a), inner(b)
        ta, tb = za + tall(a), zb + tall(b)
        up = [(-slope(x), 0, 1) for x in (a, a, b, b)]
        # The deck, in halves so that it opens out evenly.
        for s in (-1, 1):
            m.quad([(a, 0, za), (a, s * ia, za), (b, s * ib, zb), (b, 0, zb)],
                   [(a + 40, 0.5), (a + 40, 0.5 + 0.5 * s), (b + 40, 0.5 + 0.5 * s), (b + 40, 0.5)], PAVING, up,
                   (fade(a), fade(a), fade(b), fade(b)), (1, 0.8, 0.8, 1))
        for s in (-1, 1):
            oa, ob = ia + WALL, ib + WALL
            lip = 0.09 if fine else 0
            # The inner face ends where the wall sinks under the deck.
            ha, hb = max(ta, za), max(tb, zb)
            m.quad([(a, s * ia, za), (a, s * ia, ha), (b, s * ib, hb), (b, s * ib, zb)],
                   [(a + 40, share(za)), (a + 40, share(ha)), (b + 40, share(hb)), (b + 40, share(zb))], STONE,
                   [(0, -s, 0)] * 4, sky=(0.6, 0.95, 0.95, 0.6))
            m.quad([(a, s * (ia - lip), ta), (a, s * (oa + lip), ta), (b, s * (ob + lip), tb), (b, s * (ib - lip), tb)],
                   [(a + 40, 0.1), (a + 40, 0.9), (b + 40, 0.9), (b + 40, 0.1)], CAP, up)
            # The outer face, down to the arch or into the bank.
            la = under(a + 1e-6) if open_ else FOOT
            lb = under(b - 1e-6) if open_ else FOOT
            face = [(0, s, 0)] * 4
            band = 0.34 if fine and open_ else 0
            m.quad([(a, s * oa, min(la + band, ta)), (a, s * oa, ta), (b, s * ob, tb), (b, s * ob, min(lb + band, tb))],
                   [(a + 40, share(la + band)), (a + 40, share(ta)), (b + 40, share(tb)), (b + 40, share(lb + band))], STONE, face,
                   sky=(0.75, 1, 1, 0.75))
            if band:
                # The ring of paler stones round the arch stands a little proud.
                pa, pb = s * (oa + 0.07), s * (ob + 0.07)
                m.quad([(a, pa, la), (a, pa, la + band), (b, pb, lb + band), (b, pb, lb)],
                       [(2.2 * a + 40, 0.9), (2.2 * a + 40, 0.1), (2.2 * b + 40, 0.1), (2.2 * b + 40, 0.9)], CAP, face, sky=(0.7,) * 4)
        if open_:
            la, lb = under(a + 1e-6), under(b - 1e-6)
            oa, ob = ia + WALL, ib + WALL
            down = np.cross([b - a, 0, lb - la], [0, 1, 0])
            down = down * (-1 if down[2] > 0 else 1)
            m.quad([(a, -oa, la), (a, oa, la), (b, ob, lb), (b, -ob, lb)],
                   [(40, 0.55), (45, 0.55), (45, 0.7), (40, 0.7)], STONE, [down] * 4, sky=(0.22,) * 4)
    # The faces of the piers and abutments inside each arch, down to the bed.
    for c, r in arches:
        for s in (-1, 1):
            x, w = c + s * r, INNER + WALL
            m.quad([(x, -w, FOOT), (x, -w, -1), (x, w, -1), (x, w, FOOT)], [(40, 1), (40, 0.8), (45, 0.8), (45, 1)], STONE,
                   [(-s, 0, 0)] * 4, sky=(0.3,) * 4)
    # The ends of the parapets.
    for x in (-end, end):
        for s in (-1, 1):
            i, z = inner(x), deck(x)
            m.quad([(x, s * i, FOOT), (x, s * i, z + tall(x)), (x, s * (i + WALL), z + tall(x)), (x, s * (i + WALL), FOOT)],
                   [(40, 1), (40, 0.5), (40.5, 0.5), (40.5, 1)], STONE, [(np.sign(x), 0, 0)] * 4)
    if two:
        # The pier parts the water with a sharp edge up and down stream.
        w, half = INNER + WALL, 0.72
        for s in (-1, 1):
            tip = (0, s * (w + 1.15))
            for side in (-1, 1):
                foot = (side * half, s * w)
                n = (side * 1.15, s * half, 0)
                m.quad([(*foot, FOOT), (*foot, 0.55), (*tip, 0.2), (*tip, FOOT)], [(40, 1), (40, 0.5), (41.4, 0.55), (41.4, 1)], STONE, [n] * 4)
                m.quad([(*foot, 0.55), (0, s * w, 0.95), (*tip, 0.2), (*tip, 0.2)], [(40, 0.1), (40.7, 0.1), (41, 0.9), (41, 0.9)], CAP,
                       [(side * 0.3, s * 0.45, 1)] * 4)
    return m


def main():
    corners, indices, models = [], [], {}
    for i, span in enumerate(SPANS):
        levels = []
        reach = high = 0
        for fine in (True, False):
            m = bridge(span, fine)
            levels.append({"corners": [len(corners), len(m.corners)], "indices": [len(indices), len(m.indices)]})
            corners += m.corners
            indices += m.indices
            p = np.array([c[0] for c in m.corners])
            reach = max(reach, float(np.hypot(p[:, 0], p[:, 1]).max()))
            high = max(high, float(p[:, 2].max()))
        models[f"bridge{i}"] = {"high": round(high, 3), "levels": levels, "radius": round(reach, 3)}
    mesh = np.zeros(len(corners), CORNER)
    for k, (p, n, uv, extra) in enumerate(corners):
        mesh[k] = (p, n, uv, extra)
    PACK.mkdir(parents=True, exist_ok=True)
    (PACK / "mesh.v").write_bytes(mesh.tobytes())
    (PACK / "mesh.i").write_bytes(np.array(indices, "<u2").tobytes())
    sheet().save(PACK / "paint.webp", quality=88, method=6)
    names = ["mesh.i", "mesh.v", "paint.webp"]
    listed = {
        "format": 1,
        "models": models,
        "paint": {"quality": 88, "size": [SIZE, SIZE]},
        "sha256": {n: hashlib.sha256((PACK / n).read_bytes()).hexdigest() for n in names},
    }
    (PACK / "manifest.json").write_text(json.dumps(listed, sort_keys=True))
    print({n: (PACK / n).stat().st_size for n in names}, {k: (v["high"], v["radius"], v["levels"][0]["indices"][1] // 3) for k, v in models.items()})


if __name__ == "__main__":
    main()
