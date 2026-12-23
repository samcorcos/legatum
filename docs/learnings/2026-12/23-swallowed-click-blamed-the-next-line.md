# 2026-12-23: a swallowed click blamed the next line

The iPhone job that plays the web build on the native engine sometimes stopped at its 240 s limit, with the error on
"fight strip count 0" on turn 1, where nothing had fought. The test saw the opening film, then pressed its Skip. That
test blocks film downloads, so the film can give way to the people's introduction between the two steps. A Playwright
`click()` with no timeout waits as long as the test does, and `.catch(() => {})` hid its error when time ran out, so the
next line got the blame.

Use `skipOpeningFilm` (`app/e2e/turnActions.ts`) for a new game's opening. In general, a press on something that can
leave by itself needs its own short timeout, and an error is never swallowed without one.
