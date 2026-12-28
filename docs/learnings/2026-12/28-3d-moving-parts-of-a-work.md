## 2026-12-28: How a land work on the 3D map gets a moving part

- Build the part inside `with w.moving(move):` in `tools/art/tabletop/` and see that `works::busy` covers the model. `move` gives a 3 by 4 for a
  share of the 24-second round, and must leave the part where it was built at 0. The builder writes the poses. The renderer needs no
  code for the part.
- A rope that hangs from something still needs no part of its own: `where` lets only its lower corners move.
- The table has four poses a second and the shader goes straight from one to the next, so a wheel must turn less than about 25° between
  two poses, or it shrinks on the way. The map's slow clock draws 8 frames a second: spokes that pass each other in one frame seem to stand.
- What moves must cast no baked shade on what stands still (`fixed` in `kit.bake`), or its shadow stays behind when it leaves.
- Rails and a cart that share one arc need one turn about one place, and the cart faces along the rails by itself.
