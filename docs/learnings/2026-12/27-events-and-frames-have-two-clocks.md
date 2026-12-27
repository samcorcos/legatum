## 2026-12-27: Ease a camera on the frame's clock, not the event's

- A pointer or wheel event reads `performance.now()`, which can be later than the time the next `requestAnimationFrame` callback is handed
  (that is when the frame began). An ease started on the event's clock can then see no time pass, or negative time, in its first frame and
  start a frame late. In `MapCanvas.tsx` the 3D map's zoom and turn start from the last frame's own time (`frameAt`). Glides
  still start on the event's clock.
- Held keys are the other way round. How long a key was held is only in its events (`timeStamp`), so `Drifting.step` cuts each frame where a key
  went down or up. Counted in whole frames, a quick tap before a 100 ms frame moved the view 95 px and not 12.
  A press that is over is kept as its own interval, apart from the keys that are down: with one entry a key, a second press before the frame
  joined the first and the pause between them.
  Two keys held against each other cancel out, and that time stays cancelled when one is let go: with the first one's interval thrown away, the
  other was counted for all of it, and a view at rest ran off by 94 px.
- The camera can be ahead of the screen: it moves on while the renderer puts a frame off (`defer`), and a glide's own callback can run after
  the map's draw in one frame. So there is one rule for whatever moves the view next, and one place for it (`MapCanvas.tsx::startCamera`): it
  starts from the frame last shown, or the next frame jumps. The camera driver applies it whenever anything takes over.
- What moved at once is the exception: a jump on the minimap, and with animations off everything. The player asked to be there, and going back
  to the frame shown would undo it. `jumpTo` notes where a jump went until a frame shows it.
- We first asked which movements are under way (`moving`, `landing`) and fixed each handoff as it was found. That missed one five times: a pinch
  on a Mac arrives as a wheel event, a key can take over from a jump, so can another jump, and a drag whose last move no frame had
  shown did not count as a movement. `MapCanvas.table.test.ts` now tries every way to move the view against every way to take it over.
- A zoom or a turn that changes its goal keeps its driver and its speed, so nothing takes it back to the frame shown. Turned back while frames were
  late, it first jumped on, the wrong way. `toward` is told what the player sees, and starts from there if the new goal lies behind.
- A driver can outlive the input that started it (a released key coasts), and reads the animations setting afresh in every step, not once.
- A trackpad sends a wheel event each frame. An ease that restarts on every event never leaves its start (#1322). A spring that carries its
  speed over does not have that fault, and has no duration to restart (`tableMotion.ts::approach`).
- A test harness must hand every callback of one frame the same time, as a browser does. Ours gave each its own, so a held key ran three
  times too fast in the test and right in the browser.
