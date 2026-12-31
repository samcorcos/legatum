**World market (#4202, 2026-12-30, every level).**

The AI buys and sells materials at the world market (`crates/ai/src/market.rs`). It has one value for a material: the uses it pays for (`supply_value.rs`, now for goods as well as raw resources), in Gold at what Gold is worth to that empire. It buys while a use is worth more than the price and sells while it is worth less. It remembers what it bought and has not used (`CampaignMemory::trades`) and does not sell that. Direct deals stay within the market's two prices.

Direct purchases no longer skip sellers that look like a threat. Only an empire the AI is at War with or plans to attack is refused, and a threat is paid at most 80% of the market price. Before this, 29 defenders hit by decisive air raids had no Oil, 22 had a road to a seller for most of the 40 turns before, 8 asked, and none got any ([measurement on #4278](https://github.com/samcorcos/legatum/issues/4278#issuecomment-8236272267)). Fighters missing from the guard now count as a use of their materials.

No win rates were measured.
