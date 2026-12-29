#!/usr/bin/env python3
"""Remove leftover magenta key colour from the edges of three wall paintings (issues 4016, 4054).

Only partly transparent pixels (alpha 1 to 254) whose red and blue both exceed green change:
both drop by the smaller excess. Alpha, solid paint and everything else stay as they were.
The -128 and -64 files are then resized from the corrected master.

    python3 tools/art/wall-edge-despill.py                    # correct the files (safe to repeat)
    python3 tools/art/wall-edge-despill.py --check <commit>   # compare them with the originals there
"""
import argparse
import io
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
ASSETS = "app/src/assets"
MASTERS = [
    f"{ASSETS}/cities/constantinople-walls",
    f"{ASSETS}/construction/constantinople-walls-stage1",
    f"{ASSETS}/construction/renaissance-walls-stage1",
]


def despill(rgba):
    out = rgba.astype(np.int16)
    excess = np.minimum(out[..., 0], out[..., 2]) - out[..., 1]
    edge = (out[..., 3] > 0) & (out[..., 3] < 255) & (excess > 0)
    out[..., 0][edge] -= excess[edge]
    out[..., 2][edge] -= excess[edge]
    return out.astype(np.uint8)


def pictures(master):
    """The corrected master and its two smaller files, by file suffix."""
    image = Image.fromarray(despill(master))
    return {"": image} | {
        f"-{n}": image.resize((n, n), Image.Resampling.LANCZOS) for n in (128, 64)
    }


def pixels(source):
    image = Image.open(source)
    assert image.mode == "RGBA", image.mode
    return np.array(image)


def check(stem, base):
    def before(suffix):
        blob = subprocess.check_output(["git", "show", f"{base}:{stem}{suffix}.png"], cwd=ROOT)
        return pixels(io.BytesIO(blob))

    old = before("")
    for suffix, want in pictures(old).items():
        now, was = pixels(ROOT / f"{stem}{suffix}.png"), before(suffix)
        assert np.array_equal(now, np.array(want)), f"{stem}{suffix}: not the scripted correction"
        assert np.array_equal(now[..., 3], was[..., 3]), f"{stem}{suffix}: alpha changed"
        if not suffix:
            fixed = np.isin(was[..., 3], (0, 255))
            assert np.array_equal(now[fixed], was[fixed]), f"{stem}: solid or clear pixels changed"
            assert np.array_equal(now[..., 1], was[..., 1]), f"{stem}: green changed"
        print(f"ok {stem}{suffix}.png: {(now != was).any(-1).sum()} pixels changed, alpha identical")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("--check", metavar="COMMIT", help="a commit from before the correction")
    base = parser.parse_args().check
    for stem in MASTERS:
        if base:
            check(stem, base)
        else:
            for suffix, image in pictures(pixels(ROOT / f"{stem}.png")).items():
                image.save(ROOT / f"{stem}{suffix}.png", optimize=True)


if __name__ == "__main__":
    main()
