"""Mark the water, and the boats that ride on it, in the finished packs of the wonders empires build, so the board can stir it: `stirred` in models.wgsl.

    python3 tools/art/tabletop/landmark_water.py

It changes one byte of a corner, `extra.x`, and nothing else. No built wonder wears its owner's colour, so that byte was
free. 0 is no water and 255 falls. The rest say which way it runs, clockwise from the east, once round in 127 steps: from
1 for water with a surface of its own, from 128 for water painted on wider ground, of which the shader stirs only what is
blue. Only the `land` model is marked: a wonder on land the seat does not know stands on a `plot`, and must hold still.
Run it again
after rebuilding one of these packs.

A boat is a part that moves, as `pack.py` has them: the last byte of its corners is its part, and `poses.f32` says how it rides."""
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

# The boats: the box that holds one, the way it points in degrees, then how far it rides: along, up, and how many degrees it rolls.
BOATS = {
    'grandcanal': [((-13.5, -14, -6.8, -5.2, .8, 4.6), 60, .9, .06, 1.2), ((-10.3, -.8, -4.8, 8.6, .8, 4.6), 60, -.8, .06, -1.2),
                   ((.2, 11.3, 6.7, 20.3, .8, 4.6), 60, -.7, -.06, 1.2)],
    'venetianarsenal': [((-8.4, -17.2, 5.3, -9.3, -1.7, 10.6), 9, .3, .12, 2.2)],
}
# They come round in so many seconds, by so many steps.
ROUND, STEPS = 26, 52


def ride(box, way, along, up, roll, share):
    """Where a boat has gone at a share of the round, 3 by 4. At 0 it lies as it was built."""
    west, north, east, south, low, _ = box
    turn = 2 * np.pi * share
    a, (c, s) = np.radians(roll) * np.sin(3 * turn), (np.cos(np.radians(way)), np.sin(np.radians(way)))
    k = np.array([[0, 0, s], [0, 0, -c], [-s, c, 0]])
    spin = np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k
    foot = np.array([(west + east) / 2, (north + south) / 2, low + 1])
    gone = np.array([c, s, 0]) * along * (1 - np.cos(turn)) / 2 + [0, 0, up * np.sin(4 * turn)]
    return np.c_[spin, foot - spin @ foot + gone]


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
    boats = BOATS.get(name, [])
    if boats:
        corners['extra'][:, 3] = 0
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
        for part, ((west, north, east, south, bottom, top), *_) in enumerate(boats, 1):
            aboard = ((low >= (west, north, bottom)).all(1) & (high <= (east, south, top)).all(1))[own] & (here['extra'][:, 0] == 0)
            check(aboard.any(), f'{name}: no boat')
            here['extra'][aboard, 3] = part
            print(name, start, 'boat', part, 'corners', aboard.sum())
    if boats:
        still = np.eye(3, 4)
        poses = np.array([[still, *(ride(*b, k / STEPS) for b in boats)] for k in range(STEPS + 1)], '<f4')
        check(abs(poses[0] - still).max() < 1e-6 and abs(poses[-1] - still).max() < 1e-6, f'{name}: the boats do not come round')
        (folder / 'poses.f32').write_bytes(poses.tobytes())
        listed |= {'round': ROUND, 'bones': len(boats) + 1, 'poses': STEPS + 1}
        listed['sha256']['poses.f32'] = hashlib.sha256(poses.tobytes()).hexdigest()
    corners.tofile(folder / 'mesh.v')
    listed['sha256']['mesh.v'] = hashlib.sha256((folder / 'mesh.v').read_bytes()).hexdigest()
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')


if __name__ == '__main__':
    for name in WATER:
        mark(name)
