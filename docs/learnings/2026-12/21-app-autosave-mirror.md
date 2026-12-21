# The classic screens' autosaves reach the iPhone app by postMessage, not the engine's prompt bridge

2026-12-21, native client PR 6.

- The engine bridge (`prompt("legatum-engine:" + json)`) is synchronous and runs on the main thread: fine for
  engine calls, but an autosave is up to megabytes and the page does not need an answer. A WebKit message handler
  (`window.webkit.messageHandlers.legatumAutosave.postMessage(record)`) is asynchronous, and the app writes the file
  on a queue of its own, so the web's turn never waits on the copy.
- `WKUserContentController.add(_:name:)` raises an Objective-C exception (a crash) if the name is already there:
  remove the name first when installing.
- Only the iPhone app registers the handler, so the same web code is a no-op on the website, the desktop app and
  Safari. The app's vitest environment is `node`: stub `window` with `vi.stubGlobal`, not by assigning to it.
- The app's store keeps the game before the newest one, because the native and classic screens can each hold a
  game: dropping "every other campaign", as the web's single-game store does, would let one side delete the other's.
