## 2026-12-27: Ease a camera on the frame's clock, not the event's

- A pointer or wheel event reads `performance.now()`, which can be later than the time the next `requestAnimationFrame` callback is handed
  (that is when the frame began). An ease started on the event's clock can then see no time pass, or negative time, in its first frame and
  start a frame late. In `MapCanvas.tsx` the 3D map's zoom, turn and held keys start from the last frame's own time (`frameAt`). Glides
  still start on the event's clock.
- The camera can be ahead of the screen: it moves on while the renderer puts a frame off (`defer`). What takes over from a moving view must
  start from the frame last shown (`presented`), or the next frame jumps (`grabTable`).
- The same holds without `defer`: a glide's own callback can run after the map's draw in one frame, so the camera is one step past the
  screen. So the camera driver goes back to the frame shown whenever anything ends a
  movement (`createCameraDriver(toShown)`), and a new movement reads its start from there (`startCamera`). Fixing it at each gesture missed one
  three times: a pinch on a Mac arrives as a wheel event, a key can take over from a jump, and so can another jump.
- A driver can outlive the input that started it (a released key coasts), and reads the animations setting afresh in every step, not once.
- A trackpad sends a wheel event each frame. An ease that restarts on every event never leaves its start (#1322). A spring that carries its
  speed over does not have that fault, and has no duration to restart (`tableMotion.ts::approach`).
- A test harness must hand every callback of one frame the same time, as a browser does. Ours gave each its own, so a held key ran three
  times too fast in the test and right in the browser.
