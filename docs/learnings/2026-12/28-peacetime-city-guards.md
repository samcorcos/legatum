# Assign the garrisons before the guards

In [#3890](https://github.com/samcorcos/legatum/issues/3890), Hard sent soldiers to a campaign assembly point or a Settler, then recalled them to the same city on alternating turns. The late defence pass ran after movement checks. It could send two units to one tile, and it stopped counting them once they reached the city ring.

The first attempt cancelled outward moves to keep guards in place. In the Sparta Next Door training checkpoint, wins fell from 16 of 16 to 2 of 16. Allowing outward moves during war alone still gave 2 wins. Preserving the campaign assignment even when a unit holds at its assembly point, protecting paired escorts and sharing guard assignments between cities brought the result to 12 of 16. These changes were measured together, so the result cannot identify one cause.

The next review found that an older city could claim a reinforcement for its ring before a newer city could fill its empty centre. Hard now considers all threatened centres first. The regression tests in `crates/ai/src/hard_defense.rs` swap city IDs because the planner sorts cities by ID. Reversing the input vector alone exercised the same order twice.

That ordering alone still let the first empty city take a Horseman already bound for a second one. The planner now reserves field orders that can fill an empty threatened centre this turn before selecting replacements. Optional guard duty also leaves marches to other friendly cities intact, even when the unit needs another turn to arrive. The two-Horseman test swaps both city and unit IDs. This prevents staging from undoing those assignments. It does not guarantee unique destinations for every order in the game. [Claude’s review](https://github.com/samcorcos/legatum/pull/3899#issuecomment-8172447962) found shared destinations in 115 of 1,400 plans on `36073d699` and 18 in a prototype that reserved arrivals.

## What the provinces smoke test measures

The review prototype gave 324 manual catch-up orders with provinces on and 319 with them off. Reproducing the two games showed 2,399 versus 2,240 non-capital city-turns. Athens and Byzantium alone issued 60 more orders between them, while the other four empires issued 55 fewer. The test compares the totals across two different games. It cannot attribute five extra orders to the province scheduler alone. With confirmed arrivals reserved before garrison selection and other city marches protected from optional guard duty, the unchanged test counted 256 versus 296.

## Why Sparta missed its objective

In the same review, Sparta Next Door fell from 398 wins in 400 paired runs on `293b465f8` to 277 on `36073d699`. Changing only Sparta gave 399 wins. Changing every faction except Byzantium and the Mongols also gave 399. Changing only Byzantium gave 9 and only the Mongols gave 313. Their changed play often kept Sparta from declaring on Athens in time. The loss measures how Sparta did against different rivals. It cannot establish whether those rivals got stronger overall.

[PR #3899](https://github.com/samcorcos/legatum/pull/3899) records the paired results and the Hard replay change.
