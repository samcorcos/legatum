# Shaping hills and lone mountains on the 3D map (2026-12-31)

- **A soft join lifts the ground even where one side is nothing.** Joining a mountain's height to flat land with a smooth maximum raised
  every hex near a lone mountain by about 0.9 units, and showed as faint straight lines where the last hex that knew of the mountain ended.
  Sink the mountain below the plain by the width of the join before it runs out.
- **A hex may use only what it and its six neighbours know.** Anything else differs between the two hexes on a shared side. An effect that
  only one hex knows of has to be nothing on its sides.
- **Do not measure distance along a direction that changes from place to place.** Map coordinates are in the thousands, so a small change of
  direction moves the measured distance a long way, and the noise read there turned into rows of stitches.
- **A smooth maximum between a cliff and the ridge behind it buries the cliff's foot.** Keep the background ridge down under the edge, or the
  rock is painted on ground that is no longer steep.
- **Bringing every hill to a set height where a unit stands makes a cushion of every hex.** Fit a plane to the hill's own slope there
  instead. Only the bend under a ring goes, and the hill keeps its shape.
- **Work out slow patterns at places a few units apart and read between them.** The direction of the ridges, worked out at every place, made
  the hills five times as slow to raise as before. At places 5 units apart, the same for every hex, it is 2 to 2.6 times on three saves (at
  most 0.4 s instead of 0.17 s, once per load, on a busy computer), and the pictures look the same. The places have to reach past the
  sides of a hex, or two hexes disagree there.
- **Rock on a Hill needs the hill's light, not a mountain's.** In turned views the light on soft slopes is turned round so that a hill does not
  look like a pit. Ledges kept their own light, and the far side of a desert hill came out too dark.
