# An absent online player's seat is played by a brain the host keeps, not by changing the seat

When a player dropped out of an online game, the host resolved the turn with whatever that seat had queued, usually nothing, so the empire stood still for the whole absence (issue #940).

What works: the host asks a Hard brain for the seat's orders at resolution, only when the seat's player dropped out (`Seat::away`), it is alive and it has nothing queued (`Game::stand_in`, `Session::stand_in_orders`). The brain plans from the seat's own view, has its own seed and lives in the `Session` beside the coach's shadow brains, so the game's RNG, the setup (`is_human` stays true) and the save are untouched and no rules version changes. It is dropped when the player rejoins.

Lessons:

- `Seat::joined` cannot stand for "a player dropped out": Remove player also marks the seat joined so it never blocks the turn, and a resumed game starts with every seat joined. The first build read `joined`, and the host was told "a Hard AI plays India until Alice rejoins" about a player it had just removed. The stand-in has its own flag, set only when a seat's connection drops and cleared by Remove and Open seat.
- Do not flip the seat to an AI player in the setup to get this: that changes the save, the seat list and who may rejoin.
- A host test that used a disconnect as a way to "end the turn with no orders" now gets the stand-in's orders; such a test keeps both seats connected instead.
- Two host saves of the same game are never byte-equal (the seat credentials are random), so a determinism test compares the parsed states.

Review of PR 960 (2026-12-10) added two limits. The stand-in's diplomacy is dropped (`session.rs::stand_in_may_order`: war, broken treaties, coalition pledges, treaty proposals, answers and withdrawals), because an absence can last hours and the player would come back bound by them. And the recording lists the turns and seats it played (`Recording::stand_ins`), because the seat stays `human` in the metadata and recorded human games feed AI analysis; `tools/games/analyse_games.py` says so in the facts sheet.
