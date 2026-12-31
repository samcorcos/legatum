# Advisor tours: a saved position is not a fixed piece of advice

2026-12-31, issues 4519 and 4524.

- **An AI change moves who takes Peace, and for how much.** Tours that named one save, turn and empire broke several times. `advisor-treaties.spec.ts` now asks the engine: it walks a short list of positions and takes the first where the plan's offer would be signed. If none is left, its error lists every answer it saw. Add a position to `WARS`; don't pin a turn.
- **"Why?" on the advisor card is not guaranteed.** In a 720 px window, whether the full card fits can depend on a few pixels: one of your cities sits at the edge of the space it needs. The card chooses when the unit is selected and keeps that form. Move the map first, as the loop in `first-run-advisor.spec.ts` does, or don't require the button.
- **A new line on a War's page can push Make a deal out of a 1000x600 window.** The War weariness lines did. The free Peace case missed it because that War had fewer lines. The priced Peace case checks it now.
