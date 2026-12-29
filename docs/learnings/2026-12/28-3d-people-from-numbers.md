## 2026-12-28: People for the 3D map, made wholly from numbers (Refs #3745)

`tools/art/tabletop/units/footman.py` makes a man on foot for any stance, and `spears.py` dresses five of them. What we learned:

- **Model the trunk standing straight, and the arms in the stance itself.** Trunk, legs, head and armour bend little, so skinning carries them. An elbow
  bent 100 degrees from a straight arm loses its girth, and row zero is what players see most.
- **Close the hand on the shaft first, then find the elbow.** Written that way, no clip can pull a hand off its weapon. Let the shaft lie at a slant in
  the palm (up to 40 degrees) before the wrist bends further, and give the forearm half of the hand's roll.
- **Measure elbows against the shield in every row of every clip.** Pictures from a few sides missed an elbow through the board. Most cures were
  the side the elbow points to, not the hand's place.
- **Two hands on a pike belong far apart.** 34 cm between them folded the left arm through its own shield. At 51 cm it clears it, and looks right too.
- **Coarser copies: drop columns before the last row.** Taking every second ring lost the lowest one, and a dark lining showed under each
  skirt. A far arm whose first ring starts below the sleeve leaves a gap.
- **A closed cap needs its middle point.** The top ring of hair and hood was drawn outwards along with the rest and left a black hole at the crown.
- **Fur and hair patterns repeat in step** unless their phase comes from noise at two sizes.
- **Drawn from numbers, a pack shrinks**: 485 to 560 KB against 690 to 1,020, on a sheet no larger.
- **Never turn a closed hand end for end on a shaft.** The first Hoplite and Legionary went over to an overarm grip that way: at half turn the fist
  held nothing, and the shaft ran down inside the forearm. With no finger bones there is no regrip to show, so both now thrust in one grip.
- **To thrust along the line of the arm, point the elbow out, not down.** With the elbow down the shaft lay 40 to 60 degrees aslant in the fist;
  with it out, almost straight.
- **Follow the whole weapon, butt included.** `shafts.py` tests it against every triangle in every row and half row. Pictures had missed the butt
  going through a thigh, the stone or a head in all five falls.
- **Look at a cloak from behind, while he moves.** Its swing had the wrong sign and it hung through the skirt in most of the march. The builder now
  holds it off his back and legs row by row (`held_off`), and off the stone when he falls.
- **The Hoplite's shield keeps its red lambda.** A review had it replaced, reading "Sparta wears a helmet, not the lambda" (`legatum-art`,
  rulings of November) as a rule for the figure. That line is about faction crests. A 3D unit shows what its own 2D painting shows, and
  `docs/design/art-review-2026-11-16.md` calls that lambda intentional. Look at the painting before changing an emblem.
