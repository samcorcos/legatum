# An Alliance costs both sides the cities of the smaller empire

Each empire in an Alliance pays 1 Gold a turn for each city of the smallest living empire on either side (#4752), and never less than 1. It paid for its own cities before. `diplomacy::upkeep_between` gives the price from the state and `PlayerView::treaty_upkeep` the same number from public facts, with the new `PlayerPublic::occupied_cities`. Occupied cities still don't count, and the waiver at War with a team close to winning is unchanged. `DiplomaticAction::upkeep` is 0 for an empire not met. The save shape does not change.
