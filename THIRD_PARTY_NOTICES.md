# Third-party notices

Legatum's own code is source-available under the PolyForm Noncommercial License 1.0.0 (`LICENSE`), and its
original artwork, cinematics, game writing and brand are All Rights Reserved (`LICENSE-ART`). It builds on
the open-source components and third-party media below, each under its own licence. Last audited 2026-12-05
against `Cargo.lock` (212 external Rust crates), `app/package-lock.json` (186 npm packages) and
`app/public/audio/manifest.json` (125 audio files: 122 third-party works, 1 original Legatum CC0 drone sound, and 2 original Legatum rocket-launch clips). No shipped code dependency or audio file is GPL, LGPL-only or AGPL,
none is unlicensed, and none comes from git or from a path outside this repository. (Note: `sharp`'s
dev-only image-processing helper packages `@img/sharp-libvips-*` are LGPL-3.0-or-later and are build-time
devDependencies only, never shipped in the web build. Fifty-three third-party audio files under
`app/public/audio/` are CC BY-SA 3.0 and remain under their original licence.)

Where a component offers a choice of licences, Legatum uses it under MIT or, where MIT is not offered, Apache-2.0.

The distributed build (the web build) carries the full licence texts in `THIRD_PARTY_LICENSES.txt`, written by
`tools/release/third-party-licenses.mjs` from the locked dependencies and shown in the game under How to Play, Credits.

## Rust crates

Two lock files: the engine workspace (`Cargo.lock`, 234 third-party crates: core, AI, simulation runner, WASM
bindings, the native engine and the map renderer) and a development-only probe (`tools/analysis/Cargo.lock`, a subset of the engine's dependencies, never
distributed). The game ships as a static web app, so on the web only the crates compiled into the WebAssembly engine reach
players; the iPhone app's native engine and map renderer (`crates/native`, `crates/render`) also link the wgpu graphics stack and the painting crates (`tiny-skia`, `image`, `rayon`, and for the map's static layers `resvg` with `usvg`, which draws the SVG icons, `ab_glyph`, which letters the names, and `miniz_oxide`, which unpacks the `.woff` fonts)
(about 165 crates on the iPhone target, all MIT, Apache-2.0, Zlib, BSD or ISC; the one LGPL-or-later expression offers MIT or Apache-2.0). Regenerate the per-crate list with `cargo deny list` or `cargo metadata --format-version 1` in the root.

| Licence | Crates | What it asks of a binary distribution |
| --- | --- | --- |
| `MIT OR Apache-2.0` (67), MIT (7), `MIT/Apache-2.0` (5), `Apache-2.0 OR MIT` (3), and other expressions that offer MIT or Apache-2.0 | most crates, including `serde`, `rayon`, `wasm-bindgen`, `flate2`, `mimalloc` (which builds the MIT-licensed mimalloc C library) | Keep the copyright and permission notice. |
| BSD-3-Clause, alone or with BSD-2-Clause | `zstd`, `zstd-safe` and `zstd-sys` (which build the zstd C library; zstd is BSD-3-Clause or GPL-2.0, used here under BSD-3-Clause), `tiny-skia` and `tiny-skia-path` (the native map's painter), `arrayref` (BSD-2-Clause); `moxcms` and `pxfm` offer BSD-3-Clause or Apache-2.0 | Keep the copyright notice, conditions and disclaimer. |
| Apache-2.0 | `ab_glyph`, `ab_glyph_rasterizer` and `owned_ttf_parser` (the native map's lettering) | Keep the copyright notice and licence text; state changes if any (we make none). |
| `Unlicense OR MIT` | `memchr` | Used under MIT. |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | `unicode-ident` | Keep the Unicode copyright and permission notice. |
| Zlib | `zlib-rs` (not linked on the targets we build) | None for binaries; do not misrepresent the origin. |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | `linux-raw-sys`, `rustix`, `wasip2`, `wit-bindgen` (native targets only) | Used under MIT or Apache-2.0. |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | `r-efi` (UEFI targets only, never built here) | Used under MIT or Apache-2.0; the LGPL option does not apply. |

The Rust standard library, linked into every binary, is `MIT OR Apache-2.0`.

Some crate tarballs (for example `r-efi`) carry no licence file of their own, only the SPDX expression in `Cargo.toml`.
For those, use the standard text of the named licence and the authors in the crate's manifest or repository.

## JavaScript packages

`app/package-lock.json` names 194 packages: 9 for production and 185 development-only.

Shipped in the web build:

| Package | Licence | Copyright |
| --- | --- | --- |
| `react`, `react-dom`, `scheduler` | MIT | Meta Platforms, Inc. and affiliates |
| `zustand` | MIT | 2019 Paul Henschel |
| `@fontsource/cormorant` (the Cormorant typeface) | SIL Open Font License 1.1 | 2015 The Cormorant Project Authors (github.com/CatharsisFonts/Cormorant) |
| `@fontsource/libre-franklin` (the Libre Franklin typeface) | SIL Open Font License 1.1 | 2020 The Libre Franklin Project Authors (github.com/googlefonts/Libre-Franklin) |

`@types/react` and `csstype` (MIT) are in the production set of the lock file but contain only type declarations, so
nothing from them reaches the built app. The WebAssembly engine's JavaScript glue is generated by `wasm-bindgen`
(`MIT OR Apache-2.0`).

The fonts are installed from npm and their Latin `.woff2` files are bundled into the built app. Six `.woff` faces
(Cormorant 500 italic, 600 and 700, Libre Franklin 500, 600 and 700) are also stored in `app/public/terrain/fonts` for
the native map and the iPhone app's own text, with each family's licence text beside them, and ship in every build under `terrain/fonts`. The OFL requires the copyright notice and licence text to travel with the font files. The npm
packages include them (`LICENSE` in each package); a distributed build must carry them too (see "Notices in
distributed builds").

Development-only tools (Vite, Vitest, Playwright, TypeScript, Testing Library, happy-dom, fake-indexeddb and their dependencies) are not distributed with the game. Their licences are MIT (75 packages in all, including
the shipped ones), MPL-2.0 (12), Apache-2.0 (8), OFL-1.1 (2, the fonts above),
BSD-2-Clause (1), BSD-3-Clause (1) and ISC (1). The MPL-2.0 packages are `lightningcss` and its eleven platform
binaries, pulled in by Vite, unmodified and build-time only.

### The iPhone app shell

The iPhone test build (`mobile/`) adds Capacitor to the app, under MIT: `@capacitor/core`, `@capacitor/ios` (linked
as Ionic's `capacitor-swift-pm` Swift package at the same version) and `@capacitor/haptics`. `@capacitor/cli` is a
build tool and is not shipped. Their notices are added to that build's `THIRD_PARTY_LICENSES.txt` by
`mobile/scripts/add-licenses.mjs`. The same script adds the Rust crates that only the app's native engine
(`crates/native`, built for iPhones) links, through `tools/release/third-party-licenses.mjs --append-native`.

## Python and other tooling

Scripts under `tools/` and `scripts/` are development tooling and are not part of the game. Some import NumPy
(BSD-3-Clause), PyTorch (BSD-3-Clause), Pillow (MIT-CMU) and boto3 (Apache-2.0), which you install yourself; none is
vendored here. The build also calls `wasm-pack` and `wasm-opt` (Binaryen), and the audio and film scripts call
`ffmpeg`; none of them is redistributed.

No third-party source code is vendored or copied into this repository. `CODE_OF_CONDUCT.md` is adapted from the
Contributor Covenant 2.1 (CC BY 4.0), as it says.

## Audio

The shipped music and sound effects (`app/public/audio/`, 125 files: 122 third-party works plus 3 original Legatum sounds) span six licences (zero GPL).
The per-file source, author and processing are in `app/public/audio/CREDITS.md` and
`app/public/audio/manifest.json`, and the same credits appear in the game under How to Play → Credits.

- **CC0 1.0** (48 files; no attribution required, courtesy credit is given): Kenney (kenney.nl: Music Jingles,
  RPG Audio, Impact Sounds; 34 files), Breviceps ("Short Choir", freesound.org; 2 files), Bastianhallo ("Level up", freesound.org; 1 file), vitalezzz
  ("Eclipse Legion", opengameart.org; the title piece and the war excerpt are edits of that one work), seven Freesound recordings — qubodup ("Tanks Shooting", copied
  from Unciv), conleec ("VHCL_S_Airplane_Prop_001.wav"), mffm ("Airliner Flyby.wav") and monotraum ("sea waves atmo.wav") (the last three as clips the ESC-50
  dataset marks CC0 in its LICENSE file), bruno.auzet ("old musket bang.wav"), and Blankened ("MaleDeathSound13.wav" and "Male Death Sound") — one orchestral track from the Peabody Symphony Orchestra (Mahler Symphony No. 5, IV. Adagietto, Wikimedia Commons), and one original Legatum procedural multi-rotor synthesis (`fx/drone.m4a`, `tools/audio/build_original_fx.py`). The licence
  text is in `app/public/audio/licenses/CC0-1.0.txt`.
- **Public Domain** (5 music tracks, for the Machine Age and the World War era): orchestral recordings dedicated to the public domain by Musopen (https://musopen.org/, via Wikimedia Commons): Antonín Dvořák's *Symphony No. 9 "From the New World"* (II. Largo and IV. Allegro con fuoco), Johannes Brahms's *Symphony No. 3* (II. Andante) and *Symphony No. 4* (IV. Allegro energico e passionato), and Modest Mussorgsky's *Night on Bald Mountain*. Trimmed, loudness-matched and re-encoded (`tools/audio/build_pd_audio.py`).
- **CC BY-SA 3.0** (41 files: 16 music tracks, 3 land sounds, 22 battle sounds): from 0 A.D., Copyright Wildfire
  Games (https://www.wildfiregames.com/), licensed under Creative Commons Attribution-ShareAlike 3.0
  (https://creativecommons.org/licenses/by-sa/3.0/). They were trimmed, loudness-matched and re-encoded for Legatum
  (`tools/audio/build_0ad.py`), and the edited files stay under CC BY-SA 3.0. The licence text is in
  `app/public/audio/licenses/CC-BY-SA-3.0.txt`. This licence covers these audio files only; it does not extend to
  Legatum's code or art.
- **CC BY-SA 3.0** (6 more music tracks): from Unknown Horizons (https://unknown-horizons.org/), four by Tobias
  Escher and two by the Unknown Horizons team, licensed under Creative Commons Attribution-ShareAlike 3.0
  (https://creativecommons.org/licenses/by-sa/3.0/; Debian's copyright file for the game: `content/*`). Trimmed,
  loudness-matched and re-encoded (`tools/audio/build_later.py`); the edited files stay under CC BY-SA 3.0.
- **CC BY-SA 3.0** (6 more music tracks, for the Modern and Future eras): by LupusMechanicus, from the Warzone 2100
  community soundtracks (https://wz2100.net/; the Legacy and Aftermath albums, each with its own `license.txt` in
  Ubuntu's `warzone2100-music` package), licensed under Creative Commons Attribution-ShareAlike 3.0
  (https://creativecommons.org/licenses/by-sa/3.0/). Cut to the first four minutes, loudness-matched and re-encoded
  (`tools/audio/build_later.py`); the edited files stay under CC BY-SA 3.0.
- **CC BY 4.0** (13 files): 8 music tracks by Alexander Zhelanov and Stian Grenborgen from FreeCol
  (https://www.freecol.org/; Debian's copyright file for the game: `data/default/resources/music/default/*`),
  "Ritual Traps" by Alexandr Zhelanov (https://soundcloud.com/alexandr-zhelanov;
  https://opengameart.org/content/ritual-traps), for the Aztecs, and two Freesound recordings copied from Unciv: "uzzi_full_single" by Deganoth (also built into two bursts of an
  aircraft's guns, `tools/audio/build_air_guns.py`) and "ceremonial cannon fire" by DylanSmithSound. Licensed under Creative Commons Attribution 4.0 (https://creativecommons.org/licenses/by/4.0/);
  trimmed, loudness-matched and re-encoded. The licence text is in `app/public/audio/licenses/CC-BY-4.0.txt`.
- **CC BY 3.0** (4 files): "Great Pyramids", "Face to Face" and "Life in Forest" by Alexandr Zhelanov
  (https://soundcloud.com/alexandr-zhelanov; https://opengameart.org/content/forgotten-music-of-aztecs), music for
  the Aztecs, loudness-matched and re-encoded (`tools/audio/build_aztec.py`); and "Incoming Artillery Strike
  Cinematic Explosion" by EvanBoyerman (freesound.org), edited by the Unciv team and for Legatum. Licensed under
  Creative Commons Attribution 3.0 (https://creativecommons.org/licenses/by/3.0/). The licence text is in `app/public/audio/licenses/CC-BY-3.0.txt`.
- **Legatum original** (2 files, `LicenseRef-Legatum-Original`): MLRS Rocket Launch takes 1 and 2 (`fx/rocket-launch-1.m4a`, `fx/rocket-launch-2.m4a`), extracted from Google Flow (Veo 3.1) clips.

## Art

The art is AI-generated and is licensed as described in `LICENSE-ART`. Real landmarks and historical peoples are
shown in generated illustrations; no photographs are used.

## Notices in distributed builds

MIT, Apache-2.0, BSD, ISC, Unicode-3.0 and the OFL all require their notices to accompany a binary. The distributed
build of Legatum (the web build) must therefore include this file
and the full licence texts of the linked crates and bundled packages, for example a `THIRD_PARTY_LICENSES` file
generated with `cargo about` and `license-checker --production` and linked from the in-game Credits (`tools/release/third-party-licenses.mjs` writes it).

## Trademarks

Legatum is an independent project and is not affiliated with, endorsed by or derived from Sid Meier's Civilization, Take-Two Interactive Software, Inc. or Firaxis Games; "Civilization" is their trademark and is named only to describe the genre.

Rust, React, OpenAI, ChatGPT, Codex, GPT, Claude and Anthropic are names or trademarks of their owners, mentioned only
to describe the tools used; no endorsement is implied.
