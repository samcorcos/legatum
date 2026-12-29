## 2026-12-28: Work a 3D archer out from his string, and check his copies against each other

- **Solve the bow from the string.** `tools/art/tabletop/units/archery.py` keeps the string's length and finds how far the limbs must turn for the place
  the fingers hold. Limbs, both halves of the string and the arrow then agree in every row, and nothing needs matching by eye.
- **A string at the chin ran 1 to 2 units inside the chest**, before and after the rework, and it only showed as a gap below the hand. Measure the
  string against the trunk through the whole draw. Holding bow and string 0.5 to 1.75 units farther out cured it.
- **Turn the shoulders in to nock.** With the trunk square to the target, the drawing arm reached the string through the chest. 25 degrees more at
  the waist brings the upper arm in front of it.
- **Give an elbow its own side in every key.** Left to follow from the pose before, it flipped by up to 170 degrees after the release.
- **All copies of a figure take their fixed places from the near one.** Each copy had worked out the middle of its own bow grip. The bow sat about a
  unit off the hands in the middle and far copies, and would have jumped on zooming. Laying the outlines of two copies over each other showed it at once.
- **Thin a far copy once, and weigh the hems.** Thinned twice, the Archer lost his skirt: 17% of his outline. Made straight from the middle copy, with
  hems, boots and skirt counting for more, he loses 7% with the same 900 triangles.
- **Small parts that tell who he is need their own shape in a far copy.** The wolf's ears went with every thinning. Two spires of four faces bring them back.
- **One figure's body can wear another's stance.** `levy()` in `archers.py` lays each bone of the plain Spearman along the Archer's, and his tunic and
  sandals follow through their own weights. Both need only their packs.
- **A coarser copy that stands out through the finer one leaves dark slits on it**, because the map casts a copy's shadow with the next one. Drawing the
  tunic in by a quarter of a unit in the coarser copies cured it.
- **An arrow is longer than its case.** Brought back whole at the quiver, it came 7 units through the closed bottom. `drawn_out()` draws only what
  shows above the mouth, and the arrow has its full length again as it swings to the bow. Check a reload from the quiver's side.
- **Three sides look wider than four.** The far copy's three-sided bow stood out past the middle copy's; a sixth less width put the Barbarian Archer's
  far copy within 1% of the outline.
