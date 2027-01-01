# The 3D map has several kinds of mountains (2026-12-31)

**Decision (user).** Ranges come first: mountain ranges must "feel like mountain range", not "slightly connected" cones. Then: "it would be
great if we had different types of mountains that have different looks and feels, but still are very clearly mountains." He named the
Appalachians, the Rockies, the Tahoe mountains and the Himalayas, and asked for rocky outcrops still, in "different colors, some of
them snow capped".

**What it means (lead).** Four kinds to try, one rough example first:

1. Old and worn: lower and rounded, long parallel ridges, woods high up the sides.
2. Broad and layered: brown to red rock in bands, scree, patches of snow.
3. Pale granite: smooth domes and cliffs, pines at the foot.
4. Very high and sharp: dark rock, deep snow and ice.

- Ranges are on the map since #4847 (`31-3d-mountains-one-range.md`). Its seven summit forms stay: they make neighbouring summits differ inside
  one range. A kind is the look of the whole range. Lone mountains still have their earlier look.
- One range is one kind from end to end. The kind follows the land around it, not chance for each hex.
- Every kind reads as a Mountain at play zoom (1.25x). The worn kind must never pass for Hills.
- Only the look changes. Positions, movement and combat stay the same.

**Why.** Real ranges look very different from each other, and one look everywhere makes the world feel repeated.

**Issue:** #4468. It follows `31-3d-mountains-form-ranges.md`.
