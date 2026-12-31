## Trace both orders in a repeated move (#4471)

A tile inside sight range can still leave the target hidden behind hills. Check the engine's line of sight from the destination. Otherwise the observation stays stale and the same planner can keep sending a unit back and forth.

At Marathon, retreat sent a Settler out of a city that could withstand every attack. With no safe settlement site, the next turn's planner sent it home. We tried counting every fully protected city as safe for Settlers. The combined build failed the recorded-game gate after the baseline changed. [Isolated traces](https://github.com/samcorcos/legatum/issues/4471#issuecomment-8242746902) reproduced all 70 training counter flips with the shelter change alone. We dropped that change. A future fix should also check when an escort can actually follow (#4482).
