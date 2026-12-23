# A lost online seat was still offered as yours (2026-12-23)

A guest's seat credential is stored twice: per tab (sessionStorage) and per device (localStorage, `keptSeat` in `app/src/remote.ts`). Being removed by the host cleared only the tab's copy, and `invalid_seat_credential` cleared neither. "Choose your seat" and the game list went on offering "Rejoin", and the host refused every time. After `invalid_seat_credential` the client also sent the dead credential again on every reconnect.

Both codes now clear both copies for a guest and stop the connection. The iPhone still keeps its device copy after `invalid_seat_credential`: `crates/native/src/online.rs` clears `kept` only on `removed`. Two limits on the web:

- The device's copy goes only if it holds the same token, because another tab may have kept a newer seat.
- The host's own tab (room `''`) keeps its copy: it can reclaim its seat.
