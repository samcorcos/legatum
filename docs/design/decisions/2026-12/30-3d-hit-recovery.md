# Show who took a blow on the 3D map (2026-12-30)

In the viewer test two of six people picked a melee hit that the defender survived as the hardest event to see.
The [3D units team](https://github.com/samcorcos/legatum/issues/3745) proposes the following strengths, subject to the blind comparison.
This revises the [December 27 shove](27-3d-struck-pieces-give-way.md).

The 2D token shakes back and forth. On the 3D map that shake sometimes pulled a figure back towards the attacker
while it was still taking the blow. Subtract the shake from the shared position, keeping any lunge or recoil.
At impact the body leans away first. It reaches its full lean after 70 ms. The base follows by 100 ms,
holds until 160 ms and returns by 560 ms. The figure braces slightly forward and straightens by 600 ms.
This fits the existing 620 ms hit. Contact stays at 35% of the strike.

On foot an arrow moves the base 5 world units, a bolt 6, a spear 8 and a charge or shell 9.
The peak lean per unit of height is 0.174, 0.189, 0.219 and 0.24 respectively. Simultaneous hits
add by direction, up to 9 units of displacement and 0.30 of lean.

Scale the shove and lean together so heavier pieces give less ground. Riders take 85%, guns and other light
machines 75%, elephants, chariots, aircraft and ships 65%, and tanks 55%. Use the piece the player sees.
All units at sea show the same ship, and a Knight of an unmet empire has an ordinary horse.
In a town or beside an ally the base still travels only 35% of its usual distance.
