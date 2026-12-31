# No War from inside (#4136)

You can't declare War, accept a call to arms, join a coalition's launch or sign an Alliance that starts a War while your team has units in the territory of an empire that War is with. Before, an army could walk in under Open Borders or an Alliance and start the War beside a city.

A unit whose tile the borders grew over doesn't count until it moves: `DiplomacyState::grown_over`, omitted when empty. A unit in an allied city can be disbanded there.
