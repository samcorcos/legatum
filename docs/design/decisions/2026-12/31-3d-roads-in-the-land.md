# 3D roads lie in the land instead of on top of it (2026-12-31)

**Decision (lead, following the user's "way more texture" and "none of the tiles feel like they're repeats" for the 3D map).** Issue #4761.

- **A road takes its colour from the land it crosses.** It is a pale dusty track on grass, in woods and over fields. On Desert it is light
  brown and on snow brown, because a pale road is hard to see there. It is not the near-white band it was.
- **Its edge is soft and uneven,** with a dark bank. On pale fields the bank is stronger.
- **A junction is no wider than the roads that meet there.** The pale patches at junctions are gone.
- **On remembered land a road keeps more of its own colour,** because the wash over that land takes much of its contrast.
- **What stays:** the width between junctions, the course, the bridges, the gates and the wheel tracks close up. A road is one unbroken line, also where
  seen land meets remembered land.

**The limit.** A player must be able to follow every road at normal zoom without searching. A road that blends in better but is harder to
follow is worse.

**One colour for all zooms.** Two independent reviewers compared the first version with the old roads. Both preferred it close up, but one found that
its brown middle blended into farmland at normal zoom, so the middle became lighter. It does not fade with zoom: the ground is painted in
pages chosen by zoom times screen density, so a sharp screen at normal zoom would show the colour meant for close up.
