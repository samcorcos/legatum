# 2026-12-31 · Machine sizes on the 3D map

Sam found the Early Tank too small beside Cavalry and Pikemen during play
([#4439](https://github.com/samcorcos/legatum/issues/4439)). At play zoom a
horse should look bigger than a man, a gun bigger than a horse, and a tank
heavier than a gun. Bombers should look larger than fighters. True scale
would put parts of the larger vehicles several hexes away.

Keep the proportions of each model and the radius of its stone. The Early
Tank grows from about 38 to 52 map units long on a hex 62 units across.
Tanks, the Panzer, the carrier, Autonomous Armour and Rocket Artillery
grow by 40%. A long barrel can reach into the next hex. A defending Panzer
or Main Battle Tank turns a little to keep its barrel clear of the attacker.

Keep feet and wheels on the stone. The Hunter-Killer grows by 3%,
the Field Cannon by 10%, Artillery by 7% and the Howitzer by 5%.
Artillery faces slightly farther south to keep its trail clear of a Settler.
Combat Drones grow by 20%. The War Elephant already stands taller than
every rider. The chariot horses reach the rim during a stride. Both keep
their sizes.

The renderer and the combat effects share the factors in
`app/src/map/unitScale.json`. The 2D map stays as it was.
