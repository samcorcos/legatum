---
name: legatum-google-flow
description: Use Google Flow (Veo video generation with native ambient audio, plus Whisk visual concepts) when planning, designing, or reviewing Legatum cinematics, wonder/unit/era upgrades, or replacements for documented film defects. Load to check whether Flow access is available in the current environment alongside Colab GPUs (`legatum-colab-gpu`) and scripted API pipelines.
---

# Cinematics & Native Ambient Audio via Google Flow (`flow.google.com`)

Google Flow (`https://flow.google.com`) provides browser-based Veo video generation with native ambient audio (plus Whisk image-to-video concepts). Availability, models, resolution tiers, and credit pricing are provider- and account-dependent—before relying on Flow in a task or plan, verify that an authenticated Flow session is actually available in your current environment rather than assuming access.

## When to Use Google Flow vs. Other Tools

| Workload | Use | Why |
| --- | --- | --- |
| Wonder, Era, First-Contact, Natural Wonder, or Unit intro cinematics (`app/src/assets/cinematics/`) | **Google Flow (Veo)** | Interactive browser workflow for single-take 16:9 clips with native ambient SFX; inspect previews before downloading. |
| Replacing documented defects in `app/src/assets/cinematics/R2.md` | **Google Flow (Veo)** | Targeted drop-in media replacements; still verify real playback and loading via the live browser check in `R2.md`. |
| Programmatic batch spritesheets or scripted API pipelines | **Gemini API / `tools/art/`** | Flow has no official public CLI/API; automated batch pipelines belong on an API. |
| Offline ML training, RL, or MIT-licensed music/stings (`ACE-Step v1.5`) | **Colab GPU (`legatum-colab-gpu`)** | Headless CUDA via `~/.local/bin/colab --auth=adc`. |

> **Anti-bloat rule:** Never invent filler cinematics just because generation capacity is available. Every new film must earn its place in gameplay pacing, historical authenticity, or closing a real gap in the cinematic roster.

## Prompting & Generation Recipe

1. **Prefer pure Text-to-Video (`16:9`, single output per prompt while iterating):**
   - Avoid pinning identical Start and End frames on static paintings (causes texture boiling and sharpening/blurring snap-back).
2. **Enforce single-take continuity:**
   - Start prompts with: `"Single continuous unbroken one-take ..., zero cuts, zero transitions, zero wipes, zero fades."`
   - Keep the main subject visible from frame 1 (asking clouds or mist to "part to reveal" can trigger synthetic iris/wipe transitions).
3. **Avoid "pink elephant" negative tokens:**
   - Naming specific unwanted objects (for example, `"transmission towers"`, `"Panzer"`, `"Balkenkreuz"`) can activate them in video models. Describe the desired untamed or unmarked geometry positively (for example, `"high above an unbroken dawn cloud sea"`, `"completely blank smooth matte desert-ochre armor plates"`).
4. **Native ambient audio only:**
   - Legatum plays its own music and UI audio. Specify `"Native ambient sound only: <period SFX / natural wind / water>; no speech, voices, narration, or music."`

## Self-QA Rubric (Before Uploading or Opening a PR)

1. **Full-duration `1 fps` contact sheet(s):**
   ```sh
   ffmpeg -v error -y -i raw.mp4 -vf "fps=1,scale=480:-1,tile=4x2" -frames:v 1 grid.jpg
   ```
   A `4×2` grid covers up to 8 seconds; for longer or re-edited cuts, generate additional sheets (or increase the tile dimensions) so **every second** of the cut is inspected. Check for mid-clip cuts/wipes, weapon/object duplication, modern walkways/poles/tires, and unwanted national insignia or markings. Trim cleanly with `-t` if only the tail degrades, or re-roll.
2. **Full audio listening + separate amplitude check:**
   - Listen through the **full encoded cut** (not just metadata) to confirm zero unintended speech, quiet vocalizations, laughter, or music; automated amplitude tools cannot detect speech or music.
   - Separately check loudness levels with `ffmpeg -i cut.mp4 -af "volumedetect" -f null -`.
3. **Encode, upload to R2, and verify live playback:**
   - Encode H.264/AAC `+faststart` with smooth fades (`libx264` `-preset slow -crf 27 -pix_fmt yuv420p`, `aac -b:a 96k`), upload to immutable R2, verify full HTTPS GET (SHA-256 + bytes) and Range `206`, and run the live browser playback check documented in [`app/src/assets/cinematics/R2.md`](../../../app/src/assets/cinematics/R2.md).
   - Update `app/src/assets/cinematics/manifest.json`, the matching `.prompt.txt` record, `app/src/assets/PROVENANCE.md`, and `app/src/assets/cinematics/R2.md`. Keep raw masters and `.mp4` binaries outside git.
