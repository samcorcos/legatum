## 2026-12-23: A browser test that gives a unit an order must take the unit back before its next step

- **Cause.** About 120 ms after an order, the game selects the next unit (`app/src/commands.ts::issue`). The Rust map
  test "drags a route" cleared that order and Shift+right-clicked straight away, so on a slow machine the unit was
  already deselected and nothing was ordered (1 run in 8, #2699).
- **Changed.** The test waits for the selection to move on, then selects the unit again. The timer checks that the
  selection and the orders are unchanged, so it cannot fire late over the new selection.
