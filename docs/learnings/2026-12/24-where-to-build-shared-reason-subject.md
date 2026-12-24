# Where to build: the shared reason takes a subject, and "other" depends on where you opened it

2026-12-24, from the reviews of #2961 (issue #2650).

- A city row's reason has no subject ("Needs a Bank first") because the row names the city. Lowercased after "No city can build it now:" it read as a fragment. `sharedReason` in `app/src/whereToBuild.ts` gives it one: "they need a Bank first", "they need population 5 (each has 3)", and "you need 2 Bank buildings (you have 1)" for the one reason that counts the empire, not the city.
- "No other city" is only clear when the reader stands in a city that has the building. `whereSummary` gets `here`; from a city without the building the line is "No city without one can build it now".
- The technology card left out its own "Needs a Bank first." by comparing text with the Where to build line's ending, so a faction's renamed building that the two word differently just shows both, as before.
