# 3D pieces: a hand-made scene misses what the page adds to a place (2026-12-28)

The page added 10.8 units to the place of every unit in a city, for the 2D map's name plate, and the board added its own step to
the square on top. The room cleared in the houses was counted from the middle, so in the game a tank stood a third of a hex
away from it. Every drawing test and picture passed, because their poses were written by hand at the middle of the hex.

- On the 3D map the page gives a unit's place without the board's own steps (`unitPoses.ts`), and only the board moves it from
  there. Badge and ring ask `Board::stand`; the body asks `Board::feet`, which `stand` uses for any unit that has a pose.
- Look at a unit's place in the running game too (`live.sh`), not only in a scene.
- The page also spreads units that share a hex, by a step in screen points, so far out the pair stood further apart in the land
  than up close. In a town the two places are fixed in the land (`grid.ts::townStack`, `PAIR` in `board.rs`).
- Move a piece by what its place needs, never onto a place worked out from where it comes from: that put a unit walking in on the
  very spot of the one already there, for most of the last stretch. It still crosses his place for a moment at some turns of the
  view, as the place before a small town goes round with the camera and every road in crosses it. `two_in_a_town_stand_beside_each_other_clear_of_its_houses` walks one in past the other.
- The page keeps two in one hex apart in a fight, but only in its own places. Before a small town the board moved a lunge back toward
  the page's place as it went out, and at some turns of the view that led onto the partner. `Board::feet` now sends the one with the
  greater peak displacement from its rest straight on from where it is drawn, and the other steps aside along its remembered hex
  attack line until it is back. For that a row also carries where the piece rests. Note that a row's `heading` is an eased drawn
  facing, not the attack direction until it settles (guaranteed at strike contact, `share >= 0.35`): trusting it while turning from a
  walk can flip the passing side mid-lunge.
- What a row leaves out of the rest counts as a lunge. The page's own step aside for a partner did, so the partner became the one who
  lunged and the attacker jumped half a hex in one frame. The page now leaves that step to the board before a small town, and counts
  it in the rest everywhere else (`unitPoses.ts`). A test with rows made by hand missed it: replay the page's real rows too.
