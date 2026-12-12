# Locking paid factions changes the Random draw only for human seats

Paid factions (#1589) restrict which factions a human seat's Random may draw (`resolveFactions` in `app/src/lobby.ts`), while AI seats may still be given any faction by hand; Random excludes Beta factions for every seat.

- The old draw spliced the chosen faction out of the unused pool with `pool.splice(pool.indexOf(f), 1)`, guarded only by `pool.length`. Once a seat can draw from a filtered pool, the chosen faction may not be in the shared pool, and `indexOf` returns -1, which would silently remove the pool's last faction. The splice now checks the index first.
- With everything owned (the default, `OWN_EVERYTHING`), the filtered pools equal the old ones, so every seed draws exactly as before (`purchases.test.ts` checks seeds 1-20).
- Online rooms resolve factions in Rust (`crates/wasm/src/host/staging.rs`, `FactionChoice::resolve`), not in `lobby.ts`. The lock must be mirrored there before paid factions are switched on for online games.
- `typecheck:strict-ui` (noUncheckedIndexedAccess) runs in CI's app-build but not in plain `tsc --noEmit -p app`; run `npm run typecheck:strict-ui` before pushing UI changes.
