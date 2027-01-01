## 2026-12-27: the Fighter's olive was on the wrong rows, and too grey

- [The silver finish](../../design/decisions/2027-01/01-3d-aircraft-paint.md) replaced the olive finish on 2027-01-01 (#4946).
- The 3D Fighter sampled silver for its whole spine, and the olive on its wings was far greyer than its painting's (about 130, 130, 106
  against 117, 108, 68). Moving corners to other swatches could not fix that: the sheet had no olive strong enough to stand off grassland.
- Each triangle had its own random spot on a swatch and a flat normal, so the wings looked patched. One top view of the aircraft on the
  sheet's empty black part gives brushwork that runs on across the triangles, and has room for faint panel lines.
- Colour whole triangles by their lowest corner against a line along the fuselage. The edge then follows one row of corners, with no
  teeth. The plate behind the spinner needs the olive too, or it shows as a white collar.
- Judge the colour in the game. Olive copied from the painting (about 103, 98, 56) came out nearly black-green on the 3D map, and
  126, 120, 80 matches the painting there. The first line between the colours also hid all the metal from the player's seat.
- Since 2026-12-28 `tools/art/tabletop/units/propellers.py` builds the Fighter (#3707), and the script that this entry describes is gone.
- The old straight pin hung wholly on the stone's bone, so in the last 21 poses of the fall its tip came out through the aircraft (more once
  the canopy changed). The fix then was to hang its eight tip corners on the aircraft's bone and its eight foot corners on the stone's. The
  Fighter now has the swept stand of the other aircraft: rings of 10 corners near and 5 far, the foot on the stone's bone, the tip on the
  aircraft's, and the rings between shared by both. A pack change needs a check of where its stand enters, in every pose and at both levels.
