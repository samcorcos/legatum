"""Make the cattle of the 3D map's Pasture and Ranch from source.npz: fewer triangles, three poses and four coats.

From the repository root:

    blender -b --factory-startup --python-exit-code 1 -P tools/art/cow/build.py [-- another/herd.npz]

It writes herd.npz, which `tools/art/tabletop/stock.py` stands in the pen. "Cow" by Josué Boisvert, CC BY 4.0: see parts.json.
Made with Blender 4.0.2, NumPy 1.26.4 and Pillow 10.2.0. Here x is the way it faces, y its right side and z up, in map units.
"""

import io
from pathlib import Path
import sys

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "war-elephant"))
sys.dont_write_bytecode = True
from mesh import normals, reduce, smooth, weld  # noqa: E402

LONG = 6.7  # from its nose to its rump
NEAR, FAR = 624, 250  # triangles, for at most 480 and 240 corners with the seams of the coat
SKIN = 256  # pixels a side for one coat
# The neck, from between the shoulders to the head, seen from the side, in the source's own units.
NECK = np.array([[3.5, 9.6], [9.0, 12.0]])
# For each pose, which way the neck points at its end (degrees up), how far the head tips with it, the turn to one side, and
# how much longer the neck is.
POSES = {"stand": (24, 0, 14, 1.0), "graze": (-74, -30, 0, 1.58), "graze-aside": (-72, -30, 34, 1.58)}


def bent(p, up, tip, aside, longer):
    """The neck along a new curve. What lies behind it stays, and the head goes along whole."""
    a, b = NECK
    long = np.linalg.norm(b - a)
    way = (b - a) / long
    rest = np.degrees(np.arctan2(way[1], way[0]))
    s = np.linspace(0, 1, 101)
    ease = s * s * (3 - 2 * s)
    slope, turn = np.radians(rest + (up - rest) * ease), np.radians(aside) * ease
    step = np.stack([np.cos(slope) * np.cos(turn), np.cos(slope) * np.sin(turn), np.sin(slope)], 1) * long * longer / 100
    line = np.array([a[0], 0, a[1]]) + np.vstack([np.zeros(3), np.cumsum((step[1:] + step[:-1]) / 2, axis=0)])
    # How far along the neck each corner lies. The legs and the brisket under them stay where they are.
    flat = p[:, [0, 2]] - a
    along = flat @ way / long
    along = np.where(p[:, 2] < 5.2, 0, along)
    t = along.clip(0, 1)
    pitch = np.interp(t, s, slope) - np.radians(rest)
    pitch += (np.radians(tip) - pitch[along >= 1].mean() if (along >= 1).any() else 0) * smooth(along, 0.8, 1.15)
    yaw = np.interp(t, s, turn)
    off = p - np.stack([a[0] + way[0] * long * t, 0 * t, a[1] + way[1] * long * t], 1)
    x = np.cos(pitch) * off[:, 0] - np.sin(pitch) * off[:, 2]
    z = np.sin(pitch) * off[:, 0] + np.cos(pitch) * off[:, 2]
    x, y = np.cos(yaw) * x - np.sin(yaw) * off[:, 1], np.sin(yaw) * x + np.cos(yaw) * off[:, 1]
    new = np.stack([np.interp(t, s, c) for c in line.T], 1) + np.stack([x, y, z], 1)
    return np.where((along > 0)[:, None], new, p)


def coats(skin):
    """The source's own coat, its colours calmed, and three more with the same marks."""
    c = (np.asarray(skin.resize((SKIN, SKIN), Image.LANCZOS), float) / 255) ** 2.2
    light = c @ [0.3, 0.59, 0.11]
    red = smooth((c[..., 0] - c[..., 2]) / c.max(2).clip(0.02), 0.45, 0.72)[..., None]  # 1 on the brown patches
    grain = lambda mid: (light / mid).clip(0.35, 1.7)[..., None] ** 0.7  # noqa: E731
    brown, white = grain(np.median(light[red[..., 0] > 0.8])), grain(np.median(light[red[..., 0] < 0.1]))
    dye = lambda patch, rest: brown * patch * red + white * rest * (1 - red)  # noqa: E731
    out = [
        dye([0.20, 0.085, 0.04], [0.60, 0.54, 0.44]),
        dye([0.23, 0.115, 0.052], [0.30, 0.165, 0.085]),
        dye([0.56, 0.45, 0.31], [0.62, 0.55, 0.44]),
        dye([0.088, 0.055, 0.037], [0.58, 0.52, 0.42]),
    ]
    return (np.stack(out).clip(0, 1) ** (1 / 2.2) * 255).round().astype("u1")


def main(out):
    data = np.load(HERE / "source.npz")
    p, uv, faces = data["p"] / 800, data["uv"] / 65535, data["faces"].astype(int)
    p = np.stack([-p[:, 1], -p[:, 0], p[:, 2] - p[:, 2].min()], 1)
    # The tail hangs, instead of standing out behind.
    p[:, 0] = np.where(p[:, 0] < -12, -12 + (p[:, 0] + 12) * 0.3, p[:, 0])
    first, tris = weld(p, faces)
    p, uv = p[first], uv[faces]
    # Its outline is read by its legs, head and ears.
    keep = np.maximum(1 - smooth(p[:, 2], 3.5, 6), smooth(p[:, 0], 6, 9)) * 0.75
    saved = {}
    for level, target in (("near", NEAR), ("far", FAR)):
        q, t, w = reduce(p, tris, target, uv, keep)
        for pose, how in POSES.items():
            shape = bent(q, *how)
            n = normals(shape, t)
            rows = np.c_[t.ravel(), np.rint(w.reshape(-1, 2) * 1024)]
            _, one, same = np.unique(rows, axis=0, return_index=True, return_inverse=True)
            v = t.ravel()[one]
            saved[f"{pose}-{level}-p"] = (shape[v] * LONG / 25).astype("<f4").round(4)
            saved[f"{pose}-{level}-n"] = np.rint(n[v] * 127).astype("i1")
            saved[f"{level}-uv"] = np.rint(w.reshape(-1, 2)[one].clip(0, 1) * 65535).astype("<u2")
            saved[f"{level}-tris"] = same.reshape(-1, 3).astype("<u2")
        print(level, len(t), "triangles", len(one), "corners", {k: saved[f"{k}-{level}-p"].min(0).round(2).tolist() + saved[f"{k}-{level}-p"].max(0).round(2).tolist() for k in POSES})
    packed = io.BytesIO()
    pictures = coats(Image.open(io.BytesIO(data["skin"].tobytes())))
    Image.fromarray(np.concatenate(list(pictures), 1)).save(packed, "WEBP", quality=90, method=6)
    np.savez_compressed(out, **saved, coats=np.frombuffer(packed.getvalue(), "u1"))


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else HERE / "herd.npz")
