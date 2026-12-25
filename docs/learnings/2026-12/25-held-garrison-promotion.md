# A held garrison's promotion was refused by the "no orders until Peace" guard (2026-12-25)

- **Cause:** a unit held in a captured city can't be selected (`store.ts::select` shows "no orders until Peace" instead),
  but its promotion is a free action the core allows, so the turn button still asked for it. The button opens a promotion
  by selecting the unit. On desktop the notice showed over the card. The phone's promotion tray only opens for the
  selected unit, so on a phone that promotion could not be chosen until Peace.
- **Fix:** the promotion prompt selects a held unit for that choice only, and lets go of it after
  (`commands.ts::releaseHeldUnit`).
- **Lesson:** when a guard refuses a selection, check every pending decision that opens by selecting. Found by reading the
  code while checking a reviewer's note on #3197.
