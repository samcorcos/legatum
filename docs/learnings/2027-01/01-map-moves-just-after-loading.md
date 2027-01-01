# The map moves once, just after a game opens (2027-01-01)

A new game selects the capital. About 0.4 seconds after its panel settles, the map moves a little to keep the city clear of the panels. A test that reads the camera twice, 0.2 seconds apart, can find it still and read it before that move.

A test that needs a fixed starting place can move the map itself, with an arrow key for example. A player's own move ends the automatic one, and the map stays where the player put it.
