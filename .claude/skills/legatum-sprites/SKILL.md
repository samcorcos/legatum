---
name: legatum-sprites
description: Use when creating, animating, processing, or reviewing 2D animated unit spritesheets for Legatum's 2D hex map (idle, move/march, and attack cycles from existing painted miniatures or turnaround stills via image-to-video + deterministic Python loop extraction, chroma-keying, foot-anchor normalization, and atlas packing). Covers both painterly HD and pixel-art sprite experiments, hex-facing strategy, non-humanoid units (cavalry, crewed artillery, vehicles), and QA on the running game.
---

# Legatum animated unit spritesheets

## Core principle: split the job by what each tool does best

Never ask an image model for a multi-frame sprite sheet (identity holds, limbs barely move — it reads as a shuffle) and never ask a 4-direction retro pixel-walker for isometric/hex units (they lock to 4 cardinal directions at 48 px with no attack cycle).

Instead, use a **3-stage video-to-spritesheet pipeline** (adapted from Scenario's `iso-cycles` workflow to Legatum's 2D hex map and existing `#FF00FF` magenta pipeline):

1. **Keyframes hold identity (Image / Existing Art):** Start from Legatum's existing painted unit miniature (`app/src/assets/units/<slug>-source.png` or `-256.png`) or a turnaround still on a flat `#FF00FF` magenta backdrop. The master art is never restyled.
2. **Image-to-Video (I2V) supplies motion:** Animate each facing and cycle **"on a treadmill"** (in place, locked static camera, flat `#FF00FF` backdrop, no ground shadow, audio off) using an I2V model that supports **start frame + optional end frame** (e.g., Kling V3 I2V Standard via Scenario MCP, or Gemini/Veo I2V). Do not hard-code a single model ID — check available models and schemas at run time.
3. **Deterministic Python does everything else (free & repeatable):** Extract frames with `ffmpeg`, chroma-key + despill `#FF00FF`, find the tightest closing loop (`seam / mean_step_motion`) or active attack window, stabilize/rescale about the feet, downsample with premultiplied alpha (painterly HD or pixel-art quantized), mirror opposite facings, and pack into a uniform PNG/WebP atlas + `meta.json`.

## Legatum-specific rules

### 1. Hex-map facing budget: start with 2 mirrored facings
Hexes have 6 movement directions, not 4 isometric diagonals. Generating 5–8 directions × 63 unit variants is unnecessary overhead for a 4X map:
- **Default (spike & production target):** **2 facings** — generate **SE** (facing down-right, matching our oblique camera) and horizontally mirror it for **SW** (facing down-left), the same convention used by *Heroes III*, *Songs of Conquest*, and *The Battle for Wesnoth*.
- **Optional expansion:** Add **NE** (mirrored to **NW**) only if playtesting shows back-facing marches matter visually. Never generate S/N straight-on views unless specifically requested; they require single-pose symmetry checks and 5 s pinned clips.
- **Asymmetry note:** Mirroring flips weapon hands (e.g., a spearman's spear/shield). At 4X map scale this is standard and acceptable; only generate a separate opposite facing if an asymmetric vehicle/banner looks broken when mirrored.

### 2. Two visual modes (test painterly first)
- **Painterly HD (`pixel: false`, default for Legatum):** Preserves Legatum's "refined historical atlas + painted miniatures" direction (`legatum-art`). No palette quantization or 1 px inner outline; output crisp anti-aliased frames at `128×128` or `256×256` cell size (with `-128` / `-64` derivatives as needed). Watch closely for brush-stroke shimmer across frames.
- **Crisp pixel / illustrative (`pixel: true`, fallback/A-B comparison):** Area-average downscale to `64–96 px` height, slight contrast/saturation lift (`1.12`), median-cut shared palette (`24–28` colours per unit), and 1 px darkened inner outline. Much more forgiving of I2V temporal drift, but must be judged beside Legatum's vellum terrain and oil portraits before adopting.

### 3. Cycles & frame budgets
Start with **3 cycles × 8 frames** per unit:
- **`idle`** (3 s clip, **first = last frame pinned**): calm, subtle breathing/weight-shift/banner sway; feet stay planted. Low visual noise when 15+ units are visible on screen.
- **`move`** (3 s clip, **unpinned** for SE; 5 s **pinned** if adding NE/E/S/N): steady in-place march/canter/roll on a treadmill. Pinning start = end on a 3 s walk makes the model start and stop inside the clip; leave 3 s SE locomotion unpinned and let the loop finder extract the cleanest cycle.
- **`attack`** (3 s clip, **first = last frame pinned**): snappy anticipation, fast strike/shot/recoil, short follow-through returning cleanly to the ready pose so it chains back into `idle`.

### 4. Non-humanoid unit archetypes (critical for Legatum)
Legatum's 63 unit variants are not all bipedal RPG heroes. Tailor the prompt and loop window to the archetype:
- **Bipedal infantry** (e.g., `spearman`): standard treadmill walk (`12–34` frame loop search at 24 fps), shield/weapon shift idle, forward thrust + recovery attack.
- **Mounted cavalry / quadrupeds** (e.g., `keshig`, `knight`, `war-elephant`): steady canter/trot in place with a **wider loop window** (`16–44` frames at 24 fps) so the search does not lock onto a half-stride or 1.5-stride hitch; aim bows/lances strictly along the facing direction.
- **Crewed wheeled artillery & siege** (e.g., `field-cannon`, `artillery`, `howitzer`): slow carriage roll / crew step for `move` (avoid fast spinning spokes, which smear in I2V); crew ready stance for `idle`; **gun recoil + muzzle puff + rammer/crew reset** for `attack`.
- **Armoured vehicles, ships & aircraft** (`tank`, `transport-hull`, fighters/bombers): subtle hull/turret/tread/wake motion; aircraft keep their existing top-down plan sprites (`airPlanImage` in `app/src/unitArt.ts`) during air strikes.

### 5. Canvas integration & performance rules
- **Zero-cost fallback:** Static `-256.png` miniatures stay intact. When `useCombatFx()` is off, `prefers-reduced-motion` is set, or a unit has no spritesheet yet, draw the static miniature.
- **No 60 fps idle burn:** Gate ambient `idle` animation on the existing throttled idle loop (`IDLE_FPS` / dirty-rect repainting like `app/src/map/idleLife.ts`), and run `move` / `attack` only during active turn playback (`app/src/map/combatFx.ts`).
- **Use per-cycle/per-facing FPS from `meta.json`:** Never force one global FPS across all cycles/facings, or slow/foreshortened cycles will play at the wrong speed.
- **Respect `legatum-art` rules:** Real alpha, zero magenta fringe (including dark shadows/wheels/boots), no modern national insignia, and visual sign-off on **live Playwright screenshots of the running game** at `1000×600` and `1440×900` (not isolated contact sheets alone).

## Workflow checklist

1. **Prepare & reframe keyframes:** Put the subject on flat `#FF00FF` magenta at **~58% of a `960×960` canvas, feet at 82%**. Do not let the figure fill 90% of the frame — raised spears, bows, and recoil will clip at the top/sides. Decide explicitly whether the stone base is kept static or removed for the experiment.
2. **Check key colour conflicts:** Verify `< 1%` of the figure's own pixels trip the magenta key (purple/pink cloth needs green `#00FF00` key or `--edge-key` despill).
3. **Generate one unit's clips first** (`spearman` before `keshig` and `field-cannon`). Inspect a contact sheet of raw frames before running the rest of the batch.
4. **Run deterministic loop extraction & packing** (see [references/processing-and-qa.md](references/processing-and-qa.md)). Check seam scores (`< 0.8` for loops) and verify the widest-stride poses occur twice, evenly spaced (no 1.5-stride hitch).
5. **Inspect in context on the real 2D map:** Render at `1000×600` and `1440×900`, close and mid zoom, with multiple units on screen, and record both a contact sheet and an in-game GIF/WebM clip for review.

## References

- [references/prompt-recipes.md](references/prompt-recipes.md) — Keyframe prep, I2V prompt templates by cycle/facing/archetype, pinning matrix, and negative prompts.
- [references/processing-and-qa.md](references/processing-and-qa.md) — Chroma-keying, seam-over-baseline loop math, foot-anchor stabilization, `meta.json` schema, and failure-mode fixes.
