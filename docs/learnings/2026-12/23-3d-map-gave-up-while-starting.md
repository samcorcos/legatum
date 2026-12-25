## 2026-12-23: The 3D map gave up while it was still starting

- Cause: `MapCanvas.tsx` allowed 15 seconds for the first 3D picture, then went back to 2D; the draft Settings choice (#2404) also saved 2D. The full 3D map, still being built, starts in 1.3 to 2.9 seconds on a quiet Mac and took longer than 15 on the same Mac under load, for three of four real saves. The clock also ran while the tab was hidden, when no frame is drawn.
- Changed: a minute, counted only while the page is visible (`visibleTimeout.ts`). The painted map stays playable meanwhile. A real error still goes back to 2D at once, and the reason is now logged once with `console.warn`.
- Also: a GPU that finishes nothing for 1.5 seconds counted as an error (`mapSurface.ts`), which is a possible wait on a busy computer. It is now 5 seconds. Only time in which the map keeps asking for frames counts, so a hidden tab or a sleeping laptop can't use it up. The hidden-tab clock and this limit were found by reading the code, not seen.
- A failure no longer changes the saved choice (`mapDisplay.ts`). The game stays in 2D until the player picks 3D in Settings or loads the page again.
