# Campaign Join button on every land unit let the wrong unit join (2026-12-11)

A turn-198 game record showed a campaign meant for three tanks ending up with a Main Battle Tank, one Tank and a Rifleman from a city far from the army; the tanks left outside then came up for orders, which read as "campaign members still cycle".

- Cause: `campaignChoiceFor` offered "Join campaign of X" (the nearest open campaign) on every land military unit's card, between Auto-explore and Fortify. One click put any unit anywhere into the campaign.
- Fix: the card offers Campaign on / Join campaign only for a unit ordered at that city (`headedFor`), the same rule as the pop-up offer. The army card's note now says to send a unit at the city to add it.
- Members never entered the needs-orders queue in the replay: their turn 199-201 orders all came from the planner (no `SetCampaign None` leaver in the tape). When a player reports cycling members, first check the tape's `SetCampaign` orders to see who actually joined.
- Method: the uploaded game record (games.playlegatum.com read API) holds every submitted order list; resolving it with `legatum_core::resolve_turn` from `legatum_wasm::json::parse_state(initial_state)` shows each unit's `campaign` turn by turn. The export save holds no pending orders.
- A member's card used to lead with Move or attack, Fortify (ticked, from the unit's old standing order) and Skip above the army card, so a member looked like it still wanted orders; any of those buttons would also have taken it out of the campaign. The card now shows the army card in place of the order buttons (Leave campaign hands it back; a veteran promotion choice stays).
