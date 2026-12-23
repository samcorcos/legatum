# A lost online seat was still offered as yours (2026-12-23)

A guest's seat credential is stored twice: per tab (sessionStorage) and per device (localStorage, `keptSeat` in `app/src/remote.ts`). Being removed by the host cleared only the tab's copy, and `invalid_seat_credential` cleared neither. "Choose your seat" and the game list went on offering "Rejoin", and the host refused every time. The client also kept reconnecting with the dead credential.

Both codes now clear both copies for a guest and stop the connection, as the iPhone's `crates/native/src/online/seat.rs` already did for the credential. Two limits:

- The device's copy goes only if it holds the same token, because another tab may have kept a newer seat.
- The host's own tab (room `''`) keeps its copy: it can reclaim its seat.
