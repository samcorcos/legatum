## 2026-12-28: attacks out of a shared hex, and where a shot leaves its weapon (3D map, #3484)

- **Two faults looked like one.** An attacker that only lunges stands beside its partner, and its lunge runs through it. An attacker that
  takes the hex stood inside its partner from the first frame: `fxUnits` gives every unit that moves this turn a place in the middle of its
  hex for the whole playback, and the partner, counted by the hex each unit *ends* in, had the hex to itself and stood in the middle too.
- **A stack is counted at the moment, not at the end of the turn** (`slotsAt` in `app/src/map/unitPoses.ts`). A unit that waits for its step
  keeps its place beside its partner, and the partner moves to the middle only when the other is half-way out.
- **The partner makes way, not the attacker** (`givingWay`). A lunge ends about where the partner stands, so an attacker that steps round it
  would strike from the side, in a tenth of a second. In a lunge the partner also steps back past the attacker, or its figure would still hide him from the usual view.
- **One rule in place of a case for each.** The first version knew one case, a partner who stands, and each review found another: he walks off, he
  comes in, he is struck, the attacker comes from elsewhere. Now both paths are followed through the whole meeting, whatever either does, and the
  one who yields keeps 21 units away. Whoever attacks has the right of way, then whoever stands. So one who only walks past a friend goes round him too.
- **Try every combination, not the reported one.** A sweep over what the partner does, when, from which side, at two speeds and three zooms found
  2,388 overlaps where the review had named two. It stays as a test.
- **Work a meeting out as it comes near.** Doing all of them when the turn begins took half a second for 280 units and 40 attacks in a test, and 5 ms once put off.
- **One distance for every weapon was wrong by up to 18 units.** `shotStart` in `app/src/map/tableMarks.ts` has the places, measured in the
  packs 0.35 of the way through each strike. That is when the page sends the shot off (`CONTACT`), and not the manifest's `hit`: at the
  Archer's `hit` his arrow has only just left, and by 0.35 his bow has sunk 4 units. A pack with a new pose or weapon needs its row looked at again.
- **Which side is right.** The board's y runs south, so a model's right hand (its negative x) is `(-dy, dx)` for a shot that goes `(dx, dy)`.
- **The places in a hex belong to those who stay.** A hex holds one military and one civilian unit at rest, but others may walk through or strike from
  it. Sorted in with the two, a soldier with a lower number pushed both into the same place, since every place but the first is the left one.
- **"Its own side" is the permanent team, not the owner.** Teammates share hexes too (`rules/movement.rs`), so ask for the team wherever pieces share ground.
- **Count only the pieces on the board.** Spacing worked out from the whole view moved a lone unit aside for one that wasn't drawn, and so gave it away.
- **A weapon turns with its piece.** The piece faces along the line from hex to hex, also where it stands beside the middle. The measured
  offset goes on that line (`weaponSpot`), not on one from where it stands to the mark, which was off by up to 9 units.
- **A shooter must have turned by the time he shoots.** Turning ran on the frame clock, 220 ms, and a replay may shoot after 0 to 40. He now gets
  there by the shot, on the fight's own clock. A film that holds the first frame for seconds hides this: test at playback speed.
- **Who shot may be gone from the view.** One who falls later in the turn is among the ghosts, so look a shooter up there too.
