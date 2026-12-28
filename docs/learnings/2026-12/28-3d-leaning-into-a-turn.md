## 2026-12-28: 3D units: riders, vehicles and aircraft lean as they set off, turn and stop

- One rule gives all of it: the piece's pace over the ground is smoothed twice, over 70 and 200 ms, and the difference between the two is the lean (`unitPoses.ts`). It is a push
  forward on setting off, sideways in a turn and back on stopping. A rider and an aircraft lean the way of the push, a vehicle's body against it.
- The pace is counted along the unit's road only. A lunge, a shove or a step aside for a partner is not travel, and would throw a rider about.
- The smoothing goes by time, not by frames, so slow frames give the same movement.
- The page has to ask for frames until the lean is gone, or a rider stops half way upright (`settling`).
- `Loaded` dropped the pack's bones after the upload, and `march::step` was told 0 of them. So the horses of #3437 did half of their round to a hex. `Loaded::bones` keeps the number.
