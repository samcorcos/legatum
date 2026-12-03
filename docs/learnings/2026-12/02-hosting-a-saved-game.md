## 2026-12-02: Hosting a saved game is a new game

- Hosting a save file online kept the file's recording id and marked every seat joined. The turn timer and the host's Ready resolved turns before guests had connected, and the recordings went out under the old game's id. (The protocol game id was already fresh: `Game::from_session` makes one.)
- `open_guest_seats` now forks the history (a new recording id, the file as parent), drops pending recordings for the file's id, and marks every opened seat not joined. The game waits for each guest's first join, as a new game does.
- Waiting needs a way out: the host can Remove an open seat a guest never takes, which closes it so it no longer holds up the turn.
