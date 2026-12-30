# Principles of Warfare

**Date:** 2026-12-29

**Decision:** Adopt the six plain-English principles, the Battle Test, and the three collision rules in [`docs/design/principles-of-warfare.md`](../../principles-of-warfare.md) as Legatum's enduring philosophy for how wars are fought on the map.

- **Clear boundary with Diplomacy:** Warfare covers rules that stay the same in a one-on-one war; multilateral dynamics (alliances, coalitions, treaties, and when wars start or end) belong in [`principles-of-diplomacy.md`](../../principles-of-diplomacy.md).
- **Simultaneous turns stays a core game-design pillar:** Simultaneous turns (`CLAUDE.md` Pillar 7 / `design-doc.md` Pillar 8) exists primarily so multiplayer is fun with no waiting between turns, not as a warfare-only rule, so it is kept at the top-level pillar layer rather than duplicated in Warfare.
- **Counters first, plain language:** Leads with rock-paper-scissors and counters (no single dominant unit to spam all game), followed by deterministic combat, terrain advantages, prepared-but-capturable defences, occupation tying down conquering armies (preventing a small army from rolling through a large empire city by city), and keeping air and future naval combat tied cleanly to the main war without tedious side minigames.

**Why:** Gives combat, unit, terrain, and siege work an enduring plain-language reference and cleans up stale "city capture odds" and "logistics" wording in `docs/design/design-doc.md`.

**Issue/PR:** `#4094`, `#4111`
