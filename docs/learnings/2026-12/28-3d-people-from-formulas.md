## 2026-12-28: A 3D figure can be built from smooth surfaces in code, with better arms than a carved one

- **One surface, three copies.** `tools/art/tabletop/units/lofts.py` describes a sleeve or a coat as a place for every (round, along). Each copy of the
  figure takes fewer places on it and all share one chart of the sheet, so the paint is laid once and nothing jumps between copies. The packs
  of the three men with long guns went from 0.89-1.12 MB to 0.55-0.63 MB.
- **Skin weights from the same formula** bend an elbow cleanly: rings close to the joint, and shares that depend only on the distance along the arm.
- **Light baked between parts that move apart shows.** The shade of a resting arm stayed black on the coat when he aimed. Arms, hands and gun now
  each take shade only from their own group.
- **A coat over a thigh** needs three things: push the cloth out to where a ray from the middle leaves the leg, let it follow the thigh almost
  fully, and start the coarse copies of the breeches below the hem.
- **A forearm must roll a little with its hand.** Without that the elbow is a pure hinge, and `idle.py` cannot find the joint ("has no joint").
- **When a hand can't reach the gun, move the gun.** Pulling both hands and gun towards the shoulder by what the arm lacks keeps every grip.
- **A staff between a moving gun and the ground is one length.** Aiming it at its footprint left the foot two units in the air when he fired. Fix the length and the
  footprint, and solve for where the stock lies in the fork. Then measure the foot in the packed file, not in the plan.
- **Look for a drill book before posing a soldier.** De Gheyn's plates of 1607 show each step. They corrected a march that had looked fine.
- **Standing and marching are blended matrix by matrix** over the first and last quarter-step (`march.rs::step`, `models.wgsl::pose`). A bone turned by an angle between
  the two keeps only cos(half of it) of its size half-way: at 170 degrees a musket became a sliver. Keep every hand, forearm and weapon within about 85 degrees (0.74) of its
  standing pose, counting roll, and look at the in-between rows: a gun that changes sides also passes through the body.
- **A hand keeps its grip through that blend only if it holds the same spot in both poses.** Two hands that swap ends both let go half-way. Leave one where it is, and
  measure the gap between the meshes at shares 0.125 and 0.875 of a one-hex move.
- **Look at the fall from low down and from both sides** (heading 250 and 80, lean 25). A dropped gun or staff that turns straight from the hands to the ground goes through the raised thighs. Count its edges against the body's faces in every row. A coat skirt has to follow the thighs from about 3 units above the hip joint, or the breeches come through it as soon as the hips bend.
- **Count what a gun passes through on the way from standing to marching**, at shares 0.03 to 0.25 and 0.75 to 0.97 of a one-hex move, and look from behind too. Every point of it goes in a straight line between the two poses. A carry on the far shoulder took a musket through chest and hat, and no small change cured that: the carry has to be near the standing pose, or on the side where the gun stands.
- **Do the same count in the strike, and then measure depth.** The count alone can't tell a butt that is pressed into the shoulder from a stock that goes through the ribs. Points of the gun inside the body, with their distance to the cloth, can. All three men brought the butt up through their side or breeches. One more key half-way, with the butt outside or in front of them, cured each. Search its place over a few values: too far ahead is out of reach, and the arms pull the gun back in.
- **Take live pictures with a map engine built from the same tree.** With one from another branch's CI run, every unit in the 3D map stood as its 2D painting, while all packs loaded and nothing was logged. Check that the figures are solid before showing the pictures.
