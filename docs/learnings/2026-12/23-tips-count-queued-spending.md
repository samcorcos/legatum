# Advisor: a tip that names a button uses the button's own check

Date: 2026-12-23
Issue: #2675.

- **Fault:** the Upgrade tip checked the treasury at the start of the turn, and the Siege tip only the engine's reason. Neither counted what this turn's orders already use, so both could point at a button the unit panel blocks ("Needs 60 Gold (40 left after your queued orders)").
- **Fix:** both read `pendingSpend(...).available(...)`, as the unit panel does. Siege's check now lives in one place, `siegeBlocker` in `UnitImprovements.tsx`, for the panel, the tip and the lesson.
- **Also:** "1 more unit can upgrade too" counted a unit whose upgrade was already ordered. It no longer does.
- **For a new tip:** if it names a button, call the check that enables the button. Don't write a second one.
