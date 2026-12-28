# A turn lands in steps, and publishes in one

2026-12-23, issue 2820. Every finished turn missed several screen refreshes in 2D and 3D alike. The 3D layer was a small part of it (about 2 ms): the reply's parsing, the report, the React commit, the canvas and the autosave all ran without a frame between them.

- Work that only reads the finished turn (parsing it, its report and combat plan, the minimap's base) can run in the frames before it is published. The client's generation and the store still change in one task, so no screen shows half a turn. The client drops the turn if the game or request has changed between steps; work that depends on the seat is checked again as the turn is published, and redone if it no longer stands.
- Ending a turn with no orders used to load the whole save on the main thread just to validate an empty list (17 to 22 ms). The first order or forecast of each turn did too: it now loads once the map is at rest after the turn, and a real fix (checks and forecasts asked of the Worker) means making every one of their callers wait for an answer.
- Do not judge a landing by average frame rate or p99: the average stayed near 120 fps throughout. Use the longest gap between pictures that carry the page's new content, per turn, and keep the first turn after loading apart, since its code is not compiled yet. In a Chrome trace those are the `PipelineReporter` events with `STATE_PRESENTED_ALL`. `Display::FrameDisplayed` also counts pictures that only an animation of the compositor changed, and missed an 83 ms stall.
- Measuring banner sizes without painting them, and starting the top bar's fit from its last step, looked good in the profile and were within noise on screen. Both were dropped.
- A frame per step is right for one seat, not for a replay or four seats: it slowed fast replay by 15% and made a four-seat turn wait 65 ms (129 ms at 60 Hz). Steps share a frame until 4 ms are used, and a replay waits for none.
- The first battle after loading decodes its pictures on the main thread, inside the frame that draws them (confirmed in a trace: 8 to 13 pictures, about 20 ms over two or three frames, mostly unit sheets). `img.decode()` ahead of time does not help a canvas, which decodes again. Drawing the picture once, or keeping a canvas or `ImageBitmap` of it, does.
- A scenario save has no era for its empires until a turn resolves, so its first turn redraws every town in a new era. Resolve one turn and save again before timing "the first turn after loading".
- The probe's resting camera must not be recomputed each frame: rounding moved it by a hair, and nothing that waits for the map to stand still ever ran.

## Measured in 2D

Longest wait for a picture with new content as a turn lands, in ms: median, and the worst in brackets. 1440x900 at 2x, 120 Hz screen, visible Chromium, one build after another in the same minute. Two or three runs of three turns each; the first turn after loading is left out here. The last column is the city-fire answers sent along with the turn.

| Save | Turns | Before | Steps | Steps and city fire |
| --- | --- | --- | --- | --- |
| `p892-race-panel-t203`, late, no siege | 6 | 46 (50) | 29 (258, once) | 29 (33) |
| `war-swiss-tepid-t180`, units under city fire | 6 | 50 (50) | 33 (42) | 17 (17) |
| `war-mongols-chur-t137`, units under city fire | 4 | 63 (75) | 58 (67) | 46 (50) |

The turn shows 3 to 17 ms later after the Worker's reply.
