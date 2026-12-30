# A cap on an effect can leave orders that do nothing (2026-12-30, #4380)

Ranged fire now stops at 1 population. Capping the loss was one line; the rest of the work was every place that assumed
a shot at an empty city always does something:

- The aircraft target list, the "this unit has a shot" test and the AI's bomber targets had to leave the city out, or they
  would keep asking for an order with no effect.
- A strike and a shot differ. A strike lands before movement, so the engine can refuse it safely. A ground shot waits for
  movement and can still hit a defender who moves in, so refusing it would break held shots (rules 47).
- `Event::CityBombarded` now also fires with `population_lost: 0`, so the report can say why nothing happened. Anything
  that draws that event must skip 0, or the map shows "−0 population".
- An AI siege with only ranged units used to finish by destroying the city. With the floor it would wait forever, so
  production needed a reason to build a unit that can capture (`production.rs::captor_missing`).
- The core forecasts one hit alone. At a city of 2 population, a second shot was promised a kill that the first shot had
  already used up. Forecasts now take off the hits you have already ordered there (`app/src/bombard.ts::afterOrderedHits`).
