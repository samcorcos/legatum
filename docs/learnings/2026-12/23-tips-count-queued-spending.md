# Advisor: a tip that names a button uses the button's own check

Date: 2026-12-23
Issue: #2675.

- **Fault:** the Upgrade tip checked the treasury at the start of the turn, and the Siege tip only the engine's reason. Neither counted what this turn's orders already use, so both could point at a button the unit panel blocks ("Needs 60 Gold (40 left after your queued orders)").
- **Fix:** both read `pendingSpend(...).available(...)`, as the unit panel does. Siege's check now lives in one place, `siegeBlocker` in `UnitImprovements.tsx`, for the panel, the tip and the lesson.
- **Removed:** "1 more unit can upgrade too". It counted planned units that were already ordered, blocked or beyond the Gold left. The tip moves to the next unit once one is ordered, so the count added nothing.
- **For a new tip:** if it names a button, call the check that enables the button. Don't write a second one.
