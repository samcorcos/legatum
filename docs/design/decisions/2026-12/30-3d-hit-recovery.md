# Show who took a blow on the 3D map (2026-12-30)

In a blind test, two of six AI viewers picked a melee hit that the defender survived as the hardest event to see.
The [3D units team](https://github.com/samcorcos/legatum/issues/3745) chose the following strengths
to revise the [December 27 shove](27-3d-struck-pieces-give-way.md).

The 2D token shakes back and forth. On the 3D map that shake sometimes pulled a figure back towards the attacker
while it was still taking the blow. Except on tracked and wheeled vehicles on land, subtract the shake
from the shared position, keeping any lunge or recoil.
At impact the body leans away first. It reaches its full lean after 70 ms. The base follows by 100 ms,
holds until 160 ms and returns by 560 ms. The figure braces slightly forward and straightens by 600 ms.
This fits the existing 620 ms hit. Contact stays at 35% of the strike.

On foot an arrow moves the base 5 world units, a bolt 6, a spear 8 and a charge or shell 9.
The peak lean per unit of height is 0.174, 0.189, 0.219 and 0.24 respectively. Simultaneous hits
add by direction, up to 9 units of displacement and 0.30 of lean.

Scale the shove and lean together so heavier pieces give less ground. Riders take 85%, crewed guns and
the Walker 75%, and elephants, chariots, drones, aircraft and ships 65%. Use the piece the player sees.
All units at sea show the same ship, and a Knight of an unmet empire has an ordinary horse.
In a town or beside an ally the base still travels only 35% of its usual distance.

On land, tanks, Mechanised Infantry and Rocket Artillery keep the December 27 reaction. They shake briefly
and move 30% of the weapon's original shove, reaching that distance after 60 ms and returning by 560 ms.
They rock by up to 5% of their height per hit and settle by 600 ms. Both judges preferred the
[suspension trial](https://github.com/samcorcos/legatum/pull/4259) on the truck but split on both tanks.
The improvement on one truck did not justify adding a check to the shader for every unit.

In the [blind comparison](https://github.com/samcorcos/legatum/pull/4217), one AI judge preferred the new reaction
in all nine cases. The other preferred it in seven and saw no difference in the two running-game scenes
or the tank taking spear and arrow hits. Both identified the identical pair. Both preferred the new reaction
to a bolt and a cavalry charge on foot. We kept the lean, though one judge found the Spearman's strongest bend
rubbery. The upper body still moves as one piece.
