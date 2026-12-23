# Forecast card: a long Walls name pushed the defender's side to the edge

Date: 2026-12-22
Issue: #2539.

- **Cause of "Alpine Redoubt 100 → 0" touching the card's edge at 1440x900:** the two sides sit in a `1fr auto 1fr` grid, and a `1fr` track never shrinks below its content. The defender's Walls figures line (`.fside-hp`) is `white-space: nowrap` and about 158 px wide, wider than that column's share of the 320 px card, so the right track grew and ran over the card's padding.
- **Letting the name wrap above its figures was the wrong fix.** It added a row to the tallest card, which then ran 13 px past the window at 1440x900 and gave back the room won at 1000x600. A card with a Walls bar now takes the 368 px measure a hold already uses.
- **"Walls +10" under a Swiss city in the e2e pictures is the test's doing, not a bug.** `city-assault-forecast.spec.ts` changes the owner's faction in the view only, so the engine still names the row for the real owner. In a real game the engine names it by faction (`combat::city_defense_covered_rules` uses `data::building_name_for`).
- **Strength labels come from the engine as text** (`combat::MOUNTED_CITY_LABEL` and others) and screens show them as they are, so a true minus belongs in the constant, not in each screen.
