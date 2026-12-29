# A mark drawn above its tile needs its own click area in 3D (2026-12-28)

- On the leaning 3D table a mark sized in screen pixels (a city pin, a unit badge) stands over the tile behind its own, so a
  click on its picture reaches the wrong tile. On the flat 2D map the same mark stays inside its hex, so 2D tests pass.
- `draw` returns the box of each such mark (`unitHits`, `pinHits`), and `MapCanvas.tsx::targetAtScreen` asks them before the ground.
- Check any new clickable map mark at the lowest lean (20°) and far out, with a real graphics card: `e2e/tour/city-pins-3d.spec.ts`.
