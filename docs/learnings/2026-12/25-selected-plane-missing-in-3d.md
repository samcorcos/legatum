## 2026-12-25: A selected aircraft had no figure on the 3D map

- Cause: `unitPoses.ts::members` listed `view.units`, but aircraft live in `view.aircraft` and stand on the map only while selected (`aircraftHud.ts::shownPlane`). The page never asked for the seven aircraft packs, and the player saw a badge over the city with no plane under it.
- No test found it: a badge without a figure raises no error, and the renderer's tests check which piece each unit kind takes (`board/cast.rs`), not which units the page sends. It showed only when a save with aircraft was opened and each pack asked for was counted.
- Fix: the selected aircraft joins the units sent to the board, and leaves while it flies its strike, as in 2D.
