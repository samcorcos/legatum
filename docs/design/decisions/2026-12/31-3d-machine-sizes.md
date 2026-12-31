# 2026-12-31 · Machine sizes on the 3D map

On 2026-12-31 Sam wrote “right now they definitely feel to small. please fix and fix this for other similar units as well”.

Sam found the Early Tank too small beside Cavalry and Pikemen during play
([#4439](https://github.com/samcorcos/legatum/issues/4439)).

We aim for a horse that looks bigger than a man at play zoom, a gun bigger
than a horse, and a tank heavier than a gun. Bombers should look larger
than fighters. True scale would put parts of a large tank about two hexes
from its centre.

Keep the proportions of each model and the radius of its stone. The Early
Tank grows from about 38 to 52 map units long on a hex 62 units across.
The Early Tank, Tank, Panzer, carrier, Autonomous Armour and Rocket
Artillery grow by 40%. The Main Battle Tank grows by 34% so its barrel
clears the Early Tank and Field Cannon. The Main Battle Tank and Panzer
aim five degrees to their right so their barrels pass each other at rest
and when they fire. Two barrels can briefly cross as the tanks turn.

At rest and in the strike at least half of every boot, foot, wheel and
track lies on the stone. On the march a part may pass the edge by up to
5 map units for a moment. The Early Tank needs 4.6. Gun trails and
barrels do not count.

The Hunter-Killer grows by 18%. Artillery, the Howitzer and the Field
Cannon grow by 10% each. Artillery faces slightly farther south to keep its
trail clear of a Settler. Combat Drones grow by 20%. The War Elephant
already stands taller than every rider and the chariot is large beside
Cavalry. Both keep their original sizes.

Fighters and the Biplane grow by 30%, bombers by about 50%, and embarked
boats by 25%. A plane banks around the same point in flight and has room
for its wings beside a garrison.

The renderer and the combat effects share the factors in
`crates/render/unitScale.json`. The 2D map stays as it was.

**Since 2026-12-31** a ring of light marks where the stone was, at the same radius (`31-3d-rings-of-light.md`). "Stone" above now means
the inside of that ring.
