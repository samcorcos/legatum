# At 1000x600 the forecast was too wide for either side of its target

A 368 px forecast aimed at a target between about x=600 and x=740 fits neither between the unit's card and the target nor to the target's right, so moving it around (`placeCard.ts`, #2549) could only choose which part of the unit's card to cover: up to 54% for a Spearman, 46% on a walled city.

Width was the lever, not placement. At 300 px the forecast fits beside the target in most of those spots. `usePlacedCard` measures the card at its own width first, and tries 300 px only when the first try covers the unit's card. It keeps the narrow shape only if that covers less and nothing is cut off, down or across. Swept over ten camera positions in the running game, the worst case fell to 23% for the Spearman and 32% on the walled city, where one position kept the wide card; most positions fell to none. (At first a Swiss city's "Alpine Redoubt" figures didn't fit 300 px and that card kept its width; the name now goes above its figures, and the walled city's worst case is about 20%: `23-nested-panel-counted-twice.md`.)

A card tuned to the window's height (the tallest strike and whole-fight cards) keeps its own width, because the narrow shape would be cut.
