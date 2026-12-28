## 2026-12-25: Ways the 3D board could tell a player what he hasn't seen

Each of these was found once. `unseen_land_changes_no_pixel` and `surfacePrivacy.wasm.test.ts` watch for them.

- **Paint that looks about itself.** The sea's swell read the shore 3 units to each side and so showed a little of an unexplored one. Ground paint may look at most 1 unit about itself. What needs a wider view takes it from data already cut to what the seat knows.
- **The table under the board.** Planks laid out from the map's corner tell where on the map you are. They are laid out from the middle of the land first known, and the lamp hangs over the land known now.
- **A unit without a people isn't always a barbarian.** It can belong to an empire not met yet. The rows say `raider` for barbarians, and nothing else picks a barbarian's figure.
- **Land with no known ground beside it** is drawn as dry plains, whatever it is. Never ask the hex.
- **To prove a filter, break it on purpose** and watch the test fail. Two broken filters passed the first version.
- **To compare two games that differ only out of sight,** take "out of sight" from the player's own view, because allies share it. Drop `archive` from an edited save, or it is refused.
- **The check can cry wolf in a war.** A unit that came into sight and died in the same turn is in neither the old view nor the new one, and hexes claimed one by one leave a border where neither view has one. `leaks` allows both, and only from the seat's own events and views of that turn. Judge every flagged item at the moment it is sent, not at the end of the turn.
