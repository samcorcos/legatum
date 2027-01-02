# 2027-01-02: Province governors build border Walls and free Production boosters (#5371)

- Province governors now build unfinished base Walls (`!city.walls_complete()`) when a living, non-allied empire's remembered land (`tile_memory`) lies within 4 hexes: first (ahead of repairs) when at War with that neighbour, or at unfocused worth 11 at Peace.
- Tile improvement scoring and the new free-acceleration lookahead use the city's real yield gain and real governed build rate (accounting for `CITY_MIN_PRODUCTION`, governor boost, and Byzantium's capital share). When a Production booster plus the target build finishes no later than the target alone (outside Egypt's Nile and outside Walls under attack), the governor builds the booster first.
- `CityDetail::governor_next` previews the active building or tile improvement as finished, and `CityDetail::governor_walls_neighbour` carries the border neighbour when the governor picked Walls.
