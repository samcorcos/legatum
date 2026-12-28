# On the 3D map a blow lands with weight, in its own ground (2026-12-27)

**Decision (lead, issue 3484).** A heavy hit on the 3D map throws up the land it strikes: earth, sand, snow, stone or water, as a rising
sheaf with clods that fall back and dust that rolls low and settles. Only powder brings fire: a short burst, then soot that climbs and thins.

**Each weapon reads as itself.** A gun gives a tongue of flame along its barrel and a pale bank of smoke that drifts off. A rocket leaves
its trail hanging along the whole path. Bombs walk round the base of what they strike.

**Beside the piece, not on it.** A single heavy shot lands at the side it came from, and on a town at the wall that faces the gun. The struck
piece, its banner and the damage number stay in sight, and an attack on a town reads as an attack on its walls.

**A loss is plain.** A man is seen to fall first; as he lands, a low, wide puff of the ground's own colour goes up. Only a lost machine (a gun or a
vehicle) burns under a dark column. A boat goes down in a splash, a ring of foam and a few planks.

**After the art review of the arrows (same day).** Arrows and bolts fade out where they cross a town's sign, stay near a man's length close up,
have softer shadows and throw up less earth. In water they sink at once.
Among a town's roofs they are gone almost as they land. A volley opens out on its way. A cannonball strikes the wall that faces it.

**From far away** a blow is a puff or two in the colour of the ground it strikes, with a flash only where a shell, rocket, bomb or drone bursts
or a tank fires. A loss keeps its three looks there. Every puff and flash scales with the hex, down to the whole world in one view. Losses there, and a tank's smoke: `27-3d-fallen-pieces-go-under.md`.

**Rejected.** Dark smoke over every hit: it hid the piece and made a scratch look like a loss. Dark smoke over a fallen man: a cavalry charge
looked like an explosion.

**What stays the same.** What is shown, and when, comes from the one plan (`app/src/map/combatFx.ts`); no turn takes longer, and the 2D map
is untouched. The ground under a hit is read only where the plan already shows one. Marks: `app/src/map/combatFxTable.ts`.
