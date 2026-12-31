## Compare a movement forecast with the submitted order and resolved steps (#4559)

A Settler can take a different route from the one visible to the planner. In seed 7101 on ec00e3bee2, Inca 88 moved through (33,13) instead of (34,12) on turn 73. Both paths cost two moves. Changing the movement budget cannot explain that difference.

On b07d06aadf the escort forecast missed ten stops on the same path. Four crossed rivers, three started on a road and three started on Coast. Use the player's next-turn budget and each step's cost. The previous turn's remaining moves do not determine the new budget. Check the escort with the same calculation or it may hold back a Settler it can follow.
