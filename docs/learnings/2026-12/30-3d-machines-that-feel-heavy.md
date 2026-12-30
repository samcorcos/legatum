## 2026-12-30: 3D units: why machines glided, and what makes them look heavy

- **Cause:** machines already leaned as they set off and stopped, turned their wheels with the ground and turned back after the march. None of it showed at 1000x600: the lean moved a tank's turret 1.2 pixels, and the whole turn back came after the stop, so it looked like a turntable.
- **What shows:** a dip about three times as deep, a turn that starts in the last 0.2 s of the march, a gunner who bends to the wheel, and one low cloud of dust. All of it is page code and 24 rows of one pack's poses. It adds no 3D draw call.
- **A turn that starts early must stay small until the machine stands.** `unitPoses.test.ts` adds up how far a machine travels sideways to the way it is drawn. The limit is 2 map units on a march, 2.5 pixels at the usual zoom.
- **Wheels: tried and dropped.** Spokes 30 degrees apart turn 21 degrees a frame at 60 fps, so they seem to stand still or creep back. Showing a slower turn made no difference anyone could see in a 60 fps film.
- **Dust needs a lit top and a dark foot.** Puffs of one pale colour vanished on grass. Puffs set far apart looked like dots. Mixing the colours over a real frame offline found the look without waiting for the graphics queue.
- **A frozen save only opens in a build with its own `RULES_VERSION`.** When master moves on, film a page change on the commit the save belongs to, if the map code is the same there.
