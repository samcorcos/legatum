## 2026-12-27: the 3D land works pack rebuilds exactly, and one work can change alone

- The unpublished scripts rebuild `assets/tabletop/works/` byte for byte with NumPy 2.4.6 and Pillow 13.0.0. Compare hashes before you
  change anything in a pack.
- Each work has its own random seed, so changing the ruin left every other work's shape as it was. Only their places on the shared
  picture move, and the picture is encoded again.
- A piece's own light needs no new packet: a number in the place of a town's fires (`works::fires`) tells models.wgsl what to do, and the
  gloss in the mesh says where.
- `board.seconds` stands at 0 when nothing may move, so an effect that is away at 0 is also still under reduced motion.
