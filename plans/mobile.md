# Mobile (in the browser)

> **Historical Plan:** This early browser-phone plan is retained for historical reference. Current platform policy is web-first ([CONTRIBUTING.md#web-first](../CONTRIBUTING.md#web-first)), and deferred native iPhone implementation history lives in [plans/native-client.md](native-client.md) and [docs/ops/releasing.md](../docs/ops/releasing.md).

Goal: play Legatum on a phone or tablet in its browser, solo against AIs or in an online game, with the same engine
and rules as everywhere else. The web build is the only way players get the game: the desktop and iOS apps were
dropped on 2026-11-22. Testers can also install it on an iPhone from TestFlight, as the same web build inside a
native shell (`mobile/`, since 2026-12-15; `docs/ops/releasing.md`). Whether that becomes a store app is still open
(issue 1343).

Phones were not a target until 2026-12-10; the README now says the game is built for a laptop or desktop and has a phone layout.
This plan covers the work (increments below).

## What carries over unchanged

- The Rust core, compiled to WASM, runs in the phone's browser (Safari's WebKit on iOS, Chrome on Android). This
  covers determinism, saves and AI.
- The React UI, brand and art, and online play through the lobby.

## What has to change

| Area | Desktop assumption | Mobile answer |
| --- | --- | --- |
| Map orders | Right-click to move or attack | Tap a unit, then tap a destination to preview the path and forecast, then tap again to confirm. Long-press opens the context actions. |
| Map camera | Mouse wheel, arrow keys, drag | One-finger pan, pinch zoom, double-tap to zoom |
| Numbers and breakdowns (pillar 5) | Hover tooltips | Tap to open; tapping elsewhere or Close dismisses. Nothing is hover-only. |
| Research tree | Hover to trace a path | Selecting traces the path (already supported) |
| Keyboard | Enter ends the turn, Space cycles units, and other shortcuts | Large on-screen End Turn and Next Unit buttons |
| Layout | 1000×600 minimum, side panels | Tablet landscape keeps side panels. Phone portrait uses bottom sheets (city, unit, report), a compact top bar, and the VP track as a drawer. Touch targets are at least 44 pt, and safe areas are respected. |
| Lifecycle | Always in the foreground | Autosave when the tab is hidden, and reconnect an online game on return |

## Increments (skateboard first)

Target devices (user, 2026-09-27): iPhone first, iPad comes along almost for free, Android is nice to have.

Status (2026-12-10): the phone layout (`ui/phoneLayout.css`, `ui/PhoneSheet.tsx`) gives increment 1's turn controls
and part of increment 2: a selection bottom sheet, a bottom turn bar, the race strip and the advisor working end to end
on turn 1 (`e2e/phone-turn-one.spec.ts`). Update (2026-12-11): the pre-game screens, This Turn with the turn report, the tech tree and the Score ledger (as cards) have phone rules, and saves go through the share sheet (`platform/files.ts`). Not yet done: other full-screen takeovers (Diplomacy) on a phone,
phone landscape, and a full game on a real iPhone.

1. **Skateboard: touch-playable on iPhone.** Touch map controls, tap-for-breakdowns and on-screen turn controls; a
   solo game playable end to end in iPhone Safari.
2. **Scooter: a real iPhone layout.** Portrait bottom sheets (city, unit, report), a compact top bar, the VP drawer,
   safe areas, autosave when hidden, and the premium feel layer (motion and sound; haptics in the iPhone app through its native
   Haptics plugin and in Android browsers through vibration, never in iOS Safari; see the `premium-mobile-feel` skill). iPad landscape is checked here too.
3. **Bicycle: on your phones.** An online game between two phones, reconnect on return, the touch icon and a web app
   manifest so the game can be added to the home screen.

## Verification

- Every increment keeps desktop working: the existing Playwright suites plus mobile-viewport and touch Playwright
  tests (iPhone and iPad device emulation, Chromium and WebKit).
- A full solo game on a real iPhone before increment 1 counts as done.
