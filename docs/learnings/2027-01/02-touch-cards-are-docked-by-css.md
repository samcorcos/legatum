## 2027-01-02: A tapped tile's card is docked by CSS, not by `placeCard`

`placeCard.ts` and its weights place only the cards shown under a mouse. The card a tap opens (`.map-touch-card`) stands in a fixed place at the top
or bottom of the map, set in `touch.css`, and in the Empire view in `map/empire.css`. So no change to the list of things cards must avoid moves it.

- **It covered a selected unit's orders in the Empire view (#5319).** It was centred in the map left by the right panel, without counting the unit's
  panel on the left. It now stands between the two and narrows to fit. At 1000x600 that leaves 312 px, so the card is 288 px wide. At 1440x900 it
  also covered the orders, beside the wide table.
- **The advisor's tips did not know about it (#5261).** They kept clear of the tapped tile, not of its card. A tip that would cover the card is now
  hidden until the card closes, and keeps its place. The Settle map's site card is left out: it already moves clear of the tip, and the two would
  chase each other.
- **One tap can both finish a step and open a card.** Tapping the Scout the advisor asked for also opened the card of its tile, which then hid step 2.
  That tap now opens no card, for a unit or a city. It is decided where the tap is handled, from the tile he rings at that moment: after the
  selection has changed, his advice may already be about what was tapped. A tip that gives way to a card must be tested with the tap the tip itself asks for.
