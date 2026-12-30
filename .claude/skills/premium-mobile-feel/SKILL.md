---
name: premium-mobile-feel
description: This skill should be used when building or reviewing any Legatum mobile or touch feature (the game in a phone or tablet browser, touch controls, tablet or phone layouts) or when adding feedback polish anywhere in the app — haptics, motion, press states, sound, loading and transition moments. It defines the premium-feel standard, the game-event-to-haptic map, and how to implement and verify it.
---

# Premium mobile feel

The user's bar: Legatum should feel like a premium native application, "refined and grand, like a real 4X that seeks to be the successor to Civilization". Premium is mostly invisible: every touch answers instantly, every consequence has a proportionate physical and visual echo, and nothing ever janks, flashes or waits without explanation. This skill turns that bar into concrete rules.

## When to apply

- Any change under `app/src` that adds or alters an interaction, or any mobile or touch work (plans/mobile.md increments M1–M4).
- Reviewing an Astra or agent branch that touches UI: check it against the checklist at the end.

## The five rules

1. **Instant acknowledgement.** Visual press feedback within one frame (no 300 ms tap delay: `touch-action: manipulation`), and a haptic on the same frame as the visual. Never wait for the engine to acknowledge a tap; show the pending state and resolve it.
2. **Proportion.** Feedback intensity matches the consequence. Selecting is a whisper (the lightest tap: a light impact on iOS, since the selection tick was too faint to feel); committing an order is a firm tap; losing a city is a heavy thud and a warning pattern. Never haptic on scroll or pan, never on every hover-equivalent, never twice for one action.
3. **Meaning over decoration.** Every haptic, sound and animation maps to a game event from `docs/design/haptics.md`. Add a row there before adding a new one. Decoration-only effects are cut (pillar 1), except subtle ambient motion on the map such as waves (Principles of Design 4).
4. **Truthful motion.** Motion explains cause and effect (a unit slides along its real path; a VP gain flies to the track). Durations 120–320 ms for UI, springs over linear easing, no motion longer than the information needs. Respect `prefers-reduced-motion` and the in-app reduced-motion setting (`app/src/ui/useReducedMotion.ts`): replace motion with a crossfade or instant state, keep haptics.
5. **Native manners.** Respect safe areas, disable rubber-band overscroll on the map, keep 60 fps while panning, keep text selectable only where it is content, launch to an interactive title screen with no white flash, and autosave on backgrounding.

## Implementation

- **Haptics:** in the iPhone app (Capacitor shell, 2026-12-11; checked in as `mobile/` on 2026-12-15) through its native Haptics plugin, reached with `window.Capacitor.nativePromise('Haptics', …)` so the web build needs no Capacitor package (the shell must keep `@capacitor/haptics` installed); in Android browsers through the Vibration API (`navigator.vibrate`); nowhere else (iOS Safari has none). The pulse-to-call table is `native` in `app/src/feel/haptics.ts`.
- **Wrap everything behind one module**, `app/src/feel/haptics.ts`, exposing semantic calls such as `feel.select()`, `feel.commit()` and `feel.turnResolved()`, not raw plugin calls. The module must:
  - no-op everywhere but the iPhone app and Android browsers with `navigator.vibrate`, so callers never branch;
  - honor a Settings toggle for haptics (default on) plus the OS setting;
  - debounce so one user action produces at most one haptic;
  - never throw into gameplay: all calls are fire-and-forget with caught errors.
- **Emit haptics from the UI layer at the moment of user intent**, or when the turn result is applied (from the event list in the turn report), never from the deterministic core. The core stays pure; haptics are presentation.
- **Sound** (later increment): same semantic API (`feel.*` plays both), short and restrained sounds, off when the device is silent, and a separate volume.
  - **Native iPhone screens (PR #2352):** the `.ambient` session mixes with other audio; the game's music yields to the player's own audio (`secondaryAudioShouldBeSilencedHint`) and resumes after interruptions and backgrounding (`NativeSound.swift`).
  - **What the native screens play (2026-12-23):** `crates/native/src/sound.rs` decides (turn beats and stings, battle sounds, order sounds, the land loop) and Swift only plays. It mirrors `app/src/feel/` and `app/src/celebrate/feedback.ts`: change both in one pull request. The differences are listed in `docs/design/haptics.md`.
  - Which native track plays is Rust's choice (`crates/client/src/music.rs`, a port of `feel/sound.ts`): change both sides together, `app/src/music.wasm.test.ts` compares them. `NativeSound` only plays, crossfades and pauses; a choice that arrives while two tracks cross waits for the crossing to end. War music and the era shelf (#2371) have not been run or heard on the phone's screens: the choice is tested, the playback is not.
  - Native music is a singleton outside the SwiftUI tree. Every way off the native screens (Classic screens, the start-failure fallback) calls `NativeSound.shared.stopMusic()`. App-return and interruption observers only resume a track that the native screens still own.
  - Native code that borrows the audio session (live game feedback's microphone) gives it back with `NativeSound.shared.takeSession()`, never `setActive(false)`, which stops the music. Every failure after its `setCategory` gives it back too.
  - The app's return is not the end of a call: music held by an interruption starts again only when the interruption ends, or when the app returns and `setActive(true)` succeeds.
  - **Later-era audio (2026-11-25, updated 2026-12-06):** `tools/audio/build_later.py` builds the later-era music (FreeCol, CC BY 4.0; Unknown Horizons, CC BY-SA 3.0), the gunpowder-age battle sounds (Freesound recordings copied in Unciv, licences in its `docs/Credits.md`) and the sea loop (ESC-50 clips its LICENSE file marks CC0); run it after `build_audio.py` and `import_0ad.py`. The Modern and Future music is from the Warzone 2100 community soundtracks (`warzone2100-music` package, CC BY-SA 3.0 per album `license.txt`; the game's original soundtrack is GPL and is not used). The former GPL-2.0-or-later slots (Wesnoth Machine Age/World War music, musket, soldier falls, and Warzone drone) were replaced on 2026-12-06 (#991) with zero GPL files remaining: `tools/audio/build_original_fx.py` synthesises `fx/drone.m4a` (CC0-1.0, also wired into `build_audio.py`), and `tools/audio/build_pd_audio.py` builds the Machine Age / World War orchestral tracks (Public Domain Musopen & CC0 Peabody Symphony Orchestra) plus CC0 Freesound musket and soldier-fall SFX. A track title is player text: "Royal Troops" failed the glossary test.
  - **0 A.D. audio (2026-11-25):** its files are reachable from a cloud session at `raw.githubusercontent.com/0ad/0ad/master/...` (exact paths). `tools/audio/build_0ad.py` builds them and `tools/audio/import_0ad.py` adds them to the manifest; run `import_0ad.py` again after any run of `build_audio.py`, which rewrites the manifest. A new credit-required (CC BY-SA) author also needs its own line in the Guide's Credits (`Credits()` in `GuideContent.tsx`) with the author's name, a link to the author and a link to the licence.
  - **A new sound** gets its `manifest.json` entry and its row in `docs/design/haptics.md`; regenerate `app/public/audio/CREDITS.md` with `node app/scripts/audio-credits.mjs`. A new author also goes, by hand, into the file count and author list in `THIRD_PARTY_NOTICES.md` and the audio row of `app/src/assets/PROVENANCE.md` (art review, 2026-11-25). Cloud sessions cannot reach kenney.nl, Freesound or OpenGameArt; CC0 files mirrored in Unciv are reachable on raw.githubusercontent.com.
- Motion and touch patterns (press states, springs, bottom sheets, gestures, long-press) are in `references/motion-and-touch.md`.

## Verification

- Unit-test the event→feedback mapping as a pure function: given a turn's events for a viewer, produce the expected ordered feedback list. Test also debounce, the toggle, and the desktop no-op.
- Playwright with `hasTouch` on iPad and iPhone viewports: every tappable control responds with its pressed state, nothing is hover-only, and there is no horizontal page scroll.
- Dev builds log `feel.*` calls (`window.__feelLog`); assert them in tests. Real vibration needs an Android device; note that in reports rather than claiming it was felt.
- Frame-time check while panning and zooming the map on a device, with the `?perf=1` overlay.

## Review checklist

- [ ] Pillar 9: the screen states the decision it wants, with one unmistakable primary call to action. Choices look like controls (a border, chevron or button) before hover.

- [ ] Every new interaction has press feedback within one frame, plus a row in `docs/design/haptics.md` if it has a haptic.
- [ ] No haptic on continuous gestures or repeated rapid events; one per action.
- [ ] Consequence-weighted intensity (select < commit < turn events < losses and victories).
- [ ] Reduced motion honored; haptics toggle honored; desktop unaffected.
- [ ] Touch targets are at least 44 pt, with safe areas respected.
- [ ] No hover-only information (pillar 5).
- [ ] The core crates are untouched by feel code.
