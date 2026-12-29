# The city yields cache must include every state that changes yields

29 December 2026, #4041. With Limited wars on, a city annexed at Peace kept paying nothing: its owner did not change (the occupier already held it), so the yields cache returned the occupied city's zero. `CityKey` now includes `occupied`. When a rule makes yields depend on new state, add that state to the key and test the change with the cache warm.
