## 2026-12-28: standing something on a town's roof on the 3D map (#3646)

- The highest point of a town's lot is often a conifer, a chimney or the cross of a church, so a pole put there stands in a tree. The
  places in `flags.rs` were picked by eye, and the code then looks up how high the town's real surface lies there.
- Two traps in finding the surface over a place: `f32::min` skips a value that is not a number, so an upright triangle (no area seen
  from above) passes `u.min(v).min(w) >= 0` and gives back a height that is none. And the tip of a pyramid roof is a corner of all its
  sides, so by rounding it lies in none of them: allow a hair outside.
- Check over many towns, open and walled, and with roads on all six sides. Roads can take every house that has a place in the table;
  the Walls' towers always stand.
