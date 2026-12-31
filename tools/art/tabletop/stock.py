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
PEN = [(3.5, -29), (15, -23.5), (27.5, -15), (28.5, -2), (26.4, 5.6), (21, 7), (18.4, 0), (14, -11), (4.6, -15.6)]
HERD = [((9, -21), 2.7, True), ((17.5, -17.5), .5, True), ((16.5, -9.5), -2.2, False), ((23.5, -9), 1.9, True), ((20.5, -.5), 3.4, True), ((22.8, 3.8), -.5, True), ((11.6, -15.3), -.3, True), ((25.8, -4.4), -1.8, False)]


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
SMALL = [(-9.4, -19.6), (9.6, -19.6), (8, -10.4), (.4, -8.6), (-7, -10.6)]
FEW = [((-4, -15.4), .4, True), ((4.6, -15.6), 2.5, True), ((1, -12), -2.6, False)]


def pasture(w, ranch):
    if w.close:
        w.house((0, -25, 0), (16, 7.6, 4.6, 5) if ranch else (14, 6.4, 3.4, 4.4), *(('board', 'tile') if ranch else ('timber', 'thatch')), 0,
                footing='drystone' if ranch else None)
    elif ranch:
        w.house((-12.5, -21.8, 0), (16, 7.6, 4.6, 5), 'board', 'tile', -.5, footing='drystone')
        w.house((-25.5, -5.5, 0), (10, 6, 3.6, 3.2), 'board', 'tile', 1.45, footing='drystone')
        rick(w, (-28.4, -14, 0), 2.7)
        rick(w, (-27, 3.6, 0), 2.2)
    else:
        w.house((-12.5, -21.5, 0), (14, 6.4, 3.4, 4.4), 'timber', 'thatch', -.5)
        rick(w, (-25.5, -9.5, 0), 2.7)
    pen(w, SMALL if w.close else PEN)
    with w.loose():
        w.box((24, -14.2, 0), (4.6, 1.6, 1.4), 'timber', .62)
    for k, (at, turn, grazes) in enumerate(FEW if w.close else HERD[:8 if ranch else 5]):
        w.beast(POSES[('graze-aside' if k % 3 == 1 else 'graze') if grazes else 'stand'], PAINTS[COATS[k % len(COATS)]], at, turn,
                *((grazing(1.7 * k), necks()) if grazes and k % 3 != 1 else ()))
