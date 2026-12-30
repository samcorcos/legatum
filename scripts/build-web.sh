#!/usr/bin/env bash
# Build the web version ("Play in your browser") into app/dist: static files for a plain web host such as
# Cloudflare Pages. Online games run in the host player's tab and reach other players through the relay
# (infra/relay, plans/online-play.md), so no game server sits behind these files.
#   1. the WASM engine (crates/wasm -> app/src/wasm-pkg)
#   2. the third-party licence notices (app/public/THIRD_PARTY_LICENSES.txt)
#   3. the web UI, with the relay's address baked in (app/src/platform/online.ts)
#   4. the host files from app/hosted/ (_headers, whose connect-src names the relay, and 404.html)
#   5. the teaser video the README links to (docs/media/legatum-teaser.mp4 -> media/legatum-teaser.mp4)
# LEGATUM_GAMES_URL (optional) is the game-upload Worker (infra/games): every game played on the build is sent
# there (app/src/platform/gameUpload.ts), and _headers lets the page connect to it. Unset, nothing is uploaded.
# LEGATUM_ACCOUNTS_URL (optional) is the accounts & cloud-saves Worker (infra/accounts): when set, players can
# sign in to sync games across devices, and _headers lets the page connect to it. Unset, accounts are hidden.
# LEGATUM_ASK_URL (optional) is the typed-questions Worker (infra/ask): when set, a player who agrees can have Claude
# answer in the command bar, and _headers lets the page connect to it. Unset, the bar gives its written answers only.
# LEGATUM_FEEDBACK_URL (optional) is the feedback Worker (infra/feedback): when set, the game offers Send feedback.
# Usage: scripts/build-web.sh [--skip-wasm]     --skip-wasm reuses an engine already in app/src/wasm-pkg
# LEGATUM_WEB_MAP=1 adds the 3D map (Settings > Map view), building it unless --skip-wasm (then run
# scripts/build-map-web.sh first). By default the site holds none of it.
# LEGATUM_SITE_URL overrides the public address used in the link-preview tags (default: app/package.json homepage).
# LEGATUM_CARRY_ASSETS_FROM (the production deploy sets it to the live site) keeps the live site's earlier files in
# the build, so a game left open in a tab keeps its art after the deploy (tools/release/carry-assets.mjs).
# Every build is also published at v/<id>/ and listed in versions.json, and earlier builds stay for a while: each for
# 3 days, the newest per rules version for 30 (tools/release/keep-builds.mjs), so a game in progress can finish on
# its own rules. LEGATUM_BUILD_ID overrides the id (default: the commit).
# LEGATUM_SKIP_LICENSES=1 (CI only; requires a non-empty pre-generated app/public/THIRD_PARTY_LICENSES.txt)
# reuses an already-generated licence notice file instead of invoking cargo metadata again.
# LEGATUM_SKIP_VERSION_ARCHIVE=1 (CI map-3d only) skips copying dist/ to v/<id>/ and the teaser mp4; deploy and
# local builds leave it unset so every shipped build still publishes v/<id>/ and media/legatum-teaser.mp4.
# LEGATUM_RELAY_URL overrides the relay (default: the live one below); set it to "none" for a build without
# online play (Multiplayer is disabled when there is no relay).
# Needs: Rust (cargo + wasm-pack), Node/npm. Check the result with: cd app && npm run e2e:hosted
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

map="${LEGATUM_WEB_MAP:-0}"
case "$map" in 0|1) ;; *) echo "LEGATUM_WEB_MAP must be 0 or 1" >&2; exit 1 ;; esac
if [ "${1:-}" != "--skip-wasm" ]; then
  scripts/build-wasm.sh
  if [ "$map" = 1 ]; then scripts/build-map-web.sh; fi
fi
[ -f app/src/wasm-pkg/legatum_bg.wasm ] || { echo "app/src/wasm-pkg is missing: run scripts/build-wasm.sh" >&2; exit 1; }
# What an earlier build with the 3D map left: Vite would copy its models into an ordinary site.
rm -rf app/src/map-gpu-pkg app/public/map-gpu
if [ "$map" = 1 ]; then scripts/build-map-web.sh --stage; fi

cd app
# Verify even a reused engine before publishing the version used to find older builds.
rules="$(node --input-type=module <<'JS'
import { readFileSync } from 'node:fs';
import { rulesVersion } from './rules-version.mjs';
import { initSync, online_rules_version } from './src/wasm-pkg/legatum.js';
initSync({ module: readFileSync('./src/wasm-pkg/legatum_bg.wasm') });
if (online_rules_version() !== rulesVersion) throw new Error('Engine and UI rules differ. Rebuild WASM.');
console.log(rulesVersion);
JS
)"
[ -d node_modules ] || npm ci
if [ "${LEGATUM_SKIP_LICENSES:-0}" = 1 ]; then
  [ -s public/THIRD_PARTY_LICENSES.txt ] || { echo "LEGATUM_SKIP_LICENSES=1 requires non-empty app/public/THIRD_PARTY_LICENSES.txt" >&2; exit 1; }
  echo "build-web: reusing pre-generated app/public/THIRD_PARTY_LICENSES.txt"
else
  node ../tools/release/third-party-licenses.mjs
fi

# The title screen shows this label; it carries the app version (package.json).
version="$(node -p "require('./package.json').version")"
commit="$(git rev-parse --short=7 HEAD 2>/dev/null || true)"
export LEGATUM_BUILD_LABEL="${LEGATUM_BUILD_LABEL:-Version $version${commit:+ · web $commit}}"
# The build's id: its address on the site is v/<id>/ (tools/release/keep-builds.mjs), and saves record it: an
# older save prefers that build while it is kept, then a kept build with matching rules. The commit, plus a hash of the uncommitted changes when there are any.
if [ -z "${LEGATUM_BUILD_ID:-}" ]; then
  LEGATUM_BUILD_ID="${commit:-local}"
  if [ -n "$commit" ] && [ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ]; then
    LEGATUM_BUILD_ID="$commit-$(git diff HEAD 2>/dev/null | git hash-object --stdin | cut -c1-6)"
  fi
fi
[[ "$LEGATUM_BUILD_ID" =~ ^[a-z0-9][a-z0-9-]{0,39}$ ]] || { echo "LEGATUM_BUILD_ID must be lower-case letters, digits and hyphens: $LEGATUM_BUILD_ID" >&2; exit 1; }
# The live relay, and the origins the page's Content-Security-Policy allows for it (hosted/_headers).
default_relay="https://relay.playlegatum.com"
relay="${LEGATUM_RELAY_URL:-$default_relay}"
relay="${relay%/}"
[ "$relay" = none ] && relay=""
case "$relay" in ""|http://*|https://*) ;; *) echo "LEGATUM_RELAY_URL must start with http:// or https://" >&2; exit 1 ;; esac
games_url="${LEGATUM_GAMES_URL:-}"
games_url="${games_url%/}"
if [ -n "$games_url" ] && ! [[ "$games_url" =~ ^https://[A-Za-z0-9.-]+$ ]]; then
  echo "LEGATUM_GAMES_URL must be an https origin such as https://archive.playlegatum.com" >&2; exit 1
fi
accounts_url="${LEGATUM_ACCOUNTS_URL:-}"
accounts_url="${accounts_url%/}"
if [ -n "$accounts_url" ] && ! [[ "$accounts_url" =~ ^(https://[A-Za-z0-9.-]+|http://(localhost|127\.0\.0\.1)(:[0-9]{1,5})?)$ ]]; then
  echo "LEGATUM_ACCOUNTS_URL must be an https origin (or local http://localhost:PORT)" >&2; exit 1
fi
ask_url="${LEGATUM_ASK_URL:-}"
ask_url="${ask_url%/}"
if [ -n "$ask_url" ] && ! [[ "$ask_url" =~ ^https://[A-Za-z0-9.-]+$ ]]; then
  echo "LEGATUM_ASK_URL must be an https origin such as https://ask.playlegatum.com" >&2; exit 1
fi
feedback_url="${LEGATUM_FEEDBACK_URL:-}"
feedback_url="${feedback_url%/}"
if [ -n "$feedback_url" ] && ! [[ "$feedback_url" =~ ^https://[A-Za-z0-9.-]+$ ]]; then
  echo "LEGATUM_FEEDBACK_URL must be an https origin such as https://feedback.playlegatum.com" >&2; exit 1
fi
# Bundled PNG art is served as WebP on the website (app/vite-plugin-webp.ts). LEGATUM_WEBP=0 keeps PNG.
LEGATUM_WEBP="${LEGATUM_WEBP:-1}" VITE_LEGATUM_BUILD_ID="$LEGATUM_BUILD_ID" VITE_LEGATUM_RELAY_URL="$relay" VITE_LEGATUM_GAMES_URL="$games_url" VITE_LEGATUM_ACCOUNTS_URL="$accounts_url" VITE_LEGATUM_ASK_URL="$ask_url" VITE_LEGATUM_FEEDBACK_URL="$feedback_url" VITE_LEGATUM_MAP_PREVIEW="$map" npm run build
# Before earlier builds' files join: this build holds the 3D map only when asked.
found="$(find dist -name 'mapSurface*' -o -name 'legatum_map*' | wc -l | tr -d ' ')"
if [ "$found" -ne $((map * 3)) ]; then echo "the site holds $found files of the 3D map; expected $((map * 3))" >&2; exit 1; fi
if [ "$map" = 1 ]; then diff -r ../assets/tabletop dist/map-gpu/board; elif [ -e dist/map-gpu ]; then echo "the site holds the 3D map's models" >&2; exit 1; fi

cp hosted/404.html dist/
if [ -z "$relay" ]; then
  sed -e "s| $default_relay||; s| ${default_relay/https/wss}||" hosted/_headers > dist/_headers
else
  sed -e "s|$default_relay|$relay|; s|${default_relay/https/wss}|$(printf %s "$relay" | sed 's/^http/ws/')|" hosted/_headers > dist/_headers
fi
# The page may also connect to the upload, accounts, questions and feedback Workers, and to nothing else off its own site.
if [ -n "$games_url" ]; then sed -i.bak "s#connect-src 'self'#connect-src 'self' $games_url#" dist/_headers && rm dist/_headers.bak; fi
if [ -n "$accounts_url" ]; then sed -i.bak "s#connect-src 'self'#connect-src 'self' $accounts_url#" dist/_headers && rm dist/_headers.bak; fi
if [ -n "$ask_url" ]; then sed -i.bak "s#connect-src 'self'#connect-src 'self' $ask_url#" dist/_headers && rm dist/_headers.bak; fi
if [ -n "$feedback_url" ]; then sed -i.bak "s#connect-src 'self'#connect-src 'self' $feedback_url#" dist/_headers && rm dist/_headers.bak; fi
if [ "${LEGATUM_SKIP_VERSION_ARCHIVE:-0}" != 1 ]; then
  # Publish this build at v/<id>/ too and keep earlier builds' pages (all deploys for 3 days, plus the newest
  # build per RULES_VERSION for 30 days) so older saves open in a matching build.
  legacy_crawl=(); legacy_keep=()
  for spec in ${LEGATUM_KEEP_LEGACY:-}; do legacy_crawl+=(--crawl "${spec%%=*}"); legacy_keep+=(--legacy "$spec"); done
  protocol="$(sed -n 's/^export const ONLINE_PROTOCOL = \([0-9]*\);.*/\1/p' src/platform/online.ts)"
  node ../tools/release/keep-builds.mjs dist --id "$LEGATUM_BUILD_ID" --rules "$rules" --protocol "$protocol" \
    --label "$LEGATUM_BUILD_LABEL" --commit "$commit" ${LEGATUM_CARRY_ASSETS_FROM:+--from "$LEGATUM_CARRY_ASSETS_FROM"} \
    ${legacy_keep[@]+"${legacy_keep[@]}"}
  # Keep earlier builds' files: every asset used in the last 3 days (open tabs) plus every asset referenced by
  # a kept v/<id>/ build page above.
  if [ -n "${LEGATUM_CARRY_ASSETS_FROM:-}" ]; then node ../tools/release/carry-assets.mjs dist --from "$LEGATUM_CARRY_ASSETS_FROM" \
    ${legacy_crawl[@]+"${legacy_crawl[@]}"}; fi
  # The README's teaser poster links to the video on the site: GitHub's own page for an mp4 this size shows
  # "can't show files this big" instead of playing it. Copied after keep-builds so it is not repeated under v/<id>/.
  mkdir -p dist/media
  cp ../docs/media/legatum-teaser.mp4 dist/media/legatum-teaser.mp4
fi
# Every file the build points to must be in it (a missing one is a broken image in the game).
node ../tools/release/check-dist-refs.mjs dist
# A hosted build must not ship source maps or a file over Cloudflare Pages' 25 MiB limit.
if find dist -name '*.map' | grep -q .; then echo "dist contains source maps" >&2; exit 1; fi
big="$(find dist -type f -size +25M)"
[ -z "$big" ] || { echo "over the 25 MiB per-file limit: $big" >&2; exit 1; }

echo
echo "Built: $PWD/dist ($(du -sh dist | cut -f1), $(find dist -type f | wc -l | tr -d ' ') files) as \"$LEGATUM_BUILD_LABEL\"${relay:+, online play through $relay}"

