# One click gives every waiting unit of a type its resting order

2027-01-01, [#4991](https://github.com/samcorcos/legatum/issues/4991), part of [#4798](https://github.com/samcorcos/legatum/issues/4798). Behind `?empirezoom=1`, off by default. The issue asks for the button, what it leaves out and Undo; the details below are Claude's choices.

- **The order is one the unit's own card offers.** Fighting units Fortify. Scouts Sleep, and so do fighting units when every one of them is at sea, because they can't fortify. Fighters take Air superiority and other aircraft Wait for target. Civilians only Skip the turn: a Settler put to sleep is easy to forget.
- **Fortify, never Heal, for hurt units.** They heal at the same rate and don't ask again once healed. The tip says how many heal, and how many can't because they stand in closed foreign land.
- **"Near" means an enemy unit in sight within 3 tiles, or within the unit's own moves or range when that is more, or an enemy city within 3 tiles.** 3 is the distance the red "badly hurt" mark already uses, and the unit's moves are the distance at which a resting unit wakes. A War declared this turn counts. An aircraft is left out when it has a target in reach.
- **A failed order is left to the player,** with its own count. A promotion is a separate choice: the unit rests, the promotion stays in the queue, and the line says so.
- **The button counts only units that wait:** "Fortify all 5", or "Fortify 3 of 5" beside "2 near an enemy need your orders." When nothing is left out, the line says what the order does.
- **What waits comes from the same list as Return and the turn button,** worked out again at the click. So a rested unit leaves all three, and one left out stays in all three.
- **Undo takes back only what the button ordered,** and gives back an order it replaced. An order given by hand stays. A rested type keeps its place in the table, so Undo is where the click was.
- **No single button for the whole army.** Each type is a small decision, and one button for everything would end the turn without a look at it.

Checked on a real late game (turn 276, 20 units of 7 types, all set to wait): 6 clicks settle the 9 units with no enemy near, and the other 11 stay in the queue. With 20 units of four types away from the enemy it takes four clicks.
