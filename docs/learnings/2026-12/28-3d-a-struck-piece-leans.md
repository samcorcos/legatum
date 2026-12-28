## 2026-12-28: 3D units: a struck piece leans, and a gun rocks back as it fires

- The page sends each piece's lean as two numbers in its pose row, and the vertex shader does the rest (`lean.rs`, `leant` in models.wgsl). So every pack has it without a
  clip, more pose rows or a draw call. The two free numbers a piece has for the swell of the sea carry it.
- Bending has to begin over the stone and grow with height: people give from the waist (squared up to 26 units), a vehicle keeps its shape and rocks over
  wheels that stay down, an aircraft turns about the end of its rod.
- People need little. At 0.24 of their height a crossbow bolt threw them about like dolls; 0.13 reads as a blow taken.
- The lean is worked out from the blows at each moment, not carried from frame to frame, so a dropped frame changes nothing and it cannot pop.
- A propeller's disc is drawn apart from the aircraft, so it has to follow the same lean (`flight.rs`).
- A test that compares shifted pictures sees the grass, not the figure. Where the changed pixels begin and end says which way he went.
- A pack may bring a `hit` clip of its own, about 0.6 s, which starts and ends in pose zero. It then plays with the lean on top.
