## 2027-01-01: A waiting build pays after this turn's sales, not from the stock at the start of the turn

- `resource_blocker` on a build comes from the start of the turn. The turn's list, the city's own line, the material chips and the advisor read it as it was, so a city whose Iron was sold this turn "starts when the turn ends", and one that waited still "waits for Iron" after Siege came off a unit (#5098).
- The order in the engine: unit orders (upgrades, Siege and its removal), city orders, sales (by hand, then the "sell all above" rule), then the cities in the order of their ids. Each with nothing under way starts the first build in its queue that it can pay for. So the first city can take what the second one waits for.
- Material that is bought, mined or comes in a deal arrives after that, and a deal you pay for is settled after that. Neither changes what starts this turn.
- "What does this build lack?" has three answers. Pick the one the words are about (`productionPurchases.ts`):
  - `cityNow`: what the engine accepts if you order it now. A build is ordered before the sales, so the engine takes the build and refuses the sale.
  - `cityAtTurnEnd`: what the city's queue finds when the turn ends. For "waiting for Iron" and "starts when the turn ends".
  - `cityAdvised`: what is left once this turn's sales, offers and deals and the other cities' queues have theirs. Advice must not break an order the player gave.
- Leaving out the other cities' queues was wrong: a build advised in one city made the next city start something else, and a deal then lacked its material.
- A figure clamped at 0 hides a debt. Once a build gave its material back, 0 became 10 free, though a deal still needed it. Let what advice may use go below 0.
- The AI's plan is made before the player's orders, so a build or purchase it names has to be checked again with `cityAdvised` or `mayAdviseBuying`.
- `productionPurchases.test.ts` plays mixes of orders in the engine and compares all three. Set `SEED` to try others.
