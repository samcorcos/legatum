# Limiting the Random draw changes it only for human seats

A lobby can limit which factions a human seat's Random may draw (`resolveFactions` in `app/src/lobby.ts`, `app/src/access.ts`), while AI seats may still be given any faction by hand; Random excludes Beta factions for every seat.

- The old draw spliced the chosen faction out of the unused pool with `pool.splice(pool.indexOf(f), 1)`, guarded only by `pool.length`. Once a seat can draw from a filtered pool, the chosen faction may not be in the shared pool, and `indexOf` returns -1, which would silently remove the pool's last faction. The splice now checks the index first.
- With every faction open (`EVERYTHING`), the filtered pools equal the old ones, so every seed draws exactly as before (`access.test.ts` checks seeds 1-20).
- Online rooms draw in Rust (`crates/wasm/src/host/staging.rs`, `Room::setup`), not in `lobby.ts`. The host sends the limit as `human_factions`, and a test holds the room's draw equal to the lobby's.
- `typecheck:strict-ui` (noUncheckedIndexedAccess) runs in CI's app-build but not in plain `tsc --noEmit -p app`; run `npm run typecheck:strict-ui` before pushing UI changes.
