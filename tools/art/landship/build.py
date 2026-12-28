"""Repaint the 3D Early Tank. Run from the repository root with Python, NumPy and Pillow.

The original generator is unavailable. Read the shipped pack from Git, so that a second
run cannot apply the changes twice. The rig and the clips stay as they were, and so does
the shape, but for the cab, whose walls now lean inward (`taper`). The paint changes, and
where the large plates and the track shoes take it from.
"""

import hashlib
import io
import json
from pathlib import Path
import subprocess

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SOURCE = "b81fb02a9fc1f087aa7538ebedfff2d80e870a5d"
PACK = Path("assets/tabletop/unit-landship")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
SIZE = (768, 512)
CELL = 64
FINE = 4  # The plates are painted at this many times their size, then reduced.

HULL = (152, 129, 93)
SEAM = (30, 26, 21)
MUD = (92, 68, 50)
DRY = (150, 116, 86)
RUST = (118, 72, 50)
STUD = (176, 160, 118)
WORN = (156, 138, 118)

# The flat colour of each swatch (row, column) in use, in the order the first builder laid them.
SWATCHES = {
    (0, 0): (37, 32, 28),  # engine deck
    (0, 1): (37, 30, 27),  # track run, under the shoes
    (0, 2): (42, 34, 30),  # track run, sides
    (0, 3): (58, 47, 37),  # under the sponsons
    (0, 4): (67, 61, 58),  # gun mounts
    (0, 5): (78, 72, 69),  # gun rings
    (0, 6): (66, 58, 41),  # straps
    (0, 7): (98, 71, 58),  # exhaust pipes
    (1, 0): (82, 75, 70),  # gun barrels, dark side to light
    (1, 1): (87, 80, 75),
    (1, 2): (56, 45, 36),
    (1, 4): (95, 86, 80),
    (1, 5): (58, 47, 37),
    (1, 6): (97, 89, 83),
    (2, 0): (101, 93, 85),
    (2, 1): (99, 91, 84),
    (2, 3): (74, 66, 47),  # roof edges
    (2, 4): (133, 113, 80),
    (2, 5): HULL,
    (2, 6): HULL,
    (2, 7): HULL,
    (3, 0): (170, 147, 107),  # corners of the cab and the sponsons
    (3, 1): (160, 144, 126),  # worn grips on the shoes
    (3, 2): (117, 99, 71),
    (3, 3): (138, 117, 84),
    (3, 4): (152, 130, 94),
    (3, 5): (163, 139, 101),
    (3, 6): (172, 149, 109),  # rivets
    (3, 7): (165, 141, 104),
}
SHOES = {(1, 3): (54, 43, 37), (1, 7): (61, 48, 41), (2, 2): (67, 53, 45)}


def source(name):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{PACK}/{name}"])


def noise(rng, w, h, cell):
    """Soft blotches about `cell` pixels wide, from -1 to 1."""
    grid = rng.uniform(-1, 1, (h // cell + 3, w // cell + 3)).astype("f4")
    big = Image.fromarray(grid).resize((grid.shape[1] * cell, grid.shape[0] * cell), Image.BICUBIC)
    return np.asarray(big)[cell : cell + h, cell : cell + w]


def mix(paint, colour, share):
    share = np.clip(share, 0, 1)[..., None]
    return paint * (1 - share) + np.array(colour) * share


def brushed(rng, w, h, colour, unit=1):
    """Uneven paint over metal, with a little rust and few chips."""
    paint = np.full((h, w, 3), colour, "f4")
    tone = 0.10 * noise(rng, w, h, 14 * unit) + 0.07 * noise(rng, w, h, 5 * unit)
    paint *= 1 + tone[..., None]
    paint = mix(paint, RUST, 0.8 * noise(rng, w, h, 9 * unit) - 0.3)
    chips = noise(rng, w, h, 3 * unit) + 0.6 * noise(rng, w, h, 11 * unit)
    return mix(paint, DRY, 3 * (chips - 1.05))


class Plate:
    """One flat side of the tank, painted in its own units: `a` runs right and `b` up."""

    def __init__(self, seed, a, b, scale):
        self.a, self.b, self.k = a, b, scale * FINE
        self.w, self.h = (round((hi - lo) * self.k) for lo, hi in (a, b))
        self.rng = np.random.default_rng(seed)
        self.paint = brushed(self.rng, self.w, self.h, HULL, FINE)
        self.lines = Image.new("L", (self.w, self.h))
        self.studs = Image.new("L", (self.w, self.h))
        self.runs = Image.new("L", (self.w, self.h))

    def at(self, a, b):
        return (a - self.a[0]) * self.k, (self.b[1] - b) * self.k

    def seam(self, *points):
        """A joint between two plates, with a row of rivets along each side."""
        ImageDraw.Draw(self.lines).line([self.at(*p) for p in points], 255, round(0.17 * self.k))
        for p, q in zip(np.array(points, float), np.array(points[1:], float)):
            along = q - p
            far = np.hypot(*along)
            off = np.array([-along[1], along[0]]) / far * 0.38
            for t in np.arange(0.4, far, 0.85):
                for side in (-1, 1):
                    self.rivet(*(p + along * t / far + side * off))

    def rivet(self, a, b):
        x, y = self.at(a, b)
        r = 0.13 * self.k
        ImageDraw.Draw(self.studs).ellipse((x - r, y - r, x + r, y + r), fill=255)
        if self.rng.random() < 0.3:
            drop = self.rng.uniform(0.6, 2.2) * self.k
            ImageDraw.Draw(self.runs).line((x, y, x, y + drop), 255, round(0.16 * self.k))

    def shadow(self, a, b):
        """The dark round something that stands out from the plate."""
        x0, y1 = self.at(a[0], b[0])
        x1, y0 = self.at(a[1], b[1])
        mask = Image.new("L", (self.w, self.h))
        ImageDraw.Draw(mask).rectangle((x0, y0, x1, y1), fill=255)
        mask = np.asarray(mask.filter(ImageFilter.GaussianBlur(0.5 * self.k)), "f4") / 255
        self.paint = mix(self.paint, SEAM, 0.85 * mask)

    def finish(self, mud=None):
        def soft(image, r):
            return np.asarray(image.filter(ImageFilter.GaussianBlur(r)), "f4") / 255

        p = mix(self.paint, RUST, 0.5 * soft(self.runs, 0.8 * FINE))
        # Grime gathers along the joints.
        p = mix(p, SEAM, 1.1 * soft(self.lines, 2.2 * FINE))
        p = mix(p, SEAM, 0.9 * soft(self.lines, 0.3 * FINE))
        studs = soft(self.studs, 0.25 * FINE)
        p = mix(p, SEAM, 0.75 * np.roll(studs, FINE, 0))
        p = mix(p, STUD, 0.9 * studs)
        if mud:
            a, b = np.meshgrid(
                np.linspace(*self.a, self.w), np.linspace(self.b[1], self.b[0], self.h)
            )
            rough = 0.32 * noise(self.rng, self.w, self.h, 12 * FINE)
            rough = rough + 0.42 * noise(self.rng, self.w, self.h, 4 * FINE)
            cake = np.clip(2.6 * (mud(a, b) + rough), 0, 1)
            clods = noise(self.rng, self.w, self.h, 2 * FINE) * 0.5
            clods = clods + 0.6 * noise(self.rng, self.w, self.h, 5 * FINE)
            p = mix(p, MUD, 0.9 * cake)
            p = mix(p, DRY, cake * 1.5 * (clods - 0.25))
        small = Image.fromarray(np.rint(np.clip(p, 0, 255)).astype("u1"))
        return small.resize((self.w // FINE, self.h // FINE), Image.BOX)


def shoe(rng, colour):
    """One track shoe: a worn grip across it, and shadow where it meets the next."""
    paint = brushed(rng, CELL, CELL, colour)
    along = np.linspace(0, 1, CELL)[:, None] * np.ones(CELL)
    edge = np.minimum(along, 1 - along)
    paint = mix(paint, MUD, 0.9 * noise(rng, CELL, CELL, 13))
    paint = mix(paint, WORN, 1.3 * np.exp(-(((along - 0.68) / 0.09) ** 2)) - 0.4)
    paint = mix(paint, SEAM, 0.55 * np.exp(-(((along - 0.5) / 0.06) ** 2)))
    return mix(paint, SEAM, 1.05 * (1 - edge / 0.16))


# The outline of the hull between the tracks, from under the tail over the roof to under the nose.
OUTLINE = [
    *[(-9.1, 4.8), (-13.2, 6.3), (-14.7, 7.9), (-14.7, 9.7), (-12.9, 11.1), (-4.3, 15.5)],
    *[(-0.9, 16.1), (7.6, 16.1), (10.2, 15.7), (14.4, 14.1), (16.8, 12.8), (17.0, 11.6)],
    *[(16.1, 10.1), (11.1, 4.8)],
]
STEPS = np.r_[0, np.cumsum(np.hypot(*np.diff(OUTLINE, axis=0).T))]


def plates():
    """Every plate with a painting of its own, and its left and top on the sheet."""
    side = Plate(3487, (-15, 17.3), (3.7, 15.9), 11.75)
    side.shadow((-3.9, 6.9), (6.0, 13.0))
    side.seam((-12, 4.6), (-12, 11.2))
    side.seam((-4.4, 6.7), (7.5, 6.7))
    side.seam((1.6, 3.7), (1.6, 6.7))
    side.seam((11.6, 4.2), (11.6, 15))
    side.seam((8.3, 9.2), (11.6, 9.2))
    side.seam((-4.4, 14), (7.5, 14))

    def low(y, z):
        ends = np.clip((np.abs(y - 1) - 9) / 9, 0, 1)
        return 1.25 - 0.3 * (z - 3.9) + 0.75 * ends

    wrap = Plate(3488, (0, STEPS[-1]), (-5.5, 5.5), 7.4)
    for step in np.delete(STEPS, [0, 2, 11, 13]):
        wrap.seam((step, -5.2), (step, 5.2))
    wrap.seam((STEPS[3], 0), (STEPS[5], 0))

    def nose(s, x):
        return 0.55 - 0.11 * np.minimum(s, STEPS[-1] - s)

    cab = Plate(3489, (-5, 5), (2.4, 10.7), 9.6)
    cab.seam((-4.6, 6.6), (4.6, 6.6))
    cab.seam((0, 2.7), (0, 10.3))
    front = Plate(3490, (-4.8, 4.8), (15.2, 19.3), 9.6)
    front.seam((0, 15.4), (0, 19))
    roof = Plate(3491, (-3.6, 6.6), (7.7, 12.7), 9.6)
    roof.seam((1.5, 7.9), (1.5, 12.5))
    wall = Plate(3492, (-3.4, 6.4), (7.3, 13.2), 9.6)
    wall.seam((-1.6, 12.6), (4.7, 12.6))
    wall.seam((-1.6, 8), (4.7, 8))
    return {
        "side": (side, 0, 260, low),
        "wrap": (wrap, 0, 412, nose),
        "cab": (cab, 400, 260, None),
        "front": (front, 400, 346, None),
        "roof": (roof, 400, 392, None),
        "wall": (wall, 400, 446, lambda y, z: 0.2 - 0.3 * (z - 7.4)),
    }


def repaint(sheet, made):
    out = np.asarray(sheet, "f4").copy()
    # Clear of the stone, so that no distant view mixes black into a plate.
    out[4 * CELL :, : 8 * CELL] = HULL
    for (row, col), colour in SWATCHES.items():
        rng = np.random.default_rng([3487, row, col])
        out[row * CELL :][:CELL, col * CELL :][:, :CELL] = brushed(rng, CELL, CELL, colour)
    for (row, col), colour in SHOES.items():
        rng = np.random.default_rng([3487, row, col])
        out[row * CELL :][:CELL, col * CELL :][:, :CELL] = shoe(rng, colour)
    for plate, left, top, mud in made.values():
        image = np.asarray(plate.finish(mud))
        h, w = image.shape[:2]
        assert left + w <= 8 * CELL and top + h <= SIZE[1], (left + w, top + h)
        out[top : top + h, left : left + w] = image
    return Image.fromarray(np.rint(np.clip(out, 0, 255)).astype("u1"))


def place(made, name, a, b):
    plate, left, top, _ = made[name]
    x, y = plate.at(a, b)
    return np.stack([left + x / FINE, top + y / FINE], -1)


def lay(corners, faces, made):
    """Where each corner of each triangle takes its paint. Untouched ones keep their own."""
    p = corners["p"][faces].astype("f8")
    old = corners["uv"][faces] / 65535 * SIZE
    cells = (old // CELL).astype(int)[..., ::-1]
    cell = cells[:, 0]
    n = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    area = np.linalg.norm(n, axis=1) / 2
    n = np.abs(n) / np.maximum(2 * area, 1e-9)[:, None]
    x, y, z = np.moveaxis(p, -1, 0)
    new = old.copy()

    def of(*names):
        return np.any([(cell == name).all(1) for name in names], 0)

    def put(which, name, a, b):
        assert which.any(), name
        new[which] = place(made, name, a[which], b[which])

    outer = (np.abs(x) > 8.55).any(1) & (np.abs(x) > 8.45).all(1) & (np.abs(x) < 8.65).all(1)
    put(of((2, 6), (0, 2)) & outer & (n[:, 0] > 0.95) & (area > 0.5), "side", y, z)
    apart = np.linalg.norm(p[..., None, 1:] - np.array(OUTLINE), axis=-1)
    skin = of((2, 4)) & (np.abs(x) < 5.6).all(1) & (apart.min(-1) < 0.15).all(1)
    # The belly closes the outline, and nobody sees it.
    skin &= ~(z < 4.9).all(1)
    put(skin, "wrap", STEPS[apart.argmin(-1)], x)
    put(of((3, 6)) & (z > 19.4).all(1) & (area > 2), "cab", x, y)
    put(of((2, 5)) & (n[:, 1] > 0.98), "front", x, z)
    put(of((2, 5)) & (n[:, 0] > 0.98), "front", y - 6.6, z)
    put(of((3, 6)) & (np.abs(z - 13.5) < 0.1).all(1) & (area > 2), "roof", y, np.abs(x))
    put(of((2, 7)) & (n[:, 0] > 0.98) & (area > 2), "wall", y, z)

    # The side's painting lies over the swatch of the topmost edges. They share a neighbour's.
    top = of((4, 0))
    new[top] += [5 * CELL, -CELL]

    # A shoe's broad face takes the whole swatch, turned the way the track runs. Its rim is plain.
    shoes = of(*SHOES)
    face = shoes & (n[:, 0] < 0.3) & (area > 1.4) & (np.ptp(x, axis=1) > 2.5)
    corner = cell[:, None, ::-1] * CELL
    new[shoes] = (corner + [32, 52] + 0.06 * (old - corner - 32))[shoes]
    flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    run = np.stack([-flat[:, 2], flat[:, 1]], 1)
    t = np.einsum("nij,nj->ni", p[..., 1:], run)

    def spread(v):
        low = v.min(1, keepdims=True)
        return (v - low) / np.maximum(np.ptp(v, axis=1)[:, None], 1e-9)

    whole = corner + 3 + 58 * np.stack([spread(x), spread(t)], -1)
    new[face] = whole[face]
    return np.rint(new / SIZE * 65535).astype("<u2")


def taper(corners):
    """Lean the cab's walls inward, as on the painting: wider at its foot, narrower at its roof."""
    p = corners["p"]
    cab = (np.abs(p[:, 0]) < 5.2) & (p[:, 2] > 15.25) & (p[:, 1] > 2.3) & (p[:, 1] < 11)
    wide = 1.1 - 0.26 * (p[cab, 2] - 15.3) / 4.1
    p[cab, 0] *= wide
    p[cab, 1] = 6.6 + (p[cab, 1] - 6.6) * wide
    n = corners["n"][cab, :3] / 127.0
    n[:, 2] += 0.27 * (np.abs(n[:, 2]) < 0.5)
    corners["n"][cab, :3] = np.rint(n / np.linalg.norm(n, axis=1, keepdims=True) * 127)


def rebuild(corners, faces, skin, made):
    """Give corners that now need two places on the sheet a copy, and drop the unused."""
    every = corners[faces.ravel()].copy()
    every["uv"] = lay(corners, faces, made).reshape(-1, 2)
    taper(every)
    rows = np.concatenate([every.view("u1").reshape(len(every), -1), skin[faces.ravel()]], 1)
    _, first, back = np.unique(rows, axis=0, return_index=True, return_inverse=True)
    # Keep the first builder's order, which the graphics card reads well.
    order = np.argsort(first)
    rank = np.empty_like(order)
    rank[order] = np.arange(len(order))
    first = first[order]
    return every[first], rank[back.ravel()].astype("<u2"), skin[faces.ravel()][first]


def main():
    manifest = json.loads(source("manifest.json"))
    old = {name: source(name) for name in manifest["sha256"]}
    for name, data in old.items():
        assert hashlib.sha256(data).hexdigest() == manifest["sha256"][name], name
    made = plates()
    corners = np.frombuffer(old["mesh.v"], CORNER)
    indices = np.frombuffer(old["mesh.i"], "<u2")
    skin = np.frombuffer(old["skin.v"], "u1").reshape(-1, 8)
    out = {name: bytearray() for name in ("mesh.v", "mesh.i", "skin.v")}
    for level in manifest["models"]["landship"]["levels"]:
        a, n = level["corners"]
        b, m = level["indices"]
        parts = rebuild(corners[a : a + n], indices[b : b + m].reshape(-1, 3), skin[a : a + n], made)
        level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(parts[0])]
        level["indices"] = [len(out["mesh.i"]) // 2, parts[1].size]
        for name, data in zip(out, parts, strict=True):
            out[name].extend(data.tobytes())
    paint = io.BytesIO()
    sheet = Image.open(io.BytesIO(old["paint.webp"])).convert("RGB")
    repaint(sheet, made).save(paint, "WEBP", quality=manifest["paint"]["quality"], method=6)
    out["paint.webp"] = paint.getvalue()
    for name, data in out.items():
        (PACK / name).write_bytes(data)
        manifest["sha256"][name] = hashlib.sha256(data).hexdigest()
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
