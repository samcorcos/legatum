## 2026-12-27 — A step on a moving base

In the first Spearman capture for #3390, 26 of 59 moving frames used less than a tenth of the march pose.
The base eased over one hex in 490 ms. The figure faded in for half a hex and out for the other half, so
the slowest part of the slide also held it closest to standing. During the fade it picked the nearer of
two poses. The two-cycle speed limit discarded distance each frame. A 280 ms combat move reached only
0.52 cycles, with no guarantee of landing a foot.

Use elapsed playback time for one footfall per hex on foot and a full cycle on horseback. The base
still follows its eased path. Keep both adjacent march poses through the blend with standing,
and let the foot bearing weight hold its place on the moving stone. Turn wheels by distance
throughout. Blending an axle's half-turn matrix with its starting matrix collapses the wheel
halfway through.

A half cycle moved only one hoof appreciably. Test the actual hoof vertices over one hex, including
the blend at both ends. A winner waiting at the edge takes two steps over the last hex so the pause
lands between steps.

Averaging every bone with its standing matrix to reduce sway flattened arms and nearly erased the
Spearman’s spear. Opposing rotations cancel. Adjust only the three bones of each leg for support and
keep the authored rows exactly everywhere else. Matrix blending can still narrow a swinging leg or
a weapon during the short transition to standing. For the field gun, turn the wheels about the
axle before applying recoil or the fall of the carriage.
