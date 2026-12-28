"""The Rocket Artillery and the Mechanised Infantry have the sizes of the real vehicles, in both copies of each model."""
import json
from pathlib import Path
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools/art/tabletop/units"))
import sizes  # noqa: E402

TABLES = {"carrier": json.loads((ROOT / "tools/art/carrier/parts.json").read_text()),
          "rockets": json.loads((ROOT / "tools/art/tabletop/units/wheels-parts.json").read_text())["rockets"]}


def read(name):
    home = ROOT / f"assets/tabletop/unit-{name}"
    return json.loads((home / "manifest.json").read_text()), {f: (home / f).read_bytes() for f in ("mesh.v", "mesh.i", "skin.v", "poses.f32")}


def changed(name, manifest, data, copy, by):
    """The pack with the corners of one copy moved, each as `by` says from its place and bone."""
    a, n = manifest["models"][name]["levels"][copy]["corners"]
    mesh = bytearray(data["mesh.v"])
    for k in range(a, a + n):
        struct.pack_into("<3f", mesh, 24 * k, *by(struct.unpack_from("<3f", mesh, 24 * k), data["skin.v"][8 * k]))
    return {**data, "mesh.v": bytes(mesh)}


class MachineSizesTest(unittest.TestCase):
    def test_every_size_is_within_5_percent_in_both_copies(self):
        for name, table in TABLES.items():
            with self.subTest(name):
                self.assertEqual(len(sizes.check(name, table, *read(name))), 2)

    def test_a_change_to_one_copy_alone_is_refused(self):
        ways = {"longer": lambda p, b: (p[0], p[1] * 1.08, p[2]), "wider": lambda p, b: (p[0] * 1.08, p[1], p[2]),
                "the turret or the tubes gone forward": lambda p, b: (p[0], p[1] + 2 * (b == 2), p[2])}
        for name, table in TABLES.items():
            manifest, data = read(name)
            for copy in (0, 1):
                for way, by in ways.items():
                    if name == "rockets" and "gone" in way:
                        continue
                    with self.subTest(name, copy=copy, way=way), self.assertRaisesRegex(AssertionError, f"copy {copy}: "):
                        sizes.check(name, table, manifest, changed(name, manifest, data, copy, by))

    def test_a_moved_launcher_is_refused(self):
        manifest, data = read("rockets")
        poses = bytearray(data["poses.f32"])
        # On the road the tubes turn about another place.
        at = manifest["clips"]["march"]["first"] * manifest["bones"] * 48 + 2 * 48 + 7 * 4
        struct.pack_into("<f", poses, at, struct.unpack_from("<f", poses, at)[0] + 2)
        with self.assertRaisesRegex(AssertionError, "copy 0: launcher pivot"):
            sizes.check("rockets", TABLES["rockets"], manifest, {**data, "poses.f32": bytes(poses)})

    def test_a_missing_part_or_source_is_refused(self):
        for name, lost in (("carrier", 43), ("rockets", 18)):
            manifest, data = read(name)
            skin = bytearray(data["skin.v"])
            a, n = manifest["models"][name]["levels"][1]["corners"]
            for k in range(a, a + n):
                if skin[8 * k] == lost:
                    skin[8 * k] = 0
            with self.subTest(name), self.assertRaisesRegex(AssertionError, "copy 1: it has"):
                sizes.check(name, TABLES[name], manifest, {**data, "skin.v": bytes(skin)})
            with self.subTest(name), self.assertRaisesRegex(AssertionError, "two sources"):
                sizes.check(name, {**TABLES[name], "sources": TABLES[name]["sources"][:1]}, manifest, data)


if __name__ == "__main__":
    unittest.main()
