## 2026-12-27: Missions in the app: order of orders, and what a view leaves out

- A mission order must come before its city's production order. The engine applies a player's orders in turn, and beginning a mission puts its own build first, so a build picked by hand has the last word only if its order comes after. `app/src/missions/plan.ts::give` keeps mission orders first.
- `view.eras` lists only the Ages that have begun, and is empty before the Classical Age. A test or screen that needs "has this Age begun" reads the highest `era` in it, never its length (`model.ts::worldAge`).
- Since #3981, the full view carries each eligible city’s wonder sites on the mission. `model.ts::cityAfterMission` shows them from the click. When a mission moves, keep the old city’s release ahead of the new city’s production order, even after later queue edits.
- `jumpTo` only moves the map. A button that must open a city's panel also needs `select({ kind: 'city', id })`; a test on the button caught it, a look at the code did not.
- A lone last node under a pair reads as "after" its partner unless its line visibly passes the partner. Both lines leave the Age's name, and the long one runs down the empty column.
