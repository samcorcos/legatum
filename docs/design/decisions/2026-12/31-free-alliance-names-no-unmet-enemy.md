# A free Alliance says so, without naming an enemy you have not met (2026-12-31)

**Decision:** An Alliance costs no upkeep while either side is at War with an empire close to winning. When you have met the partner but not that empire, the game still tells you the Alliance is free now, wherever it shows you the price. It does not say which empire the partner fights. The offer card says "an unknown empire", as before, and the AI now knows the same.

- `DiplomacyView::upkeep_waivers` holds the partner and no enemy in that case. The solo player's view, an online guest's and the AI's all get it from one place in the engine.
- The entry is listed only when this empire is shown a price: the Alliance is signed, an offer of one is waiting, or one can be offered now. The Inca use no Gold and are shown no price, so they never get it. Without the entry nothing says that the partner is at War.
- An empire you know is named first when the partner fights several.
- Two offers with an unnamed enemy each say so on their own line, since the enemies may be two empires.

**What a player can work out:** where a price is shown, that the partner is at War with an empire close to winning. Every empire's VP is public, so when only one unmet empire is close to winning, the player knows its row in the score table. Nothing says its people, land, army or cities.

**Why that is acceptable:** the offer card already gave this reason beside the price. The price is a cost the player is about to accept, so it must be right (pillar 5). The AI may know what a screen shows (principle 2 of the AI empires charter), and learns nothing more: where no price is shown, it is not told either.

**Known limit:** the games the AI's search samples do not contain the partner's War, so inside them the Alliance still costs its ordinary upkeep. That undervalues a free Alliance slightly. Inventing a War with one of the unmet empires would change fronts and who must defend whom, which is worse. The AI's answer to an offer uses the real price, and search keeps that answer (`search_takes_an_alliance_that_an_unmet_leader_makes_free`).

**Unchanged:** an online guest is still sent the wars of every empire close to winning, by seat, because the coalition strip needs them ([31-guests-are-not-sent-unmet-facts.md](31-guests-are-not-sent-unmet-facts.md)).

Issue: #4775.
