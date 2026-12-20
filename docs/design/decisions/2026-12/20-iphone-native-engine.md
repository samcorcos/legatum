# The iPhone app runs the engine as native code

Date: 2026-12-20 (maintainer; issue 2280)

**Decision.** The iPhone app always runs the game's engine as native code compiled from the same Rust
(`crates/native`), never as WebAssembly. The website and the desktop app keep WebAssembly. Online hosting inside the
app still loads the WebAssembly package (it is not used offline and is out of scope).

**Why.** Lockdown Mode turns WebAssembly off in the app's web view, so the game could not start; excluding the app
brings WebAssembly back with no compilers, at about 30 seconds a turn on a phone. An app cannot lift Lockdown Mode
itself. Native code is not affected: a late-game turn (turn 120, 8 empires) resolves in about 15 ms natively, against
about 82 ms in Chrome's WebAssembly and about 1.1 s in WebKit with its compilers off
(`docs/learnings/2026-12/20-native-engine-for-lockdown.md`). "Always" rather than "only when Lockdown is on": one
path on the phone to test, and it is the fastest one.

**Cost.** The thin-shell rule gets one exception: the app links engine code. It is the same Rust, called through the
same `Game` methods with JSON arguments, and a vitest drift guard fails when the WebAssembly package gains a function
the native engine does not answer. The iOS workflow plays the web build with WebAssembly removed on the native engine
before it archives.

**Rejected.** Compiling WebAssembly to JavaScript (wasm2js): with Lockdown on, JavaScript runs interpreted too, so it
is slower still. Asking players to turn Lockdown Mode off: some keep it on for good reasons.
