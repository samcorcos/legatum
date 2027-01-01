# The 3D map has two kinds of hills, and lone mountains have several forms (2026-12-31)

**Decision (user), shown two rough examples of new hills.** "Honestly, I think they both look good, and I don't think you need to limit
yourself to one type. In the actual world, in reality, there are multiple types of hills." Telling the types of terrain apart easily is
"the most important thing". Issue #4468.

**What it means (lead).**
- **Rolling highland** stands on Grassland, Tundra and wet or wooded land: long round ridges with gentle valleys, covered by their own ground.
- **Rocky ledges** stand on dry land (Plains and Desert): the ground climbs slowly to an edge, and below the edge the rock lies bare in steps.
- **Rolling hills share long backs.** One back runs over several hexes with shallow saddles in it, and deeper valleys lie between backs. No
  hex has a cushion of its own.
- **One group of hills is one kind.** The land that most of its hexes have decides for all of them. Only hexes the seat knows count.
- **Every Hill is low.** Its flat or rounded top is covered by the ground around it. Rock shows only on the sides, and there are no peaks.
- **Every Mountain is clearly the highest land,** with a broken skyline and bare rock or snow on top.
- **Lone mountains** are small groups of peaks in four forms, and lone mountains side by side on a map differ. Grass or sand climbs their
  lower slopes. They have two kinds too, chosen by their own land.
- **Feet run out into the next hex,** so no hill or lone mountain ends on the side of its hex. A foot gives way to rivers, to roads, and to the
  middle of the hex, where towns, works, deposits and units stand.
- **Rings lie nearly flat.** Under a unit alone on a Hill the hill is one plane, tilted as the hill is there. The plain under it keeps its own
  slight unevenness. Where two units share the hex, their rings reach near its sides and may still bend a little there. Land works keep
  the ground they level off all three places.
- **Another kind is only settings:** its numbers (`LOOKS` in `relief.rs` and `lone.rs`, `KINDS`) and the ground it stands on (`ON` in
  `relief.rs`). None is planned here.

**Replaces in part** `31-3d-mountains-one-range.md` (lone mountains no longer keep their earlier look) and
`27-3d-hills-join-into-ranges.md` (a hill may end past its own hex, and hills on dry land show rock on their sides). Large rocks that bulge
out of the land still mean a deposit.
