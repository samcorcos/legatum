## 2026-12-31: Counting an online host's turn

- The host's tab writes the game's record as the turn resolves, before its own screen gets the new turn. `BrowserHost.pump` asks for the host's counts in that gap (`take_resolved_turn`), so they reach the checkpoint and the last turn with no change to the online protocol. Counts added when the new view arrives would miss both.
- An online host sends new views within a turn (a teammate's diplomacy, for example). Anything kept per view, as the turn counts are, has to be handed on (`continueWorkload`).
- The online play clock runs for the whole game and is never reset, so a turn's active seconds are a difference (`takeOnlineTurnSeconds`).
