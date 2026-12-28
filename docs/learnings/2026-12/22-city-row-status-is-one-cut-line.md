# Let long city statuses wrap on phones (2026-12-22, #2417)

The phone Cities list used to cut off the reason a build was waiting. Since #3803, `.m-ldoing` wraps beside the city name so the row can say "Waits for the Royal Tomb" in full.

- In `p892-race-panel-t203` at 320 px, "Upgrade Alpine Redoubt · starts at turn end" needs 269 px on one line but has only 201 px. It fits on two lines, with the city figures below.
- "Makes nothing" was tried for "No output" and dropped: beside a build's name it reads as the building being useless. Beside a city's name it is untrue for a city that only lacks Production, which still makes Food and Gold (a city resisting after capture does make nothing, `economy.rs::yields_base`).
- The Cities test in `app/e2e/phone-tile-aim.spec.ts` checks every status for horizontal and vertical overflow at 320 and 390 px.
