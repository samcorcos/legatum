"""Give the floor of a built wonder one even share of the land's colour (issue 3485).

    python3 tools/art/tabletop/floors.py [--verify]

A wonder's flat floor is a few large triangles between the corners at its rim. The builder read how grassy the ground is at each
of those corners alone, so one grassy corner drew the land's colour over a third of the floor: the Kennedy Space Center lost
its pond and paths in the near copy and kept them in the far one. Its near copy now takes the same small share at every
corner of the floor, about what the far copy has. The slope down to the land keeps its own. Run it after a pack is built again, before
or after landmark_water.py, which writes other bytes.
"""
import hashlib
import json
import sys
from pathlib import Path

import numpy as np

CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
PACKS = Path(__file__).resolve().parents[3] / "assets/tabletop"
# The pack, and the share of the land's colour out of 255 on its floor.
FLOORS = {"landmark-kennedyspacecenter": 48}
HIGH = 1.08  # How high the floor lies over the land.
RIM = 23.0  # Its corners lie at least this far from the middle. The feet of what stands on it lie nearer.


def rim(corners):
    x, y, z = corners["p"].T
    return (abs(z - HIGH) < 0.01) & (np.hypot(x, y) > RIM) & (corners["n"][:, 2] >= 120)


def main():
    verify = sys.argv[1:] == ["--verify"]
    for name, share in FLOORS.items():
        folder = PACKS / name
        listed = json.loads((folder / "manifest.json").read_text())
        level = listed["models"]["land"]["levels"][0]
        corners = np.fromfile(folder / "mesh.v", CORNER)
        first, count = level["corners"]
        own = corners[first : first + count]
        at = rim(own)
        if at.sum() != 24:
            sys.exit(f"{name}: {at.sum()} corners round its floor, not 24")
        if verify:
            if (own["extra"][at, 2] != share).any():
                sys.exit(f"{name}: its floor is uneven; run floors.py")
            if listed["sha256"]["mesh.v"] != hashlib.sha256(corners.tobytes()).hexdigest():
                sys.exit(f"{name}: its list names another mesh.v; run floors.py")
            continue
        own["extra"][at, 2] = share
        corners.tofile(folder / "mesh.v")
        listed["sha256"]["mesh.v"] = hashlib.sha256(corners.tobytes()).hexdigest()
        (folder / "manifest.json").write_text(json.dumps(listed, sort_keys=True) + "\n")
    print("even" if verify else "done", ", ".join(FLOORS))


main()
