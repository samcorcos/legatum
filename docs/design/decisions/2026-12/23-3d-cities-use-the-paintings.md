# 3D cities use our paintings on 3D shapes, with walls to scale (2026-12-23)

**Decision (user).** After seeing four strategies side by side in the running game, the user agreed to build every 3D city
by projecting the painted city onto 3D shapes (strategy A). The Blender miniature (strategy B) is the backup.

**Why.** It is closest to the paintings, which are the target, and paintings already exist for every era and size; the
miniature would need at least 72 new designs. The new building kit was a close third, greyer and plainer. Re-lighting the old
city geometry stopped it looking like a cartoon but kept its crooked, crowded shapes. Both are dropped.

**Walls must be to scale (user).** "The walls are clearly far too large to scale." In the paintings a town is shrunk to fit
inside its wall, so a wall stands as tall as a four-storey house. On the 3D map, size walls from the town's own storeys:
about two storeys to the parapet, 3 to 4 m thick, towers at most one and a half times the wall, a gatehouse no taller than a
three-storey house. The town takes the room this frees.

**No outer districts (lead, same day).** A walled city briefly had houses outside its east and west gates. Every large city
then showed the same matching pair, like ears; they widened its outline, and they suggested a mechanic the game does not have.
The painted map has none. The districts, their data and the hosted test that asked for them are deleted. This is an art
decision, not a relaxed test: that test still checks that a late game loads nothing for 3D until it is asked to, and that
returning to 2D changes nothing.

**No low-poly towns (lead, same day).** A city whose pictures are still loading shows its 2D painted sprite, with its walls and
units, and stands up in 3D when they arrive. The old modelled town is deleted, with its houses, streets, gates and wall light.

**Scope.** The 3D map. The 2D paintings have the same proportions; the user chose to leave the 2D map
as it is today. Issue #2353.

**Replaced in part (2026-12-24)** by `24-3d-map-is-a-tabletop.md`: buildings are solid and painted on every side. Walls stay to scale.
