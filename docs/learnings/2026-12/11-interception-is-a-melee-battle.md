# An interception arrives as a melee Battle with no unit on the map

Core settles a Fighter (or an Air Defence) meeting an air strike as a melee duel (`air::resolve_ranged_phase`): the
viewer gets a `Battle` with `ranged: false`, `air_strike: true`, `at` = the Fighter's city and `attacker_at` = the
striker's base, then a `UnitDestroyed` at the dead aircraft's base. Aircraft are not in `view.units`, so the client's
combat playback treated it as a sword clash with an unknown attacker (melee sound) and toppled the shot-down plane like
a soldier at its own base, and the report added "destroyed at <base>". The strike's target is not in the event.

The client now detects it (`map/combatFx.ts` `isInterception`: a non-ranged air-strike Battle) and plays an
`FxIntercept` in the ranged phase, placed one tile out from the Fighter's base toward the striker (the target is always
within the Fighter's guard range). An Air Defence shows as `defender.unit_kind == JetFighter` with
`damage_to_defender == 0` at a city with `has_air_defence`. Anything that reads Battle events for ground units (clashes,
deaths, map cues, report lines) must skip interceptions.

An AI Fighter only stays home on guard when a rival at war has reached an era whose bombers reach it (`ai::air`
`bombers_likely`); in a test fixture, give the striking player the techs up to Jet Engines or the AI Fighter strikes
instead and nothing is intercepted (`e2e/air-intercept.spec.ts`).
