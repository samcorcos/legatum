# The 2D map stays, as the game's Strategy View (2026-12-27)

*Partly replaced on 2026-12-31: the map stays, but [its look becomes plain and fast](31-2d-map-is-plain-and-fast.md).*

**Decision.** The 2D map is a permanent part of the game, whatever happens to 3D. It plays the role that Strategic View plays in Civ 6: the map for a slower computer, and for a player who prefers the simpler design. It keeps every feature and keeps improving. It is not a stopgap to be removed once 3D is good enough.

**Why.** Some computers cannot draw the 3D map well, some players will always want the plainer one, and 3D needs something sound to fall back on.

**What this means for cleanup work.** "Remove what is left of the 2D era" means only two things: 2D effects drawn on top of the 3D view, and files or code that neither view uses. Anything the 2D map draws or loads stays. A change made for 3D leaves the 2D picture as it was, and its tests show that.

**Unchanged.** 2D is still the default, phones still show only 2D, and the choice is still in Settings under Map view, with the same names. Extends the [December 21 decision](21-optional-3d-map.md). Issue #2353.
