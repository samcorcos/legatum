## 2026-12-27: a hill on the 3D map needs room to come down, and paint alone makes only a small crest

- **Symptom.** Here and there a joined hill ended in a steep, dark, straight fold, like a sheet bent over an edge.
- **Cause.** Beside a hex that is no hill, the hill came down from its full height in about 11 units. The line it comes down on wanders, but only inwards,
  so where it doesn't wander it follows the hex's straight side.
- **What changed.** 15 units instead of 12 in `Hill::slope` (`relief.rs`). At 17 the shaded foot of a lone hill moved in and lost too much depth
  (`a_hill_is_paler_on_top_than_round_its_foot` fails); at 22 lone hills all turned into the same round dome.
- **With it.** Desert hills have a crest: a sharper edge in the paint between the lit and the shaded side, as dunes have. It is a soft line close up and small at the
  normal zoom (at most 0.5% of the picture changes), because the hill under it is a smooth dome. A stronger crest needs the shape itself.
