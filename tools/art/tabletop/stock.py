"""The Pasture and the Ranch: a long byre, and cattle in a closed pen beside it."""
import io
from pathlib import Path
import numpy as np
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
PEN = [(3.5, -29), (15, -23.5), (27.5, -15), (28.5, -2), (25.5, 9.5), (16, 11.5), (15.8, 2), (13.4, -10.2), (4.6, -15.6)]
HERD = [((9, -21), 2.7, True), ((17.5, -17.5), .5, True), ((16.5, -9.5), -2.2, False), ((23.5, -9), 1.9, True), ((20.5, -.5), 3.4, True), ((20.5, 7), -.5, True), ((11.6, -15.3), -.3, True), ((25, 2.5), -1.8, False)]


def pasture(w, ranch):
    if ranch:
        w.house((-12.5, -21.8, 0), (16, 7.6, 4.6, 5), 'board', 'tile', -.5, footing='drystone')
        w.house((-24.5, -3, 0), (10, 6, 3.6, 3.2), 'board', 'tile', 1.45, footing='drystone')
        rick(w, (-24.5, 8, 0), 2.7)
        rick(w, (-19.5, 11.5, 0), 2.2)
    else:
        w.house((-12.5, -21.5, 0), (14, 6.4, 3.4, 4.4), 'timber', 'thatch', -.5)
        rick(w, (-25.5, -9.5, 0), 2.7)
    pen(w, PEN)
    w.box((24, -14.2, 0), (4.6, 1.6, 1.4), 'timber', .62)
    for k, (at, turn, grazes) in enumerate(HERD[:8 if ranch else 5]):
        w.beast(POSES[('graze-aside' if k % 3 == 1 else 'graze') if grazes else 'stand'], PAINTS[COATS[k % len(COATS)]], at, turn)
