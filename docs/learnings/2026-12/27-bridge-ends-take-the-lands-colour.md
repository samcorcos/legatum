# A bridge meets its road by taking the land's own colour (2026-12-27)

The 3D map's first bridges (#3479) had a deck of their own stone that ended in a hard line across the road. A model's corners
can say how much of the land's own colour they show (`extra.z` in `pack.rs`). The new deck raises that share to the whole at
both ends, where it dips just under the bank, so the painted road runs on to it with no seam, whatever ground it crosses.

- The parapets open outward and sink into the bank. Straight ones ended in a cut block that stuck out past the road.
- `OVER` in `bridges.rs` is how far a crossing unit is lifted. It has to follow the height of the parapets. Clearing them in
  the middle is not enough: a base is wider than the bridge is long, so its rim is over the crown long before and after its
  middle is. The lift stays whole until then, and `no_base_cuts_into_a_wall` checks every wall corner on the way.
- The lift asks how much of the stone lies under the base, along the bridge and across it. A plain distance from the bridge's
  middle also raised pieces that stood clear beside it, up to 2 units over flat ground.
- A river may wander to 24 units from a hex's middle, nearer than the widest base can clear. A piece that rests there stands on
  the ground, over the low end of a ramp, and takes its lift only as it walks (`Pose::lifted`).
- `tools/art/bridge/build.py` makes the pack from nothing. The first one needed a picture that was never in the repository.
- A deck in the road's own colour, between thin walls, was all but invisible at normal zoom (1.25), where a crossing matters
  most. The walls are now thick with pale tops and the deck is paved. Judge a bridge at normal zoom first.
