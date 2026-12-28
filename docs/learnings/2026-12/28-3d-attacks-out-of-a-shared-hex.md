## 2026-12-28: attacks out of a shared hex, and where a shot leaves its weapon (3D map, #3484)

- **Two faults looked like one.** An attacker that only lunges stands beside its partner, and its lunge runs through it. An attacker that
  takes the hex stood inside its partner from the first frame: `fxUnits` gives every unit that moves this turn a place in the middle of its
  hex for the whole playback, and the partner, counted by the hex each unit *ends* in, had the hex to itself and stood in the middle too.
- **A stack is counted at the moment, not at the end of the turn** (`stacks` in `app/src/map/unitPoses.ts`). A unit that waits for its step
  keeps its place beside its partner, and the partner moves to the middle only when the other is half-way out.
- **The partner makes way, not the attacker** (`madeWay`). A lunge ends about where the partner stands, so an attacker that steps round it
  would strike from the side, in a tenth of a second. The partner has time before the blow, needs at most 14 units to the side, and stays in the hex. In a lunge it also steps back past the attacker, or its figure would still hide him from the usual view.
- **One distance for every weapon was wrong by up to 18 units.** `shotStart` in `app/src/map/tableMarks.ts` has the places, measured in the
  packs 0.35 of the way through each strike. That is when the page sends the shot off (`CONTACT`), and not the manifest's `hit`: at the
  Archer's `hit` his arrow has only just left, and by 0.35 his bow has sunk 4 units. A pack with a new pose or weapon needs its row looked at again.
- **Which side is right.** The board's y runs south, so a model's right hand (its negative x) is `(-dy, dx)` for a shot that goes `(dx, dy)`.
