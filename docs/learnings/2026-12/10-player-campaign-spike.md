# Player campaign spike: leash Hard's planner, don't reuse the strike operation (2026-12-10, #1431)

- Hard's tactical planner pinned on a city (`tactical_orders`) takes it 90% of the time at 2x local strength in the combat lab, but when a first charge fails it can fall back and scatter the army across the map for many turns. For a player-facing campaign, a simple leash (a member never moves farther from the target than both 4 tiles and where it stands) removed every such order and slightly raised captures (91.7%) and cut losses (0.41 units per battle).
- Running the committed strike operation (`operation.rs`) with the player's units as its roster did worse (84%, 1.08 units lost, many trickle deaths). Don't build player automation on it without new evidence.
- The combat lab is deterministic since rules 98: `--repeats` with other seeds gave identical results. Count distinct cells, not runs, when judging a lab result.
- In non-static mode the lab's attacker has 0 Gold and city processing disbands units for upkeep, which looks like combat losses; `--campaign-compare` gives the attacker a deep treasury. Results: `docs/sim-results/ai-quality/campaign-spike-1431/`.
