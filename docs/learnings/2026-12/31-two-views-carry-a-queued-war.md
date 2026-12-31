# 2026-12-31: two different views carry a queued War, and both used to count as contact (#4553)

`empires.ts::withDeclaredWars` adds the target to `diplomacy.met`. `diplomacy.ts::withQueuedWars` sets the relation to War for
the battle preview, and `unmetTeam` reads a War as contact. Removing only the first left the forecast card and the queued-attack
label naming the empire. The projected relation now carries `queued: true`, which `unmetTeam` skips, while hostility checks
(`atWar`) still see War.

`offerStatus.ts::hiddenEmpire` was a third path with its own check: it opened the Diplomacy panel, Quick deals, the mission
trees and the command bar on the empire.

`knownBounds` filters landmarks itself. Give it the view from `withDeclaredWars`, not one already passed through
`hideUnmetLandmarks`, or the map frame leaves out the landmarks a queued War shows.
