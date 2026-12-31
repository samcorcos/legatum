# On the 3D map a town shows more from close by (2026-12-31)

**What the maintainer said ([#4454](https://github.com/samcorcos/legatum/issues/4454)).** Cities look fine at play zoom, "but if someone were
to zoom into the city, I would want it to look more like the civ city... our level of detail isn't there right now", with "different
details visible at different zoom levels".

**Decision (the agents' choices).** The Ancient town is the first with models made for a close view. The other ages follow in their own
changes.

- **Why the Ancient town first.** Every game starts with it, and the median empire leaves the Ancient Age on turn 53. One set of models
  serves all four of its sizes.
- **At play zoom nothing changes.** The finer models take over above 1.7x. Each has the outline, height and place of the house it
  replaces, so the change shows no jump.
- **What comes with the closer view.** Doors, windows, beam ends, thatch in courses, stairs, and roofs that are lived on: awnings,
  mats, jars, drying grain, washing. Between the houses stand sheds, small courts, stalls, garden beds, palms and flowering trees. These
  grow up out of the ground between 1.7x and 2.3x.
- **Repeated houses differ.** The town plan often uses one house many times. Close up, each copy takes one of several shapes with the
  same outline and height: another roof use, a wing on the other side, other cloth.
- **The ground of a town is trodden.** Close up, the grass between the houses gives way to bare earth and more stones. This is one
  change to the ground paint, so towns of every age get it.
- **A town reaches no further than before.** The small things stand only between two houses, and clear of roads, lanes, Walls and water.
  They make way for a unit's base.
- **Mud brick and undyed plaster stay the main colours.** Madder red, indigo and ochre appear only on cloth, painted bands and flowers.
  Tiled roofs still start with the Classical Age.
- **It costs nothing until it is needed.** The finer models are a pack of their own, fetched when a view first comes near a town and after
  a picture is up. `Board::close_ups` turns them off for a lower drawing quality.
