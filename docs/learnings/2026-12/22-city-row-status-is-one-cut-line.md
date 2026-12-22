# The phone's city row status is one line, cut with an ellipsis (2026-12-22, #2417)

`.m-ldoing` in the phone Cities list holds "build · status" beside the city's name on one line. A few more letters are enough to lose the end.

- Measured on `p892-race-panel-t203`: at 390 px "Waits for the tomb" fits on 7 of 8 rows, and "Waits for the Royal Tomb" on 3 of 8. "starts at turn end" already loses its end on the longest build. "starts when you end the turn" is longer still, so the short words stay.
- "Makes nothing" was tried for "No output" and dropped: beside a build's name it reads as the building being useless. Beside a city's name it is untrue for a city that only lacks Production, which still makes Food and Gold (a city resisting after capture does make nothing, `economy.rs::yields_base`).
- Before rewording a status there, measure `scrollWidth > clientWidth` on every row at 320 and 390 px.
