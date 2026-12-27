"""Keep the Combat Drone's three supports attached. Run from the repository root with
Python and NumPy.

The original generator is unavailable, so this reads the shipped pack from a pinned
commit. Only the skin weights of the supports' top corners change: they now move with
the drones, while the feet stay on the stone. `check.py` checks the result.
"""

import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np

SOURCE = "db42803e1"
PACK = Path("assets/tabletop/unit-drones")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
# The supports are the last corners of each level: eight at the foot, eight at the top, three times.
RODS, RING = 3, 8


def source(file):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{PACK}/{file}"])


def tops(last):
    """The top corners of the supports, as (support, corner), in a level that ends at `last`."""
    return last - 2 * RODS * RING + np.arange(2 * RODS * RING).reshape(RODS, 2, RING)[:, 1]


def main():
    manifest = json.loads(source("manifest.json"))
    skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8).copy()
    for level in manifest["models"]["drones"]["levels"]:
        skin[tops(sum(level["corners"])), 0] = 1
    (PACK / "skin.v").write_bytes(skin.tobytes())
    manifest["sha256"]["skin.v"] = hashlib.sha256(skin.tobytes()).hexdigest()
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
