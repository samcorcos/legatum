## 2026-12-25: The 2D map stays broken when the browser restarts its graphics

- **What happens:** every page in the browser loses its canvases at once. The 3D map goes back to 2D and says so. The 2D map then shows land as sea, with no units, towns, icons or city names, until the page is loaded again. It was seen once in about 19 hours of automated runs.
- **Cause:** on `contextrestored`, `MapCanvas.tsx` calls `recoverTerrainCaches`, which rebuilds the land from other stored canvases that are empty by then and that nothing clears: in `noise.ts`, `sprites.ts`, `cityArt.ts` and `improvementArt.ts` of `app/src/map`, and in `app/src/icons.ts`. Not fixed.
- **To force it:** `Browser.crashGpuProcess` on a browser-level DevTools session. To see whether a real one happened, look for "Restarting GPU process" in the system log.
- Blank badges or missing city names in one capture look like an art bug. Check the log first.
