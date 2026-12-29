## 2026-12-29: 3D map: a hit clip plays only when nothing cuts it off

The board draws one clip at a time and fades only between that clip and the standing pose, so whatever takes over in the middle of a clip starts from
standing: with the Scout's new `hit` clip his hand jumped nearly 10 world units in one frame. Blows overlap all the time. Two Archers' arrows land 113 to 260 ms
apart, and `planFor` lets every unit fall 60 ms after the blow that kills it, so even a single deadly blow broke its 620 ms clip off.

`cutShort` in `app/src/map/unitPoses.ts` reads the plan ahead. A blow keeps its clip at the first pose, which is standing, if a later blow, the unit's own
strike from its wind-up on, its death, or a wait at a body comes before the clip ends. Its shove, lean and turn are untouched. So in a volley the last blow
plays, and one that kills goes straight to the fall. It needs no memory between frames, so a seek or a skipped frame shows the same pose.

- A long volley (five blows over 620 ms or more) shows only shoves until its last blow, although the first clip might have had time to finish.
- A test of a killing blow must use a death 60 ms after it, as `planFor` does. One with both at the same moment hid this.
- Compare a strike's `starts`, not its `at`: the wind-up takes over up to 350 ms earlier.
