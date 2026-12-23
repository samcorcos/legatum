# A queue the page offers must be checked as a whole

*2026-12-23, reviews of #2784. Why a second tap got through at all: `23-busy-never-stops-a-second-native-tap.md`.*

- A second tap queued the build twice or moved another one up. `queue_build` counts only while that build is open; moves and removals name the item they saw (`production_page.rs`).
- The core refuses a whole queue when its first build can’t start, or when any later one can’t be built. A page that checks only the build being added offers buttons that do nothing: `Ctx::fits` checks the queue that would result, and a test compares it with the core in every city of the checked-in saves, idle, busy and waiting.
