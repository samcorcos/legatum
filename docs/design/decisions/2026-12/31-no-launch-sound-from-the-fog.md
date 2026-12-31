# 2026-12-31: No launch sound from a shooter out of sight (#4592)

**Decision.** A shot is heard as it leaves only when the player's report names what fired it. Its hit is heard either way.

- **Units, drones included.** The report names a unit the player saw before the turn or sees after it, and says where it fired from. That unit is heard, also when it falls or walks into the fog the same turn. Any other shooter is "from out of sight" in the report, with no kind and no place, so its launch is silent.
- **Cities.** The report names a city the player knows, so its fire is heard. A city the player has never seen is silent.
- **Aircraft.** They are heard when the 3D map shows them: over the player's own unit or city, or over land in sight. The report calls such an attack an air strike, and both maps draw the aircraft. Its engine is the one of the aircraft drawn, which is a guess from the empire's era when the player knows no better.

The rule is the same on the 2D map, the 3D map and in replays.

**Why.** The sound came at the moment of the shot and seemed to tell the player what stood in the fog. The game doesn't know that itself: the plan guesses the weapon from the empire's era, so the sound could also be wrong. The report says only "from out of sight", and the attack forecast lists only units in sight.

**How.** `buildCombatPlan` marks such a shot `unseen` once, from the same lookup that gives a seen shooter its weapon, and `launchSeen` in `app/src/map/airFlights.ts` answers for every kind of shot. For aircraft it asks the test that the 3D map draws them by.
