# Build-card summaries drifted from faction building yields

A build card's one-line summary (`itemSummary` in `app/src/data.ts`) is the standard building's text unless `CARD_SUMMARY` has an override for the faction. Core changes a faction's building yields in `data::building_stats_for_rules`, and nothing tied the two together, so three cards showed the standard numbers: Egypt's Royal Granary (+2 Food shown, +3 real), Russia's Zemstvo (+3 Food shown, +4 Food and +1 Production real) and Athens' Market (+3 Gold shown, +1 real).

- `data.test.ts` now checks every faction and building: a summary that opens with yields must give `buildingStatsFor(faction, building)`'s numbers. A new faction-boosted (or weakened) building fails it until it gets a `CARD_SUMMARY` line.
- The hovercard's own "replaces … +N" comparison was already right; only the compact line had drifted.
