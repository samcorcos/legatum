## 2026-12-25: countdowns need one line only while an Age card is open or there is a second city alert

- **Symptom (#2462):** with a city under attack and two countdowns, the race column was cut again from 961 px tall, where the full countdowns came back.
- **Measured (1440 wide, turn-203 save, holders met and unmet, 1 or 3 alerts, 0 to 3 open cards):** at 961 px, 2 px with two open cards, 21 px with one and three alerts, up to 99 px with two, three alerts and unmet holders. With every card scored nothing was cut at 961 px or taller.
- **Fix:** the one-line rule goes up to 1080 px, but only with a face-up card (`.agc`) or a second alert (`.siege-row`). With one alert and every card scored, both meters now show from 781 px and still fit. Without the `.siege-row` half, three alerts and unmet holders cut 27 px at 781.
- **Left:** three open cards can still scroll the column (up to 77 px at 900, 30 px at 1081), and so can two with three alerts and one countdown (26 px at 900).
- **1000x600:** focusing the opened card scrolls the column, which took the countdown's headline out of view. `.race-headline` is now `position: sticky` while the cards are folded beside one city alert: one countdown (61 px) and the card (131 px) fit the 200 px column exactly; two cover the card's top 3 px.
- **Gotcha:** with two or three alerts the column is 171 or 147 px, and the pin hid the opened card's fold line and name, so there it is off. Tabbing back also focused the goal chip under the pin; `scroll-margin-top` on the chip fixes it. Test a pinned panel at the shortest column and with Shift+Tab.
