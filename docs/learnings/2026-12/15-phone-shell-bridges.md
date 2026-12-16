# The phone shell's first cut: what is new and what is still bridged

**Date:** 2026-12-15 (issue 2016)

- The phone-native shell (`app/src/mobile/`) is chosen in one place, `GameScreen`, and only when `mobileShellOn()` (`mobile/flag.ts`): on in the iPhone app, opt-in on the website with `?mobile=1` (`?mobile=0` turns it off). The existing phone e2e specs keep testing the old layout until each increment replaces it.
- New in the first cut: the floating HUD, the command cluster and the unit tray. Still the old parts, shown through `mobile/legacy.tsx` and restyled in `mobile/legacy.css`: the advisor's card (as one line), the map's own tile card (move and attack confirm), the lens and world map buttons, the menu, This turn, the city sheet, the aircraft sheet and a unit's full card (behind More).
- The old phone CSS positions its sheets and cards from variables (`--phone-dock-h`, `--story-top`, `--lens-bottom`). Re-aiming those on `.game.mobile-game` moved every old part without touching its rules. The shell publishes `--m-surface` (the bottom surface's height) for what floats above the foot.
- `ui/Advisor.tsx::targetElement` finds controls by class name. The shell's controls carry `data-advisor-target` / `data-advisor-actions`, added to those selector lists; a new phone control the advisor names needs the same.
- Three pieces of logic were moved out of desktop components so both layouts share them: `turnReady.ts` (from `SeatBar`), `decisionLabel.ts` (from `EndTurnConfirmation`) and `ui/unitCardModel.ts::useUnitCard` (from `UnitPanel`).
- Not verified at the time of writing: a full game on the shell. Only turn 1 screenshots at 390×664 were looked at (map, unit selected).
