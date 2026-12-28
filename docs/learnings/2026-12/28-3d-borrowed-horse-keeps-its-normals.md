## 2026-12-28: a figure borrowed from another pack keeps its normals, or it looks cut with a knife

- The Chariot Archer's horses were the Horseman's horse, and still looked like they came from another game. The builder cut them to about half of their triangles (their legs further) and worked the normals out again from what was left, so every flat triangle showed, worst in the fall.
- What helped: take the source's normals along and carry them over to the coarser copies from the nearest point of the source, and keep 82% of the horse's triangles. `chariot.py::add_part` does both.
- More triangles did not fit in the pack's bytes at first. The source's paint is laid out in hundreds of scraps, and every scrap's edge doubles its corners. A new layout with a left and a right half for the trunk and each leg (`chariot.py::unwrapped`) saved about 1,300 corners. Blender's automatic layout made it worse.
- Hard dark flecks on the belly were neither paint nor normals. A piece's shadow is cast by its next coarser copy, and where that copy pokes out of the finer one, the piece shades itself. Push the coarser copies slightly inside (`chariot.py::tucked`).
- A hoof the colour of the leg reads as a wedge. A paler horn hoof under a dark leg shows the fetlock without one more triangle.
