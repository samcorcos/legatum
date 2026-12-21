# Autosave works in the iPhone app with Lockdown Mode on

Date: 2026-12-20

With Lockdown on, the maintainer started a game in the TestFlight build (native engine), force-quit the app and
pressed Continue: the game came back. So the web view's IndexedDB, where autosaves live, works under Lockdown in
the app (Lockdown stops JIT and WebAssembly, not storage). The native client (`plans/native-client.md`) keeps its
saves readable across the move off the web view, so this path must keep working until the native app replaces it.
