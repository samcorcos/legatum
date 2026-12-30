## 2026-12-28: The Hunter-Killer and the Combat Drone from real machines (#3745)

- **Three real machines can make one that doesn't exist.** The Hunter-Killer keeps its painting's pose, with the leg proportions of one
  real walking robot, the open rams of another and a real weapon station. `robots.py` measures the finished model against
  `robots-parts.json` and stops if a length is 5% off.
- **A ram needs no bones of its own.** Hang each corner on the two parts the ram joins, by its share of the way between the two pins. The
  blend of two moving ends lies on the line between them, so the ram stays on its pins in every pose. It stretches a little
  instead of sliding into itself, which can't be seen at 10 to 20%.
- **True proportions are thin.** The first drones were a third larger than the old ones and still weaker at 1.25x, because real arms and
  legs are thin. They needed 15 to 50% more thickness and a paler coat. Compare at 1.25x and 2.4x before close-ups.
- **Give the Hunter-Killer room to step.** Its pads already reach the rim at rest. Draw each towards the middle of the stone for
  most of its stroke and lift opposite corners together. With `passes: true` in the gait, the renderer keeps the supporting pads
  moving back under the hull. Without it the renderer holds each supporting leg in pose zero.
- `flight::prepare` now takes a pack with a bone for each body too. The three drones dive and fall one after another.
