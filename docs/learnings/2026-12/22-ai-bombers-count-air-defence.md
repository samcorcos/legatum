## 2026-12-22: the AI sent Bombers at cities whose Air Defence stops the strike; now one draws the defence for the rest, or none goes (#2508, PR #2511)

- **Cause.** `forecast_air_strike` reports what a landed strike would do and says separately, in `air_defence`, that the strike will not land. `ai/air.rs` read only the damage. Anything that ranks strikes by `expected_damage_to_defender` must check `air_defence` first (#2507 is the same mistake in the player's target lists).
- **Which strike is stopped.** Strikes resolve in aircraft id order, and an Air Defence meets one a turn: the lowest id that is not a Stealth Bomber. The AI plans its aircraft in the same order, so the first strike it plans there is the one stopped (an ally's strike can change that; not modelled).
- **Fix.** A strike the defence stops does no damage. An aircraft it would destroy (`air_defence.loss_chance`) is never sent: that is every level-0 Bomber and Jet Bomber. One that survives (a level-1 Jet Bomber on a city without Hills or Forest, so a new Spartan one too) may go first to draw the defence, worth value x n / (n + 1), with n later healthy Bombers in range.
- **Second bug, same place.** Hard remembers a strike that came back damaged as a Fighter on guard and avoids the area for 12 turns (`AirMemory`). It counted Air Defence damage too. A strike a known Air Defence stops is no longer recorded. Read the defence from the city, not the forecast: on the turn War is declared the view is still at Peace and has no forecast.
- **Pricing the draw without the loss was wrong.** The first version (`8c4d97c3e`) let a doomed Bomber draw the defence as if it were free. It halved the stopped strikes but still threw away 30 aircraft. The design review found it by reading the duel's numbers; count aircraft lost, not only strikes landed.

| 32 six-player Hard games, seeds from 930001 (`air_usage`, not counting Wars declared that turn) | Stopped by an Air Defence | Aircraft lost doing it | Let through behind one | Bomber strikes landed |
|---|---:|---:|---:|---:|
| before | 64 | 55 | 5 | 1,813 |
| first version | 34 | 30 | 33 | 1,824 |
| shipped | 8 | 0 | 9 | 2,023 |

- **Balance and strength** (both on `77aa384fd`, the shipped code). `ai-bench.yml` run 51032753080, 1,024 paired six-player Hard games: no faction's win rate moved significantly (largest: Byzantium 90 to 99 wins of 472, p = 0.175). Every seat got the change, so this shows faction balance held, not that a seat got stronger. Human gate PASS, but every recorded game and checkpoint came out identical, so it says nothing about this change.
