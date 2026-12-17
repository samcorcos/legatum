# A Celtic sack burns the city: no garrison, no occupation lock (2026-12-16, PR 2127)

The forecast card and the phone strip promised an occupation garrison ("a unit that ends its move in Vestige stays as its garrison… until Peace") on a Celtic capture that also said "+180 Gold". A Celtic capture of a city it did not found, and not an original capital, removes the city (core `rules/battle.rs`, the `CeltsNoKeep` branch), so nothing is garrisoned and nothing is locked.

- The core sends `BattleForecast.sack_gold` exactly when the city will burn (`forecast.rs`: Celts, melee, `CeltsNoKeep` on, not their own founding, not an original capital). With `CeltsSack` off it is `Some(0)`: still a burn, no Gold. So `sack_gold != null` is the client's test for "this capture burns".
- `forecastModel` drops `lockWarning` then and says `You will sack <city>`. The last-city warning still applies: burning a rival's last city eliminates them too.
