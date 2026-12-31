# Draw every screen from both views to find what a filter changes (2026-12-31)

#4185 stops sending an online guest the facts of empires it has not met. Reading the code for what the screens use missed three things that a comparison found at once (`app/src/unmetGuest.wasm.test.tsx`): it opens the same save in two online rooms, one with the seat on a guest's connection and one with it on the host's own, and compares the drawn panels, report lines and 3D map uploads.

- An empire's colour depends on every people in the game (`colorFactions`), and so does the "· AI 6" after its name. A placeholder people for an unmet empire changed the colour of a met one.
- The War plate, the map and the Rivals row of a queued War show an unmet empire's army points, era, Gold, cities and Science.
- An AI's level is printed only when the levels differ, so a placeholder level made every level appear.

A placeholder in a required field takes part in every rule that looks at all players. Check those rules, not only the ones that read the field for that player.

What the comparison cannot find is a fact that is sent and never drawn, or drawn as "an unknown empire". The review found those by reading: a leader by 1 VP counted as the coalition's target, news kept the seat of a team's member, and the name of a player called "Gold" was replaced in "Needs 100 Gold". For those, change the hidden fact in a test and check that what is sent stays the same. Also check that the thing compared exists: `advisorOrders` gives null without the engine loaded, and null equals null.
