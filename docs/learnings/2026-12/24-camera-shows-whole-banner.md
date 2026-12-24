# Three camera moves, one banner margin

Date: 2026-12-24
Issue: #2535.

- **Fault:** Show on map made room for a city's whole banner, but selecting a city and a legendary moment made room for the tile only, so the name could stand under a card on the right.
- **Fix:** all three take the margin from `bannerRoom` (`MapCanvas.tsx`), and fall back to the tile's margin when no spot fits the banner.
- **Also:** the compass, range labels and hover card still measured the seat bar's own box, a tall column that is mostly open map. They now take `.seatbar > *`, as `hudObstacles` does.
- **Watch for:** a new camera move to a city should use `bannerRoom` too.
