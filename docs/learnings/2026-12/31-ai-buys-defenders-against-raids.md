# The AI now buys defenders earlier against barbarian raids

**2026-12-31, [#4548](https://github.com/samcorcos/legatum/issues/4548).** Several AI comments still said that barbarians never attack cities. They burn a city whose Walls can't fire. We measured what each old assumption cost before changing it. Most of that was before #4324, when Normal still ran its own, older AI; the levels below are the ids in code.

**What already worked.** On the first turn the AI sees raiders beside a town without Walls, the town starts a defender (`plan_emergency_production` counts barbarians). It often comes too late: three raiders burn a town in about three turns, faster than a small town builds a unit. Gold decides those raids.

**How it was measured.** Two or three raiders beside a town without Walls, played for 14 turns on the real rules: 12 peoples (not the Celts, whom barbarians spare), Normal and Hard, three amounts of Gold, and no garrison, a Spearman or an Archer. That is 432 raids a map, each played with and without the change. "Saved" and "lost" count towns that stand in only one of the two.

| Change | Maps | Saved | Lost | Result |
| --- | --- | --- | --- | --- |
| The AI buys a defender (`buy_ready_defenders`), first version, before #4324 | 22 | 71 | 4 | Revised |
| The same, as shipped, before #4324 | 14 new | 59 | 0 | Kept |
| The same, as shipped, after #4324 (Easy too: 648 raids a map) | 14 new | 102 | 5 | Kept |
| A shot counts the city a raider threatens (`enemy_threat`), any raider | first 8 | 10 | 6 | Narrowed |
| The same, only raiders who can break in | next 14 | 50 | 14 | Tested again |
| The same, only raiders who can break in, on top of the purchases | 42 new | 46 | 60 | Dropped |
| What a city builds counts raids (`item_base_value`) | first 8 | 1 | 0 | Dropped: it changed the orders in 290 of 3,456 raids |

- **The purchases help one people most.** All 102 towns saved in the last run were Swiss, and all 5 lost were Mongol. Before #4324, 57 of the 59 were Swiss and 2 Russian.
- **Every level gains.** Only Hard ran this pass before #4324. Now every level plays the Hard AI: Easy saved 30 and lost 2, Normal saved 32 and lost 0, Hard saved 40 and lost 3.
- **The shot rule looked good until it ran on more maps.** On the 42, Normal saved 13 towns and lost 46 (p < 0.001). Hard saved 33 and lost 14, but we had fixed the test for both levels together beforehand, so we didn't keep it for Hard alone. Every level now plays the Hard AI, so the rule could be tested again on new maps. Raids on one map are alike: use many maps, not many raids, before believing such a result.
- **Which barbarians count** (`analysis.rs::raid_threat`): the city's Walls can't fire, the raiders in sight would take it to 0 HP in three turns, and one of them can walk in. A camp's guard, hurt raiders and raiders with no way to the city don't count. A lone Spearman beside the healthy town in the test adds no threat.

**Two assumptions hold for another reason.** An ordinary camp raids only a city its scout has reported, so its raiders leave a city founded this turn alone. (Rebels, uprisings, barbarians with no camp left and the camps of fallen Byzantine towns need no report.) One shooter does wear down a camp's guard, because a unit damaged this turn doesn't heal: from Archer to Field Cannon, each killed every guard from Spearman to Rifleman in at most ten shots.
