# Assign the garrisons before the guards

In [#3890](https://github.com/samcorcos/legatum/issues/3890), Hard sent soldiers to a campaign assembly point or a Settler, then recalled them to the same city on alternating turns. The late defence pass ran after movement checks. It could send two units to one tile, and it stopped counting them once they reached the city ring.

The first attempt cancelled outward moves to keep guards in place. In the Sparta Next Door training checkpoint, wins fell from 16 of 16 to 2 of 16. Allowing outward moves during war alone still gave 2 wins. Preserving the campaign assignment even when a unit holds at its assembly point, protecting paired escorts and sharing guard assignments between cities brought the result to 12 of 16. These changes were measured together, so the result cannot identify one cause.

The next review found that an older city could claim a reinforcement for its ring before a newer city could fill its empty centre. Hard now considers all threatened centres first. The regression tests in `crates/ai/src/hard_defense.rs` swap city IDs because the planner sorts cities by ID. Reversing the input vector alone exercised the same order twice.

The revised garrison order passed the paired human gate. Defense held at 95 of 96 and Sparta Next Door still won 12 of 16 against 16 on baseline `293b465f8`. In training runs 7, 11, 14 and 15, the first different orders came from Byzantium on turn 101. Its Scout and nearby soldiers held instead of moving. Mongol production changed on turn 102. Sparta first changed production on turn 106 in run 11 and declined peace on turn 108 in the other three. The sequence shows that the boards had already diverged before Sparta changed its plan. It does not isolate the effect of one order.

[PR #3899](https://github.com/samcorcos/legatum/pull/3899) records the paired results and the Hard replay change.
