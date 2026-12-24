## 2026-12-23: The 3D map gave up while it was still starting

- Cause: `MapCanvas.tsx` allowed 15 seconds for the first 3D picture, then went back to 2D and saved that choice. A build that starts in 1.3 to 2.9 seconds on a quiet Mac took longer than 15 on the same Mac under load, for three of four real saves. The clock also ran while the tab was hidden, when no frame is drawn.
- Changed: a minute, counted only while the page is visible (`visibleTimeout.ts`). The painted map stays playable meanwhile. A real error still goes back to 2D at once, and the reason is now logged once with `console.warn`.
- Not changed: once 3D is showing or drawing its first frames, a GPU that finishes nothing for 1.5 seconds still counts as an error (`mapSurface.ts`).
