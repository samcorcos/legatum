# Where to build: the shared reason takes a subject, and "other" needs something to refer to

2026-12-24, from the reviews of #2961 and #2967 (issue #2650).

- A city row's reason has no subject ("Needs a Bank first") because the row names the city. Lowercased after "No city can build it now:" it read as a fragment. `sharedReason` in `app/src/whereToBuild.ts` gives it one: "they need a Bank first", "they need population 5 (each has 3)", and, for what counts the empire rather than a city, "you need Oil" or "you need 2 Banks (you have 1)". When only one city lacks the building, the line names that city instead (`24-where-to-build-one-city.md`).
- "No other city" is only clear when the reader stands in a city that has the building, and a hovercard has no such city. When some city has it and two or more lack it, the line is "The cities without it can't build it now", wherever it is shown.
- The technology card leaves out its own "Needs a Bank first." when it matches the Where to build line's reason (`WhereSummary.reason`), so a faction's renamed building that the two word differently just shows both, as before.
