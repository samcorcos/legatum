# Prompt recipes for Legatum animated sprites

Adapted from Scenario's `iso-cycles` production findings and tailored to Legatum's historical 4X roster and oblique 2D hex map.

## 1. Keyframe preparation (before any I2V call)

- **Canvas & headroom:** Composite the keyed unit still onto a `960×960` flat `#FF00FF` magenta canvas with the figure scaled to **58% of canvas height** and feet/wheels resting at **82% from the top** (18% bottom margin, ~24% top headroom). Tight crops (85–90% height) guarantee clipped spears, raised bows, and cannon recoil.
- **No ground shadow in the still:** Ask for (or strip) cast shadows before I2V. Video models often add a faint purple shadow on magenta; the chroma keyer strips it cleanly as long as the backdrop stays flat and unlit.
- **Stone base decision:**
  - *Option A (no stone base, recommended for animated sprites):* Crop or paint out the cream stone disc before I2V so feet, horse hooves, and cannon wheels move naturally over the vellum terrain, with a subtle drawn umber contact ellipse rendered by `app/src/map/sprites.ts`.
  - *Option B (with stone base):* Only viable for subtle `idle` / `attack` vignettes; walking legs on a rigid plinth read awkwardly.
- **Turnarounds (only if generating extra facings beyond SE):**
  - Generate diagonal pairs (`SE` + `NE`) side by side in one `1536×1024` image to lock identity, **never** straight-on facings (`E`, `S`, `N`) in a multi-pose sheet (they drift a few degrees off-axis).
  - For hidden back-view props (quiver, shield strap, spear shaft), explicitly state what is visible and on which side of the image so the model does not invent a second weapon end.

## 2. Clip duration & end-frame pinning matrix

| Facing | `idle` | `move` (walk/march/canter) | `attack` |
| --- | --- | --- | --- |
| **SE** (mirrored → SW) | `3 s`, **end pinned** (`endImage = startImage`) | `3 s`, **unpinned** (no `endImage`) | `3 s`, **end pinned** (`endImage = startImage`) |
| **NE** (optional, mirrored → NW) | `3 s`, **end pinned** | `5 s`, **end pinned** (loop cut from middle) | `3 s`, **end pinned** |
| **E / S / N** (only if 8-dir) | `3 s`, **end pinned** | `5 s`, **end pinned** (loop cut from middle) | `3 s`, **end pinned** |

**Why:**
- Pinning `endImage = startImage` on a short `3 s` walk makes the model accelerate from rest and brake back to standing inside the clip. Leaving `3 s` SE locomotion unpinned produces continuous stride motion; the local loop finder cuts the cleanest cycle.
- `idle` and `attack` must return to the ready pose so they chain cleanly back into `idle`, so they always pin `endImage = startImage`.
- Back/side/front locomotion drifts toward a side-on profile on `3 s` unpinned clips; `5 s` with a pinned end frame holds the angle while putting start/stop deceleration at the clip ends (discarded by the loop finder).

## 3. Core I2V prompt templates (SE facing, oblique 3/4 view)

Every I2V prompt has 3 parts: **Cycle + Archetype motion** + **Facing lock** + **Technical tail**.

### Technical tail (append to every clip prompt)
Always generate the I2V source clip in Legatum's **painterly HD style**; derive any pixel-art A/B comparison deterministically from those same extracted frames in Stage D rather than running a separate 16-bit I2V prompt (a second I2V prompt alters motion as well as palette and confounds the comparison):
> `Stays centred on the same spot and does not travel across the frame. Locked static camera, flat solid magenta (#FF00FF) background with no glow or light on it, no ground shadow, refined hand-painted historical miniature style matching the exact colours, brushwork, armour and proportions of the first frame.`

### Standard negative prompt (use on every clip)
> `camera movement, zoom, pan, travelling across the frame, ground shadow, drop shadow, glowing halo around the character, light spill on the background, background colour change, extra characters, blur, motion blur smear, 3D CGI render, modern clothing, text, watermark`
- For **`move`** clips, append: `slowing down, stopping, standing still, turning to a side profile, turning to face the camera`
- For **`attack`** clips (aimed weapons), append: `aiming sideways, weapon pointing wrong direction`

### Facing lock sentence (SE)
> `Always faces diagonally toward the bottom-right corner of the frame (oblique three-quarter front view from slightly above, keeping the exact angle of the first frame), never turning into a flat side profile.`

## 4. Archetype-specific motion clauses

### Bipedal Infantry (e.g., `spearman`)
- **`idle`:** `Stands idle in place, a subtle calm breathing loop: chest rises and falls slightly, shield and spear shift a fraction, cloak hem settles gently. Both feet stay firmly planted.`
- **`move`:** `Game sprite animation on a treadmill: the ancient bronze-armoured spearman immediately marches in place and keeps marching for the whole clip, a steady rhythmic heel-to-toe stride, shield held steady across the body, upright spear bobbing slightly with each step, red cloak swaying naturally.`
- **`attack`:** `Performs one crisp forward spear thrust toward the bottom-right, bracing behind the bronze shield, then smoothly withdraws back to the exact starting ready pose. Snappy anticipation, fast thrust, short controlled recovery.`

### Mounted Cavalry / Horse Archer (e.g., `keshig`)
- **`idle`:** `Mounted horse archer waiting in place, subtle calm idle loop: the horse shifts weight gently, ears flick, tail and mane sway slightly, rider breathes steadily with bow at the ready. Hooves stay planted.`
- **`move`:** `Game sprite animation on a treadmill: the Mongol horse archer's horse immediately canters in place at a steady rhythmic pace for the whole clip, all four legs cycling naturally in a smooth four-beat gait, mane and tail flowing, rider balanced smoothly in the saddle with composite bow steady.`
- **`attack`:** `From the saddle, draws the composite bowstring smoothly back, looses one arrow diagonally along the facing direction (never aiming sideways), and returns cleanly to the exact starting ready pose. Horse stays steady beneath the rider.`

### Crewed Wheeled Artillery (e.g., `field-cannon`)
- **`idle`:** `Artillery gunner and brass field cannon at the ready in place: subtle calm breathing loop, gunner shifts weight slightly with wooden rammer held upright, hand resting on the bronze barrel, cannon carriage and spoked wheels completely still.`
- **`move`:** `Game sprite animation on a treadmill: the Napoleonic artilleryman walks steadily in place beside the wheeled brass field cannon as the carriage rolls forward at a slow, steady march pace, wooden spoked wheels turning slowly and smoothly, slight natural bounce of the carriage.`
- **`attack`:** `The brass field cannon fires one shot diagonally toward the bottom-right: brief white-grey gunpowder puff at the muzzle (contained near the barrel, never touching the magenta backdrop edge), short sharp backward recoil of the bronze barrel and wheeled carriage, gunner braces and steps with the recoil, then carriage and gunner reset smoothly to the exact starting ready pose.`

## 5. Model-agnostic field mapping

When calling an I2V API (Scenario MCP, Gemini/Veo, Kling, etc.), inspect the model schema first and map:
- `startImage` → first frame / input image
- `endImage` → last frame / end image (omit for 3 s SE `move`; if a model lacks last-frame support, warn in the log and expect to trim the return pose manually)
- `duration` → `"3"` or `"5"` seconds
- `aspectRatio` → `"1:1"`
- `generateAudio` → `false`

Always dry-run / price one clip of each duration first. Start with **Spearman `move` and `attack`** (assessing ambient `idle` separately), complete the live in-game comparison (matched map/zoom, compressed/decoded bytes, cold-load and frame-time deltas, R2 clips), and obtain an explicit **go/no-go decision** before generating Keshig or Field Cannon.
