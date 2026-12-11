# Phone layout in real iOS WebKit: what a desktop-browser phone emulation misses

Date: 2026-12-11. Found by touring every screen in the iOS Simulator (iPhone SE 3rd gen, iPhone 16, iPhone 16 Pro Max) inside the Capacitor shell; the fixes are in `app/src/phoneWebkit.css`.

- **Fixed pixel offsets under a safe-area bar break.** `.seat-frame` sat at `top: 52px`, but the top bar is `52px + env(safe-area-inset-top)` on a phone, so the rule ran through the middle of the bar on an iPhone SE (20pt inset) and up in the status bar on notched iPhones. Position anything under the top bar from `--hud-height`, never from 52.
- **WebKit shows `:focus-visible` for a dialog's programmatic `.focus()` even after a real tap.** Every dialog that focuses its first button drew the accent ring, which reads as an error on a phone. On `(hover: none) and (pointer: coarse)` buttons, links, summaries, tabs and selects drop the outline; text fields keep theirs.
- **Pages that scroll as a whole scroll under the status bar.** With `viewport-fit=cover`, padding the top only helps at scroll 0. A fixed band the height of `env(safe-area-inset-top)` keeps the clock off the content; menus that scroll inside a frame fade their edges with a mask instead.
- **A sideways tab row must scroll its active tab into view**, or opening How to Play at a later chapter shows no selected tab at all.
- **Simulator screenshots can be stale.** `simctl io screenshot` once returned the boot logo mid-tour; retake before filing a bug from a single frame.
- Driving the app in the simulator: a QA-only script polling a local server lets a shell script click by label and read layout metrics. It needs `'unsafe-eval'` and the local origin in the CSP, so it lives only in a throwaway `www/` and never ships.
- The cloud container cannot run Playwright WebKit (its download hosts are blocked); real-engine checks run on the Mac.
