## Trace both orders in a repeated move (#4471)

A tile inside sight range can still leave the target hidden behind hills. Check the engine's line of sight from the destination. Otherwise the observation stays stale and the same planner can keep sending a unit back and forth.

When two planners take turns moving a unit, check whether they agree on danger. At Marathon, retreat sent a Settler out of a city that could withstand every attack. With no safe settlement site, the next turn's planner sent it home. Counting the city's protection in the exposure check preserves the option to leave when the city really is threatened.
