## 2027-01-01: a refused mission order carries its refusal, so no screen can lay it over the view

- Cause: `missionsLaid`, `missionNode` and `underWay` (`app/src/missions/model.ts`) laid every `PursueMission` in the queue over the view. Some forty callers pass only a view and the orders, not the errors. A start the game had refused therefore looked begun on every screen, and the list, the city panel and others could ask for its wonder or great deed (#5197, #5240).
- What changed: the store marks a refused mission order with its reason whenever orders or errors are set (`store.ts::withRefusedMissions`, `orders.ts::markRefusedMissions`). The mission model leaves marked orders out. `missionNode` returns the refused order and its reason in `refused`.
- The mark is under a symbol, so saves, the server and the engine never see it. The list of orders is a new one when a mission order's refusal changes, so work remembered by that list is done again.
- Edits get the list without marks (`editOrders`). A stop can make room for a mission refused before it, so an edit must count that mission.
- Refused builds are not marked. They still hold their place in the city (#5193).
- Found by the same tests: a Spartan veteran's card crashed on the turn the great deed's mission began, because `RetireAction` read the turn's own view and not the laid one. `describeOrder` read the laid view and called a mission begun this turn a "move". Read `standingView` for what the turn began with, and `missionsLaid` for what the orders make of it.
