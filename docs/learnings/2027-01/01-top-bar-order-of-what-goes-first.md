## 2027-01-01: the top bar's step order decides which words a 1000 px window ever shows

- `TOP_BAR_COMPACTION` (`app/src/ui/TopBar.tsx`) had the word "Cities" second, so at 1000 px it was gone from turn 1, while the Guide and the advisor say "Click Cities" (#5252). The LEGATUM brand, which does nothing, stayed longer.
- Put a step where its words rank for the player, not where it happens to fit. What is only decoration or already clear from its content (the brand, the label "Research") goes before the name of a button or a figure. The brand also goes before the era's ring and count.
- Check the order on real saves: turn 1's "Choose a technology" is as wide as most late research plans, and two materials are enough to fill a 1000 px bar.
