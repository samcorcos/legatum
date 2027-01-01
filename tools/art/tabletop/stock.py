"""The Pasture and the Ranch: a long byre, cattle round the place of a unit, and the fence that goes round all of the tile."""
import io
from pathlib import Path
import numpy as np
from digs import keyed, spin
from PIL import Image

COW = Path(__file__).resolve().parents[1] / 'cow/herd.npz'


def cattle():
    """The cow of `tools/art/cow` in each of its poses, near and far, and its coats, linear."""
    data = np.load(COW)
    coats = np.asarray(Image.open(io.BytesIO(data['coats'].tobytes())).convert('RGB'), float) / 255
    side = len(coats)

    def shape(pose, level):
        way = data[f'{pose}-{level}-n'] / 127
        return (data[f'{pose}-{level}-p'].astype(float), way / np.linalg.norm(way, axis=1, keepdims=True),
                data[f'{level}-uv'] / 65535, data[f'{level}-tris'].astype(int))
    poses = {pose: [shape(pose, level) for level in ('near', 'far')] for pose in ('stand', 'graze', 'graze-aside')}
    return poses, [coats[:, x:x + side] ** 2.2 for x in range(0, coats.shape[1], side)]


def fence(w, _):
    """One length of the light fence round a pasture, a post at its west end and two rails, `LONG` units to the east. The board
    sets as many of them round the tile as roads, rivers and the byre leave room for (`fence` in works.rs)."""
    w.laid = True
    x, tint = LONG / 2, np.array([3.1, 3., 2.7])
    for z in (1., 2.15):
        # What is under a rail is never seen.
        for side in ([[-x, .18, z], [x, .18, z], [x, .18, z - .36], [-x, .18, z - .36]], [[-x, -.18, z], [x, -.18, z], [x, -.18, z - .36], [-x, -.18, z - .36]],
                     [[-x, .18, z], [x, .18, z], [x, -.18, z], [-x, -.18, z]]):
            w.face(side, 'timber', [0, 0, z - .3], tint, grain=[1, 0, 0])
    r, ends = .36, lambda z: [[-x + a, b, z] for a, b in ((-r, -r), (r, -r), (r, r), (-r, r))]
    low, high = ends(-1.5), ends(2.8)
    for k in range(4):
        w.face([low[k - 1], low[k], high[k], high[k - 1]], 'timber', [-x, 0, 0], .92 * tint, grain=[0, 0, 1])
    w.face(high, 'timber', [-x, 0, 0], tint, grain=[1, 0, 0])


def rick(w, at, r=2.6):
    w.round(at, [(-1, .95 * r), (.5 * r, r), (1.3 * r, .72 * r), (1.95 * r, .12 * r)], 'straw')


POSES, PAINTS = cattle()
LONG = 5.2
# Trodden earth, from the door of the byre to the gate. The last is the gate.
GATE = [(18, -8.8), (13.4, -11.6), (10, -16), (7.4, -21), (5.4, -27)]


# A cow that looks up from the grass turns its head by `UP` about `NECK`, its shoulders not at all, and the neck between them
# by a third and two thirds of it.
NECK, UP, THIRDS = np.array([.32, 0, 1.63]), .633, 3


def necks():
    """How many thirds of that each corner of a grazing cow turns by, near and far, as the same corner of a standing one has it."""
    out = []
    for (up, *_), (down, *_) in zip(POSES['stand'], POSES['graze']):
        turn = [np.arctan2(q[2], q[0]) for q in (up.T - NECK[:, None], down.T - NECK[:, None])]
        turn = (turn[0] - turn[1] + np.pi) % (2 * np.pi) - np.pi
        out.append(np.where(abs(up - down).max(1) > .02, (turn / UP * THIRDS).round().clip(0, THIRDS), 0).astype(int))
    return out


def grazing(wait):
    """The moves of the parts that `necks` numbers: it looks up for a while once a round, and nods a little as it crops the
    grass. `wait` is how many seconds it is behind another, 10.5 at most: it is built with its head down, so that is how
    the round must find it."""
    assert 0 <= wait <= 10.5
    up = keyed(*((t + wait, a) for t, a in ((2, 0), (5, 1), (10, 1), (13.5, 0))))
    look = lambda t: UP * (up(t) + .06 * (1 - up(t)) * np.sin(14 * np.pi * t))
    return [lambda t, k=k: spin(NECK, [0, -1, 0], k / THIRDS * (look(t) - look(0))) for k in range(1, THIRDS + 1)]


# Which coat each has, and how it stands.
COWS = {'pale': (2, 'graze'), 'pied': (0, 'graze'), 'brown': (1, 'stand')}


def cow(w, kind):
    """One of the herd, looking east. The board spreads some over the pasture, clear of roads and of a unit (`herd` in works.rs)."""
    w.laid = True
    coat, pose = COWS[kind]
    with w.larger((0, 0), .93):
        w.beast(POSES[pose], PAINTS[coat], (0, 0), 0, *((grazing(1.7), necks()) if pose == 'graze' else ()))


def shed(w, _):
    w.laid = True
    with w.larger((0, 0), .93):
        w.house((0, 0, 0), (6, 4.4, 2.6, 2.4), 'board', 'tile', footing='drystone')


def pasture(w, ranch):
    """The byre, and the ground round it: all of the tile is grazed. It is small enough to stand between any two roads."""
    w.laid, at = True, (20.4, -12.4)
    with w.larger(at, .93):
        w.house((*at, 0), *(((10, 5.4, 3.2, 3.4), 'board', 'tile') if ranch else ((10, 5.2, 2.6, 3.4), 'timber', 'thatch')), .5,
                footing='drystone' if ranch else None)
    w.floor, w.trodden = [28.6 * np.array([np.cos(t), np.sin(t)]) for t in np.arange(24) * np.pi / 12], GATE
