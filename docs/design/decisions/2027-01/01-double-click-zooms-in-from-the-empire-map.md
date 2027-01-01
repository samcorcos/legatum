# A double click on the Empire map zooms in there (2027-01-01)

"Double-clicking anywhere on the far map zooms in there" is on the list of what the Empire view must do (#4798). Chosen by the agent, open to the maintainer's correction:

- **Two quick clicks or taps on one place** make the map go down to the Tactical view with that tile in the middle, by the same movement as the Tactical button. The tile is the one the first click hit, because that is what the player aimed at, even if the map moves between the clicks. The time between them counts from when they were made, so a page still busy with the first click doesn't turn them into two single ones.
- **The first click still acts at once**, so a single click never waits. On a city or a unit it selects it, and it stays selected on the way down. Its panel opens once and does not shut again. Where it opens under the pointer, the second click still belongs to the map and presses nothing on the panel.
- **Only letting go of a selection waits**, for 0.3 seconds. A click on empty land of the Empire map does nothing else. Without the wait, a double click there would lose the unit the player wants to send to that place.
- **A double tap never gives an order.** With a unit selected, the first tap shows the route as always. A quick second tap zooms in, and a slower one gives the order.
- **While the player picks a target, a tile or a city for an order, each click is a pick.** It is never the first half of a double click.
- **The sea and unknown land work the same way**, and nothing is revealed.

It works only where the Empire map does, behind the same switch.
