# A view published for the native map needs its own handle, one per perspective (2026-12-22)

The native map draws either a game in `GAMES` (as `player_view` of a seat) or a view a session published
(`crate::online::publish_view`, the online games' table). It looks in `GAMES` first, so a view published under the
handle of a game in `GAMES` is never drawn: the map draws that game's fogged seat view instead. And it drops a published
view whose `me` is not the seat it was shown with (`map.rs::poll`), so changing whose eyes the view is anchored on
(`me` changes from 0 to 2) makes the map go blank rather than redraw.

The native observer (`crates/native/src/observer.rs`) owns its `Game` outside `GAMES`, publishes its view under a
handle from `next_handle()`, and takes a new handle for each new perspective (forgetting the old view and its fights);
the app shows the map again when the snapshot's `map` handle changes. The same rule blocks a cheap "Seen by" for an
eliminated online seat: its session publishes under one handle and reads `view.me` as the player.
