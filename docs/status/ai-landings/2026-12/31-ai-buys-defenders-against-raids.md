**The AI buys defenders against barbarian raids (`production.rs::buy_ready_defenders`, `analysis.rs::raid_threat`, #4548, 2026-12-31, on at every level, no new parameters).**

The AI buys a defender for a city when the barbarians in sight can break into it: its Walls can't fire, and together they would take it to 0 HP in three turns. Before, only the emergency forecast bought against barbarians, often too late.

Evidence: in 9,072 simulated raids on 14 new maps, played after #4324 at all three levels, it saved 102 towns and lost 5. All 102 were Swiss; the 5 were Mongol. Each level gained. The human benchmark (#4548's pull request) guards against losses but hardly reaches this change: its Proxy games have barbarians off. We ran no full-game strength test, so we claim no gain in win rate.

Tried and dropped: valuing shots at raiders by the city they threaten (46 towns saved, 60 lost on 42 maps), and counting raids in what a city builds (almost no effect). Details: `docs/learnings/2026-12/31-ai-buys-defenders-against-raids.md`.
