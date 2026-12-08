---
name: legatum-google-flow
description: Use Google Flow (Veo 3.1 Quality 1080p video + native ambient audio, plus Whisk visual concepts) via the maintainer's Google AI Ultra subscription (25,000/mo watermark-free credits at flow.google.com) for Legatum cinematics, wonder/unit/era upgrades, and documented film defect replacements. Load whenever planning, designing, or reviewing cinematics, trailers, or audio-visual polish so agents know 1080p video + native ambient audio generation is available alongside Colab GPUs (`legatum-colab-gpu`) and open-licence audio.
---

# 1080p Cinematics & Native Audio via Google Flow (`flow.google.com`)

The maintainer has a **Google AI Ultra** subscription with **25,000/mo Google Flow credits** (watermark-free `Veo 3.1 - Quality` 1080p video with native ambient audio, plus Whisk image-to-video concepts), signed in to `https://flow.google.com` in the local browser environment.

## When to Use Google Flow vs. Other Tools

| Workload | Use | Why |
| --- | --- | --- |
| Wonder, Era, First-Contact, Natural Wonder, or Unit intro cinematics (`app/src/assets/cinematics/`) | **Google Flow (`Veo 3.1 - Quality`, 1080p Upscaled)** | ~100 credits per 8s 1080p clip (`0` extra for 1080p upscale), watermark-free, native ambient SFX, zero paid Gemini API spend. |
| Replacing documented defects in `app/src/assets/cinematics/R2.md` | **Google Flow (`Veo 3.1 - Quality`)** | Pure drop-in R2 + `manifest.json` upgrades with zero UI risk. |
| Programmatic batch spritesheets or scripted API pipelines | **Gemini API / `tools/art/`** | Flow has no official public CLI/API; scripted pipelines belong on the API. |
| Offline ML training, RL, or MIT-licensed music/stings (`ACE-Step v1.5`) | **Colab GPU (`legatum-colab-gpu`)** | Headless CUDA via `~/.local/bin/colab --auth=adc`. |

> **Anti-bloat rule:** Never invent filler cinematics just to burn monthly credits. Every new film must earn its place in gameplay pacing, historical authenticity, or closing a real gap in the cinematic roster.

## Proven Prompting & Production Recipe

1. **Prefer pure Text-to-Video (`16:9`, `x1` output, `Veo 3.1 - Quality`, `1080p Upscaled`):**
   - Avoid pinning identical Start and End frames on static paintings (causes texture boiling and sharpening/blurring snap-back).
2. **Enforce single-take continuity:**
   - Start prompts with: `"Single continuous unbroken one-take ..., zero cuts, zero transitions, zero wipes, zero fades."`
   - Keep the main subject visible from frame 1 (asking clouds/mist to "part to reveal" can trigger synthetic iris/wipe transitions).
3. **Avoid "pink elephant" negative tokens:**
   - Naming specific unwanted objects (e.g., `"transmission towers"`, `"Panzer"`, `"Balkenkreuz"`) can activate them in diffusion models. Describe the desired untamed/unmarked geometry positively (e.g., `"high above an unbroken dawn cloud sea"`, `"completely blank smooth matte desert-ochre armor plates"`).
4. **Native ambient audio only:**
   - Legatum plays its own music/UI audio. Specify `"Native ambient sound only: <period SFX / natural wind / water>; no speech, voices, narration, or music."`

## Mandatory Self-QA Rubric (Before Uploading to R2 or Opening a PR)

Every generated video cut must pass **all four** checks before shipping:

1. **Dense `1 fps` full-duration contact sheet:**
   ```sh
   ffmpeg -v error -y -i raw.mp4 -vf "fps=1,scale=480:-1,tile=4x2" -frames:v 1 grid.jpg
   ```
   Inspect every frame for mid-clip cuts/wipes, weapon/object duplication, modern walkways/poles/tires, and unwanted national insignia or markings. Trim cleanly with `-t` if only the tail second degrades, or re-roll.
2. **Audio screening:**
   ```sh
   ffmpeg -i raw.mp4 -af "volumedetect" -f null - 2>&1 | grep -E "mean_volume|max_volume"
   ```
   Confirm appropriate ambient levels and zero unintended speech, laughter, or music.
3. **Standard Legatum fade & web encode (`libx264` + `aac` + `+faststart`):**
   ```sh
   ffmpeg -v error -y -i raw.mp4 \
     -vf "fade=t=in:st=0:d=0.3,fade=t=out:st=7.4:d=0.45" \
     -af "afade=t=in:st=0:d=0.3,afade=t=out:st=7.15:d=0.7" \
     -c:v libx264 -preset slow -crf 27 -pix_fmt yuv420p \
     -c:a aac -b:a 96k -movflags +faststart cut.mp4
   ```
4. **Immutable R2 delivery & verification (per `app/src/assets/cinematics/R2.md`):**
   - Upload to `legatum-cinematics/<logical-id>/<sha256>.mp4` via `npx wrangler@4.166.0 r2 object put ... --remote --content-type video/mp4 --cache-control 'public, max-age=31536000, immutable'`.
   - Verify full HTTPS GET (exact SHA-256 + byte count) and HTTP `206` Range slice with a browser User-Agent.
   - Update `app/src/assets/cinematics/manifest.json`, the matching `.prompt.txt` record, `app/src/assets/PROVENANCE.md`, and `app/src/assets/cinematics/R2.md`.
   - Keep raw masters and `.mp4` binaries outside git.
