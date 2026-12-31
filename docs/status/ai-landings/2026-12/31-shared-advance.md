**Battle search shares one advance rule (#3162, 2026-12-31).**

Both tactical planners now use the same code to move a unit one tile closer to its goal. They still avoid occupied tiles and tiles another unit has claimed. In deeper searches, melee units also avoid stepping onto an enemy city during this move. The planners still decide when to advance and break ties by hex coordinates.
