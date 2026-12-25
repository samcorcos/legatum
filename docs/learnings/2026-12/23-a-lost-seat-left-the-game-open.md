## 2026-12-23: A guest whose seat was lost during a game stayed on a board they couldn't play

`invalid_seat_credential` can arrive in a running game: a guest reconnects after the host opened their seat, or reloaded their tab, which resumes the game from its save with new credentials. The store sent the player to the Join screen only when no game was on screen, so a guest kept a playable-looking board under a red notice that covered the banner's only button.

A guest can't reclaim a seat, so the store now treats the code like `removed` for them and shows Choose your seat. The host's own tab stays in the game, where the banner offers Reclaim my seat, and gets no second notice (`error` listener in `app/src/store.ts`).
