# 2026-12-31: Rival units fade at the edge of sight (#4461)

**Problem.** As a turn starts, rival units that march out of sight disappear in one frame, and others stand in place already. You can't tell where a threat came from or where it went. The engine sends the part of the way that you saw, but the map dropped all of it as soon as one step was hidden.

**Decision.**

- A rival that goes out of sight walks the tiles it was seen on, and fades out on the last one.
- A rival that comes into sight fades in on the first tile it was seen on, and then walks on.
- One that does both fades out and in again.
- Each fade takes 0.3 seconds. A turn can last that much longer for each fade a unit needs before the fights begin. A unit in a fight keeps the times of the fight.

**Nothing may tell of a hidden tile.** A step with a hidden end is not played at all: the unit doesn't turn toward it, doesn't step over the edge, and takes no time for it. A unit that is away for one hidden tile and one that is away for five look the same. The engine still decides what you may see. This changes only how the map draws it.

**Both maps.** The 2D map gets its moves from the same place, so its tokens do the same. With Map animations off or reduced motion nothing fades, as before.

**Not covered.** A rival that stays where it is while your own sight changes still appears or disappears at once: the 3D map draws no unit on a tile that is out of sight now.
