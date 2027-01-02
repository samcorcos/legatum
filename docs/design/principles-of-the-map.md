# Principles of the Map

These are the enduring principles behind how Legatum generates maps, places empires, and handles fog of war. They stay constant as map generation rules evolve. When the game contradicts a principle, fix the game. Living details belong in the [rules reference](../../.claude/skills/legatum-rules/SKILL.md). Only the maintainer changes this file.

**The map should be asymmetric, historically flavorful, and strategically varied — giving every player a fair start without guaranteeing equal resources later.**

1. **Geography should change where you settle and how you defend.**
   Mountain ranges, choke points, rivers, and coastlines should force different settlement and defence plans in different regions.
   - *Teaches:* look at natural barriers, rivers, and choke points when deciding where to settle and where to defend.
   - *Settles:* generate distinct regions with real choke points, open plains, and natural borders. Do not flatten or mirror maps so every empire faces the same layout.

2. **The map guarantees fair starts, not equal resources.**
   Empires are asymmetric and the map is asymmetric too. Key late-game resources should appear in a few concentrated pockets rather than being spread evenly everywhere (see also [Principles of Economy](principles-of-economy.md)).
   - *Teaches:* scout beyond your starting area early and plan how to settle, trade, ally, or fight for what your region lacks.
   - *Settles:* balance starting capital sites, then let regional resource distribution stay uneven. Do not spread strategic deposits evenly just so every empire has its own supply.

3. **Start locations should match each people's historical terrain.**
   Starting neighbourhoods should not be purely random. Peoples should begin near terrain that fits their identity — such as open plains for the Mongols, mountains near Switzerland, or forests for the Aztecs.
   - *Teaches:* expect each faction's home territory to reinforce how that people plays.
   - *Settles:* bias starting neighbourhoods toward each faction's historical terrain while keeping opening yields fair.

4. **Rival humans start as far apart as fair starting sites allow.**
   In a multiplayer game, place rival human players far apart from the same pool of valid starts — while keeping permanent teammates near each other — so humans are not immediately forced into an early duel, with no artificial advantage or disadvantage over AI starts.
   - *Teaches:* explore around your capital early and choose which direction to expand.
   - *Settles:* space rival human capitals apart and keep teammates together before applying faction terrain preferences. Nearby AI rivals are still fine; nobody is guaranteed a safe opening.

5. **Fog of war hides armies and plans, not borders, cities, or walls.**
   In explored land, you stay updated on terrain, borders, roads, wonders, city ownership, and city walls, including walls and wonders being built. The total strength of each empire you have met is public, but not where its armies are. Enemy armies, movements, tile improvements, and wall damage stay as last seen until you have live vision. Once you know Printing Press, the population and tile improvements of empires you have met also stay current. Pillage damage does not.
   - *Teaches:* scout before invading or leaving a border undefended, even in territory you explored earlier.
   - *Settles:* keep explored terrain, borders, roads, wonders, city ownership, and city walls current through fog, while hiding enemy units and movements outside live vision. Make live vision clearly distinct from remembered fog.

## The map test

*Does this map give everyone a fair opening while forcing different strategic plans across regions as the game unfolds?*

## When principles collide

- **Human spacing vs. historical terrain (3 & 4):** distance between rival humans and keeping teammates together take priority over historical terrain.
- **Fair starts vs. unequal resources (2 & 3):** keep starting capital sites balanced without spreading later strategic resources evenly across the map.
- **Natural barriers vs. playable regions (1 & 2):** choke points and mountain ranges should shape expansion and defence without trapping an empire in a dead-end corner.
