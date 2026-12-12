# A city's `last_attacked_turn` survives a capture

`City.last_attacked_turn` is not cleared when a city changes hands, and the core still needs it
(Walls repair waits on `WALLS_QUIET_TURNS` quiet turns). So `CityDetail.attacked_last_turn`
read straight from it made the captor's own capture hits look like an enemy attack: the siege
alert flashed "under attack" over a city the player had just won (#1645). The live turn report
was already right (`cityHits` skips our own attackers); the save-backed flag was not.

Fix: the view says no when the chronicle records that the current owner captured the city on
that same turn (`view::taken_on`). View-only, no saved state and no `RULES_VERSION` bump. A real
counterattack on a fresh capture still alarms through the hostile units beside it.
