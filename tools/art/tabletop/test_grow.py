"""python3 -m unittest discover -s tools/art/tabletop (needs numpy)"""
import unittest
from multiprocessing import Pool

import numpy as np

from grow import lay

FRONT, BACK = .1, .9


def mesh(faces):
    """A mesh of flat faces, each with its corners in order, the way it looks and its place across the paint."""
    pos, normal, uv, tris = [], [], [], []
    for corners, up, across in faces:
        n = len(pos)
        pos += corners
        normal += [[0, 0, up]] * len(corners)
        uv += [[across, .5]] * len(corners)
        tris += [[n, n + k, n + k + 1] for k in range(1, len(corners) - 1)]
    nothing = np.zeros((len(pos), 4))
    return {'pos': np.array(pos, float), 'normal': np.array(normal, float), 'uv': np.array(uv), 'tris': np.array(tris),
            'open': nothing[:, 0], 'extra': nothing, 'bones': nothing.astype(int), 'weights': nothing}


def cloth(x0, x1):
    """A strip .05 thick, with one paint in front and another behind."""
    flat = lambda z: [[x0, 0, z], [x1, 0, z], [x1, 1, z], [x0, 1, z]]
    return [(flat(0.), 1, FRONT), (flat(-.05)[::-1], -1, BACK)]


class Points(unittest.TestCase):
    def test_what_starts_as_a_point_on_thin_cloth_takes_the_paint_of_its_own_side(self):
        coarse = mesh(cloth(0, 1) + cloth(1.6, 2.6))
        # Across the gap between the two, and nearer to their backs, but it looks out to the front.
        fine = mesh([([[.8, .4, -.06], [1.8, .4, -.06], [.8, .6, -.06]], 1, FRONT)])
        held = [np.ones((len(m['pos']), 1)) for m in (fine, coarse)]
        with Pool(1) as pool:
            _, start, points, _ = lay(pool, fine, held[0], coarse, held[1])
        self.assertEqual(points, 1)
        np.testing.assert_allclose(start['uv'][:, 0], FRONT)

    def test_a_point_that_two_bones_share_does_not_depend_on_the_order_of_its_triangles(self):
        flat = lambda a, b, z: [[a, 0, z], [b, 0, z], [b, 1, z], [a, 1, z]]
        ends = [(0, 1), (1.6, 2.6)]
        coarse = mesh([(flat(*end, z), 1, across) for z, across in [(0, FRONT), (-.05, BACK)] for end in ends])
        fine = mesh([([[.8, .4, -.01], [1.8, .4, -.01], [1.8, .6, -.01], [.8, .6, -.01]], 1, FRONT)])
        held = np.array([[.55, .45], [1, 0], [.55, .45], [0, 1]])
        starts = []
        with Pool(1) as pool:
            for tris in (fine['tris'], fine['tris'][::-1]):
                _, start, points, _ = lay(pool, {**fine, 'tris': tris}, held, coarse, np.repeat(np.eye(2), 8, axis=0))
                self.assertEqual(points, 2)
                # By place, since the corners may come in another order.
                rows = np.column_stack([np.reshape(start[k], (len(start['uv']), -1)) for k in ('pos', 'uv', 'bones')])
                starts.append(rows[np.lexsort(rows.T)])
        np.testing.assert_allclose(starts[0], starts[1])


if __name__ == '__main__':
    unittest.main()
