# On the 3D map a destroyed machine explodes, burns and smokes (2026-12-30)

Sam asked on 2026-12-30: "are you properly including an explosion and some smoke and stuff when they die? or does it just look like they
fall apart spontaneously with no explosion or smoke?"

**What was wrong.** There was a flash and some smoke, and the flash came first. But the flames stayed inside the machine's outline, no metal
flew off, and the smoke was one thin puff behind the word "Destroyed" (issue 4239).

**Decision.** The strength and the size are the lead's choice, not Sam's. For every kind in `MACHINES` (`app/src/map/unitPoses.ts`):

- At the moment of the loss, fire and a few dark torn plates fly out past the edge of its base. The dust rises when the wreck lands.
- The wreck turns black in the first 0.3 s, in patches, and stays black while it lies and fades. The renderer does this for every pack
  alike (`lean::char`), because soot painted into a pack hardly showed. Its stone and its owner's ring keep most of their colour.
- The wreck burns while it lies (0.7 s, `30-3d-the-fallen-lie-and-fade.md`).
- A dark column of smoke climbs and stays mostly over its own hex. It has nearly cleared when the word "Destroyed" goes. The first version was
  a third wider and denser and hung over empty hexes after the wreck had gone; both judges of a blind comparison named that as its fault.
  Issue 4239 asked for smoke wider than the word, which then stood over it. The word now normally sits below
  the base, clear of the smoke. Only where there is no room does it go above or beside the piece (`tableCueSpot` in `cues.ts`), and there smoke and
  word can meet. The smoke may therefore be narrower than the word.
- The size fits the machine. A field cannon has only its powder; a rocket truck burns the most (`BLAZE` in `app/src/map/combatFxTable.ts`).
  The flame that stays on the truck's wreck is about half that size: the wreck is low, and the larger flame hid it.
- **The smoke keeps off badges.** It climbs over the hex behind, so it thins over the badge of anyone there, as it does over a town's plate. The
  badge doesn't move. The puffs are scattered, and differ in size and shape: three abreast showed as rows once the fire was out, and equal ones as round blotches.
- When several machines are lost in one turn, the smoke of each is thinner, so that the map stays readable.

**What stays the same.** Turns take no longer: the last smoke is gone 1.23 s after the loss, and playback already ran 1.8 s. The marks are
solid and painted, with no ink and no gore (`25-combat-marks-on-the-3d-table.md`). People, horses, boats and the 2D map
don't change. Far out, the fire and smoke are as they were, but the wreck turns black there too, so that it is the same wreck at every zoom. This change does not move the word "Destroyed". Issue 3745's label work decides where it goes.
