# The iPhone build's wait was the Rust build, run late and from scratch (2026-12-21)

On the native-client pull requests, "Build the app (unsigned)" finished about 36 minutes after a push:
`web` 12 min, then `native-engine` (Linux, 5 min), then the Mac job, whose "Build the native engine for iPhones"
step took 14 of its 19 minutes. The Rust build waited for the other two jobs though it needed neither, had no
cache, and built the device and simulator libraries one after the other.

The fix (`ios-engine` job): build the engine on its own Mac runner as soon as `changed` says to build, in parallel
with `web`; one cargo run for both targets; `Swatinem/rust-cache` saved from `master` only. `archive` then waits
for `web` and `ios-engine` alone. `native-engine` still gates `upload`, so a TestFlight build still needs the
Lockdown-mode play test to pass.
