"""Read the three foot archers from the shipped packs, without the builder's Git history."""

import hashlib
import json
import unittest

import numpy as np

import idle
import roll


# SHA-256 of strike rows 21 through 35 in be8a55bcc9, the release and its neighbouring rows.
RELEASE = {
    'archer': '493d8436f6db74971741884475db9486d767d53095e7e5ca5ce2dc12875a45b2',
    'composite-archer': '69b67fb03acbd3b14ef487a379340621e0bfdb4d63a80bce766549664b9b71e1',
    'barbarian-archer': 'a05756d9ab21c0d2d718c73629a1cf44333b961c7aad6b8fa2d615285ad8df6d',
}


class Bows(unittest.TestCase):
    def test_from_rest_through_release_and_back(self):
        for name, digest in RELEASE.items():
            with self.subTest(name=name):
                folder = idle.PACKS / f'unit-{name}'
                m = json.loads((folder / 'manifest.json').read_text())
                poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, m['bones'], 3, 4)
                c = m['clips']['strike']
                rows = poses[c['first'] :][: c['count']]
                self.assertEqual(hashlib.sha256(rows[21:36]).hexdigest(), digest)
                for row in (rows[0], rows[-1], poses[m['clips']['fall']['first']]):
                    np.testing.assert_array_equal(row, poses[0])
                for b in (12, 18):
                    foot = poses[0, b]
                    boot = idle.corners(folder, b) @ foot[:, :3].T + foot[:, 3]
                    self.assertAlmostEqual(boot[:, 2].min(), m['base']['high'], delta=0.16)
                    # A kneeling boot can touch the stone with just its toe.
                    # Both ends of the boot must be down, whichever way it points.
                    xy = boot[:, :2] - boot[:, :2].mean(0)
                    along = xy @ np.linalg.svd(xy, full_matrices=False)[2][0]
                    for end in (along, -along):
                        bottom = boot[end > end.max() - 0.2 * np.ptp(end), 2].min()
                        self.assertAlmostEqual(bottom, m['base']['high'], delta=0.3)
                    start = m['clips']['idle']['first']
                    np.testing.assert_array_equal(poses[start:, b], np.broadcast_to(foot, poses[start:, b].shape))
                # The bow stays in the left hand. The nock, string and right hand
                # meet at one point from the moment he nocks until he lets go.
                palm = idle.palm(folder, 9)
                diff = rows[:, 9] - rows[:, 19]
                self.assertLess(np.linalg.norm(diff[:, :, :3] @ palm + diff[:, :, 3], axis=1).max(), 0.5)
                nock = roll.joint(rows[12:28], 15, 22)
                if name == 'barbarian-archer':
                    # The arrow used to pass through his bracer as he nocked it.
                    # Measure the shaft's clearance from the wrist even between rows.
                    wrist = roll.joint(rows, 8, 9)
                    shaft = idle.corners(folder, 24)
                    axis = np.linalg.svd(shaft - shaft.mean(0), full_matrices=False)[2][0]
                    for row in [*rows[11:20], *((rows[11:19] + rows[12:20]) / 2)]:
                        way = row[24, :, :3] @ axis
                        offset = idle.at(row[9], wrist) - idle.at(row[24], nock)
                        self.assertGreater(np.linalg.norm(np.cross(way, offset)) / np.linalg.norm(way), 0.65)
                for b in (23, 24):
                    diff = rows[12:28, b] - rows[12:28, 15]
                    np.testing.assert_allclose(diff[:, :, :3] @ nock + diff[:, :, 3], 0, atol=1e-4)
                # The two ends point in opposite directions from the nock at rest.
                ends = []
                for b in (22, 23):
                    string = idle.corners(folder, b)
                    tip = string[np.linalg.norm(string - nock, axis=1) > 1].mean(0)
                    direction = poses[0, b, :, :3] @ (tip - nock)
                    ends.append(direction / np.linalg.norm(direction))
                self.assertLess(ends[0] @ ends[1], -0.999)
                self.assertLess(np.linalg.norm(poses[0, 24, :, :3]), 0.002)
                if name == 'composite-archer':
                    # The rear foot lands before the knee, and stays down through release.
                    np.testing.assert_allclose(rows[7:38, 18] - rows[7, 18], 0, atol=1e-5)
                    knee = roll.joint(rows, 16, 17)
                    shin = rows[11:38, 17]
                    path = shin[:, :, :3] @ knee + shin[:, :, 3]
                    self.assertLess(np.linalg.norm(path - path[0], axis=1).max(), 0.1)
                # Fastest turn in each original strike, in degrees per row (rounded up).
                limit = {'archer': 47.84, 'barbarian-archer': 46.47, 'composite-archer': 39.54}
                self.assertLess(max(roll.steps(rows, b).max() for b in range(1, 22)), limit[name])
                for clip, cap in [('fall', 17 if name == 'composite-archer' else 37), ('march', 4)]:
                    c = m['clips'][clip]
                    motion = poses[c['first'] :][: c['count']]
                    if c.get('loop'):
                        motion = np.concatenate([motion, motion[:1]])
                    self.assertLess(max(roll.steps(motion, b).max() for b in (7, 8, 9, 13, 14, 15)), cap)
