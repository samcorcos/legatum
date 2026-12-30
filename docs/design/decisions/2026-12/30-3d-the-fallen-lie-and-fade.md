## 2026-12-30: On the 3D map the fallen lie a moment, then fade whole (Refs #3745)

**Problem.** The maintainer found it "easy to miss what's going on" on the 3D map. A defeated unit was out of sight 0.58 s after its death.
The sink began at 0.46 s, before the fall (0.7 s) was over, and its depth followed the unit's standing height, so a body lying flat was
covered half-way through. The stand went first. Legs, shields and spears stuck out last.

**Decision.** A defender killed in 3D melee starts falling when the blow lands. The body tips faster at first, so the movement shows when
“Destroyed” appears 60 ms later. A fatal shot still pushes the piece on impact and starts its fall 60 ms later, with the original lean and fall speed.
The table gives milliseconds from the start of the fall. `SOLID_FALL` in `app/src/map/combatFx.ts` sets the fade.
`waitsOf` in `app/src/map/unitPoses.ts` times the winner’s step (`STEP_IN_MS`). `SOLID_FALL` still times anyone else who steps onto the hex.

| | Before | Now |
| --- | --- | --- |
| The body lies whole until | 462 (a machine 245) | 700, the end of its fall |
| It is gone at | 700, out of sight at about 580 | 1,050 |
| The winner sets off onto the hex | 462 | 938, as he finishes drawing back his weapon |
| He is there | 700 | 1,438 (1,200 at first) |

- **It fades where it lies, all of it at once,** with its stand, as an aircraft does that leaves the air. Nothing is left over to stick out.
  Its shadow goes a little sooner, so that no dark patch shows through it.
  This replaces sinking (`27-3d-fallen-pieces-go-under.md`) for all but boats, which still go down into the sea, and siege gear.
- **Dust rises at the same landing pose.** After a fatal melee hit this is 340 ms for people and horses and 164 ms for machines.
  Other falls keep their respective delays of 430 and 260 ms.
- **The banner fades with the body.** It is half gone by the end of the fall.
- **The winner recovers while the loser falls.** The thrust stays extended for about a quarter second. He draws the weapon back until
  about a quarter of the body remains, then walks the last half hex in 500 ms, on foot with two steps.
  If another order follows sooner, or he is killed there, he hurries.
  A winner who moved in the same fight before he struck still has the older times, 600 to 1,200 ms (#4338).
  At first he took one step in 262 ms. Three blind judges saw him slide in without a step.
  Later the same day a winner on foot or mounted got new times: he sets off at 982 and turns back as he walks in (`30-3d-a-winner-turns-as-he-arrives.md`).
- **No turn is longer.** Playback already ran 1.8 s past the last death. The next fight of a queue starts as before, 0.90 s after a fatal melee blow and as
  little as 0.35 s in a turn of nine fights, so there a body may still lie as the next fight begins.
- The 2D map, and a turn that began on it, keep their times.

**Why.** Six viewers compared the old timing with falls that lasted 0.7 s or 1.0 s before the fade. They did not know which was which.
All read every fight right at all three timings. The 0.7 s fall was easier to follow than the old one in 11 of 12 comparisons.
Nobody preferred the longest for a fast game. Three disliked a winner who stood idle beside the body, and several saw loose pieces in the ground.

In a later blind comparison both viewers preferred an earlier fall and a longer wait before the winner stepped in, for both a Spearman and
a Cuirassier being killed. They still saw the winner stand stiffly and glide in. The final version lets him draw the spear back and take a step.
