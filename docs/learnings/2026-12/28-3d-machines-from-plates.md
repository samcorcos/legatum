## 2026-12-28: Armoured machines built from flat plates, and a walk without a renderer change

- `tools/art/tabletop/units/robots.py` gives each flat plate its own place on the paint sheet and paints it by its own outline: a worn edge, rivets, a seam, and the shadow that lies on it there. Legs that are alike share one place. That reads as armour at every zoom, where plain tiles of one tone read as clay.
- A pack that has a `march` but no `idle` is posed by the distance it has rolled, at rest too. That suits wheels. A machine with legs could stop with a foot in the air wherever a road is not a whole number of steps long, so give it an `idle` clip as well: the renderer then eases it out of the walk into its standing pose.
- One hex plays half of a `march` clip, as it does for a soldier's one step. For four legs to take a full step in each hex, put the walk in the clip twice.
- Turn a piece's `base.rest` before moving its legs about to clear the view: at -0.8 the Hunter-Killer's near leg stood right in front of its hull, and at -0.45 it stands as in its painting.
- Keep an `idle` clip to about 24 rows. The board blends it with a walk or a strike at one of 256 places in the round, so 48 rows step visibly between them, and `a_clip_meets_every_other_movement_where_it_is` fails.
