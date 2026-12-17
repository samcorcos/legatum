# A Celtic sack was tested three ways in the UI (#2180)

**Date:** 2026-12-17

- The forecast card reads the engine's answer (`BattleForecast::sack_gold` is present exactly when a capture burns the city). The Why? sheet re-derived it in TypeScript as "Celts, and not the city's founder", which left out original capitals (they cannot burn since #2044). So for a Celtic attack on a rival's original capital the sheet hid the goal-city VP line and the upkeep line, as if the city would burn. The advisor did not test at all and always said "captures".
- All three now agree. Where a forecast exists, use `sack_gold`; where there is none (the advisor's reason line, the Why? notes), use `forecastWarnings.ts::celticSack`, which mirrors `battle.rs::capture_city`: the Celts, not a city they founded, not an original capital.
- When the engine adds an exception to a rule (#2044 here), search the app for hand-written copies of the old test.
