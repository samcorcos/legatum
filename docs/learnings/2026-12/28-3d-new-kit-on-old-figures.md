## 2026-12-28: New kit on old 3D figures, without their sources (#3707)

- **A shipped pack is enough to dress a figure again.** `tools/art/tabletop/units/spears.py` (as it was at `3964f7dcb`) keeps the body, bones and clips, drops the rough
  armour, and lays smooth grids over the old shape. Flexible parts take bone
  weights from nearby old corners. Rigid parts such as greaves and weapons follow one bone.
- **Grids with a patch of paint each are lighter than reduced sculpts.** The Legionary's near copy went from 8,161 corners to 4,087, and his pack
  got a third smaller, while the bands of his armour became clean lines. All three copies share one patch.
- **Judge a strike from the side.** A level spear that points at the viewer is drawn as an upright line, and looks like a stab at the ground.
  Work out its pitch from the poses first: these were 12 degrees below level, not 90.
- **Keep a held weapon on its old middle line.** A new pike set by eye, half a unit off, took the room to the shield from 1.36 to 0.48. The
  standing clip also leans about the weapon's low end, so make that clip again after changing it.
