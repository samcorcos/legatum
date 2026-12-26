# The 3D board kept the last seat's bridges (2026-12-25)

**What happened.** When another seat takes the 3D board, `Board::update` empties what belongs to the last one, field by field. The
bridges and the units' strides were not in that list. The bridges are set out
again only when the ground, roads or towns change, and a seat that knows no land changes none of them, so the last seat's bridges stayed on
its board. The strides are rebuilt at each drawn frame, so they lasted only until the next one. Found in review of #3187, by reading, before any player had the 3D map.

**Why the tests missed it.** `another_player_never_sees_the_ground_of_the_last` gives the second seat land of its own, which hides the fault.

**What to do.** A field added to `Board` that depends on the seat goes into the `if another` reset in the same change. Test a change of seat
with a seat that knows nothing as well as with one that knows other land.

**Also.** `install_pack` registered a wonder's models before it read where the wonder stands, so a bad pack failed and still counted as
loaded. Check everything a pack says before the first part of it is kept.
