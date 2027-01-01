"""The Pasture and the Ranch: a long byre, and cattle in a closed pen beside it."""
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


def pen(w, corners, high=2.7):
    """A closed fence of pale rails, with a post at every corner and between."""
    points = []
    for a, b in zip(corners, [*corners[1:], corners[0]]):
        a, b = np.array(a, float), np.array(b, float)
        n = max(1, round(np.linalg.norm(b - a) / 6.5))
        points += [a + (b - a) * k / n for k in range(n)]
    w.fence([*points, points[0]], high, 'timber', 1.6)


def rick(w, at, r=2.6):
    w.round(at, [(-1, .95 * r), (.5 * r, r), (1.3 * r, .72 * r), (1.95 * r, .12 * r)], 'straw')


# Pied, brown, pied, pale and dark, over and over.
COATS = (0, 1, 0, 2, 3)
POSES, PAINTS = cattle()
PEN = [(1.5, -27), (14, -26), (26.5, -16), (27, -3), (25, 3.4), (17.6, 3.4), (15.4, -4), (9, -11.5), (.5, -14)]
HERD = [((8.2, -19.6), 2.8, True), ((18.2, -18.4), .4, True), ((21.8, -9), -2.5, False), ((21, -.6), 3.4, True), ((14.4, -11.4), -.5, True)]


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


# The same beside a road on either hand: a small pen before the byre.
SMALL = [(-9.6, -18), (9.6, -18), (7.4, -8.2), (-6.6, -8.2)]
FEW = [((-3.6, -14.4), .35, True), ((4.2, -11.6), 2.8, False)]


def pasture(w, ranch):
    byre = ((9.6 if w.close else 10, 5.4, 3.2, 3.4), 'board', 'tile') if ranch else ((10, 5.2, 2.6, 3.4), 'timber', 'thatch')
    at, turn = ((0, -23.6), 0) if w.close else ((-11.9, -19.1), -.5)
    with w.larger(at):
        w.house((*at, 0), *byre, turn, footing='drystone' if ranch else None)
    if ranch:
        with w.loose(), w.larger((-25, -5)):
            w.house((-25, -5, 0), (6, 4.4, 2.6, 2.4), 'board', 'tile', 1.45, footing='drystone')
    pen(w, SMALL if w.close else PEN, 3.2)
    for k, (at, turn, grazes) in enumerate(FEW if w.close else HERD[:5 if ranch else 4]):
        with w.larger(at):
            w.beast(POSES[('graze-aside' if k == 1 else 'graze') if grazes else 'stand'], PAINTS[COATS[k % len(COATS)]], at, turn,
                    *((grazing(1.7 * k), necks()) if grazes and k != 1 else ()))
