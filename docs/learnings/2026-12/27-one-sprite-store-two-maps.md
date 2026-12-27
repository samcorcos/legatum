# The 2D and 3D fight marks share one sprite store (2026-12-27)

`cachedSprite` in `app/src/map/combatFxDraw.ts` keeps every baked sprite under a plain name, for both maps. The 3D map's stone chips were
kept as `stone0` to `stone2`, the names the 2D map uses for a breached city's rubble. Whichever map drew first won: after a 3D hit on a town
and a switch to 2D, the rubble was drawn with 3D chips. An independent review found it; nothing on screen looked broken enough to notice.

**Rule:** every sprite of `combatFxTable.ts` has a name that starts with `table-`. A test in `combatFxTable.test.ts` holds it.
