## 2026-12-30: 3D map marks need the place a thing has now, and the size it is drawn at

Left over from #3211, all on the 3D map.

- **A resource medallion lay on a unit about to leave.** During playback the view already lists the unit where it is going, so its old tile
  counted as empty and the medallion went back to the middle. `render.ts::leaving` keeps the tile until the unit's piece has crossed its edge
  (by where the piece is drawn, not by the plan: a tank fires from home and drives after its step in the plan is over). It
  holds the middle of the old hex, not the moving unit, so no medallion on the way moves.
- **The room kept for a city's sign was the 2D sign's.** `bannerReach` laid it out on the flat map, but `platesOnTable` sets the 3D sign over
  the skyline, and an alarm goes round it. A selected city's sign could stay under the Age cards. It now measures the sign the 3D map draws.
  The search for a clear place also took one with only the tile in view before it tried a tighter one with the sign (`MapCanvas.tsx::reveal`).
  And it counted the race panel's two transparent wrappers (`.vp`, and `.hud-top-right` inside the seat bar), so the open map between the Age cards and Missions looked covered and the larger sign
  of a city under attack found no place (`visibleTile.ts::coverRails`).
- **A siege badge hangs outside the sign.** The fade over units looked only at the sign's own box, so the badge stayed solid over a unit
  beside it. It keeps its corner and fades by what is under the badge itself.
- **Vehicle and gun paintings carry a wide stand of their own,** which ends up to 15% of the picture above the base the map draws. On the 3D
  map, until the model is in, both showed. `sprites.ts::paintedStand` reads where the painted stand ends, and the owner's base takes its size
  and place. The 2D map draws them as before.
- A check that finds nothing needs a case it must find. `closest('canvas')` in the first sign check took the minimap for the map.
