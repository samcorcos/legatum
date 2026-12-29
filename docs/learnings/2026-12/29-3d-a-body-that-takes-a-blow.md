# 3D units: a body that takes a blow (2026-12-29)

The Scout is the first pack with a `hit` clip (#3745, a pilot). A pack needs no more than the clip: the renderer plays it for 620 ms from the moment the blow lands.

- **Give it what the map doesn't.** The map already shoves a struck piece up to 9 units back and leans it from the waist. The clip only bends the knees, turns one shoulder away, brings the free arm in as a guard and swings the cloak late. His hips go back half a unit and down 2.9.
- **There is a window.** The renderer blends the clip with standing until a share of .1 and again from .8, by plain mixing, which shrinks a limb that is far from its place. So the clip is deepest at .16 and back in the standing pose by .82.
- **A staff on the ground tips about its foot.** Tipped back, it is out of reach of a hand that sinks, and the hand lifts it off the stone. Tipped 4 degrees forward, after the shoulder, it stays down.
- **A second blow starts the clip again from standing.** Two shots at one unit can land 190 ms apart, and less in a big volley. The hand then jumps some 10 units in one frame, against 3 in the clip itself, and the head 3. A death in the middle does the same. A pack can only keep the movement small and the return early. A cure belongs in the renderer: blend from the pose he is in.
- `idle.py` finds the joints from every clip but the fall, so a new clip moves the last bits of the idle rows (5e-7).
