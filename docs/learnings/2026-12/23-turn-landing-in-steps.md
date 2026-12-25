# A turn lands in steps, and publishes in one

2026-12-23, issue 2820. Every finished turn missed several screen refreshes in 2D and 3D alike. The 3D layer was a small part of it (about 2 ms): the reply's parsing, the report, the React commit, the canvas and the autosave all ran without a frame between them.

- Work that only reads the finished turn (parsing it, its report and combat plan, the minimap's base) can run in the frames before it is published. The client's generation and the store still change in one task, so no screen shows half a turn. Each step checks that its game, seat and request are still the current ones.
- Ending a turn with no orders used to load the whole save on the main thread just to validate an empty list (17 to 22 ms). The first order or forecast of each turn did too: it now loads once the map is at rest after the turn, and a real fix (checks and forecasts asked of the Worker) means making every one of their callers wait for an answer.
- Do not judge a landing by average frame rate or p99: the average stayed near 120 fps throughout. Use the longest gap between presented frames, per turn, and keep the first turn after loading apart, since its code is not compiled yet.
- Measuring banner sizes without painting them, and starting the top bar's fit from its last step, looked good in the profile and were within noise on screen. Both were dropped.
- A frame per step is right for one seat, not for a replay or four seats: it slowed fast replay by 15% and made a four-seat turn wait 65 ms (129 ms at 60 Hz). Steps share a frame until 4 ms are used, and a replay waits for none.
- The first battle after loading decodes its pictures on the main thread, inside the frame that draws them (confirmed in a trace: 8 to 13 pictures, about 20 ms over two or three frames, mostly unit sheets). `img.decode()` ahead of time does not help a canvas, which decodes again. Drawing the picture once, or keeping a canvas or `ImageBitmap` of it, does.
- A scenario save has no era for its empires until a turn resolves, so its first turn redraws every town in a new era. Resolve one turn and save again before timing "the first turn after loading".
- The probe's resting camera must not be recomputed each frame: rounding moved it by a hair, and nothing that waits for the map to stand still ever ran.
