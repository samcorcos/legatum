# The web lost its campaigns' orders on a reload while Ready

2026-12-22, issue 2479.

**What happened.** The web tells a campaign's orders from the player's with a set of order objects kept in memory
(`planned` in `app/src/campaigns.ts`). In an online game the host hands the sent list back after a page reload, and
also after a dropped connection on the same page. Those are new objects, so every campaign order read as the
player's own and its unit left the campaign at the next Ready.

**Fix.** `restoreCampaignOrders` takes the members' orders out of the list and plans the campaigns again. Only when
that gives the same orders are they marked as the campaigns'. The store runs it when it joins or reconnects, and
Ready waits for it. A member's order the player gave before Ready doesn't match, so that unit still leaves.

**`busy` alone is not a guard.** The host can send the same turn's view again during the wait (a teammate's
diplomacy), and every view clears `busy`. The wait has a marker of its own, `campaignRestore` in `app/src/store.ts`.

**Known limits.** As in the iPhone fix (#2537): when the campaign look-ahead stops at its time cap it can plan
differently the second time. The check is also all or nothing: after Ready is taken back, changing one member's order
or adding a unit makes it fail for every member. In both cases the orders stay as the player's, and the units leave as
before. Neither was reproduced.
