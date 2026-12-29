## 2026-12-29: 3D units: a man on a moving stone walks by passing his own foot (Refs #3745)

- The Spearman lifted his feet and still seemed to shuffle: on the screen his left foot led all the time, by 2.4 to 4.1 units. His own clip had the feet pass each other only as the
  second foot came back, and the renderer, which holds each foot where it stands, took that away. Lift is no sign of a step. Measure which foot leads, after what the renderer does.
- **Name only the foot in `gait`, not the leg.** The renderer holds every bone a foot of `gait` names in its place at rest. With thigh, shin and foot named, the hips can't move over the leg
  he stands on: they part from it or stay still, and judges saw little more than the old shuffle. With only `[12]` and `[18]` named, knee and hip follow the body. His hips now go 4.6 units from side to side
  (before: 1.0) and no joint opens.
- **Then the script has to write the foot for what the renderer makes of it.** `Gait::plant` mixes a lifted foot with its place at rest while it rises and lands, and that would tear it from
  the shin. `planted()` in `spears.py` divides that mix out beforehand, so the drawn row is the one the script meant. The raw rows of those two bones are therefore no clean turns: a tool that reads
  them, such as `idle.py`, has to mix them first. `a_man_who_names_only_his_feet_stays_whole` (`march.rs`) checks joints and shape after the renderer's step.
- **This is for one pack.** Before a second pack walks like this, `march::Gait` should say it itself (a small proposal first); don't copy `planted()`.
- Poses made up at the desk took three tries and still read as a shuffle. Blocking them from Muybridge's walking men (*Animal Locomotion*, 1887, plates 1 and 6, public domain) was what both blind judges preferred to it:
  heel up over the toes, the foot past the other leg, heel down first, hips lowest just after a landing.
- A foot that comes down has to come down where it stood on the stone, so after reaching ahead it skims back, just above the stone. Judges notice that quick return; it is the price of a stone that moves.
- A knee that comes up can go through the skirt, and small pictures show only a brown spot. Count edges against triangles, also between rows. The same goes for a spear in front of a leg:
  a picture can't tell touching from passing in front.
- A foot pitched about its ball puts its toes or its heel into the stone. Lift it by as much as that end sinks (`TOE`, `HEEL` in `spears.py`).
- Rows have to divide by 16 for lifts at 1/16 and 9/16. 32 in place of 48 saved 16 KB.
- **Lock the page's clock for films of a move.** After a move the board turns the piece back over 420 ms by the real clock, so two films of the same move, held frame by frame, differ there for no reason of the pack.
