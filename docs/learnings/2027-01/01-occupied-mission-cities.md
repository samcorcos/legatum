# Which cities can begin a mission (2027-01-01, #5250)

A city can have a blocker and still show the work for a mission. Stopping a different mission this turn may free that city. The picker uses the work shown to decide when to check again against planned orders.

Occupation lasts through planning. An occupied city used to show both the occupation blocker and the work, so the picker could offer a city the engine refused. When testing whether a turn must wait for a mission, check the picker and the engine with the only suitable city occupied.
