# Deterministic post-processing & QA spec

Once I2V produces raw clips (`<slug>_<facing>_<cycle>.mp4` on `#FF00FF` magenta), **all extraction, cleanup, loop selection, sizing, and packing happen in deterministic local Python** (`ffmpeg`/`ffprobe` + Pillow + numpy). Tuning is free and repeatable without regenerating video.

## 1. Processing stages

### Stage A — Decode & square pad
- Decode every frame with `ffmpeg` (`-pix_fmt rgb24`) and read `width, height, r_frame_rate` via `ffprobe`.
- If the clip is non-square, pad with the exact key colour (`#FF00FF`) keeping the bottom edge aligned (feet stay grounded), then resize to a `960×960` working canvas with `Image.LANCZOS`.

### Stage B — Chroma-key & magenta despill
- Compute `magenta = min(R, B) - G` and HSV-like saturation `sat = (max - min) / (max + 1e-6)` on normalized `[0, 1]` floats:
  - Background mask: `(magenta > 0.18) & (sat > 0.28) & (|R - B| < 0.45)` — catches both flat `#FF00FF` and the muted purple ground shadow video models often add.
  - Despill kept pixels: `spill = max(0, min(R, B) - G) * 0.6`; subtract `spill` from `R` and `B`.
- **Legatum vehicle/boot check (from `legatum-art` PR 716):** Count remaining magenta-leaning pixels inside the alpha mask (`R > G + 8` and `B > G + 8`, especially near dark boots, wheels, and undercarriage). A clean sprite has `<= 15` such pixels; hundreds means bounce light leaked in and needs tighter despill or a re-run.

### Stage C — Loop extraction vs. active attack window
Downsample keyed frames to `120×120` with **premultiplied RGB in `[0.0, 255.0]` (`float32`)** and **alpha in `[0.0, 1.0]` (`float32`)** (`BOX` filter) for fast distance scoring:
```python
# a.rgb, b.rgb in [0.0, 255.0] (premultiplied); a.alpha, b.alpha in [0.0, 1.0]
dist(a, b) = mean(|a.rgb - b.rgb|) + 80.0 * mean(|a.alpha - b.alpha|)
```

- **Looping cycles (`idle`, `move`):**
  Search every start frame `s >= 3` and candidate period `P` in `[pmin, pmax]` (scaled by `src_fps / 24.0`):
  - `step[i] = dist(frame[i], frame[i+1])`
  - `base = mean(step[s : s + P])` (skip windows with `base < min_base`: `0.35` for `move`, `0.05` for `idle` on the `[0, 255]` RGB + `80 * [0, 1]` alpha scale)
  - If **no** window satisfies `base >= min_base`, fail loudly with an error (`no active loop window found`) and reject the clip for re-prompting/regeneration rather than emitting a static loop.
  - `score = dist(frame[s], frame[s + P]) / base`
  - Pick `(s, P)` minimizing `score`, then sample `N = 8` evenly spaced frames `s + round(k * P / N)`.
  - Default search windows (at 24 fps):
    - `move` (infantry): `(12, 34)`
    - `move` (cavalry / heavy / wheeled): `(16, 44)` — slower strides need wider windows
    - `idle`: `(24, 66)`
  - Compute native playback FPS: `fps = clamp(round(N * src_fps / P, 1), 5.0, 14.0)`.

- **One-shot cycles (`attack`):**
  - Measure distance from frame 0 (`rest`): `d[i] = dist(frame[i], rest)` (same `[0, 255]` premultiplied RGB + `80 * [0, 1]` alpha scale).
  - Active threshold: `thr = max(1.5, 0.12 * max(d))`.
  - If **no** frame satisfies `d[i] >= thr` (e.g., `max(d) < 1.5`), fail loudly with an error (`no active attack frames found`) and reject the clip rather than emitting an unmoving attack.
  - Take `[max(0, first_active - 2), min(len - 1, last_active + 2)]` and sample `N = 8` frames evenly across the span.
  - Record **`contactFrame`** (the 0-indexed sampled frame where strike contact or projectile release occurs, initially estimated from peak `d[i]` and verified visually) in the metadata so the existing map hit effect (`combatFx.ts`) aligns with the motion.
  - Clamp playback FPS to `[8.0, 12.0]`.

### Stage D — Shared canvas, foot-anchor stabilization & downscaling
- **Foot-anchor rescaling across facings:** Measure each loop's median opaque height and scale about `(cx = canvas/2, feet = max_opaque_y)` using premultiplied alpha so heights match the `SE` reference facing.
- **Shared crop box:** Compute the union bounding box across **all cycles and facings** of a unit (padding with transparency via `crop_padded` if an attack weapon touches a frame edge — never wrap numpy slices!). Every cell in the unit's atlases shares the exact same dimensions and foot pivot `(ax, ay)`.
- **Premultiplied area-average downscale:** Always premultiply RGB by alpha before `Image.BOX` / `Image.LANCZOS` downscaling and un-premultiply afterward so transparent edge pixels never bleed dark or magenta rims.
  - **Painterly HD (`pixel: false`):** Output directly at `128×128` or `256×256` cell size with clean alpha.
  - **Pixel art (`pixel: true`):** Area-average to `64–96 px` figure height, apply `contrast=1.12, sat=1.12`, quantize all cycles of the unit together to one `24–28` colour `MEDIANCUT` palette (no dither), and darken 4-neighbour inner-edge opaque pixels (`strength=0.38`) to restore the 1 px dark outline.

### Stage E — Mirroring & atlas output
- Mirror `se` → `sw` (and `ne` → `nw` if generated) horizontally.
- Pack each cycle into `<slug>-<cycle>-sheet.png` (rows = facings in fixed order `["se", "sw"]`, columns = 8 frames) plus a single `<slug>-anim.json` (or shared manifest) with:
  ```json
  {
    "slug": "spearman",
    "mode": "painterly",
    "cell": [128, 128],
    "pivot": [64, 114],
    "facings": ["se", "sw"],
    "frames": 8,
    "cycles": {
      "idle":   { "fps": { "se": 6.5, "sw": 6.5 }, "loop": true },
      "move":   { "fps": { "se": 10.0, "sw": 10.0 }, "loop": true },
      "attack": { "fps": { "se": 11.0, "sw": 11.0 }, "loop": false, "contactFrame": 4 }
    }
  }
  ```

## 2. Known failure modes & exact fixes

| Failure mode | Symptom | Fix |
| --- | --- | --- |
| **1.5-stride loop** | Low seam score (`< 0.3`), yet walk hitches because 3 half-steps got packed into 8 frames. | Check that the two widest-stride poses land evenly spaced (e.g., frames 2 & 6 or 3 & 7). Narrow the search window `[pmin, pmax]` around a single full stride. |
| **Heavy / quadruped stride flagged (`score > 0.8`)** | Cavalry or heavy unit loop pops at the seam. | Widen `move` search range to `(16, 48)` before regenerating the clip. |
| **Backdrop glow / halo** | Muzzle flash, fire, or bright metal tints the `#FF00FF` field, leaving a beige/pink halo after keying. | Ban `"glowing halo, light spill on background"` in negative prompt; keep muzzle puffs small and opaque. Regenerate if the backdrop shifts colour. |
| **Weapon / banner clipped at cell edge** | Spear tip or raised bow cut off on attack frame 4. | Reframe the input still to `<= 58%` height with feet at `82%` before I2V. |
| **Unit bobs or drifts sideways** | Character slides off its hex centre during `move` or `idle`. | Center each frame on its foot-contact centroid (`x_foot`, `y_foot`) within a small smoothing window, or re-run with stronger `"on a treadmill, stays centred"` wording. |
| **Painterly shimmer** | Brush strokes or armour details crawl/flicker between frames. | Lower playback FPS on `idle` (`5–7 fps`), test fewer frames (`4–6`), or compare against `pixel: true` mode at `80–96 px` height. |
| **Map looks busy with 15+ units** | Too much simultaneous ambient movement distracts from the strategic board. | Keep `idle` very subtle and phase-offset each unit deterministically by `unit.id` (like `idleLife.ts`), or trigger animation only for selected / moving / fighting units. |

## 3. QA checklist before sign-off

- [ ] Every clip holds its oblique `SE` angle throughout (no mid-clip turn to flat profile or front).
- [ ] Seam scores `< 0.8` for `idle` and `move`; widest-stride frames appear twice, evenly spaced.
- [ ] Zero loop pop, zero clipped weapons, zero magenta fringe (`<= 15` magenta-leaning pixels in alpha).
- [ ] Feet/wheels stay planted on the exact same pivot across `idle`, `move`, and `attack` transitions.
- [ ] Visually inspected on the **running game** at `1000×600` and `1440×900` (matched seeded map and zoom across static baseline, painterly, and pixel A/B; close, mid, and far-zoom roundel transition; ambient `idle` evaluated separately in a 15–20-unit scene).
- [ ] Recorded compressed and decoded atlas bytes, cold-load time, and frame-time deltas against the static game, with generated video and side-by-side review clips uploaded to R2.
- [ ] `attack` `contactFrame` aligns with the existing map hit effect, and `prefers-reduced-motion` / Map animations toggle cleanly fall back to static miniatures.
