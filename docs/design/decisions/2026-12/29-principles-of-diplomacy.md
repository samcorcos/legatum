# Principles of Diplomacy adopted; diplomacy and faction drawbacks work together

**Date:** 2026-12-29

**Decision:** Adopt the seven timeless principles and the Table Test in [`docs/design/principles-of-diplomacy.md`](../../principles-of-diplomacy.md) as Legatum's enduring diplomacy philosophy, separated cleanly from evolving implementation ideas in [`docs/design/diplomacy-concepts.md`](../../diplomacy-concepts.md).

- **Clarification of 2026-12-16 ([`16-alliances-balance-of-power.md`](16-alliances-balance-of-power.md)):** Alliances are the main balancing lever when an empire grows too strong, working *alongside* faction drawbacks (Pillar 8). Balance each faction's compensating drawback as well as we can, while also relying on diplomacy to overcome asymmetric advantages at the table.
- **Principles vs. implementation concepts:** Only the maintainer modifies `principles-of-diplomacy.md`. Implementation concepts, coupled-systems maps, and exploit checks in `diplomacy-concepts.md` are living engineering notes that evolve with playtest and simulation evidence.
- **Reputation reopened in principle:** The 2026-10-03 removal of hidden trust (`2026-10.md`) was for early core-loop simplicity rather than an objection to reputation itself. Future New-Rule RFCs for public deed history, composite war effort, early separate-peace recording, Open Borders expulsion, and chat-driven requests (#4078) still require explicit maintainer approval before merging.
- **Historical log notes for upcoming New-Rule RFCs:**
  - *Declined calls to arms (`2026-10.md`, 2026-10-23):* keeping declines penalty-free while calls remain private agrees with the prior log; answering a call may be recorded as a reliability deed (distinct from war effort).
  - *Separate Peace (`2026-11.md`, 2026-11-06):* recording an early separate-peace deed (fading with war length, observable effort, or collapse) coexists with or amends the prior "not a betrayal" rule while keeping separate Peace legal.
  - *Unshipped 2026-11-11 removals (`2026-11.md`):* folding calls into plain war, free early Alliance exits, and removing betrayal records never matched live rules (`WarCall`, 120-Gold early exit fee, and 20-turn betrayal records all ship in `diplomacy.md`); formally supersede the unshipped betrayal-record removal when the Reputation RFC lands.

**Why:** Maintainer review of PR #4084 (#4079) distinguished enduring design philosophy (what the game is trying to teach and how it guides future trade-offs) from current implementation mechanics that will evolve as gameplay teaches us more.

**Issue/PR:** #4079, #3937, #4084
