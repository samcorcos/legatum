# Advisor opens Trade once per game for a spare stockpile

2027-01-02, [#5401](https://github.com/samcorcos/legatum/issues/5401).

**Decided by the maintainer:**

Passive advisor tips are easy to miss when a player has not noticed how to sell a large idle stockpile on the world market. The advisor may open the Trade panel directly beside the map (not hidden behind an extra button) with a dismissible explanation of the sale, without issuing any order or taking keyboard focus away from the map and turn button.

**Guards and trigger rules settled in Design Review ([#5401](https://github.com/samcorcos/legatum/issues/5401)):**

- **Replace the one-shot `market` discovery with a per-game `surplus` tip.** One manual sale used to permanently suppress surplus advice across every game in the browser. The new `surplus` tip uses the per-game tip log and cooldowns (`app/src/ui/advisorTips.ts`).
- **Trigger conditions:** Reuse the existing spare-stockpile calculation (excluding materials builds need or wait for, and Recursive AI's Microchips). Show `surplus` when all hold:
  - Selling `min(50, spare)` (capped at `market::MOST_A_TURN = 50`) pays at least 200 Gold at today's world market quote (`tradeQuote`).
  - The material's stock is not falling.
  - There is no standing market rule or queued market order for that material.
  - The player has not sold that material in the last 10 turns (`MarketView.news`).
- **Card wording and importance:** State the spare amount and immediate 50-unit sale quote in one short line (for example, `"You have 133 spare Niter. Selling 50 now pays 243 Gold."`), point the step at Sell, and mention `Sell extra` in the detail line only. Include `surplus` in `IMPORTANT_TIPS`; when "Only important tips" is on, show the card but never auto-open Trade.
- **Guards for opening Trade automatically:** Open Trade directly to that material's Sell form (with `min(50, spare)` pre-filled) only when the `surplus` card is already chosen and visible (so all existing guards for dialogs, films, battle playback, pauses, and Ready apply) and all of these hold:
  - Nothing is selected, and no pending decision is waiting except unit orders.
  - About 700 ms after the turn settles.
  - Pointer is a mouse (not touch) and the window is at least 960 px wide; otherwise show only the card with its ring.
  - "Only important tips" is off.
  - At most once per game (tracked in per-game advisor state); later repeats in the same game show only the card.
- **Focus and dismissal:** Auto-opening Trade must not move keyboard focus, and `Return` must still belong to the turn button while the `surplus` card is showing. Once the `surplus` card disappears (on a sale, dismissal, or turn change), `autoOpened` clears so `Return` resumes closing the open panel first. The advisor card stays visible beside the open Trade panel; closing Trade also dismisses the `surplus` card, and selecting a unit still closes Trade.

**Why:** Opening the screen to show where an action lives — without issuing any order and while keeping it one-click dismissible — follows Principles of Empire Management #9 and Principles of Design #6 and #7.
