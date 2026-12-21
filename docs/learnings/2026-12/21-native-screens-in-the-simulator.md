# Pictures of the native screens: what the iOS Simulator needs (2026-12-21)

PR #2383, issue 2374. `mobile/ios/screens/run.sh` photographs the SwiftUI pages.

- **The map did not start in the Simulator**, so the app left for the classic screens. `request_device` with wgpu's default
  limits asks for more than the Simulator's Metal offers (Apple's lowest GPU family). `crates/native/src/map.rs` now asks
  only for what the renderer's headless tests ask, and logs the refusal instead of dropping it.
- **A `UIWindow` smaller than the screen is not a small phone.** On iOS 26 the window was drawn shifted up and left by half
  the difference. A child view controller in the corner of a full-size window is used instead.
- **No Xcode project is needed.** Compiling the package's Swift files and the tour's own in one `swiftc` call gives the tour
  the package's internals, so the shipped app needs no test hook.
- **A simulator's first boot can swamp a busy Mac** (minutes at a load in the hundreds). Keep the devices, share them, and
  boot one at a time.
- **The engine always rebuilds:** `crates/wasm/build.rs` watches the branch's ref file, which a worktree does not have, so
  cargo reruns it every time. `LEGATUM_ENGINE_LIB` skips it.
