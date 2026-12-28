# Quick deals blamed a missing road on technology (2026-12-28)

Quick deals' Sell tab said "They have not revealed Iron yet." for every empire on turn 71, when the player simply had no road to them. #3378 made trade need a road by filtering `eligibleTeamRecipients` on `commercial_partners`, but Quick deals used an empty result from that helper to mean "not revealed". The Buy tab dropped the same empires without a word. `quickTrade.ts::tradePartners` now answers "revealed?" and "how much spare?" apart from the road, and the road gets its own reason.

When a filter gains a second condition, check every caller that turns "empty" into a sentence.

The same tabs never showed a price online ("Live resource quotes unavailable here."): they only asked the local engine, though the host has answered resource quotes since `deal_quote_trade`. They now ask the host. A new quote needs both paths, `suggest…` (local) and `requestDealGold` (online), and a test of the online one.
