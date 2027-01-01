"""The scanned rock of the 3D map's high mountain ranges: Poly Haven's "Marble Cliff 06" by Amal Kumar, CC0 1.0
(https://polyhaven.com/a/marble_cliff_06), packed for `crag` in crag.wgsl and for the shape of the land in cliff.rs.

  python3 tools/art/tabletop/cliff.py FOLDER

FOLDER holds the 1k PNGs of the scan, `marble_cliff_06_diff_1k.png` and `marble_cliff_06_disp_1k.png`, as Poly Haven gives them.
Writes `assets/tabletop/cliff/` and `crates/render/src/board/cliff.u8`. The picture holds numbers, not colours: red and green how
fast the stone rises to the right and upward, blue how far it stands out, and alpha how light it is beside the stone round it."""
import hashlib
import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SOURCES = {
    'marble_cliff_06_diff_1k.png': '9d1a3e3f8bb26455ac6f6c4b507f64ee6b437ed353033333271f4ab314348bfe',
    'marble_cliff_06_disp_1k.png': '0466b31af9ad5cf4b0b78e2626f93ae7bed5b072d531300ff61832ca39c1cd95',
}
PAINT, SHAPE = 512, 128


def soft(a, s):
    """Blurred by `s` texels. The picture goes on past its edges into itself, as it does on the map."""
    y, x = np.fft.fftfreq(a.shape[0])[:, None], np.fft.fftfreq(a.shape[1])[None]
    return np.fft.ifft2(np.fft.fft2(a) * np.exp(-2 * (np.pi * s) ** 2 * (x * x + y * y))).real


def smaller(a, side):
    k = a.shape[0] // side
    return a.reshape(side, k, side, k).mean((1, 3))


def main(folder):
    for name, known in SOURCES.items():
        if hashlib.sha256((folder / name).read_bytes()).hexdigest() != known:
            sys.exit(f'{name} is not the file this was made from')
    color, out = (Image.open(folder / name) for name in SOURCES)
    light = np.asarray(color.convert('RGB')).astype(float) @ [.3, .59, .11] / 255
    out = np.asarray(out).astype(float)
    out = (out - out.min()) / (out.max() - out.min())
    # Without its slow swell, which would show as a pattern from far off.
    out = out - .7 * (soft(out, 160) - out.mean())
    low, high = np.percentile(out, [1, 99])
    out = np.clip((out - low) / (high - low), 0, 1)
    even = soft(out, 1.2)
    across = (np.roll(even, -1, 1) - np.roll(even, 1, 1)) / 2
    up = (np.roll(even, 1, 0) - np.roll(even, -1, 0)) / 2
    most = np.percentile(np.hypot(across, up), 97)
    own = light / soft(light, 60) - 1
    planes = [np.clip(v, 0, 1) for v in (.5 + .5 * across / most, .5 + .5 * up / most, out, .5 + .5 * own)]
    paint = np.dstack([smaller(v, PAINT) for v in planes])
    held = io.BytesIO()
    Image.fromarray((paint * 255).round().astype(np.uint8), 'RGBA').save(held, 'WEBP', quality=90, exact=True, method=6)
    pack = ROOT / 'assets/tabletop/cliff'
    pack.mkdir(exist_ok=True)
    (pack / 'paint.webp').write_bytes(held.getvalue())
    manifest = {'format': 1, 'paint': {'size': [PAINT, PAINT]}, 'sha256': {'paint.webp': hashlib.sha256(held.getvalue()).hexdigest()}}
    (pack / 'manifest.json').write_text(json.dumps(manifest) + '\n')
    shape = np.clip(smaller(soft(out, 9), SHAPE), 0, 1)
    # Git takes a file without a zero byte for text, and this one's size has some.
    head = b'RISE' + struct.pack('<2I', SHAPE, SHAPE)
    (ROOT / 'crates/render/src/board/cliff.u8').write_bytes(head + (shape * 255).round().astype(np.uint8).tobytes())
    print(len(held.getvalue()), 'bytes of paint')


if __name__ == '__main__':
    main(Path(sys.argv[1]))
