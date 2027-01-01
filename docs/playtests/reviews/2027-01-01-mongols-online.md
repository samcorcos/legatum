# Mongols against Normal, online game of 1 January 2027: 6 VP to 3 when he stopped at T151

**Verdict.** He led every AI empire on cities, population, Production, Science, technologies, army strength and VP from T131, and called the game finished at 6 of 10 VP. His words: "barely an inconvenience". Three things made it easy:

- he kept founding cities while he fought, and the AI empires stopped;
- Egypt stood still for 20 turns because one Horseman stood outside its capital;
- two coalitions went to War with him and never kept two of his cities under pressure at once.

Six seats on a 48×32 map: the Mongols (him), Switzerland (a second human on another team, at Peace with him all game), and Athens, Egypt, Sparta and India on Normal. Rules 246, engine `999beb8c4c`. The replay matches on all 151 turns. The game was played before [#5005](https://github.com/samcorcos/legatum/pull/5005) moved the Keshig to Chivalry, so its opening can't be repeated on today's rules.

## Timeline

- **T17 to T36:** a Horseman two hexes from Memphis keeps Egypt's Settlers at home. Egypt builds a second one, declares War to steal one of his (T36) and loses three Settlers in four turns.
- **T37:** he buys his first Keshig, ready to move on T38. He fires 172 Keshig shots in the game.
- **T75 to T83:** he takes Memphis and Thebes, then gives both back by mistake in an imposed Peace, for 61 Gold.
- **T99 to T100:** he takes Memphis again. Egypt is out.
- **T102:** Athens and India declare War as a coalition; Sparta is already fighting him. India holds Memphis from T108 to T119.
- **T116 to T130:** he turns six Keshigs into Cavalry. One Cavalry retakes Memphis on T119, reaches Bukhara on T123 and kills six Athenian units in six turns.
- **T138 to T148:** he takes and razes Therapne and Ajmer. A second coalition (T143) does no better.

| T100 | Mongols | Athens | India | Sparta |
|---|---:|---:|---:|---:|
| Production | 202 | 133 | 116 | 54 |

From T102 the three rivals lost 45 combat units (two of them to barbarians) and he lost four.

## What he did better

- **Growth during War.** From the same opening position the current Normal AI has 4 cities and 30 population at T150. He had 14 and 124, with the same eight combat units.
- **Production into more Production.** He passed India for good on T39. India fell behind for good in cities on T90, in Power on T100 and in army strength on T110. That came before the big wars.
- **One army for two fronts.** Roads joined seven cities from his first Roadworks. The Mongols can't build Walls, and most of his cities had no garrison. In 27 tests of a direct attack on an empty city, none took one at once.
- **Saving for one purpose.** He banked up to 1,460 Gold to turn Keshigs straight into Cavalry and to buy reinforcements and Steel. Steel cost him more (1,634 Gold) than the upgrades (1,500).

## What the AI got wrong

1. **A Settler with a way out never looked for it.** Every tile around the city counted as dangerous, so no site was scored and no escort was asked for ([#5027](https://github.com/samcorcos/legatum/issues/5027)). A legal route could have founded a city on T20 instead of T53. Against other AI empires this is rare: 4 of 432 seats in fresh games.
2. **A stolen Settler was valued as a city to keep,** and the risk to Egypt's own Settlers was left out.
3. **Sparta's army cost everything and did little.** 18 of its last 20 soldiers never fought, and upkeep took 18 of the 19 Gold its cities earned.
4. **Sieges were planned with units that could not arrive.** Three of the four units in Athens's T103 forecast were seven or eight tiles away. Sparta's main attack was 17 tiles from its target when its time ran out.
5. **Missions were chosen but not carried out.** Of 510 other mission starts tested with the recorded orders, none scored an extra point. The missing part was the moves and builds.

## What would have beaten him

Nothing tested did so reliably. A Normal AI took his seat, with 30 paired games for each plan.

| Plan for the rivals | Mongol wins without, then with |
|---|---:|
| All three declare War on T84 | 22, 20 |
| Attack Bukhara and Memphis at once on T102 | 27, 25 |
| Gather first, then attack both | 27, 28 |

None of these differences is significant. Gathering first took Bukhara in all 30 games, against none without it, but the Mongols often took it back within a few turns. The rivals' problem was holding a city after his riders returned.

## What the Mongols' drawbacks cost him

- **No Walls:** India held Memphis for 11 turn ends, which cost him 1 VP in that time. No other city of his fell.
- **Open land for everyone (Yam Relay Station):** nothing. Spartan units walked in at Peace and did no harm. He had forgotten the rule, and asked to have it removed.

## Tested changes

| Change | Result |
|---|---|
| The Mongol AI keeps settling past six cities, with shared guards | 14.2% to 16.3% wins, could be chance; removed |
| Fewer repeated cheap defenders, two versions | +0.75 and −0.07 percentage points in win rate, both could be chance, and one missed a Horseman at Peace; removed |
| A Settler and guard cross danger for one turn | None of the 33 recorded waits changed; removed |
| The early Keshig, on and off (rules as played) | +0.6 percentage points in the Mongol AI's win rate (18.3% to 18.9%), could be chance |

## Next

1. The blocked Settler: a first trial let the pair cross danger for one turn, and it changed none of the recorded Settler orders, because the rider's reach covered every second step too. It was removed ([why](../../learnings/2027-01/01-pinned-settler.md)). Next, plan several escorted turns at once.
2. One list of units that can really arrive, used for planning a siege, fighting it and holding the city.
3. Give each mission's next missing step a real order and a deadline.
