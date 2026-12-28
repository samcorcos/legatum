"""The shot of Egypt's Chariot Archer (assets/tabletop/unit-chariot), blended between its poses as the renderer blends them."""
import json
import math
import struct
import unittest
from pathlib import Path

PACK = Path(__file__).resolve().parents[1] / "assets/tabletop/unit-chariot"
CAR, CHEST, BOW, STRINGS, ARROW, DRIVER = 1, 2, {10, 11, 12}, {13, 14}, 15, 16  # BONES in tools/art/tabletop/chariot.py
HAND = 9
PARTS = 4
# Rows of the shot: the loosed arrow is gone from the first to the last of GONE, and the next one is on the string at NOCKED.
GONE, NOCKED = (25, 35), 48
# The draw arm's shoulder, elbow and wrist: the two bones that meet there, and where, as he was built. Then the middle of its hand.
JOINTS = {(2, 7): (-0.736, -14.964, 23.534), (7, 8): (-2.029, -17.029, 25.425), (8, 9): (-3.469, -14.748, 24.663)}
PALM = (-3.899, -14.024, 24.674)

# The quiver's tube alone, and with the feathers standing in it, from its foot to the top.
TUBE, QUIVER = 7.9, 9.2
# How far the tube may be from him, corner to surface. Where two edges pass, that is a little more than the true gap: 0.31 at most in this
# pack, for a true 0.23. The tuft that hung in the air was 0.57 off.
TOUCH = 0.4


def apart(p, triangle):
    """How far a point is from a triangle, by trying places on it."""
    a, b, c = triangle
    return min(math.dist(p, [(a[k] * i + b[k] * j + c[k] * (12 - i - j)) / 12 for k in range(3)]) for i in range(13) for j in range(13 - i))


def nearest(points, triangles, count=12):
    """The least distances between any of the points and any of the triangles, each with its two."""
    middles = [[sum(axis) / 3 for axis in zip(*t)] for t in triangles]
    wide = [max(math.dist(m, p) for p in t) for m, t in zip(middles, triangles)]
    best = []
    for least, i, j in sorted((math.dist(p, m) - w, i, j) for i, p in enumerate(points) for j, (m, w) in enumerate(zip(middles, wide))):
        if len(best) == count and least >= best[-1][0]:
            break
        best = sorted([*best, (apart(points[i], triangles[j]), i, j)])[:count]
    return best


def facing(triangle):
    """Which way the outer side of a triangle looks."""
    a, b, c = triangle
    u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
    return [u[2] * v[1] - u[1] * v[2], u[0] * v[2] - u[2] * v[0], u[1] * v[0] - u[0] * v[1]]


def met(at, way, triangle):
    """How far along a line it meets a triangle, on either side of it, or None."""
    out = facing(triangle)
    slope = sum(o * w for o, w in zip(out, way))
    if abs(slope) < 1e-9:
        return None
    far = sum(o * (p - q) for o, p, q in zip(out, triangle[0], at)) / slope
    here = [q + far * w for q, w in zip(at, way)]
    for k in range(3):
        side = facing([triangle[k], triangle[(k + 1) % 3], here])
        if sum(o * p for o, p in zip(out, side)) < 0:
            return None
    return far


class Shot(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.listed = json.loads((PACK / "manifest.json").read_text())
        cls.places = [row[:3] for row in struct.iter_unpack("<3f12x", (PACK / "mesh.v").read_bytes())]
        cls.holds = [{b: s / 255 for b, s in zip(row[:4], row[4:]) if s} for row in struct.iter_unpack("<8B", (PACK / "skin.v").read_bytes())]
        cls.order = [i for i, in struct.iter_unpack("<H", (PACK / "mesh.i").read_bytes())]
        numbers = [v for v, in struct.iter_unpack("<f", (PACK / "poses.f32").read_bytes())]
        wide = cls.listed["bones"] * 12
        cls.poses = [numbers[i:i + wide] for i in range(0, len(numbers), wide)]
        cls.levels = []
        for level in cls.listed["models"]["chariot"]["levels"]:
            first, (start, count) = level["corners"][0], level["indices"]
            order = [first + i for i in cls.order[start:start + count]]
            cls.levels.append([order[i:i + 3] for i in range(0, count, 3)])

    def at(self, corner, row, off=(0, 0, 0)):
        """Where a corner is at a row, or part of the way to the next one. `off` moves it first."""
        whole = min(int(row), len(self.poses) - 2)
        part, p, out = row - whole, (*(a + b for a, b in zip(self.places[corner], off)), 1), [0, 0, 0]
        for bone, share in self.holds[corner].items():
            for k in range(3):
                a = bone * 12 + k * 4
                for n in range(4):
                    out[k] += share * p[n] * (self.poses[whole][a + n] * (1 - part) + self.poses[whole + 1][a + n] * part)
        return out

    def carried(self, point, bone, row):
        """Where a bone takes a point at a whole row."""
        a = self.poses[row][bone * 12:]
        return [sum(p * v for p, v in zip((*point, 1), a[k * 4:k * 4 + 4])) for k in range(3)]

    def rows(self):
        shot = self.listed["clips"]["strike"]
        return [i / PARTS for i in range((shot["first"] + shot["count"] - 1) * PARTS + 1)]

    def test_nothing_else_is_joined_to_the_arrow(self):
        for n, level in enumerate(self.levels):
            held = [t for t in level if any(ARROW in self.holds[c] for c in t)]
            self.assertTrue(held, f"level {n} has no arrow")
            for t in held:
                self.assertEqual([self.holds[c] for c in t], [{ARROW: 1}] * 3, f"level {n}: triangle {t}")

    def test_the_arrow_and_the_string_are_never_drawn_out(self):
        for n, level in enumerate(self.levels):
            for bones, most in (({ARROW}, 1.001), (STRINGS, 1.6)):
                edges = {tuple(sorted((t[k], t[k - 1]))) for t in level if any(bones & set(self.holds[c]) for c in t) for k in range(3)}
                corners = {c for e in edges for c in e}
                rest = {c: self.at(c, 0) for c in corners}
                limit = most * max(math.dist(rest[a], rest[b]) for a, b in edges)
                for row in self.rows():
                    now = {c: self.at(c, row) for c in corners}
                    longest = max(math.dist(now[a], now[b]) for a, b in edges)
                    self.assertLessEqual(longest, limit, f"level {n}, row {row}, bones {bones}")

    def test_the_loosed_arrow_is_gone_until_the_next_is_taken(self):
        """At its full length it would sweep back through the horses, or stand in the driver's clothes."""
        first, last = GONE
        for n, level in enumerate(self.levels):
            corners = sorted({c for t in level for c in t if ARROW in self.holds[c]})
            for row in (first + i / PARTS for i in range((last - first) * PARTS + 1)):
                now = [self.at(c, row) for c in corners]
                wide = max(max(axis) - min(axis) for axis in zip(*now))
                self.assertLess(wide, 0.001, f"level {n}, row {row}: the arrow shows")

    def test_the_nock_stays_on_the_string_while_it_is_drawn(self):
        shot = self.listed["clips"]["strike"]
        looses = shot["first"] + round(shot["hit"] * (shot["count"] - 1))
        for n, level in enumerate(self.levels):
            corners = {c for t in level for c in t}
            string = [c for c in corners if STRINGS <= set(self.holds[c])]
            arrow = [c for c in corners if ARROW in self.holds[c]]
            nock, end = min(((a, b) for a in string for b in arrow), key=lambda e: math.dist(self.at(e[0], 0), self.at(e[1], 0)))
            for row in self.rows():
                # Until the string lets go, and from when the next arrow is on it.
                if row <= looses or row >= NOCKED:
                    self.assertLess(math.dist(self.at(nock, row), self.at(end, row)), 0.15, f"level {n}, row {row}")

    def test_no_arm_or_leg_snaps_round(self):
        """Taking the next arrow, his forearm once turned over by 149 degrees in a sixtieth of a second. app/src/map/tableStrike.test.ts
        holds the soldiers and riders to the same 70 degrees, but leaves out a pack with as few bones as this."""
        for name, clip in self.listed["clips"].items():
            for row in range(clip["first"], clip["first"] + clip["count"] - 1):
                for bone in set(range(self.listed["bones"])) - STRINGS - {ARROW}:
                    a, b = (self.poses[r][bone * 12:] for r in (row, row + 1))
                    trace = sum(a[k] * b[k] for k in (0, 1, 2, 4, 5, 6, 8, 9, 10))
                    turn = math.degrees(math.acos(max(-1, min(1, (trace - 1) / 2))))
                    self.assertLessEqual(turn, 70, f"{name}, bone {bone}, after row {row - clip['first']}")

    def test_the_draw_arm_stays_whole_and_holds_the_arrow(self):
        arrow = [t for t in self.levels[0] if ARROW in self.holds[t[0]]]
        for row in range(len(self.poses)):
            for (one, other), place in JOINTS.items():
                apart_by = math.dist(self.carried(place, one, row), self.carried(place, other, row))
                self.assertLess(apart_by, 0.01, f"row {row}: bones {one} and {other} come apart")
            # From when he takes an arrow until the string lets it go. All of the fall is after that, with one on the string.
            if row <= 22 or row > GONE[1]:
                palm = self.carried(PALM, HAND, row)
                gap = min(apart(palm, [self.at(c, row) for c in t]) for t in arrow)
                self.assertLess(gap, 0.5, f"row {row}: the arrow is out of his hand")

    def quiver(self, level):
        """The tube, and each feather standing in it. Told by the order the builder adds its parts in, never by where they are:
        the quiver is the run of triangles held by the chest alone just before the bow."""
        end = next(i for i, t in enumerate(level) if any(BOW & set(self.holds[c]) for c in t))
        start = end
        while all(self.holds[c] == {CHEST: 1} for c in level[start - 1]):
            start -= 1
        # The feathers touch the tube at single corners, so only a shared edge joins two triangles.
        sheets = []
        for t in level[start:end]:
            places = [self.places[c] for c in t]
            edges = {frozenset((places[k], places[k - 1])) for k in range(3)}
            joined = [s for s in sheets if s[0] & edges]
            sheets = [s for s in sheets if not s[0] & edges]
            sheets.append((edges.union(*(s[0] for s in joined)), [q for s in joined for q in s[1]] + [t]))
        self.assertTrue(sheets, "no quiver just before the bow")
        tube = max((s[1] for s in sheets), key=len)
        return tube, [s[1] for s in sheets if s[1] is not tube]

    def gap(self, ones, others, rows):
        """The furthest two pieces are from each other in any of the poses."""
        near = []
        for a, b in ((ones, others), (others, ones)):
            corners = sorted({c for t in a for c in t})
            found = nearest([self.at(c, 0) for c in corners], [[self.at(c, 0) for c in t] for t in b], 60)
            near += [(corners[i], b[j]) for _, i, j in found]
        # One of the places nearest as he stands must touch in every pose. With few of them all may be on his kilt, which stays with
        # the car as he turns. More can only bring this down to the true gap, never under it.
        return max(min(apart(self.at(c, row), [self.at(k, row) for k in t]) for c, t in near) for row in rows)

    def off_his_back(self, level, rows):
        """How far the tube is from the rest of what his chest holds. The quiver's own feathers don't count."""
        tube, feathers = self.quiver(level)
        own = {t for piece in (tube, *feathers) for t in map(tuple, piece)}
        return self.gap(tube, [t for t in level if tuple(t) not in own and any(CHEST in self.holds[c] for c in t)], rows)

    def test_the_whole_quiver_stays_on_the_archers_back(self):
        """Thinned together with its feathers, the tube was gone and they hung in the air behind him."""
        for n, level in enumerate(self.levels):
            with self.subTest(level=n):
                tube, feathers = self.quiver(level)
                tall = [self.places[c][2] for t in tube for c in t]
                top = max(self.places[c][2] for piece in (tube, *feathers) for t in piece for c in t)
                self.assertGreater(max(tall) - min(tall), TUBE, "the tube is cut short")
                self.assertGreater(top - min(tall), QUIVER, "the feathers are missing")
                self.assertLess(self.off_his_back(level, range(len(self.poses))), TOUCH, "the quiver is off his back")

    def test_the_feathers_stand_in_the_quiver(self):
        for n, level in enumerate(self.levels):
            tube, feathers = self.quiver(level)
            for k, feather in enumerate(feathers):
                with self.subTest(level=n, feather=k):
                    self.assertLess(self.gap(feather, tube, [0]), TOUCH)

    def test_a_quiver_moved_off_his_back_is_noticed(self):
        """Its corners are moved in the pack itself, before anything tells what is the quiver and what is his back."""
        ways = [(10, 0, 0), (-10, 0, 0), (0, 10, 0), (0, -10, 0), (0, 0, 10), (0, 0, -10),
                (10, 10, -0.5), (10, -10, -0.5), (-10, 10, -0.5), (-10, -10, -0.5)]
        whole = self.places
        for n, level in enumerate(self.levels):
            tube, feathers = self.quiver(level)
            own = {c for piece in (tube, *feathers) for t in piece for c in t}
            for way in ways:
                self.places = [tuple(a + b for a, b in zip(p, way)) if c in own else p for c, p in enumerate(whole)]
                with self.subTest(level=n, way=way):
                    self.assertGreater(self.off_his_back(level, [0]), TOUCH)
        self.places = whole

    def kilt(self, level, man):
        """A man's kilt, told by the builder's order: the first long run of triangles held by the car alone after he begins. The archer
        begins where something is first held by his chest, the driver after the arrow."""
        if man == DRIVER:
            start = max(i for i, t in enumerate(level) if ARROW in self.holds[t[0]]) + 1
        else:
            start = next(i for i, t in enumerate(level) if any(CHEST in self.holds[c] for c in t))
        run = []
        for t in level[start:]:
            if all(self.holds[c] == {CAR: 1} for c in t):
                run.append([self.places[c] for c in t])
            elif len(run) > 20:
                break
            else:
                run = []
        return run

    def lining(self, cloth):
        """The share of looks at a kilt from all around, level and from above, that meet the inner side of a face first.
        Only as far as its middle: past the open waist, where his body is, they would meet the far cloth from inside."""
        low, high = ([end(p[k] for t in cloth for p in t) for k in range(3)] for end in (min, max))
        inner = seen = 0
        for turn in range(40):
            for down in (0, 0.5, 1.2):
                way = [math.cos(math.tau * turn / 40), math.sin(math.tau * turn / 40), -down]
                for up in range(1, 9):
                    to = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, low[2] + (high[2] - low[2]) * up / 9]
                    at = [p - 9 * w for p, w in zip(to, way)]
                    hits = [(far, t) for t in cloth for far in [met(at, way, t)] if far is not None and far < 9]
                    if hits:
                        seen += 1
                        inner += sum(o * w for o, w in zip(facing(min(hits)[1]), way)) > 0
        return inner / seen

    def test_no_lining_shows_through_a_kilt(self):
        """The map draws both sides of a face. A kilt moves with the car alone, so once is enough for every pose."""
        for n, level in enumerate(self.levels):
            for man in (CHEST, DRIVER):
                with self.subTest(level=n, man=man):
                    self.assertLess(self.lining(self.kilt(level, man)), 0.01)


if __name__ == "__main__":
    unittest.main()
