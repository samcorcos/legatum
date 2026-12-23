# Tapping twice found three holes in the native Production page

*2026-12-23, reviews of #2784*

- `game.busy` is not set by `send`, so `.disabled(game.busy)` guards nothing on a request that changes the plan. The second tap of a double tap queued the build twice, moved another build up, or landed on End turn, which lies under the button that closed the page.
- Now: `queue_build` counts only while that build is open, moves and removals name the item they saw (`production_page.rs`). The tap that reaches End turn is an app-wide problem, not this page's: its guard, `game.isSettling`, is a change of its own (`claude/native-tap-guard`), not on master when this was written.
- The core refuses a whole queue when its first build can’t start, or when any later one can’t be built. A page that checks only the build being added offers buttons that do nothing: `Ctx::fits` checks the queue that would result, and a test compares it with the core in every city of the checked-in saves, idle, busy and waiting.
