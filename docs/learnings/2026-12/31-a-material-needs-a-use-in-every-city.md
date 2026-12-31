# 2026-12-31: A one-time cost needs a use in most cities, or the material piles up (#4641)

When resources started to cost once, a Munitions Works cost 50 Niter and 50 Coal, and nothing else cost Coal. In two six-player games between Hard AIs, one had 1,346 Coal unused at turn 200 while most cities still waited for Munitions. An empire builds one or two Munitions Works, so Coal had almost no use, and Niter held up the only building that took it.

Trading could not fix it. Everyone sold Coal and everyone wanted Niter, and the AI empires held 30 to 400 Gold when 50 Niter cost 400 to 600.

Moving the Coal to the Factory, which most cities build, raised the Munitions used by turn 200 from 140 to 390 in one game and from 200 to 260 in the other. In 1,600 hosted games an empire then held 168 Coal at turn 200, against 627 under the old rules ([decision](../../design/decisions/2026-12/31-resources-cost-once.md)).

The AI also priced a works too low to ever buy for it. `supply_value` splits a building's worth between its materials, so check that each share is above the market price of that material (`WORKS_WORTH`).
