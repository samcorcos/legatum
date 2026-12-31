## 2026-12-31: What makes neighbouring mountains read as one range

- **Cause of "disconnected peaks".** The passes were low and the open notch between two mountains reached almost to the ridge. Raising the passes
  alone gave a wall. An uneven ridge, a filled notch and falling ends together gave a range.
- **Joining mountains diagonally:** an unbroken bank along the shared edge looks like a wall, and small cones look like pins. Low,
  scattered knolls under 4 units work.
- **Dark cracks between blocks of stone look like glazed pottery.** Give each block a slightly different light instead.
- **What a hex may know.** A hex asks only about itself and its six neighbours, and whether each of those mountains stands alone. A newly
  found mountain therefore changes land and paint up to two hexes away (`rise` in land.rs). The
  board paints again exactly the hexes that were made anew (`reshaped`). The fixed distances round the found mountain that came before
  (68, 100 and 145 units) each missed a case, such as a mountain that goes or turns out to be a wonder. A large enough one could work,
  but would paint more than has changed. Anything that depends on more, such as the length of
  a range, would differ on the two sides of an edge. Effects that only one hex knows of must reach nothing on its edges.
- **Biome weights in the ground's paint** may come only from `grounds_at`. Sampling further hexes leaves stale pages.
- **A foothill needs one narrow ridge.** Lifting the whole Hill toward its mountain made a hexagon with a raised rim and a pit in the middle.
- **A leading summit without asking further hexes.** Colour the hexes in three so that any three that touch have one of each. One colour
  leads, and the crest between the other two dips low. A group with three mountains that all touch then has a main top and ways out
  of its valleys, and no straight line of mountains has more than one low pass in three.
- **Noise laid on from above is drawn out into streaks on steep rock.** Take it from the side there (`sided` in crag.wgsl), and
  shorten the brush strokes.
- **Noise must not choose between light and dark stone.** Any hard step on it, and any clamp, makes patches like a dappled hide. Let the
  form choose (`standing` and the sun), and let noise only roughen it by a few hundredths.
- **Lumps of one middle size and plain curved faces look like clay or cloth.** Concave slopes with gullies and thin runnels look like stone.
- **Lone mountains hide the most border.** Their north side counts. A second top to the side and a lower north side cut the share from 16%
  to 5% on one map and did nothing on another, and the review panel (panel 109) preferred the plain earlier peak.
- **Noise costs the most when shaping.** Ask for it only where it counts, ask for several salts at once (`swells`), and leave out crests
  that lie too low before looking at each.
- **A river's water does not run on the hex edge.** It bends a few units to both sides, so stone that stops at the edge shows as a sliver on
  the far bank, cut off in a straight line. The stone of a range now gives way to grass before the edge, in a ragged line.
