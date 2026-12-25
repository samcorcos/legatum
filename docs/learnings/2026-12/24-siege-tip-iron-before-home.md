# Advisor Siege tip: the engine's reason names only the first thing in the way

2026-12-24, issue #2417.

- `rules/siege.rs` checks territory, then Gold, then Iron, and returns the first that fails. A unit outside your borders is therefore never told it lacks Iron.
- `siegeTip` chose its step from that text, so with every unit abroad and no spare Iron it said "Equip Siege at home". The walk home would have ended at a blocked button.
- The tip now checks spare Iron itself (after this turn's orders) before it sends a unit home, and gives the Iron fix instead. Under a Levy that takes Iron it stays quiet, as it already did for a unit at home.
- General point: a tip that branches on an engine refusal sees one cause at a time. Before it recommends the fix for that cause, it checks the later causes too.
