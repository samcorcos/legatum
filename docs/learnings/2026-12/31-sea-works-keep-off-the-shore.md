## 2026-12-31: A fishing place has to be placed by its nearest part, not by how many parts are too near

- **Cause.** Fishing boats and fish farms turned away from rivers only. Since the shore runs on over the hexes (#4750), 15 of the 102
  fishing places in the recorded human games had a net or a boat within 2.5 units of the shore or on it, and 2 of those reached the land.
- **Counting the parts that are too near is not enough.** The turn with the fewest can still have one of them on the sand. A turn that
  keeps every part 2.5 units off now comes first, and 4.2 units is preferred among those.
- **Turning is not always enough either.** In a narrow strait on a random coast no turn was clear, so a fishing place may also move
  over towards open water, or a little to the side. None in the recorded games needs to. A move has its own danger: 8 units over
  brought a fish farm to 7 units from the middle of its hex, where a ship stands. The limit there is 10, and it holds for the place
  a work really stands, not only for the model as built.
- **Sand is not a fixed width.** Hedges kept 4 units from the water, but `beached` in `water.wgsl` paints sand much wider in places.
  The beach on a field ends by 4.7 units. Hedges in `board.rs` keep another 1.5 units clear.
