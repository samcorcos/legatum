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
