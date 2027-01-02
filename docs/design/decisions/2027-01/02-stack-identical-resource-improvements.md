# Stack identical resource improvement cards

**2027-01-02 · the maintainer asked for it ([#5350](https://github.com/samcorcos/legatum/issues/5350))**

Sam noticed a city with two identical Wheat tiles showing two separate `Farm, Wheat` cards even though the first card already offered `Queue all 2`: "There's no reason for there to be two wheat options here since they're exactly the same."

Decisions:

- **Stack identical non-repair resource improvements:** Non-repair resource improvement options in a city that share the same improvement kind, resource, cost, yield gain, strategic supply rate, replacement status, and blocker collapse into one card (matching bare-terrain improvement stacking), showing `· N to improve` and `Queue all N`.
- **Keep meaningful differences separate:** Different resources of the same improvement kind (such as Copper, Iron, and Coal Mines), pillaged repairs, tiles replacing an existing terrain improvement with different net yields, and deposits with different per-turn supply remain separate cards.
- **Tile choice and queueing:** A shared card displays kept progress first, else the nearest free tile, or a free resource tile clicked on the map. Clicking an already-queued tile in the stack still highlights the shared card while keeping Build aimed at a free tile. `Queue all N` appends every free tile covered by that card strictly nearest-first. Queueing one tile keeps the `"Queued #n"` flash and screen-reader confirmation naming the tile that was queued.
