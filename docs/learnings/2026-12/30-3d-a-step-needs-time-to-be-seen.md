## 2026-12-30: 3D: a step needs time to be seen (Refs #3745)

- **A clip that plays can still look like a slide.** The winner of a melee played his march over the last half hex, but one step took 262 ms and faded in from standing
  and out again. He was more in the walk than in the stance for about 195 ms, six frames of a film. Three blind judges saw no step.
- **Half a hex is half a step of a march.** One step there slides 93% of the way on the Spearman's pack, about as much as over a whole hex (96%). Two steps slide 61%.
  They need 500 ms: in 262 ms they would be 458 a minute. A horse's one round (30.7 units) fits the half hex (31.2).
- **A unit killed on its way falls where its road ends, not where it is drawn.** `deathPos` knows nothing of a wait at a body, so the winner jumped to the middle of the hex.
  He now arrives before he dies (`waitsOf` in `unitPoses.ts`).
