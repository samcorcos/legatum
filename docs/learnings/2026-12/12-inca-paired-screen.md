## 2026-12-12: Hard Inca AI — keep the current settings after six paired comparisons

- None of the six changes in [#1720](https://github.com/samcorcos/legatum/issues/1720) cleared the screening thresholds of roughly +1.5 percentage points and McNemar p ≤ 0.1. Keep Walls first. Both removing the garrison preference and training a defender before Walls reduced wins, despite the Inca being unable to buy a defender with Gold.

- Each run used the same 2,080 paired six-player Hard games with the Inca included, starting at seed 2210001. Baseline `182fa3f7` won 285 games (13.7%). Changes below are in percentage points. Each link opens the paired results for that candidate.

| Candidate | Change | Wins | Change in win rate | McNemar p |
| --- | --- | ---: | ---: | ---: |
| [C1 3ea93e2](https://github.com/samcorcos/legatum/actions/runs/49004001599/job/150741819650) | `recover_hp` 45 and `strike_eagerness` −40 | 271 | −0.7 | 0.456 |
| [C2 d98ef5b](https://github.com/samcorcos/legatum/actions/runs/49004008142/job/150749727883) | C1 plus `rush_prior_turn` 80 and `treatise_max_turns` 35 | 272 | −0.6 | 0.496 |
| [C3 ffdb979](https://github.com/samcorcos/legatum/actions/runs/49005306027/job/150752500029) | `door_defense` 50 and `threat_aim_slack` 0 | 277 | −0.4 | 0.694 |
| [C4 a68b293](https://github.com/samcorcos/legatum/actions/runs/49009319180/job/150759885040) | `walls_garrison` 0 | 224 | −2.9 | 0.002 |
| [C5 291301a](https://github.com/samcorcos/legatum/actions/runs/49009326682/job/150757644920) | Train a ranged defender before Walls for an anticipated attack | 208 | −3.7 | <0.001 |
| [C6 15624ca](https://github.com/samcorcos/legatum/actions/runs/49009990878/job/150765334897) | Preserve 100 net Food after routine troop upkeep while holding Imperial Granaries with no threatened city | 292 | +0.3 | 0.118 |

- C6 changed the Inca outcome in only 15 pairs (11 gains and 4 losses). Its small gain does not justify a held-out run under the agreed screen. These comparisons predate the aircraft changes. Avoid repeating the same settings without a new hypothesis or a material change to the baseline.
