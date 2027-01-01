## 2026-12-31: A row added or removed in a panel can break the advisor's ring and the Settle card

- **What happened:** #4878 (provinces in every game) passed every required check and then failed two browser tests in the full suite. Removing the Automate button moved the city's build list up a few pixels, so the advisor's ring on the Granary ran past the foot of the panel (#4903). A new line on the Settle card, "You will run this city yourself.", pushed the card over the minimap at 1000x600.
- **Fix:** the advisor leaves room for the ring, not only the row, when it scrolls a list. The Settle card says who runs a city only when a province will.
- **Next time:** pull requests don't run these tests. After a change to the rows of the city panel or the lines of a map card, run `e2e/settle-lens.spec.ts` and `e2e/tour/first-run-advisor.spec.ts`. Before you say a test already fails on master, find its name in the list of failures of master's latest run.
