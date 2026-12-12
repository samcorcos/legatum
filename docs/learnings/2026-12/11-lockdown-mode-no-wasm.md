# Lockdown Mode switches WebAssembly off

Date: 2026-12-11

On an iPhone with Lockdown Mode on, `WebAssembly` is undefined in Safari and in WKWebView app shells, so the engine fails with `ReferenceError: Can't find variable: WebAssembly`. The shell cannot override it; only the player can exclude the app or site (Settings > Privacy & Security > Lockdown Mode > Configure Web Browsing). Some iOS versions kept blocking WebAssembly even for excluded apps (WebKit bug 273824). The engine crash card detects a missing `WebAssembly` and says so instead of blaming the connection: on 2026-12-11 it told players to turn Lockdown Mode off; since PR #1695 it states the symptom ("This browser cannot run the game") and, on Apple WebKit only, offers the site-only exception with its cost. See `11-lockdown-mode-slow-engine.md`.
