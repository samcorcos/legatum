# 2026-12-16 · Rival air strikes were drawn as shells (#2097)

`buildCombatPlan` (`app/src/map/combatFx.ts`) chose the bomb run only when the striking aircraft was in the viewer's
own `aircraft` list. Rival aircraft never are (the view lists only your team's hangars), so every enemy air strike on
your units was drawn as an era shell from a fake spot about 1.4 hexes off: no aircraft, easy to miss. In a human
playtest, Celtic Bombers destroyed five Tanks over four turns and the player never saw a plane. Key air strikes on
`Battle.air_strike`, never on what the viewer owns; the craft comes from `air_contacts`/`air_sightings`, else the
striker's era bomber (`rivalStrikeCraft`). The same trap applies to any effect keyed on the viewer's own lists.
