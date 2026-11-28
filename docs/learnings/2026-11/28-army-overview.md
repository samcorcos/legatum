# Army overview

The Army tab in the Cities overview uses the unit card's `upgradeCheck` and `pendingSpend` rather than pricing upgrades itself. Ground and air units share sorting and map navigation; aircraft retain their explicit upgrade choice (Fighter or Bomber). Upgrade orders remain pending until Ready.

A unit with an existing order asks the player to cancel it in its card first, so a roster click never silently replaces a move, shot or queued upgrade. The tab rechecks current ownership, the human-controlled seat and reserved Gold/supply at the moment of an upgrade click. An observed AI empire remains read-only even before the dedicated observer store guard lands.

The new tour uses engine-generated views: a researched Phalangite upgrade still needs Iron Working and an owned Iron source. Supplying only Mathematics correctly shows the engine's missing-Iron reason. Aircraft moving within the same resource tier retain their existing supply allocation.
