# The Army section of the Empire view

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 4. On for everyone since 2027-01-01 (#5068). The issue asks for units in groups and upgrades in bulk; the details below are Claude's choices.

- **A type is a row, never a unit.** 60 units of 12 types are 12 rows: the name, how many, how many wait, and how many are badly hurt (under 60 of 100). "All columns" shows health from the most damaged to the healthiest ("45–100"). An average would hide the one unit that needs care. A type opens to its units, one type at a time.
- **What you can act on stands first:** types with units that wait, then those you can upgrade now, then the other fighting units, then civilians, each group from the oldest. A heading sorts the whole table.
- **Red is for what needs you.** A count of hurt units and a missing material are plain; a warning mark shows when an enemy is near a hurt one.
- **What waits comes from the same list as Return.** The section has no rule of its own for it. The number on the Army button counts units, so one that waits for a promotion and for orders counts once.
- **One button upgrades a whole type.** The line under a type shows the whole price first. Each upgrade is paid for after everything else ordered this turn. When Gold or a material runs short, the button says "Upgrade 2 of 4", the units with the highest level go first, and the line says what the others lack. The missing material opens its card with the way to the market. Undo takes back what the button ordered; an upgrade ordered by hand has its own Undo, on its unit.
- **A bulk upgrade says that it uses each unit's turn,** and how many of them wait for you now: in the button's tip, and in the line on a touch screen. The line also says what each unit gains, when one can upgrade or the type is open. A badly hurt unit with an enemy near is upgraded last, because it may need its turn to get away.
- **An upgrade or Siege never takes what another order of this turn needs.** Gold and materials for a city purchase, a gift, a deal, a Peace payment, a sale by hand or an early exit from an Alliance are kept aside, and so are materials for a build or purchase ordered in a city. This holds wherever upgrades and Siege are ordered or advised (`pendingSpend`'s `available`), and the cards say what is kept. Only these two are covered: city purchases may still spend promised Gold or materials, as in the engine.
- **The app picks the same unit as the engine, then asks whether it can be paid for.** An upgrade order names no unit. The engine takes the newest one its stock can pay for when the order is carried out, and knows nothing of a later sale. So the app finds that unit first, also when material from a Siege removed this turn makes a newer one possible. If paying for it would break a promise, the upgrade is not offered and the card says what is short. It does not offer an older unit instead, because the engine would not build that one. When earlier orders already used the material, the engine does stop at an older unit, and the app offers it.
- **An offer from an earlier turn that still waits for its answer keeps nothing aside,** unless this turn also sells or offers the same material: the engine then counts the older offer first.
- **Leaving an Alliance early, or War on an ally, is not offered** when this turn's other orders leave too little Gold for it. The reason shows the price and what is left. An order to the same empire is replaced, so it does not count. This is a deliberate change for players: before, income that arrives this turn could pay for the exit (150 Gold, a gift of 50 and 20 income for an exit of 120). Gold that has not arrived is not yours to promise.
- **"Near a hurt one" means:** the unit is under 40 health, an enemy we can see is within 3 tiles, and the unit isn't healing or exploring by itself. That is narrower than the count of badly hurt units (under 60).
- **Taking back an aircraft's upgrade gives its posture back** (Air superiority, Wait, Hold or Heal), from the hangar too. A new order of any other kind still replaces the posture.
- **An upgrade the engine refuses is shown as failed,** with the reason and Cancel.
- **A unit with an order of its own is left alone.** A bulk upgrade never replaces a move or a Fortify the player chose.
- **Your army beside the others, in one line.** It uses the Army points of the Rivals table: you and the strongest enemy. The tip says how many empires are at War with you, and a click lists them all. Empires you have not met are only counted.
- **A unit opens on the close map**, where it gets its orders. That is the way Return already goes.
- **Someone who only watches** sees one empire's units with no red count, no marks and no order buttons. With the whole map open (God view) there is no Army button, because the units there are nobody's.

What the Army window does, and where it is here:

| Army window | Army section |
| --- | --- |
| How many units | The heading of the first column |
| A Scout or a civilian has the class "Civilian" | No class, in both: a Scout is not a civilian |
| Sort by name, class, era and health, both ways; the oldest first | The same, and what you can act on first until a heading is chosen. Class and Era are columns under "All columns" |
| Sort by status | Sort by Waiting; the status is on each unit |
| Click a unit to see it on the map | The same |
| Health of 100, red below 60 | On each unit and under "All columns"; the narrow table counts those below 60 |
| Status of each unit | The same words |
| Upgrade with its price, materials and what blocks it | For the whole type, and for one unit |
| Two choices for some aircraft | A line for each |
| A newer unit that lacks a material | Under the type, when it is open. So is an upgrade that lacks only a technology, a place or a free unit |
| Free upgrades for a people without Gold | "No cost", because "Free" in this panel is what is left of a material |
| Watching: no orders | The same |
| "You have no units." | The same, with where they come from |
| The unit's number | Left out: the place, or a veteran's own name, tells units apart |
