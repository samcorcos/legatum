## 2026-12-28: 3D units: a pack says how it walks and rolls

- `march.rs` knew legs by the number of bones and the pack's name, so any other body glided. `gait` in `manifest.json` now names the feet, when
  each lifts and for how long, the rounds to a hex, the wheels and the tracks (`march::Gait`). Packs without one draw the same pictures as before: 200
  contact sheets of all 50 units came out byte for byte the same.
- A supporting foot stays in pose zero by default. With `passes: true`, the clip also draws the foot back under the body while it bears weight.
- Two poses are blended, so a foot stands between two rows only if it does in both. Counting feet row by row would let two lift at once.
- The breath of a pack without an `idle` knows only the bones of the first people. A pack with a `gait` doesn't get it, or it would
  move a declared foot or axle.
- Wheels turn in the shader, by ground covered. Their corners name a bone from 128 on, and the axle lies in columns after the last bone
  of the pose texture. That costs no draw call, no bytes a unit and no pose rows. The ground is counted in 16 bits over 2,048 units, and each
  wheel turns a whole number of times on them. So nothing jumps where the count starts again, and a radius of 0.5 to 13, which is checked, keeps it
  within 2% of its real rate.
- A track keeps its shape and its paint slides, by at most one link. That needs one strip of like links in the sheet, and no bone for a link.
- A turn on the spot needs no number of its own: the shader has the piece's turn, and the axle's x says which side it is on.
- The wheels' two bytes took the place of the paint tint, which nothing that bends uses.
- Found on the way: `Loaded` drops the bones after the upload, so `march::step` is always told 0 bones. Horses therefore do half of their round to a hex, not
  the whole that #3437 meant.
