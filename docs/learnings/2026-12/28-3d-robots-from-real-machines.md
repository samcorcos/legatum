## 2026-12-28: The Hunter-Killer and the Combat Drone from real machines (#3745)

- **Three real machines can make one that doesn't exist.** The Hunter-Killer keeps its painting's pose, with the leg proportions of one
  real walking robot, the open rams of another and a real weapon station. `robots.py` measures the finished model against
  `robots-parts.json` and stops if a length is 5% off.
- **A ram needs no bones of its own.** Hang each corner on the two parts the ram joins, by its share of the way between the two pins. The
  blend of two moving ends lies on the line between them, so the ram stays on its pins in every pose. It stretches a little
  instead of sliding into itself, which can't be seen at 10 to 20%.
- **True proportions are thin.** The first drones were a third larger than the old ones and still weaker at 1.25x, because real arms and
  legs are thin. They needed 15 to 50% more thickness and a paler coat. Compare at 1.25x and 2.4x before close-ups.
- **Give the Hunter-Killer room to step.** Its pads already reach the rim at rest. Drawing the tracks 1.5 units in from either side
  gives the pads room for a 7.8-unit stroke without pinching the legs together. With `passes: true`, the renderer keeps the feet
  sweeping back under the hull while they carry it. The opposite corners lift together.
- **Watch the first and last five frames at play speed.** At 500 ms per hex a full round blends into standing over 62.5 ms.
  At 30 frames per second only one frame is partly standing. Delaying lift-off by four of the 48 rows lets the rear pad
  rise before it comes forward. The step is easier to see at normal zoom and the legs spread back out as the machine stops.
- `flight::prepare` now takes a pack with a bone for each body too. The three drones dive and fall one after another.
