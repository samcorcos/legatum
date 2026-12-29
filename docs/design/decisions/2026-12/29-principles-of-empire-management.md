# Principles of Empire Management

**Date:** 2026-12-29

**Decision:** Adopt the nine timeless principles, the Decision Test, and the three collision rules in [`docs/design/principles-of-empire-management.md`](../../principles-of-empire-management.md) as Legatum's enduring philosophy for scaling player decisions, automation, delegation, and advice.

- **Named Empire Management:** Chosen as a clearer, more flavorful vertical title than "Player Control" or "Automation"; covers turn-size scaling, meaningful choices, earned abstraction, automation, visibility, and advice. Only the maintainer modifies `principles-of-empire-management.md`.
- **Encouraging progression & automation bonuses (Principle 6):** Explicitly allows rewarding automation and higher-level abstraction with a bonus to encourage players to move up to the next set of decisions. Overriding automation for a specific or unconventional plan may forfeit that bonus and should cost nothing else, without forcing the player back into running everything by hand.
- **Military delegation stays open in principle:** Clarifies the 2026-12-28 removal of player campaigns ([`28-player-campaigns-removed.md`](28-player-campaigns-removed.md), `#3694`) — that implementation did not work in play, rather than ruling out military delegation permanently if a future design works cleanly.
- **Standing automation controls:** Supersedes the 2026-09-26 blanket "no standing settings" rule ([`../2026-09.md`](../2026-09.md)) specifically for empire-management delegation and automation controls (which city automation and optional Provinces already use).
- **Visibility built in (Principle 8):** Players must be able to see what automated parts of their empire are doing and why without hunting through every city.

**Why:** Late-game strategy should feel like getting promoted in a growing company — starting on the ground floor to build investment, then moving up to bigger decisions rather than repeating turn-1 chores across a large empire.

**Issue/PR:** `#4094`, `#4107`
