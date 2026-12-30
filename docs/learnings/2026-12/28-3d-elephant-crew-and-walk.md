## 2026-12-28: The War Elephant's men and its walk

- **Loft arms and bodies; don't thin a rider that was made for something else.** The old driver was the Horseman's rider with one forearm
  bent down by 78 degrees in the mesh, and thinned afterwards: his elbow had one ring left and closed to a point. Now a man is rings
  round his joints, already in his resting pose, with three rings about the elbow and two at the wrist (`crew.py`). At 164 triangles an
  arm keeps its thickness through 90 degrees.
- **Clothes are part of the body's skin.** A strap or a cloth of its own floats as soon as the body is thinned or leans. Painted on the
  torso's own rings, which stand out a little where it lies, it can't.
- **Tell the hand where to be, and work out the arm** (`moves.arm`). The left hands belong to the elephant's head and the howdah's rail,
  so they stay there however the men lean. The right hand is keyed by its place and by the way its shaft points. When a goal is out of
  reach, the hand is drawn in along with what it holds, so it never leaves the shaft.
- **An elephant walks hind foot, then the fore foot of the same side, at every speed, and never trots.** Hutchinson and others 2006
  (https://doi.org/10.1242/jeb.02443); its fore feet are down for longer than its hind ones. `check.py` tests the order, that no
  more than two feet are up at once, and that none goes into the stone.
- **Check the legs that carry the elephant when the other side steps.** The shipped walk sets each foot back on its own spot.
  The renderer holds the supporting legs in their standing pose. In the trials for #3552 and #4230, drawing a foot back 8.4 units
  over the stone bent the loaded knees up to 49 degrees and the elephant crouched. Shortening that sweep to 2.9–3.2 kept the bend
  under 20 degrees but left about 96% of the ground slide. Raising the shoulders cut the loaded front knee to 9 degrees while
  the other folded. From the side, the nearer legs still hid the far side's steps. Compare a single step and three hexes at play
  speed before changing the walk. A straighter supporting leg can read more clearly than a longer stride.
- **A mask by distance from the middle takes the inside of a foot too.** The hind feet had a spur behind them, because the stance moved only what lay
  more than 1.5 units out, and the tail's bone held what was nearer. Near the ground, whatever isn't the tail is foot.
- **Bones are paid for by the row.** 38 bones make a row of 1,824 bytes, so 141 rows took a third of the pack. 24 rows for the walk, 28 for
  the blow, 21 for the fall and 16 for standing look the same, because the renderer blends between rows.
- **Round the poses, and the file packs to half.** As plain floats their last digits are noise. In steps of 1/4096 for the turns and 1/256
  for the places no corner moves by more than 0.02.
- **Every bone that holds a corner is another look at the poses.** The drawing skips only shares of nothing, so a soft bend with a faint
  second or third bone costs as much as a strong one. Taking 0.13 from every share and scaling the rest back up (`build.py`, `FAINT`) took
  8% off with no visible change. A plain cut-off would leave a step in the bend. `check.py` holds the count to the old pack's.
- **Judge a blow from the game's camera, not by the distance in space.** The spear passed 2.5 units from the driver and looked as if it stabbed
  him. The soldier now turns and thrusts down over the rail on his right; `check.py` keeps the spear 5 units from the driver.
- **An African ear gives an Indian elephant away.** The source's ear was 0.43 of the height at the shoulder, and 0.39 broad. On photographs from the
  side an Indian bull's is about 0.24 to 0.32 tall and 0.2 broad, its tip level with the jaw; the game's painting has 0.36 by 0.30. `check.py` holds
  ours to that range, and keeps both ears out of the driver's legs in every clip: the old ones ran through his shins, unseen.
