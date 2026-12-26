## 2026-12-25: While a turn plays, the map needs a board of its own

- The page held units back until their event played, but drew towns, walls, fields and roads from the new view at once: a city stood taken before its siege was fought. `app/src/map/playedBoard.ts` now makes each stage from the seat's view before the turn, its view after and its own events, and from nothing else.
- Sight is the new view's from the first frame. Holding back the old sight would show land as in sight that no longer is.
- The leak check has to know the old view, because a town may still be one that view listed: `leaks(view, method, args, before)`.
- Send a packet only when its content changed, or every stage costs as much as a new turn.
- A border claim is held until its animation shows it, and the trees that make room for the line have to wait with it.
