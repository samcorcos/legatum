# 2026-12-16 · Losses are never silent (#2097, Part 1)

In a human Russia playtest, Celtic Bombers destroyed five Tanks, a Howitzer and two Bombers over four turns and the
player saw none of it: they found out from missing units and rewound twice. Your own losses must never pass silently.

Decided (Part 1; the queued combat playback is Part 2):

- **A rival air strike is drawn as an aircraft on its bomb run**, never a shell fired from nowhere. The aircraft is the
  kind the report or your sightings name; when nothing names it, the striking empire's bomber for its era.
- **A unit lost with no battle seen** (caught in a city that fell) still falls on the map. An aircraft lost in its
  hangar is not a figure on the map; the Losses card tells it.
- **The Losses card.** Whenever your own units are destroyed, one card sums the turn up in at most 15 words ("Lost 2
  Tanks and Kazan to Celtic air strikes"), lists each loss (a tap shows it on the map, the tile left clear of the
  card) and has one button, Show losses on map (the first loss). It is not part of the turn's story: it owns no Return key,
  has no timer, stays until closed or the next turn resolves, and is never folded into "+N more". It never names an
  empire you have not met ("an unknown empire"), and an air strike from an empire you have not met is "an air strike".
  A city lost the same turn is named on it and its own plain loss card is folded in; a loss with a point, a wonder or
  a raid film keeps its own card. A turn that loses only cities keeps the city cards (no Losses card).
- **Phone:** a one-line notice (at most 40 px) that opens This turn's report, not a prose card over the map.
- **Turn report:** your losses lead the report in their own Losses group, one line per loss (the battle that destroyed the unit; its separate "destroyed" line is dropped).
- **Layout (UI review of #2116):** the card appears once the turn's strikes have landed; under a timed story card it is a one-line strip; it hides while the turn report is open.
- Map animations Off or reduced motion: no animation (the map cue stands in); the card still shows.

Why: the data already reached the player (`UnitDestroyed`, `Battle` are visible to their owner); only the presentation
hid it. Pillar 9 (the next action is obvious) and the maintainer's direction that a player's own units being hit or
destroyed must never pass silently. Design review: pass with changes (2026-12-16), applied above.
