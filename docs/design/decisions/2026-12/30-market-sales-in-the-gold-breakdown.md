# Automatic market sales count in the Gold breakdown

**Date:** 2026-12-30 (maintainer)

**Decision:** Gold from a "sell everything above" rule appears in the Gold per turn breakdown and its total. The maintainer: "i have iron selling at anything above 50 in supply and the amount of money i get per turn from that doesn't show up in my gold per turn ledger here, which it should".

**Why:** The Gold arrives every turn, so leaving it out made the figure in the top bar wrong.

**How it was built (the agent's choices):**

- Each material has its own line, such as "Iron sales". It shows what the rule should sell this turn if nobody else trades, and changes with this turn's orders. The first sale after setting a rule can be large, because it sells everything already above the limit.
- A sale ordered by hand is not listed: it happens once.
- A unit's upkeep forecast on the build list shows income before market sales and says so, because this turn's sale may not repeat.
- The engine's income figure is unchanged. Offers of Gold per turn, purchases, the bankruptcy warning and the AI still leave sales out, because a sale can bring less than forecast and is paid after upkeep.
