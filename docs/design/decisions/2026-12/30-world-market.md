# A world market for strategic resources and goods

**Date:** 2026-12-30 (maintainer, [#4202](https://github.com/samcorcos/legatum/issues/4202)). Not built yet. It follows stockpiles ([#4200](https://github.com/samcorcos/legatum/issues/4200)).

**Decided by the maintainer:**

- **Every resource and good has a spot price.** "that includes machines that include steel, anything like that."
- **Trades move the price.** "If I sell 500 units of saltpeter into the market, that should have some effect on the price."
- **There is always a poor backup, like the bank in Catan.** Selling what nobody wants pays "a lower rate". Buying what nobody sells is "really expensive".
- **Empires may still trade directly at any rate.** "you can offer someone a rate that is better than the spot price if you really feel like it."
- **The AI must stop buying high and selling low,** "without needing to hard code any sort of decisions."
- **Three models agree on the design first:** Claude Opus 5.6, GPT-6.3 Astra and Gemini 4 Neon. Each assessed it alone, then they compared and revised it over four rounds.

**The agreed design (chosen by the agents):**

1. **Price.** Each commodity stores one whole number `q`: the net units bought from the market. Middle price = base × 2^(q / 60).
2. **Buy and sell.** The middle price never rises above 800% of its normal level. Buy at 160% of the middle price, sell at 40% of it. The buy price never falls below 25% of its normal level. The sell price has no floor.
3. **Recovery.** `q` moves 5% of the way to zero each turn, at least 1.
4. **Clearing.** All orders for a commodity settle at the end of the turn on their net amount. Each side pays or receives its own average price over that move. Goods arrive for the next turn.
5. **Buying with a limit.** An order names an amount and the most Gold to spend. Find the largest total purchase for which the sum of each buyer's affordable quantity, capped at their requested quantity, reaches that total at its resulting average purchase price, including that turn's sales. Use binary search. Allocate proportionally to those capped quantities, rounding down. Distribute remaining units in seeded order among buyers below their caps. Round Gold costs up and receipts down.
6. **Starting base prices** (Gold): Iron 4, Niter 6, Coal 6, Oil 8, Silicon 10, Steel 6, Munitions 14, Machines 16, Microchips 16.
7. **Access.** You need the technology that reveals or makes the commodity. No Peace or road is needed. The Inca have no Gold, so they use direct deals.
8. **Direct deals** cover all nine materials at any price and do not move the market price. They still need Peace and a trade road. The deal screen shows both market prices.
9. **AI.** It never bids above the market's buy price nor asks below its sell price, and its bid for a material is never above its own ask. The AI tracks unconsumed imports of each material. Purchases and barter increase that count. Actual domestic consumption, including manufacturing, reduces it toward zero. The AI sells only free stock exceeding its outstanding unconsumed imports, accounting for existing commitments.
10. **When not to ship it.** Compare measured games with and without the market. Do not ship if empires routinely field advanced armies without deposits, works or trading partners; if market sales pass 15% of Gold income; if deposits captured by conquest drop clearly; or if the gap between peoples passes 1.5×.

**Why, where the first drafts were wrong:**

- With no floor on the buy price, you could buy during a rival's crash, wait, and sell for a profit.
- With a floor on the sell price, a large producer earned about as much Gold as a whole AI empire, forever.
- If each empire is quoted alone in the same turn, colluding empires create thousands of Gold.
- If the AI may resell what it bought once its plan changes, a player can sell to it dear and buy back cheap.

**Still to measure in real games:** the base prices, the 60 units that double a price, the 5% recovery, and whether imports in wartime make blockades pointless.
