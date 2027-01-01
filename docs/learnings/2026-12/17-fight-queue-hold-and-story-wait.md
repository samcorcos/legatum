# 2026-12-17: Story cards wait for the engagement queue, but not for a replay

Anything that must come after the fights (the turn's story cards, #2119) uses `useStoryWaits()`
(`app/src/celebrate/FightStrip.tsx`), which ignores replays: counting one would restart the turn's story from its first
card. A replay uses `useReplayPlaying()` instead, which hides the timed card that is up and brings it back. (The wait for
sprite sheets that this entry first described was removed on 2027-01-01, #4843.)

e2e gotcha: `await expect(locator).toHaveCount(0)` retries for up to 5 s, so inside a "while the strip is up" loop it
waits out a card that appears after the queue and the loop then checks a later state. Read the strip and the cards in one
`page.evaluate` instead.

Two more from the re-review: a hook that hides a card during playback must work out "still playing" in the render a new
`anim` arrives, not in an effect, or a card that stays mounted between turns shows for a moment on last turn's answer
(the Losses card did, and spent its camera glide then). And `useFightsPlaying` keys "over" by the `anim` object, not the
queue: a playback restarted on the same plan (as the e2e does) would otherwise count as already over.
