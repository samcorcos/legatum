"""Give three aircraft packs the Jet Bomber's swept stand. Run from the repository root
with Python and NumPy.

The original generator is unavailable, so this reads the shipped packs from a pinned
commit and replaces only the straight pin. The airframes, stone, paint and clips stay as
they were. `parts.json` holds what was measured from the paintings.
"""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "jet-bomber"))
from build import CORNER, lathe, stand  # noqa: E402

SOURCE = "c48ef4dd781d994966224625a1587a833bff102e"
PACKS = Path("assets/tabletop")
# The straight pin: the last corners of each level in all three packs.
PIN = 16


def support(near, turned):
    """The far copy, which also casts the shadow, keeps every other side and four rings."""
    v, faces = stand()
    if not near:
        v = v.reshape(8, 10)[[0, 2, 4, 7], ::2].ravel()
        faces = lathe([(0, 0, i, 1, 1, 0, 0) for i in range(4)], 5, False)[1]
    if turned:
        v["p"][:, :2] *= -1
        v["n"][:, :2] *= -1
    # Keep the foot on the stone and the tip inside the aircraft as it falls.
    weights = np.zeros((len(v), 8), "u1")
    h = v["p"][:, 2]
    weights[:, 1] = 1
    weights[:, 5] = np.rint(255 * (h - h.min()) / np.ptp(h))
    weights[:, 4] = 255 - weights[:, 5]
    return v, faces, weights


def main():
    # The painted Biplane's stand leans toward the tail, the other two toward the nose, so
    # the Biplane takes the same stand turned half round.
    for name in ("biplane", "bomber", "jet-fighter"):
        pack = PACKS / f"unit-{name}"

        def source(file):
            return subprocess.check_output(["git", "show", f"{SOURCE}:{pack}/{file}"])

        manifest = json.loads(source("manifest.json"))
        corners = np.frombuffer(source("mesh.v"), CORNER)
        indices = np.frombuffer(source("mesh.i"), "<u2")
        skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
        out = {file: bytearray() for file in ("mesh.v", "mesh.i", "skin.v")}
        for level in manifest["models"][name]["levels"]:
            (a, n), (b, m) = level["corners"], level["indices"]
            kept = n - PIN
            faces = indices[b : b + m].reshape(-1, 3)
            faces = faces[(faces < kept).all(axis=1)]
            v, tris, weights = support(a == 0, name == "biplane")
            level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, kept + len(v)]
            level["indices"] = [len(out["mesh.i"]) // 2, faces.size + tris.size]
            out["mesh.v"] += corners[a : a + kept].tobytes() + v.tobytes()
            out["mesh.i"] += np.vstack([faces, tris + kept]).astype("<u2").tobytes()
            out["skin.v"] += skin[a : a + kept].tobytes() + weights.tobytes()
        for file, data in out.items():
            (pack / file).write_bytes(data)
            manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
        (pack / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
