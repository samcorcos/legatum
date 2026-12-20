# The native engine for Lockdown Mode: numbers and gotchas

Date: 2026-12-20 (issue 2280)

**Measured cost of a turn** on one late-game save (turn 120, 8 empires, all AI), per turn:

| Engine | end_turn |
| --- | --- |
| Native Rust, 4 threads / 1 thread | 15 ms / 29 ms |
| V8 (Node) WebAssembly | ~82 ms |
| JavaScriptCore WebAssembly | ~143 ms |
| JavaScriptCore with `--useJIT=false` (Lockdown-like) | ~1,114 ms, plus ~643 ms to save |

The real app in WebKitGTK 2.52 with its compilers off took about 4 s a turn and 37–64 s for the first turn after
opening a game (with them on: 0.6–0.8 s, first turn 11.7 s). About 1.6 s of each slow turn was the main thread's own
`game_load` copy of the state. Chromium with only its JavaScript interpreter (WebAssembly still compiled) barely
slowed: the UI's JavaScript is not the bottleneck; its profile was canvas `drawImage`.

**Gotchas.**
- `wasm_bindgen::JsError::new` panics on native targets. `crates/wasm` exports return `BindErr` (`JsError` on
  `wasm32`, `String` natively), so a native caller gets the engine's message.
- Some `Game` methods are feature-gated (`seat_timings`): the native dispatcher only covers what the default build has.
- The page reaches the native engine through `window.prompt`, answered synchronously by a `WKUIDelegate` placed in
  front of Capacitor's. Capacitor's `CAPBridgeViewController.capacitorDidLoad()` runs after the web view exists and
  before it loads, the place to install it and the document-start user script that sets `window.legatumNativeEngine`.
- A browser test cannot point the page at a cross-origin engine server: the site's CSP `connect-src 'self'` blocks
  it. The e2e test answers a same-origin path with Playwright's `page.route`, which also serves synchronous XHR.
- The Linux `legatum-engine-stdio` binary speaks the same requests as the phone's library, so the whole web build can
  be played on the native engine in CI without a Mac.
