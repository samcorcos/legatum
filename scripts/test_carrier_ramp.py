"""The Mechanised Infantry's ramp stays on its hinge, in both copies of the model and in every pose."""
import json
from pathlib import Path
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools/art/carrier"))
import hinge  # noqa: E402

PACK = ROOT / "assets/tabletop/unit-carrier"


class CarrierRampTest(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((PACK / "manifest.json").read_text())
        self.data = {name: (PACK / name).read_bytes() for name in ("mesh.v", "mesh.i", "skin.v", "poses.f32")}

    def ramp(self, copy):
        """Where the corners of one copy's ramp are in the files."""
        level = self.manifest["models"]["carrier"]["levels"][copy]
        (a, n), (b, m) = level["corners"], level["indices"]
        points = [struct.unpack_from("<3f", self.data["mesh.v"], 24 * k) for k in range(a, a + n)]
        order = struct.unpack_from(f"<{m}H", self.data["mesh.i"], 2 * b)
        for piece in hinge.pieces(points, [order[k:k + 3] for k in range(0, m, 3)]):
            x, y, _ = (max(c) - min(c) for c in zip(*(points[k] for k in piece)))
            if hinge.WIDE[0] < x < hinge.WIDE[1] and 4 < y < 6:
                return [a + k for k in piece]
        self.fail("no ramp")

    def moved(self, copy, by, only=lambda p: True):
        mesh = bytearray(self.data["mesh.v"])
        for k in self.ramp(copy):
            p = struct.unpack_from("<3f", mesh, 24 * k)
            if only(p):
                struct.pack_into("<3f", mesh, 24 * k, *(c + d for c, d in zip(p, by)))
        return {**self.data, "mesh.v": bytes(mesh)}

    def test_the_ramp_meets_its_hinge(self):
        self.assertEqual(len(hinge.check(self.manifest, self.data)), 2)

    def test_a_displaced_ramp_is_refused(self):
        ways = {"down its slope": (0, -0.35, -0.19), "up": (0, 0, 0.5), "down": (0, 0, -0.4), "sideways": (0.1, 0, 0)}
        for copy in (0, 1):
            for name, by in ways.items():
                with self.subTest(copy=copy, way=name), self.assertRaisesRegex(AssertionError, f"copy {copy}.*off its hinge"):
                    hinge.check(self.manifest, self.moved(copy, by))

    def test_one_loose_end_is_refused(self):
        for copy in (0, 1):
            for side in (1, -1):
                with self.subTest(copy=copy, side=side), self.assertRaisesRegex(AssertionError, f"copy {copy}.*off its hinge"):
                    hinge.check(self.manifest, self.moved(copy, (0, -0.35, -0.19), lambda p: side * p[0] > 0))

    def test_a_ramp_fixed_to_the_base_is_refused(self):
        for copy in (0, 1):
            skin = bytearray(self.data["skin.v"])
            for k in self.ramp(copy):
                skin[8 * k] = 0
            with self.subTest(copy=copy), self.assertRaisesRegex(AssertionError, f"copy {copy}.*not on 4"):
                hinge.check(self.manifest, {**self.data, "skin.v": bytes(skin)})


if __name__ == "__main__":
    unittest.main()
