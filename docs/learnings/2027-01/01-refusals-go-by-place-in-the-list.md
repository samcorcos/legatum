# A refusal belongs to a place in the list, so a changed list needs its refusals moved

2027-01-01, #4991. The core names a refused order by its index in the list it was given. `setUnitOrder` and `setAirOrder` remove the unit's old order and add the new one at the end, so every later order moves up by one. Code that tries a changed list before the core has checked it (a preview of what can still be paid) then blames the wrong order if it reuses the old errors: with `[rest, refused move]`, replacing the rest with an upgrade made the upgrade look refused.

In the Army section `giveOrder` and `takeBack` (`app/src/armyUpgrades.ts`) change the list and its refusals together, and remember the order they replaced for Undo. A test with the refused order first misses this fault: put it after the order that is replaced.
