#!/usr/bin/env bash
# Film every README and launch clip from the running game, encode the README loops and cut the videos, in one command (macOS or
# Linux):
#   docs/media/src/refresh.sh                        film all clips, encode all loops, cut all videos
#   MEDIA_ONLY=land,battle docs/media/src/refresh.sh  only those clips, and the loops made from them
#   docs/media/src/refresh.sh --film                 film only
#   docs/media/src/refresh.sh --loops                encode only, from the masters already filmed
#
# Needs Node 22, a graphics chip, Playwright's Chromium (cd app && npx playwright install chromium), and an ffmpeg with x264
# and SVT-AV1 (Homebrew's has both), on the PATH or named by FFMPEG. The engine and the 3D map come from CI (below), so nothing
# is compiled, but the site build needs Rust's cargo on the PATH to list the licences of the packages in it.
#   MEDIA_OUT   where the masters go: <clip>.mp4, 2560x1440 at 60 fps, and stills/<clip>.png. Default ~/LegatumData/media-masters/masters
#   FFMPEG      the ffmpeg to use
#   CI_RUN      the CI run to take the engine from. Default: the newest with both artifacts whose Rust code is this checkout's
#   MEDIA_SITE  a site already built, to film without building
#
# To fetch the engine by hand instead:
#   gh run download RUN -n wasm-engine -n wasm-map -D /tmp/ci
#   mkdir -p app/src/wasm-pkg/map && cp /tmp/ci/wasm-engine/* app/src/wasm-pkg/ && cp /tmp/ci/wasm-map/* app/src/wasm-pkg/map/
#   scripts/build-map-web.sh --write-receipt
#   LEGATUM_SKIP_VERSION_ARCHIVE=1 LEGATUM_WEB_MAP=1 LEGATUM_RELAY_URL=none scripts/build-web.sh --skip-wasm
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
export FFMPEG="${FFMPEG:-ffmpeg}" MEDIA_OUT="${MEDIA_OUT:-$HOME/LegatumData/media-masters/masters}"
command -v "$FFMPEG" >/dev/null || { echo "No ffmpeg: put one on the PATH, or name it in FFMPEG." >&2; exit 1; }
mkdir -p "$MEDIA_OUT/stills"
cd "$root"

fetch_engine() {
  local run="${CI_RUN:-}" tmp
  if [ -z "$run" ]; then
    # The same Rust code and lock file make the same engine, whatever else a commit changed.
    while read -r id sha; do
      git cat-file -e "$sha^{commit}" 2>/dev/null || git fetch -q origin "$sha" 2>/dev/null || continue
      git diff --quiet "$sha" HEAD -- crates Cargo.lock rust-toolchain.toml scripts/build-wasm.sh scripts/build-map-web.sh || continue
      [ "$(gh api "repos/{owner}/{repo}/actions/runs/$id/artifacts" --jq '[.artifacts[] | select((.name == "wasm-engine" or .name == "wasm-map") and (.expired | not))] | length')" = 2 ] || continue
      run="$id"; break
    done < <(gh run list -w ci.yml -L 60 --json databaseId,headSha --jq '.[] | "\(.databaseId) \(.headSha)"')
  fi
  [ -n "$run" ] || { echo "No recent CI run built this checkout's engine. Name one in CI_RUN, or build it with scripts/build-wasm.sh and scripts/build-map-web.sh." >&2; exit 1; }
  echo "engine and 3D map from CI run $run"
  tmp="$(mktemp -d)"
  gh run download "$run" -n wasm-engine -n wasm-map -D "$tmp"
  mkdir -p app/src/wasm-pkg/map
  cp "$tmp"/wasm-engine/* app/src/wasm-pkg/
  cp "$tmp"/wasm-map/* app/src/wasm-pkg/map/
  rm -rf "$tmp"
  scripts/build-map-web.sh --write-receipt
}

[ -z "${MEDIA_DRAFT:-}" ] || { echo "MEDIA_DRAFT is for trying a shot (app/e2e/media/try.media.ts), not for masters." >&2; exit 1; }

if [ "${1:-}" != --loops ]; then
  [ -d app/node_modules ] || (cd app && npm ci)
  if [ -z "${MEDIA_SITE:-}" ]; then
    { [ -f app/src/wasm-pkg/legatum_bg.wasm ] && [ -f app/src/wasm-pkg/map/legatum_map_bg.wasm ]; } || fetch_engine
    LEGATUM_SKIP_VERSION_ARCHIVE=1 LEGATUM_WEB_MAP=1 LEGATUM_RELAY_URL=none scripts/build-web.sh --skip-wasm
  fi
  (cd app && npx playwright test -c playwright.media.config.ts launch.media.ts)
fi
[ "${1:-}" = --film ] && exit 0

sum() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.3f", a + b }'; }
export SVT_LOG=1

# loop <name> <clip> <start> <seconds> <width> <crf> [<still at, seconds into the loop>] [crossfade seconds]
# Writes <name>.avif (10-bit AV1, 60 fps) and <name>.jpg, the sharp still for a browser that shows no AVIF. A crossfade
# blends the end into the frames before the start, so that the loop has no jump.
loop() {
  local name="$1" clip="$2" ss="$3" t="$4" w="$5" crf="$6" at="${7:-0}" fade="${8:-0}" src="$MEDIA_OUT/$2.mp4" vf size
  case ",${MEDIA_ONLY:-$clip}," in *",$clip,"*) ;; *) return 0 ;; esac
  [ -f "$src" ] || { echo "no master for $name: $src" >&2; exit 1; }
  vf="fps=60,scale=$w:-2:flags=lanczos"
  if [ "$fade" != 0 ]; then
    vf="[0:v]trim=start=$ss:duration=$t,setpts=PTS-STARTPTS,$vf[main];[0:v]trim=start=$(sum "$ss" "-$fade"):duration=$fade,setpts=PTS-STARTPTS,$vf[lead];[main][lead]xfade=transition=fade:duration=$fade:offset=$(sum "$t" "-$fade"),format=yuv420p10le[v]"
    "$FFMPEG" -y -loglevel error -i "$src" -filter_complex "$vf" -map '[v]' -an -c:v libsvtav1 -preset 4 -crf "$crf" -g 600 -loop 0 "$root/docs/media/$name.avif"
  else
    "$FFMPEG" -y -loglevel error -ss "$ss" -t "$t" -i "$src" -vf "$vf,format=yuv420p10le" -an -c:v libsvtav1 -preset 4 -crf "$crf" -g 600 -loop 0 "$root/docs/media/$name.avif"
  fi
  "$FFMPEG" -y -loglevel error -ss "$(sum "$ss" "$at")" -i "$src" -frames:v 1 -vf "scale=$w:-2:flags=lanczos" -q:v 3 "$root/docs/media/$name.jpg"
  size="$(wc -c < "$root/docs/media/$name.avif")"
  awk -v n="$name" -v s="$size" 'BEGIN { printf "%6.2f MB  %s.avif%s\n", s / 1048576, n, (s > 4.2e6 ? "  OVER 4 MB" : "") }'
}
# ages <name> <start> <seconds each> <dissolve> <width> <crf> <clip>...
# Clips filmed by one camera, dissolving one into the next and from the last back to the first, as one README loop.
ages() {
  local name="$1" ss="$2" each="$3" fade="$4" w="$5" crf="$6" in=() chain="" last="[0:v]" n=0 at f clip wanted="" final; shift 6
  final="${*: -1}"
  for clip in "$@"; do case ",${MEDIA_ONLY:-$clip}," in *",$clip,"*) wanted=1 ;; esac; done
  [ -n "$wanted" ] || return 0
  # The first clip comes again at the end, for the length of the dissolve. The loop starts just after that stretch of it.
  for clip in "$@" "$1"; do
    f="$MEDIA_OUT/$clip.mp4"; [ -f "$f" ] || { echo "no master for $name: $f" >&2; exit 1; }
    if [ "$n" = $# ]; then in+=(-ss "$ss" -t "$fade" -i "$f")
    else in+=(-ss "$ss" -t "$(sum "$each" "$fade")" -i "$f"); fi
    if [ "$n" -gt 0 ]; then
      at="$(awk -v e="$each" -v n="$n" 'BEGIN { printf "%.3f", e * n }')"
      chain="$chain$last[$n:v]xfade=transition=fade:duration=$fade:offset=$at[x$n];"; last="[x$n]"
    fi
    n=$((n + 1))
  done
  "$FFMPEG" -y -loglevel error "${in[@]}" -filter_complex "${chain}${last}trim=start=$fade,setpts=PTS-STARTPTS,fps=60,scale=$w:-2:flags=lanczos,format=yuv420p10le[v]" \
    -map '[v]' -an -c:v libsvtav1 -preset 4 -crf "$crf" -g 1200 -loop 0 "$root/docs/media/$name.avif"
  "$FFMPEG" -y -loglevel error -ss "$(sum "$ss" 1)" -i "$MEDIA_OUT/$final.mp4" -frames:v 1 -vf "scale=$w:-2:flags=lanczos" -q:v 3 "$root/docs/media/$name.jpg"
  awk -v n="$name" -v s="$(wc -c < "$root/docs/media/$name.avif")" 'BEGIN { printf "%6.2f MB  %s.avif%s\n", s / 1048576, n, (s > 4.2e6 ? "  OVER 4 MB" : "") }'
}
# shellcheck source=/dev/null
. "$here/loops.sh"

# A full refresh also cuts every video (docs/media/src/boards/) and draws the trailer's poster. They go beside the masters,
# not into git: docs/media/README.md says how to publish them.
if [ $# = 0 ] && [ -z "${MEDIA_ONLY:-}" ]; then node "$here/video.mjs" all --masters "$MEDIA_OUT" --sheet; fi
