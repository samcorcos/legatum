# On the 3D map a struck piece gives way (2026-12-27)

The [December 30 revision](30-3d-hit-recovery.md) changes the shove and removes the underlying shudder except on tracked and wheeled vehicles on land.

**Decision (lead, issue 3484).** A blow on the 3D map shoves the piece it strikes away from it, and the piece eases back into its place within
0.56 s. The shove follows the weapon: an arrow barely, a sword or a charge plainly, a shell or a rocket most, and never more than a quarter of
a hex. A tank or a gun gives three tenths of that,
and a piece in a town or beside a partner about a third, so that the blow doesn't drive it into a house or over the other.
What counts is where it stands when the blow lands, whether or not it walks on. The shudder of the painted token goes on under it.

**A lost machine goes down slowly** (until 2026-12-30: now it fades like everyone, `30-3d-the-fallen-lie-and-fade.md`)**.** It starts to sink at 0.35 of the fall, a man at 0.66, and both are gone at the same moment as before. A
low ring of dust in the ground's own colour covers the moment its stand goes under (3D art director).

**What stays the same.** When a blow lands comes from the one plan (`app/src/map/combatFx.ts`), and the 2D map is untouched. With animations off
or reduced motion no fight is played, so nothing moves. The code is `shoved` in `app/src/map/unitPoses.ts`.
