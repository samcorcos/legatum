"""python3 -m unittest discover -s tools/art/tabletop (needs numpy)"""
import unittest

from roll import loosened

SHAFT, SHIELD = 19, 20
HELD = [{SHAFT: 1., SHIELD: 6.}] * 5


class Grip(unittest.TestCase):
    def test_a_palm_that_goes_from_its_shaft_to_another_thing_has_let_go(self):
        now = HELD[:2] + [{SHAFT: 4., SHIELD: .3}] + HELD[3:]
        self.assertEqual(loosened(HELD, now), (2, SHAFT, 1.5, 4.))

    def test_a_palm_may_give_a_little(self):
        now = HELD[:2] + [{SHAFT: 1.4, SHIELD: .3}] + HELD[3:]
        self.assertIsNone(loosened(HELD, now))


if __name__ == '__main__':
    unittest.main()
