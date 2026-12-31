"""python3 -m unittest discover -s tools/art/tabletop (needs numpy)

Six men at ease, read from their packs (rests/throwers.py): they stand on the stone with a hand on the weapon, leave from there and come
back to it, and the blow itself is the one it was."""
import hashlib
import json
import sys
import unittest
from concurrent.futures import ProcessPoolExecutor
from unittest import mock

import numpy as np

from idle import BONES, PACKS, at, corners

sys.path.insert(0, str(PACKS.parents[1] / 'tools/art/tabletop/units'))
import shafts  # noqa: E402

B = {b: i for i, b in enumerate(BONES)}
STONE = 2.772
# The rows about the hit, from 28 % to 45 % of the blow, as bytes. A change of these is a change of the blow.
BLOWS = {
    'barbarian-spearman': 'c2ebbc9ed2fca534', 'gaesatae': '23f15a3b11c260f9',
    'peltast': 'cf01d8e341312969', 'tagmatic-soldier': 'c08a7ead0ef3e68f',
    'eagle-warrior': '82dca5f73b2a154e', 'warakaq': '5cad056dca2e01a5',
}
GROUNDED = 'gaesatae', 'tagmatic-soldier'  # Whose spear stands on the stone at ease and is lifted well clear of it to march.


class Rests(unittest.TestCase):
    @staticmethod
    def packs():
        for name in BLOWS:
            folder = PACKS / f'unit-{name}'
            told = json.loads((folder / 'manifest.json').read_text())
            rows = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, told['bones'], 3, 4)
            clip = {n: rows[c['first']:][:c['count']] for n, c in told['clips'].items()}
            yield name, folder, rows[0], clip

    def test_the_blow_and_the_fall_leave_from_rest(self):
        for name, _, rest, clip in self.packs():
            for row in (clip['strike'][0], clip['strike'][-1], clip['fall'][0]):
                self.assertLess(np.abs(row - rest).max(), 1e-3, name)

    def test_the_rows_about_the_hit_are_as_they_were(self):
        for name, _, _, clip in self.packs():
            last = len(clip['strike']) - 1
            rows = clip['strike'][int(np.floor(.28 * last)):int(np.ceil(.45 * last)) + 1]
            self.assertEqual(hashlib.sha256(rows.tobytes()).hexdigest()[:16], BLOWS[name], name)

    def test_both_feet_are_flat_on_the_stone_and_he_stands_up(self):
        for name, folder, rest, _ in self.packs():
            for s in 'lr':
                sole = corners(folder, B[f'foot_{s}'])
                stood = at_all(rest[B[f'foot_{s}']], sole)
                self.assertLess(np.abs(stood[:, 2] - sole[:, 2]).max(), .02, name)  # As the mesh was built, on the stone.
                self.assertAlmostEqual(stood[:, 2].min(), STONE, delta=.2, msg=name)
                self.assertLess(np.hypot(*stood[stood[:, 2] < STONE + 1][:, :2].T).max(), 10.8, name)

    def test_each_hand_is_on_what_it_holds(self):
        for name, folder, rest, clip in self.packs():
            for hand, thing in (('hand_r', 19), ('hand_l', 20)):
                fist = corners(folder, B[hand])
                middle = (fist.min(0) + fist.max(0)) / 2
                held = corners(folder, thing)
                way = np.linalg.svd(held - held.mean(0), full_matrices=False)[2][0]
                for row in (rest, clip['march'][0], clip['march'][24]):
                    palm = np.linalg.solve(row[thing][:, :3], at(row[B[hand]], middle) - row[thing][:, 3])
                    if name != 'warakaq' and thing == 19:  # The shaft goes through his fist.
                        far = (palm - held.mean(0)) - way * (way @ (palm - held.mean(0)))
                        self.assertLess(np.linalg.norm(far), 1.2, name)
                    else:
                        self.assertLess(np.linalg.norm(palm - middle), 1e-3, name)

    def test_a_grounded_spear_stands_on_the_stone_and_is_lifted_to_march(self):
        for name, folder, rest, clip in self.packs():
            if name in GROUNDED:
                spear = corners(folder, 19)
                self.assertAlmostEqual(at_all(rest[19], spear)[:, 2].min(), STONE, delta=.15, msg=name)
                self.assertGreater(min(at_all(row[19], spear)[:, 2].min() for row in clip['march']), STONE + .5, name)

    def test_a_man_who_is_hit_does_not_lift_his_weapon_first(self):
        for name, folder, rest, clip in self.packs():
            if name in ('gaesatae', 'peltast', 'tagmatic-soldier', 'eagle-warrior'):
                held = corners(folder, 19)
                top = at_all(rest[19], held)[:, 2].max()
                self.assertLess(max(at_all(row[19], held)[:, 2].max() for row in clip['fall']), top + 2, name)

    def test_a_dropped_weapon_stays_near_the_hand(self):
        """From the middle of the hand to the nearest place between butt and tip, in every row of the fall."""
        for name, folder, _, clip in self.packs():
            if name in GROUNDED:
                fist, (butt, tip) = corners(folder, B['hand_r']), shafts.butt_and_tip(corners(folder, 19))
                shaft = butt + np.linspace(0, 1, 200)[:, None] * (tip - butt)
                palm = (fist.min(0) + fist.max(0)) / 2
                far = [np.linalg.norm(at_all(row[19], shaft) - at(row[B['hand_r']], palm), axis=1).min() for row in clip['fall']]
                self.assertLess(max(far), 9, f'{name}, row {np.argmax(far)}')

    def test_a_thrown_spear_is_not_looked_for(self):
        """The Peltast's spear has no length while it flies. The search for crossings leaves those rows out."""
        with np.errstate(all='raise'):
            self.assertEqual(shafts.look(PACKS / 'unit-peltast', clips=['strike']), [])

    def test_no_arm_snaps_round_between_two_rows(self):
        for name, _, _, clip in self.packs():
            for told in ('march', 'strike', 'fall'):
                arms = clip[told][:, [B[f'{b}_{s}'] for b in ('upperarm', 'lowerarm', 'hand') for s in 'lr'], :, :3].astype(float)
                trace = np.einsum('nbij,nbij->nb', arms[1:], arms[:-1])
                turn = np.degrees(np.arccos(np.clip((trace - 1) / 2, -1, 1)))
                self.assertLess(turn.max(), 45, f'{name}, {told}, row {turn.max(1).argmax()}')  # The old blows turn a hand up to 43.

    def test_the_long_spear_turns_evenly(self):
        for name, folder, _, clip in self.packs():
            if name == 'barbarian-spearman':
                held = corners(folder, 19)
                way = np.linalg.svd(held - held.mean(0), full_matrices=False)[2][0]
                ways = clip['strike'][::2, 19, :, :3] @ way  # A film frame is two rows.
                turn = np.degrees(np.arccos(np.clip((ways[1:] * ways[:-1]).sum(1), -1, 1)))
                self.assertLess(turn.max(), 22)  # It was 35.

    def test_only_a_contact_on_the_list_passes(self):
        self.assertEqual(shafts.rows_of('3-4.5 8'), {3, 3.5, 4, 4.5, 8})
        folder, found = PACKS / 'unit-infantry', [('fall', row, 'base', 0.) for row in (10, 14, 20)]

        def rows(told):
            listed = [(19, 'fall', 'base', told, '')] if told else []
            with mock.patch.dict(shafts.KNOWN, infantry=listed), mock.patch.object(shafts, 'look', return_value=found):
                return [sorted(r for rows in kind.values() for r in rows) for kind in shafts.check(folder)]

        self.assertEqual(rows('9-20'), [[10, 14, 20], []])
        self.assertEqual(rows('10 20'), [[10, 20], [14]])  # A contact in a gap between listed rows is new.
        self.assertEqual(rows(''), [[], [10, 14, 20]])

    def test_no_weapon_goes_through_a_man(self):
        shafted = [PACKS / f'unit-{name}' for name in BLOWS if name != 'warakaq']  # A sling is no shaft.
        with ProcessPoolExecutor(4) as workers:
            for folder, found in zip(shafted, workers.map(shafts.look, shafted)):
                self.assertEqual(sorted({f[:3] for f in found}), [], folder.name)

    def test_no_joint_opens(self):
        import idle
        for name, _, _, clip in self.packs():
            with self.subTest(name):
                idle.joints(np.concatenate([clip['march'], clip['strike'], clip['fall'][:20]]).astype(float))


def at_all(bone, points):
    return points @ bone[:, :3].T + bone[:, 3]


if __name__ == '__main__':
    unittest.main()
