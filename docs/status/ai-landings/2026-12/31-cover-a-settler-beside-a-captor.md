## Hard covers a Settler beside a unit that can take it (#4643)

This applies to any foreign military unit next to a Settler, Scouts included, that is at war with us or that could be. Barbarian Scouts are left out because they only wander.

- If no escort reaches the Settler this turn, the two meet on a tile both can reach.
- If the unit is at war with us and an escort reaches the Settler, the Settler holds and the escort steps onto its tile.
- If an escort reaches the Settler but not its next stop, the Settler waits for it.

With no soldier close enough, nothing changes. Units two or more hexes away change nothing either.

**Recorded game.** From Byzantium's T24 position, the Settler and Spearman meet, the Scout dies attacking them and the city is founded on T28. On master the Settler walks on alone. In the recorded game it was captured on T25.

**First version failed.** 11c0321dbb also reacted to units two or more hexes away. The human gate failed: cities at T100 went from 4.6 to 4.3 and hybrid counters from 22.7% to 16.8%. The numbers below are for the second version, 2a510231bc, against master 4ae97b1ea1. It was the second full run of the gate.

**Human gate: PASS.** Cities at T100 went from 4.6 to 4.5 and hybrid counters from 22.7% to 22.3%. Both intervals include zero. Storm counters stayed at 31.2%. Hard held or won 128 of 224 checkpoints and stopped the Proxy in all 16 games with both builds.

**Head-to-head: no significant difference.** In [1,600 paired games](https://github.com/samcorcos/legatum/actions/runs/52931728894), empires with the change won 1,623 and those without won 1,577 (p = 0.13).

**Whole table.** In [1,600 paired games](https://github.com/samcorcos/legatum/actions/runs/52931744027) no civilization's win rate moved significantly. Settler captures did not fall: 5,776 before and 5,786 after. The benefit is shown only in the recorded position, not in games between AIs.
