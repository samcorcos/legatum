# A download can't tell a pressed Sign out from an expired session (2026-12-24)

Signing out clears the session, and so does a 401. `resumeCloudSave` (`cloudResume.ts`) sees only that the session is gone,
so a game still downloading when the player pressed Sign out later put "You were signed out. Sign in again…" on the
sign-in page. Only the screen knows which it was: `useAccountFlow` now forgets the game it is opening when Sign out is
pressed or the account is deleted, and drops that late answer. An expired session still says why.
