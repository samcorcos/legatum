## 2026-12-27: Standing clips for the 3D map's people

- **A pack says where its joints are.** It holds no skeleton, only a matrix for each bone and pose. A joint is the one point that a bone
  and its parent carry to the same place in every pose, so least squares over the march and strike rows finds it, to 0.00001 units on
  the three packs tried. A new clip therefore needs neither the source models nor the private builders. The fall can't be used:
  there the whole figure moves as one.
- **The unpublished builders still make the Spearman, Archer and Rifleman byte for byte** with Python 3.11, NumPy 2.4.6 and Pillow 13.0.0.
- **Blending two matrices half a turn apart gives a thing no width.** The Spearman's march and strike held his spear turned by exactly
  180 degrees about its shaft from his stance, so it thinned to a hairline whenever one pose gave way to the other, at both ends of
  every march. Before blending two clips, compare each bone's turn between them, not only how the first frame looks. A round
  shaft hides the difference. The other foot and rider packs start and end a strike in their stance, the Settler's end excepted.
- **Solve arms from the weapon, not the weapon from the arms.** Give the weapon a share of the chest's movement, let the hands
  have exactly the weapon's matrix, and let the elbows take up the rest. Then no grip can slip, and an archer rocks about his
  line of aim if the chest turns about his own shoulder line rather than the board's axes.
- **Nearly straight legs can't follow a swaying hip.** Lower the whole stance by the little that the farthest sway needs.
- A dry board redraws four times a second (eight while a ruin is in view), so judge a standing clip at those rates and not at 60.
- **Poses that exist can still be someone else's.** A clip list whose idle ended at the last row passed every check while pointing into
  the fall, so the soldier kept dropping off his stone. The loader now refuses clips that share a row (`models.rs::apart`).
