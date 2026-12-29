# Principles of Design

**Date:** 2026-12-29

**Decision:** Adopt the seven plain-English principles, the Screen Test, and the three collision rules in [`docs/design/principles-of-design.md`](../../principles-of-design.md) as Legatum's enduring philosophy for visual presentation, art clarity, UI clarity, forecasts, and player-facing rules text.

- **Clean separation from game-rules charters:** Consolidates the enduring art and UI commitments (including map readability, visible growth and war damage, and subtle ambient animation moved out of map-generation rules) in one maintainer-owned charter, while keeping detailed palettes, sizing, screen layouts, and film rules in `.claude/skills/legatum-art/SKILL.md` and `.claude/skills/legatum-ui/SKILL.md` (which cross-link back to this file).
- **Full-screen moment films stay in `legatum-ui`:** Keeps the charter focused on visual clarity, breakdowns, uncluttered screens, and plain rules text rather than specific presentation formats.

**Why:** Keeps art, UI, and readability decisions anchored to one plain, enduring charter shared by `legatum-art`, `legatum-ui`, and `legatum-design-reviewer`.

**Issue/PR:** `#4094`
