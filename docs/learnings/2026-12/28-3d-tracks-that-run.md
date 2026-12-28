## 2026-12-28: tracks that run, and a tank people recognise (#3745)

- **A track runs on today's renderer if its links are bones.** `tools/art/tabletop/units/tracked.py` lays 76 to 99 links round the belt, two
  or three to a bone, and both sides share the bones. The looped `march` clip carries each piece once round, and `stride` is the belt's
  whole length. A pack with such a clip and no `idle` is posed by the ground covered, so it stands still when the tank does.
- **A stiff piece can't follow a bend, so choose its place by least squares** over its links (`Belt.spot`), not by its middle link. Three links to
  a bone were too stiff for the Early Tank's tight nose; two were right.
- **A pack without springs must move its belt with its hull.** The Early Tank's hull is the track frame, so any rock of the hull alone broke
  through the belt (`sprung: False`). On the other two the belt and wheels stay on the ground while the hull rocks above them.
- **Check a vehicle against published sizes in the build.** Each `*-parts.json` lists them with links, and the build stops above 5%. The old
  models were off in ways nobody had named: the Panzer's skirts hung as loose plates with gaps, and the Early Tank was too tall.
- **What made the Panzer read as a Panzer** was one near-closed curved skirt round the turret, flat side skirts on rails, eight small wheels in
  pairs and a long gun with a muzzle brake. The number of parts mattered less than their outline from above.
- **A black surface in the first picture is wound the wrong way.** The game draws both sides of a face, so it is not missing, only lit from
  behind. Look at every closed end from low down too: the Tank's nose looked right from above with its side inside out.
- A strike or a fall starts its clip from the first row, so the belt jumps to its first place there (by less than one bone's length). A `gait`
  (`28-3d-a-gait-any-pack-can-declare.md`) holds wheels in place, but a pack that has one plays `march` by the hex and no longer by the ground,
  which would stop a belt of bones from running true. So these three have none.
- A drawing test that borrows a real pack must take out the clips it doesn't mean to test: #3750's track test used the Panzer when it had no
  `march`, and failed on the new one. CI has no graphics card for these tests and skips them, so run them on a machine that has one.
- **Hold every face inside its picture on the sheet, in the build.** The belt's strip repeated after 11 links, but a piece of two or three
  links could start on the last one and run on into the next picture, or round the sheet's edge as the place is kept in 16 bits. It hardly
  showed. The strip now repeats after 12 links, with room at both ends, and `level` stops at any face that reaches out. It found a second
  case at once, on the Tank's wheel brackets.
- Older notes on these packs describe scripts that are gone: `tools/art/landship/build.py` and the drawing half of `tools/art/tabletop/tank/build.py`.
