# A world market for strategic resources and goods

**Date:** 2026-12-30 (maintainer, [#4202](https://github.com/samcorcos/legatum/issues/4202)). It follows stockpiles ([#4200](https://github.com/samcorcos/legatum/issues/4200)). Built: points 1 to 9 below and the screens ("How it was built" at the end). Nothing in point 10 has been measured yet.

**Decided by the maintainer:**

- **Every resource and good has a spot price.** "that includes machines that include steel, anything like that."
- **Trades move the price.** "If I sell 500 units of saltpeter into the market, that should have some effect on the price."
- **There is always a poor backup, like the bank in Catan.** Selling what nobody wants pays "a lower rate". Buying what nobody sells is "really expensive".
- **Empires may still trade directly at any rate.** "you can offer someone a rate that is better than the spot price if you really feel like it."
- **The AI must stop buying high and selling low,** "without needing to hard code any sort of decisions."
- **Prices move only when someone trades,** as real markets do. "why drift back over time and not just with trades?"
- **No highest or lowest price.** "why not just let it be market rate?"
- **Rich empires may buy their way out of trouble, at a rising cost.** "its ok if rich empires trade their way out of a tight spot, but the cost just needs to increase as they buy stuff. it can be a great equalizer in that way." His example: Switzerland leads but has no Machines and pays 10 times the normal price, so Athens sells Machines "at closer to 10n" and catches up.
- **Selling must not become a chore.** He suggested a standing rule in the trade menu: "sell anything automatically above n in the stockpile".
- **The Inca trade only through direct deals.** Don't propose a buff for them yet: "let's play it out and we can cross that bridge when we get to it."
- **Buy at 120%, sell at 80%:** "that seems fine to me."
- **Nearly free Iron is acceptable.** "Let's play it out and we can balance later. honestly iron is pretty darn cheap in real life."
- **A partly filled order must be impossible to misread.** "the UI will just need to [be] super crisp on this or it will be confusing. i can see someone get confused if they said they ordered 100 units for X price to complete an objective only to discover that they only received 80 and they lost a turn."
- **Three models agree on the design first:** Claude Opus 5.6, GPT-6.3 Astra and Gemini 4 Neon. Each assessed it alone, then they compared and revised it over several rounds.

**The design (revised after the maintainer's answers; the agents' choices where he did not rule):**

1. **Price.** Each commodity stores one whole number `q`: the net units bought from the market so far. Middle price = base × 2^(q / 60). It changes only when someone trades. There is no drift, no highest price and no lowest price.
2. **Buy and sell.** Buy at 120% of the middle price, sell at 80%. The gap was 160% and 40%. It is narrower so that a high price reaches the seller, as in the Switzerland and Athens example.
3. **Clearing.** All orders for a commodity settle together at the end of the turn, on their net amount, at the average price over that move. Goods arrive for the next turn.
4. **Buying with a limit.** An order names an amount and the most Gold to spend. Find the largest total purchase for which the sum of each buyer's affordable quantity, capped at their requested quantity, reaches that total at its resulting average purchase price, including that turn's sales. Use binary search. Allocate proportionally to those capped quantities, rounding down. Distribute remaining units in seeded order among buyers below their caps. Round Gold costs up and receipts down. Any purchase costs at least 1 Gold.
5. **Standing sale.** For each material a player may set "sell everything above N". It sells free stock above N each turn. Standing sales require both the final marginal sell price and the average sell price to reach at least 1 Gold per unit. If several empires' standing sales together would break that, the largest total that fits is shared in proportion, with leftover units in seeded order. The rest stays in stock. Ordering a purchase of a material pauses its standing sale that turn. Selling by hand has no such limit. (To compute it: fix sales made by hand, then search for the largest standing total, running the purchase search of point 4 for each candidate.)
6. **Starting base prices** (Gold): Iron 4, Niter 6, Coal 6, Oil 8, Silicon 10, Steel 6, Munitions 14, Machines 16, Microchips 16. Goods cost more because they contain several raw materials.
7. **Access.** You need the technology that reveals or makes the commodity. No Peace or road is needed. The Inca cannot use it.
8. **Direct deals** cover all nine materials at any price and do not move the market price. They still need Peace and a trade road. The deal screen shows both market prices.
9. **AI.** It never bids above the market's buy price nor asks below its sell price, and its bid for a material is never above its own ask. The AI tracks unconsumed imports of each material. Purchases and barter increase that count. Actual domestic consumption, including manufacturing, reduces it toward zero. The AI sells only free stock exceeding its outstanding unconsumed imports, accounting for existing commitments. It sells into high prices even when the buyer is a rival.
10. **What to measure.** With and without the market: how often armies are built on imports and what they cost, whether money moves from leaders to the rest, deposits captured, game length, direct deals against market trades, how long each material is nearly free or out of reach, and the gap between peoples (at most 1.5×), the Inca above all. If raw materials are often nearly free, try 120 units to double a price instead of 60.

**Why drift and price limits went together:** with drift, a player could buy after a crash, wait for the price to recover by itself, and sell for a profit. The lowest price existed only to stop that. Without drift the price can only recover because someone buys, so 60,000 random trading plans per setting made no Gold, with no limits at all. Spreading sales out pays more only if somebody buys in between, because buying is the one thing that brings the price back up.

**What follows from it:** a material that everyone dumps stays cheap until somebody buys it. That makes dumping a real choice, because it also makes the material cheap for rivals.

**What the buy screen must do** (agent's proposal, from the maintainer's concern about partly filled orders):

- Before ordering, say it in one line: "100 Machines, about 3,615 Gold. You get all 100 unless other empires' orders push the cost above your limit of 4,500."
- Offer "Get all 100" beside the limit. It sets the limit to all the Gold you have free, and says so.
- If the order is filled in part, This Turn names it ("Bought 80 of 100 Machines", with See why) and the turn report gives the reason and the next step: "You got 80 of 100 Machines. Athens bought too, and 100 would have cost more than your limit. Buy 20 more."
- An objective that needs the material keeps showing what is still missing.

## How it was built

The design left these open. The agents settled them while building, and the maintainer has not ruled on any of them. How it works in detail: `.claude/skills/legatum-rules/references/economy-and-purchases.md`, "World market".

1. **Goods in direct deals** came second. The first version of the market left deals to raw resources. Deals now carry all nine materials under the same rules (point 8).
2. **Gold for a purchase is not set aside.** If other spending or upkeep leaves less than the limit, the purchase is cut short, never cancelled, and the report gives the treasury as the reason. The first build refused the whole order when the player bought something else afterwards, which could lose them a turn without warning (design review). Several purchases are paid for in a fixed order, Iron first and Microchips last.
3. **This turn's sales do not pay for this turn's purchases.** Otherwise a purchase could depend on a sale that other empires' orders change.
4. **Two separate settings.** One is what an empire's own works leave of a material (`SetReserve`). The other is what the market leaves (`SetSellAbove`). The market sells before the works run, so keeping less for the market than for the works can leave the works idle. The income forecast does not count a coming standing sale. The maintainer asked for it in the Gold breakdown the player reads ([decision](30-market-sales-in-the-gold-breakdown.md)).
5. **A standing sale that sells nothing sends no report.** The market view shows that it is waiting.
6. **Gold from the market counts toward missions that hoard Gold.** Gold from a direct deal still does not. So a teammate or ally can give you materials, and the Gold you get for them at the market counts. The coordinating agent chose on 2026-12-31 to accept this gap ([#4447](https://github.com/samcorcos/legatum/issues/4447)). The maintainer has not ruled on it. The giver loses the full value of the materials, and the market keeps part of the price. Closing the gap would mean tracking where each unit of a material came from, which is bookkeeping the player can't see. No game is known where anyone used it. Reopen this if it decides a mission in a real game.
7. **A good needs the technology of the building that makes it,** and goods exist only with Industry. The same rule now decides which goods may be put in a direct deal. A material whose technology is finished this turn can be traded from the next turn.
8. **The AI's limits.** It trades at most 30 of a material at a time and holds at most 30 it bought and has not used. It offers no sale when the price it sees is below half the starting price (several AIs selling in one turn can still push it lower), keeps at least four turns of army upkeep in Gold, and pays an empire it sees as a threat at most 80% of the market price. In four smoke games raw materials settled at about 25% to 65% of their starting price, because the AIs sell more than they buy.

Also: an empire gives one order by hand, buy or sell, for each material a turn, and nothing trades once the game is over.
