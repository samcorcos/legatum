# Phone Research page: three things that were not obvious

2026-12-16, issue 2082 (`app/src/mobile/pages/research/ResearchPage.tsx`).

- **The engine's era is not "where your research is".** `ResearchView.era` is the first era with an unknown technology. On the turn-203 save Sailing (Ancient) was never researched, so the era is I while the queue is in era VI. A page that opens "on your era" opened on Ancient. The page opens on the now card instead, placed above the era of the technology being researched; the gilt underline on the scrubber still marks the engine's era.
- **A save's queue can be illegal under today's rules.** The same save queues Electricity before Combustion, which Electricity now needs. Appending with `queueThrough` keeps the bad head, and the engine refuses the whole `SetResearchQueue` ("Electricity requires Combustion queued before it"). The page sends `researchCards.ts::repairQueue` (each technology folded through `queueThrough`, so whatever it needs moves in front; a legal queue comes back unchanged). The desktop tree's `+` (`TechPanel.tsx::queueOnTree`) still has the refusal on such a save.
- **Chromium's emulated mouse hovers after a touch tap.** In a Playwright `hasTouch` context the mouse stays where the finger was; when a card opens in place and the list scrolls, the row that slides under it gets a `pointerenter` with `pointerType: 'mouse'`, and a `Tip` opens over the buttons. A real phone does not do this. The spec parks the mouse on the nav after each tap (`page.mouse.move(2, 2)`).

Also: `offsetTop` of an element in a scrolling list is measured from the nearest positioned ancestor. The page is positioned, the list was not, so scrolling the list to `offsetTop` overshot by the nav and scrubber (96 px). The list is now `position: relative`.
