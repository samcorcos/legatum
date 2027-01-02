# Province governors build border Walls and free Production boosters (2027-01-02)

**Decision:** Sam in chat on 2027-01-02: "when provinces decide what to build, they should build intelligently, not exclusively economic things, but like walls would be a smart thing to build sometimes, especially if they're on a border town and they're bordering an enemy. They should have some amount of intelligence on whether to prioritize walls. Also, sometimes when I'm playing, it's because walls can take so long, sometimes getting like a mine of some kind, like a quarry, can basically be free because it increases the speed. Like this one down here that I'm looking at for one of my cities, because it only had one production, getting a mine first basically the time that it took to make the mine was basically just a free amount of acceleration for the walls. So use some judgment there, but there should be some amount of intelligence on provinces on whether they should build walls or not."

- **Base Walls only.** Governors may build unfinished base `Walls` (`!city.walls_complete()`, using each people's own name: Walls, Alpine Redoubt, Castrum). Reinforcing finished Walls, `UpgradeWalls`, units, wonders, and buildings that require strategic resources remain the player's to order.
- **One simple border test, from stored memory only.** A province city considers Walls when another living empire's remembered land (`tile_memory`) — not a teammate and not an ally — lies within 4 tiles (`governor::WALLS_BORDER_RANGE`). Reading only `tile_memory` and public diplomacy prevents fog-of-war leaks and keeps previews and turn resolution identical.
- **Priority order.**
  - At War with that neighbour: unfinished Walls come first, ahead of repairs and economic builds under every focus.
  - At Peace with that neighbour: Walls score with an unfocused constant (`PEACE_WALLS_WORTH = 11`), which puts 100-Production Walls after Library, Market, Workshop and Granary, and before University, Bank, Mill and plain-land Farms once the city makes at least 8 Production. Below 8 Production, Production improvements that genuinely add Production score higher naturally.
  - A build already under way finishes first; the player can still switch to Walls at any time.
- **Free-acceleration lookahead.** Tile improvements and buildings are scored by the city's real yield gain (accounting for the 3-Production minimum floor) and real governed build rate (accounting for the +10% governor boost, handicaps, and Byzantium's share sent to Constantinople). Whenever building a Production booster first plus the chosen target finishes in the same or fewer turns than building the target directly (`turns_seq <= turns_direct`, strict equality, no slack), the governor builds the booster first.
  - **Exceptions:** skipped for Egypt under the Nile (where buildings and improvements use different build rates; Egyptian governors still build border Walls) and skipped for Walls while the city is under attack (`walls_work_blocked`), because unfinished Walls absorb hits each turn.
- **Edge cases settled:**
  - **Mongols:** already refused by `never_walls`.
  - **Constantinople:** the Walls of Constantinople already refuse ordinary Walls.
  - **Switzerland (120 Production) and Rome:** no special rule; the panel reason line uses their own fort names (`Alpine Redoubt`, `Castrum`).
  - **Barbarians:** left out of the border test for now (only living rival empires trigger governor Walls).
- **Visibility (Principle 8).** When a governor chooses Walls, the city panel states why (for example, `Walls: Rome’s land is within 4 tiles.`). `governor_next` counts the active building or tile improvement as finished so that while building a Quarry, the preview names `Walls` rather than a second booster.

**Amends:** [29-provinces-after-five-cities.md](../2026-12/29-provinces-after-five-cities.md) (revising the rule that governors never build Walls; "Defend" remains rejected as a province focus).

Issue: #5371.
