# Pictures of the native screens: what the iOS Simulator needs (2026-12-21)

PR #2383, issue 2374. `mobile/ios/screens/run.sh` photographs the SwiftUI pages.

- **The map crashed every game in the Simulator.** When wgpu 31 opens a Metal device it tries out indirect command buffers
  (`wgpu_hal::metal::icb_probe`), and the Simulator's Metal driver asserts and aborts the app instead of refusing. The tour
  app replaces that one Metal method with one that answers nil, which wgpu takes for "not supported". Dead end:
  `InstanceFlags::STRICT_WEBGPU_COMPLIANCE` also skips the probe, but then wgpu finds no adapter in the Simulator.
- **wgpu's default limits are refused there too**: "Limit 'max_inter_stage_shader_variables' value 16 is better than allowed
  15". By wgpu-hal's table every chip before the A11 gives 15, so an iPhone 6s or 7, which iOS 15 still runs on, would have
  got no map either (read in the source, not tried on such a phone). `crates/native/src/map.rs` now asks only for what the
  renderer's headless tests ask.
- **Read the crash report.** An app that crashes in the Simulator is a process of the Mac: `simctl launch` prints its pid
  (`kill -0` tells at once that it is gone) and the report is in `~/Library/Logs/DiagnosticReports/<app>*.ips`.
- **`sips --cropOffset 0 0` crops the middle, not the top left.** It made every 320 pt picture look shifted by half the
  difference in size, which was blamed on iOS 26 and on three ways of laying the page out, all of them right.
- **The map shows flat colours first.** Its paintings load on another thread, and nothing tells the app when they are in.
  Two seconds was too short on GitHub's runners; the tour waits 15 on a page that shows the map.
- **No Xcode project is needed.** Compiling the package's Swift files and the tour's own in one `swiftc` call gives the tour
  the package's internals, so the shipped app needs no test hook.
- **A simulator's first start takes about 3 minutes** on GitHub's Mac runners, and can swamp a busy Mac. Keep the devices,
  share them, and start one at a time.
- **`LEGATUM_ENGINE_LIB` skips building the engine** when a built one is at hand, as in the CI job.
- **Missing art draws nothing and says nothing.** The tour first carried `terrain` without `wonders`, and no picture
  showed it, as the map used to open too far out to draw natural wonders until you zoomed in. `mobile/ios/screens/art.sh` now lays out all of it, a
  test paints the map from that, and the page `map-near` shows Ha Long Bay (at 390 pt only).
- **Two jobs that fetch a branch by its name can get two commits.** A push landed between them, the Swift expected a field
  the older engine did not send, and the page said "The game stopped working." (run 50944900899). The first job now looks
  the commit up, and both jobs merge that one.
