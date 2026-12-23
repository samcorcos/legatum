# Unit panel: while a promotion waits, what is blocked folds to its reason

Date: 2026-12-23
Issue: #2675.

- **Measured at 1000x600 with a promotion waiting and all Iron in use:** Sparta's Spearman was 54 px too tall at tier 3, the Horseman 89, and the Archer up to 107. A damaged Archer was 46 px over, and an Archer with an order active 46 to 64.
- **Cause:** disabled buttons. A blocked Upgrade and Siege took about 73 px, and a blocked Retire about 30, each beside a line that already says why.
- **Fix, in short windows only:** the blocked buttons hide while the promotion waits and their reasons stay. They come back when the promotion is chosen. Every state in the tour now fits, so its list of exceptions is gone.
- **A reason has to name its subject before its button can hide.** "Needs 60 Gold" and "Needs ✓ Mathematics" did not, so every line now says Upgrade or Siege, at every size.
- **Not pictured:** a unit in a city, short of supply or in a campaign, and a damaged Archer with an order active. They have the same room to gain, but nothing checks them.
