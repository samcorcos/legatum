## 2026-12-27: Seating a shield clear of a pike on the 3D map

- **Measure one held thing in the other's frame.** The Phalangite's pike ran through his shield at rest, all through the march and in
  most of the strike. Shield and pike are each stiff, so carrying the pike, arm and body into the shield's own frame turns every
  pose into one fixed shield and a moving line. Hundreds of seats can then be tried in seconds, without a build.
- **Clearing the pike is the easy part.** The first seats that cleared it either floated about two units off the forearm or cut into the
  thigh in the lunge. Check forearm, chest and thigh with every trial, at every level of detail, against the pack as shipped.
- **Measure what the renderer draws.** It blends rows in a straight line, blends clips into the stance, and calms the legs of the march
  when the pack loads (`march::prepare`).
- **Sample each level equally closely.** A coarse level has bigger triangles; the same number of points on each made its forearm gap look
  up to twice its size.
- `tools/art/tabletop/phalangite_shield.py` measures the pack in every clip, so run it after any change to his clips, pike or shield. Since #3707
  `units/spears.py` makes the pack.
