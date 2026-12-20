# The native client: a shared Rust map renderer, then a native iPhone app

Date: 2026-12-20 (maintainer, on Claude's recommendation)

**Decision.** Where the platforms land:

| Part | iPhone (later Android) | Web and desktop |
| --- | --- | --- |
| Rules engine and AI | Rust, native (already) | Rust in WebAssembly (already) |
| Map drawing | Rust renderer (`crates/render`), Metal | the same Rust renderer, WebGPU or WebGL2 |
| Panels, menus, screens | SwiftUI (later Kotlin) | TypeScript and React (stay) |
| Game logic behind screens (forecasts, breakdowns) | moves into Rust over time, shared by both | |

Order: (1) the Rust map renderer, proven first in a native iPhone view at 60 fps with Lockdown on; (2) a native
SwiftUI app around it, screen by screen, until the web view can go; (3) web and desktop switch their map to the
Rust renderer and the TypeScript map is deleted. The plan with each phase's exit test is `plans/native-client.md`.

**Why.** Lockdown Mode stops all JIT and WebAssembly in web views, and the app must play well there and at least
as smoothly as the website (`20-native-apps-allowed.md`). Profiles put the time in the app's JavaScript map, so the
map has to be native code; one Rust renderer keeps it a single map for every platform instead of three. React
Native was rejected: on iPhone its JavaScript engine is an interpreter too. No measurement build of a cheaper fix
first: the end state is native either way, and an intermediate step would be thrown away.
