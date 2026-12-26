## 2026-12-25: at 1000x600 an open Age card fits beside a city alert only as one row

- **Symptom (#2462):** with a city under attack at 1000x600, an open Age card was cut and a payable card's Pay button could sit below the fold.
- **Measured (turn-203 save, 0 to 2 countdowns, 1 or 2 open cards):** a tab with the "Age cards" heading above it was still 46 px too tall under one countdown. One full countdown is taller than two, because two already shrink to a line each. What fits: one row per card, no heading, and no meter or "Holding 10 of 10 VP" line in the countdown.
- **Left:** two open cards, one of them payable, under two countdowns cut the "Scored" line by 8 px.
- **Gotcha:** which card is open is React state, so the fold is too (`matchMedia` plus `useCityAlarms`), and the CSS hangs off `.is-folded` instead of repeating the height. An opened card folds again with the next turn, or it would stay open for the whole siege. Its top line folds it back too (a ready or ordered card stays a compact row, with that line hidden). Pressing either one removes the pressed button, so `EraObjectives.tsx` moves the focus to what replaced it; otherwise it drops to the page.
- **Method:** in the staged view, a card's kind comes from the save, not from `objective_progress`. The save's newest Age drew a capture card, which is never paid, so use the one before it to test the Pay button.
