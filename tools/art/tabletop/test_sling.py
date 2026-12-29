"""python3 -m unittest discover -s tools/art/tabletop (needs numpy)

The Warak'aq's stone, read from his pack: it lies in the cradle, leaves it at the blow, is out of sight, and is there again."""
import json
import unittest
from pathlib import Path

import numpy as np

PACK = Path(__file__).resolve().parents[3] / 'assets/tabletop/unit-warakaq'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('o', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
POUCH, STONE = 22, 23


class Sling(unittest.TestCase):
    def setUp(self):
        told = json.loads((PACK / 'manifest.json').read_text())
        v, i = np.fromfile(PACK / 'mesh.v', CORNER)['p'].astype(float), np.fromfile(PACK / 'mesh.i', '<u2')
        h = np.fromfile(PACK / 'skin.v', 'u1').reshape(-1, 8)
        rows = np.fromfile(PACK / 'poses.f32', '<f4').reshape(-1, told['bones'], 3, 4)
        self.levels = []
        for level in told['models']['warakaq']['levels']:
            (a, n), (b, m) = level['corners'], level['indices']
            t = i[b:b + m].reshape(-1, 3).astype(int)
            bone = h[a:a + n][np.arange(n), h[a:a + n, 4:].argmax(1)]
            self.levels.append({b: v[a:a + n][t[(bone[t] == b).all(1)]] for b in (POUCH, STONE)})
        strike = told['clips']['strike']
        self.rest, self.strike = rows[0], rows[strike['first']:][:strike['count']]

    def seen(self, level, row, bone):
        """The bone's triangles in a pose, its area and its middle. `row` may lie between two rows, as the map draws it."""
        if row is None:
            m = self.rest[bone]
        else:
            i = int(row)
            m = self.strike[i, bone] * (1 - row + i) + self.strike[min(i + 1, len(self.strike) - 1), bone] * (row - i)
        p = level[bone] @ m[:, :3].T + m[:, 3]
        return np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1).sum() / 2, p.reshape(-1, 3).mean(0)

    def test_the_stone_is_in_the_cradle_until_the_blow_and_after_he_reloads(self):
        for level in self.levels:
            self.assertGreater(len(level[STONE]), 0)
            whole = self.seen(level, None, STONE)[0]
            self.assertGreater(whole, 5)
            for row in (None, *np.arange(0, 23.1, .5), *np.arange(53, 67.1, .5)):
                area, middle = self.seen(level, row, STONE)
                self.assertGreater(area, .8 * whole, row)
                self.assertLess(np.linalg.norm(middle - self.seen(level, row, POUCH)[1]), 1.6, row)

    def test_it_flies_ahead_and_is_then_out_of_sight(self):
        for level in self.levels:
            path = [self.seen(level, q, STONE) for q in np.arange(23, 27.1, .5)]
            self.assertTrue((np.diff([m[1] for _, m in path]) > 3).all())
            self.assertTrue(all(a > 5 for a, _ in path))
            self.assertGreater(np.linalg.norm(path[1][1] - self.seen(level, 23.5, POUCH)[1]), 3)
            for row in np.arange(28, 50.1, .5):
                self.assertLess(self.seen(level, row, STONE)[0], 1e-6, row)


if __name__ == '__main__':
    unittest.main()
