# On the 3D map a town shows more from close by (2026-12-31)

**What the maintainer said ([#4454](https://github.com/samcorcos/legatum/issues/4454)).** Cities look fine at play zoom, "but if someone were
to zoom into the city, I would want it to look more like the civ city... our level of detail isn't there right now", with "different
details visible at different zoom levels". Later the same day, on how the detail comes: "there's never a clear moment where it cuts
over", and zooming in only adds detail "to the same underlying model".

**Decision (the agents' choices).** The Ancient town is the first with models made for a close view. The other ages follow in their own
changes.

- **Why the Ancient town first.** Every game starts with it, and the median empire leaves the Ancient Age on turn 53. One set of models
  serves all four of its sizes.
- **At play zoom nothing changes.** The finer models have a part only above 1.6x, counted in the middle of the view. A town that stands
  nearer in a view that leans shows no more for it.
- **The detail grows out of today's town.** Today's town stays drawn. Every corner of the finer houses starts hidden just under its
  surface, with its paint and its light. As the view nears, walls, roofs, beams and doors come through that surface one after another and
  take on their own colours. Up to 2.5x the houses take shape, and what stands on and between them follows up to 3.7x. Today's town
  sinks inward meanwhile and is left out once nothing of it shows. Zooming out does the same backwards.
- **Finer models that arrive late catch up over about half a second**, starting from today's town.
- **Towns that come near together get their detail one after another**, the nearest first, a small step a frame, so that the first zoom on a
  town never stops the game. Each still grows out of today's town.
- **What comes with the closer view.** Doors, windows, beam ends, thatch in courses, stairs, and roofs that are lived on: awnings,
  mats, jars, drying grain, washing. Between the houses stand sheds, small courts, stalls, garden beds, palms and fig trees. A few carts,
  wells and trees stand on the open ground beside the road, and the road itself stays clear for units. Each part grows from its own foot, at a
  zoom of its own.
- **Repeated houses differ.** The town plan often uses one house many times. Close up, each copy takes one of several shapes with the
  same outline and height: another roof use, a wing on the other side, other cloth.
- **The ground of a town is trodden.** Close up, the grass between the houses gives way to bare earth and more stones. This is one
  change to the ground paint, so towns of every age get it.
- **The open ways inside the Walls are paved** with small worn stones that fade out before the doors. There are none outside the Walls.
- **A town reaches no further than before.** The small things stand between two houses, or on the open ground beside the road
  (carts, wells and trees), and clear of roads, lanes, Walls and water.
  None goes over a side of the hex, unless a house there already does, and then no further than it. They shrink away as a unit comes to
  stand there, and from a gateway of the caravans.
- **Lean-to rooms join the houses**, so a town is less a set of separate boxes. Close up, the
  owner's colour over that ground fades, because it made bare earth look like grass.
- **Mud brick and undyed plaster stay the main colours.** Madder red, indigo and ochre appear only on cloth and painted bands, and calmly:
  a town must not outshout units and their banners. Its bushes are green and dry green, hardly any in flower.
  Tiled roofs still start with the Classical Age.
- **Nothing is downloaded until it is needed.** The finer models are a pack of their own, fetched when a view first comes near a town and after
  a picture is up.
- **Low graphics quality leaves the finer models out**, for towns as for units: it neither fetches nor draws them, and a switch to Low gives
  their memory back. A switch to High brings them back as if the view had just come near.
- **A town that changes in a near view changes behind its dust.** The old houses stay, finer or not, until the dust hides them. The new ones
  are there when it clears.
