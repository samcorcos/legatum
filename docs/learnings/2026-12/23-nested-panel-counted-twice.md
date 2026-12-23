# A panel inside a panel was counted twice, and the forecast covered the unit's card to miss it

At 1000x600 a forecast aimed at a walled city one tile east of the unit kept its wide shape and covered 32% of the unit's card, although the 300 px shape fits flush beside the unit and covers about 18% (#2539). `usePlacedCard` did try the narrow shape, but `placeCard` put it at the map's left edge, over three quarters of the unit's card, so it was rejected for covering more.

The cause was in the weights, not the width. The list of panels to avoid holds every framed element, and the button row at the bottom of the map is a frame inside a frame: two boxes, 200 points. With the 50 for grazing the target city's banner by 8 px, the spot beside the unit cost more than covering most of the card the player is using (a quarter more of that card weighs 100). A panel that lies inside another panel is now counted once.

Found by logging both placements and their inputs from the running game and replaying them in a unit test; reading the code did not show it, because the nested box only exists in the live page.

Also here: a Swiss city's "Alpine Redoubt 100 → 88" didn't fit one line at 300 px, so that card always stayed wide. In the narrow card the Walls name may now sit above its figures, which stay together. Only there: allowed everywhere, the name wrapped in the full-width card too (the columns went back to equal widths), and the tallest whole-fight card lost 9 px off the bottom at 1000x600, which `city-assault-forecast.spec.ts` caught. Worst cover on the walled city, swept over seven camera positions: 32% before, 18% after (20% for the Swiss). The Spearman against a Spearman fell from 23% to 16%.

Not done: the whole-fight card at a walled city, which is too tall at 300 px.
