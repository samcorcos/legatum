## 2026-12-27: the Fighter's olive was on the wrong rows, and too grey

- The 3D Fighter sampled silver for its whole spine, and the olive on its wings was far greyer than its painting's (about 130, 130, 106
  against 117, 108, 68). Moving corners to other swatches could not fix that: the sheet had no olive strong enough to stand off grassland.
- Each triangle had its own random spot on a swatch and a flat normal, so the wings looked patched. One top view of the aircraft on the
  sheet's empty black part gives brushwork that runs on across the triangles, and has room for faint panel lines.
- Colour whole triangles by their lowest corner against a line along the fuselage. The edge then follows one row of corners, with no
  teeth. The plate behind the spinner needs the olive too, or it shows as a white collar.
- Judge the colour in the game. Olive copied from the painting (about 103, 98, 56) came out nearly black-green on the 3D map, and
  126, 120, 80 matches the painting there. The first line between the colours also hid all the metal from the player's seat.
- `python3 tools/art/fighter/build.py` rebuilds both levels from the Git objects at the pinned revision. The picture is a WebP, so its
  hash also depends on the encoder: Pillow 10.2.0 with libwebp 1.3.2 made this one.
- The stand hung wholly on the stone's bone, so in the last 21 poses of the fall its tip came out through the aircraft (more once the
  canopy changed). Its eight tip corners now hang on the aircraft's bone and its eight foot corners on the stone's. A pack change needs
  a check of where its stand enters, in every pose and at both levels.
