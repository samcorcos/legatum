# The second tap of a double tap lands on the button that came next (2026-12-23, #2730)

A request that toggles (`end_turn` online was Ready, then not Ready) undoes itself on a double tap. Sending the state wanted
fixes only the half where both taps read the same snapshot: the native session answers in a few milliseconds, so the second tap
usually reads the new snapshot and presses the new label (Keep planning, or End turn on the next turn). It takes both: send the
state, and ignore taps on a button that ends the turn for 0.4 seconds after its label changed or a page over it closed
(`TurnButtonRole`, `NativeGame.turnButtonEnds`).
