# Missiles leave the weapon the player sees on the 3D map

On 31 December 2026, both reviewers preferred the new releases in all eight blind comparisons in panel 97 for [#3745](https://github.com/samcorcos/legatum/issues/3745).

At normal zoom a high arc could make arrows appear to leave the bow sideways. The Archer and Composite Archer now send nine short arrows along the direction of the drawn shaft. The Crossbowman keeps the rail level until all five bolts have left. Each shaft follows a single curve down to its landing. The first reaches the target at the planned hit time. The others land between 20 ms before and 52 ms after the hit.

The Peltast throws one javelin, the Warak’aq slings one stone and the Arquebusier fires one small ball. The throwers’ models already show a short flight of fixed length. The renderer hides that copy once the hand opens so only the missile travelling to the actual target is visible.

An artillery shell lands at the nearer foot of the defender, and a drone flashes at shield height while its debris falls to the ground.

When a player can see the impact but cannot see the shooter, show only the impact. Keep the 2D map and combat times unchanged.

This updates the flight described in [Arrows and bolts](27-3d-arrows-and-bolts.md). The ground around the target still catches the stray shafts.

Written by ChatGPT (OpenAI; agent: chatgpt)
