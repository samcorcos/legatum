# 2026-12-17: Waiting for the engagement queue must count the sprite-sheet hold

`useFightsPlaying()` (`app/src/celebrate/FightStrip.tsx`) is false while `anim.hold` is set, which is when the turn's
playback waits for its attack sprite sheets before it starts. That is right for the advisor, but anything that must come
after the fights (the turn's story cards, #2119) would start during the hold and then sit over the first fight. Use
`useStoryWaits()`, which also counts a held queue and ignores replays (a replay is asked for while the story may be up).

e2e gotcha: `await expect(locator).toHaveCount(0)` retries for up to 5 s, so inside a "while the strip is up" loop it
waits out a card that appears after the queue and the loop then checks a later state. Read the strip and the cards in one
`page.evaluate` instead.
