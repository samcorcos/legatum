# Phone HUD round 2: things that were not obvious (2026-12-11)

- `touch.css` gives every `[data-tip-static='true']` a 44px minimum height on a coarse pointer. A one-line status
  tip (the city's "Alpine Redoubt: fires at units within 2 tiles") then sits on top of an empty 20px band, which
  reads as a layout gap. Centre the words in the target (`display: inline-flex; align-items: center`) instead of
  dropping the target size.
- A city banner faded to 42% when a unit's footprint overlapped it (`bannerUnitOverlapAlpha`). With a mouse, hover
  lifts that; on a phone nothing does, and at phone zoom the capital's banner overlaps its own starting units on
  turn 1. The fade now needs a selected unit on a coarse pointer.
- The phone city sheet's `revealPhoneChoice` keeps re-scrolling for 800 ms after open unless a lesson is on screen.
  Anything else that scrolls the sheet (the Next: Build ring) must count as a lesson there (`.advisor-ring`), or the
  two fight and the last timer wins.
- `TurnReport` already had an unused `embedded` mode (compact head, folded filters): the phone's This Turn sheet now
  uses it rather than a second card.
- The late-game save `p892-race-panel-t203` has a city whose queue holds a `Castle`, a building that no longer
  exists; its waiting line reads "undefined is waiting". Save artefact, not a live bug.
