# Press feedback, motion and sound

The bar: every press answers at once, every consequence has a fitting visual and audible answer, and nothing janks, flashes or waits without explanation.

## Rules

1. **Answer at once.** The pressed state shows within one frame (`app/src/feel/pressFeedback.ts`). Never wait for the engine to acknowledge a click: show the pending state and resolve it.
2. **In proportion.** Selecting is the quietest, committing an order is firmer, losing a city is the heaviest. One action gives one answer. No feedback on scroll or pan.
3. **Every sound, animation and vibration belongs to a game event** in `docs/design/haptics.md`. Add a row there first. Decoration with no event is cut (pillar 1).
4. **Motion explains cause and effect:** a unit slides along its real path; a VP gain flies to the track. No motion is longer than the information needs. Honour `prefers-reduced-motion` and the Animations setting (`app/src/ui/useReducedMotion.ts`): a crossfade or an instant state instead.
5. **Feedback comes from the UI, never the core:** at the moment of the player's intent, or when the turn's result is applied. Call the semantic `feel.*` functions (`app/src/feel/haptics.ts`), which play the sound and, on an Android tablet, the vibration. They never throw into gameplay.

## Timing

- Press: scale 0.97 and slightly darker, at once. On touch, use `data-touch-pressed` (`:active` is not reliable in Safari).
- UI transitions: 120 ms (small), 200 ms (panels, cards), 320 ms (screen changes).
- Map camera moves ease out and stop for any input. Changing numbers count up or down over 300 to 500 ms with tabular figures.
- Staggered lists: 30 to 40 ms an item, at most 8 items.
- Touch (tablets, touchscreen laptops): `touch-action: manipulation` on controls, `none` on the map canvas; targets at least 44 px. The first tap on a destination previews the move and the second orders it; tapping elsewhere cancels.
- Game chrome is not selectable text; the Guide and reports are. The page background is parchment from the first paint, so there is no white flash. Loading uses the LoadingScreen style, never a bare spinner. An error says what happened and what to do, never a raw exception.

## Sound files

- **A new sound** gets its `app/public/audio/manifest.json` entry and its row in `docs/design/haptics.md`; regenerate `app/public/audio/CREDITS.md` with `node app/scripts/audio-credits.mjs`. A new author also goes, by hand, into the file count and author list in `THIRD_PARTY_NOTICES.md` and the audio row of `app/src/assets/PROVENANCE.md` (art review, 2026-11-25). Cloud sessions cannot reach kenney.nl, Freesound or OpenGameArt; CC0 files mirrored in Unciv are reachable on raw.githubusercontent.com.
- `app/src/feel/sound.ts` chooses the music. `app/src/feel/sound.test.ts` checks that every people has peace and war music in every era and that every track ships and can play.
- **Later-era audio (2026-11-25, updated 2026-12-06):** `tools/audio/build_later.py` builds the later-era music (FreeCol, CC BY 4.0; Unknown Horizons, CC BY-SA 3.0), the gunpowder-age battle sounds (Freesound recordings copied in Unciv, licences in its `docs/Credits.md`) and the sea loop (ESC-50 clips its LICENSE file marks CC0); run it after `build_audio.py` and `import_0ad.py`. The Modern and Future music is from the Warzone 2100 community soundtracks (`warzone2100-music` package, CC BY-SA 3.0 per album `license.txt`; the game's original soundtrack is GPL and is not used). The former GPL-2.0-or-later slots (Wesnoth Machine Age/Electronic Age music, musket, soldier falls, and Warzone drone) were replaced on 2026-12-06 (#991) with zero GPL files remaining: `tools/audio/build_original_fx.py` synthesises `fx/drone.m4a` (CC0-1.0, also wired into `build_audio.py`), and `tools/audio/build_pd_audio.py` builds the Machine Age / Electronic Age orchestral tracks (Public Domain Musopen & CC0 Peabody Symphony Orchestra) plus CC0 Freesound musket and soldier-fall SFX. A track title is player text: "Royal Troops" failed the glossary test.
- **0 A.D. audio (2026-11-25):** its files are reachable from a cloud session at `raw.githubusercontent.com/0ad/0ad/master/...` (exact paths). `tools/audio/build_0ad.py` builds them and `tools/audio/import_0ad.py` adds them to the manifest; run `import_0ad.py` again after any run of `build_audio.py`, which rewrites the manifest. A new credit-required (CC BY-SA) author also needs its own line in the Guide's Credits (`Credits()` in `GuideContent.tsx`) with the author's name, a link to the author and a link to the licence.

## Checks

- Unit-test the event-to-feedback mapping as a pure function (`turnFeedback.test.ts`), the debounce and the toggle. Development builds log `feel.*` calls in `window.__feelLog`; assert them in tests, and never claim a vibration was felt.
- Check frame times while panning and zooming with the `?perf=1` overlay.
