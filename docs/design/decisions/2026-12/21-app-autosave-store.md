# The iPhone app keeps its own autosaves, and the classic screens' are copied into them

2026-12-21, native client Phase 2a PR 6 (`plans/native-client.md`).

**Decision.** The iPhone app keeps autosaves in its own folder (`crates/native/src/saves.rs`), written by the native
game screens. The classic screens post every autosave to the app whenever they run inside it, whatever the
"New game screens (test)" switch says (not only when they run on the native engine, as
`21-native-2a-turn-loop.md` first put it). The store keeps the newest game's newest 3 turns and the game before it.
The native title's Continue opens the newest.

**Why.** A player who switches screens must find the game they were playing. Copying on every save, not only when the
switch is on, means the copy is there before they turn it on. Keeping the game before the newest means neither set
of screens can delete the other's game. Native to classic is not built yet: the classic screens are what the
native ones replace.
