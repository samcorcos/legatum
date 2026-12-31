# The 3D map has several kinds of hills (2026-12-31)

**Decision (user).** Shown two ideas for hills, rolling highland and rocky ledges: "I think they both look good, and I don't think you need
to limit yourself to one type. In the actual world, in reality, there are multiple types of hills."

**What it means (lead).**

- Both are built, for Hills only. A lone mountain may share their rock and colours, but it keeps a mountain's outline, height and rocky or
  snowy top (`31-3d-terrain-told-apart-first.md`).
- The kind follows the land, not chance for each hex. One connected group of hills is one kind. To start: rolling highland on grassland and
  wooded land, rocky ledges on dry land.
- Every kind reads as a Hill at normal zoom (1.25x), and never as a Mountain or a deposit.
- Only the look changes, not the rules.

**Issue:** #4468. Mountain ranges get kinds of their own in `31-3d-mountains-of-different-kinds.md`.
