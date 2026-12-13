# A faction without a currency leaked it in five places

The Inca (Mit'a) have no Gold and Nile Egypt no Production. An audit of everything each is offered
found these leaks after the Egypt build-list fix:

- **A VP card priced in the missing currency.** The Tribute Age card asked the Inca for Gold, so one
  of the seven card kinds was a dead card for them. It is now paid in Food, one for one (the Gold
  and Food projects both convert 25% of Production, so the game already prices them alike), and
  works like the Treatise: surplus Food goes to it and growth waits (rules 136).
- **A resource whose works pay only the missing yield.** Copper adds only Gold until Steam Power,
  so the Inca were offered (and shown as "unimproved") a 40-Production Copper Mine that gave them
  nothing. `improvements::gives_nothing` replaces `production_only` and masks the yield each
  faction can't use; the app's `offersImprovement` mirrors it for the dormant ring.
- **A tech card line that mixes two yields.** Iron Working's Deep Mine line named Copper's Gold and
  Iron's Production in one string tagged `Other`, so neither faction filter removed it. Each now
  reads only its half.
- **Border growth.** Tile claims scored Gold for the Inca, pulling borders toward tiles that paid
  them nothing (rules 136, `economy::owner_tile_potential`). Egypt's claims still score Production;
  dropping it would change Egypt's borders and needs its own measured change.
- **A refusal worded in the missing currency.** Leaving an Alliance early costs Gold; the Inca got
  "costs 120 Gold; you have 0". It now says they can't, and why.

Already right, so no change: Siege and unit upgrades are free for the Inca, Market line, Gold
project and Suez Canal are unavailable, the Hard AI values Inca Gold and Egypt Production at 0,
Egypt's projects convert its build progress, and the Production-giving World Wonders stay offered
to Egypt because their worth is the 2 held VP.

Method that found them: for each faction rule-break that removes a yield, list every price
(Age cards, orders, refusals) and every offer (build list, improvements, tech card lines, tile
claims, AI valuation) that is denominated in that yield.
