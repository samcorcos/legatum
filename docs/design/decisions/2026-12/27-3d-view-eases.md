# The view of the 3D map eases (2026-12-27)

**Feedback.** Moving the view on the 3D map felt rough: a wheel step, a held key and the lean and turn buttons all jumped or set off at
full speed, and a jump to a unit started with a jerk. Issue #3485.

**Decision (lead).** On the 3D map the view follows what the player asks for, instead of standing there at once
(`app/src/map/tableMotion.ts`):

- **Zoom, lean and turn** follow a goal on a spring that never passes it. Behind an Option drag the view trails the hand by about 45 ms, a
  pinch by 40 ms and two sliding fingers by 60 ms. A step of a wheel is all but done in 0.15 s, and a button in 0.4 s.
- **Zooming** holds one place of the ground under the pointer in every frame on the way, not only at the end.
- **Held keys** take a moment to reach full speed and to stop. One key moves the view 1,200 px a second on every screen. Before, it was 14 px
  a frame, so a 120 Hz screen went twice as fast as a 60 Hz one. With animations off it still is.
  A quick tap moves the view about 12 px, however short it is.
- **A glide** to a unit, a city or a fight takes as long as before, but sets off softly.
- **The player always wins.** A drag, with Option or without, stops a zoom, a turn or a glide and takes hold of the view as it was last
  drawn. An Option drag leaves a held key and the glide to a fight alone, as it leaves the fights. A click acts on the view as it is drawn, never on the one
  it is on its way to, and no order waits for the view.

With animations Off or reduced motion the view jumps, as before. Switched on halfway, it ends a zoom or a turn in the next frame.

**Tried and dropped.** Restarting a timed ease on each wheel event: a trackpad sends one a frame, so the ease never got anywhere (#1322).
The spring keeps its speed from one event to the next.

**Unchanged.** The 2D map, a finger's own flick on a phone, and what every control does.
