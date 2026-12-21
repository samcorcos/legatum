#!/usr/bin/env bash
# Builds app/dist for the installed apps (the iPhone app in mobile/ and the desktop app in desktop/), the one way both
# get it, so the two never drift: the website build (scripts/build-web.sh), less the files only a web host needs,
# plus every cinematic packed in (tools/release/bundle-films.mjs), so a whole game plays with no connection.
# Usage: tools/release/app-dist.sh [--skip-wasm]      (arguments go to scripts/build-web.sh)
set -euo pipefail
cd "$(dirname "$0")/../.."
scripts/build-web.sh "$@"
# The README's teaser video, and the host files a static web host reads (headers, the not-found page).
rm -rf app/dist/media app/dist/_headers app/dist/404.html
# The game-upload server the web build was made with (scripts/build-web.sh checked it), for the iPhone app's own game
# screens, which send games the way the web build does (mobile/ios/.../NativeUploads.swift). Empty: no uploads.
games_url="${LEGATUM_GAMES_URL:-}"
printf '{"gamesUrl":"%s"}\n' "${games_url%/}" > app/dist/app-config.json
node tools/release/bundle-films.mjs app/dist
tools/release/native-art.sh app/dist
echo "App build ready: $(du -sh app/dist | cut -f1) in app/dist"
