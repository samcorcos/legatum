## 2026-12-24: A host's refused seat leaves the connection at "reconnecting"

- When the host's own seat is refused (`invalid_seat_credential`), the socket stays open and `NetState.conn` stays `connecting` or `reconnecting`, because only a synced view sets `open`. Waiting does not help: the host has to reclaim the seat.
- So the top bar said "Reconnecting" and End Turn promised "You can end the turn once it is back", under a banner saying the seat was gone.
- Read the connection's words from `connectionWords.ts`, which checks `credentialRejected` before `conn`. Code that shows `conn` on its own repeats the mistake.
