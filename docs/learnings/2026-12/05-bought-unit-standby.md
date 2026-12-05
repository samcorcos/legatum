# A unit bought beside a garrisoned city was left out of its defence

A purchase completes in step 1 of the turn, before ranged fire and movement. When the city tile
already holds a military unit, the new unit appears on an adjacent tile (one military unit per
tile, `rules/cities.rs::spawn_tile`) and has no order that turn. "Supported defence"
(`movement.rs::reserves`) only counted units ordered to step into the city, so a defender bought
in an emergency did nothing that turn: if ranged fire killed the garrison before movement, an
enemy melee unit walked into the empty city next to it.

A recorded rules-92 game lost two cities this way within eight turns: a bought Rifleman stood
beside one city that fell on turn 179, and a bought Early Tank beside another that fell on turn 186. Replaying
both turns from the recorded state with rules 95 (`rules::bought_standby`: the bought unit gets a
free step into its city that `reserves` keeps only when an enemy attacks the city that round),
both cities hold: on turn 179 the Rifleman's share of the damage keeps the wounded garrison alive,
and on turn 186 the Tank enters the emptied city first.

Lesson: anything that spawns a unit before movement (purchases) creates a unit with no order for
the turn. Rules that depend on orders (support, reinforcement) miss it unless they say otherwise.
To replay one turn of a recorded game under changed rules, cut the state with the old binary
(`extract_state` on a master worktree) and resolve that turn's recorded orders with the new one:
replaying the whole tape under new rules diverges at the first turn the rule fires.
