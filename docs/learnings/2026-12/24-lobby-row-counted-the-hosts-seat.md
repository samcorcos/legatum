# The game list counted the host's own seat as open (2026-12-24)

A seat with no `token` is not always open: `game_take` refuses seat 0 to every guest, token or not. `Host::summary`
counted it anyway, so a game started without a room showed one open seat too many in the game list until the host's own
tab had taken its seat. Anything that counts or offers seats must leave out seat 0, as Choose your seat already does.
