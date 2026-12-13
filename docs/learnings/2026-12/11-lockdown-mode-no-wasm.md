# Lockdown Mode switches WebAssembly off

Date: 2026-12-11

On an iPhone with Lockdown Mode on, `WebAssembly` is undefined in Safari and in WKWebView app shells, so the engine fails with `ReferenceError: Can't find variable: WebAssembly`. The shell cannot override it; only the player can exclude the app or site (Settings > Privacy & Security > Lockdown Mode > Configure Web Browsing). Some iOS versions kept blocking WebAssembly even for excluded apps (WebKit bug 273824). The engine crash card now detects a missing `WebAssembly` and names the setting instead of blaming the connection.
