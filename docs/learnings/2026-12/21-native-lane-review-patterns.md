# Native lanes keep failing the same page-kit rules (2026-12-21)

Seven parallel native iPhone lanes (#2352, #2354, #2355, #2359, #2360, #2362, #2363) each failed their first UI review. The causes were mostly the same handful of native page-kit rules, not lane-specific bugs:

- **No filled dock button.** A page with `showsDock: false`, or a dock holding only text. Every native page has a filled button bottom right ("Back to the map" when nothing else waits).
- **Two haptics per tap.** A `Feel.commit()`/`select()` called before a `game.*` request that changes orders. `NativeGame.send` already runs `Feel.after`, which fires the haptic when `orders` change.
- **Success on the refusal channel.** `snapshot.notice` is red and buzzes a warning; a success set there reads as a failure.
- **Labels cut off at 320 pt.** Dock pairs and tap-twice labels were never checked with the longest label (288 pt usable).
- **Queued orders with no trace or cancel.** Air strikes, campaigns, Sparta's retirement, Declare War.
- **Stacked bottom surfaces.** An offer drawn above a tray, which breaks the clear-map floors.
- **Text a control promises but the tap doesn't queue.** "Declare War and attack" when War started next turn.

**Why:** the rules live in `legatum-ui`, but lane briefs named them only in general terms. Each lane was also cut before the rules from the previous review (#2349) existed. Linux can't compile or render Swift, so nothing catches them before a reviewer reads the code.

**How to apply:** a native lane brief lists these rules explicitly as acceptance checks. When a review adds a kit rule, send it to every open native lane at once, not only to the one reviewed. A grep-level check (`showsDock: false`; `Feel.` on the line before `game.`; `notice =` in a success path) would catch the first three without a Mac.
