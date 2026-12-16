# Web Speech "network" errors are transient, not fatal

2026-12-16, #1985.

Live game feedback treated the Web Speech API's `network` error as fatal, so one short blip in Chrome's speech service (it runs on Google's servers) stopped narration until the player clicked Retry. In a playtest the pill sat on "Speech service offline" unnoticed, and an unknown stretch of feedback was lost.

A voice feature that runs in the background while the player looks at something else must recover on its own from anything that isn't theirs to fix: retry `network` with backoff for as long as it's on, stop immediately for permission, microphone or unsupported-language errors, and after three consecutive other restart failures, and say since when it has been down, so a gap is visible afterwards. Count the service as back only once a recognizer holds for a few seconds or returns a result: Chrome can fire `start` and then fail at once.

Related: hiding the tab paused listening but showing it again didn't resume it. A pause the app made on its own should be undone on its own; only a pause the player chose should wait for them.

Separately, the desktop Notion app offers "Start transcribing" whenever any app turns on the microphone. That prompt is Notion's, not Legatum's.

Once recovery is automatic, the player's controls must still beat it: keep Pause on screen during an outage (a manual Retry button there both hid Pause and was redundant), and don't start the mic in a tab that is already hidden when the feature mounts; the visibility listener only sees changes, not the starting state.
