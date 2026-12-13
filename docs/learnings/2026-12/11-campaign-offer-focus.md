# Campaign offer: a default-focused button turns Return into a yes

**2026-12-11.** The first campaign offer gave its Launch button `autoFocus`. Return is the turn's primary key (next decision, then End turn), and a focused button takes Enter natively before the map's handler sees it, so a player ending turns with Return started campaigns without choosing to. Rule: a card that starts something the player cannot take back in one click (a campaign, a war, a purchase) never focuses its yes button; only a harmless choice (close, keep going) may take focus.

Two more gaps from the same playtest:

- The offer counted only units with a move ordered onto the city *this turn*. Units still marching on an earlier order (`UnitView.goto`, no order this turn) were left out, so seven units at one city brought no offer. Count a unit's destination the way `settlement.ts` does: this turn's move target, or with no order, its `goto`.
- Hard's tactical planner, pinned on the campaign city, can still give a member `SkipUnit` to keep it as a city's garrison. Campaign members are the player's to send: `ScriptedBrain::campaign_plan` now marches any member outside the gathering ring that got no move, attack or pillage.

Testing lesson: the first round's e2e covered one happy path at turn 2. The offer needs a scenario per rule (early game, Return, Not now, Stop offering, marching units, joining, a member in a city, manual order, Call off): `app/e2e/campaigns.spec.ts`.
