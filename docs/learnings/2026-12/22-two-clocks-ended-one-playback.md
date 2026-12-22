# 2026-12-22: two clocks ended the same fight playback

`losses.spec.ts`, "the story card waits for the fights", failed now and then (issue 2462). The story waited on a
`setTimeout` for the end of the fights; the strip that names each fight watched the same end from its own
`requestAnimationFrame` loop. When the timer ran first, the story card came in with the strip still up until the next
frame. In a browser at 1440x900 that was 6 of 12 playbacks, about 20 ms each; none of 12 after the fix.

The end of the fights is now one shared value in `app/src/celebrate/FightStrip.tsx`, read by the strip, the story, the
alarms and the advisor. When one thing must leave as another arrives, let both read the same value; two clocks set to
the same moment still go off apart. A test that looks once at a time will catch the gap only sometimes, so test it with
the frame loop stopped.
