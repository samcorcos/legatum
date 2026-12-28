## 2026-12-27: the 3D map's contact shade was thrown away at the normal zoom

- **Symptom.** Towns, trees and bases seemed to float a little over the ground, although a contact shade pass was there.
- **Cause.** The pass ignores what stands less than `.12 + .0012 * away` units over a place, against specks from the depth picture. The eye is
  about 1,600 units off at zoom 1.25, so it ignored everything under two units: a base, a house's foot, the edge of a wood.
- **What changed.** `.0003 * away`, about 0.6 units there, and nearly twice the strength (.24 to .45). In the board pictures it left no specks or bands.
- **With it.** In full shade all sides of a thing had the same light, so the dark half of a tree or a house was flat. The sky's part of the light is
  now up to 28% less on the side away from the sun. That gives the shade a form and wins back over half of the
  brightness that contact shade takes.
- **Judge strength in the real game.** At .30 the change was clear in enlarged board pictures and almost invisible in play. At .55 pieces and woods sat well,
  but the houses inside a town's walls went murky, and at .85 a town was a black disc. Look at a walled town first: it is the first thing to clog.
