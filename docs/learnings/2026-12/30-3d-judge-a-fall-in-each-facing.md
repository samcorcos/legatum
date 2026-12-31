# 2026-12-30: 3D: judge a fall in each facing it plays in

From the Horseman's three falls (#3745). Code: `kneel` and `LIMP` in `tools/art/tabletop/units/rider_fall.py`, `fell` in `crates/render/src/board.rs`.

- **A fall must be judged in each facing it plays in.** One fall for W, SW and NW failed the rule three times, each time because of NW. By
  the last two tries it won facing W and SW. Facing NW the horse's back is toward the player and his neck points up the screen, so he can seem to sit up. In the oldest fall his
  legs stick out to the side and show that he lies.
- **The word on the map covers what lies below the stone.** "Destroyed" begins 15 pixels under the middle of the unit's stone and 10 to its left
  (1000x600, zoom 1.25). Facing E and W it hid most of a rider who fell toward the player. Draw it on the plan and count how much of his trunk and
  head stays in view: the count agreed with the films (37% before, 99% after he was moved 6 units nearer his horse).
- **Shift the whole end of a path, not its last key.** Moving only where he lies made him stop and then lurch. Look at how far he goes in each row:
  it should only get smaller once he is down.
- **When the man moves, fit his weapon again.** The spear that was clear of him and the horse went through both once he landed 6 units nearer.
- **A film can show a rule before the page has it.** Put the rows of one fall in another's place in a test pack. Two clips may not share rows: the
  engine refuses the pack.
