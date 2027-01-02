# More Iron deposits and extraction replenishment (2027-01-02)

Issue #5398.

**Decided by the maintainer (2027-01-02):**

- In playtest `web-1798862845425-3c64546c98c1a800-2684cfc6876f6800` (rules 264, 48×32, 6 seats), 14 deposits ran dry between turns 70 and 169: 9 Iron and 5 Coal (0 Niter, 0 Oil, 0 Silicon). Three of five surviving empires hit 0 active Iron by turn 165 because Iron feeds both Forges (2 Iron + 1 Coal → 3 Steel) and Munitions Works (2 Niter + 1 Iron → 3 Munitions) from Classical onward.
- The maintainer approved two changes:
  1. More Iron deposits on the map.
  2. Extraction technologies that replenish strategic deposits, happening more than once across the game as mining technology improves (deeper shafts, drainage pumps, better smelting, and electrical extraction).

## Rules

- **Iron mapgen density (`crates/core/src/resources/placement.rs`):** Iron uses `IRON_LAND_TILES_PER_DEPOSIT = 36` instead of `LAND_TILES_PER_DEPOSIT = 45` (about 18–19 Iron deposits on a Standard 48×32 map instead of 15, measured over 60 seeds). `CLEAR_RADIUS`, `SPACING`, and each start's one guaranteed Medium Iron deposit stay unchanged so early territory balance and shortages stay intact (Principles of Economy #3–4).
- **Three Industry milestones (`crates/core/src/resources.rs::replenish_resources`):**
  - `Metallurgy`: Iron (+50)
  - `SteamPower`: Iron and Coal (+50 each)
  - `Electricity`: Iron and Coal (+50 each)
  - Oil is excluded: no Oil deposit ran dry in the playtest, and Combustion (which reveals Oil) is a prerequisite of Electricity.
- **How replenishment applies (`resources::replenish_on_tech`, called from `eras::learn`):**
  - Applies once per empire and technology when the technology is learned for the first time in Industry mode (same `rule_experiments.industry` condition as `faster_digging`).
  - Applies to every active or emptied deposit of that resource inside the researching empire's borders (`tile.owner == Some(player)`). Land claimed later gets nothing. A captured deposit can be refilled again by its new owner's research.
  - **Active deposit:** subtracts 50 (`REPLENISH_AMOUNT`) from `tile.dug` without clamping at 0, and clears `tile.low_warned` so the 10-turn warning can fire again. No new tile field is added.
  - **Emptied deposit:** revives `tile.emptied` in place (`tile.resource = Some(r)`, `tile.emptied = None`, `tile.deposit_size = DepositSize::Small` holding 50, `tile.dug = 0`, `tile.low_warned = None`). Because `exhaust` keeps a Mine on Hills and removes it on Forest and Tundra, revived Hills deposits pay again immediately while Forest and Tundra deposits wait for a new Mine.
  - Germany needs no special case: the ground gains 50 and Germany continues to receive double supply per unit dug.
- **Visibility and turn reports:**
  - What is left in a deposit is public on explored land, so a +50 jump on a rival's explored deposit reveals that its owner finished one of these technologies. We accept this rather than hiding public ground counts.
  - Emits one team-private `Event::DepositsReplenished` per resource that changed at least one deposit, and suppresses duplicate `Event::ResourcesRevealed` ("Iron found near…") for deposits revived this turn.
- **Save validation:** `resources::ground_holds` allows negative `tile.dug` down to `-50 * replenish_techs(r).len() * players` for Iron and Coal while continuing to reject negative `dug` for non-replenishable resources (Niter, Oil, Silicon).
- **UI and AI:**
  - On the tile card, when `left > DEPOSIT_HOLDS[size]` (for example 150 on a Medium deposit), show `"150 left"` instead of `"150 of 100 left"`.
  - Tech cards list `"Adds 50 Iron to each Iron deposit in your borders, even empty ones."` (Metallurgy) and `"Adds 50 to each Iron and Coal deposit in your borders, even empty ones."` (Steam Power, Electricity).
  - The AI adds a one-time replenishment valuation (`research::replenish_deposits_value`) to Metallurgy, Steam Power, and Electricity alongside `faster_digging_value`, counting both active and emptied owned deposits.
