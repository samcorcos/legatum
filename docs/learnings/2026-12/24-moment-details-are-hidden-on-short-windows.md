# A story card's detail lines are hidden on short windows and phones (2026-12-24)

A story card shows `Moment.details` only on windows over 700 px tall and over 960 px wide. `celebrate.css` hides it on shorter and narrower ones, and the phone's timed-moment strip draws only the title and one line (its gains, treaty terms or `effect`). The city-taken card kept "In resistance for N turns" there, so nobody at 1000x600 or on a phone saw it, and the unit test passed.

- A fact the player acts on goes in `effect`. Keep `details` for what can be missed.
- In a browser test, check it with `getByText(...)` and `toBeInViewport`. `toContainText` also passes on hidden text.
