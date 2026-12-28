## 2026-12-28: A shipped 3D figure can be repainted without its source

- **Every texel knows its place on the body.** Draw a pack's triangles into its own paint sheet and each texel gets a position, a direction
  and a joined part. Stripes, belts, garters and buttons can then be written as rules in map units, and one rule paints all three
  levels alike. `tools/art/tabletop/units/muskets.py` did this until it began to build its men anew (`28-3d-people-from-formulas.md`).
- **A hidden face is mostly a matter of angle.** The normal view looks down from 40 degrees above the ground, so a level brim covers a
  level face. A head lifted by 12 to 14 degrees, a hat tipped back by 8 to 15 and a turn towards the camera showed faces that were
  already painted. Take the turn out again in the march and the strike, or he looks aside from the enemy.
- **Paint darker and greyer than the painting.** The board's tone curve deepens colour: a red read off the painting came out as signal red.
- **Judge a gun's slope in numbers.** Seen from above, a level gun pointing at the camera looks aimed at the ground. The Arquebusier's
  was 3 degrees above level all along; the Musketman's really was at the hip.
