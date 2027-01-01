# Three browser tests broke because the game around them changed (2027-01-01)

On 1 January the full browser run passed these tests on `375814209b` and failed them on `b9e609354f`, every time and not by chance. The game was right in all three. Refs #5119, #5256, #5265.

- **A saved position can become busy.** The Peace advice tests play a saved game on until the AI's plan wants Peace. A change to the AI or to sieges moves that turn. After #5230 the chosen turns opened with a rival's offer and with "Biel is about to fall", which rightly come before advice. Closing them only brings up the next urgent card. The search now skips a turn where an offer waits or one of the seat's cities was hit, so a later AI change finds another quiet turn or says that there is none.
- **A made-up city must not be half-built by accident.** The Alpine Redoubt test removed the city's buildings but left its Walls level. Since #5230 that means unfinished Walls, which quote only the Production still to pay: 1, not 120. Clear `wallsLevel` with `buildings`.
- **A card that finds more room stops folding.** Since #5235 the advisor's card can move sideways off a panel at its usual height. In a 720x900 window the whole card now fits on clear map, so it has no "Why?" button. Taking out that one line made the old test pass again.
