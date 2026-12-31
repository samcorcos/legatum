**Recursive AI again (`research.rs::repeat_pays`, `supply.rs`, `search/determinize.rs`, `search/joint_tactics.rs`, #3766, 2026-12-31, every AI level, no new parameters).**

Once every technology is known, an AI empire researches Recursive AI again only when all of these hold:

- It is at Peace, with no urgent threat, arms race or war plan.
- It has 20 Microchips free, so a weapon can still be built after paying 10.
- The added Production makes up for the Science it stops converting before turn 300 and any turn limit. It reads the same gain and turns the player sees.

Its material accounting pays the 10 chips in order with its other builds, and its search carries the steps already taken. Otherwise it converts Science as before.

Evidence: unit tests only. Balance simulations are paused, so no strength claim is made.
