## 2026-12-28: 3D units: a pack says how it walks and rolls

- `march.rs` knew legs by the number of bones and the pack's name, so any other body glided. `gait` in `manifest.json` now names the feet, when
  each lifts and for how long, the rounds to a hex, and the wheels (`march::Gait`). Packs without one draw the same pictures as before: 200
  contact sheets of all 50 units came out byte for byte the same.
- The stone travels with the piece, so a foot that bears weight stays in pose zero. Only the swing has to be authored.
- Wheels turn in the shader, by ground covered. Their corners name a bone from 128 on, and the axle lies in columns after the last bone
  of the pose texture. That costs no draw call, no bytes a unit and no pose rows. The ground is counted in 16 bits over 2,048 units, and each
  wheel turns a whole number of times on them. So nothing jumps where the count starts again, and the rate is off by less than 2%.
- A turn on the spot needs no number of its own: the shader has the piece's turn, and the axle's x says which side it is on.
- The wheels' two bytes took the place of the paint tint, which nothing that bends uses.
- Found on the way: `Loaded` drops the bones after the upload, so `march::step` is always told 0 bones. Horses therefore do half of their round to a hex, not
  the whole that #3437 meant.
