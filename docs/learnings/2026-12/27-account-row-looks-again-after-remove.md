# 2026-12-27: The Account page's "not synced" row looks again after a × itself

`useUnsyncedGame` (`app/src/platform/accountFlow.ts`) finds the game on this device that no account has. It only
looks again while syncing works, so that a failed Sync keeps its button. But a × can succeed while syncing still
reads as failed (another game's upload is waiting), and it changes which game is in no account. So `removeSave`
looks again itself. Any new action that changes a game's owner must do the same, not wait for the sync state (#2441).
