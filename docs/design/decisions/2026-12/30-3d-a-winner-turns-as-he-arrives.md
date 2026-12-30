## 2026-12-30: On the 3D map a winner turns back while he walks in (Refs #3745)

**Problem.** A winner on foot or on horseback stood beside the body, walked onto the hex, stopped, and only then turned back to the way he
normally stands. Viewers saw a stop and a second, separate movement.

**Decision.** After a kill in 3D melee, a winner on foot or mounted does all of it in one movement.
Times are milliseconds after the blow. The constants are in `app/src/map/unitPoses.ts` (`waitsOf`).

| | Before | Now |
| --- | --- | --- |
| He sets off | 938, with 76% of the body gone | 982, with 90% gone |
| He is there | 1,438 | 1,438 |
| He begins to turn back | after he is there | on foot 1,188, mounted 1,238 |
| His legs stop | 1,438 | 1,690, just after he has turned |

- **The turn of the game is no longer.** He arrives at the same millisecond as before.
- **He takes three steps on foot instead of two:** two on the way in, the last one while he turns. A horse goes on for half a stride.
- **His weapon comes back over the whole wait.** Spearmen, Horsemen, Cataphracts, Knights and a few peoples' versions of other units have it home early in
  their strike and used to stand still for up to 0.3 s. They now draw it back more slowly (`homeEarly`). The others already move almost until
  they set off, and keep their pace: slowing the start made the end of theirs snap.
- **All of it or none.** `waitsOf` decides once whether a winner gets the new times, the slower recovery and the early turn. He does if nothing else happens to him
  before his last step ends. If he marches on, strikes again, is struck or falls before then, everything stays as it was: he sets off at 938 ms, or earlier if he has to hurry, and turns, if there is time, once he is there.
- **Whoever he strikes or is struck by later,** he turns toward as before.
- **Fast replays** end with him turned back, as at normal speed. With reduced motion he does not take the extra steps.
- Unchanged: vehicles, winners on the water or stepping onto or off it, winners who had to hurry or moved earlier in the same fight (#4338), and the 2D map.

**Why.** Blind judges compared it with the game as it was: a Spearman against a Spearman in two directions, and a Cuirassier. Both judges preferred it in all
three. They found the movement clearly smoother, and nobody walked through a body that could still be seen.
An earlier trial that set off at 688 ms lost, because he walked through the body, but the judges liked the turn itself.

**Still open.** Both judges noticed that the planted feet turn with the whole figure, most of all in a wide turn. A real step in the turn is a separate trial.
