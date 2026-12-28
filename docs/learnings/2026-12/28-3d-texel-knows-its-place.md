## 2026-12-28: Repainting a shipped 3D piece by where each texel lies on it

- **The sheet is cut into scraps, the figure isn't.** `tools/art/tabletop/units/riders_late.py` works out the place and direction on the figure of every texel (`bake`), so tone can follow
  the shape and blotches can be averaged away (`around`) with no seam between scraps. It takes seconds and needs no source model.
- **A black rider on a black horse needs two kinds of dark.** The plate got a cool tint and gloss (the second byte of `extra`, which costs nothing), the horse a warm near-black with a soft bloom. Lightening both
  the same way kept them one lump.
- **A pack can be stored in any moment of its own gallop.** Bend the corners by the chosen matrices, then multiply the march by their inverse: the movement stays as it was and only the stance changes. The Keshig's
  forelegs and hind legs come from two different moments, chosen so that one hind hoof still stands on the stone.
