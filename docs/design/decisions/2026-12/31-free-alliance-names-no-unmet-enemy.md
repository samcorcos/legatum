# A free Alliance says so, without naming an enemy you have not met (2026-12-31)

**Decision:** An Alliance costs no upkeep while either side is at War with an empire close to winning. When you have met the partner but not that empire, the game still tells you the Alliance is free now. It does not say which empire the partner fights. The offer card says "an unknown empire", as before, and the AI now knows the same.

- `DiplomacyView::upkeep_waivers` holds the partner and no enemy in that case, for every reader: the solo player's view, a guest's, the AI's. An empire you know is named first when the partner fights several.
- The games the AI's search samples draw which unmet leader the partner fights.

**What a player can work out:** that the partner is at War with an empire close to winning. Every empire's VP is public, so when only one unmet empire is close to winning, the player knows its row in the score table. Nothing says its people, land, army or cities.

**Why that is acceptable:** the player already sees it. The offer card gave this reason before, and the coalition strip lists who is at War with the empire closest to winning, met or not. The price is also a cost the player is about to accept, so it must be right (pillar 5). The AI may know what a screen shows (principle 2 of the AI empires charter).

**Unchanged:** an online guest is still sent the wars of every empire close to winning, by seat, because the coalition strip needs them ([31-guests-are-not-sent-unmet-facts.md](31-guests-are-not-sent-unmet-facts.md)).

Issue: #4775.
