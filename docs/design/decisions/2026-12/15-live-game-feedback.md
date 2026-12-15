# Live game feedback replaces Coach questions

**Date:** 2026-12-15

**Decision:** The in-game Coach questions (the "why did you do that?" card and its Rust `why_review` path) are removed. In their place, a player can opt in to Live game feedback: the browser's speech service turns what they say during play into text, tagged with the turn and what they were looking at, and the text is uploaded with the game record for review. It is off by default. The privacy note ("in Chrome, audio goes to Google; Legatum uploads only the text; nearby voices can be picked up") is shown when it is turned on, from the lobby or the in-game menu. It runs only in local desktop games (not phones, not online games). Notes stay on this device's autosaves and the upload, never in a downloaded save file.

**Why:** Coach questions interrupted play and were rarely answered. Spoken feedback costs the player nothing in the moment and captures why they made a move, which is what AI and design review need. The design review on #1888 accepted it with the disclosure, opt-in and upload-only conditions.

**Supersedes:** The Coach questions option and the "Hard plus 'why did you do that?'" training direction.

**Issue/PR:** #1888, #1889 (server), #1893 (client), #1912 (dead Rust removal)
