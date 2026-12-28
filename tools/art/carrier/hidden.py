"""List the close copy's faces that no player can see, for build.py to leave out.

Run from the repository root with Python and NumPy after changing a shape. It writes hidden.json.

It looks only at what hangs on the hull: the hull, ramp and soldier never move against each
other, so what they hide from the player stays hidden in every pose. The renderer draws both
sides of a face, so this does too.
"""

from concurrent.futures import ProcessPoolExecutor
import json

import numpy as np

import build

# A face goes if it never shows more than this many pixels at the closest zoom on a 2x screen.
MOST = 0.32
CLOSEST = 4.8  # pixels to a model unit there
FINE = 24  # pixels to a unit in the pictures taken here
SIZE = 1100
# Degrees above the horizon. The hull tips a little in a strike and a fall, so some are below it.
LEANS = (-8, -6, -3, 0, 2, 5, 8, 12, 16, 20, 25, 30, 35, 41, 47, 53, 60, 67, 75, 82, 88)


def shown(job):
    """How many pixels each face has in one picture, seen along parallel lines."""
    corners, lean, turn = job
    lean, turn = np.radians(lean), np.radians(turn)
    back = np.array([np.cos(turn) * np.cos(lean), np.sin(turn) * np.cos(lean), np.sin(lean)])
    right = np.array([np.sin(turn), -np.cos(turn), 0])
    flat = (corners - [0, 0, 11]) @ np.stack([right, np.cross(right, back), back], 1)
    flat[:, :, :2] = flat[:, :, :2] * FINE + SIZE / 2
    near = np.full((SIZE, SIZE), -np.inf)
    who = np.full((SIZE, SIZE), -1)
    for k, (a, b, c) in enumerate(flat):
        u, v = b - a, c - a
        area = u[0] * v[1] - v[0] * u[1]
        if abs(area) < 1e-9:
            continue
        low = np.floor(np.minimum(np.minimum(a, b), c)[:2]).astype(int)
        high = np.ceil(np.maximum(np.maximum(a, b), c)[:2]).astype(int)
        x = np.arange(low[0], high[0]) + 0.5 - a[0]
        y = np.arange(low[1], high[1])[:, None] + 0.5 - a[1]
        s, t = (x * v[1] - v[0] * y) / area, (u[0] * y - x * u[1]) / area
        deep = a[2] + s * u[2] + t * v[2]
        box = slice(low[1], high[1]), slice(low[0], high[0])
        wins = (s >= 0) & (t >= 0) & (s + t <= 1) & (deep > near[box])
        near[box][wins] = deep[wins]
        who[box][wins] = k
    return np.bincount(who[who >= 0], minlength=len(corners))


def main():
    v, f, s = build.copy_of(True, None)
    held = np.flatnonzero(s[f[:, 0], 0] == 1)
    corners = v["p"][f[held]].astype(float)
    jobs = [(corners, lean, turn + 5 * k) for k, lean in enumerate(LEANS) for turn in range(0, 360, 15)]
    with ProcessPoolExecutor(4) as pool:
        most = np.max(list(pool.map(shown, jobs, chunksize=8)), axis=0) * (CLOSEST / FINE) ** 2
    gone = held[most <= MOST]
    print(f"{len(gone)} of {len(f)} faces go; {(most == 0).sum()} never show, the rest at most {most[most <= MOST].max():.2f} pixels")
    text = json.dumps({"of": len(f), "faces": gone.tolist()}, separators=(",", ":"))
    (build.HERE / "hidden.json").write_text(text + "\n")


if __name__ == "__main__":
    main()
