## 2026-12-25: with an open Age card, the full siege card fits only from 1200 px tall

- **Corrects** `25-siege-card-vs-race-column-heights.md`: its 900 px cut-off was measured on a save with every Age card scored.
- **Measured (#2462, 1440 wide, the turn-203 save, 0 to 2 open Age cards, 0 to 2 countdowns, 1 or 3 cities under attack):** with the full siege card, the race column was cut by up to 216 px at 900 px tall and 85 px at 1080 px, and three alerts cut "Turn details" by 15 px at 900 px. At 1200 px nothing was cut in any combination.
- **Fix:** the two-line siege card applies under 1200 px tall. Two countdowns are one line each under 900 px, not 780. With a city alert, up to 820 px tall, a card with a count, or one ready to pay, drops its small print.
- **What is left:** one city alert with one open card is whole from 781 px up. Below that the open card is cut: by 133 px at 1000x600 with one countdown, so trimming lines can't fix it; the card would have to fold. Three alerts with an open card, or two open cards with countdowns, can still scroll under about 1000 px.
- **Method:** set `scored_by`, `victory_hold` and `attacked_last_turn` in the staged view and read `scrollHeight - clientHeight` of `.sidebar-scroll` and `.turn-details` over a grid of heights. The whole grid takes under a minute, so measure every combination before choosing a height.
