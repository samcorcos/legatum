# A story card's detail lines are hidden on short windows and phones (2026-12-24)

`Moment.details` shows only on desktop windows over 700 px tall. `celebrate.css` hides it on shorter and narrower ones, and the phone strip draws only the title and `effect`. The city-taken card kept "In resistance for N turns" there, so nobody at 1000x600 or on a phone saw it, and the unit test passed.

- A fact the player acts on goes in `effect`. Keep `details` for what can be missed.
- In a browser test, check it with `getByText(...)` and `toBeInViewport`. `toContainText` also passes on hidden text.
