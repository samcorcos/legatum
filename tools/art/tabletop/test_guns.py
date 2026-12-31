"""Rest, idle and strike checks for the six packs built by rests/guns.py."""
import json
import unittest

import numpy as np

from rests import guns
from units import shafts


class Guns(unittest.TestCase):
    def test_packs(self):
        for name in guns.UNITS:
            with self.subTest(unit=name):
                guns.verify(guns.PACKS / f'unit-{name}', name)

    def test_arm_turns(self):
        # Maximum turn between neighbouring poses of either arm, rounded up to
        # whole degrees from the original clips. Include the walk's wraparound.
        limits = {
            'phalangite': (13, 6, 34),
            'pikeman': (15, 1, 27),
            'musketman': (36, 1, 38),
            'rifleman': (32, 1, 33),
            'infantry': (39, 5, 15),
            'scout': (44, 12, 21),
        }
        for name, bounds in limits.items():
            folder = guns.PACKS / f'unit-{name}'
            manifest = json.loads((folder / 'manifest.json').read_text())
            poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, manifest['bones'], 3, 4)
            for key, limit in zip(('strike', 'march', 'fall'), bounds):
                clip = manifest['clips'][key]
                arms = poses[clip['first']:][:clip['count'], [7, 8, 9, 13, 14, 15], :, :3].astype(float)
                if key == 'march':
                    arms = np.concatenate([arms, arms[:1]])
                cosine = ((arms[1:] * arms[:-1]).sum((2, 3)) - 1) / 2
                degrees = np.degrees(np.arccos(np.clip(cosine, -1, 1)))
                with self.subTest(unit=name, clip=key):
                    self.assertLessEqual(degrees.max(), limit)

    def test_the_caliver_turns_evenly(self):
        """The Arquebusier brings it up and takes it back at 21 degrees a film frame (two rows) or less. It was 28."""
        folder = guns.PACKS / 'unit-arquebusier'
        manifest = json.loads((folder / 'manifest.json').read_text())
        poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, manifest['bones'], 3, 4)
        clip = manifest['clips']['strike']
        gun = poses[clip['first']:][:clip['count'], 19, :, :3].astype(float)
        cosine = ((gun[2:] * gun[:-2]).sum((1, 2)) - 1) / 2
        self.assertLessEqual(np.degrees(np.arccos(np.clip(cosine, -1, 1))).max(), 21)

    def test_carried_weapons_clear_the_stride(self):
        # The Musketman's fork and the Scout's staff have their own bones.
        for name in guns.UNITS:
            weapons = {'scout': [20], 'musketman': [19, 21]}.get(name, [19])
            for bone in weapons:
                with self.subTest(unit=name, bone=bone):
                    hits = shafts.look(guns.PACKS / f'unit-{name}', weapon=bone, clips={'march'})
                    self.assertFalse(hits, hits[:5])
