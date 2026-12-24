# A VP takeover replaces the city-taken card (2026-12-24)

When a capture scores a point (a rival's original capital, your own world wonder, a goal city, the Yam Relay Station), the player sees only the VP takeover, or its plate on a phone. The city-taken card is skipped, and the scoring moment's own `effect` and `details` are never drawn.

- #2997 put "Makes nothing for N turns" on the city-taken card, so the biggest captures still didn't say it. Now `idle` in `moments.ts` and `points.rs` adds it to the takeover's `how` line.
- A fact the player must see on a moment with a `gain` goes in `gain.how`, not in `effect`.
