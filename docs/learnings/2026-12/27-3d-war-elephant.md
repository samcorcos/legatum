## 2026-12-27: Rebuilding the 3D War Elephant from a sculpt

- **Mirror the good side of a posed sculpt.** The source elephant had one foreleg bent. Cutting it down the middle and mirroring the
  side with straight legs gave a standing animal without any reposing, and half the paint. A stance added after the mirroring (each leg
  sheared forward by its own amount, soles held flat) keeps it from looking stamped.
- **Weld before reducing.** The published file splits its corners along every edge of its unwrapping. Reduced like that, it opens cracks at
  5,000 triangles. Welded first, it stays closed at 520.
- **Bend in the source's own places, then reduce.** Every change of shape is a function of where a point was on the source, applied to the
  fine mesh. The paint and the joints ask the same fine mesh what lies nearest, so changing one number moves shape, paint and joints
  together.
- **A shipped rider is a ready crewman.** The packs hold positions, paint and joints, which is enough to take a man off his horse, bend an
  arm and paint him anew. But the packs leave out what a horse or saddle hid: a taken rider has slits in his clothes. A plain
  shape of the clothes' colour inside him closes them.
- **Unwrap once, at the finest level.** The coarser levels keep its places on the sheet, so the three levels share one picture and
  the change between them doesn't show.
- **On a busy server, give shape work its own quick looks.** The build needs about 12 seconds of processor time, but took minutes with
  200 jobs waiting. `RAYS=6` skips most of the light, and a small drawing program of one's own answers in a second.
- **Measure the coarse levels too.** By eye the three levels matched, but at the coarsest the driver's forearms had shrunk to needles and
  his hands hung in the air. `check.py` now fills small cells over the whole surface and counts what doesn't touch, at rest and in both
  clips. Thin arms keep their detail through the reducing.
- **A badge must clear the head where it really is.** The man in the box stands 7 units behind the middle of the piece. Checked against a
  point over the middle, the badge passed; in the game the longest rank cloth touched his helmet at turns 0 and 270. The badge now clears
  the whole space the two men can sweep, so it doesn't jump when the piece turns.
- **Check a mark on the screen with the renderer's own lens, off the middle, and on hills.** Low on the screen and nearly from above, a man's
  shoulders show higher than his helmet. On a hill the stone rests on the highest ground under it, not on the ground at the point asked
  about. The usual stand-in for tests has another lens: `tableStandIn(…, true)` has the real one.
