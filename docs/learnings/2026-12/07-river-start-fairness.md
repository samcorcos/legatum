# River Food can give starting capitals a four-turn growth lead
<!-- 2026-12-07 | Design and map generation | Refs #1013 -->

The existing starting-ring target of 8 base Food and 8 base Production does not make actual capital growth equal. In a controlled Rules 116 audit, river Food advanced population 2 by four turns at the median river-center capital. The within-map difference between the largest and smallest river benefit was at least two turns on 81 of 88 first-cohort maps and 82 of 88 held-out maps. Both exceed the design-review trigger of 20%.

## Method

- Engine commit `3684cc0eaaeafcd2fa5f13629782732df57585e9`, Rules 116, Rust 1.98.1. Generate 88 eight-player 48×32 maps per cohort with `GameSetup::all_ai` and `try_new_game`. Seeds are 71001–71088 and 72001–72088. For zero-based seed index and seat, use `Faction::ALL[(index + seat) % 11]`, including each faction 64 times per cohort.
- For each generated initial state, clone it and set every map tile's `river` mask to zero in the clone. The arms retain the same capital locations, terrain, resources, ownership, faction seats and turn rules. Keep barbarians off in both arms. Give Egypt the Grow project on turn one. Other seats submit no orders and leave Production idle.
- Use `city_yields_for` to read the founding Food, then resolve turns until all capitals first reach population 2. The Food difference is the river arm minus the clone. Growth turns saved is the clone's turn count minus the river arm's. For each map, compare the maximum and minimum turns saved among its eight capitals. This measures the direct early growth effect under fixed orders, not a live match, alternative placement algorithm or estimate of win rate.

## Results

Each cell shows capitals, median extra founding Food, and median turns saved. Coastal starts can also belong to a river category.

| Capitals | First cohort | Held-out cohort |
| --- | ---: | ---: |
| Center on a river | 102, +6 Food, 4 turns | 100, +6 Food, 4 turns |
| River in the first ring only | 121, +2 Food, 2 turns | 135, +2 Food, 2 turns |
| Center and first ring dry | 481, 0 Food, 0 turns | 469, 0 Food, 0 turns |
| Coastal | 24, 0 Food, 0 turns | 16, 0 Food, 0 turns |
| Egypt | 64, 0 Food, 0 turns | 64, 0 Food, 0 turns |

The all-seat median time to population 2 stayed at nine turns in both arms. Egypt grew earlier in 11 of 64 first-cohort starts and 14 of 64 held-out starts, by at most two turns. Egypt's all-start median includes dry sites and should not be read as the effect on its river capitals. Example four-turn-spread seeds include 71087 and 72087. All 1,408 capital pairs grew within the 40-turn observation window.

## Decision to evaluate

Measure a limited starting-site adjustment that accounts for effective Food while preserving existing terrain targets, spacing, start quality and faction handling. Compare against the shipped generator on fresh seeds, including map retry rate and coastal starts. The audit clears the threshold to evaluate this option. It establishes no reason to reduce river yields across the map.
