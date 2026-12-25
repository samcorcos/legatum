# Show on map keeps a city's whole banner clear, not only its tile

Date: 2026-12-24
Issue: #2535.

- **Fault:** the camera kept a square around the tile clear of the panels. A city's banner is wider than that square and stands above the tile, so the turn report cut off its right end at 1000x600, 1280x800 and 1440x900.
- **Fix:** `bannerReach` (`app/src/map/render.ts`) says how far the banner reaches on each side, from the same code that draws it, and `visibleTilePoint` takes one margin per side. Where no spot fits the banner, as on a small phone, the camera falls back to the tile alone.
- **Watch for:** the report slides in 10 px as it opens. The camera measures it at the start of the slide, so the usual 10 px of padding was gone once it settled. A position measured from a panel that is still arriving needs room for the rest of its move.
