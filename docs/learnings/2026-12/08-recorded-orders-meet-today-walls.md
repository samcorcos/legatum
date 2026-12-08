# Recorded early-conquest orders no longer land on today's engine

2026-12-08, #1177.

A recorded Rome game (six players) in which the human took the Celtic capital on turn 25 with three Spearmen was cut into a public fixture (`tools/sim/fixtures/human-games/rome-1.json`) and replayed from turn 1 on the current engine.

- Pure recorded orders (`hill_suite --mode tape`) and the translated `hybrid` seat take no city in 64 of 64 runs: today's Hard Celts have Walls up on their capital by turn 15, before the Spearmen arrive. The hybrid seat then loses its own capital by turn 60 in about three runs in four, because its recorded orders keep marching units away.
- With `rush_walls` and `rush_prior_turn` off for the AI seats, the recorded attack lands on turn 24 again in some runs, and the scripted rusher (`storm`) takes a city by turn 35 in 94% of runs instead of 2%. So the replay still checks the early defence's timing against recorded orders and a scripted rusher; it is not blind because the rules changed. It cannot show whether Hard would beat the human's adapted play.
- Run-to-run spread between two disjoint 64-salt ranges of one build: `conquest` up to 2.1 points, `counter` 1.0 to 4.7 points, race cities 0.35. The gate margins (5, 10 points, 0.7 cities) are about twice that.
- On the other two recorded Rome games, the recorded orders also never take a city on today's engine, but with the Walls defence off they take the Celtic capital in every run of one of them. The scripted rusher still takes India's city in every run of the other: a live AI gap.
- A position encoded with `encode_state` carries the rules version, and `decode_state` refuses it after any rules bump. Fixtures that should outlive rules bumps read it with `decode_state_unchecked`, as `rehash_scenarios` does.
- Recorded positions from older rules load through `--accept-rules 49`; the cut fixture stores the turn-1 position re-encoded on the current engine, so later replays need no old build. Only `audit_states` on the original engine can produce the per-turn positions, and those engines are not all in the public history.
