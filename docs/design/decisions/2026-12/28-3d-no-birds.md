# No birds on the 3D map (2026-12-28)

**Decision (lead agent for the 3D map; the user leaves the 3D direction to the lead).** No birds fly over the 3D map. Issue #3483 says
"Drop any effect that is not worth its cost", and they were not worth it. What was tried is in #3527, closed without merging.

**Why.** In the real game at normal zoom a flock is a few dark specks. They get lost over roads and slip behind city signs, and nobody
would notice them without knowing where to look. No gulls turned up in the pictures of the coast. A larger or brighter flock would
compete with the units, which must stay the strongest marks on the map.

**Rejected on the way.** Birds true to scale can't be seen at all. Birds over woods are hidden by the speckled, swaying crowns in any
colour. A flock that crosses open fields almost never finds room.

**Instead.** Wind in the woods, hedges and grass, and moving water, make the land live. The branch `claude/3d-birds` keeps the code at
7290aac3c. The lesson: `docs/learnings/2026-12/28-3d-try-an-ornament-on-real-saves-first.md`.
