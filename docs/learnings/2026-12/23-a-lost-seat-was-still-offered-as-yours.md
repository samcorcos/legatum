# A lost online seat was still offered as yours (2026-12-23)

A guest's seat credential is stored twice: per tab (sessionStorage) and per device (localStorage, `keptSeat` in `app/src/remote.ts`). Being removed by the host cleared only the tab's copy, and `invalid_seat_credential` cleared neither. "Choose your seat" and the game list went on offering "Rejoin", and the host refused every time. After `invalid_seat_credential` the client also sent the dead credential again on every reconnect.

Both codes now clear both copies for a guest and stop the connection.

The iPhone had the same fault until 2026-12-24, and one more: a guest already in the game stayed on its board under "Invalid seat credential." Both codes now go through `lose_seat` (`crates/native/src/online/seat.rs`), which ends the game on that phone and forgets the seat. A new refusal that means the seat is gone belongs there too.

Two limits on the web:

- The device's copy goes only if it holds the same token, because another tab may have kept a newer seat.
- The host's own tab (room `''`) keeps its copy: it can reclaim its seat.
