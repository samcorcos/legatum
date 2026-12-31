## 2026-12-31: 3D units: the Field Cannon's gunner at ease

`tools/art/tabletop/rests/gunner.py`, run by `units/guns.py gun` at the end of its build.

- **Turn a resting boot by no more than about 20 degrees from how the march sets it down.** The board mixes the two poses number by number, and halfway between two turns a bone is short. At 45 degrees the boot shrank to 84% as he set off. `a_man_whose_feet_pass_under_him_stays_whole` allows 95%.
- **Store new pose rows with six decimals.** With five, the test that a hand and what it holds move together from the resting row failed by 0.0002, though the hand never slipped. The error grows with the distance from the middle of the stone.
- **Judge the resting pose in the resting facing first.** A gun that stands still always shows that one. A rammer held in front of him looked best going east, and covered his chest at rest.
- **What stands farthest out limits how much a piece can grow on its stone.** The measure is that more than half of each planted boot or tyre stays inside the stone's outer edge. On the march his right boot allowed only 1.09 times. His march steps now lie 2 units nearer the gun and 0.8 farther forward, which allows 1.25. The resting pose, the attack and the tyres allow more.
- **Move both feet of a walking man over together.** With only the right boot moved in, his legs cut into each other about twice as much as before as they passed.
- **Check a pack after the last script has written it.** The build checked the rammer against the stone before the resting script changed the rows, and missed a dip of 0.01 units.
