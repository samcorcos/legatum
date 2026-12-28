## 2026-12-25: The 3D board counts a hex's sides clockwise, the engine anticlockwise

- Both start in the east. `edges` in `app/src/map/mapSurface.ts` converts; anything new that names a side has to go through it. Rivers once didn't, and every diagonal river side reached the board mirrored: no bridges, and works in the water.
- Neither side's tests could notice, because each used its own order. A format both sides must agree on needs a file that both read, such as `crates/render/tests/fixtures/board-fords.json`.
- The same with turning: the "turn right" button turned the table left, and its tests checked only the sign. Check a direction on the screen.
