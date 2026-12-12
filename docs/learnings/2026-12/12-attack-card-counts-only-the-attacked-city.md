## 2026-12-12: The attack card counts only the attacked city's shot

- The forecast card folds in city fire only from the city it attacks (`forecast::forecast_attack` sets `city_strike` from the target city; `ForecastCard.tsx::cityStrikeWarning`). A second walled city in range is not on the card, and a civilian-only tile has no combat forecast at all (`forecast_attack` returns None), so no card appears.
- PR #1617 first hid the move preview's "shoots this unit before it moves" line whenever the destination held any enemy (`enemyAt`, which includes civilians). A 5 HP Spearman capturing a Settler next to a walled city then got no lethal warning anywhere.
- Fix: `cityFire.ts::routeCityFireText` takes the route's target tile and drops only the shot of a city on that tile. Tests in `cityFireRoute.wasm.test.ts` cover a lethal civilian capture and a second firing city.
- Rule of thumb: when one surface suppresses a warning because another "already shows it", key the suppression on exactly what the other surface shows, not on a broader predicate.
