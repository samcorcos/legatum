## 2026-12-27: Ease a camera on the frame's clock, not the event's

- A pointer or wheel event reads `performance.now()`, which can be later than the time the next `requestAnimationFrame` callback is handed
  (that is when the frame began). An ease started on the event's clock can then see no time pass, or negative time, in its first frame and
  start a frame late. In `MapCanvas.tsx` the 3D map's zoom, turn and held keys start from the last frame's own time (`frameAt`). Glides
  still start on the event's clock.
- The camera can be ahead of the screen: it moves on while the renderer puts a frame off (`defer`). What takes over from a moving view must
  start from the frame last shown (`presented`), or the next frame jumps (`grabTable`).
- A trackpad sends a wheel event each frame. An ease that restarts on every event never leaves its start (#1322). A spring that carries its
  speed over does not have that fault, and has no duration to restart (`tableMotion.ts::approach`).
- A test harness must hand every callback of one frame the same time, as a browser does. Ours gave each its own, so a held key ran three
  times too fast in the test and right in the browser.
