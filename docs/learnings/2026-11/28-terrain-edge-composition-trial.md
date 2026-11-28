## 2026-11-28: Moving terrain fillers toward shared edges did not earn its cost

Issue #368 asks for continuous ranges and forests, many variants, and clean biome transitions. The existing 2D organic layer already uses connected regions, world-lattice scatter for large woods/hills, and spine saddles for large mountains. Small regions (up to three tiles) use a main cluster plus coverage fillers per hex.

Two temporary compositions reused those small-region fillers without increasing their count: steer the first companions toward known same-kind neighbours, and select matching sprite variants by the ordered shared-edge endpoints. The displacement was a fraction of the centre-to-centre vector.

- At 0.35 displacement, the three-hex Hills coverage fixture fell to 0.5840, below its 0.60 floor.
- At 0.45 displacement with Hills left unchanged, a three-tile Mountains fixture fell to 0.7926, below its 0.80 floor. The 30 focused organic/coverage tests had one failure in each trial.
- Actual in-game captures at 1000×600 and 1440×900 showed a modest rearrangement, not a convincing continuity improvement. Neither trial was retained. No production code, art asset, or coverage threshold changed.

The current companions fill otherwise passable-looking openings inside a terrain hex; moving them to connect edges can reopen those gaps. The next experiment should use purpose-drawn connecting edge/saddle shapes while preserving interior coverage, compared with the existing region renderer before adding an atlas or increasing draw count. Include isolated tiles, 1–3 tile groups, long ranges, different-biome borders, fog and far zoom. Neighbour-dependent compositions also need chunk signatures to include their known edge mask; the current size/edge-depth/spine signature alone does not encode all six neighbours.

This is a rejected prototype, not completion of #368 or evidence that new art will pass review. Independent art review remains required for any eventual implementation.

### Follow-up: a dedicated low saddle underlay also failed the visual bar

A new transparent low saddle was generated with the built-in image tool, using `mountain-01.png` as its style reference. The prompt requested a short rugged ridge with two low shoulders and a shallow pass, matching the existing angular charcoal/taupe stone and cream snow, without trees, grass, ground ellipse or background. This tested new connecting art rather than relocating coverage fillers.

A temporary renderer drew it under known horizontal mountain neighbours at two sizes (86×30 and 110×38 world units), preserving every existing peak and filler. Baseline, narrow and broad captures each completed at 1000×600 and 1440×900. All 30 organic/coverage tests passed because the existing plan remained unchanged; those tests did **not** certify the new underlay's clipping or fog behavior. At gameplay scale, both connectors mostly disappeared behind the existing peak mass and made no convincing continuity improvement. The source image and temporary wiring were not added to the shipped assets or renderer.

The remaining obvious openings are diagonal/corner junctions, not the already-dense horizontal seam in this fixture. Before more art is produced, isolate such a junction and define an edge-clipped footprint that cannot paint into a third terrain or unexplored neighbour. Both known endpoints alone do not guarantee that a wide connector's entire footprint is known. A future connector also needs fog treatment per covered tile, not merely one opacity chosen for its endpoints. No atlas or production connector should be introduced until a mock improves that concrete junction without these leaks.

### Follow-up: a clipped directional corner underlay remains visually weak

A single new experiment targeted the southeast junction between the small mountain group's upper and lower tiles. A direction-specific transparent connector was generated from the inspected `mountain-01.png` reference: upright peaks on a diagonal rocky footprint, rather than rotating a horizontal painted ridge. The generated image matched the angular charcoal/taupe and cream palette, but its shoulder masses were still substantial relative to its connecting neck.

The temporary harness ran on master `d18530ee` after the performance PR #462. Its chunk disposal and zoom-level eviction changes were preserved; no old renderer file replaced them. Core/WASM inputs matched the previously built rules-68 review artifact. The new connector was drawn underneath existing clusters in a 70×120 world-unit rectangle at one selected junction. All original peaks/fillers remained unchanged. Each known mountain endpoint clipped its own slice to its exact hex and used its own visible/fog opacity. Both endpoints had to be explored Mountains before drawing; the code did not use a third neighbour's terrain. This bounds the prototype footprint by construction, but is not a general fog/cache-invalidation certification.

Baseline and candidate captures completed at 1000×600 and 1440×900, at zoom 0.9, and were visually inspected. The lower endpoint is fogged in this fixture; its slice remains muted rather than inheriting the upper tile's visibility. The addition is only a small darker seam, not a convincing continuous range. In the same 190×140 screenshot region around the junction, 713 pixels changed at each viewport size, of which 211 changed by more than 8/255 in any colour channel. These pixel counts describe this paired capture, not a general coverage metric or quality score. Neither the nearby city nor the third-terrain corner showed an obvious new spill in these captures.

The 30 existing organic-plan/coverage tests passed. A temporary counter confirmed the image actually drew (12 clipped draw calls across chunk creation/redraws per capture), so the weak result is not simply an unloaded image. This is not a frame-time or broad-map draw-budget measurement. The fixed junction was deliberately not wired into the atlas, neighbour cache signature, or far-zoom plan. Unknown-to-known transitions, general biome boundaries and arbitrary junctions remain untested.

The experiment was rejected and all temporary renderer wiring, generated asset and capture-test files were removed from the app. Only this finding is committed. Evidence is retained locally under `/tmp/terrain368/corner-{before,after}-{1000,1440}-tier0.png`, with `corner-prototype.ts`, `corner-capture.spec.ts`, `playwright.corner.config.ts` and `corner-source.png`. Generated source: `/workspace/generated_images/exec-a521b405-4877-4995-bf8b-0b42f57160a7.png`.

Next useful direction: design the two endpoint silhouettes as one connected composition before renderer integration, rather than another underlay hidden beneath unchanged peak masses. Any replacement must still preserve the interior coverage floors, upright peaks, per-tile fog and city clearance, and earn independent art review. This finding does not implement or close #368 and does not establish that a broader atlas rewrite is worthwhile.

Written by ChatGPT (OpenAI; agent: chatgpt).
