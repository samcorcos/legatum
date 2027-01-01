## 2027-01-01: Undo data stays beside the orders, never in them

- “Keep going” after a stopped mission worked out the earlier orders from what was left, and failed twice (#5028). It needs a note of what the stop changed.
- The first note was a field on the stop order, holding every order before it. With two missions stopped in turn, each copy held the other: 9,601 bytes of orders grew to 77,631, and an online host refuses a message over 65,536. Small queues ended in the engine's JSON recursion limit.
- The note now stands beside the orders (`app/src/missions/stops.ts`), one for each stopped mission, and holds only the orders that stop changed. Anything the app alone needs goes in the store and the pending-order save, not in an `Order`.
- With two stops standing, undo them from the newest back, then give the later ones again. Each note then fits the list it was made over, and the orders come back exactly.
- The engine reads the order list from the top: a mission begun before a stop in the list counts as one too many. Undoing another stop can cause that, so `plan.ts::stopsFirst` moves the stop ahead.
- A test that walks through begin, move, stop, edit and undo at random over real turns found both of the last two. Run it with many more seeds once when this code changes.
- Give `isMissionRelease`, `withoutOrderAt` and a city's `standing` queue the turn's own view, never the one `missionsLaid` returns. That one already has the stopped landmark taken out, so This Turn offered a Cancel for the automatic release, and “Keep going” then queued the landmark twice. Use the laid view only for what the player reads.
- To keep a player's queue edit, match each copy of a build one for one (`plan.ts::match`). Looking a build up by its kind confuses two Scouts and loses the player's order.
- Check a saved note field by field and drop a bad one alone (`stops.ts::readStops`). An order with a known type and missing fields loads, then throws when it is used.
- A random walk finds only what its steps can do. Ours had no Cancel from This Turn and no reordering, so it missed both faults. About 700 walks with other seeds then found one more: a stop can move a city's queue past an order that belongs to no city, and the note must record that too.
