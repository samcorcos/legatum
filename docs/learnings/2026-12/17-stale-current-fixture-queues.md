# 2026-12-17: a `.current` test save can hold orders the rules no longer take

- `tools/sim/refresh-save-version-fixtures.py` only rewrites the `save_version` number. Everything else in a
  `.current` save stays as it was recorded, so queued orders can go stale under a current label.
  `app/e2e/saves/p892-race-panel-t203` (recorded 2026-10-17) still had a `Castle` building or queued in three cities
  and five research queues that started on a technology whose prerequisite the empire did not know (Combustion,
  added as a requirement in Rules 158; Steam Power for Railways).
- The engine refuses any queue that holds such an item, so every later edit to that queue failed (issues 2092 and
  2095). A player cannot get there: a real save from another rules version is refused on load.
- The save also predates Sailing, an Ancient technology. No empire knew it, and the engine wants an earlier era
  finished before a later technology is queued ("queue the rest of the Ancient era before it"), so every research
  queue in the file was refused whatever its order.
- Fix the save, not the game: the queued Castles are now Upgrade Walls, every empire knows Sailing, and each
  research queue starts with the missing prerequisite. The phone Research page's `repairQueue`, which existed only for this file, is deleted.
- When a test on a recorded save hits a refusal that a new game cannot produce, check the save's own contents
  before adding game code.
