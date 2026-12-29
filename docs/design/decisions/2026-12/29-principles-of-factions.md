# Principles of Factions

**Date:** 2026-12-29

**Decision:** Adopt the five plain-English principles, the Faction Test, and the two collision rules in [`docs/design/principles-of-factions.md`](../../principles-of-factions.md) as Legatum's enduring philosophy for faction design and balance, and add a central **Principles charters** index table to [`docs/design/design-doc.md`](../../design-doc.md).

- **High asymmetry front and centre:** States explicitly that Legatum's peoples follow TI4/StarCraft-style rule-breaking asymmetry (not minor stat variations or Eclipse-style homogenization), with real trade-offs where different peoples shine in different situations and balance works through drawbacks and alliances rather than sanding factions down to the same template.
- **AI playability stays in the faction checklist:** Keeping "AI must play it" as step 8 in `.claude/skills/legatum-factions/SKILL.md` keeps the charter focused on timeless player-facing faction design.
- **Central Principles index:** Placing one table of all Principles charters in `docs/design/design-doc.md` lets `legatum-design-reviewer.md`, `legatum-design`, `legatum-factions`, and `docs/README.md` link cleanly to one hub instead of maintaining parallel lists.

**Why:** Completes the vertical Principles charter set (alongside open PRs `#4110` for AI Empires and `#4115` for The Map) and fixes four stale lines in `.claude/skills/legatum-factions/SKILL.md`.

**Issue/PR:** `#4094`
