# Lobby team presets removed again (2026-12-05)

- The lobby's Preset row (Free-for-all / Teams / Co-op, #864) only bulk-rewrote the per-seat Team pickers, the redundancy the legatum-ui rule "No game-type preset bar" already rejected. It is gone, with `applyPreset`, `PresetId` and `Lobby.preset` (app-side state only: never in `GameSetup`, saves or the hosted room config, so no rules or format change).
- `newLobby` builds the starting free-for-all directly (`freeForAll` in `app/src/lobby.ts`). Tests that used the Teams or Co-op preset as a fixture now set teams by hand (`fourTeams` / `coop` helpers in `lobby.test.ts`).
- Gotcha: a removed control's rule must be put back in the UI skill in the same change, or the next agent reads the "added" line and rebuilds it.
