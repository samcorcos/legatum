# The Army section of the Empire view

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 4. Behind `?empirezoom=1`, off by default. The issue asks for units in groups and upgrades in bulk; the details below are Claude's choices.

- **A type is a row, never a unit.** 60 units of 12 types are 12 rows: the name, how many, how many wait, and their health from the most damaged to the healthiest ("45–100"). An average would hide the one unit that needs care. A type opens to its units, one type at a time.
- **What waits comes from the same list as Return.** The section has no rule of its own for it. The number on the Army button counts units, so one that waits for a promotion and for orders counts once.
- **One button upgrades a whole type.** The line under a type shows the whole price first. Each upgrade is paid for after everything else ordered this turn. When Gold or a material runs short, the button says "Upgrade 2 of 4", the units with the highest level go first, and the line says what the others lack. The missing material opens its card with the way to the market. Undo takes the whole type back, or one unit.
- **A unit with an order of its own is left alone.** A bulk upgrade never replaces a move or a Fortify the player chose.
- **Your army beside the others, in one line.** It uses the Army points of the Rivals table: an enemy first, then the strongest of the rest. Empires you have not met are only counted.
- **A unit opens on the close map**, where it gets its orders. That is the way Return already goes.

What the Army window does, and where it is here:

| Army window | Army section |
| --- | --- |
| How many units | Above the table |
| Sort by name, class, era and health, both ways; the oldest first | The same. Class and Era are columns under "All columns" |
| Sort by status | Sort by Waiting; the status is on each unit |
| Click a unit to see it on the map | The same |
| Health of 100, red below 60 | The same, and a warning mark when an enemy is near |
| Status of each unit | The same words |
| Upgrade with its price, materials and what blocks it | For the whole type, and for one unit |
| Two choices for some aircraft | A line for each |
| A newer unit that lacks a material | Under the type, when it is open or under "All columns" |
| Free upgrades for a people without Gold | "No cost", because "Free" in this panel is what is left of a material |
| Watching: no orders | The same |
| "You have no units." | The same, with where they come from |
| The unit's number | Left out: the place, or a veteran's own name, tells units apart |
