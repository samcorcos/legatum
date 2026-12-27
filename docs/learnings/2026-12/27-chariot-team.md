## 2026-12-27 — A new piece from the horses and men already shipped

`tools/art/tabletop/chariot.py` rebuilds the Chariot Archer (#3476) from the shipped packs, with no private source.

- **The packs come apart cleanly.** Join the corners of the finest copy that share a place, then follow the triangles: the Horseman's
  horse, its hooves, bridle and breast strap, and the Archer's head, helmet, vest, bow and quiver are each pieces of their own. The horse is
  whole under the saddle. The Archer has a whole face and hair under his helmet, but a hole at the nape, so he needs a cloth or helmet there.
- **Bone count decides what the renderer does with a piece.** 20 to 25 bones is a person on foot, 32 a rider. This one has 19, by letting the
  Archer's hips and legs ride with the car and sharing his spine between the car and his chest. His whole shot then carries over: move each
  of his bones by the same scale and shift that put him in the car.
- **Clothes made of many small flaps don't reduce.** Blender's collapse stopped at 37% of the vest whatever it was asked. Joining points that
  lie close together first (`weld`) let it go to under 10%.
- **Look at the coarse copy by itself.** At 8% the Archer's upper arm collapsed and left his hand in the air. On an ordinary screen the
  coarse copy is the one drawn at 1.25x.
- **Blender's `CONCAVE` packing of about a thousand small paint islands ran for minutes** without an end in sight. `AABB` takes seconds.
- **A thinned copy can float even when the fine one touches.** The fall is set by the finest copy's lowest point. The coarse copy had lost
  the outer edge of a forehoof, which is what the team rolls over on, and hung up to 0.44 units above the stone. Thin whatever a piece
  stands or falls on no further than the copy that still touches, and measure the gap in every copy at every pose.
- **Look in the game at 1.25x before calling a model done.** The first version looked right in every enlarged preview and was worse than the
  old model on the map: brown crew in a brown car, thin stripes gone grey, no bow to be seen. What worked was a light driver behind a dark
  bow and string, a gilt archer, four broad stripes instead of five fine ones, and a bow half as long again.
- **The flag's height is set by a table, not by the model.** `pieceHeight` (`app/src/map/tableMarks.ts`) gives a chariot 27 units, and the
  flag hangs just over that at the middle of the stone. Anything taller there is hidden, so the crew's heads stop at about 28.
- **Tilt decides whether a bow shows.** Seen from the map's own side an upright bow lay almost in line with its arrow, so it looked like
  a spear. Turned 38 degrees about the arrow, toward the driver, its curve faces the camera and most of it clears the flag.
- **Count only what is seen against open ground.** At 1.25x the chariot's bow is as long on screen as the common Archer's (24 px), yet only
  5.5 px² of it lies against the grass, where the Archer's has 19.8, and it isn't recognised. Moving the archer out and back made that 1.0:
  he goes behind his own crew. Swapping the crew (9.6) or hanging the flag 6 units higher (10.1) would help about half way.
