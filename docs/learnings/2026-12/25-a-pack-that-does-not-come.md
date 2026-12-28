# A 3D model pack that does not come

2026-12-25 (issue 2353). One failed request used to cost a pack for as long as 3D was open: every Archer a bare badge, every wood plain grass.

- **It is asked for again** after 2, 8, 30 and 120 seconds, and once each time the browser is back online or the page is shown again
  (`mapSurface.ts`, `missing` and `again`). A pack that comes late is taken in like any other. Leaving 3D stops it all.
- **Until then the 2D paintings stand on the table:** works (`standWorks`), units (`paintedUnits`) and woods (`standWoods`, only once the
  trees have failed). With every pack there, none of this draws, and two late games are the same to the pixel.
- **The works never stood before.** The table's `TerrainCache` returns early from `update()`, and `impGround` stayed empty. The discs skip the
  works that are drawn in loose pieces, so a Quarry had no mark at all. No test looked: a stand-in needs one with its model withheld.
- **Take page listeners off by hand.** With `addEventListener(..., { signal })` the canvas test in `mapSurface.test.ts` still found the old canvas
  held in Node after the abort; with `removeEventListener` it was free.
- To see it: answer `/map-gpu/board/*/manifest.json` with an error in Playwright's `page.route`.
