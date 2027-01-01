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

    def test_a_standing_arm_moves_as_one(self):
        """The Scout's elbow once opened and closed by 48 degrees while he stood, and swivelled about his nearly straight arm."""
        for unit, (held, *_) in idle.UNITS.items():
            poses, listed = idle.made(idle.PACKS / f'unit-{unit}', unit)
            clips, poses = listed['clips'], poses.astype(float)
            joints = idle.joints(np.concatenate([poses[c['first']:][:c['count']] for name, c in clips.items() if name != 'idle' and not name.startswith('fall')]))
            rows = poses[clips['idle']['first']:][:clips['idle']['count']]
            both = any(len(hands) == 2 for hands, *_ in held)
            for side in 'lr':
                with self.subTest(unit=unit, side=side):
                    names = [f'{b}_{side}' for b in ('upperarm', 'lowerarm', 'hand')]
                    bones = [rows[:, idle.BONES.index(b)] for b in names]
                    places = [m[..., :3] @ joints[b] + m[..., 3] for b, m in zip(names, bones)]
                    upper, lower = (d / np.linalg.norm(d, axis=1, keepdims=True) for d in (places[1] - places[0], places[2] - places[1]))
                    bend = np.degrees(np.arccos(np.clip((upper * lower).sum(1), -1, 1)))
                    self.assertGreater(bend.min(), 4)
                    self.assertLess(np.ptp(bend), 20 if both else 9)
                    step = np.einsum('nji,njk->nik', bones[0][..., :3], bones[1][..., :3])
                    turn = np.einsum('nij,nij->n', step, np.roll(step, 1, 0))
                    self.assertLess(np.degrees(np.arccos(np.clip((turn - 1) / 2, -1, 1))).max(), 9)


if __name__ == '__main__':
    unittest.main()
