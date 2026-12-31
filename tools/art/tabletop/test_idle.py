"""The idle must follow pose zero even when the mesh was built somewhere else."""
import shutil
import tempfile
import unittest
from pathlib import Path

import numpy as np

import idle


class Rest(unittest.TestCase):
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
