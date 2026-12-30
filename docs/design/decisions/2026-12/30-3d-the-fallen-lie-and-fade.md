## 2026-12-30: On the 3D map the fallen lie a moment, then fade whole (Refs #3745)

**Problem.** The maintainer found it "easy to miss what's going on" on the 3D map. A defeated unit was out of sight 0.58 s after its death.
The sink began at 0.46 s, before the fall (0.7 s) was over, and its depth followed the unit's standing height, so a body lying flat was
covered half-way through. The stand went first. Legs, shields and spears stuck out last.

**Decision.** `SOLID_FALL` in `app/src/map/combatFx.ts` holds the times, in ms after the death:

| | Before | Now |
| --- | --- | --- |
| The body lies whole until | 462 (a machine 245) | 700, the end of its fall |
| It is gone at | 700, out of sight at about 580 | 1,050 |
| The winner sets off onto the hex | 462 | 600, as his swing ends |
| He is there | 700 | 1,200 |

- **It fades where it lies, all of it at once,** with its stand, as an aircraft does that leaves the air. Nothing is left over to stick out.
  Its shadow goes a little sooner, so that no dark patch shows through it.
  This replaces sinking (`27-3d-fallen-pieces-go-under.md`) for all but boats, which still go down into the sea, and siege gear.
- **Its banner goes with it:** half gone once the body lies, then fading as the body does.
- **The winner doesn't wait for the body to go.** He eases off slowly, so most of it has gone when he is over it. If he marches on in a later round
  before 1,200 ms, he is there by then.
- **No turn is longer.** Playback already ran 1.8 s past the last death. The next fight of a queue starts as before, 0.84 s after a death and as
  little as 0.29 s in a turn of nine fights, so there a body may still lie as the next fight begins.
- The 2D map, and a turn that began on it, keep their times.

**Why.** Six blind viewers compared fights at the old time, at this one, and with the body lying until 1.0 s. All read every fight right at all three.
This one was easier to follow than the old in 11 of 12 comparisons. Nobody preferred the longest for a fast game. Three disliked a winner who
stood idle beside the body, and several saw loose pieces in the ground.
