"""Rework the original Hunter-Killer pack. Run from the repository root with Python and NumPy.

The original generator is unavailable. Read the shipped source from Git so a second
run cannot apply the changes twice. The original paint, rig and clips stay in place.
"""

import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np

SOURCE = "db42803e11116f4ed74a2ba2ae29102f2fbd2680"
PACK = Path("assets/tabletop/unit-walker")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
SHEET = np.array([768, 512])

# The metal is painted in squares of 64 pixels, eight to a row, numbered from the
# top left. Each square is one tone, and the original gives each tone one job.
CHARCOAL, STEEL, SHADE = 1, 11, 3
# How far up a plate must face for each square, darkest first.
PLATES = ((-1, 7), (0.1, 9), (0.4, 12), (0.8, 18))
EDGE, BRIGHT = 28, 31
# How far each finish shines, of 255.
GLOSS = {"plate": 60, "edge": 95, "joint": 120}


def source(name):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{PACK}/{name}"])


def groups(n, faces):
    """Number the corners by the piece they belong to, following the faces."""
    of = np.arange(n)
    while True:
        low = of[faces].min(1)
        new = of.copy()
        for k in range(3):
            np.minimum.at(new, faces[:, k], low)
        if (new == of).all():
            return of
        of = new


def tone(v):
    return (v["uv"] / 65535 * SHEET // 64).astype(int) @ [1, 8]


def paint(v, to, gloss):
    """Move corners to another square and keep their place inside it."""
    now = v["uv"] / 65535 * SHEET
    to = np.broadcast_to(to, len(v))
    v["uv"] = np.rint((now % 64 + np.stack([to % 8, to // 8], 1) * 64) / SHEET * 65535)
    v["extra"][:, 1] = gloss


def pivot(middle, axis, radius, half, sides):
    """A drum on its axle: a thin worn rim, a dark cap and a bolt at each end."""
    up = np.array([0, 0, 1.0])
    side = np.cross(axis, up)
    a = np.arange(sides + 1) * (2 * np.pi / sides) + np.pi / sides
    round_ = np.cos(a)[:, None] * side + np.sin(a)[:, None] * up
    # Along the axle and out from it, as shares, then the tone and the open sky.
    end = [
        (0.86, 1.00, None, 0),
        (0.95, 0.94, EDGE, 120),
        (0.95, 0.84, EDGE, 120),
        (0.88, 0.80, CHARCOAL, 60),
        (0.94, 0.30, CHARCOAL + 2, 100),
        (1.00, 0.26, STEEL, 110),
        (1.00, 0.00, STEEL, 125),
    ]
    if sides < 12:
        end = [*end[:3], (0.94, 0.0, CHARCOAL + 2, 100)]
    bands = [(1, (-0.86, 1), (0.86, 1), CHARCOAL + 1, 90)]
    for sign in (-1, 1):
        for (x0, r0, *_), (x1, r1, to, sky) in zip(end, end[1:]):
            bands.append((sign, (sign * x0, r0), (sign * x1, r1), to, sky))
    verts, faces = [], []
    for sign, (x0, r0), (x1, r1), to, sky in bands:
        v = np.zeros((2, sides + 1), CORNER)
        for row, x, r in zip(v, (x0, x1), (r0, r1)):
            row["p"] = middle + axis * x * half + round_ * r * radius
        # Square to the profile, which runs from the drum's side in to its axle.
        n = sign * ((r0 - r1) * radius * axis + (x1 - x0) * half * round_)
        v["n"][:, :, :3] = np.rint(127 * n / np.linalg.norm(n, axis=1, keepdims=True))
        v["n"][:, :, 3] = sky
        spin = np.linspace(8, 56, sides + 1)
        for row, across in zip(v, (22, 42)):
            row["uv"] = np.rint(
                (np.stack([spin + to % 8 * 64, np.full(sides + 1, across + to // 8 * 64)], 1))
                / SHEET
                * 65535
            )
        v["extra"][:, :, 1] = GLOSS["edge" if to == EDGE else "joint"]
        j = np.arange(sides)
        w = sides + 1
        f = np.stack([j, j + 1, j + w, j + 1, j + w + 1, j + w], 1).reshape(-1, 3)
        v = v.ravel()
        if r1 == 0:
            v, f = v[:-1], f[::2]  # a fan
        f = facing(v, f)
        faces.append(f + sum(map(len, verts)))
        verts.append(v)
    return np.concatenate(verts), np.vstack(faces)


def facing(v, f):
    """Clockwise front faces, like the source pack's."""
    p = v["p"][f]
    out = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    against = (out * v["n"][f][:, :, :3].sum(1)).sum(1) > 0
    f[against] = f[against][:, ::-1]
    return f


def rebuild(v, faces, near):
    _, spot = np.unique(np.round(v["p"], 3), axis=0, return_inverse=True)
    part = groups(spot.max() + 1, spot.ravel()[faces])[spot.ravel()]
    was = tone(v)
    metal = v["uv"][:, 0] < 65535 * 512 // 768  # the rest is the stone base
    p, n = v["p"], v["n"][:, :3] / 127
    # The highest corner of the flat piece each corner belongs to.
    flat = groups(len(v), faces)
    top = np.full(len(v), -np.inf)
    np.maximum.at(top, flat, p[:, 2])

    # Repaint by job: dark olive plates, tan where a narrow bevel would wear, and
    # charcoal wherever something turns or slides.
    tri = p[faces]
    sides = np.linalg.norm(tri - np.roll(tri, 1, 1), axis=2)
    area = np.linalg.norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1)
    width = np.zeros(len(v))
    np.maximum.at(width, flat[faces[:, 0]], area / sides.max(1))
    top, width = top[flat], width[flat]
    # Plates lighten as they turn to the sky, as the painting's do.
    sky = np.zeros(len(v))
    np.add.at(sky, flat, n[:, 2])
    sky = (sky / np.maximum(np.bincount(flat, minlength=len(v)), 1))[flat]
    bevel = metal & (was >= 28)
    plate = metal & (was >= 16) & (was < 28) | bevel & (width >= 0.95)
    paint_at(v, metal & (was >= 7) & (was < 13), SHADE, "plate")
    for steepest, to in PLATES:
        paint_at(v, plate & (sky >= steepest), to, "plate")
    paint_at(v, bevel & (width < 0.95), EDGE, "edge")
    paint_at(v, metal & ((was < 4) | (was >= 13) & (was < 16)), CHARCOAL, "joint")

    keep = np.ones(len(v), bool)
    added = []
    for one in np.unique(part[metal]):
        c = part == one
        lo, hi = p[c].min(0), p[c].max(0)
        middle, size = (lo + hi) / 2, hi - lo
        out = np.hypot(*middle[:2])
        hip = 3.8 < size[2] < 4.1 and out > 8
        knee = 2.5 < size[2] < 2.7 and size[0] > 4.2 and out > 13
        if hip or knee:
            # Both turn about a level axle square to the leg.
            level = n[c & (np.abs(v["n"][:, 2]) < 2)][:, :2]
            axis = np.append(np.linalg.eigh(level.T @ level)[1][:, 1], 0)
            along = (p[c] - middle) @ axis
            keep[c] = False
            middle = middle + axis * (along.min() + along.max()) / 2
            radius = size[2] / 2 * (1.04 if hip else 1.12)
            added.append(pivot(middle, axis, radius, np.ptp(along) / 2 * 1.12, 12 if near else 8))
        # Vent slats, hooks and toe blocks stand out from the dark behind them.
        if (was[c] == 14).all():
            paint_at(v, c, STEEL, "joint")
        # The cuff of the shin, just above the foot.
        if 4.1 < lo[2] < 4.4 and 8.3 < hi[2] < 8.6:
            low = c & (was >= 9) & (was < 18) & (top < 5.5)
            paint_at(v, low, CHARCOAL + 1, "joint")

    # The sensor under the gun: carry its front half forward and give it a black
    # face, a steel frame and bright lens rings.
    ahead = np.array([0.28, 0.96, 0])
    box = np.zeros(len(v), bool)
    for one in np.unique(part[metal]):
        c = part == one
        lo, hi = p[c].min(0), p[c].max(0)
        box |= c & (17.4 < lo[2]) & (hi[2] < 19.12) & (1.0 < lo[1])
    glass = np.isin(part, [k for k in np.unique(part[box]) if np.isin(was[part == k], (4, 5, 6)).any()])
    front = box & (n @ ahead > 0.95) & ~glass
    paint_at(v, box & ~glass & (was < 28), STEEL, "plate")
    paint_at(v, front & (was < 28), CHARCOAL, "joint")
    paint_at(v, glass & (n @ ahead > 0.95) & (was < 4), BRIGHT, "edge")
    v["p"][box & (p @ ahead > 3.2) | glass] += ahead * 1.3

    squares = tone(v)[faces[metal[faces[:, 0]]]]
    assert (squares == squares[:, :1]).all(), "a face runs across two squares of the paint"
    faces = np.cumsum(keep)[faces[keep[faces].all(1)]] - 1
    v = v[keep]
    for piece, f in added:
        faces = np.vstack([faces, f + len(v)])
        v = np.concatenate([v, piece])
    return v, faces.astype("<u2")


def paint_at(v, chosen, to, finish):
    some = v[chosen]
    paint(some, to, GLOSS[finish])
    v[chosen] = some


def main():
    manifest = json.loads(source("manifest.json"))
    corners = np.frombuffer(source("mesh.v"), CORNER)
    indices = np.frombuffer(source("mesh.i"), "<u2")
    out = {name: bytearray() for name in ("mesh.v", "mesh.i", "skin.v")}
    for level in manifest["models"]["walker"]["levels"]:
        a, n = level["corners"]
        b, m = level["indices"]
        v, f = rebuild(corners[a : a + n].copy(), indices[b : b + m].reshape(-1, 3).astype(int), a == 0)
        # The stone holds still. All the metal follows the one moving bone.
        skin = np.zeros((len(v), 8), "u1")
        skin[:, 0] = v["uv"][:, 0] < 65535 * 512 // 768
        skin[:, 4] = 255
        level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(v)]
        level["indices"] = [len(out["mesh.i"]) // 2, f.size]
        for name, data in zip(out, (v, f, skin)):
            out[name].extend(data.tobytes())
    for name, data in out.items():
        (PACK / name).write_bytes(data)
        manifest["sha256"][name] = hashlib.sha256(data).hexdigest()
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
