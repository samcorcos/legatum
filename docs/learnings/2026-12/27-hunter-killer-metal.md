## 2026-12-27: The Hunter-Killer was painted from the pale end of its own sheet

- Its plates sampled the beige squares of `paint.webp`, though dark olive and charcoal were on the same sheet. In the 8-wide grid of 64-pixel squares, 16 to 25 were plates, 28 to 36 bevels and 13 to 15 drums, at both levels. Repaint by moving whole flat pieces between squares. `tools/art/hunter-killer/build.py` stops if a metal face straddles two squares: the far level has long triangles that showed a blue fleck when only their low corners moved.
- Wide bright rims on the leg pivots read as wheels. A dark cap with a thin worn rim reads as a joint.
- Under heavy load the live 3D map falls back to 2D after 60 seconds without a picture (`MapCanvas.tsx`). For software-GPU review shots, raise that limit in the test's own route and use one browser for every shot, so the shaders compile once.
