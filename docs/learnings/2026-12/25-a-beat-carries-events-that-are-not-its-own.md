# A beat's events include some that are not its own (2026-12-25)

`FxBeat.events` (`app/src/map/combatFx.ts::partOf`) is not only that fight. It drops other fights' `FOUGHT` events and other units' moves, but keeps everything else of the turn, because the plan looks some of it up. So `CityBombarded` and `BarbarianCampCleared` from anywhere on the map are in every beat.

Anything that shows a beat's results must check those by tile (`beat.hexes`), as `cues.ts::replayCues` does. Filtering the whole turn's figures by tile instead does not work: an attacker's figure sits where the unit stands now, which may not be a tile of the fight.
