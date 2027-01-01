# A double click on the Empire map zooms in there (2027-01-01)

"Double-clicking anywhere on the far map zooms in there" is on the list of what the Empire view must do (#4798). Chosen by the agent, open to the maintainer's correction:

- **Two quick clicks or taps on one place** make the map go down to the Tactical view with that tile in the middle, by the same movement as the Tactical button. The tile is the one the first click hit, because that is what the player aimed at, even if the map moves between the clicks. The time between them counts from when they were made, so a page still busy with the first click doesn't turn them into two single ones.
- **The first click still acts at once**, so a single click never waits. On a city or a unit it selects it, and it stays selected on the way down. Its panel opens once and does not shut again. Where it opens under the pointer, the second click still belongs to the map and presses nothing on the panel.
- **A double click on empty land keeps what was selected.** The first click lets go of it at once, as everywhere else in the game, and the second takes it up again. So the player can send a selected unit to the place they zoom in to.
- **A double tap never gives an order.** With a unit selected, the first tap shows the route as always. A quick second tap zooms in and takes the route away again, and a slower one gives the order.
- **While the player picks a target, a tile or a city for an order, each click is a pick.** It is never half of a double click, not even right after a click that wasn't a pick.
- **Only two clicks with nothing between them are a double click.** A press anywhere else, a key, the wheel, an order, another selection, a new turn or another seat makes them two single clicks.
- **The sea and unknown land work the same way**, and nothing is revealed.

It works only where the Empire map does, behind the same switch.
