## 2026-12-27: Ease a camera on the frame's clock, not the event's

- A pointer or wheel event reads `performance.now()`, which is later than the time the next `requestAnimationFrame` callback is handed (that
  is when the frame began). An ease started on the event's clock sees no time pass, or negative time, in its first frame and starts a
  frame late. `MapCanvas.tsx` keeps the last frame's own time (`frameAt`) and starts every ease of the 3D view from it.
- A trackpad sends a wheel event each frame. An ease that restarts on every event never leaves its start (#1322). A spring that carries its
  speed over does not have that fault, and has no duration to restart (`tableMotion.ts::approach`).
- A test harness must hand every callback of one frame the same time, as a browser does. Ours gave each its own, so a held key ran three
  times too fast in the test and right in the browser.
