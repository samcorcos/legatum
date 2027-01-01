# What Germany could start instead of House the miners

Keep Normal Germany’s start decisions unchanged. In [one read-only comparison](https://github.com/samcorcos/legatum/actions/runs/53166138923), 337 of 465 German seats started House the miners and only eight completed it, including completions before the city was lost. But few seats near a win had a promising alternative that they left unstarted.

The observer asked the planner to rank the same legal offers again without House the miners. For a pair, we counted a replacement only if the other mission and its city stayed the same. It changed no orders. Each [test agreed in advance](https://github.com/samcorcos/legatum/issues/5185#issuecomment-8285411311) counts a seat at its first start meeting all requirements in that row.

| Requirements | Seats out of 465 | Required share |
|---|---:|---:|
| At least two titled cities lacked a Foundry and were not building one, and an alternative was forecast within 30 turns | 217 (46.7%) | 35% |
| Also, the alternative scored on at least 40% of its starts in the earlier census and Germany did not begin it in the next 20 turns | 66 (14.2%) | 25% |
| Also, Germany survived without winning at 9 or more VP | 4 (0.9%) | 2% |

For 16 of those 66 seats, the game ended within 20 turns. None of those 16 reached the last row. The historical rates describe missions the AI chose. They cannot tell us whether another mission would have succeeded in the proposed city.

The Foundry requirement contributes a 20-turn estimate. Of 703 starts without a stop or move that turn, growth took longer in 350, Foundries took longer in 253, both tied in 95 and production took longer in five. A small change to the Foundry estimate would leave some forecasts unchanged.

Keeping a mission uses a slot too. In 99 seats missing at least two Foundries, a route from the same historical group was the recorded best rival for at least 15 consecutive turns without a stop or move. In 70 it was the same route throughout. That compares the existing stop rule’s choices. It does not show that switching would help.

The [measurement](https://github.com/samcorcos/legatum/issues/5185) used 16 shards of 64 paired games with six random Normal seats, seeds 2701390001–2701391024. Base `057998f065586d16920921d31e8475a2280ae68d` and observer `8ce39caa54b75adb470bbadc31703b3ce04451dc` matched in all 1,024 games except timing and the new trace. Neither arm panicked. Both had 56 German wins and the same VP share.
