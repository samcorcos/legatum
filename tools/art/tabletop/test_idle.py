"""The idle must follow pose zero even when the mesh was built somewhere else."""
import shutil
import tempfile
import unittest
from pathlib import Path

import numpy as np

import idle
import pack


class Rest(unittest.TestCase):
    def test_bounds_include_weighted_rest_on_every_level(self):
        mesh = np.zeros(2, pack.CORNER)
        mesh['pos'] = [[0, 0, 1], [1, 0, 2]]
        skin = np.zeros(2, pack.SKIN)
        skin['bones'][:, 1] = 1
        skin['weights'][:, :2] = [85, 170]
        rest = np.tile(np.eye(3, 4), (2, 1, 1))
        rest[1, :, 3] = [6, 0, 9]
        model = {'radius': 2, 'high': 3, 'levels': [{'corners': [0, 1]}, {'corners': [1, 1]}]}
        pack.include_rest({'piece': model}, mesh, skin, rest)
        self.assertEqual((model['radius'], model['high']), (5, 8))

    def test_idle_follows_a_shift_of_the_resting_figure(self):
        for unit in ('foot', 'cavalry', 'elephant'):
            with self.subTest(unit=unit), tempfile.TemporaryDirectory() as tmp:
                folder = Path(tmp)
                original = idle.PACKS / f'unit-{unit}'
                for file in ('manifest.json', 'mesh.v', 'skin.v'):
                    shutil.copyfile(original / file, folder / file)
                poses, listed = idle.made(original, unit)
                first = listed['clips']['idle']['first']
                # Move every bone except the stone sideways, in the resting row alone.
                shift = [5., -4., 0.]
                poses[0, 1:, :, 3] += shift
                poses.tofile(folder / 'poses.f32')
                actual, _ = idle.made(folder, unit)
                poses[first:, 1:, :, 3] += shift
                # Elephant joints are rounded to 1/256 map unit in moves.py.
                tolerance = .01 if unit == 'elephant' else 1e-4
                np.testing.assert_allclose(actual, poses, atol=tolerance)


if __name__ == '__main__':
    unittest.main()
