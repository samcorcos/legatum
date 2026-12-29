## 2026-12-28: 3D units: front wheels steer into a corner

- A wheel in a pack's `gait` may say `"steer"`: 1 on a front axle, about 0.55 on a second one behind it, below 0 for a rear axle that turns the other way. Left out, the wheel stays straight.
- The page sends nothing new. A vehicle already leans out of its turn, so the shader turns the wheel against the sideways part of that lean (`wheel` in
  `models.wgsl`), by 0.5 radians at most, about the wheel's own middle. A 60 degree corner gives about 20 degrees.
- A blow from the side leans the piece too, so it nudges the front wheels for a moment.
