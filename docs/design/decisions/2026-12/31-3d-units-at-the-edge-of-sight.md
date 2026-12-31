# 2026-12-31: Rival units fade at the edge of sight (#4461)

**Problem.** As a turn starts, rival units that march out of sight disappear in one frame, and others stand in place already. You can't tell where a threat came from or where it went. The engine sends the part of the way that you saw, but the map dropped all of it as soon as one step was hidden.

**Decision.**

- A rival that goes out of sight walks the tiles it was seen on, and fades out on the last one.
- A rival that comes into sight fades in on the first tile it was seen on, and then walks on.
- One that does both fades out and in again.
- Until it is gone, one that leaves keeps the heading of its last step, or the way it already faced if it did not move. It turns neither back to rest nor toward an enemy.
- Each fade takes 0.3 seconds. A turn can last that much longer for each fade a unit needs.

**On a turn with a fight.**

- A unit at the edge of sight walks on a clock of its own, outside the rounds of the fight. It plays the parts of its way that you saw one after another. One that was shot at, or that shot, sets off after that.
- A unit in a melee, or one that takes a town, keeps the rounds for the part of its way with its last blow, because the blow must land when the others play it. It fades in before that part. What you saw of it later follows on its own clock. What you saw of it earlier is not played: if it was in sight when the turn began, it stands on its first tile and fades out there.
- The blow itself still comes in the order the engine sends, as for every other unit.

**Nothing may tell of a hidden tile.** A step with a hidden end is not played at all: the unit doesn't turn toward it, doesn't step over the edge, and takes no time for it. A unit that is away for one hidden tile and one that is away for five look the same. The engine still decides what you may see. This changes only how the map draws it.

**Both maps.** The 2D map gets its moves and fades from the same place, so its tokens do the same, with their health bar and other marks. With Map animations off or reduced motion nothing fades, as before.

**Out of sight is not lost.** On the 3D map a ship or siege gear that leaves your sight fades. Only a lost one sinks.

**Not covered.**

- A rival that stays where it is while your own sight changes still appears or disappears at once: when a unit has no walk, the 3D map has no visible tile to borrow and draws nothing on a tile that is out of sight now.
- One fight replayed from the Losses card plays without fades.
- Skipping the fights can cut a fade short.
