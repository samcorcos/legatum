## 2026-12-30: The AI's copies of a game must keep who a city belongs to

- The AI plans on copies it builds from what a player can see: the training arena, the tactics arena and the search rollouts. Each one built its own cut-down state. When Limited wars became the rules of every game, three of them silently lost part of the rule (review of #4169).
- The training arena turned on the benchmark setting that puts everyone at war, to drop the treaties. The same setting turns occupation off, so a city there was still its captor's when the garrison fell.
- The tactics arena dropped all relations, and treated a rightful owner with no part in the battle as eliminated. It never applied the lock on a city's own fire, and a freed city did not go home.
- Rollouts started with no war record: no weariness, no countdown and no conquests. Every rollout began as if the war had just started.
- **When a rule adds state, search for every place that builds a `GameState` or a `PlayerView`, and test the copy, not only the game.** A useful test makes the same move in the game and in the copy and compares who holds the city.
- `forecast` code has the same risk on the player's side: "captured" and "freed for its owner" need separate lines, because a freed city brings no point and no upkeep.
