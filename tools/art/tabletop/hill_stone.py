"""Cut a repeating height tile at the original density from the blue channel of Marble Cliff 06 (see cliff.py)."""
import struct
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SIDE = 256


def tile(axis):
    """Crossfade the neighbouring copy over the last 24 samples so the seam falls on adjacent source texels."""
    first = axis[:SIDE].copy()
    t = np.linspace(0, 1, 24)[:, None]
    first[-24:] += t * t * (3 - 2 * t) * (axis[SIDE:SIDE + 24] - first[-24:])
    return first


if __name__ == '__main__':
    source = Image.open(ROOT / 'assets/tabletop/cliff/paint.webp').getchannel('B')
    # Move the first 24 samples past the end so we can crossfade into them.
    patch = np.asarray(source, dtype=float)[96:376, 96:376]
    height = tile(tile(np.roll(patch, -24, axis=(0, 1))).T).T
    head = b'RISE' + struct.pack('<II', SIDE, SIDE)
    (ROOT / 'crates/render/src/board/ledges.u8').write_bytes(head + height.round().astype('u1').tobytes())
