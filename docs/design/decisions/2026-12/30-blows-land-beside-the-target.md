## 2026-12-30: A blow lands when the attacker stands beside its target (#4338)

**Problem.** A unit that moved and then fought in the same turn struck while it was still on its way, about one hex too far off. A unit that
was struck and then walked away was already half a hex gone. Both maps had it.

**Cause.** The engine settles the fights of a step before its moves. Playback opened a new movement round only when a unit moved a second
time, so a blow shared the round of the march before it, or of the departure after it.

**Decision (the 3D units lead, under the maintainer's rule that no turn may get longer and that units must not move too fast).**

- Such a blow gets a round of its own. The march ends beside the target, then the blow lands, then the winner steps in.
- The time comes from quiet moments, not from a longer turn. The march sets off while others still shoot, and during the 0.4 s in which the
  camera travels to the fight. A unit never marches before a shot at it, or at a hex it crosses, has landed. Nothing lands before the
  camera arrives, but a shot may leave up to 180 ms earlier.
- On the 3D map the march to such a fight runs at 433 ms a hex. Ordinary marches keep 500 ms. 433 is the limit for making a fight fit: 360 ms was
  found too fast in play. A fight long enough to run at 400 ms already keeps that.
- If a fight still does not fit, it keeps the older timing. The player's own fights come first: only they have the camera's time to use.

**Measured** on 32 recorded turns with fights, each seen by every empire in it (130 views, 110 of them with a queue of the player's own fights),
the same on both maps:

| | before | now |
| --- | ---: | ---: |
| The player's own fights with a mistimed blow, of 188 | 48 | 5 |
| Queues with one, of 110 | 38 | 4 |
| Blows between other empires that are mistimed, of 158 | 82 | 49 (46 on the 2D map) |
| Turns or queues that got longer | | 0 |

In the five that remain a neighbour strikes at once, and his target then leaves or another attacker is still on his way.

**After a skip** the fights not yet begun start their marches at that moment, so a blow can land up to 0.4 s later after the skip than before.
A replay from the turn report can be up to 0.4 s longer for the same reason.
