# 2026-12-30: 3D: one fall for five riders

The fall of the Horseman, Cataphract and Knight, carried to the Cuirassier and the Keshig (#3745). Code: `tools/art/tabletop/units/rider_fall.py`.

- **Share the horse's fall too.** The late horses rolled the other way. The rider's keys only fit the roll that they were found against, so
  the late riders take the horse's fall (`topple`) with the man's. With both, the keys cleared the horse at once.
- **A joint that only bends one way does not say where it is.** The late packs' horse legs turn about one axis, so a fit puts the joint
  anywhere along that axis, and by default in the middle of the horse. That shows only once the horse rolls. `R.joint` takes a place to be
  near, and `SIDES` gives it.
- **An archer sits side-on.** The Keshig's shoulders lie along his aim. Turning his face to the front by turning his chest with it put one
  shoulder in the air as he lay. His chest comes 45 degrees to the left and his face 85 degrees back to the right.
- **Test between the keys.** A search that looked only at its own key times gave a bow that was clear at .52 and at .56 and went through the
  horse's neck at .54.
- **A weapon that is let go early falls better.** Held until he tips, the pistol jerked as his hand did. Let go at .17, while his hand still
  moves slowly, it flies in one smooth curve and lands clear of him.
- **Measure the ground for what he holds as well.** The Keshig's old fall left his bow 12.7 units under the ground. `riderFall.test.ts` now
  fails if any part of a fallen rider lies under it.
- **A fall has a good side and a bad side.** Going away from the player, the horse turned only 2 to 5 degrees on the screen between the blow and
  the ground, against 30 to 35 toward him, and seemed to stand until it vanished. How much of the rider can be seen says nothing about this: it
  was 98% or more in every heading. Look at all six headings, and measure how far the horse's outline turns.
- **Mirror the joints, not the rows.** Turning finished rows over tears the knees by 6 to 8 units, for left and right are not made alike. Work the
  fall out for a mirrored rider with his own joints and turn that back (`fall_left`). No new keys were needed for the body.
- **He holds his weapon in the same hand on both sides.** In the left fall his arm starts as in the right one, lets go, and only then goes over to
  the mirrored keys. Following the mirrored arm from the start made the pistol jerk.
- **A tail that stays up looks like a toppled toy.** Facing SW the horse's length runs up the screen. The first mirrored fall kept the rump high and
  the tail raised, and one judge preferred the older fall there by 6 to 4. What fixed it: the tail hangs behind the fall and ends on the ground,
  the horse pitches less, and it swings round to lie across the screen (`TAIL` and `TOWARD`). Then both judges preferred the new one, facing W
  and SW, in both units. In their fall to the right these two still have the raised tail. The Horseman's has the low horse (`fall_low`), and it won.
- **What he holds should land where he does.** In the first try at the Horseman's left fall the spear first dropped on the far side of the horse
  while he fell on the near one, and a judge named it in all three headings.
- **A new fall can win in some facings only.** Keep the older fall in the pack for the others, under the name the engine plays there (`fell` in
  `crates/render/src/board.rs`). Those headings then look as before, and nobody ships a view that was not judged. It costs the same 41 KB, compressed, as a second new fall.
- **Film a fall where no city banner covers it.** Facing NW, a banner hid nearly all of a new fall and only the horse in the old one, so the pair
  could not be judged. Look at one full frame of each heading before the films go to judges.
- **Give a weapon open ground to land on.** The pistol lay just behind a hoof, and on the screen it seemed to stand on it.
- **Straight legs look like a horse on its back.** They lie level, but rise above the body on the screen. Bent, the fallen horse is lower than the
  standing one.
