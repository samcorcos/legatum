# The Trade and Diplomacy sections of the Empire view

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 5. Behind `?empirezoom=1`, off by default. Agreed in the prototype (Sam, 2026-12-31: "overall this is great!"); the details below are Claude's choices where the real game differs from it.

- **Nothing new decides anything.** Prices, forecasts, refusals and orders come from the World market, Quick deals and Diplomacy windows' own functions. Deals, treaties, Peace and War open the negotiating table. The old windows stay until step 7.
- **Trade is one list, then a page for each material.** The list shows what is free, what there will be next turn, and the market's price to buy and to sell 10. Under a material stands what matters now: a shortage, an order, a standing sale, or an empire that pays more than the market.
- **The best price comes first.** When an empire's price at once beats the market for the chosen amount, its offer stands before the market's button and has the filled button. Otherwise the market's button is the filled one.
- **Certain trades stand apart from offers.** "Trades this turn" are market orders, standing sales and offers you accept. They count in the Gold and stock of next turn. "Waiting for an answer" holds the offers you made, and nothing in the forecasts counts them.
- **What can't be traded folds into one line**: materials without their technology, and empires without a road, at War or not interested. The reason for each is inside.
- **Diplomacy starts with what waits for your answer**, and the number on its button counts those. Then every empire you have met, those at War with you first. Each row has the relation, VP, what runs between you and when it ends, and one line on what is possible ("Refuses Peace", "Would agree to Open Borders", "No road to trade by"). It never says which deal helps you win.
- **While the panel is on the screen, links lead to it**: the command bar, the turn report, alarms, a first meeting, portraits and the top bar's Buy and Sell. Relations in the command bar still opens its window; the same table is at the foot of the Diplomacy section.
