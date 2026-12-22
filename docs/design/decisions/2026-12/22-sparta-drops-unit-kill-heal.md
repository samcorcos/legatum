# Sparta drops unit-kill healing and keeps city-capture healing

**Date:** 2026-12-22

**Decision:** Spartan melee units no longer heal when destroying enemy military units (`Event::SpartaKillHeal` and its combat forecast / report lines are removed; `FactionRule::SpartaKillHeal` is renamed to `FactionRule::SpartaCaptureHeal`). Capturing a city still fully heals Spartan melee units within 2 tiles (`Event::SpartaConquest`), and Spartan units continue to rest-heal at ordinary rates.

**Reverses:**
- The 2026-11-07 ruling that Sparta's unit-kill heal stays (`.claude/skills/legatum-factions/SKILL.md`).
- [2026-12-16: Sparta's kill heal is visible to the side that lost the unit](16-sparta-kill-heal-visible-to-victim.md) (the mechanic itself is retired, along with its victim report and forecast projections).

**Why:** Early-game Hoplite rush pressure and pre-Turn-60 neighbor eliminations were too snowballing when every skirmish kill healed Spartan attackers back to full. Keeping city-capture healing rewards finishing sieges and preserves Sparta's assault identity without making routine field skirmishes self-healing.

**Issue/PR:** #2303, #2464
