# Removing + Queue needs a visible hint, and touch keeps the button

The build cards had two ways to queue: a + Queue button on every card and Shift+click on Build. Dropping the button for mouse players halves the controls per card, but Shift+click alone is undiscoverable, so the build heading carries one quiet "Shift+click to queue" note and the card's own Build label flashes "Queued #n" (or "In the queue", "Queue full" when the click is refused) in the place the button used to confirm.

A touch screen has no Shift key, so + Queue stays there: `useCoarsePointer()` (`matchMedia('(pointer: coarse)')`) decides. Gotchas:

- `useCoarsePointer` reads the media query once on mount. A test that switches the stubbed pointer must remount the panel (a new `key`), not just re-render it.
- Unit tests default to a fine pointer (no stub, or a stub returning `matches: false`), so tests that press + Queue now stub `(pointer: coarse)`, and the desktop path has its own test (`CityPanel.test.tsx`, "with a mouse, Shift+click Build queues").
- The advisor's queue lesson rings the card's Build button on desktop (`Advisor.tsx` `queueBuild` falls back to `button.prod`) and says "Shift+click X."; on touch it still says "Tap + Queue beside X."
