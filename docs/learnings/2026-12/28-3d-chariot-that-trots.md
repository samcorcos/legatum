## 2026-12-28: 3D units: the Chariot Archer trots, and his crew have real arms

The second pass on `tools/art/tabletop/chariot.py` (#3745, #3552, #3730). It replaces much of `27-chariot-team.md`: the pack now has 64 bones, so what that
entry says of a rig of 19, the quiver on his back and the archer's borrowed shot no longer holds.

- **A borrowed horse stands with one hoof up.** Pose zero sets the raised leg down by its two joints (`PLANTED`). Find the sole after applying
  that pose. The mesh alone puts two hooves above the height used to find them. During the trot each supporting hoof stays level and draws back.
- **The horses are mirror images.** Start one half a round later so that the same diagonal pair on both horses lifts together.
- **A shadow is cast by the next coarser copy, so that copy must lie inside the finer one.** The middle copy's horse cloth was 0.23 units higher than the
  finest's. It threw grey shards on it at close zoom that looked like hide coming through. Give coarser copies the lower offset, never the higher one.
- **An elbow needs its own direction, away from the line of the arm.** The draw arm's elbow pointed "back along the arrow". As he reached forward to the
  string that was the arm's own line, so its side flipped: 175 degrees in one row. Film stills missed it, since the arm's outline hardly
  changed. Turning the elbow about the arrow, from behind him to out in front, leaves 48 at most. Check turns of every bone, not only of the first 19.
- **A hand that passes close to its shoulder whips the arm round**, whatever the elbow does. The way from cheek to quiver goes out before the shoulder.
- **An arrow in a clip must be gone in the row after the release.** The page draws the one that flies. His own, sent ahead or left to
  shrink over some rows, is the thin arrow that hung in front of the horses (#3730).
- **Clothes lofted round the body cost less than clothes cut from scans.** With them the middle and far copies fell from 3,618 and 3,217 triangles to
  2,589 and 1,843, though the crew gained arms and hands. Joining normals that are nearly alike at one point saves about a tenth of the corners.
- **True wheels vanish at 1.25x.** Their rims are 5 cm wide. Only the far copy's rim and spokes are thicker, and only inward, so the wheel keeps its size.
- **Sizes of the real ones** (`published_metres` in `chariot-parts.json`): wheels 0.90 to 0.97 m with six spokes, track 1.57 to 1.80 m, a floor of about
  1 m by half a metre, the axle under its rear edge. The first model had its axle too far forward.
- **Whole joints and a hand on the bow say nothing of the arrow.** It ran through the bow forearm at rest and at the release, came out under the quiver,
  and hung in the air while he set it on the string, all with every joint test passing. The first two were found in review. The pack test now
  follows the shaft itself in each row and copy: through no body, up out of the quiver's mouth, and never out of his hand. An arrow is
  longer than a quiver is deep, so the hand has to come up a whole arrow's length before it may swing forward.
