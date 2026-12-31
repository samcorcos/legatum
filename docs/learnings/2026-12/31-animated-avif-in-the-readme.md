# 2026-12-31: animated AVIF in the README

From the marketing refresh (#4417).

- **GitHub shows animated AVIF** when the file is in the repository and the README names it in `<picture><source type="image/avif">`. GitHub's cleaner removes `<video>`, and it serves a WebP of more than 10 MB as a plain download.
- **AVIF at 1920x1080 and 60 frames a second is smaller than WebP at 1280 and 30.** A close-up battle needs a higher `crf` (41) than a calm landscape (36) to stay near 4 MB for five seconds.
- **ffmpeg reads the still picture of an animated AVIF, not the animation.** The file holds both. `ffmpeg -i loop.avif` reports 1 frame at 1 frame a second. Add `-map 0:v:1` to check the animation.
