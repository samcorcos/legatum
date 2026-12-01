# Greyed-out controls: the key and the button must agree (2026-12-01)

A player could not upgrade a unit standing outside their borders and could not tell why. The unit panel did say "Move into your territory", but the U key went through `commands.ts::upgradeSelected`, which only checked `upgrade_cost !== null` and silently did nothing, and the wording named a fix without the rule.

- A key shortcut for an action must run the same check as its button (`upgradeCheck`, `foundCityUnitBlocker`, the Siege offer's blocker) and, when blocked, set the store's `error` with that reason. Silence reads as a broken key.
- State the rule, not only the fix: "Units upgrade only in your territory" (the same noun as the checklist beside it).
- `title` on a disabled `<button>` is not a reason: touch has no hover, and some browsers show no tooltip on disabled controls. Use the button's own label ("In the queue", "Queue full"), an `act-reason` line, or a `Tip` wrapper (it takes hover and tap on a disabled child).
- Wonders: completion is permanent, both for the world (`great_work_completed` on the winner) and for the builder's one per empire (kept even after capture or a raze). So the city list hides those wonders instead of greying them, and core `research::tech_unlocks` sets `locked_note` for them (`economy::great_work_closed`, the same words as the city check) so tech cards stop leading with a wonder the player can never build.
