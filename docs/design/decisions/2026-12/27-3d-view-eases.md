# The view of the 3D map eases (2026-12-27)

**Feedback.** Moving the view on the 3D map felt rough: a wheel step, a held key and the lean and turn buttons all jumped or set off at
full speed, and a jump to a unit started with a jerk. Issue #3485.

**Decision (lead).** On the 3D map the view follows what the player asks for, instead of standing there at once
(`app/src/map/tableMotion.ts`):

- **Zoom, lean and turn** follow a goal on a spring that never passes it. Behind a pinch or an Option drag the view stays within a frame or
  two of the hand. A step of a wheel takes about a tenth of a second, and a button about half a second.
- **Zooming** holds one place of the ground under the pointer in every frame on the way, not only at the end.
- **Held keys** take a moment to reach full speed and to stop. They now move the view 1,200 px a second on every screen. Before, it was 14 px
  a frame, so a 120 Hz screen went twice as fast as a 60 Hz one.
- **A glide** to a unit, a city or a fight takes as long as before, but sets off softly.
- **The player always wins.** A drag stops a zoom, a turn or a glide where it is. A click acts on the view as it is drawn, never on the one
  it is on its way to, and no order waits for the view.

With animations Off or reduced motion the view jumps, as before.

**Tried and dropped.** Restarting a timed ease on each wheel event: a trackpad sends one a frame, so the ease never got anywhere (#1322).
The spring keeps its speed from one event to the next.

**Unchanged.** The 2D map, a finger's own flick on a phone, and what every control does.
