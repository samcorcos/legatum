# 2026-12-31: No launch sound from a shooter out of sight (#4592)

**Decision.** A shot is heard as it leaves only when the player can tell what fired it. The sound of its hit, for the shots that have one, plays either way.

- **Units, drones included.** A unit the player saw before the turn or sees after it is heard, also when it falls or walks into the fog the same turn. The report names it and says where it fired from. Any other shooter is silent as it fires, because the report doesn't say what it is. The report may still give the tile it fired from, if the player saw that tile, and otherwise says "from out of sight".
- **Cities.** The report names a city the player knows, so its fire is heard. A city the player has never seen is silent.
- **Aircraft.** They are heard when the 3D map shows them: over the player's own unit or city, or over land in sight. The report calls such an attack an air strike, and both maps draw the aircraft. Its engine is the one of the aircraft drawn, which is a guess from the empire's era when the player knows no better.
- **Air fights.** The engines and a Fighter's guns follow the same test, as its tracers do on the 3D map. Air Defence guns belong to a city the player knows, so they are heard.

The rule is the same on the 2D map, the 3D map and in replays.

**The 2D map draws by the same mark (#4626).** On the 2D map, a shot marked `unseen` shows no missile, muzzle flash or smoke at its source, near or zoomed out. Its impact still shows. Air strikes keep their existing animation (#2097).

**Why.** The sound came at the moment of the shot and seemed to tell the player what stood in the fog. The game doesn't know that itself: the plan guesses the weapon from the empire's era, so the sound could also be wrong. The report doesn't name the unit, and the attack forecast lists only units in sight.

**How.** `buildCombatPlan` marks such a shot `unseen` once, from the same lookup that gives a seen shooter its weapon, and `launchSeen` in `app/src/map/airFlights.ts` answers for every kind of shot. For aircraft it asks the test that the 3D map draws them by.
