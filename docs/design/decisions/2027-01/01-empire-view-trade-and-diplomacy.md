# The Trade and Diplomacy sections of the Empire view

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 5. Behind `?empirezoom=1`, off by default. Agreed in the prototype (Sam, 2026-12-31: "overall this is great!"); the details below are Claude's choices where the real game differs from it.

- **Nothing new decides anything.** Prices, forecasts, refusals and orders come from the World market, Quick deals and Diplomacy windows' own functions. Deals, treaties, Peace and War open the negotiating table. The old windows stay until step 7.
- **Trade is one list, then a page for each material.** The list shows what is free, what there will be next turn, and the market's price to buy and to sell 10. Under a material stands what matters now: a shortage, an order, a standing sale, or an empire that pays more than the market.
- **The best price comes first.** When an empire's price at once beats the market for the chosen amount, its offer stands before the market's button and has the filled button. Otherwise the market's button is the filled one. Return in the amount never gives the market's order while a better offer stands above it.
- **Certain trades stand apart from offers.** "Trades this turn" are market orders, standing sales and offers you accept. They count in the Gold and stock of next turn. "Offers you made" holds the offers that need an answer, and nothing in the forecasts counts them.
- **What can't be traded folds into one line**: materials without their technology, and empires without a road, at War or not interested. The reason for each is inside.
- **Diplomacy starts with what waits for your answer**, and the number on its button counts those. Then every empire you have met, those at War with you first. Each row has the relation, VP, what runs between you and when it ends, and one line on what is possible ("Refuses Peace", "Would agree to Open Borders for 12 Gold", "No road for trade"). It never says which deal helps you win.
- **While the panel is on the screen, links lead to it**: the command bar, the turn report, alarms, a first meeting, portraits and the top bar's Buy and Sell. Relations in the command bar still opens its window; the same table is at the foot of the Diplomacy section.
- **The advisor points at these sections.** From another section it says to open Diplomacy; in the list it rings the empire, and on the empire's page what can be done there. Its lesson on Quick deals becomes one on Trade. Opening Diplomacy, or a material in Trade, counts as having learned it.
- **One filled button.** While the turn button is filled, every button in these sections is outlined. On the page of the empire whose offer is next, its Answer is filled and the turn button steps back.
- **Gold is in the top bar only.** Trade shows next turn's Gold and its breakdown. What you can promise each turn is beside that choice.
- **Somebody who only watches** reads no "you" here, and sees no control they can't use.
