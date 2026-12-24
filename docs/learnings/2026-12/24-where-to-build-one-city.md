# Where to build: whose shortage it is, and a list that only repeats its line

2026-12-24, from the reviews of #2967 (issue #2650).

- Oil and the count of a building belong to the empire, not to a city, so the shared reason says "you need Oil" and "you need 2 Banks (you have 1)". A missing building or population belongs to the city: "they need a Library first".
- When one city lacks the building, the line is about that city: "Chur can't build it now: it needs a Library first", or "This city can't" in its own panel.
- `whereSummary` returns the shared reason in a row's words (`reason`). Compare with that, not with the end of the sentence: the technology card did, and "it needs" would have broken the match without a type error.
- `saysEveryRow` is true when every city has that one reason, or when the line names the only city without the building and gives its reason. The hovercard's rows are then left out. The technology's City forecasts go whenever no city can build the item, even for different reasons, because "Compare all cities" above lists them. The list with buttons stays, because a city can still queue behind another build.
