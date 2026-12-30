## 2026-12-30: 3D: a step needs time to be seen (Refs #3745)

- **A clip that plays can still look like a slide.** The winner of a melee played his march over the last half hex, but one step took 262 ms and faded in from standing
  and out again. He was more in the walk than in the stance for about 195 ms, six frames of a film. Three blind judges saw no step.
- **Half a hex is half a step of a march.** One step there slides 93% of the way on the Spearman's pack, about as much as over a whole hex (96%). Two steps slide 61%.
  They need 500 ms: in 262 ms they would be 458 a minute. A horse's one round (30.7 units) fits the half hex (31.2).
- **A unit that dies later in the turn is drawn from its ghost from the first frame.** The ghost knows the road, not the wait at a body. So a winner who was to
  fall later stood in the middle of the hex 220 ms after his blow, then walked on the spot. `locateMember` in `unitPoses.ts` now uses the wait for him too.
- **Test where a unit is drawn, not only that it moves evenly.** A test for jumps between frames passed with that fault. Comparing him with a winner who survives found it.
- **A skip can leave more than the 0.95 hex radii that easing allows.** Half a hex plus a place beside another unit is more, so he jumped.
  And if his next march begins at once, nothing in his state changes, so no easing starts at all. A winner cut off on his way in now eases in both cases,
  as long as he ends up on that hex or marches on from it. Test an interruption with every kind of next frame: standing alone, in a stack, and already marching.
