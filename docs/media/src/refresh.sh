#!/usr/bin/env bash
# Re-record and rebuild every piece of README media from the running app, in one command:
#   docs/media/src/refresh.sh                 record all clips, then rebuild docs/media
#   docs/media/src/refresh.sh --no-capture    rebuild docs/media from the masters already recorded
#   MEDIA_ONLY=battle,factions docs/media/src/refresh.sh    re-record only those clips, then rebuild
# Masters (1920x1080, 60 fps) go to MEDIA_WORK (default ~/LegatumData/media-masters); they are not committed.
# Needs: the Rust toolchain and wasm-pack, Node 22 with app dependencies, Playwright's Chromium, ffmpeg and img2webp.
# Set LEGATUM_WASM_NO_OPT=1 where wasm-opt cannot be downloaded. Recording takes about an hour on four cores.
# Where cinematics.playlegatum.com is unreachable (some cloud sandboxes), set MEDIA_FILMS_DIR to a folder of <sha256>.mp4
# copies of the films in app/src/assets/cinematics/manifest.json: the e2e fixture serves those and skips any other film.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
work="${MEDIA_WORK:-$HOME/LegatumData/media-masters}"
capture=1
[ "${1:-}" = "--no-capture" ] && capture=0
masters="$work/masters"
mkdir -p "$masters"
cd "$root"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

if [ "$capture" = 1 ]; then
  [ -d app/node_modules ] || (cd app && npm ci)
  # The recorder's fixtures refuse a build that was not made for the e2e relay, and a stale engine would film old rules.
  LEGATUM_PLAYTEST_PROFILE=1 LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh
  (cd app && MEDIA_OUT="$masters" npx playwright test -c playwright.media.config.ts launch.media.ts --trace off)
fi

out="$root/docs/media"
# The teaser: captions, then two passes to the README's size budget (1920x1080, 60 fps, with the soundtrack).
node "$here/captions.mjs" "$work/captions"
node "$here/teaser.mjs" "$masters" "$work/captions" "$out/legatum-teaser.mp4" --kbps "${TEASER_KBPS:-1350}"

# README loops: name, master, start, seconds, width, fps, quality, optional crop (w:h:x:y in the 1920x1080 master).
loop() {
  local name="$1" clip="$2" ss="$3" t="$4" w="$5" fps="$6" q="$7" crop="${8:-}" pad="${9:-}" src="$masters/$2.mp4"
  # pad: a colour (0xRRGGBB) that widens a taller crop to 16:9, so loops that share a README table row line up.
  local vf="crop=$crop"
  [ -n "$pad" ] && vf="$vf,pad=w=ceil(ih*16/9/2)*2:h=ih:x=(ow-iw)/2:y=0:color=$pad"
  if [ -n "$crop" ]; then
    ffmpeg -y -loglevel error -ss "$ss" -t "$t" -i "$src" -vf "$vf" -c:v libx264 -crf 12 -preset fast "$work/crop-$name.mp4"
    "$here/webp.sh" "$work/crop-$name.mp4" "$out/$name.webp" 0 "$t" "$w" "$fps" "$q"
  else
    "$here/webp.sh" "$src" "$out/$name.webp" "$ss" "$t" "$w" "$fps" "$q"
  fi
}
# shellcheck source=/dev/null
. "$here/loops.sh"
# The teaser's poster for the README: one full-size frame with a play mark. A still stays sharp on a retina screen,
# where the animated preview it replaced (720 px wide, 8 fps) looked pixelated and jumpy (user, 2026-11-22).
ffmpeg -y -loglevel error -ss 2.0 -i "$out/legatum-teaser.mp4" -i "$here/play-mark.png" -filter_complex overlay -frames:v 1 -q:v 3 "$out/teaser-poster.jpg"

banner_master="${LEGATUM_ART_WIDE:-}"
if [ -z "$banner_master" ]; then
  for p in "$work/art/marketing-keyart-wide.png" "$root/app/src/assets/art/marketing-keyart-wide.png"; do
    [ -f "$p" ] && banner_master="$p" && break
  done
fi
if [ -n "$banner_master" ]; then
  LEGATUM_ART_WIDE="$banner_master" node "$here/banner.mjs"
else
  echo "warning: keeping checked-in docs/media/banner.jpg (missing key-art master; fetch with: LEGATUM_ART_SOURCES_URL=<archive-url> python3 tools/art/fetch-sources.py app/src/assets/art/marketing-keyart-wide.png)" >&2
fi
ls -l "$out"/*.mp4 "$out"/*.webp "$out"/*.jpg | awk '{printf "%8.2f MB  %s\n", $5/1048576, $9}'
