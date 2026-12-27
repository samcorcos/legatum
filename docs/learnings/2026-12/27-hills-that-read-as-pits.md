## 2026-12-27: a hill reads as a pit when the sun is behind the viewer

- **Symptom.** On the 3D map a hill looked like a hollow once the view was turned (#3422). It happens on land in sight too, so the paper wash
  on remembered land was not the cause.
- **Cause.** The sun stands still over the board. Turned by about 60 degrees, the view has the sun behind it: the near side of a hill is bright
  and its far rim dark, just as a hollow lit from above looks. Nothing in the light is wrong, and turning the sun with the view would make
  every shadow swing.
- **Tested.** Taking the hills' own one-sided paint away only made them softer. They still read as pits.
- **What changed.** The ground's paint now follows how high a place stands over the land round it: dark round the foot, pale on top
  (`raised` in `ground.wgsl`). That holds from every side, because it does not depend on where the light comes from.
- **For the next one.** A shape has to be legible from paint and contact shade alone. Look at it from at least three turns, one of them with the
  sun behind the viewer.
