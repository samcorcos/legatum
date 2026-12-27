"""The shot of Egypt's Chariot Archer (assets/tabletop/unit-chariot), blended between its poses as the renderer blends them."""
import json
import math
import struct
import unittest
from pathlib import Path

PACK = Path(__file__).resolve().parents[1] / "assets/tabletop/unit-chariot"
STRINGS, ARROW = {13, 14}, 15  # BONES in tools/art/tabletop/chariot.py
PARTS = 4
# Rows of the shot: the loosed arrow is gone from the first to the last of GONE, and the next one is on the string at NOCKED.
GONE, NOCKED = (25, 35), 48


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

    def at(self, corner, row):
        """Where a corner is at a row, or part of the way to the next one."""
        whole = min(int(row), len(self.poses) - 2)
        part, p, out = row - whole, (*self.places[corner], 1), [0, 0, 0]
        for bone, share in self.holds[corner].items():
            for k in range(3):
                a = bone * 12 + k * 4
                for n in range(4):
                    out[k] += share * p[n] * (self.poses[whole][a + n] * (1 - part) + self.poses[whole + 1][a + n] * part)
        return out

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


if __name__ == "__main__":
    unittest.main()
