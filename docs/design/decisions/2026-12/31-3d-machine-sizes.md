# 2026-12-31 · Machine sizes on the 3D map

Sam found the Early Tank too small beside Cavalry and Pikemen during play
([#4439](https://github.com/samcorcos/legatum/issues/4439)). At play zoom a
horse should look bigger than a man, a gun bigger than a horse, and a tank
heavier than a gun. Bombers should look larger than fighters. True scale
would put parts of the larger vehicles several hexes away.

Keep the proportions of each model and the radius of its stone. The Early
Tank grows from about 38 to 52 map units long on a hex 62 units across.
The Early Tank, Tank, Panzer, carrier, Autonomous Armour and Rocket
Artillery grow by 40%. The Main Battle Tank grows by 34% so its barrel
clears a neighbour. Both it and the Panzer aim five degrees to their
right so their barrels pass each other when they fight.

More than half of each planted foot or tyre must rest on the stone,
including the coloured rim. The Hunter-Killer and Artillery grow by 12%,
the Howitzer by 10%, the Field Cannon by 9% and the chariot by 7%.
Artillery faces slightly farther south to keep its trail clear of a Settler.
Combat Drones grow by 20%. The War Elephant keeps its size because it
already stands taller than every rider.

The renderer and the combat effects share the factors in
`app/src/map/unitScale.json`. The 2D map stays as it was.
