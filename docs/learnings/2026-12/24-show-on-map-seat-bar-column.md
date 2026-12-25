# Show on map counted the seat bar's whole column as a panel

Date: 2026-12-24
Issue: #2535.

- **Fault:** at 1000x600 with a city panel open, Show on map left another city wholly behind the turn report. `hudObstacles` (`MapCanvas.tsx`, `RustMap.tsx`) took `.seatbar`'s own box, a tall column down the right that is mostly open map. No clear spot was left, so the camera centred the city, under the report.
- **Fix:** both lists, and the advisor's map nudge that follows them, take `.seatbar > *`.
- **Watch for:** when no spot fits, the camera falls back without a word. If a camera rule sometimes does not apply, check for obstacle boxes that are mostly empty.
