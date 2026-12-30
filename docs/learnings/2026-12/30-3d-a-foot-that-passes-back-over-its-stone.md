## 2026-12-30: 3D units: a walking foot passes back over the stone (Refs #3745)

Replaces the note of 2026-12-29 on the first Spearman march (#4064), whose main rule was wrong.

- **A foot held still on a moving stone can't lead in turn.** Each foot swings once a round, so it lands where it left, and the same foot is always ahead between steps. No pose changes that: #4064's
  lead changed for 2 to 3 frames on two hexes and never on one, and judges split over it. A pack now says `"passes": true` in `gait`: the clip draws each foot back under the body while it bears
  weight, as on a treadmill, and the renderer holds nothing. The Spearman's lead now goes from +7.6 to −7.3 (before: +6.0 to −2.3).
- The price is a sole that moves about 7 units along the stone in a step. The stone covers 62 in that time, so the foot slips a little less on the map than one that is held.
- **Begin the round with the foot that stands behind.** Then a two-hex move begins and ends in his stance. Beginning with the front foot makes both feet slide at both ends.
- **Lift is no sign of a step.** Measure which foot leads, after what the renderer does.
- Take the walk from `Walk_Loop` in `ual.npz`: heel strike, roll, heel up and swing come right at once. Poses made up at the desk took three tries and still read as a shuffle. Make the reach fit the stone (0.56 of
  the library's), and hold the turned-down foot to 48 degrees, or a sandal hangs straight down.
- A pitched foot puts its toes or its heel into the stone, or leaves them above it. Lift it by as much as that end sinks (`TOE`, `HEEL` in `spears.py`), then measure the lowest corner of the sole in every row.
- A knee that comes up can go through the skirt, and small pictures show only a brown spot. Count edges against triangles, also between rows. The same goes for a spear in front of a leg.
- Rows have to divide by 16 for lifts at 1/16 and 9/16.
- **Lock the page's clock for films of a move.** After a move the board turns the piece back over 420 ms by the real clock, so two films of the same move differ there for no reason of the pack.
