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
