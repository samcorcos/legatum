# An incoming offer opens on the deal table, with a counter-offer

2026-12-27, maintainer ([#3450](https://github.com/samcorcos/legatum/issues/3450)).

**Decision.** An offer from another empire opens on the full-screen deal table: Accept, Counter-offer, Decline or Decide later.
The old Accept/Decline card in Diplomacy is gone; a waiting offer or call to arms there is one row with Answer. Sending a
counter-offer ends the original offer. Rules 178.

**Why.** A co-op player wanted to counter an offer from the screen that showed it, and the card no longer matched the rest of
the game. Civ 6 players expect to change the terms of an incoming deal.

**How it was chosen.** Three working versions were compared at 1000x600 and 1440x900 by two model families, independently.
Both picked the same one: read the offer first, then edit the same card in place. An always-editable table saved a click but
made a yes-or-no decision look like a form.

**Limits, on purpose.** No new order: a proposal to an empire whose offer is open replaces it. The AI answers a counter yes or
no and never counters back, so a negotiation cannot go round in circles. AI prices are unchanged. The iPhone app waits under
[Web first](27-web-first-defer-native-iphone.md).
