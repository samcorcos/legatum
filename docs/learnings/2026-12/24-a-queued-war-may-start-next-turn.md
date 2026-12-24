# A queued War may only start next turn (2026-12-24, issue 2805)

- **What it found:** the aircraft hint said "declare War to strike. You can strike the same turn." for every empire at Peace. War on an ally starts next turn, and during a Peace guarantee no War can be declared at all. The iPhone also listed an ally's units as strikable as soon as War on them was queued.
- **Cause:** the words assumed a surprise war, and the iPhone's `spots_in` counted any queued `DeclareWar` order.
- **Rule:** ask the declaration, not the order list: `warDeclaration` for whether War can be declared and on which turn it starts, `warQueuedNow` for whether an attack lands this turn (`war_declaration` and `war_queued_now` in `crates/client/src/diplomacy.rs`).
