# Installed apps may be native; the iPhone app must play well in Lockdown Mode

Date: 2026-12-20 (maintainer)

**Decisions.**
1. "Installed apps are thin shells around the web build, with no game code" is retired. It was a temporary strategy
   to reach a working game. An app may hold native code where its platform needs it.
2. The iPhone app must play well for anyone, Lockdown Mode included: no JIT for JavaScript, no WebAssembly.
3. On a phone the game must run at least as smoothly as the website, preferably more so.

**Why.** On the first TestFlight build with the native engine (`20-iphone-native-engine.md`), with Lockdown on, the
engine was fast but the app was not: about 10 s to start a Standard game, about 9 s to end turn 1, and choppy
animation. Profiles showed the time in the app's own JavaScript, above all the map's procedural terrain painting,
which Lockdown runs without compilers (`docs/learnings/2026-12/20-native-engine-for-lockdown.md`). Making every
Lockdown player's game smooth needs native code beyond the engine, so the thin-shell rule had to go.

**Still preferred.** Share Rust across platforms where possible (the engine already is), so native code does not
mean every feature built two or three times. Which parts go native next (the map renderer, the phone UI) is decided
separately, from on-device measurements.
