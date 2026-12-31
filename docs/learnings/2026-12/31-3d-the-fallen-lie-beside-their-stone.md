# 2026-12-31: Taking the stone away put the fallen under the land (#4709)

- **Cause.** A unit pack was made with its figure on a stone 2.772 high. In the `fall` clips whoever goes over the edge comes to rest at the foot of the
  stone, at height 0. When the stone went (#4521) the land came up to the height of its top, so dropped weapons vanished and up to a fifth of a man did.
- **Fix.** `rings::lay_on_the_land` raises each part of him in the `fall` clips as the pack loads, by the stone's height times the share of the part
  that lies outside the stone. No pack is rebuilt. The shader and the shadow need nothing, because they read the same poses.
- **Raise a part whole.** Lifting every place below the land to the land would press a man flat. Tilting a part to fit both sides of the edge bent
  weapons, and small parts jumped up to 2.8 in a row of poses.
- **Even it out over time.** Coming past the edge, a part rose by up to 2 in one row. Averaged over five rows to either side it is .25 at most.
- **The first row must stay exactly as it was.** An average over rows gives the first row some of what comes later, so the unit jumps as it is struck.
  The rise now starts as many rows in as the average reaches. A drawing test with a fall of five rows caught it; the test over all packs now checks it.
- **Judge need by the last row.** A tank is wider than its stone but rests at the height of its top, so it must not rise. A unit rises only as far as
  something of it reaches down to the old ground at the end of its fall.
- **When the height of the ground changes, check the clips that leave the base, not only the pose at rest.** Every check of standing figures passed.
