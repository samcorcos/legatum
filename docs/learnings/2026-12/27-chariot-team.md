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
- **Count only what is seen against open ground.** At 1.25x the first bow was as long on screen as the common Archer's (24 px), yet 5.5 px² of
  it lay against the grass, where the Archer's has 19.8, and it wasn't recognised. Tilting it helped little and moving the archer out made it
  worse: he went behind his own crew. What worked was the stance. Turned 100 degrees out over the open side of the car, he shows 21.9
  (middle copy) and 25.0 (coarse), and turns to the front only for the shot.
- **Build a figure halfway through its turn.** Skinning averages the turns of the bones it shares, so a waist twisted 100 degrees from the way
  it was built shrinks by about a third. This archer is built at 50 degrees, between his standing and his shot, and pose zero turns him out.
  A pack with bones is always drawn through its poses, so pose zero need not match the mesh.
- **A shot's clip must let go 0.35 of the way through.** The page sends the arrow off then (`CONTACT` in `app/src/map/unitPoses.ts`) and plays
  the rows evenly; nothing reads the manifest's `hit`. With 61 rows that is row 21 exactly.
- **The first shot has its run-up only in the fights that play one by one**, which open with `BEAT_LEAD_MS` (400 ms). Other empires' fights and
  a replay start their first shot within 40 ms, so there the archer is at the front at once instead of turning.
- **What a clip hides out of sight still shows between two rows.** The Archer's loosed arrow goes from far ahead to under the stone in one
  row. The renderer blends rows, so for about 11 ms the shaft swept back over the horses. Shrink such a part to a point where it leaves and
  let it grow where it comes back; check a clip at quarter rows, not only at whole ones.
- **Joining corners by place alone can tie two things together.** The arrow's nock sits exactly on the Archer's string. Joined there, the
  string and shaft became one piece, and six triangles stretched after the arrow in the shot. Join corners only where their main bone is
  the same too. A check that follows a bone's own corners misses this: look at every triangle with any share in it.
  `scripts/test_chariot_pack.py` does, at quarter rows, in all three copies.
- **Blender's collapse leaves edges shared by three triangles alone.** The Archer's quiver is a tube with five feathers standing in it, joined
  that way. Asked for 70 triangles of its 250, the collapse stopped the feathers at 68 and thinned the tube away: what was left was a tuft of
  feathers, afloat behind his shoulder in every copy. Thin such parts apart: 30 triangles alone keep the tube its full length. Counting
  triangles, stretch and cuts didn't show it, and a cut check passes a part that is missing. The film did. The test now asks for the quiver's
  height, and that it touches his back in every pose.
- **The renderer draws both sides of every face.** The Archer's kilt has a dark lining just inside the cloth. Thinned with it, pieces of the
  lining came out through the pleats as black slits: 6% of the looks at a kilt from all around in the finest copy, about 30% in the coarsest.
  A preview that hides faces seen from behind never showed them; the film did. Draw previews with both sides. The lining is now left
  out of both men (`without_lining`), and `scripts/test_chariot_pack.py` looks at each kilt from all around in every copy.
- **A borrowed movement brings its faults along, and later repairs don't reach it.** The Archer's draw arm turned over from one row to the next
  (`27-3d-arm-snaps.md`). The chariot had copied that shot before it was repaired, and `tableStrike.test.ts` leaves out packs with fewer
  than 20 bones, so nothing said so. `chariot.py` now also stops when a source's `poses.f32` changes, not only its mesh.
- **Playing every second row doubles every turn.** The repaired Archer turns his arm by 54 degrees a row at most; at double speed that was 76.
  In three rows the arm now lags a pose or two of his behind the body (`LAGS`), carried on his chest so that the shoulder stays whole. Letting
  it lag in one row alone, just after the release, only moved the fast turn to the next row. `roll.py`'s own smoothing left 72 or more there.
- **A model's cost close up is two copies, not one.** The map draws each piece again for its shadow with the next coarser copy (`board.rs`). At
  2.4x and density 2 the first pack asked for 7,991 + 4,552 triangles against the old one's 4,497 + 3,753, and 30 of them cost 0.56 ms more a
  frame, though it had fewer corners. At 1.25x the two packs asked for nearly the same number and cost the same. So the limit is on the sum: `chariot.py`
  stops above 8,250 in the two finer copies. What paid for it was mostly what can't be seen at 2.4x: the reviewed middle copy, with the
  thin bow and the round stone of the finest, overlaps the old finest outline by 96%.
- **A builder that reads shipped packs breaks when one of them is rebuilt.** The War Elephant's rebuild (#3499) kept the stone's shape but moved its
  paint and its fall by a hair, so new checksums would have changed a reviewed pack without a word. The first elephant is read from Git at a
  fixed commit instead (`PINNED`), which needs a clone with that much history. Rebuild the reviewed pack byte for byte first, then change it.
  The Horseman was next: #3659 only added standing rows at the end of its `poses.f32`, which this pack doesn't use, and the check stopped the
  build all the same. Then #3716 reworked the Archer, all six files. All three are pinned now. Pin every pack a builder reads from the start:
  waiting for each to change cost two more rounds of merge, rebuild and review.
- **The arrow on the map starts from a place in a table.** `CHARIOT_SHOT` (`app/src/map/tableMarks.ts`, #3639) was measured on the old chariot, yet
  the new archer's arrow point is 0.3 units from it as the string lets go. `tableMarks.test.ts` holds it to 2.5: run that when the stance changes.
- **A contact check that follows only the nearest few places can lose them.** In the new middle copy the twelve places nearest the quiver at rest were
  mostly on the kilt, which stays with the car as he turns, so the test saw a gap of 1.4 where the true one is under 0.2. It follows sixty now.
- **A copy that is right at one zoom has to be looked at again at the zoom it moves to.** As the middle copy, the horses' cloth had hide standing up to
  0.74 out through it, and at 1.25x nobody saw it. Made the finest copy, it showed as flecks at 4.8x. Lifting the cloth clear took more than
  twice its height and looked puffy. Leaving out more of the hide that the cloth covers, and then lifting a little, took it to nothing for fewer
  triangles. The outline of the whole piece doesn't show such a fault: it overlapped by 96% with and without it.
