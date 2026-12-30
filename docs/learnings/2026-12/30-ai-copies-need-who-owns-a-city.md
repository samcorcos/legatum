## 2026-12-30: The AI's copies of a game must keep who a city belongs to

- The AI plans on copies it builds from what a player can see: the training arena, the tactics arena and the search rollouts. Each one built its own cut-down state. When Limited wars became the rules of every game, three of them silently lost part of the rule (review of #4169).
- The training arena turned on the benchmark setting that puts everyone at war, to drop the treaties. The same setting turns occupation off, so a city there was still its captor's when the garrison fell.
- The tactics arena dropped all relations, and treated a rightful owner with no part in the battle as eliminated. It never applied the lock on a city's own fire, and a freed city did not go home.
- Rollouts started with no war record: no weariness, no countdown and no conquests. Every rollout began as if the war had just started.
- Fixing that exposed two more gaps in the same copy. It had the countdown but not the victory hold that pauses it, so it ended wars that go on. It took a captured city's founder from whoever held it before, so a capital kept at Peace scored nothing.
- The tactics arena recorded a teammate's lost city as the viewer's own, because the capture code only compared teams. When freeing a friend's city got its own rule (#4138), that shortcut turned it into a conquest, with Spartan healing. Keep the real owner in a copy, even where today's code can't tell the difference.
- The training arena then had occupation but no treaties. With no treaties everyone is at war, so a friend's city was burned.
- **A copied clock needs everything that starts, stops or pays out on it.** List each field the rule reads and fill it, or say why the player can't know it.
- **When a rule adds state, search for every place that builds a `GameState` or a `PlayerView`, and test the copy, not only the game.** A useful test makes the same move in the game and in the copy and compares who holds the city.
- `forecast` code has the same risk on the player's side: "captured" and "freed for its owner" need separate lines, because a freed city brings no point and no upkeep.
- A city's defender may belong to another empire: an ally's soldier that freed the city stays as its guard (#4138). Both arenas kept only the two sides' units, so the AI saw the city empty. They now carry that soldier with its treaties, and the core rules decide whether it fights or steps aside. Ask `analysis::defends_city`, not `u.owner == city.owner`.
