# The Turn report stays closed until the player opens it

30 December 2026, #4132. Decided by the agents working on the issue under the standing rule to act on a recommendation that can be undone. The maintainer has not reviewed this specific design.

**Decision.** Ending a turn in play never opens the Turn report. L and Turn report in This Turn open it as before. If a story card is up, a report the player asked for opens when the card closes. Closing a card does not open the report. A Peace offer that would open by itself waits until an open report is closed, so it never covers what the player asked to read.

**Urgent news is named in This Turn.** One line names the most urgent news that has no card of its own, such as "Settler captured" or "Hymnal stopped building Settler". See why opens the report at that line with the reason shown. When there is more, "2 more" opens the report at the next urgent line. Routine news stays in the report's count.

The order, most urgent first:

1. A War of yours is about to end because one side is tired of it, or Peace may be imposed.
2. A Settler was captured.
3. Barbarians will raid a city.
4. A barbarian Scout spotted a city.
5. A unit was disbanded, unless the player ordered it.
6. An order failed.
7. A unit stopped exploring, healing or moving, or did not attack.

**The exception.** When a player rejoins an online game and turns were played while they were away, the report still opens by itself.

**Why.** The report covered the map after most turns, mostly with routine news, and had to be closed before planning. A red count alone does not say what went wrong, so the few items that need the player are named.
