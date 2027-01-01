## 2027-01-01: a refused mission order must be left out before missions are laid over the view

- Cause: `missionNode`, `missionSummary` and `missionsLaid` (`app/src/missions/model.ts`) lay every `PursueMission` in the queue over the view. A start the game had refused therefore showed as under way, with progress and a request for its wonder or great deed (#5197).
- What changed: `missionOrders(orders, errors)` leaves out refused mission orders only. Refused builds stay, because they still hold their place in the city (#5193). `missionNode` takes the errors too, and returns the refused order and its reason in `refused`.
- Use it in any screen that calls `missionsLaid` with the player's whole queue. Do not pass its result to `refusalOf` or `heldOrder`: errors name orders by their place in the full list.
- `describeOrder` read the laid view, so This Turn called a mission begun this turn a "move". It now reads `standingView`.
