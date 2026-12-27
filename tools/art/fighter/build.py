"""Rework the original Fighter pack. Run from the repository root with Python, NumPy and Pillow.

The original generator is unavailable. Read the shipped source from Git so a second
run cannot apply the changes twice. The stone, stand, guns, propeller, rig and clips
stay in place, and so does every outline except the canopy's. The stand's tip now
follows the aircraft.
"""

import hashlib
import io
import json
from pathlib import Path
import subprocess

import numpy as np
from PIL import Image

SOURCE = "b81fb02a9fc1f087aa7538ebedfff2d80e870a5d"
PACK = Path("assets/tabletop/unit-fighter")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
SHEET = np.array([768, 512])

# Where the new paint lies on the empty part of the sheet, in pixels. Nine pixels
# are one unit of the model, seen from above (PLAN) or from the side.
PX = 9
PLAN = (236, 356)  # the aircraft's middle
SIDE = (436, 356)  # the fuselage, nose down the sheet
FIN = (487, 222)
GLASS = (487, 299)
FRAME = (487, 370)
SEAM = (487, 410)

OLIVE = np.array([126, 120, 80.0])
SILVER = np.array([190, 184, 172.0])


def source(name):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{PACK}/{name}"])


def brushed(shape, seed, cells):
    """Soft brushwork between -1 and 1, stretched along the second axis."""
    out = np.zeros(shape)
    rng = np.random.RandomState(seed)
    for (down, across), share in cells:
        dots = rng.uniform(-1, 1, (shape[0] // down + 3, shape[1] // across + 3))
        y, x = np.arange(shape[0]) / down, np.arange(shape[1]) / across
        i, j = y.astype(int), x.astype(int)
        s, t = y - i, x - j
        s, t = (s * s * (3 - 2 * s))[:, None], t * t * (3 - 2 * t)
        top = dots[i][:, j] * (1 - t) + dots[i][:, j + 1] * t
        low = dots[i + 1][:, j] * (1 - t) + dots[i + 1][:, j + 1] * t
        out += share * (top * (1 - s) + low * s)
    return out


def paint(old):
    """Olive, bare metal and glass on the unused black part. All else stays."""
    sheet = np.asarray(Image.open(io.BytesIO(old)).convert("RGB")).astype(float)
    x0, y0 = 64, 192
    y, x = np.mgrid[y0:512, x0:512] + 0.5
    grain = brushed(x.shape, 3488, [((30, 44), 0.5), ((11, 17), 0.3), ((3, 7), 0.2)])
    new = OLIVE * (1 + 0.2 * grain)[..., None] + np.array([5, 1, -4]) * grain[..., None]

    # Panel lines on the wings and tailplane, fainter than the modelled gaps.
    span, along = (x - PLAN[0]) / PX, (y - PLAN[1]) / PX
    wing = (along > -4) & (along < 7) & (np.abs(span) > 2.4)
    ribs = np.min([np.abs(np.abs(span) - r) for r in (6.3, 9.6, 14.6)], axis=0)
    spar = np.abs(along - 2.9 + 0.03 * np.abs(span))
    spine = np.min([np.abs(along - a) for a in (-9.2, 7.6, 12.6)], axis=0)
    lines = np.where(wing, np.minimum(ribs, spar), np.where(np.abs(span) < 2.4, spine, 9))
    lines = np.where((along < -11) & (np.abs(span) > 1), np.abs(along + 14.0), lines)
    new *= (1 - 0.2 * np.clip(1.4 - lines * PX, 0, 1) * (x < 408))[..., None]

    metal = (x >= 408) & (x < 464)
    grain = brushed(x.shape, 3489, [((40, 16), 0.45), ((9, 12), 0.35), ((3, 5), 0.2)])
    along = (y - SIDE[1]) / PX
    joints = np.min([np.abs(along - a) for a in (-13.5, -9.2, -4.6, 7.6, 10.5)], axis=0)
    shade = (1 + 0.13 * grain) * (1 - 0.2 * np.clip(1.4 - joints * PX, 0, 1))
    new[metal] = (SILVER * shade[..., None])[metal]

    # Glass: smoky at the sill, pale where the sky lies along one shoulder.
    glass = (x >= 464) & (y >= 250) & (y < 348)
    across, back = (x - GLASS[0]) / 20, (y - GLASS[1]) / 45
    sky = np.exp(-(((across - 0.3 - 0.1 * back) / 0.24) ** 2))
    sky += 0.45 * np.exp(-(((across + 0.62) / 0.12) ** 2))
    dark = np.array([44, 62, 70.0]) + 14 * (1 - np.abs(across))[..., None]
    new[glass] = (dark + np.array([92, 112, 114]) * sky[..., None])[glass]

    new[(x >= 464) & (y >= 348) & (y < 390)] = OLIVE * 1.36
    new[(x >= 464) & (y >= 390) & (y < 430)] = OLIVE * 0.45
    sheet[y0:512, x0:512] = new
    out = io.BytesIO()
    image = Image.fromarray(np.rint(np.clip(sheet, 0, 255)).astype("u1"))
    image.save(out, "WEBP", quality=92, method=6)
    return out.getvalue()


def uv(at, across, down):
    spot = np.stack(np.broadcast_arrays(at[0] + across, at[1] + down), axis=-1)
    return np.rint(spot * 65535 / SHEET)


def smooth(tri, crease):
    """Round the normals across every edge that turns by less than `crease` degrees."""
    p = tri["p"].astype(float)
    face = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    face *= np.sign((face * tri["n"][:, 0, :3]).sum(1))[:, None]
    unit = face / np.maximum(np.linalg.norm(face, axis=1, keepdims=True), 1e-9)
    _, spot = np.unique(np.rint(p.reshape(-1, 3) * 50), axis=0, return_inverse=True)
    spot = spot.reshape(-1, 3)
    for corner in range(spot.max() + 1):
        f, c = np.nonzero(spot == corner)
        near = unit[f] @ unit[f].T > np.cos(np.radians(crease))
        n = near @ face[f]
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        tri["n"][f, c, :3] = np.rint(127 * n)


def canopy(near):
    """A drop of glass and the bars that hold it, as loose triangles."""
    # Along the aircraft from the tail: where, half the width, the height of the top.
    shape = np.array(
        [
            (-2.75, 0.12, 24.62),
            (-2.2, 0.62, 25.05),
            (-1.3, 1.03, 25.5),
            (-0.2, 1.3, 25.86),
            (1.1, 1.43, 26.06),
            (2.3, 1.44, 26.05),
            (3.3, 1.36, 25.86),
            (4.2, 1.18, 25.42),
            (5.0, 0.92, 24.95),
        ]
    )
    sill = 24.0
    sides = 12 if near else 6

    def shell(along, angle, out):
        wide = np.interp(along, shape[:, 0], shape[:, 1]) + out
        high = np.interp(along, shape[:, 0], shape[:, 2]) + out - sill
        return np.stack(
            np.broadcast_arrays(
                -wide * np.cos(angle), along, sill + high * np.sin(angle) ** 0.85
            ),
            axis=-1,
        )

    def sheet(grid, uvs, gloss):
        n, m = grid.shape[:2]
        v = np.zeros((n, m), CORNER)
        v["p"] = grid
        normal = np.cross(np.gradient(grid, axis=0), np.gradient(grid, axis=1))
        # Out from the middle of the cockpit.
        facing = (normal * (grid - [0, 1.2, sill])).sum(-1, keepdims=True)
        normal *= np.where(facing < 0, -1, 1)
        length = np.linalg.norm(normal, axis=-1, keepdims=True)
        v["n"][..., :3] = np.rint(127 * normal / np.maximum(length, 1e-9))
        v["n"][..., 3] = 125
        v["uv"] = uvs
        v["extra"][..., 1] = gloss
        quads = [v[:-1, :-1], v[:-1, 1:], v[1:, 1:], v[1:, :-1]]
        return np.concatenate(
            [np.stack([quads[i] for i in t], -1).reshape(-1, 3) for t in ((0, 1, 2), (0, 2, 3))]
        )

    turn = np.linspace(0, np.pi, sides + 1)
    along = shape[:, 0] if near else shape[[0, 2, 3, 4, 6, 8], 0]
    glass = shell(along[:, None], turn[None], 0)
    parts = [
        sheet(
            glass,
            uv(GLASS, 17 * (turn / np.pi * 2 - 1)[None], (along[:, None] - 1.1) * 10.5),
            200,
        )
    ]
    bar = uv(FRAME, 0, 0)

    def strip(across, angle):
        """A raised bar. `across` holds where it starts and ends along the aircraft."""
        a, b = across
        rows = [(a, -0.03), (a, 0.07), (b, 0.07), (b, -0.03)] if near else [(a, 0.06), (b, 0.06)]
        parts.append(sheet(np.stack([shell(y, angle, out) for y, out in rows]), bar, 60))

    for a, b in ((3.12, 3.42), (0.55, 0.8), (-1.5, -1.25)):
        strip((a, b), turn)
    # The front bow, and the two posts of the windscreen.
    strip((4.78, 5.04), turn)
    reach = np.linspace(-1.5, 5.0, 9 if near else 4)
    for low, high in ((0.02, 0.17), (np.pi - 0.17, np.pi - 0.02)):
        grid = np.stack([shell(reach, np.full(len(reach), a), 0.06) for a in (low, high)])
        parts.append(sheet(grid, bar, 60))
    if near:
        reach = np.linspace(3.3, 5.0, 4)
        for middle in (np.pi * 0.34, np.pi * 0.66):
            grid = np.stack(
                [shell(reach, np.full(4, middle + d), 0.05) for d in (-0.055, 0.055)]
            )
            parts.append(sheet(grid, bar, 60))
    return np.concatenate(parts)


def rebuild(v, faces, near):
    """The aircraft's triangles, each with corners of its own."""
    # The two original levels store the same parts in different orders.
    if near:
        wings, gaps, body, cowl = (0, 250), [(250, 346), (2588, 2612)], (346, 922), (922, 1102)
        cockpit, tail, fin = (1102, 1786), (2098, 2552), (2552, 2588)
    else:
        wings, gaps, body, cowl = (0, 258), [(2136, 2280), (2844, 2880)], (258, 834), (834, 1014)
        cockpit, tail, fin = (1014, 1674), (1674, 2136), (2784, 2844)

    def within(part):
        inside = (faces >= part[0]) & (faces < part[1])
        assert (inside.all(1) == inside.any(1)).all()
        return inside.all(1)

    tri = v[faces]
    p, x, y, z = tri["p"], *np.moveaxis(tri["p"], -1, 0)

    def olive(which):
        tri["uv"][which] = uv(PLAN, PX * x[which], PX * y[which])

    def silver(which):
        down = np.where(x[which] < 0, 1, -1) * (z[which] - 22.6)
        tri["uv"][which] = uv(SIDE, PX * np.clip(down, -2.4, 2.4), PX * y[which])

    # Wings and tailplane: olive above and round the edges, bare metal below.
    flat = within(wings) | (within(tail) & (y.max(1) < 0))
    smooth_flat = tri[flat]
    smooth(smooth_flat, 32)
    tri[flat] = smooth_flat
    face = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    face *= np.sign((face * v[faces]["n"][:, 0, :3]).sum(1))[:, None]
    up = face[:, 2] / np.maximum(np.linalg.norm(face, axis=1), 1e-9)
    olive(flat & (up > -0.3))
    silver(flat & (up <= -0.3))

    # The fuselage changes colour along one row of its corners, so that the metal shows
    # beside the canopy from above, as in the painted plan.
    line = np.interp(
        y,
        [-16.87, -13, -5.98, -0.16, 5.17, 10.39, 13.31, 14.15],
        [23.55, 23.69, 24.14, 24.23, 24.1, 24.0, 23.65, 23.55],
    )
    for part in (body, cowl):
        shell = within(part)
        curved = tri[shell]
        smooth(curved, 42)
        tri[shell] = curved
        # The plate behind the spinner and the rim round it would show as a white collar.
        top = (z > line).all(1) | (y.min(1) > 14) | ((y > 13) & (z > 23)).all(1)
        olive(shell & top)
        silver(shell & ~top)

    spinner = within(tail) & (y.max(1) > 0)
    curved = tri[spinner]
    smooth(curved, 50)
    tri[spinner] = curved
    olive(spinner)

    rudder = within(fin)
    tri["uv"][rudder] = uv(FIN, PX * (y[rudder] + 13.2) * 0.85, PX * (25.2 - z[rudder]))
    for part in gaps:
        tri["uv"][within(part)] = uv(SEAM, 0, 0)

    return np.concatenate([tri[~within(cockpit)], canopy(near)])


def main():
    manifest = json.loads(source("manifest.json"))
    corners = np.frombuffer(source("mesh.v"), CORNER)
    indices = np.frombuffer(source("mesh.i"), "<u2")
    skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
    out = {name: bytearray() for name in ("mesh.v", "mesh.i", "skin.v")}
    held = np.array([1, 0, 0, 0, 255, 0, 0, 0], "u1")  # all of the aircraft, by its one bone
    for level in manifest["models"]["fighter"]["levels"]:
        a, n = level["corners"]
        b, m = level["indices"]
        v, faces, bones = corners[a : a + n], indices[b : b + m].reshape(-1, 3), skin[a : a + n]
        flies = (bones == held).all(1)
        assert (flies == (bones[:, 0] == 1)).all()
        above = flies[faces].all(1)
        base, grip = v[~flies], bones[~flies].copy()
        # The stand is the last piece. Its foot stays on the stone, and its tip moves
        # with the aircraft, so the fall cannot push it out through the canopy.
        pin = np.arange(len(base)) >= len(base) - 16
        tip = pin & (base["p"][:, 2] > 20)
        assert tip.sum() == 8 and np.abs(base["p"][pin][:, :2]).max() < 0.6
        grip[tip] = held
        stone = np.cumsum(~flies)[faces[~above]] - 1

        tri = rebuild(v, faces[above], a == 0)
        p = tri["p"].astype(float)
        # The source pack uses clockwise front faces.
        side = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        wrong = (side * tri["n"][..., :3].astype(float).sum(1)).sum(1) > 0
        tri[wrong] = tri[wrong][:, ::-1]
        tri = tri[np.linalg.norm(side, axis=1) > 1e-6]
        packed, named = np.unique(tri.reshape(-1).view("V24"), return_inverse=True)
        plane = np.frombuffer(packed.tobytes(), CORNER)

        level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(plane) + len(base)]
        level["indices"] = [len(out["mesh.i"]) // 2, tri.size + stone.size]
        out["mesh.v"] += plane.tobytes() + base.tobytes()
        both = np.concatenate([named.reshape(-1), stone.reshape(-1) + len(plane)])
        out["mesh.i"] += both.astype("<u2").tobytes()
        out["skin.v"] += np.tile(held, (len(plane), 1)).tobytes() + grip.tobytes()
    out["paint.webp"] = paint(source("paint.webp"))
    for name, data in out.items():
        (PACK / name).write_bytes(data)
        manifest["sha256"][name] = hashlib.sha256(data).hexdigest()
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
