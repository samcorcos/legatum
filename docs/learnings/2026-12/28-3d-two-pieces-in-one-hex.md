## 2026-12-28: 3D units: two pieces in one hex stand as far apart at every zoom

- On the 2D map the two tokens of a hex stop growing at 18 px, and their gap with them. Pieces on the 3D table grow with the ground, but took the same gap:
  at zoom 4.8 two of them stood 9 units apart on stones of 22 to 33, and the Field Cannon's gunner stood inside the aircraft beside him. `pieceOffset` (`grid.ts`) now
  has their places in world units, which are those of the opening zoom.
- An aircraft over its city took one of the two places, and with a garrison and a Settler there it stood right in the Settler. It now has a place of its own at the
  back. Beside one unit that is the upper right, and the unit steps to the lower left: at rest every piece faces the viewer's lower right or left, so along that
  diagonal their weapons, trunks and wings pass each other. The other diagonal needs 39 units for a War Elephant, this one 33.
- Straight behind clears them too, but then the unit's badge lies over the aircraft at the opening zoom. Beside two units there is no other room.
- The gap is measured in slices 2 units high, not on the whole outline: wings may reach over a stone. The narrowest is about 1 unit with every pack there is, the
  B-52 and the B-2 beside the War Elephant and the Rocket Artillery among them. `tableMarks.test.ts` measures it on the packs, so a wider model will say so.
- That holds at rest. A piece that turns to fight beside the aircraft can still brush a wing for a moment.
- Zoomed out, the badges of all units in a city hang at one spot, the lower right of its seal, and the aircraft's lay over them. It has the lower left now (`bySeal`), 32 px away, so that
  a mark on either side of a badge still fits between them. Under siege it hangs farther out, because the seal's alarm moves to the lower left when the city's name is above. A garrison and a Settler still share their spot there.
- The town's plate knew nothing of the shown aircraft, so its badge lay over the growth bar. `restingBadges` counts it now, and the plate makes way as for any unit in hand.
- In a city whose units stand among the houses (2026-12-29), the pair stands aslant (`townStack`), so the aircraft behind two has a place of its own there, 31 units
  out at the upper left: that was the nearest of all places that cleared every pack by a unit or more. The houses under its stone make way (`Garrison::takes`). In a
  smaller town the units stand before the houses, so the board puts it behind the town's middle, whichever way the view is turned (`Board::feet`). The houses under it make way there too, anew as
  the view turns.
