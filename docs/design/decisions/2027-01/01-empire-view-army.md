# The Army section of the Empire view

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 4. Behind `?empirezoom=1`, off by default. The issue asks for units in groups and upgrades in bulk; the details below are Claude's choices.

- **A type is a row, never a unit.** 60 units of 12 types are 12 rows: the name, how many, how many wait, and how many are badly hurt (under 60 of 100). "All columns" shows health from the most damaged to the healthiest ("45–100"). An average would hide the one unit that needs care. A type opens to its units, one type at a time.
- **What you can act on stands first:** types with units that wait, then those you can upgrade now, then the other fighting units, then civilians, each group from the oldest. A heading sorts the whole table.
- **Red is for what needs you.** A count of hurt units and a missing material are plain; a warning mark shows when an enemy is near a hurt one.
- **What waits comes from the same list as Return.** The section has no rule of its own for it. The number on the Army button counts units, so one that waits for a promotion and for orders counts once.
- **One button upgrades a whole type.** The line under a type shows the whole price first. Each upgrade is paid for after everything else ordered this turn. When Gold or a material runs short, the button says "Upgrade 2 of 4", the units with the highest level go first, and the line says what the others lack. The missing material opens its card with the way to the market. Undo takes back what the button ordered; an upgrade ordered by hand has its own Undo, on its unit.
- **A bulk upgrade says that it uses each unit's turn,** and how many of them wait for you now: in the button's tip, and in the line on a touch screen. The line also says what each unit gains. A badly hurt unit with an enemy near is upgraded last, because it may need its turn to get away.
- **Nothing promised earlier this turn is spent twice.** Gold and materials for a city purchase, a gift, a deal, a Peace payment, a sale by hand or an early exit from an Alliance are kept aside. This holds for every upgrade and for Siege, wherever they are ordered or advised (`pendingSpend`'s `available`). Material that a city frees this turn covers the promise first. City purchases may still spend promised Gold, as in the engine. An offer from an earlier turn that still waits for its answer keeps nothing aside.
- **Taking back an aircraft's upgrade gives its posture back** (Air superiority, Wait, Hold or Heal), from the hangar too. A new order of any other kind still replaces the posture.
- **An upgrade the engine refuses is shown as failed,** with the reason and Cancel.
- **A unit with an order of its own is left alone.** A bulk upgrade never replaces a move or a Fortify the player chose.
- **Your army beside the others, in one line.** It uses the Army points of the Rivals table: you and the strongest enemy. The tip says how many empires are at War with you, and a click lists them all. Empires you have not met are only counted.
- **A unit opens on the close map**, where it gets its orders. That is the way Return already goes.
- **Someone who only watches** sees one empire's units with no red count, no marks and no order buttons. With the whole map open (God view) there is no Army button, because the units there are nobody's.

What the Army window does, and where it is here:

| Army window | Army section |
| --- | --- |
| How many units | Above the table |
| A Scout or a civilian has the class "Civilian" | No class, in both: a Scout is not a civilian |
| Sort by name, class, era and health, both ways; the oldest first | The same, and what you can act on first until a heading is chosen. Class and Era are columns under "All columns" |
| Sort by status | Sort by Waiting; the status is on each unit |
| Click a unit to see it on the map | The same |
| Health of 100, red below 60 | On each unit and under "All columns"; the narrow table counts those below 60 |
| Status of each unit | The same words |
| Upgrade with its price, materials and what blocks it | For the whole type, and for one unit |
| Two choices for some aircraft | A line for each |
| A newer unit that lacks a material | Under the type, when it is open. So is an upgrade that only lacks a technology |
| Free upgrades for a people without Gold | "No cost", because "Free" in this panel is what is left of a material |
| Watching: no orders | The same |
| "You have no units." | The same, with where they come from |
| The unit's number | Left out: the place, or a veteran's own name, tells units apart |
