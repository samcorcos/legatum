# [Superseded by #551] A city banner click opens the city in one click, on both maps

> **Superseded (2026-11-29, issue #551):** City title banners are now **full pass-through** on both 2D (`MapCanvas.tsx`) and 3D (`Map3DView.tsx` / `marks2d.ts`) maps — they never intercept left-clicks, right-clicks, touch taps, or hover. Select/cycle a city or open its `TileCard` on the city's own hex instead. Kept below as historical context only.

- A click on a city with units in it used to cycle: own units first, then the city. A garrisoned city took two
  clicks to open (issue #280). Civ 6 opens the city from its banner, so a banner click now selects the city
  directly, and a click on the hex itself still cycles units and city.
- The 3D map drew banners on its flat marks canvas but kept no hit areas, so a click on a 3D banner fell through
  to the ground pick and hit whatever hex lay under the banner (usually the tile north of the city).
  `drawMarks2d` now returns each banner's rects (plate plus meters) and `Map3DView` checks them before picking.
- Tile pickers (buy a tile, place a wonder, aircraft targets) skip banner hits on both maps, so a lit tile under
  a banner stays clickable.
