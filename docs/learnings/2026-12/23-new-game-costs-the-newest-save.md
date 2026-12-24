# A new game on the iPhone costs the newest save, not the one the store deletes

*2026-12-23, #2796.*

- The store keeps two games' turns, so a new game deletes the files of the older one (one with unsent turns keeps its newest). That game was already out of reach: the title opens only the newest, and the Account page only synced ones (or ones with Sync). What a new game takes from the player is the game Continue names.
- So Start game asks about the newest save (`NativeGame.lostToNewGame`), as the web does. Unlike the web, it asks nothing when that game is over (`SaveMeta::finished`), or is a one-human game the Account page can open again (`strands` is empty). A save made before `finished` existed, or by the classic screens, counts as unfinished: it asks.
