## 2026-12-27: Move a sign made of parts as one piece

- A city's plate on the 3D map is a name, a row of meters and a health bar. Each rounded its own place to a whole pixel, so while the view
  moved they stepped at different moments and shook against each other by a pixel. `render.ts::cityBanners` now starts them all from one
  whole pixel on the 3D map, and `platesOnTable` shifts the finished plate.
- Rounding to a pixel of the page is twice as coarse as the screen on a Retina display. Marks that follow the land round to a pixel of the
  screen (`dpr`), as the units' badges do.
- On the 3D map a badge stands over the tiles behind its unit. What a click picks and what an order aims at are then two questions: a left
  click takes the badge, and a right-click takes it only if the selected unit could attack the badge's own unit, at War or by declaring one
  (`MapCanvas.tsx::orderAtScreen`). Ask about that unit by its id: another on the same hex, or a town there, may be somebody else's.
- Hover follows the order as long as a unit can be given one, or the map shows one route and the click gives another (`hoverAtScreen`).
