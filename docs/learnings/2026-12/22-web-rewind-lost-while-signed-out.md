# 2026-12-22: a rewind made while signed out was lost to cloud saves (web)

Issue 2414. "Load an earlier turn" needs two things to reach the server: the rewind flag, and the server revision
the player went back from. The web client (`app/src/platform/accounts.ts`) lost both when nobody was signed in:

- `uploadCloudSave` returned before writing the pending marker, so sign-in sent the turn as an ordinary one and the
  server refused it (409 `stale` or `conflict`). A rewind is now noted for the campaign's owner whoever is signed in.
- The base revision came from the newest synced turn **at or below** the turn sent. After going back that turn is on
  the abandoned line. This also hit a signed-in player who went back from the title after a reload. A rewind now
  leaves the device's newest synced turn.
- A `stale` 409 for the newest turn read as "Synced". The server cannot say whether its later turn holds this
  device's progress, so the turn now stays pending ("Offline").

Ordinary signed-out turns get no marker on purpose: `syncAfterSignIn` already sends the newest one, and a marker
whose game was then pruned by a new game can never be sent, which would leave the status on "Offline".
A rewind marker still has that limit: go back while signed out, start another game, and the status stays "Offline".
