# Research cards: benefit ledger

Selected 2026-10-26 from option C on `astra/tech-card-alternatives`. The October layout used one illustrated row for each benefit. Its heading says Building, Unit, Upgrade, Rule, or Great Work; the effect and gain are one line each. Hover or focus opens the complete description. A technology with one buildable keeps a large painting, even if it also reveals a resource (Education's University and Niter). That layout placed the current era's VP objectives below the five cards.

The shared `techCardUnlocks` model folds an upgrade permission into the unit unlocked by the same technology. The unit appears once with a short “From …” line. An upgrade whose destination is not unlocked by that technology keeps its own row. The tech-unlocked moment uses the same labelled, illustrated rows.

## Current research screen (2026-11-29)

Research now uses one full-screen tree. Each era spreads its technologies across columns determined by prerequisite depth; nodes show a named benefit and yield, with the complete benefit ledger in an inspector that Hide details puts away (remembered per browser, `TechTree.tsx`). A click on a card queues it with its missing prerequisites ahead of it (any number of eras ahead: a far click queues the whole route, foundations included, cheapest first); Shift+click moves it and its missing path to the front (`eraResearch.ts::queueFirst`); with a mouse, hovering a card previews the order numbers a click would add and the finish turn; the inspector's Research now moves a queued technology first. Cards fit the window height and list every benefit. Blue circles number the effective queue, including pending orders, from 1. The current research has a progress bar. Lines show the core-exported prerequisites for the selected technology.

The inspector retains full unlock hovercards, research-cost breakdowns and build forecasts. The Science conversion choice remains available after research is complete. Large strategic screens use the viewport; confirmations remain compact. See #441 and draft #550.

## October before and after (historical)

Each is a full Chromium viewport capture of the Japan research fixture, with all previous eras known and the current era untouched. Both layouts use the same five technology cards and VP rules.

| Era | 1000×600 | 1440×900 |
| --- | --- | --- |
| Medieval | [Before](final/before-medieval-1000x600.png) · [After](final/after-medieval-1000x600.png) | [Before](final/before-medieval-1440x900.png) · [After](final/after-medieval-1440x900.png) |
| Renaissance | [Before](final/before-renaissance-1000x600.png) · [After](final/after-renaissance-1000x600.png) | [Before](final/before-renaissance-1440x900.png) · [After](final/after-renaissance-1440x900.png) |
| Modern | [Before](final/before-modern-1000x600.png) · [After](final/after-modern-1000x600.png) | [Before](final/before-modern-1440x900.png) · [After](final/after-modern-1440x900.png) |

`app/e2e/benefit-ledger.spec.ts` checks every era from Ancient through Future at both sizes. The research and tour specs cover faction replacements, the upgrade line, queue and keyboard actions, and the tech-unlocked moment.

## Refreshed tour shots

The research tour was captured at both sizes. The selected frames show the faction-specific research card, a single unlock, a two-benefit unlock with its upgrade path, a locked stepping stone, the longest unlock copy, Education's large painting, and the queue forecast.

| Scene | 1000×600 | 1440×900 |
| --- | --- | --- |
| Byzantium research | [View](final/tour/1000x600/60-research-byzantium.png) | [View](final/tour/1440x900/60-research-byzantium.png) |
| Single unlock | [View](final/tour/1000x600/80-unlock-card.png) | [View](final/tour/1440x900/80-unlock-card.png) |
| Upgrade path | [View](final/tour/1000x600/80b-unlock-card-two-unlocks.png) | [View](final/tour/1440x900/80b-unlock-card-two-unlocks.png) |
| Stepping stone | [View](final/tour/1000x600/80d-unlock-card-stepping-stone.png) | [View](final/tour/1440x900/80d-unlock-card-stepping-stone.png) |
| Longest copy | [View](final/tour/1000x600/80e-unlock-card-longest.png) | [View](final/tour/1440x900/80e-unlock-card-longest.png) |
| Education | [View](final/tour/1000x600/80h-unlock-card-education.png) | [View](final/tour/1440x900/80h-unlock-card-education.png) |
| Queue forecast | [View](final/tour/1000x600/90-research-forecast.png) | [View](final/tour/1440x900/90-research-forecast.png) |

## Approved branching follow-up (#441)

The merged core contract (#642) uses real prerequisites and a rolling foundation: an era E technology requires every technology from E−2 and older, while E−1 may remain incomplete. The 3-of-5 prototype was not adopted. `techTreeLayout.ts` places same-era prerequisites in earlier columns and routes connections outside cards. `eraResearch.ts` projects unsent queues from core-exported requirement lists; the Rust engine remains authoritative. The fullscreen redesign retains the merged shared research helpers for queue legality and path ordering. Validate it with the actual engine in `research-tree.spec.ts`; the earlier injected-metadata browser fixture is presentation-only evidence.
