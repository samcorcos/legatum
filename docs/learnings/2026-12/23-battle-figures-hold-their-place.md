# Map figures that make room for each other are laid out together

Date: 2026-12-23
Issue: #2428.

- **What happened:** battle figures on the map step apart so that none covers another. The step came from the figures showing at that moment, so one jumped a line when its neighbour appeared or faded. Found by reading the code.
- **Fix:** `cuesAt` (`cues_at` in Rust) returns every figure of the turn, with alpha 0 for one that isn't showing. `spreadCues` (`Spots::place`) lays them all out, and the draw skips alpha 0.
- **Rule:** when timed marks on the map make room for each other, lay out the whole set and hide some. Never lay out only the visible ones.
