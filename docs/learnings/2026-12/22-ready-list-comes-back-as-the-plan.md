# The list sent at Ready comes back as the plan after a relaunch

2026-12-22, issue 2479.

**What happened.** In an online game, Ready sends the player's plan plus what the game adds: automated builds,
exploring steps and each campaign's orders for its members. The host keeps that list. A phone that relaunches in the
same turn gets it back and used it as the player's plan. A campaign member with an order in the plan counts as
ordered by hand, so at the next Ready every member left its campaign.

**Why it is not obvious.** Nothing in an order says who wrote it. The web tells them apart with an in-memory set
(`planned` in `app/src/campaigns.ts`), which a page reload also loses. `restoreCampaignOrders` puts them back there
(`22-web-reload-while-ready-left-campaigns.md`).

**Fix (native).** `ClientSession::drop_campaign_orders` takes the members' orders and the leave orders Ready adds
out of the held list, then runs Ready's own generation on what is left. Only when that gives the held list again
are they dropped; otherwise the list is the plan as it was. The check matters: a list sent before Ready can hold a
member's order the player gave, and that one must stay.

**Known limit.** The check can also fail when the campaign look-ahead stops at its 2,000 ms cap
(`campaign_search_config`) and plans differently the second time. The list then stays as the plan, and the members
leave as before. Not reproduced; the test keeps its members too far from the city for the search to run.

**Also.** A queue of questions for the host needs a rate of its own. The relay closes a guest after 300 messages at
once (5 a second after), and one screen can ask for hundreds of forecasts. The queue now holds only what the last
snapshot asked for, so a closed page stops asking.
