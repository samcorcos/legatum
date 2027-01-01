## 2027-01-01 A Scout can split a Settler from its escort

Normal sometimes orders a Settler and a Spearman to move together, then calls the Spearman back to defend a city against a peaceful Scout. In [one Aztec replay](https://github.com/samcorcos/legatum/issues/5106#issuecomment-8280992219), preserving the escort order let the pair leave on turn 20 and found on turn 23. The capital kept all 200 HP.

The [controlled comparison](https://github.com/samcorcos/legatum/issues/5106#issuecomment-8281387179) explains why we kept the recall. A Scout declared war and moved to the pair’s next tile. With the recall, the Settler stayed in the capital. With both moves ordered, combat stopped the Spearman at home with 84 HP. The Settler advanced alone. On the next turn the Scout took it.

Test the positions after combat and the next turn’s orders. Two moves to the same tile can leave the units apart. Even after a safe departure, a faster Scout can contest the next step while the empty city calls the escort back.

The [turn 50 counts](../../status/ai-landings/2027-01/01-scout-escort.md) also show why we stopped. A recall exposed 24.0% of seats to an unescorted move, but only 6.6% of all seats had a subsequent capture or a wait of at least five turns under repeated Scout-only recalls. Some of those losses may have happened anyway.
