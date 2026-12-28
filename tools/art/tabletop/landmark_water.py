"""Mark the water in the finished packs of the wonders empires build, so the board can stir it: `stirred` in models.wgsl.

    python3 tools/art/tabletop/landmark_water.py

It changes one byte of a corner, `extra.x`, and nothing else. No built wonder wears its owner's colour, so that byte was
free. 0 is no water and 255 falls. The rest say which way it runs, clockwise from the east, once round in 127 steps: from
1 for water with a surface of its own, from 128 for water painted on wider ground, of which the shader stirs only what is
blue. Only the `land` model is marked: a wonder on land the seat does not know stands on a `plot`, and must hold still.
Run it again after rebuilding one of these packs."""
from pathlib import Path
import hashlib, json
import numpy as np
from pack import CORNER, check

ROOT = Path(__file__).resolve().parents[3] / 'assets/tabletop'
FALLS, PAINTED = 255, 128
# The boxes that hold the water of each: west, north, east, south, lowest and highest, in map units from the hex's middle. Then the
# way it runs, in degrees, and whether it is painted on wider ground. A patch of triangles wholly inside a box is marked.
GROUND = (-28, -28, 28, 28)
WATER = {
    'maribdam': [((-6.1, 3.9, 6.1, 9.5, 1.4, 10.5), None, False), ((-24, -24, 24, -2, 12.9, 13.1), 0, True),
                 ((*GROUND, 1, 1.2), 90, True)],
    'grandcanal': [((*GROUND, 1.05, 1.1), 60, False)],
    'suezcanal': [((*GROUND, 1.2, 1.25), 30, False)],
    'venetianarsenal': [((-9, -28, 9, -4, .05, .15), 0, False)],
    'bletchleypark': [((-7, 17.5, 12, 22, .8, .85), 0, False)],
    'greatlibrary': [((*GROUND, 1.55, 1.7), 0, True)],
    'kennedyspacecenter': [((*GROUND, 0, 1.2), 0, True)],
}


def patches(tris, count):
    """The triangles of a level, by the corners they share."""
    own = np.arange(count)
    while True:
        low = own.copy()
        for k in range(3):
            np.minimum.at(low, tris[:, k], own[tris].min(1))
        if (low == own).all():
            return own
        own = low


def mark(name):
    folder = ROOT / f'landmark-{name}'
    listed = json.loads((folder / 'manifest.json').read_text())
    corners = np.fromfile(folder / 'mesh.v', CORNER)
    indices = np.fromfile(folder / 'mesh.i', '<u2')
    corners['extra'][:, 0] = 0
    for level in listed['models']['land']['levels']:
        (first, count), (start, many) = level['corners'], level['indices']
        here = corners[first:first + count]
        own = patches(indices[start:start + many].reshape(-1, 3).astype(int), count)
        low, high = np.full((count, 3), np.inf), np.full((count, 3), -np.inf)
        np.minimum.at(low, own, here['pos'])
        np.maximum.at(high, own, here['pos'])
        for (west, north, east, south, bottom, top), way, painted in WATER[name]:
            inside = (low >= (west, north, bottom)).all(1) & (high <= (east, south, top)).all(1)
            wet = inside[own]
            check(wet.any(), f'{name}: no water')
            here['extra'][wet, 0] = FALLS if way is None else (PAINTED if painted else 1) + round(way / 360 * 127)
            print(name, start, way, 'corners', wet.sum())
    corners.tofile(folder / 'mesh.v')
    listed['sha256']['mesh.v'] = hashlib.sha256((folder / 'mesh.v').read_bytes()).hexdigest()
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')


if __name__ == '__main__':
    for name in WATER:
        mark(name)
