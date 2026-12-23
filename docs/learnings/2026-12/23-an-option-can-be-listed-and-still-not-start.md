# A listed build may still be unable to start (2026-12-23)

A city's `ProductionOption` list holds every item the city may **choose or queue**, not only what it can start. An item
short of its strategic resource stays in `options` with real `turns` and a `resource_blocker`; only `unavailable` items
are left out. "Where to build" read `turns` alone, so with no Oil it named a best city and offered Build here under a
card that said "Needs Oil".

Any code that recommends or starts a build from `options` must check `resource_blocker` too. The core leaves it empty
for the item a city is already making, which holds its supply. The shortage belongs to the whole empire, so usually
every other city has it at once. The blocker may instead name an idle lower building in that city, which can lack a
different resource from the option's `supply_need`.
