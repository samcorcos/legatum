"""Egypt's Chariot Archer (assets/tabletop/unit-chariot): its size, its shot and how it stands and walks, blended between its poses as the
renderer blends them."""
import hashlib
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
LOOSES, GONE, NOCKED = 14, (15, 20), 31
PARTS = 4
# The archer: hips, chest, head and his bow arm down to the hand.
BODY = {40, 41, 42, 43, 44, 45}
# The quiver's foot and the way up it, its length, and how wide it is at the foot and at the mouth.
QUIVER, UP, DEEP, WIDE = (-7.15, -13.5, 9.302), (-0.03977, -0.09942, 0.99425), 7.44, (0.62, 0.98)
TAKES, CLEARS = 21, 26
# The middle of the closed drawing hand.
PALM = (-3.298, -11.509, 26.899)
# Where two bones of an arm meet, as they were built. The driver's arms are the last four.
JOINTS = {(41, 43): (-3.764, -10.701, 25.829), (43, 44): (-5.943, -7.967, 25.277), (44, 45): (-8.403, -6.098, 26.032),
          (41, 46): (-2.097, -14.628, 25.606), (46, 47): (0.153, -13.057, 27.842), (47, 48): (-2.734, -12.339, 26.719),
          (58, 59): (6.578, -10.729, 22.341), (59, 60): (5.151, -7.904, 22.642), (61, 62): (0.122, -10.729, 22.341), (62, 63): (1.549, -7.904, 22.642)}
GRIP = (-9.102, -5.363, 25.929)
# His bow with its string, and the bones of both horses' legs.
BOWS = {49, 50, 51, 52, 53}
LEGS = {first + k for first in (4, 22) for k in range(5, 17)}


def meets(a, b, triangle):
    """Whether the line from a to b passes through a triangle."""
    p, q, r = triangle
    minus = lambda u, v: [i - j for i, j in zip(u, v)]
    dot = lambda u, v: sum(i * j for i, j in zip(u, v))
    cross = lambda u, v: [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    way, one, two = minus(b, a), minus(q, p), minus(r, p)
    h = cross(way, two)
    size = dot(one, h)
    if abs(size) < 1e-9:
        return False
    s = minus(a, p)
    u, side = dot(s, h) / size, cross(s, one)
    v, far = dot(way, side) / size, dot(two, side) / size
    return u >= 0 and v >= 0 and u + v <= 1 and 0 <= far <= 1


def turned(a, b):
    """Degrees between two rows of one bone."""
    trace = sum(a[k] * b[k] for k in (0, 1, 2, 4, 5, 6, 8, 9, 10))
    return math.degrees(math.acos(max(-1, min(1, (trace - 1) / 2))))


class Chariot(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.listed = json.loads((PACK / "manifest.json").read_text())
        cls.fall = cls.listed["clips"]["fall"]["first"]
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

    def test_rest_and_release(self):
        clip = self.listed["clips"]["strike"]
        for row in (clip["first"], clip["first"] + clip["count"] - 1, self.fall):
            self.assertEqual(self.poses[0], self.poses[row])
        # Preserve the release and the positions used by the projectile trials.
        raw = (PACK / "poses.f32").read_bytes()
        width = self.listed["bones"] * 48
        a, b = (clip["first"] + i for i in (11, 19))
        self.assertEqual(hashlib.sha256(raw[a*width:b*width]).hexdigest(),
                         "975ac9721963b2d5361216b8694f0fd5d284d2c42114d89a4620fa5b18ff878c")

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

    def shaft(self, level, row):
        """The long edges of the arrow's shaft: the triangles of the arrow with the longest sides."""
        edges = {}
        for t in self.levels[level]:
            if ARROW in self.holds[t[0]]:
                for k in range(3):
                    a, b = sorted((t[k], t[k - 1]), key=lambda c: self.places[c])
                    edges[self.places[a], self.places[b]] = (a, b)
        long = max(math.dist(*e) for e in edges)
        return [(self.at(a, row), self.at(b, row)) for e, (a, b) in edges.items() if math.dist(*e) > 0.98 * long]

    def test_the_bow_clears_the_rail_and_driver_on_the_return(self):
        def bounds(points):
            return [(min(axis), max(axis)) for axis in zip(*points)]

        def overlaps(a, b):
            return all(lo <= high and low <= hi for (lo, hi), (low, high) in zip(a, b))

        for n, level in enumerate(self.levels):
            bow = self.corners(n, BOWS)
            obstacles = self.corners(n, {CAR, *range(55, 64)})
            obstacle_set, bow_set = set(obstacles), set(bow)
            bow_faces = [t for t in level if all(c in bow_set for c in t)]
            car_faces = [t for t in level if all(c in obstacle_set for c in t)]
            for row in self.shot(28, 36):
                points = {i: self.at(i, row) for i in bow + obstacles}
                box = bounds(points[c] for c in bow)
                # A rail can cross the bow even when both of its ends are outside the box.
                faces = [[points[c] for c in t] for t in car_faces]
                faces = [(f, bounds(f)) for f in faces if overlaps(box, bounds(f))]
                for t in bow_faces:
                    triangle = [points[c] for c in t]
                    span = bounds(triangle)
                    for face, limits in faces:
                        if overlaps(span, limits):
                            self.assertFalse(any(meets(a[i-1], a[i], b) for a,b in ((face,triangle),(triangle,face))
                                                 for i in range(3)), f"copy {n}, row {row}: bow hits car or driver")

    def test_the_arrow_goes_through_nobody(self):
        """It went through his bow forearm, at rest and as it left (#3759)."""
        first = self.listed["clips"]["strike"]["first"]
        for n, level in enumerate(self.levels):
            body = [t for t in level if set(self.holds[t[0]]) <= BODY and set(self.holds[t[1]]) <= BODY]
            corners = {c for t in body for c in t}
            for row in range(len(self.poses)):
                if first + GONE[0] <= row <= first + GONE[1]:
                    continue
                now = {c: self.at(c, row) for c in corners}
                shaft = self.shaft(n, row)
                self.assertGreaterEqual(len(shaft), 3)
                for t in body:
                    self.assertFalse(any(meets(a, b, [now[c] for c in t]) for a, b in shaft), f"copy {n}, row {row}: through what hangs on {self.holds[t[0]]}")

    def test_he_never_lets_go_of_the_arrow(self):
        """As he set it on the string his arm was too short, and the arrow hung in the air."""
        first = self.listed["clips"]["strike"]["first"]
        for n in range(3):
            for i in [*range(LOOSES + 1), *range(TAKES, self.listed["clips"]["strike"]["count"])]:
                palm = self.carried(PALM, DRAW_HAND, first + i)
                gap = min(math.dist(palm, [p + (q - p) * k / 20 for p, q in zip(a, b)]) for a, b in self.shaft(n, first + i) for k in range(21))
                self.assertLess(gap, 0.6, f"copy {n}, row {i}")

    def test_the_next_arrow_comes_up_out_of_the_quiver(self):
        first = self.listed["clips"]["strike"]["first"]
        for n in range(3):
            for i in range(TAKES, CLEARS + 1):
                for c in self.corners(n, {ARROW}):
                    off = [a - b for a, b in zip(self.at(c, first + i), QUIVER)]
                    up = sum(a * b for a, b in zip(off, UP))
                    self.assertGreater(up, 0, f"copy {n}, row {i}: out through the bottom")
                    if up < DEEP:
                        self.assertLess(math.dist(off, [up * k for k in UP]), WIDE[0] + (WIDE[1] - WIDE[0]) * up / DEEP, f"copy {n}, row {i}: out through the side")
                        self.assertLess(i, CLEARS, f"copy {n}: he swings it forward with its point still in the quiver")

    def test_the_nock_stays_on_the_string_while_it_is_drawn(self):
        for n in range(3):
            string = [c for c in self.corners(n, STRINGS) if STRINGS <= set(self.holds[c])] or self.corners(n, STRINGS)
            held = self.shot(LOOSES, LOOSES)[0]
            nock, end = min(((a, b) for a in string for b in self.corners(n, {ARROW})), key=lambda e: math.dist(self.at(e[0], held), self.at(e[1], held)))
            self.assertGreater(math.dist(self.at(nock, 0), self.at(end, 0)), 1)
            for row in [*self.shot(3, LOOSES), *self.shot(NOCKED, NOCKED)]:
                self.assertLess(math.dist(self.at(nock, row), self.at(end, row)), 0.45, f"copy {n}, row {row}")

    def test_nothing_that_lives_snaps_round(self):
        """app/src/map/tableStrike.test.ts allows people and riders 70 degrees a row, and looks at their first bones only. His draw arm once
        rolled over by 175 as he set the next arrow on the string."""
        for name, clip in self.listed["clips"].items():
            rows = list(range(clip["first"], clip["first"] + clip["count"]))
            if clip.get("loop"):
                rows.append(rows[0])
            for row, following in zip(rows, rows[1:]):
                for bone in set(range(self.listed["bones"])) - STRINGS - {ARROW}:
                    turn = turned(self.poses[row][bone], self.poses[following][bone])
                    self.assertLessEqual(turn, 50, f"{name}, bone {bone}, after row {row - clip['first']}")

    def test_the_arms_stay_whole_and_the_hands_hold(self):
        for row in range(len(self.poses)):
            for (one, other), place in JOINTS.items():
                self.assertLess(math.dist(self.carried(place, one, row), self.carried(place, other, row)), 0.05, f"row {row}: bones {one} and {other} come apart")
            if row not in range(self.fall + 1, self.fall + self.listed["clips"]["fall"]["count"]):
                self.assertLess(math.dist(self.carried(GRIP, HAND, row), self.carried(GRIP, BOW, row)), 0.05, f"row {row}: the bow is out of his hand")

    def test_the_bow_drops_when_he_falls(self):
        """It stayed stiff in his hand, up in the air."""
        last = self.fall + self.listed["clips"]["fall"]["count"] - 1
        for n in range(3):
            for things in (BOWS, {ARROW}):
                corners = self.corners(n, things)
                heights = [sum(self.at(c, row)[2] for c in corners) / len(corners) for row in range(self.fall, last + 1)]
                # The arrow may roll flat once it is down: a hair, not a lift.
                self.assertTrue(all(b < a + 0.03 for a, b in zip(heights, heights[1:])), f"copy {n}: {things} goes up: {heights}")
                lies = [self.at(c, last) for c in corners]
                self.assertTrue(all(STONE < z < STONE + 1.2 and math.hypot(x, y) < 20 for x, y, z in lies), f"copy {n}: {things} doesn't lie on the stone")

    def test_the_horses_are_round(self):
        """Fewer than half of the source's triangles, with normals worked out from those, looked cut with a knife. Near a leg's joint every
        edge between two triangles has to be soft: the same normal on both sides."""
        size = len((PACK / "mesh.v").read_bytes()) // 24
        normals = [struct.unpack_from("<3b", (PACK / "mesh.v").read_bytes(), 24 * i + 12) for i in range(size)]
        for n in range(3):
            points = {}
            for c in self.corners(n, LEGS):
                points.setdefault(tuple(round(v, 3) for v in self.places[c]), []).append(normals[c])
            hard = sum(any(sum(a * b for a, b in zip(one, other)) < 0.7 * math.hypot(*one) * math.hypot(*other) for one in near for other in near) for near in points.values())
            self.assertLess(hard / len(points), 0.12, f"copy {n}")

    def test_the_reins_end_in_the_drivers_hands(self):
        for n in range(3):
            for hand in (60, 63):
                self.assertTrue(any(0 < self.holds[c][hand] < 1 for c in self.corners(n, {hand})), f"copy {n}: no rein in hand {hand}")

    def test_the_team_trots_in_step(self):
        gait = self.listed["gait"]
        # The second horse is mirrored. Each diagonal pair should move with the same pair on the other horse.
        phase = {foot["bones"][-1]: foot["lift"] for foot in gait["feet"]}
        self.assertEqual(set(phase), {11, 14, 17, 20, 29, 32, 35, 38})
        for group in ((11, 20, 32, 35), (14, 17, 29, 38)):
            self.assertEqual(len({phase[k] for k in group}), 1)
        self.assertAlmostEqual(abs(phase[11] - phase[14]), 0.5)
        self.assertTrue(all(foot["swing"] == 0.5 for foot in gait["feet"]))

    def test_a_supporting_hoof_passes_under_the_horse(self):
        """A stationary hoof on a moving stone slides with it. Require a level, even sweep during contact."""
        gait, march = self.listed["gait"], self.listed["clips"]["march"]
        self.assertEqual(len(gait["feet"]), 8)
        for foot in gait["feet"]:
            hoof = foot["bones"][-1]
            soles = [c for c in self.corners(0, {hoof}) if self.at(c, 0)[2] < STONE + 0.6]
            self.assertGreater(len(soles), 3, f"bone {hoof} doesn't stand on the stone")
            clip = self.listed["clips"]["strike"]
            # They widen their stance for the shot. Each foot must lift before it moves.
            rows = range(clip["first"], clip["first"] + clip["count"])
            low = min(soles, key=lambda c: self.at(c, 0)[2])
            self.assertAlmostEqual(self.at(low, 0)[2], STONE, delta=0.1)
            places = [self.at(low, r) for r in rows]
            for a, b in zip(places, places[1:]):
                if abs(a[1]-b[1]) > 0.05:
                    self.assertGreater(max(a[2], b[2]), STONE + 0.05)
            clip = self.listed["clips"]["idle"]
            for i in range(clip["count"]):
                off = max(math.dist(self.at(c, clip["first"] + i), self.at(c, 0)) for c in soles)
                self.assertLess(off, 0.05, f"idle row {i}: hoof {hoof}")
            # Begin at lift-off so that the supporting part is continuous even across the loop boundary.
            count = march["count"]
            start, swing = round(foot["lift"] * count), round(foot["swing"] * count)
            rows = [march["first"] + (start + i) % count for i in range(count + 1)]
            up = max(min(self.at(c, r)[2] for c in soles) - STONE for r in rows[:swing])
            self.assertGreater(up, 1, f"hoof {hoof} never leaves the stone")
            for c in soles:
                x, _, z = self.at(c, 0)
                contact = [self.at(c, r) for r in rows[swing:]]
                self.assertLess(max(math.hypot(a - x, h - z) for a, _, h in contact), 0.05, f"hoof {hoof}")
                sweep = contact[0][1] - contact[-1][1]
                self.assertGreater(sweep, 5.5, f"hoof {hoof} barely moves")
                for a, b in zip(contact, contact[1:]):
                    self.assertAlmostEqual(a[1] - b[1], sweep / (count - swing), delta=0.05)
        self.assertTrue(gait["passes"])

    def test_wheels_turn_only_by_distance(self):
        gait, march = self.listed["gait"], self.listed["clips"]["march"]
        self.assertEqual([w["bone"] for w in gait["wheels"]], list(WHEELS))
        # The renderer turns the wheels by the ground they cover, so no clip may.
        for i in range(march["count"]):
            for bone in WHEELS:
                self.assertEqual(self.poses[march["first"] + i][bone], self.poses[0][bone])


if __name__ == "__main__":
    unittest.main()
