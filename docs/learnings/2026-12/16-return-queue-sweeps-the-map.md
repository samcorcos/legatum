# The Return queue jumped around because it was in id order

2026-12-16, maintainer playtest report (two Bombers in one city, with a land unit on the far side handled between them).

The queue had three causes of jumping, and each looked like a different bug:

1. **Id order.** `turnFlow.ts::nextDecision` and `orders.ts::nextUnitNeedingOrders` stepped by unit id. Ids are creation order, so ids next to each other can be on opposite sides of the map.
2. **Kind classes.** `nextDecision` ranked `air` (0.5) after `unit` (0), so the queue finished every land unit before any aircraft. The move-on after an order merged both kinds, but still in id order.
3. **The dock compared kinds.** The dock's call to action jumps back to `decisions[0]` when the next decision is in a different priority from the top one (`wrapPriority`). It compared `kind`, so after a Bomber, a next Bomber (`air`) counted as a different priority from a top `unit` and sent the player to the lowest-id land unit. `SeatBar.tsx` and `turnLead.ts` now compare priority classes (`sameTier`), and units and aircraft are one class.

Going to the nearest item needs a way to stop bouncing. Picking the nearest to the current item with no memory bounces between two neighbours when the player presses Return without giving an order (A to B, then back to A). `sweep.ts` keeps both rules: if the current item is answered (gone from the list), it picks the nearest waiting item; if it still waits, it takes the next stop on a fixed tour of the class. The tour starts at the west-most item and always goes to the nearest unvisited one, and it depends only on the set of items, so stepping past items visits each once and wraps. This needs no new store state.

The Bomber "still asks after a strike" report was not `aircraftNeedingOrders`: an order already answered the plane (`airState` returns `ordered`, covered by tests). The gap was the move-on: a land unit's order goes through `commands.ts::issue`, which calls `nextUnit` after 120 ms, but the aircraft card, the map picker and the strike in the Declare War dialog only edited the orders. The selection stayed on the struck Bomber, so the player had to press Return to move on. `store.airAnswered` now does the same move-on (only when the aircraft itself is selected, not from the city panel), after Skip this turn, Wait for target and Heal too.
