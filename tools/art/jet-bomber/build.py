"""The swept stand of the aircraft, which tools/art/aircraft-stands/build.py puts under the propeller planes."""

import numpy as np

CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])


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
