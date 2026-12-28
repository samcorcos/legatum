"""Egypt's Chariot Archer (assets/tabletop/unit-chariot): its size, its shot and how it stands and walks, blended between its poses as the
renderer blends them."""
import json
import math
import struct
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / "assets/tabletop/unit-chariot"
SIZES = json.loads((ROOT / "tools/art/tabletop/chariot-parts.json").read_text())
METRE = 12
STONE = 2.772
# BONES in tools/art/tabletop/chariot.py.
CAR, WHEELS = 1, (2, 3)
HAND, DRAW_HAND, BOW, STRINGS, ARROW = 45, 48, 49, {52, 53}, 54
# Rows of the shot. The arrow leaves in row 14; it is gone from the first to the last of GONE, and the next is on the string at NOCKED.
LOOSES, GONE, NOCKED = 14, (15, 21), 29
PARTS = 4
# Where two bones of an arm meet, as they were built. The driver's arms are the last four.
JOINTS = {(41, 43): (-3.764, -10.701, 25.829), (43, 44): (-6.043, -7.993, 25.855), (44, 45): (-8.403, -6.098, 26.832),
          (41, 46): (-2.097, -14.628, 25.606), (46, 47): (0.156, -13.123, 27.883), (47, 48): (-2.587, -12.189, 26.574),
          (58, 59): (6.578, -10.729, 22.341), (59, 60): (5.151, -7.904, 22.642), (61, 62): (0.122, -10.729, 22.341), (62, 63): (1.549, -7.904, 22.642)}
GRIP = (-9.102, -5.363, 26.729)


def turned(a, b):
    """Degrees between two rows of one bone."""
    trace = sum(a[k] * b[k] for k in (0, 1, 2, 4, 5, 6, 8, 9, 10))
    return math.degrees(math.acos(max(-1, min(1, (trace - 1) / 2))))


class Chariot(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.listed = json.loads((PACK / "manifest.json").read_text())
        cls.places = [row[:3] for row in struct.iter_unpack("<3f12x", (PACK / "mesh.v").read_bytes())]
        cls.holds = [{b: s / 255 for b, s in zip(row[:4], row[4:]) if s} for row in struct.iter_unpack("<8B", (PACK / "skin.v").read_bytes())]
        order = [i for i, in struct.iter_unpack("<H", (PACK / "mesh.i").read_bytes())]
        numbers = [v for v, in struct.iter_unpack("<f", (PACK / "poses.f32").read_bytes())]
        cls.poses = [[numbers[i + k:i + k + 12] for k in range(0, cls.listed["bones"] * 12, 12)]
                     for i in range(0, len(numbers), cls.listed["bones"] * 12)]
        cls.levels = []
        for level in cls.listed["models"]["chariot"]["levels"]:
            first, (start, count) = level["corners"][0], level["indices"]
            corners = [first + i for i in order[start:start + count]]
            cls.levels.append([corners[i:i + 3] for i in range(0, count, 3)])

    def carried(self, point, bone, row):
        """Where a bone takes a point, at a row or part of the way to the next."""
        whole = min(int(row), len(self.poses) - 2)
        part, p = row - whole, (*point, 1)
        a, b = self.poses[whole][bone], self.poses[whole + 1][bone]
        return [sum(p[n] * (a[k + n] * (1 - part) + b[k + n] * part) for n in range(4)) for k in (0, 4, 8)]

    def at(self, corner, row):
        moved = [(share, self.carried(self.places[corner], bone, row)) for bone, share in self.holds[corner].items()]
        return [sum(share * p[k] for share, p in moved) for k in range(3)]

    def corners(self, level, bones):
        """The corners of one copy that hang on any of these bones."""
        return sorted({c for t in self.levels[level] for c in t if bones & set(self.holds[c])})

    def shot(self, first=0, last=None):
        """Rows of the shot, at quarters, counted in the whole list of poses."""
        clip = self.listed["clips"]["strike"]
        last = clip["count"] - 1 if last is None else last
        return [clip["first"] + first + i / PARTS for i in range((last - first) * PARTS + 1)]

    def test_it_has_the_sizes_of_surviving_chariots(self):
        metres, given = SIZES["metres"], SIZES["published_metres"]
        for name in ("wheel diameter", "track", "nave length", "body width", "body depth", "pole"):
            low, high = given[name]
            self.assertTrue(low <= metres[name] <= high, name)
        wheels = [[self.places[c] for c in self.corners(0, {bone})] for bone in WHEELS]
        wide = lambda points, k: max(p[k] for p in points) - min(p[k] for p in points)
        middle = lambda points, k: (max(p[k] for p in points) + min(p[k] for p in points)) / 2
        for wheel in wheels:
            for k in (1, 2):
                self.assertAlmostEqual(wide(wheel, k) / METRE / metres["wheel diameter"], 1, delta=0.05)
            self.assertAlmostEqual(wide(wheel, 0) / METRE / metres["nave length"], 1, delta=0.05)
            self.assertAlmostEqual(min(p[2] for p in wheel), STONE, delta=0.1)
        self.assertAlmostEqual((middle(wheels[0], 0) - middle(wheels[1], 0)) / METRE / metres["track"], 1, delta=0.05)

    def test_it_keeps_to_its_budget(self):
        self.assertTrue(all(len(t) <= most for t, most in zip(self.levels, SIZES["limits"]["triangles"], strict=True)))
        self.assertLessEqual(sum(f.stat().st_size for f in PACK.iterdir()), SIZES["limits"]["bytes"])

    def test_nothing_else_is_joined_to_the_arrow(self):
        for n, level in enumerate(self.levels):
            held = [t for t in level if any(ARROW in self.holds[c] for c in t)]
            self.assertTrue(held, f"copy {n} has no arrow")
            for t in held:
                self.assertEqual([self.holds[c] for c in t], [{ARROW: 1}] * 3, f"copy {n}: triangle {t}")

    def test_the_arrow_is_whole_until_it_flies_and_then_gone_until_the_next_is_taken(self):
        """The page draws the one that flies (0.35 of the way through). A second one hung in the air ahead of the horses."""
        clip = self.listed["clips"]["strike"]
        self.assertEqual(LOOSES / (clip["count"] - 1), clip["hit"])
        for n in range(3):
            corners = self.corners(n, {ARROW})
            long = lambda row: max(max(axis) - min(axis) for axis in zip(*(self.at(c, row) for c in corners)))
            size = lambda row: math.dist(*(self.carried(p, ARROW, row) for p in ((0, 0, 0), (0, 1, 0))))
            for row in self.shot(0, LOOSES) + self.shot(GONE[1] + 1):
                self.assertAlmostEqual(size(row), 1, delta=0.08, msg=f"copy {n}, row {row}")
            for row in self.shot(*GONE):
                self.assertLess(long(row), 0.01, f"copy {n}, row {row}: the arrow shows")

    def test_the_nock_stays_on_the_string_while_it_is_drawn(self):
        for n in range(3):
            string = [c for c in self.corners(n, STRINGS) if STRINGS <= set(self.holds[c])] or self.corners(n, STRINGS)
            nock, end = min(((a, b) for a in string for b in self.corners(n, {ARROW})), key=lambda e: math.dist(self.at(e[0], 0), self.at(e[1], 0)))
            for row in [0, *self.shot(0, LOOSES), *self.shot(NOCKED)]:
                self.assertLess(math.dist(self.at(nock, row), self.at(end, row)), 0.45, f"copy {n}, row {row}")

    def test_nothing_that_lives_snaps_round(self):
        """app/src/map/tableStrike.test.ts allows people and riders 70 degrees a row, and looks at their first bones only. His draw arm once
        rolled over by 175 as he set the next arrow on the string."""
        for name, clip in self.listed["clips"].items():
            for row in range(clip["first"], clip["first"] + clip["count"] - 1):
                for bone in set(range(self.listed["bones"])) - STRINGS - {ARROW}:
                    turn = turned(self.poses[row][bone], self.poses[row + 1][bone])
                    self.assertLessEqual(turn, 50, f"{name}, bone {bone}, after row {row - clip['first']}")

    def test_the_arms_stay_whole_and_the_hands_hold(self):
        for row in range(len(self.poses)):
            for (one, other), place in JOINTS.items():
                self.assertLess(math.dist(self.carried(place, one, row), self.carried(place, other, row)), 0.05, f"row {row}: bones {one} and {other} come apart")
            self.assertLess(math.dist(self.carried(GRIP, HAND, row), self.carried(GRIP, BOW, row)), 0.05, f"row {row}: the bow is out of his hand")

    def test_the_reins_end_in_the_drivers_hands(self):
        for n in range(3):
            for hand in (60, 63):
                self.assertTrue(any(0 < self.holds[c][hand] < 1 for c in self.corners(n, {hand})), f"copy {n}: no rein in hand {hand}")

    def test_a_hoof_that_bears_weight_stands_still(self):
        """Always, but on the march while it swings, and in the fall."""
        gait, march = self.listed["gait"], self.listed["clips"]["march"]
        self.assertEqual(len(gait["feet"]), 8)
        for foot in gait["feet"]:
            hoof = foot["bones"][-1]
            soles = [c for c in self.corners(0, {hoof}) if self.at(c, 0)[2] < STONE + 0.6]
            self.assertGreater(len(soles), 3, f"bone {hoof} doesn't stand on the stone")
            up = 0
            for name in ("strike", "march", "idle"):
                clip = self.listed["clips"][name]
                for i in range(clip["count"]):
                    off = max(math.dist(self.at(c, clip["first"] + i), self.at(c, 0)) for c in soles)
                    if name == "march" and (i / clip["count"] - foot["lift"]) % 1 < foot["swing"]:
                        up = max(up, off)
                    else:
                        self.assertLess(off, 0.05, f"{name} row {i}: hoof {hoof}")
            self.assertGreater(up, 1, f"hoof {hoof} never leaves the stone")
        self.assertEqual([w["bone"] for w in gait["wheels"]], list(WHEELS))
        # The renderer turns the wheels by the ground they cover, so no clip may.
        for i in range(march["count"]):
            for bone in WHEELS:
                self.assertEqual(self.poses[march["first"] + i][bone], self.poses[0][bone])


if __name__ == "__main__":
    unittest.main()
