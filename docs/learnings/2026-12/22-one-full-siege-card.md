## 2026-12-22: This Turn shows one full siege card, however many cities are under attack

- **Symptom (#2320):** This Turn drew up to three full siege cards. At 1000x600 they filled the 44vh cap and squeezed the race column; at 1440x900 the second card was already cut off and the third was hidden below the scroll.
- **Fix:** the most urgent city has the card and each other city is a one-line row. Four alarms fit unscrolled at both sizes, and no window-size check is needed.
- **Also:** alarms at the same danger level were ordered by city health, so "Holds for now" could sit above "Falls in 4 turns". They are now ordered by the turns left, then health. The turn button, Next and Return open them in the same order; the End Turn review still follows the map sweep.
- **Test scene:** `siegeFixture({ alarms: 4 })` puts up to four of your cities under attack at once.
