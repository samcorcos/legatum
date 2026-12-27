"""Rework the original Jet Bomber pack. Run from the repository root with Python and NumPy.

The original generator is unavailable. Read the shipped source from Git so a second
run cannot apply the changes twice. The original paint, rig and clips stay in place.
"""

import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np

SOURCE = "db42803e11116f4ed74a2ba2ae29102f2fbd2680"
PACK = Path("assets/tabletop/unit-jet-bomber")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])


def source(name):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{PACK}/{name}"])


def uv(u, v):
    return np.rint(np.stack(np.broadcast_arrays(u, v), axis=-1) * [65535 / 768, 65535 / 512])


def lathe(rings, sides, engine):
    """Elliptical sections along the engine or up the stand. Each row describes
    the centre, two radii and a swatch on the original sheet."""
    verts = np.zeros((len(rings), sides), CORNER)
    a = np.arange(sides) * (2 * np.pi / sides)
    for row, (x, y, z, rx, ry, u, v) in zip(verts, rings):
        row["p"] = (x, y, z)
        row["p"][:, 0] += rx * np.cos(a)
        row["p"][:, 2 if engine else 1] += ry * np.sin(a)
        row["uv"] = uv(u + 3 * np.cos(a), v + 3 * np.sin(a))
    around = np.roll(verts["p"], -1, 1) - np.roll(verts["p"], 1, 1)
    normal = np.cross(around, np.gradient(verts["p"], axis=0))
    if engine:
        normal *= -1
    verts["n"][:, :, :3] = np.rint(127 * normal / np.linalg.norm(normal, axis=2, keepdims=True))
    verts["n"][:, :, 3] = 125
    verts["extra"][:, :, 1] = 75
    j = np.arange(verts.size - sides)
    k = j - j % sides + (j + 1) % sides
    faces = np.stack([j, k, j + sides, k, k + sides, j + sides], 1).reshape(-1, 3)
    # The source pack uses clockwise front faces.
    return verts.ravel(), faces if engine else faces[:, ::-1]


def turbine(x, y, z, near):
    # Recessed dark ends, bright intake lip, tapered exhaust and olive cowling.
    profile = [
        (-2.5, 0.01, 290, 300),
        (-2.6, 0.46, 290, 300),
        (-2.6, 0.53, 300, 85),
        (-1.6, 0.70, 60, 85),
        (1.7, 0.74, 120, 78),
        (2.47, 0.71, 240, 150),
        (2.48, 0.57, 245, 155),
        (2.24, 0.53, 290, 300),
        (2.22, 0.01, 290, 300),
    ]
    if not near:
        profile = [profile[j] for j in (0, 2, 4, 6, 8)]
    return lathe([(x, y + t, z, r, r, u, v) for t, r, u, v in profile], 8 if near else 6, True)


def stand():
    # A swept ivory blade, broad at the foot and sunk into the belly.
    return lathe(
        [
            (0, y, z, w, depth, 736, 177)
            for y, z, w, depth in [
                (-1, 2.7, 1.65, 5),
                (-1.6, 4, 1.34, 3.75),
                (-2.5, 7, 0.97, 2.65),
                (-2.9, 10, 0.78, 2),
                (-2.7, 13, 0.68, 1.68),
                (-1.9, 16, 0.6, 1.52),
                (-0.6, 19, 0.56, 1.45),
                (1, 22.4, 0.54, 1.42),
            ]
        ],
        10,
        False,
    )


def rebuild(v, faces, skin, near):
    # The two original levels store the same parts in different orders.
    wings, tail, glass, engines, stride = (
        (740, 1000, 1360, 1440, 444) if near else (756, 912, 1272, 1272, 420)
    )
    x, y, z = v["p"].T

    # Lay broad bands across the airframe using the dark, mossy end of the paint.
    def camouflage(section):
        a, b, h = v["p"][section].T
        v["uv"][section] = uv(
            124 + 5.8 * a + 1.4 * b,
            np.clip(91 + 2 * b + 4 * (h - 23) + 44 * np.sin(0.8 * np.abs(a) + 0.4 * b), 30, 118),
        )

    camouflage(slice(0, wings))
    camouflage(slice(836 if near else wings, tail))
    if not near:
        camouflage(slice(3096, 3132))
    # The tan swatch is across the sheet from olive. Use whole faces so
    # interpolation never sweeps through the slate and silver between them.
    shell = faces[(faces < wings).all(axis=1)]
    span, along, height = v["p"][shell].mean(axis=1).T
    band = (np.abs(span) > 7) & (np.abs(span) < 11)
    saddle = (np.abs(span) < 1.5) & (along > 7) & (along < 11) & (height > 22.8)
    tan = band | saddle
    assert not np.intersect1d(shell[tan], shell[~tan]).size
    v["uv"][shell[tan]] = uv(640, 384)

    # Narrow control-surface seams should not read as white stripes.
    seams = slice(740, 836) if near else slice(2952, 3096)
    v["uv"][seams] = uv(114, 35)
    frames = slice(1360, 1440) if near else slice(3132, 3252)
    v["uv"][frames] = uv(330, 148)
    v["uv"][tail:glass] = uv(335 + x[tail:glass] * 12, 14 + (y[tail:glass] - 10) * 4)
    v["extra"][tail:glass, 1] = 185

    # Lower the fighter-like bubble into the spine, including its glazing bars.
    for section in (slice(tail, glass), frames):
        v["p"][section, 2] -= 0.34

    # Smooth the lathed fuselage across duplicated paint seams. Keep the
    # wings, fin, and canopy separate so their sharp breaks catch the light.
    body = v[:480]
    _, group = np.unique(body["p"], axis=0, return_inverse=True)
    normals = np.zeros((group.max() + 1, 3))
    np.add.at(normals, group.ravel(), body["n"][:, :3])
    normals /= np.linalg.norm(normals, axis=1, keepdims=True)
    body["n"][:, :3] = np.rint(127 * normals[group.ravel()])

    keep = np.ones(len(v), bool)
    keep[-16:] = False  # straight pin
    additions = []
    for pod in range(4):
        start = engines + pod * stride
        pylon = slice(start, start + 24) if near else slice(3252 + pod * 36, 3288 + pod * 36)
        keep[start + (24 if near else 0) : start + stride] = False
        cx = x[pylon].mean()
        cy = (y[pylon].min() + y[pylon].max()) / 2 + 0.65
        cz = z[pylon].min() + 0.2
        for offset in (-0.69, 0.69):
            additions.append(turbine(cx + offset, cy, cz, near))
    additions.append(stand())
    faces = np.cumsum(keep)[faces[keep[faces].all(axis=1)]] - 1
    v, skin = v[keep], skin[keep]
    for bone, (part, tris) in zip([1] * 8 + [0], additions, strict=True):
        weights = np.zeros((len(part), 8), "u1")
        weights[:, 0] = bone
        weights[:, 4] = 255
        if bone == 0:
            # Keep the foot on the stone and the tip inside the aircraft as
            # it falls. The intermediate rings compress with the support.
            h = part["p"][:, 2]
            weights[:, 1] = 1
            weights[:, 5] = np.rint(255 * (h - h.min()) / np.ptp(h))
            weights[:, 4] -= weights[:, 5]
        faces = np.vstack([faces, tris + len(v)])
        v = np.concatenate([v, part])
        skin = np.vstack([skin, weights])
    return v, faces.astype("<u2"), skin


def main():
    manifest = json.loads(source("manifest.json"))
    corners = np.frombuffer(source("mesh.v"), CORNER)
    indices = np.frombuffer(source("mesh.i"), "<u2")
    skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
    out = {name: bytearray() for name in ("mesh.v", "mesh.i", "skin.v")}
    for level in manifest["models"]["jet-bomber"]["levels"]:
        a, n = level["corners"]
        b, m = level["indices"]
        v, f, s = rebuild(
            corners[a : a + n].copy(), indices[b : b + m].reshape(-1, 3), skin[a : a + n], a == 0
        )
        level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(v)]
        level["indices"] = [len(out["mesh.i"]) // 2, f.size]
        for name, data in zip(out, (v, f, s)):
            out[name].extend(data.tobytes())
    for name, data in out.items():
        (PACK / name).write_bytes(data)
        manifest["sha256"][name] = hashlib.sha256(data).hexdigest()
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
