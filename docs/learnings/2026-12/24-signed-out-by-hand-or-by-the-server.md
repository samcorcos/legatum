# A download can't tell a pressed Sign out from an expired session (2026-12-24)

Signing out clears the session, and so does a 401, so a game still downloading when the player pressed Sign out later
put "You were signed out. Sign in again…" on screen. `accounts.ts` now remembers who ended the session
(`playerSignedOut`), and `resumeCloudSave` passes it on as `signedOut: 'player' | 'server'`. The title screen says nothing
for `player`. The Account page drops the late answer itself (`opening` in `useAccountFlow`), which also covers a second
game opened meanwhile. An expired session still says why.

Compare the session itself, not whether there is one: a player who signs out and in again before the download ends has a
new session, and "is anyone signed in?" then reads the dropped download as a failed one.
