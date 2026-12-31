## 2026-12-31: The whole map on one screen in 3D (#4798 step 1)

- **The far view is not slower than the close one.** Turn 203 of a saved game with eight empires, Intel UHD 770, three rounds that alternate
  between the two. At 1000x600 the median time between camera steps while panning was 18 to 31 ms close in and 19 to 32 ms on the whole map. At
  1440x900 it was 33 to 45 ms close in and 33 to 45 ms on the whole map. The slowest steps were shorter far out (p95 32 to 56 ms against 78 to 151
  at 1000x600). Going there takes about half a second, of which the glide is 380 ms. The machine was busy, so only the comparison counts.
- **It stays readable on a late map.** City names, borders and unit flags all draw. The weak spot is a crowded front: at 1000x600 (zoom 0.20)
  the flags of neighbouring units overlap and some city names drop out. With a city panel open and the view turned by 30 degrees, the
  room left is so small that the zoom reaches its floor of 0.12. A later step that puts counters on the far map has to group units.
- **The fitted zoom depends on the window, so no fixed zoom means "the whole map is up".** The same land fits at 0.20 at 1000x600 and at 0.38 at
  1440x900, which is inside the ordinary zoom range (0.28 and up). A first version used that limit to decide that the player was close enough to
  play, and at 1440x900 one pan made the button forget where the player had been. The line is now halfway between the fitted zoom and the
  zoom the player left (`map/wholeMap.ts`). Test at both sizes.
- **A view fitted clear of the panels can be farther out than the wheel's own limit.** The wheel's limit fits the land to the whole canvas. Without
  care, the first wheel step from the fitted view jumps inward, so the limit also takes the zoom the view already has (`effectiveMinZoom`).
- **Playwright's `e2e` tests need a complete build.** With `LEGATUM_SKIP_VERSION_ARCHIVE=1` the page asks for `versions.json`, gets a 404, and every test
  fails on the console error. Never rebuild `app/dist` while a queued browser run is waiting: it starts on half a site.
