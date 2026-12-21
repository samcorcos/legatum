# Time "on screen" to a presented frame, not to the next main-thread pass

2026-12-21, PR #2335 (peer review by ChatGPT).

The phone's End turn timer first stopped on the main run loop's next pass after the new snapshot was applied. That
pass can run before SwiftUI commits a frame, and the Metal map draws on its own thread (`EngineSide.tick`), so a
slow map frame would still give a fast reading while the old turn stays on screen.

The timer now stops at the later of two times: the panels' next main pass, and the display refresh
(`CADisplayLink.targetTimestamp`) of the map's first frame presented after End turn changed the game
(`legatum_map_presented` counts presented frames, and every frame looks for a change before it draws). Ground the
turn changed and newly seen unit sprites are painted off the drawing thread and can follow a frame or two later.
Any "time to screen" measure needs a presented frame from the changed state as its end point.
